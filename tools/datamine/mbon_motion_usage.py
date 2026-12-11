#!/usr/bin/env python3
"""Find MBON motions that no script, param archive or executable references.

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.

MBON has no unit id table in its data: the eboot embeds the unit asset table
(356 rows of 15 little-endian u32: unit id + 14 archive hashes, 0xFFFFFFFF =
none). Column 2 is the param archive, column 3 the main MSC script, column 6
the motion archive. A motion archive is a container whose FHM holds a nested
FHM `001/`: its first member is a big-endian table (count + motion hashes
sorted as signed 32-bit values) and member k+1 is motion k. Each motion is classified as:

  own      found in the unit's own MSC or param archive
  other    found only in another unit's MSC or param archive
  exe      found only in the eboot
  none     found nowhere

Every 4-byte window is matched in both byte orders. Nothing is extracted.

Usage:
  python tools/datamine/mbon_motion_usage.py --archives <CUSA15006/archives>
      --eboot <decrypted eboot ELF> --output <json>
"""

from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import struct
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from motion_usage import windows  # noqa: E402

ASSET_TABLE_OFFSET = 0xF10E60
ASSET_ROWS = 356
ASSET_ROW = 60
COLUMN_PARAM, COLUMN_SCRIPT, COLUMN_MOTION = 1, 2, 5
NO_ARCHIVE = 0xFFFFFFFF
CONTAINER_BODY = 0x10000
FHM_MAGIC = b"FHM "
FHM_COUNT, FHM_OFFSETS = 0x10, 0x14


def asset_rows(eboot: Path) -> list[tuple[int, list[int]]]:
    data = eboot.read_bytes()
    rows = []
    for index in range(ASSET_ROWS):
        values = struct.unpack_from("<15I", data, ASSET_TABLE_OFFSET + index * ASSET_ROW)
        rows.append((values[0], list(values[1:])))
    if rows[0][0] != 1011:
        raise ValueError(f"asset table does not start with unit 1011 (got {rows[0][0]})")
    return rows


def archive_path(root: Path, value: int) -> Path:
    name = f"{value:08X}"
    path = root / name[:2] / f"{name}.bin"
    if not path.is_file():
        raise FileNotFoundError(f"archive {name} not found under {root}")
    return path


def fhm_member_offsets(data: bytes, base: int) -> list[int]:
    if data[base:base + 4] != FHM_MAGIC:
        raise ValueError(f"no FHM at {base:#x}")
    count = struct.unpack_from(">I", data, base + FHM_COUNT)[0]
    return [base + off for off in struct.unpack_from(f">{count}I", data, base + FHM_OFFSETS)]


def motion_hashes(archive: bytes) -> list[int]:
    """Hash table of the `001/` folder of a motion archive; an FHM with no member holds no motion."""
    root = fhm_member_offsets(archive, CONTAINER_BODY)
    if not root:
        return []
    folder = root[0]
    members = fhm_member_offsets(archive, folder)
    table, end = members[0], members[1]
    count = struct.unpack_from(">I", archive, table)[0]
    if table + 4 + 4 * count > end:
        raise ValueError(f"hash table of {count} entries overruns its member")
    signed = list(struct.unpack_from(f">{count}i", archive, table + 4))
    if signed != sorted(signed):
        raise ValueError("motion hash table is not sorted as signed 32-bit values")
    return [value & 0xFFFFFFFF for value in signed]


def found(data: bytes, candidates: np.ndarray) -> set[int]:
    le, be = windows(data)
    hits = np.concatenate([le[np.isin(le, candidates)], be[np.isin(be, candidates)]])
    return set(np.unique(hits).tolist())


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--archives", type=Path, required=True)
    parser.add_argument("--eboot", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    rows = asset_rows(args.eboot)
    motions: dict[int, list[int]] = {}
    shared_archives: dict[int, list[int]] = defaultdict(list)
    for uid, columns in rows:
        if columns[COLUMN_MOTION] != NO_ARCHIVE:
            shared_archives[columns[COLUMN_MOTION]].append(uid)
    for value, uids in shared_archives.items():
        hashes = motion_hashes(archive_path(args.archives, value).read_bytes())
        for uid in uids:
            motions[uid] = hashes
    candidates = np.array(sorted({h for hs in motions.values() for h in hs}), dtype=np.uint32)

    refs: dict[int, set[int]] = {}
    for uid, columns in rows:
        hits: set[int] = set()
        for column in (COLUMN_PARAM, COLUMN_SCRIPT):
            if columns[column] != NO_ARCHIVE:
                hits |= found(archive_path(args.archives, columns[column]).read_bytes(), candidates)
        refs[uid] = hits
    exe_hits = found(args.eboot.read_bytes(), candidates)
    users: dict[int, set[int]] = defaultdict(set)
    for uid, hits in refs.items():
        for value in hits:
            users[value].add(uid)

    units, totals = [], Counter()
    for uid, hashes in sorted(motions.items()):
        counts, listed = Counter(), []
        for value in hashes:
            if value in refs[uid]:
                status = "own"
            elif users[value]:
                status = "other"
            elif value in exe_hits:
                status = "exe"
            else:
                status = "none"
            counts[status] += 1
            if status != "own":
                listed.append({"hash": f"0x{value:08X}", "status": status,
                               "users": sorted(users[value])[:8]})
        totals.update(counts)
        units.append({"unit": uid, "motions": len(hashes), "statusCounts": dict(counts), "notOwn": listed})
    report = {"source": str(args.archives), "units": len(units), "statusCounts": dict(totals), "perUnit": units}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=1), encoding="utf-8")
    print(json.dumps({"units": len(units), "statusCounts": dict(totals)}))


if __name__ == "__main__":
    main()
