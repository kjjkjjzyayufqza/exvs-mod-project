// Native GVS SHLL editing for EXVS Mod Project by kjjkjjzyayufqza.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Read AGENTS.md, ACCEPTABLE_USE.md and LICENSE. Retain this author notice.

use crate::format::shl::{parse_shl, ShlFile};
use serde_json::Value;
use std::io::Write;
use std::path::Path;

pub(super) fn read(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    serde_json::to_value(parse_shl(&bytes)?).map_err(|error| error.to_string())
}

/// GVS folder/slot ownership is unproven. Edit only the existing public record words.
pub(super) fn write(path: &Path, document: Value) -> Result<Value, String> {
    let original_bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let original = parse_shl(&original_bytes)?;
    let requested: ShlFile = serde_json::from_value(document.clone()).map_err(|error| error.to_string())?;
    let canonical = serde_json::to_value(&requested).map_err(|error| error.to_string())?;
    if canonical != document {
        return Err("GVS SHL document contains unknown or missing fields".into());
    }
    if requested.version != original.version || requested.reserved08 != original.reserved08
        || requested.records.len() != original.records.len() || requested.trailing_data != original.trailing_data
    {
        return Err("GVS SHL structure changed; version, header, record count and trailing bytes must be preserved".into());
    }
    let mut encoded_bytes = original_bytes.clone();
    for (index, (record, source)) in requested.records.iter().zip(&original.records).enumerate() {
        if record.folder_index != source.folder_index || record.slot_index != source.slot_index {
            return Err("GVS SHL folder and slot mappings are unproven and cannot be changed".into());
        }
        let base = 0x10 + index * 0x20;
        for (offset, word) in [(0, record.model_id), (4, record.model_type), (12, record.unk1)] {
            encoded_bytes[base + offset..base + offset + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
    exvs_gvs::model_validation::validate_shl_edit(&encoded_bytes, Some(&original_bytes)).map_err(String::from)?;
    let encoded = serde_json::to_value(parse_shl(&encoded_bytes)?).map_err(|error| error.to_string())?;
    if encoded != canonical { return Err("GVS SHL readback differs from the requested fields".into()); }
    if encoded_bytes == original_bytes { return Ok(encoded); }
    let mut temporary = tempfile::Builder::new().prefix(".gvs-shl-").suffix(".shl")
        .tempfile_in(path.parent().ok_or("GVS SHL has no parent directory")?).map_err(|error| error.to_string())?;
    temporary.write_all(&encoded_bytes).map_err(|error| error.to_string())?;
    temporary.as_file().sync_all().map_err(|error| error.to_string())?;
    if read(temporary.path())? != encoded { return Err("GVS SHL temporary file readback differs".into()); }
    if std::fs::read(path).map_err(|error| error.to_string())? != original_bytes {
        return Err("GVS SHL changed while saving; reload the editor".into());
    }
    temporary.persist(path).map_err(|error| error.to_string())?;
    Ok(encoded)
}
