"""Load and validate a trajectory preview spec (JSON).

Validation is strict: a missing key, an unknown key, a wrong type or an inconsistent value raises
SpecError naming the JSON path. Nothing is filled in silently; the templates show every key.
Points are [right, up, forward] relative to the unit's feet; angles are degrees; time is frames.
"""

from __future__ import annotations

import json
import math
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

from .model import (
    Beam,
    BodySpin,
    BonePath,
    Cloud,
    Deploy,
    DockFlip,
    Figure,
    Formation,
    Group,
    Jet,
    Keyframes,
    Motion,
    Move,
    Movement,
    Option,
    Point,
    RingOrbit,
    Rounds,
    Scatter,
    Scene,
    SlotRing,
    Slots,
    Spec,
    SpecError,
    Static,
    Sweep,
    Tour,
    TourReturn,
)

VIEWS = ("chase", "ground", "air", "top", "side")
COLUMNS = ("options", "frames")
INTERPS = ("linear", "ease", "spline", "monotone")


class _Node:
    """One JSON object being read; `close()` rejects keys nobody asked for."""

    def __init__(self, data: Any, path: str) -> None:
        if not isinstance(data, dict):
            raise SpecError(f"{path}: expected an object")
        self.data = data
        self.path = path
        self.used: set[str] = set()

    def raw(self, key: str) -> Any:
        if key not in self.data:
            raise SpecError(f"{self.path}.{key}: missing")
        self.used.add(key)
        return self.data[key]

    def where(self, key: str) -> str:
        return f"{self.path}.{key}"

    def child(self, key: str) -> _Node:
        return _Node(self.raw(key), self.where(key))

    def text(self, key: str) -> str:
        value = self.raw(key)
        if not isinstance(value, str):
            raise SpecError(f"{self.where(key)}: expected a string")
        return value

    def flag(self, key: str) -> bool:
        value = self.raw(key)
        if not isinstance(value, bool):
            raise SpecError(f"{self.where(key)}: expected true or false")
        return value

    def number(self, key: str, minimum: float | None = None, above: float | None = None) -> float:
        return _number(self.raw(key), self.where(key), minimum, above)

    def integer(self, key: str, minimum: int | None = None) -> int:
        return _integer(self.raw(key), self.where(key), minimum)

    def choice(self, key: str, allowed: tuple[str, ...]) -> str:
        value = self.text(key)
        if value not in allowed:
            raise SpecError(f"{self.where(key)}: {value!r} is not one of {list(allowed)}")
        return value

    def point(self, key: str) -> tuple[float, float, float]:
        return _point(self.raw(key), self.where(key))

    def items(self, key: str) -> list[Any]:
        value = self.raw(key)
        if not isinstance(value, list) or not value:
            raise SpecError(f"{self.where(key)}: expected a non-empty list")
        return value

    def close(self) -> None:
        extra = sorted(set(self.data) - self.used)
        if extra:
            raise SpecError(f"{self.path}: unknown keys {extra}")


def _number(value: Any, where: str, minimum: float | None = None, above: float | None = None) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
        raise SpecError(f"{where}: expected a finite number")
    if minimum is not None and value < minimum:
        raise SpecError(f"{where}: {value} is below {minimum}")
    if above is not None and value <= above:
        raise SpecError(f"{where}: {value} must be greater than {above}")
    return float(value)


def _integer(value: Any, where: str, minimum: int | None = None) -> int:
    if isinstance(value, bool) or not isinstance(value, int):
        raise SpecError(f"{where}: expected an integer")
    if minimum is not None and value < minimum:
        raise SpecError(f"{where}: {value} is below {minimum}")
    return value


def _point(value: Any, where: str) -> tuple[float, float, float]:
    if not isinstance(value, list) or len(value) != 3:
        raise SpecError(f"{where}: expected [right, up, forward]")
    return tuple(_number(item, f"{where}[{index}]") for index, item in enumerate(value))  # type: ignore[return-value]


def _points(value: Any, where: str, count: int) -> tuple[tuple[float, float, float], ...]:
    if not isinstance(value, list) or len(value) != count:
        raise SpecError(f"{where}: expected {count} points (one per member)")
    return tuple(_point(item, f"{where}[{index}]") for index, item in enumerate(value))


AXES = ("x", "y", "z", "-x", "-y", "-z")


class _Poses:
    """Pose files (skeleton_pose.py output) named by the spec, relative to the spec's folder."""

    def __init__(self, base: Path) -> None:
        self.base = base
        self.loaded: dict[Path, list[dict]] = {}

    def bones(self, relative: str, where: str) -> list[dict]:
        path = (self.base / relative).resolve()
        if path not in self.loaded:
            if not path.is_file():
                raise SpecError(f"{where}: pose file {path} does not exist (make it with skeleton_pose.py)")
            data = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(data, dict) or not isinstance(data.get("bones"), list):
                raise SpecError(f"{where}: {path} is not a skeleton_pose.py output")
            self.loaded[path] = data["bones"]
        return self.loaded[path]

    def bone(self, relative: str, name: str, where: str) -> dict:
        for bone in self.bones(relative, where):
            if bone["name"] == name:
                return bone
        raise SpecError(f"{where}: bone {name!r} is not in {relative}")


class _Paths:
    """Bone path files (bone_path.py output) named by the spec, relative to the spec's folder."""

    def __init__(self, base: Path, stat_frames: int) -> None:
        self.base = base
        self.stat_frames = stat_frames
        self.loaded: dict[Path, dict] = {}

    def group(self, relative: str, names: list[Any], where: str) -> BonePath:
        """The paths of `names` (one per member) as one BonePath."""
        path = (self.base / relative).resolve()
        if path not in self.loaded:
            if not path.is_file():
                raise SpecError(f"{where}: bone path file {path} does not exist (make it with bone_path.py)")
            data = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(data, dict) or data.get("tool") != "bone_path" or not isinstance(data.get("bones"), dict):
                raise SpecError(f"{where}: {path} is not a bone_path.py output")
            if data["frames"] < self.stat_frames:
                raise SpecError(f"{where}: {path} covers {data['frames']} frames, figure.stat_frames is "
                                f"{self.stat_frames} (make it with --frames {self.stat_frames} or more)")
            self.loaded[path] = data
        bones = self.loaded[path]["bones"]
        for index, name in enumerate(names):
            if not isinstance(name, str) or name not in bones:
                raise SpecError(f"{where}[{index}]: bone {name!r} is not in {relative}")
        positions = np.stack([np.array(bones[name]["positions"], dtype=float) for name in names], axis=1)
        axes = {axis: np.stack([np.array(bones[name]["axes"][axis], dtype=float) for name in names], axis=1)
                for axis in "xyz"}
        return BonePath(positions=positions, axes=axes, bones=tuple(names))


@dataclass(frozen=True)
class _Context:
    has_enemy: bool
    poses: _Poses
    paths: _Paths


def _skeleton(node: _Node, poses: _Poses) -> tuple[tuple[Point, Point], ...]:
    """Bone-to-parent segments of a pose file; bones matching `skip` (regex or null) are left out."""
    relative = node.text("pose")
    skip_raw = node.raw("skip")
    if skip_raw is not None and not isinstance(skip_raw, str):
        raise SpecError(f"{node.where('skip')}: expected a regular expression or null")
    try:
        skip = None if skip_raw is None else re.compile(skip_raw)
    except re.error as error:
        raise SpecError(f"{node.where('skip')}: bad regular expression ({error})") from error
    node.close()
    bones = poses.bones(relative, node.where("pose"))
    segments = []
    for bone in bones:
        parent = bone["parent"]
        if parent is None:
            continue
        if skip is not None and (skip.search(bone["name"]) or skip.search(bones[parent]["name"])):
            continue
        segments.append((tuple(bones[parent]["position"]), tuple(bone["position"])))
    if not segments:
        raise SpecError(f"{node.path}: no bone segment left to draw")
    return tuple(segments)  # type: ignore[return-value]


def _keys(node: _Node) -> tuple[tuple[int, Point], ...]:
    """`keys`: [[frame, [right, up, forward]], ...] with strictly increasing frames."""
    keys = []
    last = -1
    for index, key in enumerate(node.items("keys")):
        where = f"{node.where('keys')}[{index}]"
        if not isinstance(key, list) or len(key) != 2:
            raise SpecError(f"{where}: expected [frame, [right, up, forward]]")
        frame = _integer(key[0], f"{where}[0]", 0)
        if frame <= last:
            raise SpecError(f"{where}[0]: frames must increase")
        last = frame
        keys.append((frame, _point(key[1], f"{where}[1]")))
    return tuple(keys)


def _motion(raw: Any, where: str) -> Motion | None:
    if raw is None:
        return None
    node = _Node(raw, where)
    motion = Motion(interp=node.choice("interp", INTERPS), keys=_keys(node))
    node.close()
    return motion


def _angle_keys(node: _Node) -> tuple[tuple[int, float], ...]:
    """`keys`: [[frame, degrees], ...] with strictly increasing frames."""
    keys = []
    last = -1
    for index, key in enumerate(node.items("keys")):
        where = f"{node.where('keys')}[{index}]"
        if not isinstance(key, list) or len(key) != 2:
            raise SpecError(f"{where}: expected [frame, degrees]")
        frame = _integer(key[0], f"{where}[0]", 0)
        if frame <= last:
            raise SpecError(f"{where}[0]: frames must increase")
        last = frame
        keys.append((frame, _number(key[1], f"{where}[1]")))
    return tuple(keys)


def _body_spin(raw: Any, where: str) -> BodySpin | None:
    if raw is None:
        return None
    node = _Node(raw, where)
    axis = node.point("axis")
    length = math.hypot(*axis)
    if length <= 1e-9:
        raise SpecError(f"{node.where('axis')}: must not be zero")
    spin = BodySpin(axis=tuple(v / length for v in axis), pivot=node.point("pivot"),  # type: ignore[arg-type]
                    interp=node.choice("interp", INTERPS), keys=_angle_keys(node))
    node.close()
    return spin


def _scene(node: _Node, poses: _Poses) -> Scene:
    enemy_raw = node.raw("enemy")
    skeleton_raw = node.raw("skeleton")
    scene = Scene(
        fps=node.integer("fps", minimum=1),
        unit_height=node.number("unit_height", above=0.0),
        facing_height=node.number("facing_height", minimum=0.0),
        facing_length=node.number("facing_length", above=0.0),
        enemy=None if enemy_raw is None else _point(enemy_raw, node.where("enemy")),
        skeleton=None if skeleton_raw is None else _skeleton(_Node(skeleton_raw, node.where("skeleton")), poses),
        unit_motion=_motion(node.raw("unit_motion"), node.where("unit_motion")),
        body_spin=_body_spin(node.raw("body_spin"), node.where("body_spin")),
        enemy_motion=_motion(node.raw("enemy_motion"), node.where("enemy_motion")),
    )
    if scene.enemy_motion is not None and scene.enemy is None:
        raise SpecError(f"{node.where('enemy_motion')}: needs scene.enemy")
    node.close()
    return scene


def _figure(node: _Node) -> Figure:
    columns = node.choice("columns", COLUMNS)
    views_raw = node.items("views")
    views: list[str] = []
    for index, view in enumerate(views_raw):
        if view not in VIEWS:
            raise SpecError(f"{node.where('views')}[{index}]: {view!r} is not one of {list(VIEWS)}")
        if view in views:
            raise SpecError(f"{node.where('views')}[{index}]: {view!r} is listed twice")
        views.append(view)
    frames = tuple(_integer(item, f"{node.where('frames')}[{i}]", 0) for i, item in enumerate(node.items("frames")))
    option_raw = node.raw("option")
    if columns == "options" and len(frames) != 1:
        raise SpecError(f"{node.where('frames')}: columns 'options' draws one frame; give exactly one")
    if columns == "options" and option_raw is not None:
        raise SpecError(f"{node.where('option')}: must be null when columns is 'options'")
    if columns == "frames" and not isinstance(option_raw, str):
        raise SpecError(f"{node.where('option')}: columns 'frames' needs the option key to draw")
    stat_frames = node.integer("stat_frames", minimum=2)
    for index, frame in enumerate(frames):
        if frame > stat_frames - 2:
            raise SpecError(f"{node.where('frames')}[{index}]: {frame} must be at most stat_frames - 2")
    extent_raw = node.raw("extent")
    if extent_raw in ("auto", "shared"):
        extent = extent_raw
    else:
        extent = _number(extent_raw, node.where("extent"), above=0.0)
    titles_node = node.child("view_titles")
    view_titles = {view: titles_node.text(view) for view in views}
    titles_node.close()
    figure = Figure(
        columns=columns,
        views=tuple(views),
        frames=frames,
        option=option_raw,
        trail=node.integer("trail", minimum=0),
        stat_frames=stat_frames,
        arrow_scale=node.number("arrow_scale", minimum=0.0),
        extent=extent,
        panel_inches=node.number("panel_inches", above=0.0),
        dpi=node.integer("dpi", minimum=1),
        column_title=node.text("column_title"),
        view_titles=view_titles,
        stats_line=node.text("stats_line"),
    )
    node.close()
    return figure


def _ring_orbit(node: _Node, name: str, color: str, closest: bool) -> RingOrbit:
    spacing_raw = node.raw("spacing")
    if spacing_raw == "even":
        spacing = None
    else:
        spacing = _number(spacing_raw, node.where("spacing"), above=0.0)
    clearance_raw = node.raw("floor_clearance")
    clearance = None if clearance_raw is None else _number(clearance_raw, node.where("floor_clearance"))
    ring = RingOrbit(
        name=name,
        color=color,
        closest=closest,
        hub=node.point("hub"),
        radius=node.number("radius", above=0.0),
        tilt=node.number("tilt", minimum=-90.0),
        turn=node.number("turn"),
        count=node.integer("count", minimum=1),
        spacing=spacing,
        node=node.number("node"),
        precession=node.number("precession"),
        floor_clearance=clearance,
    )
    if ring.tilt > 90.0:
        raise SpecError(f"{node.where('tilt')}: must be within [-90, 90]")
    if clearance is not None:
        top = ring.hub[1] + ring.radius * math.sin(math.radians(abs(ring.tilt)))
        if ring.tilt == 0.0 and ring.hub[1] < clearance:
            raise SpecError(f"{node.path}: a flat ring at height {ring.hub[1]} is under floor_clearance {clearance}")
        if ring.tilt != 0.0 and top <= clearance:
            raise SpecError(f"{node.path}: the whole ring (top {top:.2f}) is under floor_clearance {clearance}")
    node.close()
    return ring


@dataclass(frozen=True)
class _Anchors:
    points: tuple[Point, ...]
    axes: tuple[dict[str, Point], ...] | None  # world axes of each anchor bone (pose / path anchors)
    path: BonePath | None = None  # every frame of animated anchors; points / axes hold its frame 0


def _anchors(node: _Node, count: int, poses: _Poses, paths: _Paths) -> _Anchors:
    forms = [key for key in ("points", "line", "pose", "path") if key in node.data]
    if len(forms) != 1:
        raise SpecError(f"{node.path}: give exactly one of points, line, pose (+ bones) or path (+ bones)")
    if forms[0] == "path":
        names = node.items("bones")
        if len(names) != count:
            raise SpecError(f"{node.where('bones')}: expected {count} bone names (one per member)")
        path = paths.group(node.text("path"), names, node.where("bones"))
        node.close()
        points = tuple(tuple(float(v) for v in p) for p in path.positions[0])
        axes = tuple({axis: tuple(float(v) for v in path.axes[axis][0, member]) for axis in "xyz"}
                     for member in range(count))
        return _Anchors(points=points, axes=axes, path=path)  # type: ignore[arg-type]
    axes = None
    if forms[0] == "points":
        points = _points(node.raw("points"), node.where("points"), count)
    elif forms[0] == "line":
        line = node.child("line")
        start, end = line.point("from"), line.point("to")
        line.close()
        steps = [0.0] if count == 1 else [i / (count - 1) for i in range(count)]
        points = tuple(tuple(a + (b - a) * t for a, b in zip(start, end)) for t in steps)  # type: ignore[misc]
    else:
        relative = node.text("pose")
        names = node.items("bones")
        if len(names) != count:
            raise SpecError(f"{node.where('bones')}: expected {count} bone names (one per member)")
        bones = [poses.bone(relative, name, f"{node.where('bones')}[{i}]") for i, name in enumerate(names)]
        points = tuple(tuple(bone["position"]) for bone in bones)  # type: ignore[misc]
        axes = tuple({axis: tuple(bone["axes"][axis]) for axis in "xyz"} for bone in bones)  # type: ignore[misc]
    node.close()
    return _Anchors(points=points, axes=axes)


def _anchor_slots(node: _Node, anchors: _Anchors) -> tuple[Point, ...]:
    """Slots relative to each member's own anchor: a shared unit-frame offset, or along a bone axis."""
    if ("offset" in node.data) == ("along" in node.data):
        raise SpecError(f"{node.path}: around 'anchor' takes exactly one of offset or along")
    if "offset" in node.data:
        offset = node.point("offset")
        return tuple(tuple(a + o for a, o in zip(point, offset)) for point in anchors.points)  # type: ignore[misc]
    along = node.child("along")
    axis = along.choice("axis", AXES)
    distance = along.number("distance")
    along.close()
    if anchors.axes is None:
        raise SpecError(f"{node.where('along')}: needs pose anchors (bone axes)")
    sign = -1.0 if axis.startswith("-") else 1.0
    slots = []
    for point, frame in zip(anchors.points, anchors.axes):
        direction = frame[axis[-1]]
        slots.append(tuple(p + sign * distance * d for p, d in zip(point, direction)))
    return tuple(slots)  # type: ignore[return-value]


def _range(node: _Node, key: str, integer: bool) -> tuple[float, float]:
    raw = node.raw(key)
    where = node.where(key)
    if not isinstance(raw, list) or len(raw) != 2:
        raise SpecError(f"{where}: expected [low, high]")
    read = _integer if integer else _number
    low, high = read(raw[0], f"{where}[0]", 1 if integer else None), read(raw[1], f"{where}[1]", 1 if integer else None)
    if high < low or (not integer and low <= 0):
        raise SpecError(f"{where}: expected 0 < low <= high")
    return low, high


def _tour(node: _Node) -> Tour:
    shape = node.child("formation")
    formation = Formation(center=shape.point("center"), width=shape.number("width", above=0.0),
                          height=shape.number("height", above=0.0), exponent=shape.number("exponent", minimum=1.0),
                          start_angle=shape.number("start_angle"), offset=shape.number("offset", minimum=0.0))
    if formation.offset >= 1.0:
        raise SpecError(f"{shape.where('offset')}: a fraction of one spacing, below 1")
    shape.close()
    lap = _range(node, "lap", integer=True)
    back_node = node.child("back")
    back = TourReturn(behind=back_node.number("behind", above=0.0), out=back_node.number("out", minimum=0.0),
                      away=back_node.integer("away", minimum=1), turn=back_node.integer("turn", minimum=1),
                      insert=back_node.number("insert", above=0.0),
                      insert_frames=back_node.integer("insert_frames", minimum=1),
                      gap=back_node.integer("gap", minimum=0), together=back_node.flag("together"),
                      wait=back_node.choice("wait", ("behind", "orbit")))
    if back.wait == "orbit" and back.together:
        raise SpecError(f"{back_node.where('together')}: members waiting on their laps do not gather behind (false)")
    if back.insert >= back.behind:
        raise SpecError(f"{back_node.where('insert')}: the slide in starts nearer the place than the turn (insert < behind)")
    back_node.close()
    tour = Tour(center=node.point("center"), radius=_range(node, "radius", integer=False),
                tilt=node.number("tilt", minimum=0.0), height=node.number("height", minimum=0.0),
                floor=node.number("floor"), lap=(int(lap[0]), int(lap[1])), sync=node.flag("sync"), back=back,
                formation=formation, seed=node.integer("seed", minimum=0))
    if tour.tilt > 90.0:
        raise SpecError(f"{node.where('tilt')}: at most 90 degrees")
    node.close()
    return tour


def _slots(node: _Node, count: int, has_enemy: bool, anchors: _Anchors, paths: _Paths) -> Slots:
    around = node.choice("around", ("unit", "enemy", "anchor", "start"))
    if around == "enemy" and not has_enemy:
        raise SpecError(f"{node.where('around')}: 'enemy' needs scene.enemy")
    follow = node.flag("follow")
    if around == "start" and follow:
        raise SpecError(f"{node.where('follow')}: slots around 'start' are fixed in the world (follow must be false)")
    if around == "anchor":
        if anchors.path is not None:
            raise SpecError(f"{node.where('around')}: 'anchor' slots are fixed points on the model; animated "
                            "(path) anchors move every frame, use a slot path instead")
        points = _anchor_slots(node, anchors)
        node.close()
        # Anchor-relative slots are points on the model (from the idle pose); they turn with body_spin.
        return Slots(around="unit", points=points, ring=None, follow=follow, on_model=True)
    forms = [key for key in ("points", "ring", "scatter", "path", "cloud", "tour") if key in node.data]
    if len(forms) != 1:
        raise SpecError(f"{node.path}: give exactly one of points, ring, scatter, path, cloud or tour")
    if forms[0] == "tour":
        if around != "unit" or not follow:
            raise SpecError(f"{node.path}: a tour circles the unit (around 'unit', follow true)")
        tour = _tour(node.child("tour"))
        node.close()
        return Slots(around=around, points=None, ring=None, follow=follow, tour=tour)
    if forms[0] == "cloud":
        if around != "unit":
            raise SpecError(f"{node.where('around')}: a cloud is handed out from the unit's mounts (around 'unit')")
        cloud_node = node.child("cloud")
        radius_min = cloud_node.number("radius_min", above=0.0)
        cloud = Cloud(center=cloud_node.point("center"), radius_min=radius_min,
                      radius_max=cloud_node.number("radius_max", above=radius_min),
                      gap=cloud_node.number("gap", above=0.0),
                      front_gap=cloud_node.number("front_gap", minimum=0.0),
                      floor=cloud_node.number("floor"), seed=cloud_node.integer("seed", minimum=0))
        if cloud.front_gap >= 180.0:
            raise SpecError(f"{cloud_node.where('front_gap')}: must be below 180 degrees")
        cloud_node.close()
        node.close()
        return Slots(around=around, points=None, ring=None, follow=follow, cloud=cloud)
    if forms[0] == "path":
        if around != "unit" or not follow:
            raise SpecError(f"{node.path}: slots on animated bones move with the unit (around 'unit', follow true)")
        path_node = node.child("path")
        names = path_node.items("bones")
        if len(names) != count:
            raise SpecError(f"{path_node.where('bones')}: expected {count} bone names (one per member)")
        path = paths.group(path_node.text("file"), names, path_node.where("bones"))
        path_node.close()
        node.close()
        return Slots(around=around, points=None, ring=None, follow=follow, path=path)
    points = None
    ring = None
    if forms[0] == "points":
        points = _points(node.raw("points"), node.where("points"), count)
    elif forms[0] == "scatter":
        scatter_node = node.child("scatter")
        scatter = Scatter(center=scatter_node.point("center"), width=scatter_node.number("width", above=0.0),
                          depth=scatter_node.number("depth", above=0.0), gap=scatter_node.number("gap", above=0.0),
                          seed=scatter_node.integer("seed", minimum=0))
        scatter_node.close()
        node.close()
        return Slots(around=around, points=None, ring=None, follow=follow, scatter=scatter)
    else:
        ring_node = node.child("ring")
        arc_raw = ring_node.raw("arc")
        if not isinstance(arc_raw, list) or len(arc_raw) != 2:
            raise SpecError(f"{ring_node.where('arc')}: expected [from_degrees, to_degrees]")
        arc = (_number(arc_raw[0], ring_node.where("arc[0]")), _number(arc_raw[1], ring_node.where("arc[1]")))
        if arc[1] < arc[0]:
            raise SpecError(f"{ring_node.where('arc')}: the end is before the start")
        ring = SlotRing(
            center=ring_node.point("center"),
            radius=ring_node.number("radius", minimum=0.0),
            plane=ring_node.choice("plane", ("horizontal", "facing")),
            arc=arc,
            spin=ring_node.number("spin"),
        )
        ring_node.close()
    node.close()
    return Slots(around=around, points=points, ring=ring, follow=follow)


def _axis_dirs(node: _Node, anchors: _Anchors) -> tuple[tuple[Point, ...], np.ndarray | None]:
    """Each pose / path anchor's bone axis named by `axis` ("y", "-y", ...), as unit vectors at
    frame 0, and on every frame (frames, members, 3) for path anchors (None otherwise)."""
    axis = node.choice("axis", AXES)
    if anchors.axes is None:
        raise SpecError(f"{node.where('axis')}: needs pose or path anchors (bone axes)")
    sign = -1.0 if axis.startswith("-") else 1.0
    dirs = tuple(tuple(sign * v for v in frame[axis[-1]]) for frame in anchors.axes)  # type: ignore[misc]
    every = None if anchors.path is None else sign * anchors.path.axes[axis[-1]]
    return dirs, every


def _curve(node: _Node, anchors: _Anchors, has_enemy: bool, leg: str) -> Move:
    """Hermite flight of `frames` frames.

    start (one of): axis (pose anchors' bone axis), dir (fixed direction), nose ("ahead" /
    "reverse": the way the member points when it leaves; return flights only).
    end (one of): toward ("enemy" / "heading" = the group's level heading to the enemy / "forward" /
    "slot" = the way the slot itself moves when the member arrives, outbound flights only, so a
    member joins a moving slot without a kink), axis (pose anchors' bone axis, e.g. "-y" to slide
    back into a mount along the part's own body), dir (fixed direction, e.g. the way a
    fixed-direction beam will fire).
    """
    frames = node.integer("frames", minimum=1)
    start = node.child("start")
    forms = [key for key in ("axis", "dir", "nose") if key in start.data]
    if len(forms) != 1:
        raise SpecError(f"{start.path}: give exactly one of axis, dir or nose")
    start_dirs = start_nose = start_path = None
    start_mounted = forms[0] == "axis"
    if start_mounted:
        start_dirs, start_path = _axis_dirs(start, anchors)
    elif forms[0] == "dir":
        start_dirs = (_unit_point(start, "dir"),) * len(anchors.points)
    else:
        if leg != "back":
            raise SpecError(f"{start.where('nose')}: only a return flight knows the member's nose when it leaves")
        start_nose = start.choice("nose", ("ahead", "reverse"))
    start_strength = start.number("strength", above=0.0)
    start.close()
    end = node.child("end")
    end_forms = [key for key in ("toward", "axis", "dir") if key in end.data]
    if len(end_forms) != 1:
        raise SpecError(f"{end.path}: give exactly one of toward, axis or dir")
    toward = end_dirs = end_path = None
    end_mounted = end_forms[0] == "axis"
    if end_forms[0] == "toward":
        toward = end.choice("toward", ("enemy", "heading", "forward", "slot"))
        if toward in ("enemy", "heading") and not has_enemy:
            raise SpecError(f"{end.where('toward')}: {toward!r} needs scene.enemy")
        if toward == "slot" and leg == "back":
            raise SpecError(f"{end.where('toward')}: 'slot' is for the flight out (a return ends at the mount)")
    elif end_mounted:
        end_dirs, end_path = _axis_dirs(end, anchors)
    else:
        end_dirs = (_unit_point(end, "dir"),) * len(anchors.points)
    end_strength = end.number("strength", above=0.0)
    end.close()
    return Move("curve", frames, None, None, None, start_dirs=start_dirs, start_mounted=start_mounted,
                start_nose=start_nose, start_strength=start_strength, end_toward=toward, end_dirs=end_dirs,
                end_mounted=end_mounted, end_strength=end_strength, start_path=start_path, end_path=end_path)


def _unit_point(node: _Node, key: str) -> Point:
    """A direction [right, up, forward] given by `key`, normalized; zero is an error."""
    direction = node.point(key)
    length = math.hypot(*direction)
    if length <= 1e-9:
        raise SpecError(f"{node.where(key)}: must not be zero")
    return tuple(v / length for v in direction)  # type: ignore[return-value]


def _move(node: _Node, anchors: _Anchors, has_enemy: bool, leg: str) -> Move:
    """`leg` is "out" (anchor to slot) or "back" (slot to anchor)."""
    model = node.choice("model", ("ease", "speed", "homing", "curve"))
    if model == "curve":
        move = _curve(node, anchors, has_enemy, leg)
    elif model == "ease":
        move = Move(model, node.integer("frames", minimum=1), None, None, None)
    elif model == "speed":
        move = Move(model, None, node.number("speed", above=0.0), None, None)
    else:
        launch_dir = node.point("launch_dir")
        if math.hypot(*launch_dir) <= 1e-9:
            raise SpecError(f"{node.where('launch_dir')}: must not be zero")
        move = Move(model, None, node.number("speed", above=0.0), node.number("turn", above=0.0), launch_dir)
    node.close()
    return move


def _beam(node: _Node, has_enemy: bool) -> Beam:
    frames = node.integer("frames", minimum=1)
    shots = node.integer("shots", minimum=1)
    every_raw = node.raw("every")
    if shots == 1 and every_raw is not None:
        raise SpecError(f"{node.where('every')}: must be null for a single shot")
    every = None
    if shots > 1:
        every = _integer(every_raw, node.where("every"), frames)
    direction = None
    if isinstance(node.raw("target"), list):
        direction = _unit_point(node, "target")
        target = "dir"
    else:
        target = node.choice("target", ("enemy", "forward", "nose"))
    aim_raw = node.raw("aim")
    if target != "enemy" and aim_raw is not None:
        raise SpecError(f"{node.where('aim')}: must be null for target {target!r} (its direction is fixed)")
    if target == "enemy" and aim_raw not in ("track", "shot_start", "parallel"):
        raise SpecError(f"{node.where('aim')}: expected 'track', 'shot_start' or 'parallel' for target 'enemy'")
    sweep_raw = node.raw("sweep")
    sweep = None
    if sweep_raw is not None:
        sweep_node = _Node(sweep_raw, node.where("sweep"))
        sweep = Sweep(delay=sweep_node.integer("delay", minimum=0), frames=sweep_node.integer("frames", minimum=1),
                      yaw=sweep_node.number("yaw"))
        if sweep.delay + sweep.frames > frames:
            raise SpecError(f"{sweep_node.path}: delay + frames ({sweep.delay + sweep.frames}) is longer than "
                            f"one beam ({frames} frames)")
        if not 0.0 < abs(sweep.yaw) < 180.0:
            raise SpecError(f"{sweep_node.where('yaw')}: expected a non-zero turn strictly between -180 and 180 "
                            f"degrees, got {sweep.yaw:g}")
        sweep_node.close()
    blast_raw = node.raw("blast")
    beam = Beam(
        start=node.integer("start", minimum=0),
        frames=frames,
        target=target,
        length=node.number("length", above=0.0),
        shots=shots,
        every=every,
        aim=aim_raw,
        sweep=sweep,
        direction=direction,
        blast=None if blast_raw is None else _number(blast_raw, node.where("blast"), above=0.0),
    )
    if beam.target == "enemy" and not has_enemy:
        raise SpecError(f"{node.where('target')}: 'enemy' needs scene.enemy")
    node.close()
    return beam


def _rounds(raw: Any, where: str, slots: Slots, hold: int | None) -> Rounds | None:
    if raw is None:
        return None
    node = _Node(raw, where)
    if slots.scatter is None:
        raise SpecError(f"{where}: rounds need scatter slots (each round is a fresh scatter)")
    if hold is None:
        raise SpecError(f"{where}: rounds need a number hold (one round = one hold)")
    rounds = Rounds(count=node.integer("count", minimum=2), frames=node.integer("frames", minimum=1),
                    advance=node.point("advance"), scale=node.number("scale", above=0.0))
    node.close()
    return rounds


def _deploy(node: _Node, name: str, color: str, closest: bool, context: _Context) -> Deploy:
    has_enemy = context.has_enemy
    count = node.integer("count", minimum=1)
    launch = node.child("launch")
    launch_start = launch.integer("start", minimum=0)
    launch_stagger = launch.integer("stagger", minimum=0)
    launch.close()
    hold_raw = node.raw("hold")
    hold = None if hold_raw is None else _integer(hold_raw, node.where("hold"), 1)
    after_raw = node.raw("after_hold")
    if hold is None and after_raw is not None:
        raise SpecError(f"{node.where('after_hold')}: must be null when hold is null (members stay)")
    if hold is not None and after_raw not in ("return", "vanish"):
        raise SpecError(f"{node.where('after_hold')}: expected 'return' or 'vanish' when hold is set")
    beam_raw = node.raw("beam")
    beam = None if beam_raw is None else _beam(_Node(beam_raw, node.where("beam")), has_enemy)
    if beam is not None and hold is not None and beam.last_frame() > hold:
        raise SpecError(f"{node.where('beam')}: the last beam ends at {beam.last_frame()}, after hold ({hold})")
    anchors = _anchors(node.child("anchors"), count, context.poses, context.paths)
    jet_raw = node.raw("jet")
    jet = None
    if jet_raw is not None:
        jet_node = _Node(jet_raw, node.where("jet"))
        jet = Jet(start=jet_node.number("start", minimum=0.0), length=jet_node.number("length", above=0.0),
                  body=jet_node.number("body", minimum=0.0))
        jet_node.close()
    return_raw = node.raw("return_move")
    if (after_raw == "return") != (return_raw is not None):
        raise SpecError(f"{node.where('return_move')}: give a move exactly when after_hold is 'return', else null")
    return_move = None if return_raw is None else _move(
        _Node(return_raw, node.where("return_move")), anchors, has_enemy, leg="back")
    flip_raw = node.raw("dock_flip")
    dock_flip = None
    if flip_raw is not None:
        flip_node = _Node(flip_raw, node.where("dock_flip"))
        if return_move is None:
            raise SpecError(f"{flip_node.path}: needs a flight back (after_hold 'return')")
        dirs, dir_path = _axis_dirs(flip_node, anchors)
        dock_flip = DockFlip(frames=flip_node.integer("frames", minimum=1),
                             approach=flip_node.number("approach", above=0.0),
                             lead=flip_node.integer("lead", minimum=0),
                             dirs=dirs, dir_path=dir_path)
        if return_move.frames is not None and dock_flip.lead >= return_move.frames:
            raise SpecError(f"{flip_node.where('lead')}: must be shorter than the flight back ({return_move.frames} frames)")
        flip_node.close()
    slots = _slots(node.child("slots"), count, has_enemy, anchors, context.paths)
    deploy = Deploy(
        name=name,
        color=color,
        closest=closest,
        count=count,
        anchors=anchors.points,
        slots=slots,
        launch_start=launch_start,
        launch_stagger=launch_stagger,
        move=_move(node.child("move"), anchors, has_enemy, leg="out"),
        hold=hold,
        after_hold=after_raw,
        beam=beam,
        jet=jet,
        return_move=return_move,
        dock_flip=dock_flip,
        rounds=_rounds(node.raw("rounds"), node.where("rounds"), slots, hold),
        anchor_path=anchors.path,
    )
    node.close()
    return deploy


def _keyframes(node: _Node, name: str, color: str, closest: bool) -> Keyframes:
    interp = node.choice("interp", INTERPS)
    members = []
    for m_index, member_raw in enumerate(node.items("members")):
        member = _Node(member_raw, f"{node.where('members')}[{m_index}]")
        members.append(_keys(member))
        member.close()
    keyframes = Keyframes(name=name, color=color, closest=closest, interp=interp, members=tuple(members))
    node.close()
    return keyframes


def _static(node: _Node, name: str, color: str, closest: bool, context: _Context) -> Static:
    count = node.integer("count", minimum=1)
    anchors = _anchors(node.child("anchors"), count, context.poses, context.paths)
    static = Static(name=name, color=color, closest=closest, points=anchors.points, path=anchors.path)
    node.close()
    return static


def _group(node: _Node, context: _Context) -> Group:
    kind = node.choice("kind", ("ring_orbit", "deploy", "keyframes", "static"))
    name = node.text("name")
    color = node.text("color")
    closest = node.flag("closest")
    if kind == "ring_orbit":
        return _ring_orbit(node, name, color, closest)
    if kind == "deploy":
        return _deploy(node, name, color, closest, context)
    if kind == "static":
        return _static(node, name, color, closest, context)
    return _keyframes(node, name, color, closest)


def _events(value: Any, where: str, stat_frames: int) -> tuple[tuple[int, str], ...]:
    if not isinstance(value, list):
        raise SpecError(f"{where}: expected a list of [frame, text]")
    events = []
    last = 0
    for index, item in enumerate(value):
        if not isinstance(item, list) or len(item) != 2 or not isinstance(item[1], str):
            raise SpecError(f"{where}[{index}]: expected [frame, text]")
        frame = _integer(item[0], f"{where}[{index}][0]", 0)
        if frame < last:
            raise SpecError(f"{where}[{index}][0]: events must be in frame order")
        if frame >= stat_frames:
            raise SpecError(f"{where}[{index}][0]: {frame} is outside the {stat_frames}-frame window")
        last = frame
        events.append((frame, item[1]))
    return tuple(events)


def _movement(raw: Any, where: str, scene: Scene) -> Movement:
    """An option's own unit_motion / body_spin / enemy_motion (all three), or null for the scene's."""
    if raw is None:
        return Movement(scene.unit_motion, scene.body_spin, scene.enemy_motion)
    node = _Node(raw, where)
    movement = Movement(
        unit_motion=_motion(node.raw("unit_motion"), node.where("unit_motion")),
        body_spin=_body_spin(node.raw("body_spin"), node.where("body_spin")),
        enemy_motion=_motion(node.raw("enemy_motion"), node.where("enemy_motion")),
    )
    if movement.enemy_motion is not None and scene.enemy is None:
        raise SpecError(f"{node.where('enemy_motion')}: needs scene.enemy")
    node.close()
    return movement


def _options(node: _Node, context: _Context, scene: Scene, stat_frames: int) -> tuple[Option, ...]:
    if not node.data:
        raise SpecError(f"{node.path}: needs at least one option")
    options = []
    for key in list(node.data):
        option_node = node.child(key)
        groups = tuple(
            _group(_Node(group, f"{option_node.where('groups')}[{index}]"), context)
            for index, group in enumerate(option_node.items("groups"))
        )
        events = _events(option_node.raw("events"), option_node.where("events"), stat_frames)
        movement = _movement(option_node.raw("movement"), option_node.where("movement"), scene)
        options.append(Option(key=key, label=option_node.text("label"), groups=groups, events=events,
                              movement=movement))
        option_node.close()
    node.close()
    return tuple(options)


def load_spec(path: Path) -> Spec:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        raise SpecError(f"{path}: invalid JSON ({error})") from error
    poses = _Poses(path.resolve().parent)
    root = _Node(data, "$")
    scene = _scene(root.child("scene"), poses)
    figure = _figure(root.child("figure"))
    paths = _Paths(path.resolve().parent, figure.stat_frames)
    context = _Context(scene.enemy is not None, poses, paths)
    spec = Spec(
        title=root.text("title"),
        subtitle=root.text("subtitle"),
        scene=scene,
        figure=figure,
        options=_options(root.child("options"), context, scene, figure.stat_frames),
    )
    root.close()
    spec.shown_options()
    return spec
