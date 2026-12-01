"""Write a stage page camera into the game's camera tables as a new clip.

    python camera_rows.py <stage.json> --option Y --name <clip name> --tables <camera/parameters>
                          [--table 02winlose.vgsht2] -o <out.vgsht2>

The camera of option Y (its shots use camera table row fields, trajlib/stage_camera.py) becomes the
clip crc32(<clip name>) in --table (default 02winlose.vgsht2, the result cameras), rows
crc32(<clip name>_1 ..) at the end of the table's CAMERA_DATA_NUM order; -o gets the whole new
table. --tables is the folder holding all four camera tables (00system, 01waza, 02winlose,
03cpubattle): they share one clip map in game, so the clip id has to be new in every one.

Read back: the written table is read with the same reader the stage page uses for game clips and
every frame of the clip (eye, look-at, field of view) is compared with the authored camera.
`sys_53(0x4, <clip id>)` plays it from a unit script. The camera origin offset (`origin_height` of
the stage camera) is the game's own and is not written.
"""

from __future__ import annotations

import argparse
import json
import sys
import zlib
from pathlib import Path

import numpy as np

from trajlib import camera_clip
from trajlib.camera_table import CameraTableError, add_clip
from trajlib.model import SpecError
from trajlib.stage_camera import StageCamera, camera_frames, load_camera

TABLE_NAMES = ("00system.vgsht2", "01waza.vgsht2", "02winlose.vgsht2", "03cpubattle.vgsht2")
TOLERANCE = 1e-3


def _stage_camera(stage: Path, option: str) -> StageCamera:
    data = json.loads(stage.read_text(encoding="utf-8"))
    cameras = data.get("cameras")
    if not isinstance(cameras, dict) or option not in cameras:
        raise SpecError(f"{stage}: no camera for option {option!r}")
    return load_camera(cameras[option], f"$.cameras.{option}", stage.resolve().parent)


def _read_back(path: Path, clip: int, camera: StageCamera) -> float:
    shots = camera_clip.clip_shots(camera_clip.read_table(path), clip)
    played = StageCamera(label="read back", shots=shots, start=0, origin_height=camera.origin_height)
    frames = int(camera_clip.total_frames(camera.shots)) + 1
    authored, written = camera_frames(camera, frames), camera_frames(played, frames)
    worst = 0.0
    for a, b in ((authored.eye, written.eye), (authored.target, written.target), (authored.fov, written.fov)):
        worst = max(worst, float(np.abs(a - b).max()))
    if not np.array_equal(authored.shot, written.shot):
        raise CameraTableError("the read-back clip switches shots on other frames")
    return worst


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--option", required=True)
    parser.add_argument("--name", required=True, help="clip text name (ASCII); the clip id is its CRC-32")
    parser.add_argument("--tables", type=Path, required=True, help="folder with the four camera tables")
    parser.add_argument("--table", default="02winlose.vgsht2", choices=TABLE_NAMES)
    parser.add_argument("-o", "--output", type=Path, required=True)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    try:
        camera = _stage_camera(args.stage, args.option)
        tables = {}
        for name in TABLE_NAMES:
            path = args.tables / name
            if not path.is_file():
                raise CameraTableError(f"{path} does not exist")
            tables[name] = path.read_bytes()
        data, records = add_clip(tables, args.table, camera, args.name)
        if args.output.resolve() in {(args.tables / name).resolve() for name in TABLE_NAMES}:
            raise CameraTableError("write to a new file; replace the table yourself after a backup")
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_bytes(data)
        clip = zlib.crc32(args.name.encode("ascii"))
        worst = _read_back(args.output, clip, camera)
        if worst > TOLERANCE:
            raise CameraTableError(f"read back differs from the authored camera by {worst:.5f}")
    except (SpecError, CameraTableError, camera_clip.CameraClipError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    print(json.dumps({"clip": f"0x{clip:08X}", "name": args.name, "table": args.table, "rows": records,
                      "output": str(args.output), "readBackMaxError": worst}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
