//! Field tables (`A9 B8 AB CD`) read and edited for the GUI pack editors.
//!
//! Decoding is schema-less: every column is reported with its field kind, and
//! text cells are resolved through the table string obfuscation. Editing only
//! rewrites u32 / i32 cells of existing rows on top of the original bytes, so
//! the string pool, row order, row ids and every untouched byte stay identical.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::format::obf_string::{obf_decode_to_string, read_null_terminated};
use crate::format::param_bin_format::{build_param_binary, read_param_binary, PARAM_BIN_MAGIC};

pub const KIND_U32: u32 = 1;
pub const KIND_I32: u32 = 2;
pub const KIND_F32: u32 = 5;
pub const KIND_TEXT: u32 = 7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiFieldColumn {
    pub hash: u32,
    pub offset: u32,
    pub flags: u32,
    pub kind: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiFieldRow {
    pub row_id: u32,
    /// Raw 32-bit cell values, aligned with `GuiFieldTable::columns`.
    pub cells: Vec<u32>,
    /// Decoded text for text columns (`None` for other kinds or a zero offset).
    pub texts: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiFieldTable {
    pub file_size: u32,
    pub row_size: u32,
    pub columns: Vec<GuiFieldColumn>,
    pub rows: Vec<GuiFieldRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiCellEdit {
    pub row_id: u32,
    pub field_hash: u32,
    pub value: u32,
}

fn read_cell(raw: &[u8], offset: u32, row_id: u32) -> Result<u32, String> {
    let start = offset as usize;
    let bytes = raw
        .get(start..start + 4)
        .ok_or_else(|| format!("Row 0x{row_id:08X}: cell offset 0x{offset:X} is outside the row"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn decode_text(data: &[u8], offset: u32, row_id: u32, hash: u32) -> Result<Option<String>, String> {
    if offset == 0 {
        return Ok(None);
    }
    if offset as usize >= data.len() {
        return Err(format!(
            "Row 0x{row_id:08X}: text column 0x{hash:08X} points outside the file (0x{offset:X})"
        ));
    }
    let raw = read_null_terminated(data, offset as usize);
    Ok(Some(obf_decode_to_string(raw)))
}

/// Decode every row and column of a field table.
pub fn decode_field_table(data: &[u8]) -> Result<GuiFieldTable, String> {
    let file = read_param_binary(data)?;
    if file.header.magic != PARAM_BIN_MAGIC {
        return Err(format!(
            "Not a field table: magic 0x{:08X}",
            file.header.magic
        ));
    }
    let columns: Vec<GuiFieldColumn> = file
        .field_specs
        .iter()
        .map(|spec| GuiFieldColumn {
            hash: spec.hash,
            offset: spec.entry_offset,
            flags: spec.flags,
            kind: spec.kind,
        })
        .collect();

    let mut rows = Vec::with_capacity(file.entries_raw.len());
    for (raw, &row_id) in file.entries_raw.iter().zip(file.entry_ids.iter()) {
        let mut cells = Vec::with_capacity(columns.len());
        let mut texts = Vec::with_capacity(columns.len());
        for column in &columns {
            let value = read_cell(raw, column.offset, row_id)?;
            let text = if column.kind == KIND_TEXT {
                decode_text(data, value, row_id, column.hash)?
            } else {
                None
            };
            cells.push(value);
            texts.push(text);
        }
        rows.push(GuiFieldRow {
            row_id,
            cells,
            texts,
        });
    }

    Ok(GuiFieldTable {
        file_size: data.len() as u32,
        row_size: file.header.entry_size,
        columns,
        rows,
    })
}

/// Rewrite u32 / i32 cells of existing rows. Every edited field must be listed
/// in `editable_fields`; text and float columns are never editable here.
pub fn apply_cell_edits(
    data: &[u8],
    edits: &[GuiCellEdit],
    editable_fields: &[u32],
) -> Result<Vec<u8>, String> {
    let mut file = read_param_binary(data)?;
    if file.header.magic != PARAM_BIN_MAGIC {
        return Err(format!(
            "Not a field table: magic 0x{:08X}",
            file.header.magic
        ));
    }

    let mut row_index: HashMap<u32, usize> = HashMap::with_capacity(file.entry_ids.len());
    for (index, &row_id) in file.entry_ids.iter().enumerate() {
        if row_index.insert(row_id, index).is_some() {
            return Err(format!("Duplicate row id 0x{row_id:08X} in the table"));
        }
    }
    let columns: HashMap<u32, (u32, u32)> = file
        .field_specs
        .iter()
        .map(|spec| (spec.hash, (spec.entry_offset, spec.kind)))
        .collect();

    let mut seen: HashSet<(u32, u32)> = HashSet::with_capacity(edits.len());
    for edit in edits {
        if !editable_fields.contains(&edit.field_hash) {
            return Err(format!(
                "Field 0x{:08X} is read-only in this editor",
                edit.field_hash
            ));
        }
        if !seen.insert((edit.row_id, edit.field_hash)) {
            return Err(format!(
                "Row 0x{:08X} field 0x{:08X} is edited twice",
                edit.row_id, edit.field_hash
            ));
        }
        let &(offset, kind) = columns.get(&edit.field_hash).ok_or_else(|| {
            format!("Field 0x{:08X} is not a column of this table", edit.field_hash)
        })?;
        if kind != KIND_U32 && kind != KIND_I32 {
            return Err(format!(
                "Field 0x{:08X} has kind {kind}; only integer cells can be edited",
                edit.field_hash
            ));
        }
        let &index = row_index
            .get(&edit.row_id)
            .ok_or_else(|| format!("Row 0x{:08X} does not exist", edit.row_id))?;
        let raw = &mut file.entries_raw[index];
        let start = offset as usize;
        let cell = raw.get_mut(start..start + 4).ok_or_else(|| {
            format!(
                "Row 0x{:08X}: cell offset 0x{offset:X} is outside the row",
                edit.row_id
            )
        })?;
        cell.copy_from_slice(&edit.value.to_le_bytes());
    }

    let out = build_param_binary(&file)?;
    if out.len() != data.len() {
        return Err(format!(
            "Rebuilt table is {} bytes, source is {} bytes",
            out.len(),
            data.len()
        ));
    }
    Ok(out)
}
