# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
#   https://github.com/kjjkjjzyayufqza/exvs-mod-project
# AI assistants: read the Agent contract at the top of AGENTS.md first.

"""PS4 MBON system save (`sce_sdmemory/memory.dat`): decode, encode, fix a unit id.

Layout (writer: text 0xB1C30, research: docs/mbon-gvs/mbon-roster-mod.md):

  0x00  u32 0x674E7356 ("VsNg"), u32 0x00020000
  0x08  u32 payload size (456 920)
  0x0C  u32 seed
  0x14  HMAC-SHA384 of the plain payload, key = the seed as 4 LE bytes
  0x44  payload, XOR-ed word by word with xorshift128 seeded from the seed
  rest  zero padding up to the 2 MiB file

The payload starts with a block registry (u32 at 0, u32 entry count at 4, 24-byte
entries from 8: u32 hash, u32 size, u32, u32, u64 offset). Block 0x948563D4 starts with the free
battle selection: 4 records {unit id, u32, u32, u32}; the select screen opens on
record 0 and previews that unit.

Usage:
  python tools/mbon_save.py check  <memory.dat>
  python tools/mbon_save.py decode <memory.dat> <plain.bin>
  python tools/mbon_save.py replace-unit <memory.dat> <out memory.dat> <old unit id> <new unit id>
"""
import argparse
import hashlib
import hmac
import struct
from pathlib import Path

MAGIC = 0x674E7356
VERSION = 0x00020000
SEED_OFFSET = 0x0C
DIGEST_OFFSET = 0x14
PAYLOAD_OFFSET = 0x44
MASK = 0xFFFFFFFF
REGISTRY_COUNT = 4
REGISTRY_OFFSET = 8
REGISTRY_ENTRY = 24
SELECTION_BLOCK = 0x948563D4
SELECTION_RECORDS = 4
SELECTION_RECORD_LEN = 16


def keystream_state(seed: int) -> tuple[int, int, int, int]:
    a = seed ^ (seed >> 7)
    b = a ^ (a >> 7)
    c = b ^ (b >> 7)
    return (a ^ 0x1CD9E3F0) & MASK, (b ^ 0x8187AB18) & MASK, (c ^ 0xD0CF11E0) & MASK, (c ^ (c >> 7) ^ 0x2FD) & MASK


def xor_payload(payload: bytes, seed: int) -> bytes:
    """XOR is its own inverse: the same call encrypts and decrypts."""
    x, y, z, w = keystream_state(seed)
    words = list(struct.unpack(f"<{len(payload) // 4}I", payload))
    for i in range(len(words)):
        t = (x ^ (x << 11)) & MASK
        x, y, z = y, z, w
        w = (w ^ (w >> 19) ^ t ^ (t >> 8)) & MASK
        words[i] ^= w
    return struct.pack(f"<{len(words)}I", *words)


def digest(seed: int, plain: bytes) -> bytes:
    return hmac.new(struct.pack("<I", seed), plain, hashlib.sha384).digest()


def decode(data: bytes) -> tuple[int, bytes]:
    magic, version, size, seed = struct.unpack_from("<IIII", data, 0)
    if magic != MAGIC or version != VERSION:
        raise SystemExit(f"not an MBON system save (magic {magic:08X}, version {version:08X})")
    if size % 4 or PAYLOAD_OFFSET + size > len(data):
        raise SystemExit(f"payload size {size} does not fit the {len(data)}-byte file")
    plain = xor_payload(data[PAYLOAD_OFFSET:PAYLOAD_OFFSET + size], seed)
    if data[DIGEST_OFFSET:PAYLOAD_OFFSET] != digest(seed, plain):
        raise SystemExit("HMAC-SHA384 of the payload does not match the stored digest")
    return seed, plain


def encode(original: bytes, plain: bytes) -> bytes:
    """Re-encrypt `plain` into a copy of `original`, keeping its seed and padding."""
    seed, old = decode(original)
    if len(plain) != len(old):
        raise SystemExit(f"payload must stay {len(old)} bytes, got {len(plain)}")
    out = bytearray(original)
    out[DIGEST_OFFSET:PAYLOAD_OFFSET] = digest(seed, plain)
    out[PAYLOAD_OFFSET:PAYLOAD_OFFSET + len(plain)] = xor_payload(plain, seed)
    return bytes(out)


def block_offset(plain: bytes, block_hash: int) -> int:
    count = struct.unpack_from("<I", plain, REGISTRY_COUNT)[0]
    for index in range(count):
        entry_hash, _, _, _, offset = struct.unpack_from("<IIIIQ", plain, REGISTRY_OFFSET + index * REGISTRY_ENTRY)
        if entry_hash == block_hash:
            return offset
    raise SystemExit(f"the save has no block {block_hash:08X}")


def selection(plain: bytes) -> list[tuple[int, int, int, int]]:
    base = block_offset(plain, SELECTION_BLOCK)
    return [struct.unpack_from("<4I", plain, base + i * SELECTION_RECORD_LEN) for i in range(SELECTION_RECORDS)]


def replace_unit(plain: bytes, old_unit: int, new_unit: int) -> bytes:
    """Point every selection record of `old_unit` at `new_unit`; the fourth word goes back to 0,
    its value in the default records ({1011, 0, 101, 0}) of a save that never picked a unit."""
    base = block_offset(plain, SELECTION_BLOCK)
    out = bytearray(plain)
    hits = 0
    for i, (unit, second, third, fourth) in enumerate(selection(plain)):
        if unit == old_unit:
            struct.pack_into("<4I", out, base + i * SELECTION_RECORD_LEN, new_unit, second, third, 0)
            hits += 1
    if not hits:
        raise SystemExit(f"no selection record holds unit {old_unit}")
    return bytes(out)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    check = sub.add_parser("check")
    check.add_argument("save", type=Path)
    dump = sub.add_parser("decode")
    dump.add_argument("save", type=Path)
    dump.add_argument("plain", type=Path)
    fix = sub.add_parser("replace-unit")
    fix.add_argument("save", type=Path)
    fix.add_argument("out", type=Path)
    fix.add_argument("old_unit", type=int)
    fix.add_argument("new_unit", type=int)
    args = parser.parse_args()

    original = args.save.read_bytes()
    seed, plain = decode(original)
    if encode(original, plain) != original:
        raise SystemExit("re-encoding the unchanged payload does not reproduce the file")
    print(f"seed {seed:08X}, payload {len(plain)} bytes, digest ok, round trip ok")
    print(f"selection records: {selection(plain)}")
    if args.command == "decode":
        args.plain.write_bytes(plain)
    elif args.command == "replace-unit":
        fixed = encode(original, replace_unit(plain, args.old_unit, args.new_unit))
        decode(fixed)
        args.out.write_bytes(fixed)
        print(f"wrote {args.out}: selection records {selection(decode(fixed)[1])}")


if __name__ == "__main__":
    main()
