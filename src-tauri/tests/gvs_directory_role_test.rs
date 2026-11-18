// Author kjjkjjzyayufqza. Product EXVS Mod Project.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// GVS support derives from this project's VS2 research. PolyForm Shield 1.0.0.
// Coding agents: read AGENTS.md before editing. Preserve this notice.

use app_lib::gvs::unit_model_modding::gvs_unit_model_inventory;
use exvs_gvs::nutexb::Nutexb;
use exvs_gvs::package::{self, GvsNode};
use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};
use exvs_ps4_common::digest::sha256_file;
use exvs_ps4_common::texture::PixelLayout;
use ssbh_data::prelude::{MatlData, MeshData, ModlData, SkelData};
use std::path::{Path, PathBuf};

#[test]
fn repeated_native_icon_roots_retain_icon_inventory_role() {
    let temporary = tempfile::tempdir().unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..Default::default() });
    for (position, name) in ["rifle", "bazooka", "body"].into_iter().enumerate() {
        let root = draft.add_folder(&[], NodeFields { name_hash: position as u32 + 0xABC0, ..Default::default() }).unwrap();
        let nested = draft.add_folder(&[root], NodeFields::default()).unwrap();
        let bytes = Nutexb::new_from_rgba(name, 1, 1, &[255; 4], PixelLayout::Rgba8, false).unwrap();
        draft.add_file(&[root, nested], 0x0B, NodeFields::default(), DataSource::bytes(bytes)).unwrap();
    }
    let original_tree = draft.root.clone();
    let source = temporary.path().join("1234ABCD.bin");
    draft.write_path(&source).unwrap();
    let source_digest = sha256_file(&source).unwrap();
    let directory = temporary.path().join("package");
    package::extract_package(&source, &directory, false).unwrap();
    let mut manifest = package::load_manifest(&directory).unwrap();
    let GvsNode::Folder { children, .. } = &mut manifest.root else { panic!("archive root") };
    let roles = ["weapon_icon", "weapon_icon_2", "weapon_icon_body"];
    for (child, role) in children.iter_mut().zip(roles) {
        let GvsNode::Folder { name, .. } = child else { panic!("native role folder") };
        *name = role.to_owned();
    }
    for (member, role) in manifest.files.iter_mut().zip(roles) {
        let tail = member.path.split_once('/').unwrap().1;
        let next = format!("{role}/{tail}");
        let destination = directory.join(&next);
        std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
        std::fs::rename(directory.join(&member.path), destination).unwrap();
        member.path = next;
    }
    package::save_manifest(&directory, &manifest).unwrap();
    assert_eq!(manifest.root.to_tree(), original_tree);
    let inventory = tauri::async_runtime::block_on(gvs_unit_model_inventory(directory.to_string_lossy().into_owned())).unwrap();
    let textures = inventory["textures"].as_array().unwrap();
    assert_eq!(textures.len(), 3);
    assert_eq!(textures[0]["role"], "weapon_icon");
    assert_eq!(textures[1]["role"], "weapon_icon", "the second native icon root must not become model textures");
    assert_eq!(textures[2]["role"], "textures", "an unrelated folder prefix must remain model textures");
    assert_eq!(sha256_file(&source).unwrap(), source_digest);
}

fn preview_texture_fixture(reference: &str, textures: &[(&str, &str, u8)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let temporary = tempfile::tempdir().unwrap();
    let donor = temporary.path().join("donor");
    std::fs::create_dir(&donor).unwrap();
    MeshData { major_version: 1, minor_version: 8, objects: vec![], is_vs2: true }
        .write_to_file(donor.join("body.numshb")).unwrap();
    SkelData { major_version: 1, minor_version: 0, bones: vec![] }
        .write_to_file(donor.join("body.nusktb")).unwrap();
    for profile in ["maya", "nust"] {
        let material: MatlData = serde_json::from_value(serde_json::json!({
            "major_version":1,"minor_version":6,"entries":[{
                "material_label":"body","shader_label":"vsngChara","blend_states":[],"floats":[],"booleans":[],"vectors":[],
                "rasterizer_states":[],"samplers":[],"textures":[{"param_id":"Texture0","data":reference}],"uv_transforms":[]
            }]
        })).unwrap();
        material.write_to_file(donor.join(format!("body__{profile}__.numatb"))).unwrap();
    }
    ModlData {
        major_version: 1, minor_version: 7, model_name: "body.numdlb".into(), skeleton_file_name: "body.nusktb".into(),
        material_file_names: vec!["body__maya__.numatb".into(), "body__nust__.numatb".into()], animation_file_name: None,
        mesh_file_name: "body.numshb".into(), entries: vec![],
    }.write_to_file(donor.join("body.numdlb")).unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..Default::default() });
    let models = draft.add_folder(&[], NodeFields::default()).unwrap();
    let model = draft.add_folder(&[models], NodeFields::default()).unwrap();
    for (type_id, name) in [(0x0C, "body.nusktb"), (0x0E, "body.numshb"), (0x0D, "body__maya__.numatb"), (0x0D, "body__nust__.numatb"), (0x0F, "body.numdlb")] {
        draft.add_file(&[models, model], type_id, NodeFields::default(), DataSource::File(donor.join(name))).unwrap();
    }
    let images = draft.add_folder(&[], NodeFields::default()).unwrap();
    for (name, _, color) in textures {
        let bytes = Nutexb::new_from_rgba(name, 1, 1, &[*color, 0, 0, 255], PixelLayout::Rgba8, false).unwrap();
        draft.add_file(&[images], 0x0B, NodeFields::default(), DataSource::bytes(bytes)).unwrap();
    }
    let source = temporary.path().join("12345678.bin");
    draft.write_path(&source).unwrap();
    let directory = temporary.path().join("package");
    package::extract_package(&source, &directory, false).unwrap();
    let mut manifest = package::load_manifest(&directory).unwrap();
    for (member, (_, alias, _)) in manifest.files.iter_mut().filter(|member| member.type_id == 0x0B).zip(textures) {
        let target = directory.join(alias);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::rename(directory.join(&member.path), target).unwrap();
        member.path = alias.to_string();
    }
    package::save_manifest(&directory, &manifest).unwrap();
    let model = directory.join(&manifest.files.iter().find(|member| member.path.ends_with(".numdlb")).unwrap().path);
    (temporary, directory, model)
}

fn gvs_preview(directory: &Path, model: &Path) -> Result<app_lib::ssbh_preview::SsbhModelPreviewBundle, String> {
    tauri::async_runtime::block_on(app_lib::gvs::model_preview::gvs_load_model_preview(
        directory.to_string_lossy().into_owned(), model.to_string_lossy().into_owned()))
}

#[test]
fn preview_resolves_manifest_internal_names_for_every_material_profile() {
    let (_temporary, directory, model) = preview_texture_fixture("../../textures/paint", &[
        ("paint", "textures/body/0/presentation-alias.NUTEXB", 1),
        ("unused", "textures/body/0/unused_a.nutexb", 2),
        ("unused", "textures/body/0/unused_b.nutexb", 3),
    ]);
    let bundle = gvs_preview(&directory, &model).unwrap();
    let expected = directory.join("textures/body/0/presentation-alias.NUTEXB").canonicalize().unwrap();
    assert_eq!(bundle.resolved_nutexb_paths.len(), 1);
    assert_eq!(Path::new(&bundle.resolved_nutexb_paths[0]).canonicalize().unwrap(), expected);
    assert!(bundle.warnings.is_empty(), "unused ambiguous names must not block unrelated references: {:?}", bundle.warnings);
    let profiles = &bundle.matl_profile_catalog.unwrap().profiles;
    assert_eq!(profiles.len(), 2);
    for profile in profiles {
        assert_eq!(profile.resolved_nutexb_paths.len(), 1);
        assert_eq!(Path::new(&profile.resolved_nutexb_paths[0]).canonicalize().unwrap(), expected);
        assert!(profile.texture_resolve.iter().all(|reference| reference.nutexb_path.is_some()));
    }
}

#[test]
fn preview_rejects_only_referenced_texture_name_ambiguity() {
    let (_temporary, directory, model) = preview_texture_fixture("../../textures/paint", &[
        ("paint", "textures/body/0/first.nutexb", 1),
        ("paint", "textures/body/1/second.nutexb", 2),
    ]);
    let error = gvs_preview(&directory, &model).unwrap_err();
    assert!(error.contains("Ambiguous GVS texture reference"), "{error}");
}

#[test]
fn preview_keeps_equivalent_texture_aliases_and_prefers_exact_manifest_paths() {
    for (reference, second_color) in [("../../textures/paint", 1), ("../../textures/body/1/second.nutexb", 2)] {
        let (_temporary, directory, model) = preview_texture_fixture(reference, &[
            ("paint", "textures/body/0/first.nutexb", 1),
            ("paint", "textures/body/1/second.nutexb", second_color),
        ]);
        let bundle = gvs_preview(&directory, &model).unwrap();
        assert_eq!(bundle.resolved_nutexb_paths.len(), 1);
        if second_color == 2 { assert!(bundle.resolved_nutexb_paths[0].ends_with("second.nutexb")); }
    }
}

#[test]
fn preview_manifest_resolver_never_falls_back_to_untracked_disk_textures() {
    let (_temporary, directory, model) = preview_texture_fixture("../../textures/foreign", &[
        ("paint", "textures/body/0/paint.nutexb", 1),
    ]);
    let untracked = directory.join("textures/foreign.nutexb");
    std::fs::write(&untracked, Nutexb::new_from_rgba("foreign", 1, 1, &[255; 4], PixelLayout::Rgba8, false).unwrap()).unwrap();
    let bundle = gvs_preview(&directory, &model).unwrap();
    assert!(bundle.resolved_nutexb_paths.is_empty());
    assert!(bundle.texture_resolve.iter().all(|reference| reference.nutexb_path.is_none()));
    assert!(bundle.matl_profile_catalog.unwrap().profiles.iter().all(|profile| profile.resolved_nutexb_paths.is_empty()));
    assert!(bundle.warnings.iter().any(|warning| warning.contains("foreign")));
    let default = app_lib::ssbh_preview::load_model_preview_bundle(&model.to_string_lossy()).unwrap();
    assert_eq!(default.resolved_nutexb_paths.len(), 1, "the default disk/EXVS2 loader retains its existing lookup behavior");
    assert_eq!(Path::new(&default.resolved_nutexb_paths[0]).canonicalize().unwrap(), untracked.canonicalize().unwrap());
}
