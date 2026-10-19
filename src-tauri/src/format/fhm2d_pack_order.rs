//! The row order a structure JSON needs for the reference packer, and a check of the type layout a
//! packed `.fhm2d` hands the loader.
//!
//! `compression.js` gives each `SubFileData` row the type number "distinct `fileType`s seen so far
//! in row order, minus one" and keeps one running offset per type, while it writes the type table
//! sorted. The rows of one type must therefore be contiguous and the groups must follow the type
//! table order; otherwise a row is placed in another type's buffer, past its end. The OB loader
//! (`DplLoader_ThreadLoad`, sub_14011E5F0) allocates one buffer per type from the type table and
//! inflates every file to `type buffer + file offset` without a bounds check, so such a pack
//! overwrites the heap while it loads and the game dies in an unrelated place.
//!
//! The packer's type table order (its comparator, run under Node 22): `.nutexb` (0x0B) first, the
//! other named types by ascending id, type 0 (`.bin`, `.efxbn` and every unnamed type) last. Tree
//! items address rows by position, so reordering rows renumbers `fileIndex`.

use std::collections::HashMap;
use std::io::Read;

use flate2::read::DeflateDecoder;
use serde::Serialize;
use serde_json::Value;

use crate::format::fhm2d::SubFileStructureEntry;
use crate::format::fhm2d_pack::get_file_type_id;
use crate::format::fhm2d_stage_model_folder::structure_model_folder_type_error;

const TEXTURE_TYPE_ID: u32 = 0x0B;
const OB_MAGIC: [u8; 4] = [0xB9, 0xB7, 0xB2, 0xCD];
const PAGE_SIZE: u64 = 0x10000;
const META_OFFSET: usize = 0x30;
const TYPE_TABLE_OFFSET: usize = 0x24;
const TYPE_RECORD_SIZE: usize = 0x20;
const FILE_RECORD_SIZE: usize = 0x0C;
const SUB_ENTRY_HEADER_SIZE: usize = 0x28;

/// Position of a `fileType` in the packer's type table order.
fn type_rank(file_type: &str) -> (u8, u32) {
    match get_file_type_id(file_type) {
        TEXTURE_TYPE_ID => (0, 0),
        0 => (2, 0),
        id => (1, id),
    }
}

/// `SubFileData` rows in packer order and the `fileIndex` renumbering that goes with it.
pub struct PackerRowOrder {
    /// Current row positions in their packer order (stable within one type).
    pub rows: Vec<usize>,
    new_index: HashMap<i32, i32>,
}

impl PackerRowOrder {
    /// `rows` holds each row's `(fileIndex, fileType)` in the current order.
    pub fn new(rows: &[(i32, &str)]) -> Result<Self, String> {
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by_key(|&row| type_rank(rows[row].1));
        let mut new_index = HashMap::with_capacity(rows.len());
        for (position, &row) in order.iter().enumerate() {
            if new_index.insert(rows[row].0, position as i32).is_some() {
                return Err(format!("SubFileData lists fileIndex {} twice", rows[row].0));
            }
        }
        Ok(Self { rows: order, new_index })
    }

    /// Point every tree item at the new position of its row.
    pub fn remap_tree(&self, tree: &mut [SubFileStructureEntry]) -> Result<(), String> {
        for entry in tree.iter_mut() {
            if let SubFileStructureEntry::Item { file_index, original_file_index, .. } = entry {
                let position = *self.new_index.get(file_index).ok_or_else(|| {
                    format!("tree item references fileIndex {file_index}, which no SubFileData row has")
                })?;
                *file_index = position;
                *original_file_index = position;
            }
        }
        Ok(())
    }
}

/// Refuse a structure document the reference packer would turn into a broken pack: a row whose
/// `fileIndex` is not its position, rows out of type order, a tree item without a row, or a model
/// folder the game cannot load (`structure_model_folder_type_error`).
pub fn check_structure_for_packer(document: &Value) -> Result<(), String> {
    let rows = document
        .get("SubFileData")
        .and_then(Value::as_array)
        .ok_or("structure JSON has no SubFileData array")?;
    let mut previous: Option<((u8, u32), &str)> = None;
    for (position, row) in rows.iter().enumerate() {
        let file_index = row
            .get("fileIndex")
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("SubFileData row {position} has no fileIndex"))?;
        if file_index != position as i64 {
            return Err(format!(
                "SubFileData row {position} has fileIndex {file_index}; the packer addresses rows by position"
            ));
        }
        let file_type = row
            .get("fileType")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("SubFileData row {position} has no fileType"))?;
        let rank = type_rank(file_type);
        if let Some((previous_rank, previous_type)) = previous {
            if rank < previous_rank {
                let url = row.get("fileUrl").and_then(Value::as_str).unwrap_or_default();
                return Err(format!(
                    "SubFileData row {position} ({file_type} {url}) follows a {previous_type} row; the packer \
                     needs rows grouped by type: .nutexb, the other named types by id, then .bin / .efxbn"
                ));
            }
        }
        previous = Some((rank, file_type));
    }
    let tree: Vec<SubFileStructureEntry> = serde_json::from_value(
        document.get("SubFileStructure").cloned().ok_or("structure JSON has no SubFileStructure")?,
    )
    .map_err(|error| format!("SubFileStructure: {error}"))?;
    for entry in &tree {
        if let SubFileStructureEntry::Item { file_index, .. } = entry {
            if usize::try_from(*file_index).map_or(true, |index| index >= rows.len()) {
                return Err(format!("tree item references fileIndex {file_index}, which no SubFileData row has"));
            }
        }
    }
    match structure_model_folder_type_error(&tree)? {
        Some(message) => Err(message),
        None => Ok(()),
    }
}

/// One type of a packed `.fhm2d` as the loader sizes and fills its buffer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackedTypeLayout {
    pub type_id: u32,
    /// File count of the type table record.
    pub declared_files: u32,
    /// Files the file table places in this type.
    pub files: u32,
    /// Byte size of the buffer the loader allocates for the type.
    pub buffer_size: u64,
    /// End of the furthest file the file table places in it.
    pub data_end: u64,
}

/// The per-type layout of a packed `.fhm2d`; an error when the type table and the file table
/// disagree or a file reaches past its type's buffer.
pub fn check_packed_layout(bytes: &[u8]) -> Result<Vec<PackedTypeLayout>, String> {
    if bytes.get(..4) != Some(&OB_MAGIC[..]) {
        return Err("not an OB .fhm2d".into());
    }
    let meta_size = u32_at(bytes, 0x20)? as usize;
    let compressed = bytes
        .get(META_OFFSET..META_OFFSET + meta_size)
        .ok_or("metadata block out of range")?;
    let mut meta = Vec::new();
    DeflateDecoder::new(compressed)
        .read_to_end(&mut meta)
        .map_err(|error| format!("metadata inflate: {error}"))?;
    let structure_start = u32_at(&meta, 0x10)? as usize;
    let type_count = u32_at(&meta, 0x18)? as usize;
    let file_count = u32_at(&meta, 0x1C)? as usize;

    let mut types = (0..type_count)
        .map(|index| {
            let at = TYPE_TABLE_OFFSET + TYPE_RECORD_SIZE * index;
            Ok(PackedTypeLayout {
                type_id: u32_at(&meta, at)?,
                declared_files: u32_at(&meta, at + 0x1C)?,
                files: 0,
                buffer_size: u64_at(&meta, at + 0x10)?,
                data_end: 0,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let file_table = TYPE_TABLE_OFFSET + TYPE_RECORD_SIZE * type_count;
    let sizes = sub_entry_sizes(&meta, file_table + FILE_RECORD_SIZE * file_count, structure_start, file_count)?;

    for (index, size) in sizes.iter().enumerate() {
        let at = file_table + FILE_RECORD_SIZE * index;
        let type_index = u32_at(&meta, at)? as usize;
        let offset = u64_at(&meta, at + 4)?;
        let size = size.ok_or_else(|| format!("file {index} has no sub-entry"))?;
        let layout = types
            .get_mut(type_index)
            .ok_or_else(|| format!("file {index} names type {type_index}; the pack has {type_count}"))?;
        let end = offset
            .checked_add(size)
            .ok_or_else(|| format!("file {index}: offset {offset} + size {size} overflows"))?;
        layout.files += 1;
        layout.data_end = layout.data_end.max(end);
    }
    for layout in &types {
        if layout.files != layout.declared_files {
            return Err(format!(
                "type 0x{:02X}: the type table declares {} files, the file table places {}",
                layout.type_id, layout.declared_files, layout.files
            ));
        }
        if layout.data_end > layout.buffer_size {
            return Err(format!(
                "type 0x{:02X}: files reach byte {}, its buffer holds {}; the loader would write past it",
                layout.type_id, layout.data_end, layout.buffer_size
            ));
        }
    }
    Ok(types)
}

/// Size of every file from the sub-entry table between `start` and the tree at `end`.
fn sub_entry_sizes(meta: &[u8], start: usize, end: usize, file_count: usize) -> Result<Vec<Option<u64>>, String> {
    let mut sizes = vec![None; file_count];
    let mut cursor = start;
    while cursor < end {
        let size = u64_at(meta, cursor + 0x08)?;
        let destinations = u32_at(meta, cursor + 0x18)? as usize;
        let chunks = u32_at(meta, cursor + 0x1C)? as usize;
        for slot in 0..destinations {
            let index = u32_at(meta, cursor + SUB_ENTRY_HEADER_SIZE + 4 * slot)? as usize;
            let entry = sizes
                .get_mut(index)
                .ok_or_else(|| format!("a sub-entry names file {index}; the pack has {file_count}"))?;
            if entry.replace(size).is_some() {
                return Err(format!("file {index} has two sub-entries"));
            }
        }
        cursor += SUB_ENTRY_HEADER_SIZE + 4 * destinations;
        if chunks > 0 {
            let pages = size.div_ceil(PAGE_SIZE) as usize;
            cursor += pages.div_ceil(8) + 8 * chunks;
        }
    }
    if cursor != end {
        return Err(format!("the sub-entry table ends at {cursor:#x}, the tree starts at {end:#x}"));
    }
    Ok(sizes)
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    data.get(at..at + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| format!("read past the end at {at:#x}"))
}

fn u64_at(data: &[u8], at: usize) -> Result<u64, String> {
    data.get(at..at + 8)
        .map(|bytes| u64::from_le_bytes(bytes.try_into().expect("8 bytes")))
        .ok_or_else(|| format!("read past the end at {at:#x}"))
}
