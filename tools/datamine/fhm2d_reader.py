#!/usr/bin/env python3
"""Read-only OB-family FHM2D reader for data mining (VS2 / XB / OB packs).

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.
Binary layout follows src-tauri/src/format/fhm2d.rs (parse_ob_fhm2d,
parse_sub_entry) and tools/check_fhm2d_structure.py (tree entry layout).
Nothing is written to disk: callers read the
member table, the authoring-path pool and, on demand, member payloads.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import struct
import zlib

FHM2D_MAGIC = bytes.fromhex("b9b7b2cd")
HEADER_SIZE = 0x30
PAGE_SIZE = 0x10000
FILE_TYPE_ENTRY_SIZE = 0x20
FILE_TABLE_ENTRY_SIZE = 0x0C
SUB_ENTRY_HEADER_SIZE = 0x2C
CHUNK_ENTRY_SIZE = 0x08


def inflate_raw(data: bytes) -> bytes:
    decoder = zlib.decompressobj(-15)
    out = decoder.decompress(data) + decoder.flush()
    if not decoder.eof:
        raise ValueError("raw deflate stream is truncated")
    return out


def decode_tree(data: bytes) -> list[dict]:
    """Decode structure entries until the root folder closes.

    Bytes after the root's closing EndMark (zero padding in empty VS2 packs,
    or the start of the authoring-path pool) are not part of the tree.
    """
    entries: list[dict] = []
    cursor, depth = 0, 0
    while cursor < len(data):
        tag = data[cursor]
        if tag == 0x0B:
            end = cursor
            while end < len(data) and data[end] == 0x0B and end - cursor < depth:
                end += 1
            entries.append({"type": "EndMark", "endMarkCount": end - cursor})
            depth -= end - cursor
            cursor = end
            if depth == 0:
                return entries
            continue
        if tag not in (0x0A, 0x00):
            raise ValueError(f"unsupported structure tag 0x{tag:02x} at tree byte 0x{cursor:x}")
        size = 0x21 if tag == 0x0A else 0x19
        if cursor + size > len(data):
            raise ValueError(f"truncated structure entry at tree byte 0x{cursor:x}")
        count_or_index = struct.unpack_from("<i", data, cursor + 5)[0]
        row = {"type": "Folder" if tag == 0x0A else "Item", "unk1": data[cursor + 1:cursor + 5].hex()}
        if tag == 0x0A:
            row["folderCount"] = count_or_index
            depth += 1
        else:
            row["fileIndex"] = count_or_index
        entries.append(row)
        cursor += size
        if depth == 0:
            raise ValueError("structure item outside the root folder")
    if depth:
        raise ValueError(f"structure ends with {depth} open folders")
    return entries


@dataclass(frozen=True)
class Member:
    """One member of the file pool, in pool order."""

    pool_index: int
    file_index: int
    type_id: int
    size: int
    authoring_path: str
    start_offset: int
    chunk_sizes: tuple[int, ...]
    bitmap: bytes


@dataclass(frozen=True)
class TreeEntry:
    """A structure Item or hashed Folder with its folder path from the root."""

    kind: str
    unk1: str
    file_index: int | None
    folder_path: tuple[int, ...]


class Fhm2dArchive:
    """Parsed archive. Payloads are decoded lazily with member_data()."""

    def __init__(self, path: Path) -> None:
        self.path = Path(path)
        self._raw: bytes | None = None
        with self.path.open("rb") as source:
            header = source.read(HEADER_SIZE)
            if len(header) != HEADER_SIZE or header[:4] != FHM2D_MAGIC:
                raise ValueError(f"{self.path}: not an OB-family FHM2D archive")
            meta_comp_size = struct.unpack_from("<I", header, 0x20)[0]
            meta_comp = source.read(meta_comp_size)
        if len(meta_comp) != meta_comp_size:
            raise ValueError(f"{self.path}: metadata range exceeds the file")
        self.meta = inflate_raw(meta_comp)
        self._body_offset = HEADER_SIZE + meta_comp_size
        meta = self.meta
        structure_start = struct.unpack_from("<I", meta, 0x10)[0]
        type_count, file_count = struct.unpack_from("<II", meta, 0x18)
        type_ids: list[int] = []
        for type_index in range(type_count):
            base = 0x24 + type_index * FILE_TYPE_ENTRY_SIZE
            type_id = struct.unpack_from("<I", meta, base)[0]
            count = struct.unpack_from("<I", meta, base + 0x1C)[0]
            type_ids.extend([type_id] * count)
        if len(type_ids) != file_count:
            raise ValueError(f"{self.path}: type counts do not match the file pool")
        cursor = 0x24 + type_count * FILE_TYPE_ENTRY_SIZE + file_count * FILE_TABLE_ENTRY_SIZE
        structure_end = len(meta)
        members: list[Member] = []
        for pool_index in range(file_count):
            name_offset = struct.unpack_from("<I", meta, cursor)[0]
            size = struct.unpack_from("<I", meta, cursor + 0x08)[0]
            chunk_count = struct.unpack_from("<I", meta, cursor + 0x1C)[0]
            start_offset = struct.unpack_from("<I", meta, cursor + 0x20)[0]
            file_index = struct.unpack_from("<I", meta, cursor + 0x28)[0]
            authoring_path = ""
            if name_offset:
                end = meta.index(b"\0", name_offset)
                authoring_path = meta[name_offset:end].decode("utf-8")
                structure_end = min(structure_end, name_offset)
            page_count = (size + PAGE_SIZE - 1) // PAGE_SIZE
            bitmap_len = (page_count + 7) // 8 if page_count else 0
            bitmap_start = cursor + SUB_ENTRY_HEADER_SIZE
            bitmap = meta[bitmap_start:bitmap_start + bitmap_len]
            chunk_sizes: tuple[int, ...] = ()
            used = SUB_ENTRY_HEADER_SIZE
            if chunk_count:
                table_start = bitmap_start + bitmap_len
                chunk_sizes = tuple(
                    struct.unpack_from("<i", meta, table_start + i * CHUNK_ENTRY_SIZE)[0]
                    for i in range(chunk_count)
                )
                used += bitmap_len + chunk_count * CHUNK_ENTRY_SIZE
            members.append(Member(pool_index, file_index, type_ids[pool_index], size,
                                  authoring_path, start_offset, chunk_sizes, bitmap))
            cursor += used
        if cursor != structure_start:
            raise ValueError(f"{self.path}: member table does not end at the structure offset")
        self.members = members
        self._by_file_index = {m.file_index: m for m in members}
        self.tree = self._walk_tree(decode_tree(meta[structure_start:structure_end]))

    @staticmethod
    def _walk_tree(entries: list[dict]) -> list[TreeEntry]:
        """Flatten the tree; folder_path holds child positions from the root."""
        result: list[TreeEntry] = []
        next_child: list[int] = []  # next child position of each open folder
        path: list[int] = []
        for row in entries:
            if row["type"] == "EndMark":
                for _ in range(row["endMarkCount"]):
                    if next_child:
                        next_child.pop()
                        path.pop()
                continue
            position = 0
            if next_child:
                position = next_child[-1]
                next_child[-1] += 1
            if row["type"] == "Folder":
                folder_path = tuple(path[1:] + [position]) if next_child else ()
                result.append(TreeEntry("Folder", row["unk1"], None, folder_path))
                next_child.append(0)
                path.append(position)
            else:
                result.append(TreeEntry("Item", row["unk1"], row["fileIndex"], tuple(path[1:])))
        return result

    def member_by_file_index(self, file_index: int) -> Member:
        return self._by_file_index[file_index]

    def member_data(self, member: Member) -> bytes:
        if self._raw is None:
            self._raw = self.path.read_bytes()
        body = self._raw
        cursor = self._body_offset + member.start_offset
        if not member.chunk_sizes:
            return body[cursor:cursor + member.size]
        parts: list[bytes] = []
        page_count = (member.size + PAGE_SIZE - 1) // PAGE_SIZE
        chunk_index = 0
        for page in range(page_count):
            if (member.bitmap[page >> 3] >> (page & 7)) & 1:
                size = member.chunk_sizes[chunk_index]
                parts.append(inflate_raw(body[cursor:cursor + size]))
                cursor += size
                chunk_index += 1
            else:
                size = min(PAGE_SIZE, member.size - page * PAGE_SIZE)
                parts.append(body[cursor:cursor + size])
                cursor += size
        data = b"".join(parts)
        if len(data) != member.size:
            raise ValueError(f"{self.path}: member {member.file_index} decoded to "
                             f"{len(data)} bytes, expected {member.size}")
        return data


def read_c_string(data: bytes, offset: int, limit: int = 4096) -> str:
    end = data.find(b"\0", offset, offset + limit)
    if end < 0:
        raise ValueError(f"unterminated string at 0x{offset:x}")
    return data[offset:end].decode("utf-8", errors="replace")
