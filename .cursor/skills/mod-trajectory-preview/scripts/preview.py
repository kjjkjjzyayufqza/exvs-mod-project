"""Trajectory preview CLI for modded unit weapons, bits and funnels.

    python preview.py check  <spec.json>
    python preview.py stats  <spec.json>
    python preview.py render <spec.json> -o <out.png>
    python preview.py html   <spec.json> -o <out.html>
    python preview.py stage  <stage.json> -o <out.html>

Spec format: ../references/spec-format.md. Templates: ../templates/*.spec.json.
`stage` takes a stage spec (trajlib/stage.py): the options on the unit's real models, motion clip
and game camera, in a WebGL page.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from trajlib.export import write_html
from trajlib.model import Spec, SpecError
from trajlib.patterns import SimulationError
from trajlib.render import Computed, compute, render
from trajlib.spec import load_spec
from trajlib.stage import load_stage, write_stage
from trajlib.stats import group_stats

TEMPLATES = Path(__file__).resolve().parent.parent / "templates"
VIEWER_TEMPLATE = TEMPLATES / "viewer.html"
STAGE_TEMPLATE = TEMPLATES / "stage.html"


def _report(spec: Spec, computed: list[Computed]) -> None:
    for item in computed:
        stats = item.stats
        closest = f"{stats['closest']:.2f}" if "closest" in stats else "-"
        print(
            f"[{item.option.key}] members {stats['count']}  closest {closest}  lowest {stats['lowest']:.2f}  "
            f"highest {stats['highest']:.2f}  reach {stats['reach']:.2f}  over {stats['stat_frames']} frames"
        )
        for track in item.tracks:
            group = group_stats(track, item.paths.unit)
            per_second = group.max_speed * spec.scene.fps
            print(
                f"    {track.kind:<10} n={group.count:<3} max speed {group.max_speed:.2f}/frame "
                f"({per_second:.0f}/s)  lowest {group.lowest:.2f}  reach {group.reach:.2f}  {track.name}"
            )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("check", "stats", "render", "html", "stage"))
    parser.add_argument("spec", type=Path)
    parser.add_argument("-o", "--output", type=Path)
    args = parser.parse_args()
    # Group names are usually Chinese; a GBK Windows console would garble them.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if args.command in ("render", "html", "stage") and args.output is None:
        parser.error(f"{args.command} needs -o <output>")
    try:
        if args.command == "stage":
            write_stage(load_stage(args.spec), STAGE_TEMPLATE, args.output)
            print(f"wrote {args.output}")
            return 0
        spec = load_spec(args.spec)
        if args.command == "check":
            print(f"ok: {len(spec.options)} option(s), views {', '.join(spec.figure.views)}")
        elif args.command == "stats":
            _report(spec, compute(spec, spec.options))
        elif args.command == "render":
            _report(spec, render(spec, args.output))
            print(f"wrote {args.output}")
        else:
            write_html(spec, VIEWER_TEMPLATE, args.output)
            print(f"wrote {args.output}")
    except SpecError as error:
        print(f"spec error: {error}", file=sys.stderr)
        return 2
    except SimulationError as error:
        print(f"simulation error: {error}", file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
