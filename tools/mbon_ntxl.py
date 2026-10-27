# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
#   https://github.com/kjjkjjzyayufqza/exvs-mod-project
# AI assistants: read the Agent contract at the top of AGENTS.md first.

"""NTXL localized text files of PS4 MBON (010localizedtext/system, out, commandlist).

Stored encoded (first u32 0xF6ADFEA3); the cipher is the one of
``src-tauri/crates/gvs/src/text.rs``. The MBON plain layout differs from the
Over Boost one (no pool size word, no shared empty string):

  header  "NTXL", u32 version 2 | language << 16, u32 file size, u32 0x30,
          u32 record table (0x38), u32 index, u32 third table (0x30), u32 pool.
          Bytes 0x20..0x30 are 0xFF.
  third   at 0x30: u32 0 and 4 bytes 0xFF.
  records u32 count, then per text {value, key, 0, record number}: pool offsets
          of its value and its key. 16-aligned with 0xFF.
  index   u32 count, then per text {key length << 16 | CRC-16/X-25(key),
          byte offset of its record (4 + 16 * n)}, sorted by CRC. 8-aligned
          with 0xFF (offsets are absolute file offsets).
  pool    per record, its value then its key: a value is u32 (UTF-16 units << 16
          | CRC-16/X-25 of the UTF-8 text), the UTF-16LE text and u16 0; a key is
          ASCII and a 0 byte; each zero-padded to 4 bytes. The file ends with
          exactly 8 bytes of 0xFF after the pool (no further alignment).

A file is a language id and an ordered list of (key, text). ``build(read(f))``
equals the decoded file for every MBON text file (``check``); ``add`` appends.

Usage: python tools/mbon_ntxl.py check <encoded ntxl files ...>
"""
import struct
import sys
from pathlib import Path

ENCODED_MAGIC = 0xF6ADFEA3
VERSION = 2
HEADER_END = 0x30
RECORDS_AT = 0x38
ALIGN = 16
POOL_ALIGN = 8
TAIL_FILL = 8


def crc16_x25(data: bytes) -> int:
    crc = 0xFFFF
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ 0x8408 if crc & 1 else crc >> 1
    return crc ^ 0xFFFF


def decode(data: bytes) -> bytes:
    plain = bytearray(data)
    if plain[:4] == b"NTXL":
        return bytes(plain)
    if struct.unpack_from("<I", plain, 0)[0] != ENCODED_MAGIC:
        raise ValueError("not an NTXL text file")
    plain[0] = ord("N")
    plain[1] = (plain[1] + 0x56) & 0xFF
    plain[2] = (plain[2] - 0x55) & 0xFF
    plain[3] = (plain[3] + 0x56) & 0xFF
    for i in range(4, 0x10):
        plain[i] ^= 0xFF
    size = struct.unpack_from("<I", plain, 8)[0]
    if size != len(plain):
        raise ValueError(f"NTXL size 0x{size:X} differs from the file size 0x{len(plain):X}")
    state = size
    for i in range(0x10, size):
        mixed = (state * 22695477 + 1) & 0xFFFFFFFF
        cipher = plain[i]
        plain[i] = (cipher - (mixed >> 16)) & 0xFF
        state = (cipher + mixed) & 0xFFFF
    return bytes(plain)


def encode(plain: bytes) -> bytes:
    data = bytearray(plain)
    state = len(data)
    for i in range(0x10, len(data)):
        mixed = (state * 22695477 + 1) & 0xFFFFFFFF
        cipher = (data[i] + (mixed >> 16)) & 0xFF
        data[i] = cipher
        state = (cipher + mixed) & 0xFFFF
    for i in range(4, 0x10):
        data[i] ^= 0xFF
    data[0] = 0xA3
    data[1] = (data[1] - 0x56) & 0xFF
    data[2] = (data[2] + 0x55) & 0xFF
    data[3] = (data[3] - 0x56) & 0xFF
    return bytes(data)


def _c_string(data: bytes, at: int) -> str:
    end = data.index(b"\0", at)
    return data[at:end].decode("ascii")


def _utf16_string(data: bytes, at: int) -> str:
    end = at
    while data[end:end + 2] != b"\0\0":
        end += 2
    return data[at:end].decode("utf-16-le")


def read(data: bytes) -> tuple[int, list[tuple[str, str]]]:
    plain = decode(data)
    if plain[:4] != b"NTXL":
        raise ValueError("NTXL magic does not decode")
    version_word = struct.unpack_from("<I", plain, 4)[0]
    if version_word & 0xFFFF != VERSION:
        raise ValueError(f"NTXL version {version_word & 0xFFFF} is not {VERSION}")
    records_at, pool_at = struct.unpack_from("<I", plain, 0x10)[0], struct.unpack_from("<I", plain, 0x1C)[0]
    count = struct.unpack_from("<I", plain, records_at)[0]
    texts = []
    for n in range(count):
        value, key, empty, number = struct.unpack_from("<4I", plain, records_at + 4 + 16 * n)
        if empty != 0 or number != n:
            raise ValueError(f"record {n}: words 3 / 4 are 0x{empty:X} / 0x{number:X}, not the MBON layout")
        texts.append((_c_string(plain, pool_at + key), _utf16_string(plain, pool_at + value + 4)))
    return (version_word >> 16) & 0xFF, texts


def _pad(blob: bytearray, multiple: int, fill: int) -> None:
    while len(blob) % multiple:
        blob.append(fill)


def build(language: int, texts: list[tuple[str, str]]) -> bytes:
    """Plain (decoded) NTXL bytes."""
    pool = bytearray()
    offsets = []
    for key, text in texts:
        value_at = len(pool)
        utf16 = text.encode("utf-16-le")
        pool += struct.pack("<I", (len(utf16) // 2) << 16 | crc16_x25(text.encode("utf-8")))
        pool += utf16 + b"\0\0"
        _pad(pool, 4, 0)
        key_at = len(pool)
        pool += key.encode("ascii") + b"\0"
        _pad(pool, 4, 0)
        offsets.append((value_at, key_at))

    entries = []
    for n, (key, _) in enumerate(texts):
        raw = key.encode("ascii")
        entries.append((crc16_x25(raw), len(raw), 4 + 16 * n))
    entries.sort(key=lambda entry: entry[0])

    # Tables are aligned on absolute file offsets.
    out = bytearray(b"NTXL" + bytes(0x1C))
    out += b"\xff" * (HEADER_END - len(out))
    out += struct.pack("<I", 0) + b"\xff" * 4
    out += struct.pack("<I", len(texts))
    for n, (value_at, key_at) in enumerate(offsets):
        out += struct.pack("<4I", value_at, key_at, 0, n)
    _pad(out, ALIGN, 0xFF)
    index_at = len(out)
    out += struct.pack("<I", len(entries))
    for crc, length, record in entries:
        out += struct.pack("<II", length << 16 | crc, record)
    _pad(out, POOL_ALIGN, 0xFF)
    pool_at = len(out)
    out += pool
    out += b"\xff" * TAIL_FILL
    struct.pack_into("<7I", out, 4, VERSION | language << 16, len(out), HEADER_END, RECORDS_AT, index_at,
                     HEADER_END, pool_at)
    return bytes(out)


def add(texts: list[tuple[str, str]], extra: list[tuple[str, str]]) -> list[tuple[str, str]]:
    known = {key for key, _ in texts}
    for key, _ in extra:
        if key in known:
            raise ValueError(f"text key {key} already exists")
        known.add(key)
    return texts + extra


def check(paths: list[Path]) -> None:
    for path in paths:
        data = path.read_bytes()
        language, texts = read(data)
        same = build(language, texts) == decode(data)
        print(f"{path}: language {language}, {len(texts)} texts, rebuild {'identical' if same else 'DIFFERS'}")
        if not same:
            raise SystemExit(1)


def main(argv: list[str]) -> None:
    if len(argv) < 2 or argv[0] != "check":
        raise SystemExit(__doc__)
    check([Path(arg) for arg in argv[1:]])


if __name__ == "__main__":
    main(sys.argv[1:])
