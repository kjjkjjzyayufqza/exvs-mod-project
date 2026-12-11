#!/usr/bin/env python3
"""Where is each unit id referenced outside the id table and the roster?

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.

Scans every plain-data pack of one version (members all type 0x00: lists,
mission scripts, unit scripts, param tables), loose files given with
--extra-dir, and the executable. Param/list tables store ids little endian on
4-byte boundaries; MSC bytecode stores immediates big endian at any offset, so
an id counts as referenced by a pack when either form is found there. The id
table pack and the roster pack are excluded (they define the ids).

Output: <output> JSON, id -> [{pack, packName, form}], plus a printed count.

Usage:
  python tools/datamine/id_references.py --version ob --root D:/exvs_research
      --dplcache <dir> --exe <exe> --name-map <json> --output <json>
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from concurrent.futures import ProcessPoolExecutor
import json
from pathlib import Path
import sys
import time

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fhm2d_reader import Fhm2dArchive  # noqa: E402
from motion_usage import plain_data_packs, windows  # noqa: E402

WORKERS = 8
DEFINING_PACKS = {"0x036B9E67", "0xDFD38C70"}  # character_id_table, character_list
_IDS: np.ndarray | None = None


def init_worker(ids: np.ndarray) -> None:
    global _IDS
    _IDS = ids


def read_members(path: Path) -> tuple[str, list[bytes]]:
    """Each member separately, so 4-byte alignment restarts at every member."""
    if path.suffix.lower() == ".fhm2d":
        archive = Fhm2dArchive(path)
        return (path.stem.upper().replace("0X", "0x"),
                [archive.member_data(m) for m in archive.members])
    return path.name, [path.read_bytes()]


def scan(path_text: str) -> tuple[str, list[int], list[int]]:
    name, members = read_members(Path(path_text))
    found_le: set[int] = set()
    found_be: set[int] = set()
    for data in members:
        le, be = windows(data)
        aligned_le = le[::4]
        found_le.update(aligned_le[np.isin(aligned_le, _IDS)].tolist())
        found_be.update(be[np.isin(be, _IDS)].tolist())
    return name, sorted(found_le), sorted(found_be)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", required=True)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--dplcache", required=True, type=Path)
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--name-map", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--extra-dir", action="append", default=[], type=Path)
    args = parser.parse_args(argv)
    started = time.perf_counter()
    units = json.loads((args.root / "_shared" / "unit_registry.json").read_text(encoding="utf-8"))
    ids = np.array(sorted(u["id"] for u in units if u[args.version]["inIdTable"]), dtype=np.uint32)
    names = {e["hashName"].upper().replace("0X", "0x"): e["name"] for e in
             json.loads(args.name_map.read_text(encoding="utf-8"))["entries"]}
    paths = [str(args.dplcache / f"{p}.fhm2d") for p in plain_data_packs(args.root, args.version)
             if p not in DEFINING_PACKS]
    paths += [str(f) for folder in args.extra_dir for f in sorted(folder.rglob("*")) if f.is_file()]
    refs: dict[int, list[dict]] = defaultdict(list)
    with ProcessPoolExecutor(max_workers=WORKERS, initializer=init_worker, initargs=(ids,)) as pool:
        for name, found_le, found_be in pool.map(scan, paths, chunksize=8):
            for value in found_le:
                refs[value].append({"pack": name, "packName": names.get(name), "form": "le32"})
            for value in found_be:
                refs[value].append({"pack": name, "packName": names.get(name), "form": "be32"})
    init_worker(ids)
    exe_name = args.exe.name
    _, found_le, found_be = scan(str(args.exe))
    for value in set(found_le) | set(found_be):
        refs[value].append({"pack": exe_name, "packName": None, "form": "exe"})
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps({str(k): v for k, v in sorted(refs.items())},
                                      ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{ids.size} ids, {len(paths)} files scanned, {len(refs)} ids referenced, "
          f"{time.perf_counter() - started:.1f} s -> {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
