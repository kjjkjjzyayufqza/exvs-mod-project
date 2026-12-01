"""Bake a stage option's members for a game plugin: where each member is on every frame, as drawn.

    python member_paths.py <stage.json> --option Y -o <name>.members.json

For each deploy group of option Y the file holds, per member (one per mount bone, in the spec's
anchor order): `launch`, the first frame it is off its mount; `settle`, the frame from which it
never moves again; and `matrices`, one per frame launch .. settle: the 3x4 matrix (row-major, three
rows of four) whose columns are the member mesh's x, y, z axes and origin in the unit's engine axes
(x the unit's left, y up, z forward, the unit's feet at the origin), the matrix the stage page draws
the mesh with. The scene runs over figure.stat_frames; a member must leave its mount once and stay
off it to the last frame, and stand still from `settle` on (a performance that ends in a held
formation), or the bake is refused.

A plugin plays it from the unit's live position and facing, so the members follow the unit as the
spec's slots do (`follow`). Mount positions at launch come from the stage's bone paths: a plugin
should fade from the live mount to the baked path over the first frames of each flight.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

from trajlib.model import SpecError
from trajlib.patterns import SimulationError
from trajlib.stage import load_stage, member_frames

STILL = 1e-4
DECIMALS = 5


def _member(matrices: np.ndarray, flying: np.ndarray, where: str) -> dict[str, object]:
    off = np.flatnonzero(flying)
    if off.size == 0:
        raise SpecError(f"{where}: never leaves its mount")
    launch = int(off[0])
    if not flying[launch:].all():
        docked = launch + int(np.flatnonzero(~flying[launch:])[0])
        raise SpecError(f"{where}: back on its mount on frame {docked}; only a held formation can be baked")
    moved = np.abs(matrices[launch:] - matrices[-1]).max(axis=(1, 2)) > STILL
    settle = launch + (int(np.flatnonzero(moved)[-1]) + 1 if moved.any() else 0)
    if settle >= len(matrices) - 1:
        raise SpecError(f"{where}: still moving on the last frame; raise figure.stat_frames")
    rows = np.round(matrices[launch:settle + 1].reshape(-1, 12), DECIMALS)
    return {"launch": launch, "settle": settle, "matrices": rows.tolist()}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--option", required=True)
    parser.add_argument("-o", "--output", type=Path, required=True)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    try:
        stage = load_stage(args.stage)
        groups = []
        for group in member_frames(stage, args.option):
            members = [_member(group.matrices[:, m], group.flying[:, m], f"{group.name} member {m} ({bone})")
                       for m, bone in enumerate(group.bones)]
            groups.append({"name": group.name, "bones": list(group.bones), "members": members})
        if not groups:
            raise SpecError(f"option {args.option} has no deploy group")
    except (SpecError, SimulationError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    document = {"tool": "member_paths", "stage": str(args.stage), "option": args.option,
                "fps": stage.trajectory.scene.fps, "frames": stage.trajectory.figure.stat_frames,
                "space": "columns = member mesh x, y, z axes and origin; unit engine axes (x left, y up, z forward), "
                         "feet at the origin",
                "groups": groups}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, ensure_ascii=False), encoding="utf-8", newline="\n")
    for group in groups:
        spans = [(m["launch"], m["settle"]) for m in group["members"]]
        print(f"{group['name']}: {len(spans)} members, launch {min(s[0] for s in spans)}..{max(s[0] for s in spans)}, "
              f"settled by {max(s[1] for s in spans)}")
    print(f"wrote {args.output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
