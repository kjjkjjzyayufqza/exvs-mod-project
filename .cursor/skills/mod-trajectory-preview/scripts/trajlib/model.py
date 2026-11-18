"""Spec data: what a validated preview spec holds (built by spec.py, read by the patterns,
views and export).

Points are [right, up, forward] relative to the unit's feet; angles are degrees; time is frames.
"""

from __future__ import annotations

from dataclasses import dataclass

Point = tuple[float, float, float]


class SpecError(ValueError):
    """The spec file is invalid; the message names the JSON path."""


@dataclass(frozen=True)
class Motion:
    """An offset over time: [frame, [right, up, forward]] keys, blended linear / ease / spline / monotone."""

    interp: str
    keys: tuple[tuple[int, Point], ...]


@dataclass(frozen=True)
class BodySpin:
    """A motion clip turning the unit's model (a flip, a roll) about `axis` through `pivot`.

    It turns the skeleton and everything mounted on it (anchors, static members, bone axes used
    by curves and dock flips). The unit's own transform does not turn: slots, rings, keyframes and
    the facing arrow keep following only `unit_motion`, as projectiles follow a unit in game.
    """

    axis: Point  # unit vector, [right, up, forward]
    pivot: Point  # [right, up, forward] from the feet
    interp: str
    keys: tuple[tuple[int, float], ...]  # [frame, degrees]; + = clockwise looking along the axis


@dataclass(frozen=True)
class Movement:
    """How the unit, its model and the enemy move in one option."""

    unit_motion: Motion | None
    body_spin: BodySpin | None
    enemy_motion: Motion | None


@dataclass(frozen=True)
class Scene:
    fps: int
    unit_height: float
    facing_height: float
    facing_length: float
    enemy: Point | None
    skeleton: tuple[tuple[Point, Point], ...] | None  # bone segments drawn as the unit's body
    unit_motion: Motion | None  # the unit's offset from its start; it keeps facing forward
    body_spin: BodySpin | None  # the model turning inside the unit's transform
    enemy_motion: Motion | None  # the enemy's offset from scene.enemy


@dataclass(frozen=True)
class Figure:
    columns: str
    views: tuple[str, ...]
    frames: tuple[int, ...]
    option: str | None
    trail: int
    stat_frames: int
    arrow_scale: float
    extent: float | str  # a number, "auto" (fit each column) or "shared" (one fit for all columns)
    panel_inches: float
    dpi: int
    column_title: str
    view_titles: dict[str, str]
    stats_line: str


@dataclass(frozen=True)
class RingOrbit:
    name: str
    color: str
    closest: bool
    hub: tuple[float, float, float]
    radius: float
    tilt: float
    turn: float
    count: int
    spacing: float | None
    node: float
    precession: float
    floor_clearance: float | None


@dataclass(frozen=True)
class SlotRing:
    center: tuple[float, float, float]
    radius: float
    plane: str
    arc: tuple[float, float]
    spin: float


@dataclass(frozen=True)
class Scatter:
    """Seeded random points on one level: inside a `width` (left-right) x `depth` (forward) box
    centred on `center` (its height is the level), at least `gap` apart, handed out left to right
    in member order. The same seed always gives the same points."""

    center: Point
    width: float
    depth: float
    gap: float
    seed: int


@dataclass(frozen=True)
class Slots:
    around: str
    points: tuple[tuple[float, float, float], ...] | None
    ring: SlotRing | None
    # True: the slot moves with what it is around (the unit or the enemy) the whole time.
    # False: the slot is placed where that reference was at the member's launch and stays there.
    follow: bool
    # Points on the model (slots around a member's own anchor): they turn with scene.body_spin.
    on_model: bool = False
    scatter: Scatter | None = None


@dataclass(frozen=True)
class Rounds:
    """Hold (and beam) again at new places: after each hold the members strafe, keeping their aim,
    over `frames` frames to a fresh scatter (seed + round number), whose centre moves by `advance`
    and whose box is scaled by `scale` every round. `count` includes the first round."""

    count: int
    frames: int
    advance: Point
    scale: float


@dataclass(frozen=True)
class Move:
    model: str
    frames: int | None
    speed: float | None
    turn: float | None
    launch_dir: tuple[float, float, float] | None
    # curve only. Start tangent: per-member directions (a bone axis or a fixed direction, unit
    # vectors in [right, up, forward]) or the member's nose when it leaves ("ahead" / "reverse").
    # End tangent: toward the enemy / its heading / forward, or per-member directions (bone axes or
    # one fixed direction).
    start_dirs: tuple[Point, ...] | None = None
    start_mounted: bool = False  # start_dirs are bone axes: they turn with scene.body_spin
    start_nose: str | None = None
    start_strength: float | None = None
    end_toward: str | None = None
    end_dirs: tuple[Point, ...] | None = None
    end_mounted: bool = False  # end_dirs are bone axes: they turn with scene.body_spin
    end_strength: float | None = None


@dataclass(frozen=True)
class Sweep:
    """Turn of the beam about the vertical inside each beam: none for `delay` frames, then a steady
    turn of `yaw` degrees over the next `frames` frames, the last of them at the full yaw
    (+ = toward the player's right), then held."""

    delay: int
    frames: int
    yaw: float


@dataclass(frozen=True)
class Beam:
    start: int
    frames: int
    target: str
    length: float
    shots: int  # beams fired one after another
    every: int | None  # frames from one beam start to the next; None for a single shot
    # target: "enemy", "forward" (the unit's facing), "nose" (the way the member points when the beam
    # starts) or "dir" (`direction`, fixed in the unit's frame, e.g. diagonally forward and down)
    # target "enemy": "track" (every frame), "shot_start" (locked when each beam starts) or "parallel"
    # (the group's level heading to the enemy: beams run side by side, not to one point)
    aim: str | None
    sweep: Sweep | None
    direction: Point | None  # target "dir" only: unit vector, [right, up, forward]
    blast: float | None  # radius of the explosion where the beam meets the ground; None = none

    def last_frame(self) -> int:
        """Frames after arrival when the last beam ends (exclusive)."""
        return self.start + (self.shots - 1) * (self.every or 0) + self.frames

    def shot_time(self, since: int) -> int | None:
        """Frames since the current beam started, `since` frames after arrival; None while no beam is on."""
        offset = since - self.start
        if offset < 0:
            return None
        period = self.every or self.frames
        index = offset // period
        time = offset - index * period
        if index >= self.shots or time >= self.frames:
            return None
        return time

    def is_on(self, since: int) -> bool:
        return self.shot_time(since) is not None


@dataclass(frozen=True)
class Jet:
    """Tail jet: starts `start` behind the member point (the tail bone) and is `length` long.

    `body` draws the part itself from the tail to `body` ahead of the member point along its nose
    (0 = do not draw it), so its orientation (and a flip) is visible.
    """

    start: float
    length: float
    body: float


@dataclass(frozen=True)
class DockFlip:
    """End of the flight back: the return move ends `approach` out from the mount along the docked
    direction, then the member slides straight in over `frames` frames while its nose turns half
    way round to the docked direction (it left nose first, so it comes back tail first)."""

    frames: int
    approach: float
    lead: int  # the flip starts this many frames before the slide (still on the flight back)
    dirs: tuple[Point, ...]  # per member docked nose direction, unit vectors in [right, up, forward]


@dataclass(frozen=True)
class Deploy:
    name: str
    color: str
    closest: bool
    count: int
    anchors: tuple[tuple[float, float, float], ...]
    slots: Slots
    launch_start: int
    launch_stagger: int
    move: Move
    hold: int | None
    after_hold: str | None
    beam: Beam | None
    jet: Jet | None
    return_move: Move | None  # flight back to the anchor; set exactly when after_hold is "return"
    dock_flip: DockFlip | None  # nose flip at the end of the flight back
    rounds: Rounds | None  # hold + beams again at fresh scatter places (scatter slots only)


@dataclass(frozen=True)
class Keyframes:
    name: str
    color: str
    closest: bool
    interp: str
    members: tuple[tuple[tuple[int, tuple[float, float, float]], ...], ...]


@dataclass(frozen=True)
class Static:
    """Members that stay where they are (parked bits, mounted funnels nobody uses)."""

    name: str
    color: str
    closest: bool
    points: tuple[Point, ...]


Group = RingOrbit | Deploy | Keyframes | Static


@dataclass(frozen=True)
class Option:
    key: str
    label: str
    groups: tuple[Group, ...]
    events: tuple[tuple[int, str], ...]  # timeline notes (input, ammo); shown by the HTML player
    movement: Movement  # the option's own, or the scene's unit_motion / body_spin / enemy_motion


@dataclass(frozen=True)
class Spec:
    title: str
    subtitle: str
    scene: Scene
    figure: Figure
    options: tuple[Option, ...]

    def option(self, key: str) -> Option:
        for option in self.options:
            if option.key == key:
                return option
        raise SpecError(f"figure.option: no option {key!r}")

    def shown_options(self) -> tuple[Option, ...]:
        if self.figure.columns == "options":
            return self.options
        return (self.option(self.figure.option or ""),)
