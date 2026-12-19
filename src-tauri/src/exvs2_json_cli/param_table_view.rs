//! `exvs2-json` view of any param-bin table (magic 0xCDABB8A9) that no typed view reads: tables with no typed view,
//! such as the sound table `charaseparamtable` (one row per unit id, one sound cue per column), and GVS layouts of
//! the unit tables (columns whose value kind differs from OB's). Every column (hash, row offset, flags, kind) and
//! every row's values read by the kind the file declares; a unit table's columns carry OB's names, other columns
//! stay hashes (the table alone carries no names).

use serde_json::{json, Value};

use super::types::InspectOptions;
use super::util::{format_hex_u32, pool_name, raw_value_json};
use crate::format::param_bin_format::read_param_binary;
use crate::format::param_entry_schema::{ParamCommandPool, KIND_F32, KIND_I32, KIND_U32};
use crate::format::unit_param_table::identify_unit_param_table;

/// Kind 7: an offset into the table's trailing string pool.
const KIND_STRING_OFFSET: u32 = 7;

fn kind_name(kind: u32) -> Result<&'static str, String> {
    match kind {
        KIND_U32 => Ok("u32"),
        KIND_I32 => Ok("i32"),
        KIND_F32 => Ok("f32"),
        KIND_STRING_OFFSET => Ok("string offset"),
        other => Err(format!("param table column kind {other} is not a known kind")),
    }
}

fn ob_kind(pool: Option<ParamCommandPool>, hash: u32) -> Option<u32> {
    pool?.iter().find(|(candidate, _, _)| *candidate == hash).map(|(_, kind, _)| *kind)
}

pub(super) fn inspect_param_table(bytes: &[u8], options: &InspectOptions) -> Result<Value, String> {
    let file = read_param_binary(bytes)?;
    let unit_table = identify_unit_param_table(bytes)?.map(|found| found.table);
    let pool = unit_table.and_then(|table| table.command_pool());
    let name_of = |hash: u32| pool.and_then(|pool| pool_name(pool, hash));
    let columns = file
        .field_specs
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            Ok(json!({
                "index": index,
                "hash": format_hex_u32(spec.hash),
                "name": name_of(spec.hash),
                "entryOffset": spec.entry_offset,
                "flags": spec.flags,
                "kind": spec.kind,
                "kindName": kind_name(spec.kind)?,
                // OB's kind for the column where the file declares another one (a GVS layout).
                "obKind": ob_kind(pool, spec.hash).filter(|kind| *kind != spec.kind),
            }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let header = serde_json::to_value(&file.header).map_err(|e| format!("Serialize header failed: {e}"))?;
    if options.summary {
        return Ok(json!({
            "fileType": "param_table",
            "unitTable": unit_table.map(|table| table.file_name()),
            "header": header,
            "columns": columns,
            "rowCount": file.entry_ids.len(),
            "trailingBytes": file.trailing_data.len(),
        }));
    }
    let rows = file
        .entry_ids
        .iter()
        .zip(&file.entries_raw)
        .map(|(entry_id, raw)| {
            let values = file
                .field_specs
                .iter()
                .map(|spec| {
                    let at = spec.entry_offset as usize;
                    let cell = raw.get(at..at + 4).ok_or_else(|| {
                        format!("column {} at row offset {at} is past the row ({} bytes)", format_hex_u32(spec.hash), raw.len())
                    })?;
                    let value = u32::from_le_bytes([cell[0], cell[1], cell[2], cell[3]]);
                    Ok(json!({
                        "hash": format_hex_u32(spec.hash),
                        "name": name_of(spec.hash),
                        "value": raw_value_json(spec.kind, value),
                        "rawHex": format_hex_u32(value),
                    }))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(json!({ "entryId": entry_id, "entryIdHex": format_hex_u32(*entry_id), "values": values }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({
        "fileType": "param_table",
        "unitTable": unit_table.map(|table| table.file_name()),
        "header": header,
        "columns": columns,
        "rows": rows,
        "trailingBytes": file.trailing_data.len(),
    }))
}
