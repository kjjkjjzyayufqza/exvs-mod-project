// EXVS Mod Project by kjjkjjzyayufqza. Preserve the author and repository identity.
// In-repository work follows AGENTS.md, ACCEPTABLE_USE.md and LICENSE.

//! Existing native NUTEXB metadata with explicit external preservation payloads.
//! The existing GVS/VS2 codec owns all native parsing and writing. Pixel data,
//! the original name field, and the opaque v1.1 table never become JSON blobs.

use exvs_gvs::nutexb::Nutexb;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub const NUTEXB_JSON_FORMAT: &str = "exvs2.nutexb.external";
const MAX_NATIVE_BYTES: usize = 64 * 1024 * 1024;
const MAX_JSON_BYTES: usize = 1024 * 1024;
const NAME_FIELD_BYTES: usize = 0x40;
const V11_TABLE_BYTES: usize = 0x804;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NutexbBlobRef {
    /// Portable workspace-relative path. Resolving it must remain inside the
    /// caller's selected workspace, including after following filesystem links.
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NutexbPayloadRefs {
    pub data: NutexbBlobRef,
    pub name_field: NutexbBlobRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v11_table: Option<NutexbBlobRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NutexbJsonDocument {
    pub format: String,
    /// The existing serde representation. Its three skipped native fields are
    /// restored exclusively from payloads, never from an inline alternative.
    pub metadata: Nutexb,
    pub payloads: NutexbPayloadRefs,
}

/// Intentionally not Serialize: the bytes belong in a separate native payload.
pub struct NutexbExternalBlob {
    pub reference: NutexbBlobRef,
    pub data: Vec<u8>,
}

pub struct NutexbJsonExport {
    pub json_text: String,
    pub blobs: Vec<NutexbExternalBlob>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn relative_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.len() > 4096
        || path.contains('\\') || path.contains(':')
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err("NUTEXB payload path must be a bounded relative path using normal '/' components".into());
    }
    Ok(())
}

fn check_reference(reference: &NutexbBlobRef, maximum: usize) -> Result<(), String> {
    relative_path(&reference.path)?;
    if reference.bytes > maximum {
        return Err(format!("NUTEXB payload {} exceeds its byte limit", reference.path));
    }
    if reference.sha256.len() != 64 || !reference.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("NUTEXB payload {} lacks a valid SHA-256", reference.path));
    }
    Ok(())
}

fn check_document(document: &NutexbJsonDocument) -> Result<(), String> {
    if document.format != NUTEXB_JSON_FORMAT {
        return Err(format!("Expected NUTEXB JSON format {NUTEXB_JSON_FORMAT}"));
    }
    let metadata = &document.metadata;
    if metadata.name.as_bytes().contains(&0) || metadata.name.len() >= NAME_FIELD_BYTES {
        return Err("NUTEXB name must fit the native field and contain no NUL".into());
    }
    if metadata.width == 0 || metadata.height == 0 || metadata.depth == 0
        || metadata.layer_count == 0 || metadata.layer_count > 64
        || metadata.mip_count == 0 || metadata.mip_count > 16
        || metadata.mip_sizes.len() != metadata.layer_count as usize
        || metadata.mip_sizes.iter().any(|layer| layer.len() != metadata.mip_count as usize)
    {
        return Err("NUTEXB metadata has inconsistent dimensions, layer count or mip counts".into());
    }
    check_reference(&document.payloads.data, MAX_NATIVE_BYTES)?;
    check_reference(&document.payloads.name_field, NAME_FIELD_BYTES)?;
    if document.payloads.name_field.bytes != NAME_FIELD_BYTES {
        return Err("NUTEXB nameField payload must contain exactly 64 bytes".into());
    }
    if metadata.data_size as usize > document.payloads.data.bytes {
        return Err("NUTEXB declared dataSize exceeds its complete native data payload".into());
    }
    match (&document.payloads.v11_table, metadata.version) {
        (Some(reference), (1, 1)) => {
            check_reference(reference, V11_TABLE_BYTES)?;
            if reference.bytes != V11_TABLE_BYTES {
                return Err("NUTEXB v1.1 preservation table must contain exactly 0x804 bytes".into());
            }
        }
        (None, (1, 1)) => return Err("NUTEXB v1.1 requires its opaque table payload".into()),
        (Some(_), _) => return Err("Only NUTEXB v1.1 accepts a v11Table payload".into()),
        (None, _) => {}
    }
    let mut paths = BTreeSet::new();
    for reference in [&document.payloads.data, &document.payloads.name_field]
        .into_iter().chain(document.payloads.v11_table.iter())
    {
        if !paths.insert(reference.path.to_ascii_lowercase()) {
            return Err("NUTEXB payload roles must have distinct external paths".into());
        }
    }
    Ok(())
}

fn load<F>(reference: &NutexbBlobRef, resolve: &mut F) -> Result<Vec<u8>, String>
where
    F: FnMut(&NutexbBlobRef) -> Result<Vec<u8>, String>,
{
    let bytes = resolve(reference)?;
    if bytes.len() != reference.bytes || !digest(&bytes).eq_ignore_ascii_case(&reference.sha256) {
        return Err(format!("NUTEXB payload size/SHA-256 mismatch: {}", reference.path));
    }
    Ok(bytes)
}

/// Rebuild from one authoritative metadata document and its external payloads.
/// The resolver must enforce filesystem containment before reading a reference.
/// Unsupported edits fail when the native reader cannot reproduce the requested
/// metadata or would change any supplied preservation bytes.
pub fn build_native_nutexb_json<F>(text: &str, mut resolve: F) -> Result<Vec<u8>, String>
where
    F: FnMut(&NutexbBlobRef) -> Result<Vec<u8>, String>,
{
    if text.len() > MAX_JSON_BYTES { return Err("NUTEXB JSON exceeds 1 MiB".into()); }
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("Invalid NUTEXB JSON: {e}"))?;
    // Deserialize directly as well so duplicate typed fields are rejected before
    // the Value map used for unknown-field inspection could hide them.
    let mut document: NutexbJsonDocument = serde_json::from_str(text)
        .map_err(|e| format!("Invalid NUTEXB document: {e}"))?;
    check_document(&document)?;
    let expected_metadata = serde_json::to_value(&document.metadata).map_err(|e| e.to_string())?;
    let supplied_metadata = value.get("metadata").and_then(serde_json::Value::as_object)
        .ok_or("NUTEXB metadata must be an object")?;
    let known_metadata = expected_metadata.as_object().ok_or("Native metadata is not an object")?;
    if supplied_metadata.keys().any(|key| !known_metadata.contains_key(key)) {
        return Err("Unknown or inline preservation field in NUTEXB metadata".into());
    }
    document.metadata.data = load(&document.payloads.data, &mut resolve)?;
    document.metadata.name_field = load(&document.payloads.name_field, &mut resolve)?;
    document.metadata.v11_table = document.payloads.v11_table.as_ref()
        .map(|reference| load(reference, &mut resolve)).transpose()?;
    let bytes = document.metadata.to_bytes().map_err(|e| format!("Cannot build native NUTEXB: {e}"))?;
    if bytes.len() > MAX_NATIVE_BYTES { return Err("Native NUTEXB output exceeds 64 MiB".into()); }
    let readback = Nutexb::parse(&bytes).map_err(|e| format!("Native NUTEXB readback failed: {e}"))?;
    let actual_metadata = serde_json::to_value(&readback).map_err(|e| e.to_string())?;
    if actual_metadata != expected_metadata {
        return Err("Native writer did not preserve requested NUTEXB metadata; check v1.1 mipSizes against the retained v11Table and other unsupported edits".into());
    }
    if readback.data != document.metadata.data
        || readback.name_field != document.metadata.name_field
        || readback.v11_table != document.metadata.v11_table
    {
        return Err("Native writer changed a supplied NUTEXB data/nameField/v11Table payload; inconsistent preservation edits are not supported".into());
    }
    Ok(bytes)
}

/// Export existing native serde metadata and exactly the three skipped fields.
/// Rejects any native input the existing codec cannot rebuild byte for byte.
pub fn export_native_nutexb_json(bytes: &[u8], payload_prefix: &str) -> Result<NutexbJsonExport, String> {
    if bytes.len() > MAX_NATIVE_BYTES { return Err("Native NUTEXB input exceeds 64 MiB".into()); }
    relative_path(payload_prefix)?;
    let mut metadata = Nutexb::parse(bytes).map_err(|e| format!("Cannot parse native NUTEXB: {e}"))?;
    if metadata.to_bytes().map_err(|e| e.to_string())? != bytes {
        return Err("Existing NUTEXB codec would normalize source bytes; export rejected".into());
    }
    let mut blobs = Vec::new();
    let mut add = |role: &str, data: Vec<u8>| {
        let reference = NutexbBlobRef {
            path: format!("{payload_prefix}.{role}.bin"), bytes: data.len(), sha256: digest(&data),
        };
        blobs.push(NutexbExternalBlob { reference: reference.clone(), data });
        reference
    };
    let data = add("data", std::mem::take(&mut metadata.data));
    let name_field = add("name-field", std::mem::take(&mut metadata.name_field));
    let v11_table = metadata.v11_table.take().map(|bytes| add("v11-table", bytes));
    let document = NutexbJsonDocument {
        format: NUTEXB_JSON_FORMAT.to_string(), metadata,
        payloads: NutexbPayloadRefs { data, name_field, v11_table },
    };
    check_document(&document)?;
    let json_text = serde_json::to_string_pretty(&document).map_err(|e| e.to_string())? + "\n";
    let rebuilt = build_native_nutexb_json(&json_text, |reference| {
        blobs.iter().find(|blob| blob.reference == *reference)
            .map(|blob| blob.data.clone()).ok_or_else(|| "Exported NUTEXB payload missing".into())
    })?;
    if rebuilt != bytes { return Err("NUTEXB metadata/external-payload export lost native bytes".into()); }
    Ok(NutexbJsonExport { json_text, blobs })
}
