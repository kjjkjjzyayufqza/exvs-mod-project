//! Id tables (`A9 B8 AB CE`): a sorted `u32` key array followed by one
//! fixed-size record per key. `hudidtable` (pack `0x1BC41B9E`) uses this layout
//! with 4-byte records holding a GUI pack DPLID.
//!
//! Edits rewrite record words of existing keys on top of the original bytes;
//! keys are never added, removed or reordered.

use serde::{Deserialize, Serialize};

pub const ID_TABLE_MAGIC: u32 = 0xCEAB_B8A9;
const HEADER_SIZE: usize = 0x20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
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
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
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
    let records_at = HEADER_SIZE + count * 4;
    let end = records_at + count * record_size;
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
        let word_offset = edit.word_index as usize * 4;
        if word_offset + 4 > layout.record_size {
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
