//! Four-byte model character identity, separate from the shared resource table.
//! EXVS Mod Project by kjjkjjzyayufqza; in-repository format authoring only.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CharacterIdDocument {
    character_id: u32,
}

/// The owning model registry selects this format; four arbitrary bytes have no magic.
pub fn character_id_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    let bytes: [u8; 4] = native.try_into()
        .map_err(|_| "model character-ID payload must contain exactly four bytes".to_string())?;
    let character_id = u32::from_le_bytes(bytes);
    let mut json = serde_json::to_vec_pretty(&CharacterIdDocument { character_id })
        .map_err(|error| error.to_string())?;
    json.push(b'\n');
    Ok(json)
}

/// Preserve all32 unsigned bits; registration and resource ownership are caller checks.
pub fn character_id_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let document: CharacterIdDocument =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    Ok(document.character_id.to_le_bytes().to_vec())
}
