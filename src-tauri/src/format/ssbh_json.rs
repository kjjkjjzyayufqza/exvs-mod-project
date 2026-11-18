//! Native SSBH JSON authoring for EXVS Mod Project by kjjkjjzyayufqza.
//!
//! Reuses the existing `ssbh_lib::SsbhFile` serde schema and binary codecs.
//! Unlike preview/interchange data, this representation keeps native mesh and
//! animation buffers and all skeleton matrices. Export requires byte equality;
//! layouts the existing writer normalizes are rejected rather than rewritten.

use ssbh_lib::{Ssbh, SsbhFile};
use std::io::Cursor;

const MAX_NATIVE_BYTES: usize = 64 * 1024 * 1024;
const MAX_JSON_BYTES: usize = 256 * 1024 * 1024;

fn expected_kind(extension: &str) -> Result<&'static str, String> {
    match extension.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "numshb" => Ok("Mesh"),
        "numdlb" => Ok("Modl"),
        "nusktb" => Ok("Skel"),
        "numatb" => Ok("Matl"),
        "nuhlpb" => Ok("Hlpb"),
        "nuanmb" => Ok("Anim"),
        _ => Err(format!("Unsupported native SSBH JSON extension: {extension}")),
    }
}

fn check_kind(file: &SsbhFile, extension: &str) -> Result<(), String> {
    let actual = match &file.data {
        Ssbh::Mesh(_) => "Mesh",
        Ssbh::Modl(_) => "Modl",
        Ssbh::Skel(_) => "Skel",
        Ssbh::Matl(_) => "Matl",
        Ssbh::Hlpb(_) => "Hlpb",
        Ssbh::Anim(_) => "Anim",
        _ => return Err("Unsupported native SSBH JSON document type".into()),
    };
    let expected = expected_kind(extension)?;
    if actual != expected {
        return Err(format!("Native SSBH JSON type mismatch: expected {expected}, found {actual}"));
    }
    Ok(())
}

fn reject_embedded_nulls(valid_json: &str) -> Result<(), String> {
    let bytes = valid_json.as_bytes();
    let mut offset = 0usize;
    while offset < bytes.len() {
        if bytes[offset] == b'\\' {
            if bytes.get(offset + 1..offset + 6) == Some(b"u0000".as_slice()) {
                return Err("Embedded NUL is not supported in native SSBH strings".into());
            }
            // The caller has already parsed valid JSON. Skip an escaped pair
            // so the literal string \\u0000 is not mistaken for a NUL escape.
            offset += 2;
        } else {
            offset += 1;
        }
    }
    Ok(())
}

/// Rebuild native bytes from the existing low-level SSBH JSON representation.
///
/// The serialized native document must survive a binary readback unchanged.
/// This rejects values the native writer cannot preserve, including embedded
/// string terminators. It does not validate gameplay references or bone policy.
pub fn build_native_ssbh_json(text: &str, extension: &str) -> Result<Vec<u8>, String> {
    expected_kind(extension)?;
    if text.len() > MAX_JSON_BYTES {
        return Err("Native SSBH JSON exceeds the 256 MiB input limit".into());
    }
    let file: SsbhFile = serde_json::from_str(text)
        .map_err(|error| format!("Invalid native SSBH JSON: {error}"))?;
    check_kind(&file, extension)?;
    // CString serialization itself truncates at NUL, so scan the validated
    // original text before computing the expected native document.
    reject_embedded_nulls(text)?;
    let expected = serde_json::to_vec(&file)
        .map_err(|error| format!("Cannot serialize native SSBH document: {error}"))?;
    let mut cursor = Cursor::new(Vec::new());
    file.write(&mut cursor)
        .map_err(|error| format!("Cannot build native SSBH: {error}"))?;
    let bytes = cursor.into_inner();
    if bytes.len() > MAX_NATIVE_BYTES {
        return Err("Native SSBH output exceeds the 64 MiB limit".into());
    }
    let readback = SsbhFile::read(&mut Cursor::new(&bytes))
        .map_err(|error| format!("Cannot read rebuilt native SSBH: {error}"))?;
    check_kind(&readback, extension)?;
    let actual = serde_json::to_vec(&readback)
        .map_err(|error| format!("Cannot serialize native SSBH readback: {error}"))?;
    if actual != expected {
        return Err("Native SSBH JSON data changed during binary write/readback".into());
    }
    Ok(bytes)
}

/// Export native JSON only if its unedited rebuild is byte-identical to input.
///
/// Padding, string encodings, relative-pointer layout and nonfinite floats are
/// not assumed lossless merely because the native types implement serde.
pub fn export_native_ssbh_json(bytes: &[u8], extension: &str) -> Result<String, String> {
    expected_kind(extension)?;
    if bytes.len() > MAX_NATIVE_BYTES {
        return Err("Native SSBH input exceeds the 64 MiB limit".into());
    }
    let file = SsbhFile::read(&mut Cursor::new(bytes))
        .map_err(|error| format!("Cannot read native SSBH: {error}"))?;
    check_kind(&file, extension)?;
    // Compact serialization avoids expanding every byte-buffer element onto a
    // separate indented line. It remains the ordinary existing serde schema.
    let mut text = serde_json::to_string(&file)
        .map_err(|error| format!("Cannot serialize native SSBH JSON: {error}"))?;
    text.push('\n');
    let rebuilt = build_native_ssbh_json(&text, extension)?;
    if rebuilt != bytes {
        let offset = rebuilt.iter().zip(bytes).position(|(left, right)| left != right)
            .unwrap_or(rebuilt.len().min(bytes.len()));
        return Err(format!(
            "Native SSBH JSON rebuild is not byte-identical: first difference 0x{offset:X}, input {} bytes, rebuilt {} bytes",
            bytes.len(), rebuilt.len()
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ssbh_lib::formats::modl::Modl;

    fn model_fixture(name: ssbh_lib::SsbhString) -> Vec<u8> {
        let model = Modl::V17 {
            model_name: name,
            skeleton_file_name: "fixture.nusktb".into(),
            material_file_names: vec!["fixture.numatb".into()].into(),
            animation_file_name: ssbh_lib::RelPtr64::new("".into()),
            mesh_file_name: "fixture.numshb".into(),
            entries: Vec::new().into(),
        };
        let mut output = Cursor::new(Vec::new());
        model.write(&mut output).unwrap();
        output.into_inner()
    }

    #[test]
    fn native_model_json_rebuild_keeps_registered_names() {
        let bytes = model_fixture("fixture".into());
        let text = export_native_ssbh_json(&bytes, ".numdlb").unwrap();
        assert_eq!(bytes, build_native_ssbh_json(&text, "numdlb").unwrap());
        assert!(text.contains("fixture.nusktb"));
        assert!(text.contains("fixture.numatb"));
    }

    #[test]
    fn rejects_wrong_payload_type_and_unrequested_shader_format() {
        let bytes = model_fixture("fixture".into());
        assert!(export_native_ssbh_json(&bytes, "numshb").unwrap_err().contains("type mismatch"));
        assert!(export_native_ssbh_json(&bytes, "nushdb").unwrap_err().contains("Unsupported"));
    }

    #[test]
    fn rejects_writer_normalized_header_bytes() {
        let mut bytes = model_fixture("fixture".into());
        bytes[4] ^= 1;
        assert!(export_native_ssbh_json(&bytes, "numdlb").unwrap_err().contains("not byte-identical"));
    }

    #[test]
    fn rejects_lossy_native_string_encoding() {
        let bytes = model_fixture(ssbh_lib::SsbhString::from_bytes(&[0xFF]));
        assert!(export_native_ssbh_json(&bytes, "numdlb").unwrap_err().contains("not byte-identical"));
    }

    #[test]
    fn rejects_json_embedded_string_terminator() {
        let bytes = model_fixture("fixture".into());
        let text = export_native_ssbh_json(&bytes, "numdlb").unwrap();
        let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
        document["Modl"]["V17"]["model_name"] = serde_json::json!("before\0after");
        let changed = serde_json::to_string(&document).unwrap();
        assert!(build_native_ssbh_json(&changed, "numdlb").unwrap_err().contains("Embedded NUL"));
    }

    #[test]
    fn preserves_literal_backslash_u0000_in_native_strings() {
        let bytes = model_fixture(r"before\u0000after".into());
        let text = export_native_ssbh_json(&bytes, "numdlb").unwrap();
        assert_eq!(bytes, build_native_ssbh_json(&text, "numdlb").unwrap());
    }
}
