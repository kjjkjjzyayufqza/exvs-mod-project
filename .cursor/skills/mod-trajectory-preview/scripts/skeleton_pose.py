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
from trajlib.skeleton import SkeletonError, read_inspect, world_matrices

Matrix = np.ndarray


def _to_rfu(engine: np.ndarray) -> np.ndarray:
    # The engine mapping is its own inverse: (x, y, z) <-> (-right, up, forward).
    return rfu_to_engine(engine)


def bone_axes(world: Matrix) -> dict[str, list[float]]:
    """Unit axes of a bone's world matrix, in [right, up, forward]."""
    axes = {}
    for column, axis in enumerate("xyz"):
        direction = world[:3, column]
        length = np.linalg.norm(direction)
        axes[axis] = [round(float(v), 5) for v in _to_rfu(direction / length if length > 1e-12 else direction)]
    return axes


def pose(skeleton: dict, anim: dict | None, frame: int) -> tuple[list[dict], list[str]]:
    worlds, unmatched = world_matrices(skeleton, anim, frame)
    animated = set()
    if anim is not None:
        animated = {node["name"] for group in anim["groups"] if group["group_type"] == "Transform"
                    for node in group["nodes"]}
    result = []
    for bone, world in zip(skeleton["bones"], worlds):
        result.append({
            "name": bone["name"],
            "parent": bone["parent_index"],
            "position": [round(float(v), 4) for v in _to_rfu(world[:3, 3])],
            "axes": bone_axes(world),
            "animated": bone["name"] in animated,
        })
    return result, sorted(unmatched)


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
    try:
        skeleton = read_inspect(args.skeleton, "nusktb")
        anim = read_inspect(args.anim, "nuanmb") if args.anim is not None else None
        bones, unmatched = pose(skeleton, anim, args.frame)
    except SkeletonError as error:
        raise SystemExit(str(error)) from error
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
