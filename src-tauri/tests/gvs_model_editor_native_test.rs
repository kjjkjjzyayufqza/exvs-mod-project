// GVS native model-edit regression tests for EXVS Mod Project by kjjkjjzyayufqza.
// Source: https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Read AGENTS.md, ACCEPTABLE_USE.md and LICENSE before editing this source.
// Keep the author identity and each file's distinct notice intact.

use app_lib::gvs::model_preview::{gvs_import_motion_member, gvs_list_preview_models, gvs_load_model_preview, gvs_read_model_document, gvs_write_model_document, GvsAssetType};
use exvs_gvs::{kinds::type_for_extension, package};
use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};
use glam::Mat4;
use serde_json::Value;
use ssbh_data::anim_data::AnimData;
use ssbh_data::skel_data::{BillboardType, BoneData, SkelData};
use std::path::{Path, PathBuf};
use exvs_ps4_common::digest::sha256_file;

struct Fixture {
    _directory: tempfile::TempDir,
    source: PathBuf,
    package: PathBuf,
    skeleton: PathBuf,
    animation: PathBuf,
    foreign: PathBuf,
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let skeleton = directory.path().join("body.nusktb");
    SkelData {
        major_version: 1, minor_version: 0,
        bones: vec![BoneData { name: "ROOT".into(), transform: Mat4::IDENTITY, parent_index: None, billboard_type: BillboardType::Disabled }],
    }.write_to_file(&skeleton).unwrap();
    let animation = directory.path().join("idle.nuanmb");
    write_animation(&animation, 1, 2, 3.0);
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..Default::default() });
    for (extension, path) in [("nusktb", &skeleton), ("nuanmb", &animation)] {
        draft.add_file(&[], type_for_extension(extension), NodeFields::default(), DataSource::File(path.clone())).unwrap();
    }
    draft.add_file(&[], 0, NodeFields::default(), DataSource::bytes(b"unknown-untouched-member".to_vec())).unwrap();
    let source = directory.path().join("source.bin");
    draft.write_path(&source).unwrap();
    let package_dir = directory.path().join("package");
    package::extract_package(&source, &package_dir, false).unwrap();
    let manifest = package::load_manifest(&package_dir).unwrap();
    let member = |extension: &str| package_dir.join(&manifest.files.iter().find(|file| file.path.ends_with(extension)).unwrap().path);
    let skeleton_member = member(".nusktb");
    let animation_member = member(".nuanmb");
    Fixture { source, package: package_dir, skeleton: skeleton_member, animation: animation_member, foreign: skeleton, _directory: directory }
}

fn write_animation(path: &Path, major: u16, minor: u16, frame: f32) {
    AnimData { major_version: major, minor_version: minor, name: None, final_frame_index: frame, groups: vec![] }.write_to_file(path).unwrap();
}

fn string(path: &Path) -> String { path.to_string_lossy().into_owned() }

#[test]
fn selected_native_save_retains_version_and_other_members() {
    let fixture = fixture();
    let source = std::fs::read(&fixture.source).unwrap();
    let manifest = package::load_manifest(&fixture.package).unwrap();
    let before: Vec<_> = manifest.files.iter().map(|file| std::fs::read(fixture.package.join(&file.path)).unwrap()).collect();
    let mut document = tauri::async_runtime::block_on(gvs_read_model_document(string(&fixture.package), string(&fixture.skeleton), GvsAssetType::Gvs)).unwrap().document;
    document["bones"][0]["name"] = Value::from("EDITED_ROOT");
    tauri::async_runtime::block_on(gvs_write_model_document(string(&fixture.package), string(&fixture.skeleton), GvsAssetType::Gvs, document)).unwrap();
    let saved = SkelData::from_file(&fixture.skeleton).unwrap();
    assert_eq!((saved.major_version, saved.minor_version), (1, 0));
    assert_eq!(saved.bones[0].name, "EDITED_ROOT");
    for (index, file) in manifest.files.iter().enumerate() {
        if !file.path.ends_with(".nusktb") { assert_eq!(std::fs::read(fixture.package.join(&file.path)).unwrap(), before[index]); }
    }
    assert_eq!(std::fs::read(&fixture.source).unwrap(), source);
}

#[test]
fn format_mismatch_cycle_and_invalid_native_precision_leave_destination_unchanged() {
    assert!(serde_json::from_value::<GvsAssetType>(Value::from("exvs2")).is_err());
    let fixture = fixture();
    let before = std::fs::read(&fixture.skeleton).unwrap();
    let original = tauri::async_runtime::block_on(gvs_read_model_document(string(&fixture.package), string(&fixture.skeleton), GvsAssetType::Gvs)).unwrap().document;
    let mut changed = original.clone(); changed["major_version"] = Value::from(2);
    let error = tauri::async_runtime::block_on(gvs_write_model_document(string(&fixture.package), string(&fixture.skeleton), GvsAssetType::Gvs, changed)).err().expect("expected rejection");
    assert!(error.contains("version"));
    let mut cyclic = original.clone(); cyclic["bones"][0]["parent_index"] = Value::from(0);
    let error = tauri::async_runtime::block_on(gvs_write_model_document(string(&fixture.package), string(&fixture.skeleton), GvsAssetType::Gvs, cyclic)).err().expect("expected rejection");
    assert!(error.contains("cyclic"));
    let mut overflow = original;
    fn overflow_first_number(value: &mut Value) -> bool {
        match value {
            Value::Number(_) => { *value = Value::from(1e100); true },
            Value::Array(values) => values.iter_mut().any(overflow_first_number),
            Value::Object(values) => values.values_mut().any(overflow_first_number),
            _ => false,
        }
    }
    assert!(overflow_first_number(&mut overflow["bones"][0]["transform"]));
    assert!(tauri::async_runtime::block_on(gvs_write_model_document(string(&fixture.package), string(&fixture.skeleton), GvsAssetType::Gvs, overflow)).is_err());
    assert_eq!(std::fs::read(&fixture.skeleton).unwrap(), before);
}

#[test]
fn foreign_files_are_never_native_write_targets() {
    let fixture = fixture();
    let before = std::fs::read(&fixture.foreign).unwrap();
    let document = serde_json::to_value(SkelData::from_file(&fixture.foreign).unwrap()).unwrap();
    assert!(tauri::async_runtime::block_on(gvs_write_model_document(string(&fixture.package), string(&fixture.foreign), GvsAssetType::Gvs, document)).is_err());
    assert_eq!(std::fs::read(&fixture.foreign).unwrap(), before);
}

#[test]
fn motion_import_retains_original_version_timebase_and_exact_converted_bytes() {
    let fixture = fixture();
    let before = std::fs::read(&fixture.animation).unwrap();
    let converted = fixture._directory.path().join("converted.nuanmb");
    write_animation(&converted, 2, 0, 6.0);
    let error = tauri::async_runtime::block_on(gvs_import_motion_member(string(&fixture.package), string(&fixture.animation), string(&converted), GvsAssetType::Gvs)).err().expect("expected rejection");
    assert!(error.contains("version"));
    assert_eq!(std::fs::read(&fixture.animation).unwrap(), before);
    write_animation(&converted, 1, 2, 6.0);
    tauri::async_runtime::block_on(gvs_import_motion_member(string(&fixture.package), string(&fixture.animation), string(&converted), GvsAssetType::Gvs)).unwrap();
    assert_eq!(std::fs::read(&fixture.animation).unwrap(), std::fs::read(&converted).unwrap());
    let before_timebase_error = std::fs::read(&fixture.animation).unwrap();
    let mut raw = ssbh_lib::SsbhFile::read(&mut std::io::Cursor::new(std::fs::read(&converted).unwrap())).unwrap();
    match &mut raw.data {
        ssbh_lib::Ssbh::Anim(file) => match &mut file.data {
            ssbh_lib::formats::anim::Anim::V12 { final_frame_index, .. } => *final_frame_index = 30.0,
            _ => panic!("expected v1.2"),
        },
        _ => panic!("expected Anim"),
    }
    raw.write_to_file(&converted).unwrap();
    let error = tauri::async_runtime::block_on(gvs_import_motion_member(string(&fixture.package), string(&fixture.animation), string(&converted), GvsAssetType::Gvs)).err().expect("expected rejection");
    assert!(error.contains("timebase"));
    assert_eq!(std::fs::read(&fixture.animation).unwrap(), before_timebase_error);
}

#[test]
fn real_gvs_native_documents_edit_every_supported_kind_and_load_the_shared_preview() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let source_package = repository.join("tmp/gvs-ws/ws/002chara/001gundam_001gundam_001");
    assert!(source_package.is_dir(), "real GVS acceptance fixture must be available");
    let manifest = package::load_manifest(&source_package).unwrap();
    let source_archive = PathBuf::from(manifest.source_path.as_deref().expect("real archive source path"));
    let archive_digest = sha256_file(&source_archive).unwrap();
    let directory = tempfile::Builder::new().prefix("native-real-").tempdir_in(repository.join("tmp/gvs-unit-model-editor")).unwrap();
    let package_dir = directory.path().join("chara");
    std::fs::create_dir_all(&package_dir).unwrap();
    for member in &manifest.files {
        let target = package_dir.join(&member.path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(source_package.join(&member.path), target).unwrap();
    }
    package::save_manifest(&package_dir, &manifest).unwrap();
    let models = tauri::async_runtime::block_on(gvs_list_preview_models(string(&package_dir), string(&package_dir))).unwrap();
    assert!(!models.is_empty());
    let preview = tauri::async_runtime::block_on(gvs_load_model_preview(string(&package_dir), models[0].clone())).unwrap();
    println!("real GVS preview material warnings: {:?}", preview.warnings);
    assert!(preview.warnings.is_empty(), "stock GVS references must resolve through the manifest adapter");
    let declared_materials = preview.modl["material_file_names"].as_array().expect("model materials");
    let profiles = &preview.matl_profile_catalog.as_ref().expect("GVS material profile catalog").profiles;
    assert!(profiles.len() >= declared_materials.len(), "every declared GVS material must load into the catalog");
    assert!(profiles.iter().any(|profile| profile.id == "maya"));
    assert!(profiles.iter().any(|profile| profile.id == "nust"));
    println!("real GVS material profiles: {:?}", profiles.iter().map(|profile| &profile.id).collect::<Vec<_>>());
    assert!(Path::new(&preview.mesh_path).is_file());
    assert!(preview.skel.is_some());
    assert!(!preview.resolved_nutexb_paths.is_empty());
    let mesh = ssbh_data::mesh_data::MeshData::from_file(&preview.mesh_path).unwrap();
    assert!(mesh.objects.iter().any(|object| !object.vertex_indices.is_empty()));
    fn bump_first_number(value: &mut Value) -> bool {
        match value {
            Value::Number(number) => { *value = Value::from(number.as_f64().unwrap() + 0.125); true },
            Value::Array(values) => values.iter_mut().any(bump_first_number),
            Value::Object(values) => values.values_mut().any(bump_first_number),
            _ => false,
        }
    }
    for extension in ["numatb", "numshb", "numdlb", "nuhlpb", "nusktb"] {
        let member = manifest.files.iter().find(|member| member.path.ends_with(&format!(".{extension}"))).unwrap();
        let path = package_dir.join(&member.path);
        let before: Vec<_> = manifest.files.iter().map(|member| sha256_file(&package_dir.join(&member.path)).unwrap()).collect();
        let read = tauri::async_runtime::block_on(gvs_read_model_document(string(&package_dir), string(&path), GvsAssetType::Gvs)).unwrap();
        let original = read.document;
        let mut edited = original.clone();
        let changed = match extension {
            "numshb" => bump_first_number(&mut edited["objects"][0]["positions"]),
            "nusktb" => bump_first_number(&mut edited["bones"][0]["transform"]),
            "numdlb" => { edited["model_name"] = Value::from(format!("{}_native_edit", original["model_name"].as_str().unwrap())); true },
            "numatb" => {
                let changed = ["floats", "vectors", "uv_transforms"].into_iter()
                    .any(|field| bump_first_number(&mut edited["entries"][0][field]));
                assert!(changed, "real material fixture must expose an editable numeric attribute");
                changed
            },
            "nuhlpb" => {
                let key = if edited["aim_constraints"].as_array().is_some_and(|items| !items.is_empty()) { "aim_constraints" } else { "orient_constraints" };
                if let Some(name) = original[key].get(0).and_then(|item| item["name"].as_str()) {
                    edited[key][0]["name"] = Value::from(format!("{name}_native_edit")); true
                } else { false }
            },
            _ => unreachable!(),
        };
        println!("real GVS {extension} {}.{} edit={changed}", original["major_version"], original["minor_version"]);
        let result = tauri::async_runtime::block_on(gvs_write_model_document(string(&package_dir), string(&path), GvsAssetType::Gvs, edited.clone()))
            .unwrap_or_else(|error| panic!("real {extension} save: {error}"));
        assert_eq!(result.document["major_version"], original["major_version"]);
        assert_eq!(result.document["minor_version"], original["minor_version"]);
        assert_eq!(tauri::async_runtime::block_on(gvs_read_model_document(string(&package_dir), string(&path), GvsAssetType::Gvs)).unwrap().document, result.document);
        assert_eq!(result.document, edited);
        for (index, other) in manifest.files.iter().enumerate() {
            if other.path != member.path { assert_eq!(sha256_file(&package_dir.join(&other.path)).unwrap(), before[index], "unrelated {} changed", other.path); }
        }
        if changed { assert_ne!(sha256_file(&path).unwrap(), before[manifest.files.iter().position(|file| file.path == member.path).unwrap()]); }
        assert_eq!(sha256_file(&source_archive).unwrap(), archive_digest);
    }
}

#[test]
fn direct_extract_opens_the_selected_folder_with_all_members_and_original_hash_identity() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("7C45E54C.bin");
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..Default::default() });
    for bytes in [b"opaque member".as_slice(), b"another archive member".as_slice()] {
        draft.add_file(&[], 0, NodeFields::default(), DataSource::bytes(bytes.to_vec())).unwrap();
    }
    let mesh = directory.path().join("body.numshb");
    ssbh_data::mesh_data::MeshData { major_version: 1, minor_version: 8, objects: Vec::new(), is_vs2: true }.write_to_file(&mesh).unwrap();
    let model = directory.path().join("body.numdlb");
    ssbh_data::modl_data::ModlData { major_version: 1, minor_version: 7, model_name: "body".into(), skeleton_file_name: String::new(), material_file_names: Vec::new(), animation_file_name: None, mesh_file_name: "body.numshb".into(), entries: Vec::new() }.write_to_file(&model).unwrap();
    draft.add_file(&[], 0x0E, NodeFields::default(), DataSource::File(mesh)).unwrap();
    draft.add_file(&[], 0x0F, NodeFields::default(), DataSource::File(model)).unwrap();
    draft.write_path(&source).unwrap();
    let digest = sha256_file(&source).unwrap();
    let output = directory.path().join("selected-folder");
    let report = tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_extract_unit_model(string(&source), string(&output))).unwrap();
    assert_eq!(PathBuf::from(report.package_dir), output);
    assert_eq!(report.file_count, draft.files.len());
    let manifest = package::load_manifest(&output).unwrap();
    assert_eq!(manifest.source_name, "7C45E54C");
    assert_eq!(manifest.source_sha256.as_deref(), Some(digest.as_str()));
    assert_eq!(manifest.files.len(), draft.files.len());
    for (index, file) in manifest.files.iter().enumerate() {
        assert_eq!(std::fs::read(output.join(&file.path)).unwrap(), draft.files[index].source.read_all().unwrap());
    }
    assert_eq!(sha256_file(&source).unwrap(), digest);
}

#[test]
fn direct_extract_rejects_wrong_format_name_and_existing_output_without_mutation() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("7C45E54C.bin");
    ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(b"payload".to_vec())).write_path(&source).unwrap();
    let output = directory.path().join("selected-folder");
    std::fs::create_dir(&output).unwrap();
    std::fs::write(output.join("keep.txt"), b"existing data").unwrap();
    let extract = |source: &Path, output: &Path| tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_extract_unit_model(string(source), string(output)));
    assert!(extract(&source, &output).is_err());
    assert_eq!(std::fs::read(output.join("keep.txt")).unwrap(), b"existing data");
    let wrong_name = directory.path().join("model.bin");
    std::fs::copy(&source, &wrong_name).unwrap();
    let next = directory.path().join("new-folder");
    assert!(extract(&wrong_name, &next).is_err());
    assert!(!next.exists());
    let wrong_format = directory.path().join("11223344.bin");
    std::fs::write(&wrong_format, b"not a PS4 archive").unwrap();
    assert!(extract(&wrong_format, &next).is_err());
    assert!(!next.exists());
    assert_eq!(std::fs::read_dir(&output).unwrap().count(), 1);
}

#[test]
fn direct_extract_protects_source_game_tree_ancestors_and_manifest_sidecars() {
    let directory = tempfile::tempdir().unwrap();
    let game = directory.path().join("game");
    let source = game.join("archives/7C/7C45E54C.bin");
    ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(b"payload".to_vec())).write_path(&source).unwrap();
    let digest = sha256_file(&source).unwrap();
    let extract = |output: &Path| tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_extract_unit_model(string(&source), string(output)));
    for output in [game.join("new-model"), game.join("archives/7C/extracted"), game.clone(), directory.path().to_path_buf(), source.clone()] {
        assert!(extract(&output).is_err(), "{}", output.display());
    }
    let output = directory.path().join("selected-empty-folder");
    std::fs::create_dir(&output).unwrap();
    let sidecar = package::structure_sidecar(&output);
    std::fs::write(&sidecar, b"preserved foreign metadata").unwrap();
    assert!(extract(&output).is_err());
    assert_eq!(std::fs::read(sidecar).unwrap(), b"preserved foreign metadata");
    assert_eq!(std::fs::read_dir(output).unwrap().count(), 0);
    assert_eq!(sha256_file(&source).unwrap(), digest);
}

#[cfg(windows)]
#[test]
fn direct_extract_rejects_a_junction_that_redirects_the_selected_folder_into_the_game() {
    let directory = tempfile::tempdir().unwrap();
    let game = directory.path().join("game");
    let source = game.join("archives/7C/7C45E54C.bin");
    ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(b"payload".to_vec())).write_path(&source).unwrap();
    let link = directory.path().join("selected-link");
    let status = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg("New-Item -ItemType Junction -Path $env:GVS_LINK -Target $env:GVS_GAME | Out-Null")
        .env("GVS_LINK", &link).env("GVS_GAME", &game).status().unwrap();
    assert!(status.success());
    let output = link.join("new-folder");
    let result = tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_extract_unit_model(string(&source), string(&output)));
    assert!(result.is_err());
    assert!(!game.join("new-folder").exists());
}

#[test]
fn direct_extract_rejects_shared_wrapper_non_model_packs_before_assigning_a_gvs_manifest() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("selected-empty-folder");
    std::fs::create_dir(&output).unwrap();
    for (index, payload) in [b"NUD\0MBON-like model bytes".as_slice(), b"NUS3sound-only pack".as_slice(), b"global parameter table only".as_slice()].into_iter().enumerate() {
        let source = directory.path().join(format!("{:08X}.bin", 0x11223344 + index));
        ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(payload.to_vec())).write_path(&source).unwrap();
        let digest = sha256_file(&source).unwrap();
        let result = tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_extract_unit_model(string(&source), string(&output)));
        assert!(result.is_err(), "shared PS4 wrapper alone must not identify pack {index} as a GVS unit");
        assert_eq!(std::fs::read_dir(&output).unwrap().count(), 0);
        assert!(!package::structure_sidecar(&output).exists());
        assert_eq!(sha256_file(&source).unwrap(), digest);
    }
}

#[test]
fn direct_extract_rejects_type_ids_with_malformed_ssbh_payloads_before_writes() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("7C45E54C.bin");
    let mut draft = ArchiveDraft::empty(ArchiveHeader::default());
    let mut mesh = vec![0u8; 0x30]; mesh[..4].copy_from_slice(b"HBSS"); mesh[0x10..0x14].copy_from_slice(b"HSEM");
    let mut model = vec![0u8; 0x30]; model[..4].copy_from_slice(b"HBSS"); model[0x10..0x14].copy_from_slice(b"LDOM");
    draft.add_file(&[], 0x0E, NodeFields::default(), DataSource::bytes(mesh)).unwrap();
    draft.add_file(&[], 0x0F, NodeFields::default(), DataSource::bytes(model)).unwrap();
    draft.write_path(&source).unwrap();
    let output = directory.path().join("new-folder");
    let result = tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_extract_unit_model(string(&source), string(&output)));
    assert!(result.is_err(), "type ids and magic alone cannot substitute for decoded model/mesh data");
    assert!(!output.exists());
    assert!(!package::structure_sidecar(&output).exists());
}

#[test]
fn actual_user_canonical_gvs_folder_loads_bundle_params_and_every_model_read_only() {
    let package_dir = Path::new("E:/XB/gvs_mod/002chara/001gundam_001gundam_001");
    assert!(package_dir.is_dir(), "the user's canonical GVS fixture is required for this regression");
    let sidecar_digest = sha256_file(&package::structure_sidecar(package_dir)).unwrap();
    let manifest = package::load_manifest(package_dir).unwrap();
    let source = Path::new(manifest.source_path.as_deref().unwrap());
    let source_digest = sha256_file(source).unwrap();
    let member_digests: Vec<_> = manifest.files.iter().map(|member| sha256_file(&package_dir.join(&member.path)).unwrap()).collect();
    let mut errors = Vec::new();
    match tauri::async_runtime::block_on(app_lib::gvs::model_bundle::gvs_model_bundle(string(package_dir))) {
        Ok(view) => {
            assert_eq!(view.bundle.members.len(), manifest.files.len());
            assert!(view.bundle.counts.model > 0 && view.bundle.counts.param > 0 && view.bundle.counts.motion > 0);
        },
        Err(error) => errors.push(format!("bundle: {error}")),
    }
    match tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_param_tables(string(package_dir))) {
        Ok(tables) => {
            assert!(tables.len() >= 8, "all recognized unit parameter tables should be visible");
            assert!(tables.iter().any(|table| table.kind == "characterparam"));
            for table in tables { assert!(Path::new(&table.path).is_file()); }
        },
        Err(error) => errors.push(format!("params: {error}")),
    }
    let expected_models: Vec<_> = manifest.files.iter().filter(|member| member.path.ends_with(".numdlb")).collect();
    match tauri::async_runtime::block_on(gvs_list_preview_models(string(package_dir), string(package_dir))) {
        Ok(paths) => assert_eq!(paths.len(), expected_models.len()),
        Err(error) => errors.push(format!("model-list: {error}")),
    }
    for member in expected_models {
        match tauri::async_runtime::block_on(gvs_load_model_preview(string(package_dir), string(&package_dir.join(&member.path)))) {
            Ok(bundle) => {
                assert!(Path::new(&bundle.mesh_path).is_file(), "{}", member.path);
                assert!(bundle.skel.is_some(), "{}", member.path);
                assert!(!bundle.resolved_nutexb_paths.is_empty(), "textures for {}", member.path);
                assert!(bundle.matl_profile_catalog.as_ref().is_some_and(|catalog| !catalog.profiles.is_empty()), "materials for {}", member.path);
            },
            Err(error) => errors.push(format!("{}: {error}", member.path)),
        }
    }
    assert_eq!(sha256_file(source).unwrap(), source_digest);
    assert_eq!(sha256_file(&package::structure_sidecar(package_dir)).unwrap(), sidecar_digest);
    for (member, digest) in manifest.files.iter().zip(member_digests) {
        assert_eq!(sha256_file(&package_dir.join(&member.path)).unwrap(), digest, "source member {} changed", member.path);
    }
    assert!(errors.is_empty(), "actual folder load errors:\n{}", errors.join("\n\n"));
    let preflight = exvs_gvs::model_validation::validate_unit_model(package_dir);
    assert!(preflight.valid, "actual canonical package strict preflight errors: {:#?}", preflight.errors);
}

#[test]
fn actual_user_canonical_gvs_folder_textures_and_typed_parameters_decode_read_only() {
    let package_dir = Path::new("E:/XB/gvs_mod/002chara/001gundam_001gundam_001");
    let manifest = package::load_manifest(package_dir).unwrap();
    let mut errors = Vec::new();
    let mut texture_count = 0;
    for member in manifest.files.iter().filter(|member| member.path.ends_with(".nutexb")) {
        let path = package_dir.join(&member.path);
        let digest = sha256_file(&path).unwrap();
        match app_lib::nutexb_lib::nutexb_to_rgba_from_path(path.to_str().unwrap(), Some(64)) {
            Ok((width, height, pixels)) => { assert_eq!(pixels.len(), width as usize * height as usize * 4); texture_count += 1; },
            Err(error) => errors.push(format!("texture {}: {error}", member.path)),
        }
        assert_eq!(sha256_file(&path).unwrap(), digest);
    }
    let tables = tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_param_tables(string(package_dir))).unwrap();
    for table in &tables {
        let bytes = std::fs::read(&table.path).unwrap();
        if table.kind == "effect_project" {
            assert!(app_lib::format::effect_project::parse_effect_project(&bytes).is_err(), "the strict OB parser must retain its own descriptor contract");
        }
        if let Err(error) = tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_read_typed_param(string(package_dir), table.path.clone(), table.kind.clone())) {
            errors.push(format!("param {} ({}): {error}", table.member, table.kind));
        }
    }
    println!("actual canonical package: {texture_count} textures decoded, {} typed parameter tables", tables.len());
    assert!(errors.is_empty(), "actual downstream decode errors:\n{}", errors.join("\n\n"));
}

#[test]
fn actual_user_canonical_all_param_types_roundtrip_and_edit_with_native_gvs_descriptors() {
    let package_dir = Path::new("E:/XB/gvs_mod/002chara/001gundam_001gundam_001");
    let tables = tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_param_tables(string(package_dir))).unwrap();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let scratch = tempfile::Builder::new().prefix("actual-param-").tempdir_in(repository.join("tmp/gvs-unit-model-editor")).unwrap();
    for (index, table) in tables.iter().enumerate() {
        let original = std::fs::read(&table.path).unwrap();
        let source_digest = sha256_file(Path::new(&table.path)).unwrap();
        let root = scratch.path().join(index.to_string());
        let source = root.join("7C45E54C.bin");
        ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(original.clone())).write_path(&source).unwrap();
        let selected = root.join("package");
        package::extract_package(&source, &selected, false).unwrap();
        let manifest = package::load_manifest(&selected).unwrap();
        let target = selected.join(&manifest.files[0].path);
        let mut document = tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_read_typed_param(string(&selected), string(&target), table.kind.clone())).unwrap();
        let specs = document["fieldSpecs"].clone();
        tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_write_typed_param(string(&selected), string(&target), table.kind.clone(), document.clone())).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), original, "{} unchanged roundtrip", table.kind);
        let changed_key = document["entries"].get(0).and_then(Value::as_object).and_then(|entry| entry.iter().find(|(key, value)| key.as_str() != "entryId" && !key.starts_with("_gvs") && value.as_u64().is_some_and(|number| number < u32::MAX as u64)).map(|(key, _)| key.clone()));
        if let Some(key) = changed_key {
            let old = document["entries"][0][&key].as_u64().unwrap();
            document["entries"][0][&key] = Value::from(old + 1);
            let saved = tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_write_typed_param(string(&selected), string(&target), table.kind.clone(), document)).unwrap();
            assert_eq!(saved["entries"][0][&key], Value::from(old + 1));
            assert_eq!(saved["fieldSpecs"], specs);
            let encoded = std::fs::read(&target).unwrap();
            let binary = app_lib::format::param_bin_format::read_param_binary(&original).unwrap();
            let pool = match table.kind.as_str() {
                "effect_project" => app_lib::format::effect_project::EFFECT_PROJECT_COMMAND_POOL,
                _ => &[],
            };
            if let Some((hash, _, _)) = pool.iter().find(|(_, _, name)| *name == key) {
                let spec = binary.field_specs.iter().find(|spec| spec.hash == *hash).unwrap();
                let start = 0x20 + binary.field_specs.len() * 16 + binary.entry_ids.len() * 4 + spec.entry_offset as usize;
                assert_eq!(encoded.len(), original.len());
                for byte in 0..original.len() { if !(start..start + 4).contains(&byte) { assert_eq!(encoded[byte], original[byte], "GVS effect_project byte {byte:#X} outside edited field changed"); } }
            }
        }
        assert_eq!(sha256_file(Path::new(&table.path)).unwrap(), source_digest);
    }
}

#[test]
fn actual_user_canonical_gvs_param_row_provenance_preserves_padding_on_id_rename_and_clone() {
    use app_lib::format::param_bin_format::{ParamBinaryFile, ParamBinaryHeader, ParamFieldSpec};
    let directory = tempfile::tempdir().unwrap();
    let field = app_lib::format::characterparam::CHARACTERPARAM_COMMAND_POOL[0];
    let mut raw = vec![0xA5u8; 12];
    raw[..4].copy_from_slice(&7u32.to_le_bytes());
    let bytes = app_lib::format::param_bin_format::build_param_binary(&ParamBinaryFile {
        header: ParamBinaryHeader { magic: 0xCDABB8A9, unk_04: 0, file_size: 0, unk_0c: 0, entry_count: 1, commands_count: 1, entry_size: 12, unk_1c: 0 },
        field_specs: vec![ParamFieldSpec { hash: field.0, entry_offset: 0, flags: 0, kind: 1 }],
        entry_ids: vec![1], entries_raw: vec![raw.clone()], trailing_data: vec![0x5A, 0x5B],
    }).unwrap();
    let source = directory.path().join("7C45E54C.bin");
    ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(bytes)).write_path(&source).unwrap();
    let package_dir = directory.path().join("package");
    package::extract_package(&source, &package_dir, false).unwrap();
    let manifest = package::load_manifest(&package_dir).unwrap();
    let path = package_dir.join(&manifest.files[0].path);
    let mut document = tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_read_typed_param(string(&package_dir), string(&path), "characterparam".into())).unwrap();
    assert_eq!(document["entries"][0]["_gvsSourceRow"], Value::from(0));
    document["entries"][0]["entryId"] = Value::from(33);
    let mut cloned = document["entries"][0].clone(); cloned["entryId"] = Value::from(44);
    document["entries"].as_array_mut().unwrap().push(cloned);
    tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_write_typed_param(string(&package_dir), string(&path), "characterparam".into(), document)).unwrap();
    let binary = app_lib::format::param_bin_format::read_param_binary(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(binary.entry_ids, vec![33, 44]);
    assert_eq!(binary.entries_raw, vec![raw.clone(), raw]);
    assert_eq!(binary.trailing_data, vec![0x5A, 0x5B]);
}

#[test]
fn actual_user_canonical_all_motion_clips_are_checked_without_loading_a_pose_on_open() {
    let package_dir = Path::new("E:/XB/gvs_mod/002chara/001gundam_001gundam_001");
    let manifest = package::load_manifest(package_dir).unwrap();
    let clips: Vec<_> = manifest.files.iter().filter(|member| member.path.ends_with(".nuanmb")).collect();
    let first = package_dir.join(&clips[0].path);
    app_lib::smoke_decode_and_sample_nuanmb(&first, 0.0).expect("first currently auto-selected clip should decode");
    let mut supported = 0;
    let mut stock_unsupported = Vec::new();
    for clip in &clips {
        let path = package_dir.join(&clip.path);
        let digest = sha256_file(&path).unwrap();
        match app_lib::smoke_decode_and_sample_nuanmb(&path, 0.0) {
            Ok(_) => supported += 1,
            Err(error) if error.contains("Unexpected value for enum: 3") => stock_unsupported.push(clip.path.clone()),
            Err(error) => panic!("unclassified motion failure {}: {error}", clip.path),
        }
        assert_eq!(sha256_file(&path).unwrap(), digest);
    }
    println!("actual motion inventory: {} clips, {supported} decoded and sampled, unsupported stock {:?}", clips.len(), stock_unsupported);
    assert_eq!(supported + stock_unsupported.len(), clips.len());
    assert!(stock_unsupported.len() <= 1);
}

#[test]
fn actual_user_canonical_empty_effect_project_native_row_and_one_field_edit_preserve_other_bytes() {
    let actual = Path::new("E:/XB/gvs_mod/002chara/001gundam_001gundam_001/effect_project_001gundam_001gundam_001.bin");
    let original = std::fs::read(actual).unwrap();
    let original_digest = sha256_file(actual).unwrap();
    assert!(app_lib::format::effect_project::parse_effect_project(&original).is_err());
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let scratch = tempfile::Builder::new().prefix("actual-effect-param-").tempdir_in(repository.join("tmp/gvs-unit-model-editor")).unwrap();
    let source = scratch.path().join("7C45E54C.bin");
    ArchiveDraft::single(ArchiveHeader::default(), 0, DataSource::bytes(original.clone())).write_path(&source).unwrap();
    let package_dir = scratch.path().join("package");
    package::extract_package(&source, &package_dir, false).unwrap();
    let manifest = package::load_manifest(&package_dir).unwrap();
    let path = package_dir.join(&manifest.files[0].path);
    let read = || tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_read_typed_param(string(&package_dir), string(&path), "effect_project".into()));
    let write = |document| tauri::async_runtime::block_on(app_lib::gvs::tables::gvs_write_typed_param(string(&package_dir), string(&path), "effect_project".into(), document));
    let mut document = read().unwrap();
    assert!(document["entries"].as_array().unwrap().is_empty());
    assert!(document["gvsEntryTemplate"].is_object(), "empty GVS tables require their native descriptor-derived template");
    assert_eq!(document["gvsEntryTemplate"].as_object().unwrap().len(), document["fieldSpecs"].as_array().unwrap().len() + 2);
    assert_eq!(document["gvsEntryTemplate"]["_gvsSourceRow"], Value::Null);
    write(document.clone()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let binary = app_lib::format::param_bin_format::read_param_binary(&original).unwrap();
    let mut row = document["gvsEntryTemplate"].as_object().unwrap().clone();
    row.insert("entryId".into(), Value::from(1));
    for spec in &binary.field_specs {
        assert_eq!(spec.kind, 1);
        let name = app_lib::format::effect_project::EFFECT_PROJECT_COMMAND_POOL.iter().find(|(hash, _, _)| *hash == spec.hash).map(|(_, _, name)| (*name).to_string()).unwrap_or_else(|| format!("field_0x{:08X}", spec.hash));
        row.insert(name, Value::from(0));
    }
    document["entries"] = Value::Array(vec![Value::Object(row)]);
    let mut document = write(document).unwrap();
    let before = std::fs::read(&path).unwrap();
    let spec = &binary.field_specs[0];
    let key = app_lib::format::effect_project::EFFECT_PROJECT_COMMAND_POOL.iter().find(|(hash, _, _)| *hash == spec.hash).unwrap().2;
    document["entries"][0][key] = Value::from(12345);
    let saved = write(document.clone()).unwrap();
    assert_eq!(saved["entries"][0][key], Value::from(12345));
    assert_eq!(saved["fieldSpecs"], document["fieldSpecs"]);
    let after = std::fs::read(&path).unwrap();
    let at = 0x20 + binary.field_specs.len() * 16 + 4 + spec.entry_offset as usize;
    assert_eq!(after.len(), before.len());
    for index in 0..after.len() { if !(at..at + 4).contains(&index) { assert_eq!(after[index], before[index], "unrelated effect_project byte {index:#X}"); } }
    for variant in 0..3 {
        let mut bad = saved.clone();
        match variant { 0 => bad["fieldSpecs"][0]["kind"] = Value::from(5), 1 => bad["entries"][0]["_gvsSourceRow"] = Value::from(999), _ => bad["entries"][0][key] = Value::from(-1), }
        assert!(write(bad).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), after);
    }
    std::fs::write(&path, []).unwrap();
    assert!(read().is_err());
    assert!(write(saved).is_err());
    assert!(std::fs::read(path).unwrap().is_empty());
    assert_eq!(sha256_file(actual).unwrap(), original_digest);
}
