//! The existing canonical empty KPKP companion, with strict JSON preservation.
//! EXVS Mod Project by kjjkjjzyayufqza. Populated lip-sync rows remain unsupported.

use serde::{Deserialize, Serialize};

/// `KPKP` lip-sync table header: magic, row count, row table offset, zero.
const KPKP_TABLE_AT: u32 = 0x10;

/// File 1 of a vot pack with no rows. A cue with no row plays without mouth motion.
pub fn empty_lip_sync() -> Vec<u8> {
    let mut out = b"KPKP".to_vec();
    out.extend(0u32.to_le_bytes());
    out.extend(KPKP_TABLE_AT.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmptyLipSyncDocument {
    magic: String,
    row_count: u32,
    table_offset: u32,
    reserved: u32,
}

/// An empty container is16 native bytes, not an absent file or JSON null.
pub fn empty_lip_sync_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    if native != empty_lip_sync() {
        return Err("only the canonical16-byte empty KPKP layout is supported".to_string());
    }
    let document = EmptyLipSyncDocument {
        magic: "KPKP".to_string(), row_count: 0, table_offset: KPKP_TABLE_AT, reserved: 0,
    };
    let mut json = serde_json::to_vec_pretty(&document).map_err(|error| error.to_string())?;
    json.push(b'\n');
    Ok(json)
}

/// Reject invented rows and ignored header edits instead of returning an empty table.
pub fn empty_lip_sync_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let document: EmptyLipSyncDocument =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    if document.magic != "KPKP" || document.row_count != 0
        || document.table_offset != KPKP_TABLE_AT || document.reserved != 0 {
        return Err("JSON does not describe the supported canonical empty KPKP layout".to_string());
    }
    Ok(empty_lip_sync())
}
