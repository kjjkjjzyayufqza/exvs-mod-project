#!/usr/bin/env python3
"""Metadata-only inventory of every FHM2D pack in one dplcache folder.

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.
Reads each pack's compressed metadata only (no payload, nothing extracted)
and writes one JSON record per pack: member count, file-type histogram,
tree folder shape, hashed-entry count and every authoring path the pack
still carries. The JSON is the base for the cross-version data-mining
scripts in this folder.

Usage:
  python tools/datamine/pack_inventory.py --dplcache <dir> --output <json>
      [--paths-tsv <tsv>]

--paths-tsv also writes one "<pack hash><TAB><path>" line per authoring path,
with the build-machine prefix up to the data root removed and "/" separators.
"""

from __future__ import annotations

import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
import json
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fhm2d_reader import Fhm2dArchive  # noqa: E402

WORKERS = 8
CHUNK = 64
DATA_ROOT_MARKER = "/data/x64/"
FILE_TYPE_NAMES = {
    0x0A: "nushdb", 0x0B: "nutexb", 0x0C: "nusktb", 0x0D: "numatb", 0x0E: "numshb",
    0x0F: "numdlb", 0x13: "nuhlpb", 0x14: "nus3bank", 0x17: "nudnbb", 0x18: "nufxlb",
    0x19: "nurpdb",
}


def describe(path_text: str) -> dict:
    path = Path(path_text)
    record: dict = {"hash": path.stem.upper().replace("0X", "0x"), "bytes": path.stat().st_size}
    try:
        archive = Fhm2dArchive(path)
    except (ValueError, OSError) as exc:
        record["error"] = str(exc)
        return record
    types = Counter(FILE_TYPE_NAMES.get(m.type_id, f"bin_{m.type_id:02x}") for m in archive.members)
    top_folders = Counter(t.folder_path[0] for t in archive.tree
                          if t.kind == "Item" and t.folder_path)
    record.update({
        "members": len(archive.members),
        "types": dict(sorted(types.items())),
        "itemsPerTopFolder": {str(k): v for k, v in sorted(top_folders.items())},
        "hashedEntries": sum(1 for t in archive.tree if t.unk1 != "00000000"),
        "authoringPaths": sorted({m.authoring_path for m in archive.members if m.authoring_path}),
    })
    return record


def relative_authoring_path(path: str) -> str:
    normalized = path.replace("\\", "/")
    marker = normalized.lower().find(DATA_ROOT_MARKER)
    if marker < 0:
        raise ValueError(f"authoring path without a data root: {path}")
    return normalized[marker + len(DATA_ROOT_MARKER):]


def write_paths_tsv(records: list[dict], target: Path) -> int:
    lines = sorted(
        (relative_authoring_path(path), record["hash"])
        for record in records for path in record.get("authoringPaths", [])
    )
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text("\n".join(f"{pack}\t{path}" for path, pack in lines), encoding="utf-8")
    return len(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dplcache", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--paths-tsv", type=Path, help="also write the authoring paths as TSV")
    args = parser.parse_args(argv)
    if not args.dplcache.is_dir():
        raise SystemExit(f"dplcache folder not found: {args.dplcache}")
    packs = sorted(str(p) for p in args.dplcache.glob("*.fhm2d"))
    if not packs:
        raise SystemExit(f"no .fhm2d packs in {args.dplcache}")
    started = time.perf_counter()
    with ProcessPoolExecutor(max_workers=WORKERS) as pool:
        records = list(pool.map(describe, packs, chunksize=CHUNK))
    errors = [r for r in records if "error" in r]
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps({
        "source": str(args.dplcache),
        "packCount": len(records),
        "errorCount": len(errors),
        "packs": records,
    }, ensure_ascii=False, indent=1), encoding="utf-8")
    with_paths = sum(1 for r in records if r.get("authoringPaths"))
    if args.paths_tsv:
        count = write_paths_tsv(records, args.paths_tsv)
        print(f"{count} authoring paths -> {args.paths_tsv}")
    print(f"{len(records)} packs, {len(errors)} errors, {with_paths} with authoring paths, "
          f"{time.perf_counter() - started:.1f} s -> {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
