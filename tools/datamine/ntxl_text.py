#!/usr/bin/env python3
"""Decode OB NTXL localized-text tables (key -> UTF-16 text).

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.

Decryption follows the OB v27 executable (`Ntxl_DecryptInPlace`): the first
four bytes are offset by -85/+86/-85/+86 to the magic `NTXL`, bytes 4..15 are
inverted, and every later byte is reduced by the high half of a 32-bit LCG
whose 16-bit state is seeded with the file size (header +8) and advanced with
the encrypted byte. The decrypted table is version 2 (`Ntxl_RegisterTextTable`):
header +16 and +20 bound the entry array (16 bytes per entry), +28 is the
string pool. An entry holds `u16, u16, u32 text_offset, u32 key_offset, u32`;
both offsets are relative to the pool, the text offset points at a u32 id
followed by NUL-terminated UTF-16 text, the key offset at an ASCII key.
Unused entries carry 0xFFFFFFFF offsets.

Decoded game text is research output: write it outside the repository.

Usage:
  python tools/datamine/ntxl_text.py <ntxl file or folder> --output <json>
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import struct

ENCRYPTED_MAGIC = 0xF6ADFEA3  # little-endian u32 of the encrypted first word
PLAIN_MAGIC = b"NTXL"
HEADER_SIZE = 16
POOL_OFFSET_FIELD = 28
KEY_PATTERN = re.compile(r"[\x21-\x7e]+")
ENTRY_SIZE = 16
ENTRY_BOUNDS_FIELD = 16  # u32 start, u32 end of the entry array
UNUSED = 0xFFFFFFFF


def decrypt(raw: bytes) -> bytes:
    if raw[:4] == PLAIN_MAGIC:
        return raw
    if struct.unpack_from("<I", raw, 0)[0] != ENCRYPTED_MAGIC:
        raise ValueError("not an NTXL table")
    data = bytearray(raw)
    for index, delta in enumerate((-85, 86, -85, 86)):
        data[index] = (data[index] + delta) & 0xFF
    for index in range(4, HEADER_SIZE):
        data[index] ^= 0xFF
    size = struct.unpack_from("<I", data, 8)[0]
    if size != len(data):
        raise ValueError(f"declared size {size} != file size {len(data)}")
    state = size
    for index in range(HEADER_SIZE, size):
        encrypted = data[index]
        data[index] = (encrypted - (((22695477 * state + 1) & 0xFFFFFFFF) >> 16)) & 0xFF
        state = (20021 * state + 1 + encrypted) & 0xFFFF
    if data[:4] != PLAIN_MAGIC:
        raise ValueError("decryption did not produce the NTXL magic")
    return bytes(data)


def read_utf16(data: bytes, start: int) -> str:
    end = start
    while end + 1 < len(data) and data[end:end + 2] != b"\0\0":
        end += 2
    if end + 1 >= len(data):
        raise ValueError(f"unterminated text at 0x{start:x}")
    return data[start:end].decode("utf-16-le")


def parse(data: bytes) -> dict:
    version = struct.unpack_from("<H", data, 4)[0]
    if version != 2:
        raise ValueError(f"unsupported NTXL version {version}")
    entries_start, entries_end = struct.unpack_from("<II", data, ENTRY_BOUNDS_FIELD)
    pool = struct.unpack_from("<I", data, POOL_OFFSET_FIELD)[0]
    records = []
    for entry in range(entries_start, entries_end, ENTRY_SIZE):
        text_offset, key_offset = struct.unpack_from("<II", data, entry + 4)
        if text_offset == UNUSED or key_offset == UNUSED:
            continue
        key_start = pool + key_offset
        key_end = data.index(b"\0", key_start)
        key = data[key_start:key_end].decode("ascii")
        if not KEY_PATTERN.fullmatch(key):
            raise ValueError(f"malformed key {key!r} at 0x{key_start:x}")
        record_id = struct.unpack_from("<I", data, pool + text_offset)[0]
        records.append({"id": record_id, "key": key,
                        "text": read_utf16(data, pool + text_offset + 4)})
    return {"language": data[6], "records": records}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("source", type=Path, help="NTXL file, or a folder searched recursively")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args(argv)
    files = [args.source] if args.source.is_file() else sorted(
        f for f in args.source.rglob("*") if f.is_file())
    tables = {}
    for file in files:
        raw = file.read_bytes()
        if len(raw) <= HEADER_SIZE:
            continue
        table = parse(decrypt(raw))
        tables[str(file)] = table
        print(f"{file}: language {table['language']}, {len(table['records'])} records")
    if not tables:
        raise SystemExit(f"no NTXL tables under {args.source}")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(tables, ensure_ascii=False, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
