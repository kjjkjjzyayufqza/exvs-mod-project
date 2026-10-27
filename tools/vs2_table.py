# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
#   https://github.com/kjjkjjzyayufqza/exvs-mod-project
# AI assistants: read the Agent contract at the top of AGENTS.md first.

"""VS2-era field tables (magic 0xCDABB8A9) of the PS4 MBON / GVS builds.

Python port of the field-table half of ``src-tauri/crates/gvs/src/table.rs``
(layout, string obfuscation and writer rules), for the MBON roster tools.

Layout (little endian): a 0x20-byte header (magic, 0, file size, 0, row count,
field count, row size, 0), the field hashes sorted ascending, one 12-byte
descriptor per field (row offset, 0, kind: 1 u32, 2 i32, 5 f32, 7 text), the
row ids sorted ascending, the rows, then the string pool. A text cell is the
absolute file offset of an obfuscated, NUL-terminated string. The game finds a
field and a row by binary search, so both lists stay sorted.

Writing keeps every byte of the source rows and pool: new strings are appended
to the pool, and when rows are added the pool moves and every text cell that
points into it is shifted (the rule of ``write_table`` in the Rust crate). An
unedited table rebuilds byte for byte.
"""
import struct

FIELD_TABLE_MAGIC = 0xCDABB8A9
HEADER_LEN = 0x20
DESCRIPTOR_LEN = 12
KIND_U32, KIND_I32, KIND_F32, KIND_TEXT = 1, 2, 5, 7
KIND_WIDTH = {KIND_U32: 4, KIND_I32: 4, KIND_F32: 4, KIND_TEXT: 8}
OBF_PERIOD = 14


def _transform(index: int, byte: int) -> int:
    value = ((byte & 0x55) << 2) | (byte & 0xAA)
    value = ((value << 7) & 0xFFFFFFFF) >> (index % 7)
    value |= value >> 8
    if index & 1:
        value = ~value
    return value & 0xFF


_INVERSE = [[0] * 256 for _ in range(OBF_PERIOD)]
for _phase in range(OBF_PERIOD):
    for _plain in range(256):
        _INVERSE[_phase][_transform(_phase, _plain)] = _plain


def decode_text(data: bytes, offset: int) -> str:
    out = bytearray()
    index = 0
    while offset + index < len(data) and data[offset + index] != 0:
        out.append(_transform(index, data[offset + index]))
        index += 1
    return out.decode("utf-8")


def encode_text(text: str) -> bytes:
    raw = text.encode("utf-8")
    return bytes(_INVERSE[i % OBF_PERIOD][b] for i, b in enumerate(raw)) + b"\0"


class FieldTable:
    """A parsed field table. Rows are kept as raw bytes keyed by row id."""

    def __init__(self, data: bytes):
        if len(data) < HEADER_LEN:
            raise ValueError(f"table is {len(data)} bytes, shorter than its header")
        magic, _, size = struct.unpack_from("<III", data, 0)
        if magic != FIELD_TABLE_MAGIC:
            raise ValueError(f"0x{magic:08X} is not a field table magic")
        if size != len(data):
            raise ValueError(f"header says {size} bytes, the file has {len(data)}")
        row_count, field_count, row_size = struct.unpack_from("<III", data, 0x10)
        self.source = data
        self.header = data[:HEADER_LEN]
        self.row_size = row_size
        hashes = struct.unpack_from(f"<{field_count}I", data, HEADER_LEN)
        at = HEADER_LEN + field_count * 4
        self.fields = {}
        self.descriptors = []
        for i, field_hash in enumerate(hashes):
            descriptor = data[at + i * DESCRIPTOR_LEN: at + (i + 1) * DESCRIPTOR_LEN]
            offset, _, kind = struct.unpack("<III", descriptor)
            if kind not in KIND_WIDTH:
                raise ValueError(f"field 0x{field_hash:08X} has unknown kind {kind}")
            if offset + KIND_WIDTH[kind] > row_size:
                raise ValueError(f"field 0x{field_hash:08X} does not fit the {row_size}-byte row")
            self.fields[field_hash] = (offset, kind)
            self.descriptors.append((field_hash, descriptor))
        at += field_count * DESCRIPTOR_LEN
        ids = struct.unpack_from(f"<{row_count}I", data, at)
        at += row_count * 4
        self.rows = {}
        for i, row_id in enumerate(ids):
            if row_id in self.rows:
                raise ValueError(f"row id {row_id} appears twice")
            self.rows[row_id] = bytearray(data[at + i * row_size: at + (i + 1) * row_size])
        at += row_count * row_size
        self.pool_offset = at
        self.pool = bytearray(data[at:])
        self._new_strings = {}

    # ---- reading -----------------------------------------------------------------

    def has_field(self, field_hash: int) -> bool:
        return field_hash in self.fields

    def get(self, row_id: int, field_hash: int):
        offset, kind = self._field(field_hash)
        raw = struct.unpack_from("<I", self._row(row_id), offset)[0]
        if kind == KIND_TEXT:
            return self._text_at(raw)
        if kind == KIND_I32:
            return struct.unpack("<i", struct.pack("<I", raw))[0]
        if kind == KIND_F32:
            return struct.unpack("<f", struct.pack("<I", raw))[0]
        return raw

    def row_ids(self) -> list[int]:
        return sorted(self.rows)

    # ---- editing -----------------------------------------------------------------

    def set(self, row_id: int, field_hash: int, value) -> None:
        offset, kind = self._field(field_hash)
        row = self._row(row_id)
        if kind == KIND_TEXT:
            if not isinstance(value, str):
                raise ValueError(f"field 0x{field_hash:08X} is text, got {value!r}")
            current = struct.unpack_from("<I", row, offset)[0]
            if self._text_at(current) == value:
                return
            struct.pack_into("<I", row, offset, self._intern(value))
            return
        if not isinstance(value, int):
            raise ValueError(f"field 0x{field_hash:08X} is numeric, got {value!r}")
        if kind == KIND_I32:
            if not -0x80000000 <= value <= 0x7FFFFFFF:
                raise ValueError(f"{value} does not fit i32 field 0x{field_hash:08X}")
            struct.pack_into("<i", row, offset, value)
        elif kind == KIND_U32:
            if not 0 <= value <= 0xFFFFFFFF:
                raise ValueError(f"{value} does not fit u32 field 0x{field_hash:08X}")
            struct.pack_into("<I", row, offset, value)
        else:
            raise ValueError(f"field 0x{field_hash:08X} is f32; f32 edits are not supported")

    def add_row(self, row_id: int, template_id: int) -> None:
        """Add `row_id` as a byte copy of an existing row (text cells keep pointing at the
        template's strings until they are set)."""
        if row_id in self.rows:
            raise ValueError(f"row id {row_id} already exists")
        self.rows[row_id] = bytearray(self._row(template_id))

    # ---- writing -----------------------------------------------------------------

    def build(self) -> bytes:
        ids = sorted(self.rows)
        head = bytearray(self.header)
        struct.pack_into("<I", head, 0x10, len(ids))
        body = bytearray()
        for field_hash, _ in self.descriptors:
            body += struct.pack("<I", field_hash)
        for _, descriptor in self.descriptors:
            body += descriptor
        for row_id in ids:
            body += struct.pack("<I", row_id)
        rows_at = HEADER_LEN + len(body)
        new_pool_offset = rows_at + len(ids) * self.row_size
        shift = new_pool_offset - self.pool_offset
        text_offsets = [offset for offset, kind in self.fields.values() if kind == KIND_TEXT]
        for row_id in ids:
            row = bytearray(self.rows[row_id])
            if shift:
                for offset in text_offsets:
                    value = struct.unpack_from("<I", row, offset)[0]
                    if value >= self.pool_offset:
                        struct.pack_into("<I", row, offset, value + shift)
            body += row
        out = head + body + self.pool
        struct.pack_into("<I", out, 8, len(out))
        return bytes(out)

    # ---- internals ---------------------------------------------------------------

    def _field(self, field_hash: int):
        if field_hash not in self.fields:
            raise KeyError(f"the table has no field 0x{field_hash:08X}")
        return self.fields[field_hash]

    def _row(self, row_id: int) -> bytearray:
        if row_id not in self.rows:
            raise KeyError(f"the table has no row {row_id}")
        return self.rows[row_id]

    def _text_at(self, offset: int) -> str:
        if offset < self.pool_offset or offset >= self.pool_offset + len(self.pool):
            raise ValueError(f"text offset 0x{offset:X} is outside the string pool")
        return decode_text(bytes(self.pool), offset - self.pool_offset)

    def _intern(self, text: str) -> int:
        """Offset (in source-file coordinates) of `text` appended once to the pool."""
        if text not in self._new_strings:
            self._new_strings[text] = self.pool_offset + len(self.pool)
            self.pool += encode_text(text)
        return self._new_strings[text]


def round_trip_ok(data: bytes) -> bool:
    return FieldTable(data).build() == data
