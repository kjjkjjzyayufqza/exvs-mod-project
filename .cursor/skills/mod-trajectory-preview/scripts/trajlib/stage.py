"""Stage page: the moves of a trajectory spec on the unit's real models, animated by its motion clip
and seen through its game camera clip (WebGL, templates/stage.html).

A stage spec (JSON, strict like trajectory specs, paths relative to the stage spec's folder):

    title, subtitle          page headings
    trajectory               the trajectory spec whose options are shown
    options                  option keys to show, in order
    body.skeleton            exvs2-json inspect of the body .nusktb
    body.meshes              raw inspects (--raw-fields) of .numshb files skinned to that skeleton
    body.parts               [{mesh, bone}]: rigid part models attached at a body bone (hands, head)
    body.motion              null, {anim (inspect of the .nuanmb), start (clip frame at scene frame 0),
                             hold (keep the last clip frame after the clip ends)}, or {file: a
                             motion file (trajlib/motion.py: time map + pose layer)}
    body.color               CSS colour
    member.mesh              raw inspect of the member's .numshb (one rigid model per member)
    member.nose / member.up  the mesh axes ("x", "-z", ...) that point along the member's nose / up
    member.dock              {nose, up}: the mount bone axes the nose / up follow while docked
    member.color             CSS colour
    cameras                  {option key: camera} for every shown option; a camera is a clip of a
                             game camera table or shots written like table rows (stage_camera.py)

Every deploy or static group of the shown options must take its anchors from a bone path
(`anchors.path`), so docked members follow the animated mounts; deploy groups need `jet` (it is
what gives a flying member its nose). Make the anchor path files with the same clip, start and hold
as body.motion (or the same motion file: bone_path.py --motion).
"""

from __future__ import annotations

import base64
import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from .geometry import rfu_to_engine
from .meshes import MeshError, MeshObject, load_meshes
from .model import Deploy, Spec, SpecError, Static
from .patterns import ScenePaths, Track
from .render import Computed, compute
from .motion import MotionPlan, clip_plan, load_motion
from .skeleton import SkeletonError, bone_index, read_inspect, world_matrices
from .spec import _Node, load_spec
from .stage_camera import StageCamera, camera_payload, load_camera

PLACEHOLDER = "__STAGE_JSON__"
AXES = ("x", "y", "z", "-x", "-y", "-z")
NORMAL_SCALE = 127.0


@dataclass(frozen=True)
class _Body:
    skeleton: dict
    meshes: list[MeshObject]
    parts: list[tuple[MeshObject, str]]  # mesh object, body bone
    motion: MotionPlan | None
    color: str


@dataclass(frozen=True)
class _Member:
    meshes: list[MeshObject]
    nose: str
    up: str
    dock_nose: str
    dock_up: str
    color: str


@dataclass(frozen=True)
class StageSpec:
    title: str
    subtitle: str
    trajectory: Spec
    options: tuple[str, ...]
    body: _Body
    member: _Member
    cameras: dict[str, StageCamera]  # one per shown option


def _file(base: Path, node: _Node, key: str) -> Path:
    path = (base / node.text(key)).resolve()
    if not path.is_file():
        raise SpecError(f"{node.where(key)}: {path} does not exist")
    return path


def _meshes(path: Path, where: str) -> list[MeshObject]:
    try:
        return load_meshes(path)
    except MeshError as error:
        raise SpecError(f"{where}: {error}") from error


def _body(node: _Node, base: Path) -> _Body:
    try:
        skeleton = read_inspect(_file(base, node, "skeleton"), "nusktb")
    except SkeletonError as error:
        raise SpecError(f"{node.where('skeleton')}: {error}") from error
    names = {bone["name"] for bone in skeleton["bones"]}
    meshes = []
    for index, relative in enumerate(node.items("meshes")):
        where = f"{node.where('meshes')}[{index}]"
        if not isinstance(relative, str):
            raise SpecError(f"{where}: expected a file path")
        path = (base / relative).resolve()
        if not path.is_file():
            raise SpecError(f"{where}: {path} does not exist")
        for item in _meshes(path, where):
            missing = [bone for bone in item.bones if bone not in names]
            if missing:
                raise SpecError(f"{where}: {item.name} is skinned to bones the skeleton does not have: {missing}")
            meshes.append(item)
    parts = []
    parts_raw = node.raw("parts")
    if not isinstance(parts_raw, list):
        raise SpecError(f"{node.where('parts')}: expected a list (empty for none)")
    for index, raw in enumerate(parts_raw):
        part = _Node(raw, f"{node.where('parts')}[{index}]")
        bone = part.text("bone")
        if bone not in names:
            raise SpecError(f"{part.where('bone')}: {bone!r} is not in the body skeleton")
        for item in _meshes(_file(base, part, "mesh"), part.where("mesh")):
            parts.append((item, bone))
        part.close()
    motion_raw = node.raw("motion")
    motion = None
    if motion_raw is not None:
        motion_node = _Node(motion_raw, node.where("motion"))
        try:
            if "file" in motion_node.data:
                motion = load_motion(_file(base, motion_node, "file"))
            else:
                anim = read_inspect(_file(base, motion_node, "anim"), "nuanmb")
                motion = clip_plan(anim, motion_node.integer("start", minimum=0), motion_node.flag("hold"))
            motion.check(skeleton)
        except SkeletonError as error:
            raise SpecError(f"{motion_node.path}: {error}") from error
        motion_node.close()
    body = _Body(skeleton=skeleton, meshes=meshes, parts=parts, motion=motion, color=node.text("color"))
    node.close()
    return body


def _member(node: _Node, base: Path) -> _Member:
    dock = node.child("dock")
    member = _Member(meshes=_meshes(_file(base, node, "mesh"), node.where("mesh")),
                     nose=node.choice("nose", AXES), up=node.choice("up", AXES),
                     dock_nose=dock.choice("nose", AXES), dock_up=dock.choice("up", AXES),
                     color=node.text("color"))
    dock.close()
    if member.nose.lstrip("-") == member.up.lstrip("-") or member.dock_nose.lstrip("-") == member.dock_up.lstrip("-"):
        raise SpecError(f"{node.path}: nose and up must be different axes")
    node.close()
    return member


def _cameras(node: _Node, keys: tuple[str, ...], base: Path) -> dict[str, StageCamera]:
    if set(node.data) != set(keys):
        raise SpecError(f"{node.path}: give one camera per shown option {list(keys)}, got {sorted(node.data)}")
    cameras = {key: load_camera(node.raw(key), node.where(key), base) for key in keys}
    node.close()
    return cameras


def load_stage(path: Path) -> StageSpec:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        raise SpecError(f"{path}: invalid JSON ({error})") from error
    base = path.resolve().parent
    root = _Node(data, "$")
    trajectory = load_spec(_file(base, root, "trajectory"))
    keys = tuple(root.items("options"))
    for index, key in enumerate(keys):
        if not isinstance(key, str):
            raise SpecError(f"$.options[{index}]: expected an option key")
        trajectory.option(key)
    stage = StageSpec(
        title=root.text("title"),
        subtitle=root.text("subtitle"),
        trajectory=trajectory,
        options=keys,
        body=_body(root.child("body"), base),
        member=_member(root.child("member"), base),
        cameras=_cameras(root.child("cameras"), keys, base),
    )
    root.close()
    for key in keys:
        for index, group in enumerate(trajectory.option(key).groups):
            where = f"trajectory option {key} group {index} ({group.name})"
            if isinstance(group, Deploy):
                if group.anchor_path is None:
                    raise SpecError(f"{where}: the stage needs anchors from a bone path (anchors.path)")
                if group.jet is None:
                    raise SpecError(f"{where}: the stage needs `jet` (it gives a flying member its nose)")
            elif isinstance(group, Static):
                if group.path is None:
                    raise SpecError(f"{where}: the stage needs anchors from a bone path (anchors.path)")
            else:
                raise SpecError(f"{where}: the stage draws deploy and static groups only")
    return stage


# ---------------------------------------------------------------- payload


def _b64(array: np.ndarray, dtype: str) -> str:
    return base64.b64encode(np.ascontiguousarray(array, dtype=dtype).tobytes()).decode("ascii")


def _axis(name: str) -> np.ndarray:
    vector = np.zeros(3)
    vector["xyz".index(name[-1])] = -1.0 if name.startswith("-") else 1.0
    return vector


def _rows(matrix: np.ndarray) -> np.ndarray:
    """The top three rows of a 4x4 (or a 3x4) matrix, row-major."""
    return matrix[:3, :4].ravel()


def _body_frames(stage: StageSpec, frame_count: int) -> np.ndarray:
    """(frames, bones, 4, 4) world matrices of the body skeleton."""
    body = stage.body
    if body.motion is None:
        world, _ = world_matrices(body.skeleton, None, 0)
        return np.broadcast_to(world, (frame_count,) + world.shape).copy()
    return np.stack([body.motion.world(body.skeleton, frame) for frame in range(frame_count)])


def _body_payload(stage: StageSpec, frame_count: int) -> dict[str, object]:
    body = stage.body
    skeleton = body.skeleton
    try:
        frames = _body_frames(stage, frame_count)
        bind, _ = world_matrices(skeleton, None, 0)
    except SkeletonError as error:
        raise SpecError(f"body.motion: {error}") from error
    used = sorted({bone for item in body.meshes for bone in item.bones})
    slots = [bone_index(skeleton, name) for name in used]
    slot_of = {name: index for index, name in enumerate(used)}
    part_slots = {}
    for _part, bone in body.parts:
        part_slots.setdefault(bone, len(slots) + len(part_slots))
    slot_count = len(slots) + len(part_slots)
    palette = np.zeros((frame_count, slot_count, 12))
    inverse_bind = {index: np.linalg.inv(bind[index]) for index in slots}
    for frame in range(frame_count):
        for slot, index in enumerate(slots):
            palette[frame, slot] = _rows(frames[frame, index] @ inverse_bind[index])
        for bone, slot in part_slots.items():
            palette[frame, slot] = _rows(frames[frame, bone_index(skeleton, bone)])
    positions, normals, joints, weights, indices, draws = [], [], [], [], [], []
    base = 0
    for item, part_bone in [(item, None) for item in body.meshes] + list(body.parts):
        if part_bone is None:
            local = np.array([slot_of[name] for name in item.bones])
            joint = local[item.joints]
            weight = item.weights
        else:
            joint = np.zeros_like(item.joints)
            joint[:, 0] = part_slots[part_bone]
            weight = np.zeros_like(item.weights)
            weight[:, 0] = 1.0
        draws.append({"name": item.name, "start": int(sum(len(i) for i in indices)), "count": int(len(item.indices))})
        positions.append(item.positions)
        normals.append(item.normals)
        joints.append(joint)
        weights.append(weight)
        indices.append(item.indices + base)
        base += len(item.positions)
    return {
        "color": body.color,
        "vertices": int(base),
        "positions": _b64(np.concatenate(positions), "<f4"),
        "normals": _b64(np.round(np.concatenate(normals) * NORMAL_SCALE), "<i1"),
        "joints": _b64(np.concatenate(joints), "<u1"),
        "weights": _b64(np.round(np.concatenate(weights) * 255.0), "<u1"),
        "indices": _b64(np.concatenate(indices), "<u4"),
        "draws": draws,
        "slots": slot_count,
        "palette": _b64(palette, "<f4"),
    }


def _member_mesh(member: _Member) -> dict[str, object]:
    positions = np.concatenate([item.positions for item in member.meshes])
    normals = np.concatenate([item.normals for item in member.meshes])
    offsets = np.cumsum([0] + [len(item.positions) for item in member.meshes[:-1]])
    indices = np.concatenate([item.indices + offset for item, offset in zip(member.meshes, offsets)])
    return {
        "color": member.color,
        "positions": _b64(positions, "<f4"),
        "normals": _b64(np.round(normals * NORMAL_SCALE), "<i1"),
        "indices": _b64(indices, "<u4"),
        "count": int(len(indices)),
    }


def _basis(nose: np.ndarray, up: np.ndarray) -> np.ndarray | None:
    """Columns [right, up, nose] with right = up x nose; None when nose and up are parallel."""
    nose = nose / np.linalg.norm(nose)
    right = np.cross(up, nose)
    length = np.linalg.norm(right)
    if length < 1e-6:
        return None
    right = right / length
    return np.stack([right, np.cross(nose, right), nose], axis=1)


def _member_matrices(member: _Member, track: Track, mount_axes: dict[str, np.ndarray]) -> tuple[np.ndarray, np.ndarray]:
    """(frames, members, 12) model matrices and (frames, members) visibility of one group."""
    local = _basis(_axis(member.nose), _axis(member.up))
    frame_count, count, _ = track.positions.shape
    matrices = np.zeros((frame_count, count, 12))
    visible = np.zeros((frame_count, count), dtype=np.uint8)
    world_up = np.array([0.0, 1.0, 0.0])
    for m in range(count):
        last = None
        for frame in range(frame_count):
            position = track.positions[frame, m]
            if not np.all(np.isfinite(position)):
                continue
            facing = None if track.facing is None else track.facing[frame, m]
            if facing is not None and np.all(np.isfinite(facing)):
                world = _basis(facing, world_up)
                if world is None:
                    world = last
            else:
                world = _basis(mount_axes[member.dock_nose][frame, m], mount_axes[member.dock_up][frame, m])
            if world is None:
                raise SpecError(f"{track.name} member {m}, frame {frame}: no orientation (nose straight up from rest)")
            last = world
            rotation = world @ local.T
            matrix = np.zeros((3, 4))
            matrix[:, :3] = rotation
            matrix[:, 3] = position
            matrices[frame, m] = matrix.ravel()
            visible[frame, m] = 1
    return matrices, visible


def _mount_axes(group: Deploy | Static, paths: ScenePaths) -> dict[str, np.ndarray]:
    """Engine bone axes of the group's animated mounts, (frames, members, 3) per signed axis name."""
    bone_path = group.anchor_path if isinstance(group, Deploy) else group.path
    axes = {}
    for name in "xyz":
        world = paths.mounted_dir_path(rfu_to_engine(bone_path.axes[name]))
        axes[name] = world
        axes["-" + name] = -world
    return axes


def _option_payload(stage: StageSpec, item: Computed, frame_count: int) -> dict[str, object]:
    groups = []
    for group, track in zip(item.option.groups, item.tracks):
        matrices, visible = _member_matrices(stage.member, track, _mount_axes(group, item.paths))
        groups.append({"name": track.name, "count": int(track.positions.shape[1]),
                       "matrices": _b64(matrices, "<f4"), "visible": _b64(visible, "<u1")})
    return {"key": item.option.key, "label": item.option.label,
            "events": [list(event) for event in item.option.events], "groups": groups,
            "camera": camera_payload(stage.cameras[item.option.key], frame_count)}


def _check_still(item: Computed) -> None:
    """The body is drawn where its motion clip puts it, so the unit itself must stand at the origin."""
    paths = item.paths
    if np.abs(paths.unit).max() > 1e-6 or np.abs(paths.body - np.eye(3)).max() > 1e-6:
        raise SpecError(f"trajectory option {item.option.key}: the stage needs the unit standing still at the "
                        "origin without body_spin (its motion clip carries the body's movement)")


@dataclass(frozen=True)
class MemberFrames:
    """One deploy group of a shown option as the stage draws it."""

    name: str
    bones: tuple[str, ...]  # each member's mount bone
    matrices: np.ndarray  # (frames, members, 3, 4): the member mesh's x, y, z axes and origin, unit engine axes
    flying: np.ndarray  # (frames, members) bool: off its mount (oriented by its flight, not the mount)


def member_frames(stage: StageSpec, key: str) -> list[MemberFrames]:
    """The deploy groups of option `key` on every frame of figure.stat_frames, with the unit's feet
    at the origin facing +z (the stage page's own matrices)."""
    if key not in stage.options:
        raise SpecError(f"option {key!r} is not shown on the stage (options {list(stage.options)})")
    spec = stage.trajectory
    item = compute(spec, (spec.option(key),))[0]
    _check_still(item)
    groups = []
    for group, track in zip(item.option.groups, item.tracks):
        if not isinstance(group, Deploy):
            continue
        matrices, _visible = _member_matrices(stage.member, track, _mount_axes(group, item.paths))
        frame_count, count = matrices.shape[:2]
        flying = np.isfinite(track.facing[..., 0]) if track.facing is not None else np.zeros((frame_count, count), bool)
        groups.append(MemberFrames(name=track.name, bones=group.anchor_path.bones,
                                   matrices=matrices.reshape(frame_count, count, 3, 4), flying=flying))
    return groups


def build_payload(stage: StageSpec) -> dict[str, object]:
    spec = stage.trajectory
    frame_count = spec.figure.stat_frames
    computed = compute(spec, tuple(spec.option(key) for key in stage.options))
    for item in computed:
        _check_still(item)
    return {
        "title": stage.title,
        "subtitle": stage.subtitle,
        "fps": spec.scene.fps,
        "frames": frame_count,
        "body": _body_payload(stage, frame_count),
        "member": _member_mesh(stage.member),
        "options": [_option_payload(stage, item, frame_count) for item in computed],
    }


def write_stage(stage: StageSpec, template: Path, output: Path) -> None:
    page = template.read_text(encoding="utf-8")
    if page.count(PLACEHOLDER) != 1:
        raise ValueError(f"{template}: expected exactly one {PLACEHOLDER}")
    payload = json.dumps(build_payload(stage), ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(page.replace(PLACEHOLDER, payload), encoding="utf-8", newline="\n")
