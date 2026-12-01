"""Skeleton posing shared by skeleton_pose.py, bone_path.py and the stage page.

Inputs are `exvs2-json inspect` outputs, so the project's own readers decode the files (including
Anim 1.2 held tracks). Matrices are in the model's own space (engine axes: the model faces +Z, +Y
up, and a model point (x, y, z) is [right, up, forward] = (-x, y, z)), column vectors, 4x4.

An animated bone takes the clip's rotation / translation / scale unless the track's override flag
says to keep the skeleton's value, the same rule the game uses. Compensate scale is not applied
(no effect on positions for the unit-scale clips seen so far).

Aims adjust a pose on top of the clip: a bone turns (about its own position, by the shortest
rotation) until the line to one of its direct children points along a given direction; its
children follow. With a weight below 1 the turn is that fraction of the full one.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np

Matrix = np.ndarray
PARALLEL = 1e-9


class SkeletonError(ValueError):
    """An inspect file is not what the caller asked for, or a clip cannot pose the skeleton."""


@dataclass(frozen=True)
class Aim:
    bone: str
    toward: str  # a direct child of `bone`: the line bone -> child is what gets aimed
    direction: np.ndarray  # engine axes, unit length


def _shortest_turn(current: np.ndarray, target: np.ndarray, weight: float, where: str) -> Matrix:
    """Rotation by `weight` of the shortest turn taking direction `current` onto `target`."""
    current = current / np.linalg.norm(current)
    axis = np.cross(current, target)
    sine = float(np.linalg.norm(axis))
    cosine = float(np.dot(current, target))
    if sine < PARALLEL:
        if cosine > 0:
            return np.eye(3)
        raise SkeletonError(f"{where}: the target is exactly opposite the bone, the turn has no axis")
    axis /= sine
    angle = np.arctan2(sine, cosine) * weight
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * (k @ k)


def read_inspect(path: Path, expected: str) -> dict:
    """The `data` of an exvs2-json inspect output of `expected` type."""
    document = json.loads(path.read_text(encoding="utf-8"))
    kind = document.get("detectedType")
    if kind != expected:
        raise SkeletonError(f"{path}: detectedType is {kind!r}, expected {expected!r} (exvs2-json inspect output)")
    return document["data"]


def quat_matrix(q: list[float]) -> Matrix:
    x, y, z, w = q
    norm = np.sqrt(x * x + y * y + z * z + w * w)
    if norm <= 1e-12:
        raise SkeletonError(f"zero-length rotation quaternion {q}")
    x, y, z, w = x / norm, y / norm, z / norm, w / norm
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def compose(translation: np.ndarray, rotation: Matrix, scale: np.ndarray) -> Matrix:
    local = np.eye(4)
    local[:3, :3] = rotation * scale[None, :]
    local[:3, 3] = translation
    return local


def final_frame(anim: dict) -> int:
    """Index of the clip's last frame."""
    return int(anim["final_frame_index"])


def clip_locals(anim: dict, frame: int) -> dict[str, dict]:
    """Bone name -> {"value": transform at `frame`, "flags": override flags} from Transform groups."""
    final = final_frame(anim)
    if frame < 0 or frame > final:
        raise SkeletonError(f"frame {frame} is outside the clip (0 .. {final})")
    found: dict[str, dict] = {}
    for group in anim["groups"]:
        if group["group_type"] != "Transform":
            continue
        for node in group["nodes"]:
            for track in node["tracks"]:
                values = track["values"].get("Transform")
                if values is None:
                    raise SkeletonError(f"{node['name']}: Transform track without Transform values")
                value = values[0] if len(values) == 1 else values[frame]
                found[node["name"]] = {"value": value, "flags": track["transform_flags"]}
    return found


def bone_local(bind: Matrix, clip: dict | None) -> Matrix:
    if clip is None:
        return bind
    scale_bind = np.linalg.norm(bind[:3, :3], axis=0)
    rotation_bind = bind[:3, :3] / scale_bind[None, :]
    value, flags = clip["value"], clip["flags"]
    translation = bind[:3, 3] if flags["override_translation"] else np.array(value["translation"], dtype=float)
    rotation = rotation_bind if flags["override_rotation"] else quat_matrix(value["rotation"])
    scale = scale_bind if flags["override_scale"] else np.array(value["scale"], dtype=float)
    return compose(translation, rotation, scale)


def _bind(bone: dict) -> Matrix:
    # Skeleton matrices are row-major with the translation in the last row.
    return np.array(bone["transform"], dtype=float).T


def check_aims(skeleton: dict, aims: tuple[Aim, ...]) -> None:
    """Every aimed bone exists, once, and its `toward` bone is a direct child of it."""
    index_of = {bone["name"]: index for index, bone in enumerate(skeleton["bones"])}
    seen = set()
    for aim in aims:
        if aim.bone in seen:
            raise SkeletonError(f"aim {aim.bone}: aimed twice")
        seen.add(aim.bone)
        for name in (aim.bone, aim.toward):
            if name not in index_of:
                raise SkeletonError(f"aim {aim.bone}: bone {name!r} is not in the skeleton")
        if skeleton["bones"][index_of[aim.toward]]["parent_index"] != index_of[aim.bone]:
            raise SkeletonError(f"aim {aim.bone}: {aim.toward} is not a direct child of it")


def world_matrices(skeleton: dict, anim: dict | None, frame: int, aims: tuple[Aim, ...] = (),
                   weight: float = 0.0) -> tuple[Matrix, set[str]]:
    """(bones, 4, 4) world matrices of every bone at a clip frame (the bind pose without a clip),
    with `aims` applied at `weight`, and the names of the clip nodes the skeleton does not have."""
    bones = skeleton["bones"]
    clip = clip_locals(anim, frame) if anim is not None else {}
    names = {bone["name"] for bone in bones}
    index_of = {bone["name"]: index for index, bone in enumerate(bones)}
    aimed = {aim.bone: aim for aim in aims} if weight > 0.0 else {}
    worlds = np.empty((len(bones), 4, 4))
    for index, bone in enumerate(bones):
        parent = bone["parent_index"]
        if parent is not None and parent >= index:
            raise SkeletonError(f"bone {index} {bone['name']}: parent {parent} comes after it")
        local = bone_local(_bind(bone), clip.get(bone["name"]))
        worlds[index] = local if parent is None else worlds[parent] @ local
        aim = aimed.get(bone["name"])
        if aim is not None:
            child = bones[index_of[aim.toward]]
            child_local = bone_local(_bind(child), clip.get(child["name"]))
            current = (worlds[index] @ child_local)[:3, 3] - worlds[index][:3, 3]
            turn = _shortest_turn(current, aim.direction, weight, f"aim {aim.bone}")
            worlds[index][:3, :3] = turn @ worlds[index][:3, :3]
    return worlds, {name for name in clip if name not in names}


def bone_index(skeleton: dict, name: str) -> int:
    for index, bone in enumerate(skeleton["bones"]):
        if bone["name"] == name:
            return index
    raise SkeletonError(f"bone {name!r} is not in the skeleton")


def clip_frame(anim: dict, scene_frame: int, start: int, hold: bool) -> int:
    """The clip frame shown at a scene frame when the clip starts at clip frame `start`; past the
    clip's end it holds the last frame when `hold` is set, otherwise that is an error."""
    frame = start + scene_frame
    final = final_frame(anim)
    if frame > final:
        if not hold:
            raise SkeletonError(f"scene frame {scene_frame} needs clip frame {frame}, after the last frame {final} "
                                "(allow holding the last frame explicitly)")
        return final
    return frame
