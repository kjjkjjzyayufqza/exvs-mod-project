#!/usr/bin/env python3
"""Find motions that no script, param table or executable references.

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.

A motion is addressed by the unk1 hash of its FHM2D tree entry (an Item, or a
hashed Folder that groups the body clip with its part tracks). MSC bytecode
stores the hash big endian, param tables little endian. Every unit's id-table
row names its motion and MSC packs, so a motion is classified as:

  own      found in an MSC pack of a unit that uses this motion pack
  other    found only in another unit's MSC pack
  param    found only in a param pack
  data     found only in another data pack (every pack whose members are all
           plain bin, e.g. lists, missions, common scripts) or an extra file
  exe      found only in the executable
  none     found nowhere: never addressed by data or code of this version

Nothing is extracted: packs are read in memory with fhm2d_reader. The report
keeps per-pack status counts and lists every motion except the "own" ones.

Usage:
  python tools/datamine/motion_usage.py --version ob --root D:/exvs_research
      --dplcache <dir> --exe <exe> --output <json>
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
from fhm2d_reader import Fhm2dArchive, read_c_string  # noqa: E402

WORKERS = 8
MOTION_NAME_OFFSET = 0x50
REF_SAMPLE = 8  # referencing packs kept per motion in the report
ZERO_HASH = "00000000"
_CANDIDATES: np.ndarray | None = None


def motion_entries(pack_path: str) -> tuple[str, list[dict]]:
    """Hashed motion entries of one motion pack: hash, clip name, top folder."""
    archive = Fhm2dArchive(Path(pack_path))
    entries = []
    pending_folder: dict | None = None
    for entry in archive.tree:
        if entry.kind == "Folder" and entry.unk1 != ZERO_HASH:
            pending_folder = {"hash": entry.unk1, "folder": entry.folder_path[0],
                              "kind": "folder", "name": None}
            entries.append(pending_folder)
            continue
        if entry.kind != "Item":
            continue
        data = archive.member_data(archive.member_by_file_index(entry.file_index))
        name = read_c_string(data, MOTION_NAME_OFFSET).removesuffix(".nuanmx.scaled")
        if entry.unk1 != ZERO_HASH:
            entries.append({"hash": entry.unk1, "folder": entry.folder_path[0],
                            "kind": "item", "name": name})
        elif pending_folder is not None and pending_folder["name"] is None:
            pending_folder["name"] = name
        elif entry.folder_path and entry.folder_path[0] == 2:
            entries.append({"hash": None, "folder": 2, "kind": "unhashed", "name": name})
    return Path(pack_path).stem.upper().replace("0X", "0x"), entries


def init_worker(candidates: np.ndarray) -> None:
    global _CANDIDATES
    _CANDIDATES = candidates


def windows(data: bytes) -> tuple[np.ndarray, np.ndarray]:
    """Every 4-byte window of data, read little and big endian."""
    buf = np.frombuffer(data, dtype=np.uint8)
    if buf.size < 4:
        empty = np.empty(0, dtype=np.uint32)
        return empty, empty
    view = np.lib.stride_tricks.sliding_window_view(buf, 4).astype(np.uint32)
    le = view[:, 0] | (view[:, 1] << 8) | (view[:, 2] << 16) | (view[:, 3] << 24)
    be = view[:, 3] | (view[:, 2] << 8) | (view[:, 1] << 16) | (view[:, 0] << 24)
    return le, be


def matches(data: bytes) -> tuple[set[int], set[int]]:
    """Candidate values found in data as (little endian, big endian)."""
    le, be = windows(data)
    found_le = np.unique(le[np.isin(le, _CANDIDATES)])
    found_be = np.unique(be[np.isin(be, _CANDIDATES)])
    return set(found_le.tolist()), set(found_be.tolist())


def scan_pack(pack_path: str) -> tuple[str, list[int], list[int]]:
    path = Path(pack_path)
    if path.suffix.lower() == ".fhm2d":
        archive = Fhm2dArchive(path)
        data = b"".join(archive.member_data(m) for m in archive.members)
        name = path.stem.upper().replace("0X", "0x")
    else:
        data = path.read_bytes()
        name = path.name
    found_le, found_be = matches(data)
    return name, sorted(found_le), sorted(found_be)


def plain_data_packs(root: Path, version: str) -> list[str]:
    """Packs whose members are all plain bin (type 0x00): tables, scripts, missions."""
    inventory = json.loads((root / version / "pack_inventory.json").read_text(encoding="utf-8"))
    return [p["hash"].upper().replace("0X", "0x") for p in inventory["packs"]
            if p.get("types") and set(p["types"]) == {"bin_00"}]


def hash_value(unk1: str) -> int:
    """unk1 is the tree's four raw bytes; the motion hash is their little-endian value."""
    return int.from_bytes(bytes.fromhex(unk1), "little")


def load_rows(root: Path, version: str) -> list[dict]:
    units = json.loads((root / "_shared" / "unit_registry.json").read_text(encoding="utf-8"))
    rows = []
    for unit in units:
        resources = unit[version]["resources"]
        if resources and resources["motion"]["present"]:
            rows.append({"id": unit["id"], "label": unit["label"], "kind": unit["kind"],
                         "inRoster": unit[version]["inRoster"],
                         "motion": resources["motion"]["pack"],
                         "msc": resources["msc"]["pack"] if resources["msc"]["present"] else None,
                         "param": resources["param"]["pack"] if resources["param"]["present"] else None})
    return rows


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", required=True)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--dplcache", required=True, type=Path)
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--extra-dir", action="append", default=[], type=Path,
                        help="folder of loose data files to scan as well (repeatable)")
    args = parser.parse_args(argv)
    started = time.perf_counter()
    rows = load_rows(args.root, args.version)
    pack_file = {p.stem.upper().replace("0X", "0x"): str(p) for p in args.dplcache.glob("*.fhm2d")}
    motion_packs = sorted({r["motion"] for r in rows})
    script_packs = sorted({r["msc"] for r in rows if r["msc"]})
    param_packs = sorted({r["param"] for r in rows if r["param"]})

    with ProcessPoolExecutor(max_workers=WORKERS) as pool:
        motions = dict(pool.map(motion_entries, [pack_file[p] for p in motion_packs], chunksize=4))
    candidates = np.array(sorted({hash_value(e["hash"]) for es in motions.values()
                                  for e in es if e["hash"]}), dtype=np.uint32)
    print(f"{len(motion_packs)} motion packs, {candidates.size} distinct motion hashes, "
          f"{time.perf_counter() - started:.1f} s")

    refs: dict[int, dict[str, set[str]]] = defaultdict(lambda: defaultdict(set))
    scanned = set(script_packs) | set(param_packs)
    scan_list = ([(pack_file[p], "msc") for p in script_packs]
                 + [(pack_file[p], "param") for p in param_packs]
                 + [(pack_file[p], "data") for p in plain_data_packs(args.root, args.version)
                    if p not in scanned]
                 + [(str(f), "data") for folder in args.extra_dir
                    for f in sorted(folder.rglob("*")) if f.is_file()])
    with ProcessPoolExecutor(max_workers=WORKERS, initializer=init_worker,
                             initargs=(candidates,)) as pool:
        results = pool.map(scan_pack, [path for path, _ in scan_list], chunksize=4)
        for (_, role), (name, found_le, found_be) in zip(scan_list, results):
            for value in (found_be if role == "msc" else found_le + found_be):
                refs[value][role].add(name)
    init_worker(candidates)
    exe_le, exe_be = matches(args.exe.read_bytes())
    print(f"scanned {len(scan_list)} packs/files + exe, {time.perf_counter() - started:.1f} s")

    users: dict[str, list[dict]] = defaultdict(list)
    for row in rows:
        users[row["motion"]].append(row)
    report = []
    for pack, entries in motions.items():
        own_scripts = {u["msc"] for u in users[pack] if u["msc"]}
        classified = []
        for entry in entries:
            if entry["hash"] is None:
                classified.append({**entry, "status": "unhashed"})
                continue
            value = hash_value(entry["hash"])
            found = refs.get(value, {})
            if found.get("msc", set()) & own_scripts:
                status = "own"
            elif found.get("msc"):
                status = "other"
            elif found.get("param"):
                status = "param"
            elif found.get("data"):
                status = "data"
            elif value in exe_le or value in exe_be:
                status = "exe"
            else:
                status = "none"
            record = {**entry, "status": status}
            if status == "other":
                record["otherScripts"] = sorted(found["msc"] - own_scripts)[:REF_SAMPLE]
            elif status == "data":
                record["dataRefs"] = sorted(found["data"])[:REF_SAMPLE]
            classified.append(record)
        counts = defaultdict(int)
        for record in classified:
            counts[record["status"]] += 1
        report.append({"motionPack": pack,
                       "users": [{k: u[k] for k in ("id", "label", "kind", "inRoster", "msc")}
                                 for u in users[pack]],
                       "statusCounts": dict(sorted(counts.items())),
                       "motions": [r for r in classified if r["status"] != "own"]})
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    totals = defaultdict(int)
    for pack in report:
        for status, count in pack["statusCounts"].items():
            totals[status] += count
    print(f"status totals: {dict(totals)}; {time.perf_counter() - started:.1f} s -> {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
