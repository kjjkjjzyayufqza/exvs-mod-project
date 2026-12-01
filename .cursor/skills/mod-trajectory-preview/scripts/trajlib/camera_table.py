"""Write a stage camera (shots authored with camera table row fields) into a game camera table as
one new clip, so the camera chosen on the stage page plays in game as drawn.

Table layout (the param binary camera_clip.read_table reads): a 32-byte header (+0x08 file size,
+0x10 row count, +0x14 column count, +0x18 row size 220), the column hashes, one 12-byte spec per
column (offset in the row, 0, kind: 5 = f32 with NaN = inherit, 1 / 2 = integers), the row ids in
ascending order, then the 220-byte rows in that same order.

A clip is the rows sharing one CAMERA_NAME, played in CAMERA_DATA_NUM order. Clip and row ids are
CRC-32 of text names: row id = crc32(name + "_" + shot), shot 1-based
(docs/msc-research/camera-table-field-names.md section 6). The four tables compile into one clip
map, so a new clip id must be new in all four (camera-clip-bst-loader.md section 5).
"""

from __future__ import annotations

import math
import struct
import zlib
from dataclasses import dataclass

from . import camera_clip
from .stage_camera import StageCamera

KIND_FLOAT = 5
KIND_INT = 1
NAN = float("nan")
MAX_SHOTS = 20  # sub_1405DD890 throws bad_alloc at 20 shots on one clip
AUTHORED_EASE = {0: 1, 1: 2, 2: 3, 6: 4, 7: 5, 8: 6}  # easing kernel -> INTERPOL_TYPE value (remap 0,0,1,2,6,7,8)
WINLOSE_CLIP_KIND = 3  # CAMERA_TYPE of every 02winlose clip: no stage ray checks, no stage resolver
DIR_FIX_VALUE = 1  # every 02winlose row
CAMERA_TYPE = camera_clip.FIRST_SHOT
DIR_FIX = 0xE4DE8A17


class CameraTableError(ValueError):
    """The table cannot take the clip."""


@dataclass(frozen=True)
class Table:
    data: bytes
    count: int
    column_hashes: tuple[int, ...]
    columns: dict[int, tuple[int, int]]  # hash -> (offset in the row, kind)
    ids: tuple[int, ...]

    @property
    def ids_base(self) -> int:
        return camera_clip.HEADER_SIZE + len(self.column_hashes) * 16

    @property
    def rows_base(self) -> int:
        return self.ids_base + self.count * 4

    def row(self, index: int) -> bytes:
        start = self.rows_base + index * camera_clip.ENTRY_SIZE
        return self.data[start:start + camera_clip.ENTRY_SIZE]

    def uint(self, index: int, column: int) -> int:
        return struct.unpack_from("<I", self.row(index), self.columns[column][0])[0]


def parse(data: bytes) -> Table:
    if len(data) < camera_clip.HEADER_SIZE:
        raise CameraTableError("too small for a camera table")
    total = struct.unpack_from("<Q", data, 0x08)[0]
    count, column_count, entry_size = struct.unpack_from("<III", data, 0x10)
    if total != len(data):
        raise CameraTableError(f"header size {total} != file size {len(data)}")
    if entry_size != camera_clip.ENTRY_SIZE:
        raise CameraTableError(f"rows are {entry_size} bytes, a camera table has {camera_clip.ENTRY_SIZE}")
    hashes = struct.unpack_from(f"<{column_count}I", data, camera_clip.HEADER_SIZE)
    spec_base = camera_clip.HEADER_SIZE + column_count * 4
    columns = {}
    for index, column in enumerate(hashes):
        offset, _zero, kind = struct.unpack_from("<III", data, spec_base + index * 12)
        columns[column] = (offset, kind)
    ids = struct.unpack_from(f"<{count}I", data, spec_base + column_count * 12)
    if any(a >= b for a, b in zip(ids, ids[1:])):
        raise CameraTableError("row ids are not in ascending order")
    table = Table(data, count, hashes, columns, ids)
    if table.rows_base + count * entry_size != len(data):
        raise CameraTableError("rows do not end at the end of the file")
    return table


def clip_ids(table: Table) -> set[int]:
    return {table.uint(index, camera_clip.CLIP_HASH) for index in range(table.count)}


def max_data_num(table: Table) -> int:
    return max(table.uint(index, camera_clip.SORT_KEY) for index in range(table.count))


class _RowWriter:
    def __init__(self, table: Table) -> None:
        self.columns = table.columns
        self.raw = bytearray(camera_clip.ENTRY_SIZE)
        for offset, kind in table.columns.values():
            if kind == KIND_FLOAT:
                struct.pack_into("<f", self.raw, offset, NAN)

    def _column(self, column: int, kind: int) -> int:
        if column not in self.columns:
            raise CameraTableError(f"the table has no column 0x{column:08X}")
        offset, actual = self.columns[column]
        if actual != kind:
            raise CameraTableError(f"column 0x{column:08X} is kind {actual}, expected {kind}")
        return offset

    def float(self, column: int, value: float) -> None:
        struct.pack_into("<f", self.raw, self._column(column, KIND_FLOAT), value)

    def int(self, column: int, value: int) -> None:
        struct.pack_into("<I", self.raw, self._column(column, KIND_INT), value)


def _ease(kernel: int) -> int:
    if kernel not in AUTHORED_EASE:
        raise CameraTableError(f"easing kernel {kernel} has no authored table value")
    return AUTHORED_EASE[kernel]


def _write_channel(row: _RowWriter, columns: tuple, channel: camera_clip.Channel) -> None:
    """Back from the compiled channel to the authored columns (degrees for angles)."""
    mode, c0, c1, c2, c3, degrees = columns
    scale = 180.0 / math.pi if degrees else 1.0
    row.int(mode, _ease(channel.ease))
    row.float(c0, channel.v0 * scale)
    if channel.v1_authored:
        row.float(c1, channel.v1 * scale)
    else:
        row.float(c2, channel.v2 * scale)
        row.float(c3, channel.v3 * scale)


def shot_row(table: Table, shot: camera_clip.Shot, clip: int, data_num: int, first: bool) -> bytes:
    if shot.position_target != 2 or shot.orientation_target != 3 or shot.frame_mode or shot.distance_scale:
        raise CameraTableError("only stage shots (look-at origin 2, orientation 3, no frame mode, no scale) are written")
    row = _RowWriter(table)
    row.int(camera_clip.CLIP_HASH, clip)
    row.int(camera_clip.SORT_KEY, data_num)
    row.int(CAMERA_TYPE, WINLOSE_CLIP_KIND if first else 0)
    row.int(camera_clip.POSITION_TARGET, shot.position_target)
    row.int(camera_clip.ORIENTATION_TARGET, shot.orientation_target)
    row.int(DIR_FIX, DIR_FIX_VALUE)
    row.float(camera_clip.DURATION, shot.duration)
    row.int(camera_clip.OFFSET_EASE, _ease(shot.offset_ease))
    for (start, end), a, b in zip(camera_clip.OFFSETS, shot.offset_start, shot.offset_end):
        row.float(start, a)
        row.float(end, b)
    _write_channel(row, camera_clip.PITCH, shot.pitch)
    _write_channel(row, camera_clip.YAW, shot.yaw)
    _write_channel(row, camera_clip.DISTANCE, shot.distance)
    _write_channel(row, camera_clip.FIELD_OF_VIEW, shot.field_of_view)
    if shot.roll.v0 != 0.0 or shot.roll.v1 != 0.0:
        raise CameraTableError("stage shots carry no roll")
    return bytes(row.raw)


def add_clip(tables: dict[str, bytes], target: str, camera: StageCamera, name: str) -> tuple[bytes, list[dict]]:
    """`target` (one of `tables`, every camera table of the pack) with the clip `name` added at the
    end of its CAMERA_DATA_NUM order. Returns the new bytes and one record per written row."""
    if not 1 <= len(camera.shots) < MAX_SHOTS:
        raise CameraTableError(f"a clip holds 1 .. {MAX_SHOTS - 1} shots, this camera has {len(camera.shots)}")
    parsed = {key: parse(data) for key, data in tables.items()}
    table = parsed[target]
    clip = zlib.crc32(name.encode("ascii"))
    for key, other in parsed.items():
        if clip in clip_ids(other):
            raise CameraTableError(f"clip 0x{clip:08X} ({name}) already exists in {key}")
    first_num = max_data_num(table) + 1
    rows = {}
    records = []
    for index, shot in enumerate(camera.shots):
        row_id = zlib.crc32(f"{name}_{index + 1}".encode("ascii"))
        if row_id in table.ids or row_id in rows:
            raise CameraTableError(f"row id 0x{row_id:08X} already exists in {target}")
        rows[row_id] = shot_row(table, shot, clip, first_num + index, index == 0)
        records.append({"row": f"0x{row_id:08X}", "data_num": first_num + index, "frames": shot.duration})
    merged = sorted([(row_id, table.row(i)) for i, row_id in enumerate(table.ids)] + list(rows.items()))
    head = bytearray(table.data[:table.ids_base])
    count = len(merged)
    total = table.ids_base + count * 4 + count * camera_clip.ENTRY_SIZE
    struct.pack_into("<Q", head, 0x08, total)
    struct.pack_into("<I", head, 0x10, count)
    body = struct.pack(f"<{count}I", *(row_id for row_id, _ in merged)) + b"".join(raw for _, raw in merged)
    return bytes(head) + body, records
