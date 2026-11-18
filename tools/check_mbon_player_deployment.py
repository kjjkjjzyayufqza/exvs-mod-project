# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Read-only comparison of the installed MBON player-move build and guide."""
from __future__ import annotations

import json
from pathlib import Path
import struct

from mbon_hidden_moves import BACKUP, GAME, NOTES, RECORD, WORK, member


def payloads(data: bytes) -> dict[int, bytes]:
    if data[:4] != bytes.fromhex("9992cd90"):
        raise ValueError("Expected a PS4 container")
    base = struct.unpack_from("<Q", data, 0x10)[0]
    types, files = struct.unpack_from("<II", data, 0x30)
    table = 0x40 + types * 0x20 + files * 0x0C
    result = {}
    for index in range(files):
        entry = table + index * 0x20
        offset, size = struct.unpack_from("<QQ", data, entry)
        logical = struct.unpack_from("<I", data, entry + 0x1C)[0]
        assert base + offset + size <= len(data), "Invalid container range"
        result[logical] = data[base + offset:base + offset + size]
    return result


def children(data: bytes) -> dict[int, bytes]:
    assert data[:4] == b"FHM ", "Expected an FHM payload"
    count = struct.unpack_from(">I", data, 0x10)[0]
    offsets = struct.unpack_from(f">{count}I", data, 0x14)
    sizes = struct.unpack_from(f">{count}I", data, 0x14 + count * 4)
    result = {}
    for index, (offset, size) in enumerate(zip(offsets, sizes), 1):
        assert offset + size <= len(data), "Invalid FHM range"
        result[index] = data[offset:offset + size]
    return result


def main() -> None:
    report = json.loads((RECORD / "report.json").read_text(encoding="utf-8"))
    required = set()
    compared = 0
    issues = []
    for unit in report["units"]:
        uid = unit["uid"]
        was_be = (BACKUP / str(uid) / "001.bin").read_bytes()[:12] == bytes.fromhex("b2acbcba013290e616af210a")
        for category, key, must_override, indices in (
            ("040msc", "msc_hash", unit["source_changed"] or was_be, (1,)),
            ("041cpm", "cpm_hash", unit["table_changed"] or uid in (80034, 80035, 80121), range(1, 11)),
        ):
            hash_ = unit[key]
            mod = GAME / "mod" / hash_[:2] / (hash_ + ".bin")
            if must_override:
                required.add(hash_)
                if not mod.is_file():
                    issues.append(f"{uid}: missing required mod {hash_}")
                    continue
            selected = mod if mod.exists() else GAME / "archives" / hash_[:2] / (hash_ + ".bin")
            actual = children(payloads(selected.read_bytes())[0])
            package = WORK / category / unit["slug"]
            for index in indices:
                expected = member(package, index)
                if not expected.exists():
                    continue
                if actual.get(index) != expected.read_bytes():
                    issues.append(f"{uid}: {category} member {index} differs from installed {hash_}")
                compared += 1
    lists = (("012list/character_list", "DFD38C70"), ("012list/zako_list", "C5E73FE8"),
             ("012list/boss_list", "367CF942"), ("012list/series_list", "B7367090"),
             ("010localizedtext/system", "1212B83E"))
    for relative, hash_ in lists:
        required.add(hash_)
        archive = GAME / "mod" / hash_[:2] / (hash_ + ".bin")
        if not archive.is_file():
            issues.append(f"Missing roster/text mod {hash_}")
            continue
        actual = payloads(archive.read_bytes())
        for expected in (WORK / relative).glob("[0-9][0-9][0-9][0-9].bin"):
            if actual.get(int(expected.stem)) != expected.read_bytes():
                issues.append(f"{relative}: {expected.name} differs from installed mod")
            compared += 1
    markdown = (NOTES / "PLAYER_GUIDE.md").read_text(encoding="utf-8")
    html = (RECORD / "guide/index.html").read_text(encoding="utf-8")
    for unit in report["units"]:
        assert str(unit["uid"]) in markdown and str(unit["uid"]) in html, f"Guide omits {unit['uid']}"
    assert not issues, "\n".join(issues)
    print(json.dumps({"status": "PASS", "units": len(report["units"]),
                      "required_mod_archives": len(required), "compared_members": compared,
                      "guide_units": 146, "new_bindings": report["new_bindings"],
                      "runtime": "not tested"}))


if __name__ == "__main__":
    main()
