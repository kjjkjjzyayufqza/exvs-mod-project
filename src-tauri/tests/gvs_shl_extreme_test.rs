// GVS SHL preservation tests for EXVS Mod Project, author kjjkjjzyayufqza.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Keep author credit and follow AGENTS.md, ACCEPTABLE_USE.md and LICENSE.

use app_lib::gvs::model_preview::{gvs_read_model_document, gvs_write_model_document, GvsAssetType};
use exvs_gvs::{model_validation, package};
use exvs_ps4_common::{archive::{ArchiveHeader, NodeFields}, archive_write::{ArchiveDraft, DataSource}, digest::sha256_file};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

fn string(path: &Path) -> String { path.to_string_lossy().into_owned() }
fn read(package_dir: &Path, path: &Path) -> Result<Value, String> {
    tauri::async_runtime::block_on(gvs_read_model_document(string(package_dir), string(path), GvsAssetType::Gvs)).map(|result| result.document)
}
fn write(package_dir: &Path, path: &Path, document: Value) -> Result<Value, String> {
    tauri::async_runtime::block_on(gvs_write_model_document(string(package_dir), string(path), GvsAssetType::Gvs, document)).map(|result| result.document)
}
fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf, Vec<u8>) {
    let directory = tempfile::tempdir().unwrap();
    let mut bytes = b"SHLL".to_vec();
    for word in [100u32, 0, 1, 0x12345678, 3, 29, 1, 71, 0xaabbccdd, 0x12345678, 0x87654321] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..Default::default() });
    draft.add_file(&[], 0, NodeFields::default(), DataSource::bytes(bytes.clone())).unwrap();
    let source = directory.path().join("7C45E54C.bin");
    draft.write_path(&source).unwrap();
    let package_dir = directory.path().join("package");
    package::extract_package(&source, &package_dir, false).unwrap();
    let manifest = package::load_manifest(&package_dir).unwrap();
    let path = package_dir.join(&manifest.files[0].path);
    // The raw SHLL member may be emitted with a generic extension by old extractors.
    let renamed = path.with_extension("shl");
    if path != renamed {
        std::fs::rename(&path, &renamed).unwrap();
        let mut manifest = manifest;
        manifest.files[0].path = renamed.strip_prefix(&package_dir).unwrap().to_string_lossy().replace('\\', "/");
        package::save_manifest(&package_dir, &manifest).unwrap();
    }
    (directory, package_dir, renamed, bytes)
}

#[test]
fn native_gvs_shl_retains_opaque_tail_and_accepts_bodyless_original_records() {
    let (_directory, package_dir, path, bytes) = fixture();
    let original = read(&package_dir, &path).expect("GVS native SHL read must be available");
    assert_eq!(original["records"][0]["modelType"], 3);
    assert_eq!(write(&package_dir, &path, original.clone()).unwrap(), original);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let mut edited = original;
    edited["records"][0]["modelId"] = json!(0xfedcba98u32);
    edited["records"][0]["modelType"] = json!(4);
    edited["records"][0]["unk1"] = json!(12);
    let saved = write(&package_dir, &path, edited.clone()).unwrap();
    assert_eq!(saved, edited);
    assert_eq!(read(&package_dir, &path).unwrap(), edited);
    let mut expected = bytes;
    expected[0x10..0x14].copy_from_slice(&0xfedcba98u32.to_le_bytes());
    expected[0x14..0x18].copy_from_slice(&4u32.to_le_bytes());
    expected[0x1c..0x20].copy_from_slice(&12u32.to_le_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), expected);
}

#[test]
fn gvs_shl_rejects_unproven_structure_invalid_numbers_and_foreign_targets_without_writes() {
    let (directory, package_dir, path, bytes) = fixture();
    let original = read(&package_dir, &path).unwrap();
    let mut changes = vec![];
    let mut value = original.clone(); value["version"] = json!(101); changes.push(value);
    let mut value = original.clone(); value["reserved08"] = json!(1); changes.push(value);
    let mut value = original.clone(); value["trailingData"] = json!([]); changes.push(value);
    let mut value = original.clone(); value["records"] = json!([]); changes.push(value);
    for (field, number) in [("folderIndex", json!(30)), ("slotIndex", json!(72)), ("unk1", json!(-1)), ("modelId", json!(4294967296u64)), ("modelType", json!(1.25))] {
        let mut value = original.clone(); value["records"][0][field] = number; changes.push(value);
    }
    let mut value = original.clone(); value["unknownField"] = json!(1); changes.push(value);
    for changed in changes {
        assert!(write(&package_dir, &path, changed).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    let foreign = directory.path().join("foreign.shl");
    std::fs::write(&foreign, &bytes).unwrap();
    assert!(write(&package_dir, &foreign, original.clone()).is_err());
    assert_eq!(std::fs::read(&foreign).unwrap(), bytes);
    assert!(serde_json::from_value::<GvsAssetType>(json!("exvs2")).is_err());
    for corrupted in [b"NOPE".to_vec(), bytes[..0x2f].to_vec()] {
        std::fs::write(&path, &corrupted).unwrap();
        assert!(read(&package_dir, &path).is_err());
        assert!(write(&package_dir, &path, original.clone()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), corrupted);
    }
}

#[test]
fn real_gvs_shl_field_edit_reopens_validates_repacks_and_preserves_every_other_member() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let canonical = Path::new("E:/XB/gvs_mod/002chara/001gundam_001gundam_001");
    let manifest = package::load_manifest(canonical).expect("canonical real GVS fixture");
    let original_archive = PathBuf::from(manifest.source_path.as_deref().unwrap());
    let original_archive_sha = sha256_file(&original_archive).unwrap();
    let original_manifest_sha = sha256_file(&package::structure_sidecar(canonical)).unwrap();
    let evidence_root = repository.join("tmp/gvs-unit-model-editor/extreme-shl");
    std::fs::create_dir_all(&evidence_root).unwrap();
    let run = tempfile::Builder::new().prefix("run-").tempdir_in(&evidence_root).unwrap().keep();
    let package_dir = run.join("chara");
    std::fs::create_dir_all(&package_dir).unwrap();
    let mut before = BTreeMap::new();
    for member in &manifest.files {
        let source = canonical.join(&member.path);
        let target = package_dir.join(&member.path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&source, &target).unwrap();
        before.insert(member.path.clone(), sha256_file(&source).unwrap());
    }
    package::save_manifest(&package_dir, &manifest).unwrap();
    let shell_member = manifest.files.iter().find(|member| member.path.ends_with(".shl")).unwrap();
    let path = package_dir.join(&shell_member.path);
    let source = std::fs::read(&path).unwrap();
    let sentinel_output = run.join("rejected/7C45E54C.bin");
    std::fs::create_dir_all(sentinel_output.parent().unwrap()).unwrap();
    std::fs::write(&sentinel_output, b"existing-output-must-survive").unwrap();
    let mut malformed = source.clone(); malformed[..4].copy_from_slice(b"NOPE");
    std::fs::write(&path, malformed).unwrap();
    let rejected = model_validation::validate_unit_model(&package_dir);
    assert!(!rejected.valid, "damaged SHL magic must not pass as opaque Other");
    assert!(model_validation::repack_unit_model(&package_dir, &sentinel_output, None, &[]).is_err());
    assert_eq!(std::fs::read(&sentinel_output).unwrap(), b"existing-output-must-survive");
    std::fs::write(&path, &source).unwrap();
    let original = read(&package_dir, &path).unwrap();
    assert_eq!(original["version"], 100);
    assert_eq!(original["records"].as_array().unwrap().len(), 18);
    let mut edited = original.clone();
    edited["records"][0]["unk1"] = json!(original["records"][0]["unk1"].as_u64().unwrap() + 1);
    assert_eq!(write(&package_dir, &path, edited.clone()).unwrap(), edited);
    assert_eq!(read(&package_dir, &path).unwrap(), edited);
    let saved = std::fs::read(&path).unwrap();
    let diff: Vec<_> = source.iter().zip(&saved).enumerate().filter_map(|(index, (a, b))| (a != b).then_some(index)).collect();
    assert!(!diff.is_empty());
    assert!(diff.iter().all(|offset| (0x1c..0x20).contains(offset)));
    let validation = model_validation::validate_unit_model(&package_dir);
    assert!(validation.valid, "{:?}", validation.errors);
    let output = run.join("out/7C45E54C.bin");
    std::fs::create_dir_all(output.parent().unwrap()).unwrap();
    let report = model_validation::repack_unit_model(&package_dir, &output, None, &[]).unwrap();
    let reopened = run.join("reopened");
    package::extract_package(&output, &reopened, false).unwrap();
    let reopened_manifest = package::load_manifest(&reopened).unwrap();
    let mut expected_members: Vec<_> = manifest.files.iter().map(|member| (member.type_id, sha256_file(&package_dir.join(&member.path)).unwrap())).collect();
    let mut actual_members: Vec<_> = reopened_manifest.files.iter().map(|member| (member.type_id, sha256_file(&reopened.join(&member.path)).unwrap())).collect();
    expected_members.sort(); actual_members.sort();
    assert_eq!(expected_members, actual_members);
    for member in &manifest.files {
        if member.path != shell_member.path {
            assert_eq!(sha256_file(&package_dir.join(&member.path)).unwrap(), before[&member.path]);
        }
        assert_eq!(sha256_file(&canonical.join(&member.path)).unwrap(), before[&member.path]);
    }
    assert_eq!(sha256_file(&original_archive).unwrap(), original_archive_sha);
    assert_eq!(sha256_file(&package::structure_sidecar(canonical)).unwrap(), original_manifest_sha);
    std::fs::write(run.join("evidence.json"), serde_json::to_vec_pretty(&json!({
        "ui": "Shared SHL table; explicit GVS writer; structure locked; raw folder indexes",
        "package": package_dir, "member": shell_member.path, "originalArchive": original_archive,
        "originalArchiveSha256": original_archive_sha, "originalManifestSha256": original_manifest_sha,
        "recordCount": 18, "diffOffsets": diff, "before": original, "after": edited,
        "untouchedMembers": manifest.files.len() - 1, "fullValidation": validation, "negativeMagicValidation": rejected, "repack": report,
        "reopenedMemberPayloadsMatch": true, "canonicalSourceUnchanged": true, "gameplayTested": false
    })).unwrap()).unwrap();
    println!("SHL extreme evidence: {}", run.join("evidence.json").display());
}
