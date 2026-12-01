"""Motion patterns: every group of a spec becomes a Track sampled at frames 0 .. count-1.

ring_orbit  members on a tilted, optionally precessing circle around a hub (orbiting shields/bits).
deploy      members leave anchors, fly to slots (ease / constant speed / homing / curve), hold, fire
            beams (optionally again at fresh scatter places: rounds), then fly back (any model,
            curves included) or vanish (funnels, bits, drones).
keyframes   hand-authored paths per member (anything the other two cannot describe).
static      members that do not move relative to the unit (mounted parts a weapon leaves alone).

Everything is simulated in world space (engine axes, see geometry.py). The unit may move
(scene.unit_motion, it keeps facing forward) and so may the enemy (scene.enemy_motion). Anchors,
rings, keyframes and static members ride with the unit; a deploy slot either follows what it is
around or stays where that was at launch (slots.follow). A vanished member is NaN.

scene.body_spin turns the model inside the unit's transform: anchors, static members and bone
axes turn with it (they are on the model); slots, rings and keyframes do not (they hang off the
unit's transform, like projectiles in game).
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, replace

import numpy as np

from .geometry import (
    ENGINE_FORWARD,
    ENGINE_RIGHT,
    ENGINE_UP,
    Vec,
    axis_rotations,
    flip_over_top,
    fold_above_floor,
    normalize,
    on_circle,
    rfu_to_engine,
    rot_y,
    smoothstep,
    turn_toward,
)
from .model import (
    Beam,
    BodySpin,
    Cloud,
    Deploy,
    Formation,
    Tour,
    TourReturn,
    DockFlip,
    Group,
    Jet,
    Keyframes,
    Motion,
    Movement,
    Move,
    RingOrbit,
    Rounds,
    Scatter,
    Scene,
    Slots,
    Static,
)

RING_OUTLINE_SAMPLES = 241
STILL = 1e-6


class SimulationError(ValueError):
    """A valid spec asks for something the motion cannot do (a beam from under the ground, a nose
    that was never set). Reported to the user like a spec error, with the member or frame."""


@dataclass(frozen=True)
class Track:
    name: str
    color: str
    kind: str
    closest: bool
    positions: Vec  # (frames, members, 3) world
    beam_on: np.ndarray  # (frames, members) bool
    beam_end: Vec  # (frames, members, 3); valid where beam_on
    outline: Callable[[int], Vec] | None  # ring_orbit: the circle at a frame, (samples, 3)
    jet: Jet | None = None  # deploy: tail jet drawn while the member is not docked
    jet_on: np.ndarray | None = None  # (frames, members) bool
    facing: Vec | None = None  # (frames, members, 3) unit nose direction; the jet points the other way
    blast: float | None = None  # explosion radius where a beam meets the ground (deploy beams)


@dataclass(frozen=True)
class ScenePaths:
    unit: Vec  # (frames, 3) world position of the unit's feet
    enemy: Vec | None  # (frames, 3) world position of the enemy
    body: Vec  # (frames, 3, 3) the model's turn (scene.body_spin), identity without one
    pivot: Vec  # (3,) engine offset from the feet the model turns about

    def mounted(self, local: Vec) -> Vec:
        """World path (frames, ..., 3) of points fixed on the model, given in engine axes from the feet."""
        turned = np.einsum("fij,...j->f...i", self.body, local - self.pivot)
        unit = self.unit.reshape((len(self.unit),) + (1,) * (local.ndim - 1) + (3,))
        return unit + self.pivot + turned

    def mounted_dir(self, local: Vec) -> Vec:
        """World direction (frames, ..., 3) of a direction fixed on the model (a bone axis)."""
        return np.einsum("fij,...j->f...i", self.body, local)

    def mounted_path(self, local: Vec) -> Vec:
        """World path (frames, members, 3) of points that move on the model every frame (bones of an
        animated model), given as (at least frames, members, 3) engine offsets from the feet."""
        local = local[: len(self.unit)]
        turned = np.einsum("fij,fmj->fmi", self.body, local - self.pivot)
        return self.unit[:, None, :] + self.pivot + turned

    def mounted_dir_path(self, local: Vec) -> Vec:
        """World directions (frames, members, 3) of bone axes that move on the model every frame."""
        return np.einsum("fij,fmj->fmi", self.body, local[: len(self.unit)])


def _interpolate(times: np.ndarray, values: Vec, interp: str, frame_count: int) -> Vec:
    """(frames, d) values of keys at `times`, at frames 0 .. count-1.

    linear: straight segments at constant speed; ease: straight segments, slow at every key;
    spline: a curve through every key (Catmull-Rom); monotone: a curve through every key that never
    overshoots between keys, starting and ending at rest. Before the first / after the last key it waits.
    """
    frames = np.arange(frame_count, dtype=float)
    if len(times) == 1:
        return np.broadcast_to(values[0], (frame_count, values.shape[1])).copy()
    segment = np.clip(np.searchsorted(times, frames, side="right") - 1, 0, len(times) - 2)
    u = np.clip((frames - times[segment]) / (times[segment + 1] - times[segment]), 0.0, 1.0)
    if interp == "spline":
        return _catmull_rom(values, segment, u)
    if interp == "monotone":
        return _monotone_cubic(times, values, segment, u)
    if interp == "ease":
        u = smoothstep(u)
    return values[segment] + (values[segment + 1] - values[segment]) * u[:, None]


def _monotone_cubic(times: np.ndarray, values: Vec, segment: np.ndarray, u: np.ndarray) -> Vec:
    """Piecewise cubic Hermite per axis with Fritsch-Carlson slopes (weighted harmonic mean of the
    neighbouring chords, 0 at a turning point and at both ends): it passes every key, keeps each
    axis monotone between keys (a path that lands at height 0 never dips under it) and carries its
    speed through the keys instead of stopping at each one."""
    span = np.diff(times)
    chord = np.diff(values, axis=0) / span[:, None]
    slopes = np.zeros_like(values)
    if len(times) > 2:
        before, after = chord[:-1], chord[1:]
        w1 = 2.0 * span[1:, None] + span[:-1, None]
        w2 = span[1:, None] + 2.0 * span[:-1, None]
        with np.errstate(divide="ignore", invalid="ignore"):
            harmonic = (w1 + w2) / (w1 / before + w2 / after)
        slopes[1:-1] = np.where(before * after > 0.0, harmonic, 0.0)
    width = span[segment][:, None]
    u = u[:, None]
    u2, u3 = u * u, u * u * u
    return ((2 * u3 - 3 * u2 + 1) * values[segment] + (u3 - 2 * u2 + u) * width * slopes[segment]
            + (3 * u2 - 2 * u3) * values[segment + 1] + (u3 - u2) * width * slopes[segment + 1])


def interpolate_keys(keys: tuple, interp: str, frame_count: int) -> Vec:
    """Engine positions of [frame, [right, up, forward]] keys at frames 0 .. count-1."""
    times = np.array([float(frame) for frame, _point in keys])
    return _interpolate(times, rfu_to_engine([point for _frame, point in keys]), interp, frame_count)


def _motion_path(motion: Motion | None, frame_count: int) -> Vec:
    if motion is None:
        return np.zeros((frame_count, 3))
    return interpolate_keys(motion.keys, motion.interp, frame_count)


def _body_turn(spin: BodySpin | None, frame_count: int) -> tuple[Vec, Vec]:
    if spin is None:
        return np.broadcast_to(np.eye(3), (frame_count, 3, 3)).copy(), np.zeros(3)
    times = np.array([float(frame) for frame, _angle in spin.keys])
    degrees = _interpolate(times, np.array([[angle] for _frame, angle in spin.keys]), spin.interp, frame_count)
    return axis_rotations(rfu_to_engine(spin.axis), np.radians(degrees[:, 0])), rfu_to_engine(spin.pivot)


def scene_paths(scene: Scene, movement: Movement, frame_count: int) -> ScenePaths:
    """World paths of one option: the scene's enemy start plus the option's movement."""
    unit = _motion_path(movement.unit_motion, frame_count)
    enemy = None
    if scene.enemy is not None:
        enemy = rfu_to_engine(scene.enemy) + _motion_path(movement.enemy_motion, frame_count)
    body, pivot = _body_turn(movement.body_spin, frame_count)
    return ScenePaths(unit=unit, enemy=enemy, body=body, pivot=pivot)


def enemy_heading(unit: Vec, enemy: Vec, frame: int) -> Vec:
    """The unit's level heading to the enemy at a frame (height difference ignored)."""
    offset = enemy[frame] - unit[frame]
    return normalize(np.array([offset[0], 0.0, offset[2]]))


def build_track(group: Group, paths: ScenePaths, frame_count: int) -> Track:
    if isinstance(group, RingOrbit):
        return _ring_track(group, paths, frame_count)
    if isinstance(group, Deploy):
        return _deploy_track(group, paths, frame_count)
    if isinstance(group, Keyframes):
        return _keyframe_track(group, paths, frame_count)
    if isinstance(group, Static):
        if group.path is not None:
            positions = paths.mounted_path(rfu_to_engine(group.path.positions))
        else:
            positions = paths.mounted(rfu_to_engine(group.points))
        beam_on, beam_end = _no_beams(frame_count, len(group.points))
        return Track(group.name, group.color, "static", group.closest, positions, beam_on, beam_end, None)
    raise TypeError(f"unsupported group {type(group).__name__}")


def _no_beams(frame_count: int, members: int) -> tuple[np.ndarray, Vec]:
    return np.zeros((frame_count, members), dtype=bool), np.zeros((frame_count, members, 3))


# ---------------------------------------------------------------- ring_orbit


def _ring_unit(ring: RingOrbit, node: np.ndarray, angle: np.ndarray) -> Vec:
    tilt = np.radians(ring.tilt)
    unit = on_circle(tilt, node, angle)
    if ring.floor_clearance is None:
        return unit
    return fold_above_floor(unit, ring.radius, abs(tilt), ring.hub[1], ring.floor_clearance)


def _ring_node(ring: RingOrbit, frames: np.ndarray) -> np.ndarray:
    """The ring's node (radians) turns at precession x |turn| a frame; the sign picks the direction."""
    return np.radians(ring.node) + ring.precession * np.radians(abs(ring.turn)) * frames


def _ring_track(ring: RingOrbit, paths: ScenePaths, frame_count: int) -> Track:
    frames = np.arange(frame_count, dtype=float)
    turn = np.radians(ring.turn)
    gap = 2.0 * np.pi / ring.count if ring.spacing is None else np.radians(ring.spacing)
    trail = np.copysign(np.arange(ring.count) * gap, turn if turn != 0.0 else 1.0)
    angle = turn * frames[:, None] - trail[None, :]
    unit = _ring_unit(ring, _ring_node(ring, frames)[:, None], angle)
    hub = rfu_to_engine(ring.hub)
    sweep = np.linspace(0.0, 2.0 * np.pi, RING_OUTLINE_SAMPLES)

    def outline(frame: int) -> Vec:
        node = _ring_node(ring, np.array([float(frame)]))
        return paths.unit[frame] + hub + ring.radius * _ring_unit(ring, np.full_like(sweep, node[0]), sweep)

    positions = paths.unit[:, None, :] + hub + ring.radius * unit
    beam_on, beam_end = _no_beams(frame_count, ring.count)
    return Track(ring.name, ring.color, "ring_orbit", ring.closest, positions, beam_on, beam_end, outline)


# ---------------------------------------------------------------- deploy


SCATTER_TRIES = 20000


def scatter_points(scatter: Scatter, count: int, round_index: int, rounds: Rounds | None) -> Vec:
    """(count, 3) engine offsets of one round's scatter, sorted left to right.

    Round k uses seed + k, its box centre moved by k x advance and the box and gap scaled by
    scale^k. Points are drawn uniformly and kept when at least `gap` from every kept point
    (dart throwing); a box too small for `count` points is an error, not a looser gap.
    """
    scale = 1.0 if rounds is None else rounds.scale ** round_index
    advance = np.zeros(3) if rounds is None else np.array(rounds.advance) * round_index
    center = np.array(scatter.center) + advance
    width, depth, gap = scatter.width * scale, scatter.depth * scale, scatter.gap * scale
    rng = np.random.default_rng(scatter.seed + round_index)
    kept: list[np.ndarray] = []
    for _ in range(SCATTER_TRIES):
        candidate = center + np.array([rng.uniform(-width / 2, width / 2), 0.0, rng.uniform(-depth / 2, depth / 2)])
        if all(np.linalg.norm(candidate - point) >= gap for point in kept):
            kept.append(candidate)
            if len(kept) == count:
                break
    if len(kept) < count:
        raise SimulationError(f"scatter round {round_index + 1}: only {len(kept)} of {count} points fit "
                              f"{gap:g} apart in a {width:g} x {depth:g} box")
    rfu = np.array(sorted(kept, key=lambda point: point[0]))
    return rfu_to_engine(rfu)


def cloud_points(cloud: Cloud, count: int) -> Vec:
    """(count, 3) engine offsets of a cloud, in the order drawn (the deploy hands them out).

    Directions are uniform on the sphere and radii uniform in the shell's volume; a point is kept
    when it clears the front gap and the floor and lies at least `gap` from every kept point (dart
    throwing). A shell too small for `count` points is an error, not a looser gap.
    """
    rng = np.random.default_rng(cloud.seed)
    center = np.array(cloud.center)
    cos_gap = np.cos(np.radians(cloud.front_gap))
    inner, outer = cloud.radius_min ** 3, cloud.radius_max ** 3
    kept: list[np.ndarray] = []
    for _ in range(SCATTER_TRIES):
        direction = rng.normal(size=3)
        direction /= np.linalg.norm(direction)
        radius = (inner + rng.uniform() * (outer - inner)) ** (1.0 / 3.0)
        candidate = center + radius * direction  # [right, up, forward]
        if direction[2] > cos_gap or candidate[1] < cloud.floor:
            continue
        if all(np.linalg.norm(candidate - point) >= cloud.gap for point in kept):
            kept.append(candidate)
            if len(kept) == count:
                break
    if len(kept) < count:
        raise SimulationError(f"cloud: only {len(kept)} of {count} points fit {cloud.gap:g} apart in the shell "
                              f"{cloud.radius_min:g}-{cloud.radius_max:g} (front gap {cloud.front_gap:g} deg, "
                              f"floor {cloud.floor:g})")
    return rfu_to_engine(np.array(kept))


FORMATION_SAMPLES = 4096
CREEP = 0.5  # end tangent of a tour's turn, x its forward run: it rests nose forward, not backward


def formation_points(formation: Formation, count: int) -> np.ndarray:
    """(count, 3) [right, up, forward] points spaced evenly along the formation's superellipse."""
    angles = np.radians(formation.start_angle) + np.linspace(0.0, 2.0 * np.pi, FORMATION_SAMPLES, endpoint=False)
    power = 2.0 / formation.exponent
    cos, sin = np.cos(angles), np.sin(angles)
    shape = np.stack([formation.width / 2 * np.sign(cos) * np.abs(cos) ** power,
                      formation.height / 2 * np.sign(sin) * np.abs(sin) ** power], axis=1)
    steps = np.linalg.norm(np.roll(shape, -1, axis=0) - shape, axis=1)
    along = np.concatenate([[0.0], np.cumsum(steps)[:-1]])
    picks = np.searchsorted(along, (np.arange(count) + formation.offset) * steps.sum() / count)
    picks = np.minimum(picks, FORMATION_SAMPLES - 1)
    return np.array(formation.center) + np.column_stack([shape[picks], np.zeros(count)])


@dataclass(frozen=True)
class _Lap:
    arrive: int  # frame the member reaches its circle
    frames: int  # frames of the lap
    center: Vec  # [right, up, forward]
    radius: float
    u: Vec
    v: Vec
    start: float  # angle on the circle where the lap starts and ends
    way: int  # +1 / -1

    def point(self, angle: np.ndarray) -> np.ndarray:
        return self.center + self.radius * (np.cos(angle)[..., None] * self.u + np.sin(angle)[..., None] * self.v)


def _tour_laps(deploy: Deploy, anchors: Vec, paths: ScenePaths, frame_count: int) -> list[_Lap]:
    tour = deploy.slots.tour
    if deploy.move.frames is None:
        raise SimulationError(f"{deploy.name}: a tour needs a flight out of fixed length (curve or ease)")
    rng = np.random.default_rng(tour.seed)
    laps = []
    for member in range(deploy.count):
        arrive = deploy.launch_start + member * deploy.launch_stagger + deploy.move.frames
        for _ in range(SCATTER_TRIES):
            radius = rng.uniform(*tour.radius)
            lean, side = np.radians(rng.uniform(0.0, tour.tilt)), rng.uniform(0.0, 2.0 * np.pi)
            center = np.array(tour.center) + np.array([0.0, rng.uniform(-tour.height, tour.height), 0.0])
            if center[1] - radius * np.sin(lean) >= tour.floor:
                break
        else:
            raise SimulationError(f"{deploy.name} member {member}: no circle of the tour stays above the floor "
                                  f"{tour.floor:g}")
        normal = np.array([np.sin(lean) * np.cos(side), np.cos(lean), np.sin(lean) * np.sin(side)])
        way = 1 if rng.uniform() < 0.5 else -1
        frames = int(rng.integers(tour.lap[0], tour.lap[1] + 1))
        reference = np.array([0.0, 0.0, 1.0]) if abs(normal[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        u = normalize(np.cross(normal, reference))
        v = np.cross(normal, u)
        at = min(arrive, frame_count - 1)
        mount = rfu_to_engine(anchors[at, member] - paths.unit[at]) - center  # engine <-> rfu is its own inverse
        laps.append(_Lap(arrive, frames, center, radius, u, v, float(np.arctan2(mount @ v, mount @ u)), way))
    if tour.sync:
        end = max(lap.arrive + lap.frames for lap in laps)
        laps = [replace(lap, frames=end - lap.arrive) for lap in laps]
    return laps


def _hermite(start: Vec, start_tangent: Vec, end: Vec, end_tangent: Vec, u: np.ndarray) -> Vec:
    """Cubic Hermite points at parameters `u` (n,) -> (n, 3)."""
    u = u[:, None]
    u2, u3 = u * u, u * u * u
    return ((2 * u3 - 3 * u2 + 1) * start + (u3 - 2 * u2 + u) * start_tangent
            + (3 * u2 - 2 * u3) * end + (u3 - u2) * end_tangent)


def _lap_angle(lap: _Lap, frame: np.ndarray | float, circling: bool) -> np.ndarray:
    """Angle on the circle at `frame`: the lap start until arrival, then one lap (or on round and
    round with `circling`)."""
    progress = np.maximum((np.asarray(frame, dtype=float) - lap.arrive) / lap.frames, 0.0)
    if not circling:
        progress = np.minimum(progress, 1.0)
    return lap.start + lap.way * 2.0 * np.pi * progress


def _lap_velocity(lap: _Lap, angle: float) -> Vec:
    return lap.radius * (-np.sin(angle) * lap.u + np.cos(angle) * lap.v) * lap.way * 2 * np.pi / lap.frames


def _staging(place: Vec, tour: Tour) -> Vec:
    """The point behind (and out from) a place where a member turns round, kept above the floor."""
    back = tour.back
    radial = (place - np.array(tour.formation.center)) * np.array([1.0, 1.0, 0.0])
    outward = radial / np.linalg.norm(radial) if np.linalg.norm(radial) > 1e-9 else np.zeros(3)
    staging = place - np.array([0.0, 0.0, 1.0]) * back.behind + outward * back.out
    staging[1] = max(staging[1], tour.floor)
    return staging


def _tour_return(lap: _Lap, depart: int, place: Vec, tour: Tour, frames: np.ndarray, slide_start: int) -> Vec:
    """(frames, 3) [right, up, forward] path from leaving the circle on `depart`: on past the place
    to its turning point, round to a point just behind it, straight forward into it from
    `slide_start`. Waiting "behind": the turn ends at rest (still creeping forward at the very end,
    so it rests nose forward) and the slide is eased in and out. Waiting "orbit": the turn ends at
    the slide's speed and the slide eases out, so the member never stops. Tangents are speed x the
    piece's length in frames, so the speed carries over between the pieces."""
    back = tour.back
    flowing = back.wait == "orbit"
    forward = np.array([0.0, 0.0, 1.0])
    angle = float(_lap_angle(lap, depart, flowing))
    leave = lap.point(np.array(angle))
    velocity = _lap_velocity(lap, angle)
    speed = float(np.linalg.norm(velocity))
    staging = _staging(place, tour)
    entry = place - forward * back.insert
    turned = depart + back.away
    if slide_start < turned + back.turn:
        raise SimulationError(f"tour: a slide starts on frame {slide_start}, before its member is back "
                              f"(frame {turned + back.turn})")
    if flowing:
        turn_end = forward * 2.0 * back.insert / back.insert_frames * back.turn  # an eased-out slide's start speed
    else:
        turn_end = forward * CREEP * (back.behind - back.insert)
    away = _hermite(leave, velocity * back.away, staging, -forward * speed * back.away,
                    np.clip((frames - depart) / back.away, 0.0, 1.0))
    turn = _hermite(staging, -forward * speed * back.turn, entry, turn_end,
                    np.clip((frames - turned) / back.turn, 0.0, 1.0))
    t = np.clip((frames - slide_start) / back.insert_frames, 0.0, 1.0)[:, None]
    eased = 1.0 - (1.0 - t) ** 2 if flowing else t * t * (3.0 - 2.0 * t)
    slide = entry + (place - entry) * eased
    return np.where((frames >= slide_start)[:, None], slide, np.where((frames >= turned)[:, None], turn, away))


def _schedule_behind(laps: list[_Lap], formation: np.ndarray, back: TourReturn) -> tuple[Vec, list[int], list[int]]:
    """Places in formation order go to the members in the order they are back and aimed; each slide
    waits for the one before it by `gap` frames. Returns places, departures (lap ends), slide starts."""
    count = len(laps)
    ready = [lap.arrive + lap.frames + back.away + back.turn for lap in laps]
    places = np.empty_like(formation)
    slide_starts = [0] * count
    previous = max(ready) - back.gap if back.together else None
    for rank, member in enumerate(sorted(range(count), key=lambda m: (ready[m], m))):
        start = ready[member] if previous is None else max(ready[member], previous + back.gap)
        places[member] = formation[rank]
        slide_starts[member] = start
        previous = start
    return places, [lap.arrive + lap.frames for lap in laps], slide_starts


def _schedule_orbit(laps: list[_Lap], formation: np.ndarray, tour: Tour) -> tuple[Vec, list[int], list[int]]:
    """Places in formation order, `gap` frames apart, each taken by the member that has done its
    first lap and, when it has to leave, is nearest the place's turning point; the others keep
    circling. Returns places, departures, slide starts."""
    back = tour.back
    lead = back.away + back.turn
    free = {member: lap.arrive + lap.frames for member, lap in enumerate(laps)}
    places = np.empty_like(formation)
    departs = [0] * len(laps)
    slide_starts = [0] * len(laps)
    previous = None
    for rank, place in enumerate(formation):
        soonest = min(free.values()) + lead
        slide = soonest if previous is None else max(previous + back.gap, soonest)
        depart = slide - lead
        staging = _staging(place, tour)
        member = min((m for m, ready in free.items() if ready <= depart),
                     key=lambda m: (float(np.linalg.norm(laps[m].point(_lap_angle(laps[m], depart, True)) - staging)), m))
        places[member] = place
        departs[member] = depart
        slide_starts[member] = slide
        del free[member]
        previous = slide
    return places, departs, slide_starts


def _tour_offsets(deploy: Deploy, anchors: Vec, paths: ScenePaths, frame_count: int) -> Vec:
    """(frames, members, 3) engine offsets from the unit: the lap start until arrival, the lap (and
    more laps while waiting on the circle), then the way into the formation (_tour_return)."""
    tour = deploy.slots.tour
    laps = _tour_laps(deploy, anchors, paths, frame_count)
    formation = formation_points(tour.formation, deploy.count)
    circling = tour.back.wait == "orbit"
    if circling:
        places, departs, slide_starts = _schedule_orbit(laps, formation, tour)
    else:
        places, departs, slide_starts = _schedule_behind(laps, formation, tour.back)
    frames = np.arange(frame_count, dtype=float)
    offsets = np.empty((frame_count, deploy.count, 3))
    for member, lap in enumerate(laps):
        track = lap.point(_lap_angle(lap, frames, circling))
        coming = _tour_return(lap, departs[member], places[member], tour, frames, slide_starts[member])
        offsets[:, member] = np.where((frames > departs[member])[:, None], coming, track)
    return rfu_to_engine(offsets)


def _slot_heading(slot: Vec, arrive: int, frame_count: int, who: str) -> Vec:
    """(frames, 3) the slot's own direction of motion when the member arrives (a curve's end tangent)."""
    at = min(max(arrive, 0), frame_count - 2)
    step = slot[at + 1] - slot[at]
    length = float(np.linalg.norm(step))
    if length < 1e-9:
        raise SimulationError(f"{who}: the slot stands still on frame {at}, so 'toward': 'slot' has no direction")
    return np.broadcast_to(step / length, (frame_count, 3))


def min_cost_assignment(cost: np.ndarray) -> np.ndarray:
    """Hungarian method on a square cost matrix: the column given to each row, minimum total cost."""
    n = len(cost)
    row_pot, col_pot = np.zeros(n + 1), np.zeros(n + 1)
    owner = np.zeros(n + 1, dtype=int)  # owner[column] = row (1-based); column 0 is the free slot
    way = np.zeros(n + 1, dtype=int)
    for row in range(1, n + 1):
        owner[0] = row
        column = 0
        best = np.full(n + 1, np.inf)
        used = np.zeros(n + 1, dtype=bool)
        while owner[column] != 0:
            used[column] = True
            current = owner[column]
            free = np.flatnonzero(~used[1:]) + 1
            reduced = cost[current - 1, free - 1] - row_pot[current] - col_pot[free]
            better = reduced < best[free]
            best[free[better]] = reduced[better]
            way[free[better]] = column
            step = best[free].min()
            nxt = free[np.argmin(best[free])]
            row_pot[owner[used]] += step
            col_pot[used] -= step
            best[~used] -= step
            column = nxt
        while column != 0:
            previous = way[column]
            owner[column] = owner[previous]
            column = previous
    assignment = np.empty(n, dtype=int)
    assignment[owner[1:] - 1] = np.arange(n)
    return assignment


def shortest_handout(previous: Vec, points: Vec) -> Vec:
    """Reorder `points` so the members' moves from `previous` are as short as possible together
    (minimum sum of squared distances, which also keeps the longest move down)."""
    cost = np.sum((previous[:, None, :] - points[None, :, :]) ** 2, axis=-1)
    return points[min_cost_assignment(cost)]


def _round_points(scatter: Scatter, count: int, rounds: Rounds) -> list[Vec]:
    """Each round's scatter: the first handed out left to right, the next ones by shortest moves."""
    points = [scatter_points(scatter, count, 0, rounds)]
    for round_index in range(1, rounds.count):
        points.append(shortest_handout(points[-1], scatter_points(scatter, count, round_index, rounds)))
    return points


def _slot_offsets(slots: Slots, count: int, frame_count: int) -> Vec:
    """(frames, members, 3) slot offsets from what the slots are around (ring spin included); a
    scatter gives its first round; a path gives its bones on every frame."""
    if slots.path is not None:
        return rfu_to_engine(slots.path.positions[:frame_count])
    if slots.points is not None:
        return np.broadcast_to(rfu_to_engine(slots.points), (frame_count, count, 3)).copy()
    if slots.scatter is not None:
        return np.broadcast_to(scatter_points(slots.scatter, count, 0, None), (frame_count, count, 3)).copy()
    if slots.cloud is not None:
        return np.broadcast_to(cloud_points(slots.cloud, count), (frame_count, count, 3)).copy()
    ring = slots.ring
    start, end = ring.arc
    if count == 1:
        base = np.array([(start + end) / 2.0])
    elif end - start >= 360.0:
        base = start + 360.0 * np.arange(count) / count
    else:
        base = np.linspace(start, end, count)
    frames = np.arange(frame_count, dtype=float)
    angle = np.radians(base[None, :] + ring.spin * frames[:, None])[..., None]
    second = ENGINE_FORWARD if ring.plane == "horizontal" else ENGINE_UP
    return rfu_to_engine(ring.center) + ring.radius * (np.sin(angle) * ENGINE_RIGHT + np.cos(angle) * second)


def _member_slots(slots: Slots, offsets: Vec, paths: ScenePaths, launch: int) -> Vec:
    """World slot of one member per frame: following its reference, or pinned where it was at launch.

    Slots on the model (around a member's own anchor) are placed on the turned model. Slots around
    'start' are fixed in the world from where the unit stood at frame 0, so a group launched over
    several frames still lands on exactly the shape given (a straight line stays straight).
    """
    pinned = min(launch, len(offsets) - 1)
    if slots.on_model:
        path = paths.mounted(offsets[0])  # an anchor-relative slot is one fixed point on the model
        return path if slots.follow else np.broadcast_to(path[pinned], path.shape).copy()
    if slots.around == "start":
        return paths.unit[0] + offsets
    reference = paths.unit if slots.around == "unit" else paths.enemy
    if slots.follow:
        return reference + offsets
    return reference[pinned] + offsets


@dataclass(frozen=True)
class _Leg:
    """Per-member constants of one flight: curve tangents that depend on the member."""

    start_dir: Vec | None  # curve start tangent (unit vector)
    end_dir: Vec | None  # (frames, 3) curve end tangent when it is a direction (a bone axis turns with the model)


def _leg(move: Move, member: int, nose: Vec | None, paths: ScenePaths, leave: int) -> _Leg:
    """Tangents of a flight leaving on frame `leave`; bone axes are taken as the model is turned."""
    if move.model != "curve":
        return _Leg(None, None)
    if move.start_path is not None:
        # An animated mount: its bone axis as it is when the member leaves.
        start_dir = paths.body[leave] @ rfu_to_engine(move.start_path[leave, member])
    elif move.start_dirs is not None:
        start_dir = rfu_to_engine(move.start_dirs[member])
        if move.start_mounted:
            start_dir = paths.body[leave] @ start_dir
    else:
        if nose is None:
            raise SimulationError(f"member {member}: return curve starts from its nose, but it never moved or fired")
        start_dir = nose if move.start_nose == "ahead" else -nose
    end_dir = None
    if move.end_path is not None:
        end_dir = paths.mounted_dir_path(rfu_to_engine(move.end_path))[:, member]
    elif move.end_dirs is not None:
        direction = rfu_to_engine(move.end_dirs[member])
        if move.end_mounted:
            end_dir = paths.mounted_dir(direction)
        else:
            end_dir = np.broadcast_to(direction, (len(paths.unit), 3))
    return _Leg(start_dir, end_dir)


class _Mover:
    """One member's flight toward a (possibly moving) target with one move model."""

    def __init__(self, move: Move, position: Vec, leg: _Leg, enemy: Vec | None, group_heading: Vec | None) -> None:
        self.move = move
        self.position = position.copy()
        self.heading = None if move.launch_dir is None else normalize(rfu_to_engine(move.launch_dir))
        self.leg = leg
        self.enemy = enemy  # (frames, 3) enemy path for curves that end toward the enemy
        self.group_heading = group_heading  # for curves that end toward 'heading'
        self.leave_frame = 0
        self.leave_position = position.copy()

    def leave(self, frame: int) -> None:
        self.leave_frame = frame
        self.leave_position = self.position.copy()

    def _curve(self, frame: int, target: Vec) -> bool:
        """Cubic Hermite from the leave point to the target, eased in time.

        Start tangent = start direction x start_strength (the member first moves that way); end
        tangent = toward the enemy / the group's heading to it / forward / a bone axis x
        end_strength (the way it arrives). Larger strengths swing wider; a start pointing away from
        the target dips and loops back.
        """
        move = self.move
        t = (frame - self.leave_frame) / move.frames
        u = float(smoothstep(t))
        if self.leg.end_dir is not None:
            end_dir = self.leg.end_dir[frame]
        elif move.end_toward == "enemy":
            end_dir = normalize(self.enemy[frame] - target)
        elif move.end_toward == "heading":
            end_dir = self.group_heading
        else:
            end_dir = ENGINE_FORWARD
        m0 = self.leg.start_dir * move.start_strength
        m1 = end_dir * move.end_strength
        u2, u3 = u * u, u * u * u
        self.position = ((2 * u3 - 3 * u2 + 1) * self.leave_position + (u3 - 2 * u2 + u) * m0
                         + (3 * u2 - 2 * u3) * target + (u3 - u2) * m1)
        return t >= 1.0

    def step(self, frame: int, target: Vec) -> bool:
        """Advance one frame; True once the member sits on the target."""
        move = self.move
        if move.model == "curve":
            return self._curve(frame, target)
        if move.model == "ease":
            # Leaves on `leave_frame` (t = 0) and sits on the target exactly `frames` frames later.
            t = (frame - self.leave_frame) / move.frames
            self.position = self.leave_position + (target - self.leave_position) * smoothstep(t)
            return t >= 1.0
        offset = target - self.position
        distance = float(np.linalg.norm(offset))
        if distance <= move.speed:
            self.position = target.copy()
            return True
        if move.model == "speed":
            self.position = self.position + offset / distance * move.speed
            return False
        # Homing: move along the heading first, then turn toward the target by at most `turn`.
        self.position = self.position + self.heading * move.speed
        remaining = target - self.position
        if np.linalg.norm(remaining) > 1e-9:
            self.heading = turn_toward(self.heading, normalize(remaining), np.radians(move.turn))
        return False


class _BeamAim:
    """Beam end per frame; with aim 'shot_start' / 'parallel' (and target 'nose') the direction is
    locked when each beam starts.

    'parallel' takes the group's heading (the unit's level heading to the enemy when the group
    starts launching) instead of each member's own line to it: every member fires a level line in
    the same direction, side by side toward the enemy (a barrier), instead of meeting at it. A
    sweep then turns the direction about the vertical: + yaw toward the player's right (-X), so the
    turn is rot_y by -yaw. A beam pointing down stops at the ground (height 0).
    """

    def __init__(self, beam: Beam, enemy: Vec | None, group_heading: Vec | None, who: str) -> None:
        self.beam = beam
        self.enemy = enemy
        self.group_heading = group_heading  # for aim 'parallel'
        self.who = who  # "<group> member <n>", for error messages
        self.locked: tuple[Vec, float] | None = None

    def _toward_enemy(self, frame: int, position: Vec) -> tuple[Vec, float]:
        offset = self.enemy[frame] - position
        distance = float(np.linalg.norm(offset))
        if distance <= 1e-9:
            return ENGINE_FORWARD, 0.0
        return offset / distance, min(self.beam.length, distance)

    def _aim(self, frame: int, position: Vec, shot_time: int, nose: Vec | None) -> tuple[Vec, float]:
        beam = self.beam
        if beam.target == "dir":
            return rfu_to_engine(beam.direction), beam.length
        if beam.target == "forward":
            return ENGINE_FORWARD, beam.length
        if beam.aim == "track":
            return self._toward_enemy(frame, position)
        if shot_time == 0 or self.locked is None:
            if beam.target == "nose":
                if nose is None:
                    raise SimulationError(f"{self.who}, frame {frame}: a beam along its nose starts before it ever flew")
                self.locked = (nose.copy(), beam.length)
            elif beam.aim == "parallel":
                self.locked = (self.group_heading, beam.length)
            else:
                self.locked = self._toward_enemy(frame, position)
        return self.locked

    def end(self, frame: int, position: Vec, shot_time: int, nose: Vec | None) -> Vec:
        """`shot_time` = frames since the current beam started; `nose` = where the member points now."""
        direction, length = self._aim(frame, position, shot_time, nose)
        sweep = self.beam.sweep
        if sweep is not None:
            # Turning frames are delay .. delay + frames - 1; the last of them is at the full yaw.
            progress = min(max((shot_time - sweep.delay + 1) / sweep.frames, 0.0), 1.0)
            direction = rot_y(direction, -np.radians(sweep.yaw * progress))
        if direction[1] < 0.0:
            if position[1] < 0.0:
                raise SimulationError(f"{self.who}, frame {frame}: a beam starts under the ground "
                                      f"(height {position[1]:.2f})")
            length = min(length, position[1] / -direction[1])
        return position + direction * length


def _group_heading(deploy: Deploy, paths: ScenePaths, frame_count: int) -> Vec | None:
    """The unit's level heading to the enemy when the group starts launching, shared by every member
    (curves that end toward 'heading', beams with aim 'parallel'); None when nothing uses it."""
    moves = (deploy.move, deploy.return_move)
    uses = (deploy.beam is not None and deploy.beam.aim == "parallel") or any(
        move is not None and move.end_toward == "heading" for move in moves)
    if not uses:
        return None
    return enemy_heading(paths.unit, paths.enemy, min(deploy.launch_start, frame_count - 1))


def _deploy_member(
    deploy: Deploy, paths: ScenePaths, member: int, anchor: Vec, round_slots: list[Vec], launch: int,
    frame_count: int, group_heading: Vec | None,
) -> tuple[Vec, np.ndarray, Vec, np.ndarray, np.ndarray, int]:
    """Phases: docked -> out -> hold (beams) [-> shift -> hold ...] -> back [-> dock] -> home, or the
    last hold -> gone (NaN) with 'vanish'.

    `anchor` and each of `round_slots` (one per round) are world paths (frames, 3). Between rounds
    the member strafes ('shift', straight and eased over rounds.frames) keeping its nose. With a
    dock flip the flight back ends at a pre-dock point `approach` out along the docked direction
    and the 'dock' phase slides straight in. Returns positions, beam mask, beam ends, the active
    mask (not idle), the strafing mask and the frame it docked again (-1 if it did not).
    """
    positions = np.empty((frame_count, 3))
    beam_on = np.zeros(frame_count, dtype=bool)
    beam_end = np.zeros((frame_count, 3))
    active = np.zeros(frame_count, dtype=bool)
    strafing = np.zeros(frame_count, dtype=bool)
    round_index = 0
    aim = None
    if deploy.beam is not None:
        aim = _BeamAim(deploy.beam, paths.enemy, group_heading, f"{deploy.name} member {member}")
    out_leg = _leg(deploy.move, member, None, paths, min(launch, frame_count - 1))
    if deploy.move.end_toward == "slot":
        out_leg = _Leg(out_leg.start_dir, _slot_heading(round_slots[0], launch + deploy.move.frames, frame_count,
                                                        f"{deploy.name} member {member}"))
    mover = _Mover(deploy.move, anchor[0], out_leg, paths.enemy, group_heading)
    flip = deploy.dock_flip
    home_target = anchor
    if flip is not None:
        home_target = anchor + _docked_dirs(flip, member, paths) * flip.approach
    phase = "docked"
    arrived = hold_end = docked_again = dock_start = -1
    nose = None  # last known nose: beam direction while firing, else the last step's direction
    for frame in range(frame_count):
        if phase == "docked" and frame >= launch:
            phase = "out"
            mover.position = anchor[frame].copy()
            mover.leave(frame)
        if phase == "out" and mover.step(frame, round_slots[0][frame]):
            phase = "hold"
            arrived = frame
            hold_end = -1 if deploy.hold is None else frame + deploy.hold
        elif phase == "hold":
            mover.position = round_slots[round_index][frame].copy()
            if hold_end >= 0 and frame >= hold_end:
                if round_index + 1 < len(round_slots):
                    phase = "shift"
                    round_index += 1
                    shift = Move("ease", deploy.rounds.frames, None, None, None)
                    mover = _Mover(shift, mover.position, _Leg(None, None), paths.enemy, group_heading)
                    mover.leave(frame)
                elif deploy.after_hold == "vanish":
                    phase = "gone"
                else:
                    phase = "back"
                    leg = _leg(deploy.return_move, member, nose, paths, frame)
                    mover = _Mover(deploy.return_move, mover.position, leg, paths.enemy, group_heading)
                    mover.leave(frame)
        if phase == "shift" and mover.step(frame, round_slots[round_index][frame]):
            phase = "hold"
            arrived = frame
            hold_end = frame + deploy.hold
        if phase == "back" and mover.step(frame, home_target[frame]):
            if flip is None:
                phase = "home"
                docked_again = frame
            else:
                phase = "dock"
                dock_start = frame
        elif phase == "dock":
            t = (frame - dock_start) / flip.frames
            mover.position = home_target[frame] + (anchor[frame] - home_target[frame]) * smoothstep(t)
            if t >= 1.0:
                phase = "home"
                docked_again = frame
        if phase in ("docked", "home"):
            mover.position = anchor[frame].copy()
        if phase == "gone":
            positions[frame] = np.nan
            continue
        positions[frame] = mover.position
        active[frame] = phase in ("out", "hold", "shift", "back", "dock")
        strafing[frame] = phase == "shift"
        if phase == "hold" and aim is not None:
            shot_time = deploy.beam.shot_time(frame - arrived)
            if shot_time is not None:
                beam_on[frame] = True
                beam_end[frame] = aim.end(frame, mover.position, shot_time, nose)
        if beam_on[frame]:
            nose = normalize(beam_end[frame] - positions[frame])
        elif (frame > 0 and active[frame] and active[frame - 1] and not strafing[frame]
              and np.linalg.norm(positions[frame] - positions[frame - 1]) > STILL):
            # Only its own flight sets the nose; being carried on a moving mount while docked, or
            # strafing between rounds, does not.
            nose = normalize(positions[frame] - positions[frame - 1])
    return positions, beam_on, beam_end, active, strafing, docked_again


def _docked_dirs(flip: DockFlip, member: int, paths: ScenePaths) -> Vec:
    """(frames, 3) world direction of one member's docked nose (its mount axis, turning with the model)."""
    if flip.dir_path is not None:
        return paths.mounted_dir_path(rfu_to_engine(flip.dir_path))[:, member]
    return paths.mounted_dir(normalize(rfu_to_engine(flip.dirs[member])))


def _dock_flip(facing: Vec, flip: DockFlip, member: int, docked_again: int, paths: ScenePaths) -> None:
    """Turn the nose to the docked direction over the last `lead + frames` frames before docking.

    The part leaves nose first along its mount axis and flies back nose first, so without this it
    would dock backwards. The half turn is a forward somersault (geometry.flip_over_top), starting
    `lead` frames before the straight slide in.
    """
    if docked_again < 0:
        return
    window = flip.lead + flip.frames
    first = docked_again - window
    base = facing[first - 1] if np.isfinite(facing[first - 1, 0]) else facing[first]
    targets = _docked_dirs(flip, member, paths)
    for step, frame in enumerate(range(first, docked_again)):
        facing[frame] = flip_over_top(base, targets[frame], float(smoothstep((step + 1) / window)))


def _member_facing(positions: Vec, beam_on: np.ndarray, beam_end: Vec, active: np.ndarray, carrier: Vec,
                   strafing: np.ndarray) -> Vec:
    """Nose direction per frame: toward the beam end while firing, else the way it moves.

    Movement is measured against `carrier` (the unit's path for members that ride with the unit),
    so a member carried along while holding keeps its nose. A member that stands still without
    firing, or strafes between rounds, keeps its last direction; frames before the first known
    direction take the first one.
    """
    frame_count = len(positions)
    relative = positions - carrier
    facing = np.full((frame_count, 3), np.nan)
    last = None
    for frame in range(frame_count):
        if not active[frame]:
            continue
        if strafing[frame] and last is not None:
            facing[frame] = last
            continue
        if beam_on[frame]:
            direction = beam_end[frame] - positions[frame]
        else:
            ahead = relative[min(frame + 1, frame_count - 1)] - relative[frame]
            behind = relative[frame] - relative[max(frame - 1, 0)]
            direction = ahead if np.linalg.norm(ahead) > STILL else behind
        if np.linalg.norm(direction) > STILL:
            last = direction / np.linalg.norm(direction)
        if last is not None:
            facing[frame] = last
    known = np.flatnonzero(np.isfinite(facing[:, 0]))
    if len(known):
        facing[active & ~np.isfinite(facing[:, 0])] = facing[known[0]]
    return facing


def _deploy_track(deploy: Deploy, paths: ScenePaths, frame_count: int) -> Track:
    # (frames, members, 3): mounts turn with the model, and move with it when it is animated.
    if deploy.anchor_path is not None:
        anchors = paths.mounted_path(rfu_to_engine(deploy.anchor_path.positions))
    else:
        anchors = paths.mounted(rfu_to_engine(deploy.anchors))
    if deploy.rounds is None:
        if deploy.slots.tour is not None:
            offsets = _tour_offsets(deploy, anchors, paths, frame_count)
        else:
            offsets = _slot_offsets(deploy.slots, deploy.count, frame_count)
        if deploy.slots.cloud is not None:
            # Cloud points go to the members whose mounts (at the group's first launch) are nearest.
            start = min(deploy.launch_start, frame_count - 1)
            order = min_cost_assignment(np.sum(
                (anchors[start, :, None, :] - paths.unit[start] - offsets[0][None, :, :]) ** 2, axis=-1))
            offsets = offsets[:, order]
        round_offsets = [offsets]
    else:
        shape = (frame_count, deploy.count, 3)
        round_offsets = [np.broadcast_to(points, shape)
                         for points in _round_points(deploy.slots.scatter, deploy.count, deploy.rounds)]
    positions = np.empty((frame_count, deploy.count, 3))
    beam_on = np.zeros((frame_count, deploy.count), dtype=bool)
    beam_end = np.zeros((frame_count, deploy.count, 3))
    active = np.zeros((frame_count, deploy.count), dtype=bool)
    facing = np.full((frame_count, deploy.count, 3), np.nan)
    group_heading = _group_heading(deploy, paths, frame_count)
    carrier = paths.unit if deploy.slots.follow and deploy.slots.around == "unit" else np.zeros_like(paths.unit)
    for member in range(deploy.count):
        launch = deploy.launch_start + member * deploy.launch_stagger
        round_slots = [_member_slots(deploy.slots, offsets[:, member], paths, launch) for offsets in round_offsets]
        result = _deploy_member(deploy, paths, member, anchors[:, member], round_slots, launch, frame_count,
                                group_heading)
        positions[:, member], beam_on[:, member], beam_end[:, member], active[:, member], strafing, docked = result
        facing[:, member] = _member_facing(positions[:, member], beam_on[:, member], beam_end[:, member],
                                           active[:, member], carrier, strafing)
        if deploy.dock_flip is not None:
            _dock_flip(facing[:, member], deploy.dock_flip, member, docked, paths)
    jet_on = active & np.isfinite(facing[..., 0])
    return Track(deploy.name, deploy.color, "deploy", deploy.closest, positions, beam_on, beam_end, None,
                 jet=deploy.jet, jet_on=jet_on if deploy.jet is not None else None,
                 facing=facing if deploy.jet is not None else None,
                 blast=None if deploy.beam is None else deploy.beam.blast)


# ---------------------------------------------------------------- keyframes


def _catmull_rom(points: Vec, segment: np.ndarray, u: np.ndarray) -> Vec:
    """Uniform Catmull-Rom through the keys; the end keys repeat so the curve starts and stops on them."""
    last = len(points) - 1
    p0 = points[np.clip(segment - 1, 0, last)]
    p1 = points[segment]
    p2 = points[np.clip(segment + 1, 0, last)]
    p3 = points[np.clip(segment + 2, 0, last)]
    u = u[:, None]
    return 0.5 * (
        2.0 * p1
        + (p2 - p0) * u
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u**2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * u**3
    )


def _keyframe_track(group: Keyframes, paths: ScenePaths, frame_count: int) -> Track:
    """Hand-authored member paths in the unit's frame (they ride with the unit)."""
    positions = np.empty((frame_count, len(group.members), 3))
    for member, keys in enumerate(group.members):
        positions[:, member] = paths.unit + interpolate_keys(keys, group.interp, frame_count)
    beam_on, beam_end = _no_beams(frame_count, len(group.members))
    return Track(group.name, group.color, "keyframes", group.closest, positions, beam_on, beam_end, None)
