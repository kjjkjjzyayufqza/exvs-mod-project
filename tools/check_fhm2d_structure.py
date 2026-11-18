#!/usr/bin/env python3
"""Read-only OB FHM2D hierarchy checks, before packing and before deployment.

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.
Binary layout follows src-tauri/src/format/fhm2d{,_pack}.rs. No extraction,
rewriting, clip decoding, model binding inference or runtime claims.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass, field
import json
from pathlib import Path
import struct
import sys
import zlib


MAX_META_SIZE = 256 * 1024 * 1024


@dataclass
class Node:
    entry: dict
    index: int
    children: list[Node] = field(default_factory=list)


def integer(value: object, label: str, minimum: int = 0) -> int:
    if type(value) is not int or value < minimum:
        raise ValueError(f"{label}: expected integer >= {minimum}, got {value!r}")
    return value


def error(errors: list, code: str, message: str, entry: int | None = None) -> None:
    errors.append({"code": code, "message": message, "entry": entry})


def tree(entries: list, indices: set[int] | range, errors: list) -> tuple[list[Node], list[Node]]:
    if not isinstance(entries, list):
        raise ValueError("SubFileStructure must be an array")
    roots, stack, folders = [], [], []
    for index, row in enumerate(entries):
        kind = row.get("type")
        if kind == "EndMark":
            count = integer(row.get("endMarkCount"), f"entry {index} endMarkCount", 1)
            if count > len(stack):
                error(errors, "ENDMARK_UNDERFLOW", f"closes {count} folders with only {len(stack)} open", index)
            del stack[max(0, len(stack) - count):]
            continue
        if kind not in ("Folder", "Item"):
            error(errors, "ENTRY_TYPE", f"unknown entry type {kind!r}", index)
            continue
        node = Node(row, index)
        (stack[-1].children if stack else roots).append(node)
        if kind == "Folder":
            integer(row.get("folderCount"), f"entry {index} folderCount")
            folders.append(node)
            stack.append(node)
        else:
            file_index = integer(row.get("fileIndex"), f"entry {index} fileIndex")
            if file_index not in indices:
                error(errors, "FILE_INDEX", f"fileIndex {file_index} is absent from the file pool", index)
    for node in stack:
        error(errors, "UNCLOSED_FOLDER", "folder has no closing EndMark", node.index)
    for node in folders:
        declared, actual = node.entry["folderCount"], len(node.children)
        if declared != actual:
            error(errors, "FOLDER_COUNT", f"folderCount declares {declared}, actual direct children {actual}", node.index)
    if len(roots) != 1 or roots[0].entry["type"] != "Folder":
        error(errors, "ROOT", "expected one root Folder")
    return roots, folders


def hex_field(value: object) -> str:
    if value is None or value == "":
        return "00000000"
    if not isinstance(value, str) or len(value) != 8:
        raise ValueError(f"expected a four-byte hex field, got {value!r}")
    if len(bytes.fromhex(value)) != 4:
        raise ValueError(f"expected exactly four hex bytes, got {value!r}")
    return value.lower()


def common_signature(row: dict) -> tuple:
    return (row["type"], hex_field(row.get("unk1")), hex_field(row.get("unk2")), row.get("unk3") or 0)


def flat_signature(nodes: list[Node]) -> list[tuple]:
    result = []
    pending = list(reversed(nodes))
    while pending:
        node = pending.pop()
        row = node.entry
        result.append(common_signature(row) + (
            row["fileIndex"] if row["type"] == "Item" else len(node.children),
        ))
        pending.extend(reversed(node.children))
    return result


def parsed_signature(parsed: dict) -> list[tuple]:
    if not isinstance(parsed, dict) or not isinstance(parsed.get("children"), list):
        raise ValueError("SubFileParseStructure must have a children array")
    result = []
    pending = list(reversed(parsed["children"]))
    while pending:
        row = pending.pop()
        kind = row["type"]
        if kind == "Item":
            reference = row.get("fileIndex", row.get("name"))
            if isinstance(reference, str) and reference.isdecimal():
                reference = int(reference)
            value = integer(reference, "parsed Item fileIndex/name")
        elif kind == "Folder":
            children = row.get("children", [])
            if not isinstance(children, list):
                raise ValueError("parsed Folder children must be an array")
            value = len(children)
            pending.extend(reversed(children))
        else:
            raise ValueError(f"unknown parsed entry type {kind!r}")
        result.append(common_signature(row) + (value,))
    return result


def decode_entries(data: bytes) -> list[dict]:
    entries, cursor = [], 0
    while cursor < len(data):
        tag = data[cursor]
        if tag == 0x0B:
            end = cursor + 1
            while end < len(data) and data[end] == 0x0B:
                end += 1
            entries.append({"type": "EndMark", "endMarkCount": end - cursor})
            cursor = end
            continue
        if tag not in (0x0A, 0):
            raise ValueError(f"unsupported structure tag 0x{tag:02x} at tree byte 0x{cursor:x}")
        size = 0x21 if tag == 0x0A else 0x19
        if cursor + size > len(data):
            raise ValueError(f"truncated structure entry at tree byte 0x{cursor:x}")
        row = {
            "type": "Folder" if tag == 0x0A else "Item",
            "unk1": data[cursor + 1:cursor + 5].hex(),
            "unk2": data[cursor + 9:cursor + 13].hex(),
            "unk3": struct.unpack_from("<i", data, cursor + 0x11)[0],
        }
        row["folderCount" if tag == 0x0A else "fileIndex"] = struct.unpack_from("<i", data, cursor + 5)[0]
        entries.append(row)
        cursor += size
    return entries


def read_archive(path: Path) -> tuple[list[dict], range]:
    file_size = path.stat().st_size
    with path.open("rb") as source:
        header = source.read(0x30)
        if len(header) != 0x30 or header[:4] != bytes.fromhex("b9b7b2cd"):
            raise ValueError("expected an OB FHM2D header")
        declared_size = struct.unpack_from("<I", header, 0x10)[0]
        expected_meta = struct.unpack_from("<I", header, 0x18)[0]
        compressed_size = struct.unpack_from("<I", header, 0x20)[0]
        if declared_size != file_size:
            raise ValueError(f"archive size declares {declared_size}, actual {file_size}")
        if not 0x24 <= expected_meta <= MAX_META_SIZE or not 0 < compressed_size <= file_size - 0x30:
            raise ValueError("metadata sizes are invalid or exceed the 256 MiB metadata limit")
        decoder = zlib.decompressobj(-15)
        meta = decoder.decompress(source.read(compressed_size), expected_meta + 1)
        if len(meta) != expected_meta or not decoder.eof or decoder.unused_data or decoder.unconsumed_tail:
            raise ValueError("compressed metadata is incomplete or does not match its declared size")
    tree_offset = struct.unpack_from("<I", meta, 0x10)[0]
    type_count, file_count = struct.unpack_from("<II", meta, 0x18)
    table_end = 0x24 + type_count * 0x20
    if not table_end + file_count * 0x0C <= tree_offset < len(meta):
        raise ValueError("metadata file tables or structure offset are out of bounds")
    total = sum(struct.unpack_from("<I", meta, 0x24 + i * 0x20 + 0x1C)[0] for i in range(type_count))
    if total != file_count:
        raise ValueError(f"file-type counts total {total}, declared file pool has {file_count}")
    return decode_entries(meta[tree_offset:]), range(file_count)


def check_path(path: Path, *, motion: bool = False, asset_base: Path | None = None) -> dict:
    path = Path(path)
    errors = []
    report = {"path": str(path), "ok": False, "errors": errors, "summary": {}}
    try:
        parsed = None
        if path.suffix.lower() == ".fhm2d":
            entries, indices = read_archive(path)
        else:
            document = json.loads(path.read_text(encoding="utf-8-sig"))
            rows = document["SubFileData"]
            if not isinstance(rows, list):
                raise ValueError("SubFileData must be an array")
            declared = integer(document.get("Fhm2dTotalCount"), "Fhm2dTotalCount")
            if declared != len(rows):
                error(errors, "FILE_COUNT", f"Fhm2dTotalCount declares {declared}, SubFileData has {len(rows)} rows")
            indices = set()
            for index, row in enumerate(rows):
                value = integer(row.get("fileIndex"), f"file pool row {index} fileIndex")
                if value in indices:
                    error(errors, "DUPLICATE_FILE_INDEX", f"duplicate file pool index {value}")
                indices.add(value)
                url = row.get("fileUrl")
                if not isinstance(url, str) or not url:
                    raise ValueError(f"file pool row {index} has no fileUrl")
                payload = (asset_base or path.parent) / url.replace("\\", "/")
                if not payload.is_file():
                    error(errors, "MISSING_FILE", f"fileIndex {value}: {payload}")
                elif payload.stat().st_size == 0:
                    error(errors, "EMPTY_FILE", f"fileIndex {value}: {payload}")
            entries = document["SubFileStructure"]
            parsed = document.get("SubFileParseStructure")
        roots, folders = tree(entries, indices, errors)
        if parsed is not None and flat_signature(roots) != parsed_signature(parsed):
            error(errors, "PARSED_TREE", "SubFileParseStructure and SubFileStructure differ in hierarchy, IDs or file references")
        if motion:
            groups = roots[0].children if len(roots) == 1 else []
            if len(groups) != 3 or any(node.entry["type"] != "Folder" for node in groups):
                error(errors, "MOTION_LAYOUT", "OB motion root must contain exactly three Folder groups; Items cannot be root children")
        report["summary"] = {
            "files": len(indices), "folders": len(folders),
            "items": sum(row.get("type") == "Item" for row in entries),
            "rootChildren": len(roots[0].children) if len(roots) == 1 else None,
        }
    except (OSError, ValueError, TypeError, KeyError, AttributeError, struct.error, zlib.error) as exc:
        error(errors, "INPUT", str(exc))
    report["ok"] = not errors
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", type=Path, nargs="+", help="structure JSONs or OB .fhm2d archives")
    parser.add_argument("--motion", action="store_true", help="also require the OB motion root's three Folder groups")
    parser.add_argument("--asset-base", type=Path, help="base for JSON fileUrl paths (default: each JSON's parent)")
    parser.add_argument("--json", action="store_true", help="machine-readable report")
    args = parser.parse_args(argv)
    reports = [check_path(path, motion=args.motion, asset_base=args.asset_base) for path in args.paths]
    if args.json:
        print(json.dumps({"ok": all(row["ok"] for row in reports), "results": reports}, ensure_ascii=True, indent=2))
    else:
        for report in reports:
            print(f"{'PASS' if report['ok'] else 'FAIL'} {report['path']} {json.dumps(report['summary'])}")
            for problem in report["errors"]:
                location = f" entry[{problem['entry']}]" if problem["entry"] is not None else ""
                print(f"  {problem['code']}{location}: {problem['message']}")
    return 0 if all(row["ok"] for row in reports) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
