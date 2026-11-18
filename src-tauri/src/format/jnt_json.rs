//! JSON authoring for the existing JNTT document and editor field names.
//! EXVS Mod Project by kjjkjjzyayufqza; governed by LICENSE and AGENTS.md.
//! The existing binary codec remains the only native reader and writer.

use crate::jnttbl_format::{parse_jnttbl_bytes, serialize_jnttbl, JnttblDocument, JnttblEntry};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(remote = "JnttblEntry", rename_all = "camelCase", deny_unknown_fields)]
struct EntryFields {
    hash_id: u32,
    bone_index: u32,
}

#[derive(Serialize, Deserialize)]
struct EntryDocument(#[serde(with = "EntryFields")] JnttblEntry);

mod entries {
    use super::{EntryDocument, JnttblEntry};
    use serde::{ser::SerializeSeq, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(values: &[JnttblEntry], serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(values.len()))?;
        for value in values {
            sequence.serialize_element(&EntryDocument(value.clone()))?;
        }
        sequence.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<JnttblEntry>, D::Error> {
        Ok(Vec::<EntryDocument>::deserialize(deserializer)?
            .into_iter()
            .map(|entry| entry.0)
            .collect())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "JnttblDocument", rename_all = "camelCase", deny_unknown_fields)]
struct DocumentFields {
    version: u32,
    bone_count: u32,
    flag: i32,
    #[serde(with = "entries")]
    entries: Vec<JnttblEntry>,
}

#[derive(Serialize, Deserialize)]
struct Document(#[serde(with = "DocumentFields")] JnttblDocument);

/// Export the native document using the same field names as the existing JNT editor.
/// File paths, skeleton probes and hex previews are caller metadata, not document fields.
pub fn jnt_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    let document = parse_jnttbl_bytes(native)?;
    let mut json = serde_json::to_vec_pretty(&Document(document)).map_err(|e| e.to_string())?;
    json.push(b'\n');
    Ok(json)
}

/// Rebuild with the existing codec, preserving declared bone count independently of rows.
/// This function does not infer skeleton membership, sort hashes or fill missing joints.
pub fn jnt_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let document: Document = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    serialize_jnttbl(&document.0)
}

/// Preserve a registered empty effect-model companion as JSON null.
/// Any nonempty payload must pass the unchanged strict JNTT codec.
pub fn jnt_companion_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    if native.is_empty() {
        Ok(b"null\n".to_vec())
    } else {
        jnt_to_json_bytes(native)
    }
}

/// JSON null restores zero native bytes; an object uses the existing document schema.
/// A real JNTT header with zero entries is still an object, never an absent companion.
pub fn jnt_companion_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let document: Option<Document> = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    match document {
        Some(document) => serialize_jnttbl(&document.0),
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_preserves_header_count_signed_flag_order_and_all_entry_words() {
        let document = JnttblDocument {
            version: u32::MAX,
            bone_count: 37,
            flag: i32::MIN,
            entries: vec![
                JnttblEntry { hash_id: u32::MAX, bone_index: 36 },
                JnttblEntry { hash_id: 0, bone_index: 0 },
                JnttblEntry { hash_id: u32::MAX, bone_index: u32::MAX },
            ],
        };
        let native = serialize_jnttbl(&document).expect("native build");
        let json = jnt_to_json_bytes(&native).expect("JSON export");
        let value: serde_json::Value = serde_json::from_slice(&json).expect("JSON parse");
        assert_eq!(value["boneCount"], 37);
        assert_eq!(value["flag"], i32::MIN);
        assert_eq!(value["entries"][0]["hashId"], u32::MAX);
        assert_eq!(value["entries"].as_array().unwrap().len(), 3);
        assert_eq!(jnt_from_json_bytes(&json).expect("JSON native build"), native);
    }

    #[test]
    fn rejects_truncated_native_unknown_json_fields_and_unsigned_overflow() {
        assert!(jnt_to_json_bytes(b"JNTT").is_err());
        assert!(jnt_from_json_bytes(br#"{"version":1,"boneCount":1,"flag":0,"entries":[],"unused":1}"#).is_err());
        assert!(jnt_from_json_bytes(br#"{"version":1,"boneCount":1,"flag":0,"entries":[{"hashId":4294967296,"boneIndex":0}]}"#).is_err());
    }

    #[test]
    fn absent_companion_is_null_without_weakening_strict_table_parsing() {
        assert_eq!(jnt_companion_to_json_bytes(&[]).expect("empty export"), b"null\n");
        assert!(jnt_companion_from_json_bytes(b"null\n").expect("empty import").is_empty());
        assert!(jnt_to_json_bytes(&[]).is_err());
        assert!(jnt_from_json_bytes(b"null").is_err());
        assert!(jnt_companion_to_json_bytes(b"JNTT").is_err());
        assert!(jnt_companion_from_json_bytes(br#""""#).is_err());
        assert!(jnt_companion_from_json_bytes(br#"{"version":1,"boneCount":0,"flag":0,"entries":[],"unused":0}"#).is_err());
    }

    #[test]
    fn zero_entry_table_remains_an_object_with_the_original_header() {
        let document = JnttblDocument {
            version: 1,
            bone_count: 0,
            flag: -7,
            entries: Vec::new(),
        };
        let native = serialize_jnttbl(&document).expect("native header");
        assert_eq!(native.len(), 16);
        let json = jnt_companion_to_json_bytes(&native).expect("table export");
        assert_eq!(json, jnt_to_json_bytes(&native).expect("strict table export"));
        assert!(serde_json::from_slice::<serde_json::Value>(&json).unwrap().is_object());
        assert_eq!(jnt_companion_from_json_bytes(&json).expect("table import"), native);
    }
}
