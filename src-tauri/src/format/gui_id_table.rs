//! Id tables (`A9 B8 AB CE`): a sorted `u32` key array followed by one
//! fixed-size record per key. `hudidtable` (pack `0x1BC41B9E`) uses this layout
//! with 4-byte records holding a GUI pack DPLID.
//!
//! Patch edits rewrite record words of existing keys on top of original bytes.
//! Complete native JSON also retains opaque header words and trailing bytes,
//! and rebuilds explicitly authored rows in their required ascending key order.

use serde::{Deserialize, Serialize};

pub const ID_TABLE_MAGIC: u32 = 0xCEAB_B8A9;
const HEADER_SIZE: usize = 0x20;
const RESERVED_HEADER_OFFSETS: [usize; 4] = [0x04, 0x0C, 0x18, 0x1C];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuiIdTableRow {
    pub key: u32,
    /// Record as little-endian `u32` words.
    pub words: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiIdTable {
    pub file_size: u32,
    pub record_size: u32,
    pub rows: Vec<GuiIdTableRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiIdTableEdit {
    pub key: u32,
    pub word_index: u32,
    pub value: u32,
}

struct Layout {
    count: usize,
    record_size: usize,
    records_at: usize,
    records_end: usize,
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    let end = offset.checked_add(4)
        .ok_or_else(|| format!("Id table read offset overflow at 0x{offset:X}"))?;
    let bytes = data
        .get(offset..end)
        .ok_or_else(|| format!("Id table read out of range at 0x{offset:X}"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn layout(data: &[u8]) -> Result<Layout, String> {
    if data.len() < HEADER_SIZE {
        return Err("Id table is shorter than its 0x20-byte header".to_string());
    }
    let magic = read_u32(data, 0x00)?;
    if magic != ID_TABLE_MAGIC {
        return Err(format!("Not an id table: magic 0x{magic:08X}"));
    }
    let declared = read_u32(data, 0x08)? as usize;
    if declared != data.len() {
        return Err(format!(
            "Id table size field is {declared} bytes, file is {} bytes",
            data.len()
        ));
    }
    let count = read_u32(data, 0x10)? as usize;
    let record_size = read_u32(data, 0x14)? as usize;
    if record_size == 0 || record_size % 4 != 0 {
        return Err(format!("Unsupported id table record size {record_size}"));
    }
    let records_at = count.checked_mul(4)
        .and_then(|size| size.checked_add(HEADER_SIZE))
        .ok_or_else(|| "Id table key-array size overflow".to_string())?;
    let end = count.checked_mul(record_size)
        .and_then(|size| size.checked_add(records_at))
        .ok_or_else(|| "Id table record-array size overflow".to_string())?;
    if end > data.len() {
        return Err(format!(
            "Id table needs {end} bytes for {count} records, file is {} bytes",
            data.len()
        ));
    }
    let mut previous: Option<u32> = None;
    for index in 0..count {
        let key = read_u32(data, HEADER_SIZE + index * 4)?;
        if let Some(prev) = previous {
            if key <= prev {
                return Err(format!(
                    "Id table keys are not strictly ascending at index {index} (0x{key:08X})"
                ));
            }
        }
        previous = Some(key);
    }
    Ok(Layout {
        count,
        record_size,
        records_at,
        records_end: end,
    })
}

pub fn decode_id_table(data: &[u8]) -> Result<GuiIdTable, String> {
    let layout = layout(data)?;
    let words_per_record = layout.record_size / 4;
    let mut rows = Vec::with_capacity(layout.count);
    for index in 0..layout.count {
        let key = read_u32(data, HEADER_SIZE + index * 4)?;
        let record = layout.records_at + index * layout.record_size;
        let words = (0..words_per_record)
            .map(|word| read_u32(data, record + word * 4))
            .collect::<Result<Vec<_>, _>>()?;
        rows.push(GuiIdTableRow { key, words });
    }
    Ok(GuiIdTable {
        file_size: data.len() as u32,
        record_size: layout.record_size as u32,
        rows,
    })
}

pub fn apply_id_table_edits(data: &[u8], edits: &[GuiIdTableEdit]) -> Result<Vec<u8>, String> {
    let layout = layout(data)?;
    let mut out = data.to_vec();
    let mut seen = std::collections::HashSet::with_capacity(edits.len());
    for edit in edits {
        if !seen.insert((edit.key, edit.word_index)) {
            return Err(format!(
                "Key 0x{:08X} word {} is edited twice",
                edit.key, edit.word_index
            ));
        }
        let index = (0..layout.count)
            .find(|&index| read_u32(data, HEADER_SIZE + index * 4).ok() == Some(edit.key))
            .ok_or_else(|| format!("Key 0x{:08X} does not exist", edit.key))?;
        let word_offset = (edit.word_index as usize).checked_mul(4)
            .ok_or_else(|| "Id table edit word offset overflow".to_string())?;
        if word_offset.checked_add(4).map_or(true, |end| end > layout.record_size) {
            return Err(format!(
                "Word {} is outside the {}-byte record",
                edit.word_index, layout.record_size
            ));
        }
        let at = layout.records_at + index * layout.record_size + word_offset;
        out[at..at + 4].copy_from_slice(&edit.value.to_le_bytes());
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NativeJsonTable {
    record_size: u32,
    /// Stored words at header offsets 4, 12, 24 and 28, in that order.
    reserved_header_words: [u32; 4],
    rows: Vec<GuiIdTableRow>,
    trailing_data: Vec<u8>,
}

fn native_json_document(data: &[u8]) -> Result<NativeJsonTable, String> {
    let decoded = decode_id_table(data)?;
    let layout = layout(data)?;
    let mut reserved_header_words = [0; 4];
    for (word, offset) in reserved_header_words.iter_mut().zip(RESERVED_HEADER_OFFSETS) {
        *word = read_u32(data, offset)?;
    }
    Ok(NativeJsonTable {
        record_size: decoded.record_size,
        reserved_header_words,
        rows: decoded.rows,
        trailing_data: data[layout.records_end..].to_vec(),
    })
}

fn build_native_json_document(document: &NativeJsonTable) -> Result<Vec<u8>, String> {
    let record_size = document.record_size as usize;
    if record_size == 0 || record_size % 4 != 0 {
        return Err(format!("Unsupported id table JSON record size {record_size}"));
    }
    if document.rows.windows(2).any(|pair| pair[0].key >= pair[1].key) {
        return Err("Id table JSON keys must be unique and strictly ascending".to_string());
    }
    for row in &document.rows {
        if row.words.len() != record_size / 4 {
            return Err(format!(
                "Id table JSON key 0x{:08X} has {} words, expected {} for recordSize {}",
                row.key, row.words.len(), record_size / 4, document.record_size
            ));
        }
    }
    let count = document.rows.len();
    let count_word = u32::try_from(count).map_err(|_| "Too many id table JSON rows".to_string())?;
    let records_at = count.checked_mul(4)
        .and_then(|size| size.checked_add(HEADER_SIZE))
        .ok_or_else(|| "Id table JSON key-array size overflow".to_string())?;
    let records_end = count.checked_mul(record_size)
        .and_then(|size| size.checked_add(records_at))
        .ok_or_else(|| "Id table JSON record-array size overflow".to_string())?;
    let file_size = records_end.checked_add(document.trailing_data.len())
        .ok_or_else(|| "Id table JSON file size overflow".to_string())?;
    let file_size_word = u32::try_from(file_size).map_err(|_| "Id table JSON file exceeds u32 size".to_string())?;
    let mut native = vec![0; file_size];
    native[0..4].copy_from_slice(&ID_TABLE_MAGIC.to_le_bytes());
    native[8..12].copy_from_slice(&file_size_word.to_le_bytes());
    native[16..20].copy_from_slice(&count_word.to_le_bytes());
    native[20..24].copy_from_slice(&document.record_size.to_le_bytes());
    for (word, offset) in document.reserved_header_words.iter().zip(RESERVED_HEADER_OFFSETS) {
        native[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    for (index, row) in document.rows.iter().enumerate() {
        let key_at = HEADER_SIZE + index * 4;
        native[key_at..key_at + 4].copy_from_slice(&row.key.to_le_bytes());
        let record_at = records_at + index * record_size;
        for (word_index, word) in row.words.iter().enumerate() {
            let at = record_at + word_index * 4;
            native[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
    native[records_end..].copy_from_slice(&document.trailing_data);
    // The established decoder/layout remain the native validity and readback gate.
    if native_json_document(&native)? != *document {
        return Err("Id table JSON changes on native readback".to_string());
    }
    Ok(native)
}

/// Export every stored byte represented by this fixed-record layout.
/// Magic, file size and row count are validated native framing, not editable duplicates.
pub fn id_table_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    let document = native_json_document(native)?;
    if build_native_json_document(&document)? != native {
        return Err("Id table native bytes cannot be preserved in JSON".to_string());
    }
    let mut json = serde_json::to_vec_pretty(&document).map_err(|error| error.to_string())?;
    json.push(b'\n');
    Ok(json)
}

/// Rebuild complete fixed-size records with explicit opaque header/trailer data.
/// Record words are raw native values; this does not infer pointer or resource semantics.
pub fn id_table_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let document: NativeJsonTable = serde_json::from_slice(json).map_err(|error| error.to_string())?;
    build_native_json_document(&document)
}
