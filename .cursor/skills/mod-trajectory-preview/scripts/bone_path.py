"""Bone paths for previews: chosen bones' positions and axes on every frame of a clip.

    exvs2_json inspect <model>.nusktb --pretty > skel.json
    exvs2_json inspect <clip>.nuanmb --pretty > clip.json
    python bone_path.py skel.json --anim clip.json --bones A,B --frames 180 [--start 0]
                        [--hold | --end N] [--origin right,up,forward] -o <name>.path.json
    python bone_path.py skel.json --motion <name>.motion.json --bones A,B --frames 180 -o <name>.path.json

Scene frame f shows clip frame start + f. A scene longer than the clip needs --hold (the last clip
frame stays), so a short clip never freezes silently. --end N stops on clip frame N instead: later
scene frames keep showing it (a formation that freezes part way through the clip). --motion takes a
motion file instead (trajlib/motion.py: a time map over the clip and a pose layer), the same file
the stage page plays, so mounts move exactly like the drawn body. --origin moves the whole model:
where its root sits relative to the unit's feet, [right, up, forward]. Positions and axes are in
[right, up, forward] from the unit's feet, the unit facing forward (the space of pose files).

Specs use these files for anchors that move with an animated model (`anchors.path`) and for slots
that follow animated bones (`slots.path`).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

from skeleton_pose import bone_axes
from trajlib.geometry import rfu_to_engine
from trajlib.motion import MotionPlan, clip_plan, load_motion, stop_plan
from trajlib.skeleton import SkeletonError, bone_index, read_inspect


def _origin(text: str) -> np.ndarray:
    parts = text.split(",")
    if len(parts) != 3:
        raise SystemExit(f"--origin {text!r}: expected right,up,forward")
    try:
        return np.array([float(part) for part in parts])
    except ValueError as error:
        raise SystemExit(f"--origin {text!r}: {error}") from error


def build(skeleton: dict, plan: MotionPlan, names: list[str], frames: int, origin: np.ndarray) -> dict[str, dict]:
    plan.check(skeleton)
    indices = [bone_index(skeleton, name) for name in names]
    paths = {name: {"positions": [], "axes": {"x": [], "y": [], "z": []}} for name in names}
    for scene_frame in range(frames):
        worlds = plan.world(skeleton, scene_frame)
        for name, index in zip(names, indices):
            world = worlds[index]
            position = rfu_to_engine(world[:3, 3]) + origin
            paths[name]["positions"].append([round(float(v), 4) for v in position])
            for axis, direction in bone_axes(world).items():
                paths[name]["axes"][axis].append(direction)
    return paths


def _plan(args: argparse.Namespace, parser: argparse.ArgumentParser) -> MotionPlan:
    if (args.anim is None) == (args.motion is None):
        parser.error("give exactly one of --anim or --motion")
    if args.motion is not None:
        if args.start != 0 or args.hold or args.end is not None:
            parser.error("--start, --hold and --end belong to --anim (a motion file has its own time map)")
        return load_motion(args.motion)
    if args.hold and args.end is not None:
        parser.error("--hold and --end exclude each other (--end already holds its frame)")
    anim = read_inspect(args.anim, "nuanmb")
    if args.end is not None:
        return stop_plan(anim, args.start, args.end)
    return clip_plan(anim, args.start, args.hold)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("skeleton", type=Path, help="exvs2-json inspect output of a .nusktb")
    parser.add_argument("--anim", type=Path, help="exvs2-json inspect output of a .nuanmb")
    parser.add_argument("--motion", type=Path, help="motion file (trajlib/motion.py)")
    parser.add_argument("--bones", required=True, help="comma-separated bone names")
    parser.add_argument("--frames", type=int, required=True, help="scene frames to write")
    parser.add_argument("--start", type=int, default=0, help="clip frame shown at scene frame 0")
    parser.add_argument("--hold", action="store_true", help="hold the clip's last frame after its end")
    parser.add_argument("--end", type=int, help="stop on this clip frame; later scene frames keep showing it")
    parser.add_argument("--origin", default="0,0,0", help="the model root from the unit's feet: right,up,forward")
    parser.add_argument("-o", "--output", type=Path, required=True)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if args.frames < 1 or args.start < 0:
        parser.error("--frames must be at least 1 and --start at least 0")
    names = [name.strip() for name in args.bones.split(",") if name.strip()]
    if not names:
        parser.error("--bones names no bone")
    origin = _origin(args.origin)
    try:
        plan = _plan(args, parser)
        skeleton = read_inspect(args.skeleton, "nusktb")
        paths = build(skeleton, plan, names, args.frames, origin)
    except SkeletonError as error:
        raise SystemExit(str(error)) from error
    document = {
        "tool": "bone_path",
        "skeleton": str(args.skeleton),
        "anim": None if args.anim is None else str(args.anim),
        "motion": None if args.motion is None else str(args.motion),
        "start": args.start,
        "frames": args.frames,
        "hold": args.hold,
        "end": args.end,
        "origin": [float(v) for v in origin],
        "space": "[right, up, forward], unit feet at the origin, facing forward",
        "bones": paths,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, ensure_ascii=False), encoding="utf-8", newline="\n")
    print(f"{len(names)} bones x {args.frames} frames ({'motion ' + str(args.motion) if args.motion else 'clip'})")
    print(f"wrote {args.output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
