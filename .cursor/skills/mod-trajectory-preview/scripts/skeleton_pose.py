"""Pose a unit skeleton for previews: every bone's position and axes in [right, up, forward].

Inputs are `exvs2-json inspect --pretty` outputs, so the project's own readers decode the files
(including Anim 1.2 held tracks):

    exvs2_json inspect <body>.nusktb --pretty > skel.json
    exvs2_json inspect <clip>.nuanmb --pretty > clip.json        (optional)
    python skeleton_pose.py skel.json [--anim clip.json --frame 0] -o <unit>.pose.json

Without --anim the bind pose is used (often a T-pose: arms and everything on them are not where
they are in game). With --anim, an animated bone takes the clip's rotation / translation / scale
unless the track's override flag says to keep the skeleton's value, the same rule the game uses.
Compensate scale is not applied (no effect on positions for the unit-scale clips seen so far).

The model faces +Z with +Y up, like the engine, so a model point (x, y, z) is [right, up,
forward] = (-x, y, z).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

from trajlib.geometry import rfu_to_engine

Matrix = np.ndarray


def _read_inspect(path: Path, expected: str) -> dict:
    document = json.loads(path.read_text(encoding="utf-8"))
    kind = document.get("detectedType")
    if kind != expected:
        raise SystemExit(f"{path}: detectedType is {kind!r}, expected {expected!r} (exvs2-json inspect output)")
    return document["data"]


def _quat_matrix(q: list[float]) -> Matrix:
    x, y, z, w = q
    norm = np.sqrt(x * x + y * y + z * z + w * w)
    if norm <= 1e-12:
        raise SystemExit(f"zero-length rotation quaternion {q}")
    x, y, z, w = x / norm, y / norm, z / norm, w / norm
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def _compose(translation: np.ndarray, rotation: Matrix, scale: np.ndarray) -> Matrix:
    local = np.eye(4)
    local[:3, :3] = rotation * scale[None, :]
    local[:3, 3] = translation
    return local


def _clip_locals(anim: dict, frame: int) -> dict[str, dict]:
    """Bone name -> {"value": transform at `frame`, "flags": override flags} from Transform groups."""
    final = anim["final_frame_index"]
    if frame > final:
        raise SystemExit(f"--frame {frame} is after the clip's final frame {final}")
    found: dict[str, dict] = {}
    for group in anim["groups"]:
        if group["group_type"] != "Transform":
            continue
        for node in group["nodes"]:
            for track in node["tracks"]:
                values = track["values"].get("Transform")
                if values is None:
                    raise SystemExit(f"{node['name']}: Transform track without Transform values")
                value = values[0] if len(values) == 1 else values[frame]
                found[node["name"]] = {"value": value, "flags": track["transform_flags"]}
    return found


def _bone_local(bind: Matrix, clip: dict | None) -> Matrix:
    if clip is None:
        return bind
    scale_bind = np.linalg.norm(bind[:3, :3], axis=0)
    rotation_bind = bind[:3, :3] / scale_bind[None, :]
    value, flags = clip["value"], clip["flags"]
    translation = bind[:3, 3] if flags["override_translation"] else np.array(value["translation"], dtype=float)
    rotation = rotation_bind if flags["override_rotation"] else _quat_matrix(value["rotation"])
    scale = scale_bind if flags["override_scale"] else np.array(value["scale"], dtype=float)
    return _compose(translation, rotation, scale)


def pose(skeleton: dict, anim: dict | None, frame: int) -> tuple[list[dict], list[str]]:
    bones = skeleton["bones"]
    clip = _clip_locals(anim, frame) if anim is not None else {}
    names = {bone["name"] for bone in bones}
    unmatched = sorted(name for name in clip if name not in names)
    worlds: list[Matrix] = []
    result = []
    for index, bone in enumerate(bones):
        parent = bone["parent_index"]
        if parent is not None and parent >= index:
            raise SystemExit(f"bone {index} {bone['name']}: parent {parent} comes after it")
        # Skeleton matrices are row-major with the translation in the last row.
        bind = np.array(bone["transform"], dtype=float).T
        local = _bone_local(bind, clip.get(bone["name"]))
        world = local if parent is None else worlds[parent] @ local
        worlds.append(world)
        axes = {}
        for column, axis in enumerate("xyz"):
            direction = world[:3, column]
            length = np.linalg.norm(direction)
            axes[axis] = [round(float(v), 5) for v in _to_rfu(direction / length if length > 1e-12 else direction)]
        result.append({
            "name": bone["name"],
            "parent": parent,
            "position": [round(float(v), 4) for v in _to_rfu(world[:3, 3])],
            "axes": axes,
            "animated": bone["name"] in clip,
        })
    return result, unmatched


def _to_rfu(engine: np.ndarray) -> np.ndarray:
    # The engine mapping is its own inverse: (x, y, z) <-> (-right, up, forward).
    return rfu_to_engine(engine)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("skeleton", type=Path, help="exvs2-json inspect output of a .nusktb")
    parser.add_argument("--anim", type=Path, help="exvs2-json inspect output of a .nuanmb")
    parser.add_argument("--frame", type=int, default=0, help="clip frame (only with --anim)")
    parser.add_argument("-o", "--output", type=Path, required=True)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if args.anim is None and args.frame != 0:
        parser.error("--frame needs --anim")
    skeleton = _read_inspect(args.skeleton, "nusktb")
    anim = _read_inspect(args.anim, "nuanmb") if args.anim is not None else None
    bones, unmatched = pose(skeleton, anim, args.frame)
    document = {
        "skeleton": str(args.skeleton),
        "anim": None if args.anim is None else str(args.anim),
        "frame": None if args.anim is None else args.frame,
        "space": "[right, up, forward], unit feet at the origin, facing forward",
        "unmatched_clip_nodes": unmatched,
        "bones": bones,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, ensure_ascii=False, indent=1), encoding="utf-8", newline="\n")
    animated = sum(1 for bone in bones if bone["animated"])
    print(f"{len(bones)} bones, {animated} posed by the clip, {len(unmatched)} clip nodes not in the skeleton")
    print(f"wrote {args.output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
