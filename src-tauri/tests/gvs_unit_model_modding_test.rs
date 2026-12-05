//! GVS native transaction regression tests, EXVS Mod Project by kjjkjjzyayufqza.

use app_lib::gvs::unit_model_modding::*;
use exvs_gvs::{nutexb::Nutexb, package};
use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};
use exvs_ps4_common::digest::sha256_file;
use exvs_ps4_common::texture::PixelLayout;
use serde_json::{json, Value};
use ssbh_data::prelude::*;
use std::path::{Path, PathBuf};

#[path = "gvs_unit_model_extreme_native.rs"]
mod extreme_native;

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader {
        kind: 10,
        ..Default::default()
    });
    let texture =
        Nutexb::new_from_rgba("fixture", 2, 2, &[255; 16], PixelLayout::Rgba8, false).unwrap();
    draft
        .add_file(&[], 0x0b, NodeFields::default(), DataSource::bytes(texture))
        .unwrap();
    draft
        .add_file(
            &[],
            0,
            NodeFields::default(),
            DataSource::bytes(b"opaque-stock-unchanged".to_vec()),
        )
        .unwrap();
    let archive = root.path().join("7C45E54C.bin");
    draft.write_path(&archive).unwrap();
    let package = root.path().join("package");
    package::extract_package(&archive, &package, false).unwrap();
    let source = root.path().join("new.nutexb");
    std::fs::write(
        &source,
        Nutexb::new_from_rgba("new", 2, 2, &[127; 16], PixelLayout::Rgba8, false).unwrap(),
    )
    .unwrap();
    (root, package, source)
}

fn snapshot(package: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, path: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_dir() {
                walk(root, &entry.path(), out);
            } else {
                out.push((
                    text(entry.path().strip_prefix(root).unwrap()),
                    std::fs::read(entry.path()).unwrap(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(package, package, &mut out);
    out.push((
        "sidecar".into(),
        std::fs::read(package::structure_sidecar(package)).unwrap(),
    ));
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    tauri::async_runtime::block_on(future)
}

fn prepared(root: &Path) -> PathBuf {
    let source = root.join("prepared");
    std::fs::create_dir(&source).unwrap();
    let skeleton = SkelData {
        major_version: 1,
        minor_version: 0,
        bones: vec![ssbh_data::skel_data::BoneData {
            name: "ROOT".into(),
            transform: glam::Mat4::IDENTITY,
            parent_index: None,
            billboard_type: ssbh_data::skel_data::BillboardType::Disabled,
        }],
    };
    skeleton.write_to_file(source.join("donor.nusktb")).unwrap();
    let mesh = MeshData {
        major_version: 1,
        minor_version: 8,
        is_vs2: true,
        objects: vec![ssbh_data::mesh_data::MeshObjectData {
            name: "Triangle".into(),
            subindex: 4,
            positions: vec![ssbh_data::mesh_data::AttributeData {
                name: "Position0".into(),
                data: ssbh_data::mesh_data::VectorData::Vector3(vec![
                    glam::Vec3::ZERO,
                    glam::Vec3::X,
                    glam::Vec3::Y,
                ]),
            }],
            vertex_indices: vec![0, 1, 2],
            parent_bone_name: "ROOT".into(),
            ..Default::default()
        }],
    };
    let mut native = mesh
        .to_mesh_with_profile(ssbh_data::mesh_data::MeshWriteProfile::LegacyCompatible)
        .unwrap();
    if let ssbh_lib::formats::mesh::Mesh::V8(inner) = &mut native {
        inner.objects.elements[0].subindex = 4;
    }
    native.write_to_file(source.join("donor.numshb")).unwrap();
    for (profile, shader) in [("maya", ""), ("nust", "vsngChara")] {
        let material:MatlData=serde_json::from_value(json!({"major_version":1,"minor_version":6,"entries":[{"material_label":"mat","shader_label":shader,"blend_states":[],"floats":[],"booleans":[],"vectors":[],"rasterizer_states":[],"samplers":[],"textures":[],"uv_transforms":[]}]})).unwrap();
        material
            .write_to_file(source.join(format!("donor__{profile}__.numatb")))
            .unwrap();
    }
    ModlData {
        major_version: 1,
        minor_version: 7,
        model_name: "donor".into(),
        skeleton_file_name: "donor.nusktb".into(),
        mesh_file_name: "donor.numshb".into(),
        material_file_names: vec!["donor__maya__.numatb".into(), "donor__nust__.numatb".into()],
        animation_file_name: None,
        entries: vec![ssbh_data::modl_data::ModlEntryData {
            mesh_object_name: "Triangle".into(),
            mesh_object_subindex: 4,
            material_label: "mat".into(),
        }],
    }
    .write_to_file(source.join("donor.numdlb"))
    .unwrap();
    let mut joint = b"JNTT".to_vec();
    for value in [1u32, 1, 0, 0, 0] {
        joint.extend(value.to_le_bytes());
    }
    std::fs::write(source.join("donor.jnttbl"), joint).unwrap();
    source
}

fn model_fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let source = prepared(root.path());
    model_fixture_from(root, source)
}
fn model_fixture_from(
    root: tempfile::TempDir,
    source: PathBuf,
) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let mut draft = ArchiveDraft::empty(ArchiveHeader {
        kind: 10,
        ..Default::default()
    });
    let models = draft.add_folder(&[], NodeFields::default()).unwrap();
    let group = draft.add_folder(&[models], NodeFields::default()).unwrap();
    for (kind, extension, name) in [
        (0x10, "nusktb", "donor.nusktb"),
        (0x21, "numatb", "donor__maya__.numatb"),
        (0x21, "numatb", "donor__nust__.numatb"),
        (0x30, "numshb", "donor.numshb"),
        (0x40, "numdlb", "donor.numdlb"),
        (0x50, "jnttbl", "donor.jnttbl"),
    ] {
        let profile_link = if name.contains("maya") { 11 } else { 22 };
        if kind == 0x21 {
            draft
                .add_folder(
                    &[models, group],
                    NodeFields {
                        kind: 0x20,
                        link: profile_link,
                        reserved_a: profile_link + 100,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        draft
            .add_file(
                &[models, group],
                exvs_gvs::kinds::type_for_extension(extension),
                NodeFields {
                    kind,
                    link: if kind == 0x21 { profile_link } else { 0 },
                    ..Default::default()
                },
                DataSource::File(source.join(name)),
            )
            .unwrap();
    }
    draft
        .add_folder(
            &[models, group],
            NodeFields {
                kind: 0x99,
                reserved_a: 0xabcd,
                link: 0x1234,
                ..Default::default()
            },
        )
        .unwrap();
    draft
        .add_file(
            &[],
            0,
            NodeFields::default(),
            DataSource::bytes(b"opaque-model-stock".to_vec()),
        )
        .unwrap();
    let archive = root.path().join("7C45E54C.bin");
    draft.write_path(&archive).unwrap();
    let package = root.path().join("model-package");
    package::extract_package(&archive, &package, false).unwrap();
    (root, package, source)
}

#[test]
fn full_replace_preserves_distinct_native_profile_fields_and_unknown_children() {
    let (_root, package, source) = model_fixture();
    let before = package::load_manifest(&package).unwrap();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let target = inventory["models"][0]["modelPath"].as_str().unwrap();
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":target,"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let after = package::load_manifest(&package).unwrap();
    assert_eq!(before.root, after.root);
}

#[test]
fn joint_bindings_follow_proven_bone_names_after_multi_bone_reorder() {
    let root = tempfile::tempdir().unwrap();
    let source = prepared(root.path());
    let mut skeleton = SkelData::from_file(source.join("donor.nusktb")).unwrap();
    let mut arm = skeleton.bones[0].clone();
    arm.name = "ARM".into();
    arm.parent_index = Some(0);
    skeleton.bones.push(arm);
    skeleton.write_to_file(source.join("donor.nusktb")).unwrap();
    let mut joint = b"JNTT".to_vec();
    for value in [1u32, 2, 7, 0x1111, 0, 0x2222, 1] {
        joint.extend(value.to_le_bytes());
    }
    std::fs::write(source.join("donor.jnttbl"), joint).unwrap();
    let (_root, package, source) = model_fixture_from(root, source);
    skeleton.bones.swap(0, 1);
    skeleton.bones[0].parent_index = Some(1);
    skeleton.bones[1].parent_index = None;
    skeleton.write_to_file(source.join("donor.nusktb")).unwrap();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let target = inventory["models"][0]["modelPath"].as_str().unwrap();
    let result = apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":target,"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let bytes =
        std::fs::read(package.join(result["models"][0]["jnttblPath"].as_str().unwrap())).unwrap();
    let rows: Vec<_> = bytes[16..]
        .chunks_exact(8)
        .map(|chunk| {
            (
                u32::from_le_bytes(chunk[..4].try_into().unwrap()),
                u32::from_le_bytes(chunk[4..].try_into().unwrap()),
            )
        })
        .collect();
    assert_eq!(rows, vec![(0x1111, 1), (0x2222, 0)]);
}

#[test]
fn custom_bone_joint_ids_survive_a_second_replace() {
    let (_root, package, source) = model_fixture();
    let mut skeleton = SkelData::from_file(source.join("donor.nusktb")).unwrap();
    let mut nozzle = skeleton.bones[0].clone();
    nozzle.name = "CUSTOM_NOZZLE".into();
    nozzle.parent_index = Some(0);
    skeleton.bones.push(nozzle);
    skeleton.write_to_file(source.join("donor.nusktb")).unwrap();
    let mut joint = b"JNTT".to_vec();
    for value in [1u32, 2, 0, 0, 0, 0x9999, 1] {
        joint.extend(value.to_le_bytes());
    }
    std::fs::write(source.join("donor.jnttbl"), joint).unwrap();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let target = inventory["models"][0]["modelPath"].as_str().unwrap().to_owned();
    let request = json!({"kind":"modelReplace","targetModelPath":target,"sourceDir":text(&source),"scope":"modelFolder"});
    let generated = crc32fast::hash(b"CUSTOM_NOZZLE");
    let mut expected = vec![(0, 0), (generated, 1)];
    expected.sort();
    // The second replace reads the first one's generated id back from the target table.
    for _ in 0..2 {
        let result = apply(&package, request.clone());
        let bytes =
            std::fs::read(package.join(result["models"][0]["jnttblPath"].as_str().unwrap())).unwrap();
        let rows: Vec<_> = bytes[16..]
            .chunks_exact(8)
            .map(|chunk| {
                (
                    u32::from_le_bytes(chunk[..4].try_into().unwrap()),
                    u32::from_le_bytes(chunk[4..].try_into().unwrap()),
                )
            })
            .collect();
        assert_eq!(rows, expected);
    }
}

#[test]
fn texture_same_payload_in_another_role_registers_the_requested_icon() {
    let (_root, package, source) = fixture();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"textures"}]}),
    );
    let result = apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"weapon_icon"}]}),
    );
    assert_eq!(
        result["textures"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["role"] == "weapon_icon")
            .count(),
        1
    );
}

#[test]
fn register_untracked_texture_at_its_final_path_preserves_bytes_even_when_internal_name_is_shared()
{
    let (_root, package, source) = fixture();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"textures"}]}),
    );
    let orphan = package.join("textures/orphan.nutexb");
    std::fs::copy(&source, &orphan).unwrap();
    let before = std::fs::read(&orphan).unwrap();
    let result = apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&orphan),"folder":"textures"}]}),
    );
    assert_eq!(result["textures"].as_array().unwrap().len(), 3);
    assert!(result["untrackedTexturePaths"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(std::fs::read(&orphan).unwrap(), before);
    assert!(result["changedPaths"].as_array().unwrap().is_empty());
}

#[test]
fn model_add_blocks_unproven_nonzero_native_group_identity_without_touching_stock() {
    let (_root, package, source) = model_fixture();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let mut manifest = package::load_manifest(&package).unwrap();
    let mut group = &mut manifest.root;
    for index in inventory["models"][0]["folderPath"].as_array().unwrap() {
        let package::GvsNode::Folder { children, .. } = group else {
            panic!("not a folder")
        };
        group = &mut children[index.as_u64().unwrap() as usize];
    }
    let package::GvsNode::Folder { fields, .. } = group else {
        panic!("not a group")
    };
    fields.name_hash = 0x12345678;
    package::save_manifest(&package, &manifest).unwrap();
    let before = snapshot(&package);
    let preview = run(gvs_unit_model_preview_modding(
        text(&package),
        json!({"kind":"modelAdd","sourceDir":text(&source),"modelName":"blocked_add"}),
    ))
    .unwrap();
    assert!(preview["blockers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item.as_str().unwrap().contains("identity rule")));
    assert_eq!(snapshot(&package), before);
    assert_eq!(
        run(gvs_unit_model_inventory(text(&package))).unwrap()["models"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn mesh_only_material_texture_change_updates_native_link_children_without_rewriting_textures() {
    let (root, package, source) = model_fixture();
    let mut edits = Vec::new();
    for (name, color) in [("A", 50), ("B", 100)] {
        let path = root.path().join(format!("{name}.nutexb"));
        std::fs::write(
            &path,
            Nutexb::new_from_rgba(name, 2, 2, &[color; 16], PixelLayout::Rgba8, false).unwrap(),
        )
        .unwrap();
        edits.push(json!({"kind":"add","source":text(&path),"folder":"textures"}));
    }
    apply(&package, json!({"kind":"textureBatch","edits":edits}));
    let update = |name: &str| {
        for profile in ["maya", "nust"] {
            let path = source.join(format!("donor__{profile}__.numatb"));
            let material = MatlData::from_file(&path).unwrap();
            let mut value = serde_json::to_value(material).unwrap();
            value["entries"][0]["textures"] = json!([{"param_id":"DiffuseMap","data":name}]);
            let material: MatlData = serde_json::from_value(value).unwrap();
            material.write_to_file(path).unwrap();
        }
    };
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let target = inventory["models"][0]["modelPath"].as_str().unwrap();
    update("A");
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":target,"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let a = std::fs::read(package.join("textures/A.nutexb")).unwrap();
    let b = std::fs::read(package.join("textures/B.nutexb")).unwrap();
    update("B");
    let result = apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":target,"sourceDir":text(&source),"scope":"numshbOnly"}),
    );
    let manifest = package::load_manifest(&package).unwrap();
    let mut group = &manifest.root;
    for index in result["models"][0]["folderPath"].as_array().unwrap() {
        let package::GvsNode::Folder { children, .. } = group else {
            panic!("not a folder")
        };
        group = &children[index.as_u64().unwrap() as usize];
    }
    let package::GvsNode::Folder { children, .. } = group else {
        panic!("not a group")
    };
    for folder in children {
        if let package::GvsNode::Folder {
            fields, children, ..
        } = folder
        {
            if fields.kind == 0x20 {
                assert_eq!(children.len(), 1);
                let package::GvsNode::Item { file, .. } = children[0] else {
                    panic!("not a texture")
                };
                assert!(manifest.files[file as usize].path.ends_with("B.nutexb"));
            }
        }
    }
    assert_eq!(std::fs::read(package.join("textures/A.nutexb")).unwrap(), a);
    assert_eq!(std::fs::read(package.join("textures/B.nutexb")).unwrap(), b);
}

#[cfg(windows)]
#[test]
fn mid_commit_windows_io_failure_rolls_back_added_payload_and_manifest() {
    use std::os::windows::fs::OpenOptionsExt;
    let (root, package, source) = fixture();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"name":"zzzz.nutexb","folder":"textures"}]}),
    );
    let before = snapshot(&package);
    let image = root.path().join("changed.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]))
        .save(&image)
        .unwrap();
    let _locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(package.join("textures/zzzz.nutexb"))
        .unwrap();
    let request = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"aaaa.nutexb","folder":"textures"},{"kind":"replace","path":"textures/zzzz.nutexb","source":text(&image)}]});
    let preview = run(gvs_unit_model_preview_modding(
        text(&package),
        request.clone(),
    ))
    .unwrap();
    assert!(
        preview["blockers"].as_array().unwrap().is_empty(),
        "{preview}"
    );
    let error = run(gvs_unit_model_apply_modding(
        text(&package),
        request,
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap_err();
    assert!(!error.is_empty());
    assert_eq!(snapshot(&package), before);
    assert!(!package.join("textures/aaaa.nutexb").exists());
}

fn apply(package: &Path, request: Value) -> Value {
    let preview = run(gvs_unit_model_preview_modding(
        text(package),
        request.clone(),
    ))
    .unwrap();
    assert!(
        preview["blockers"].as_array().unwrap().is_empty(),
        "{preview}"
    );
    run(gvs_unit_model_apply_modding(
        text(package),
        request,
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap()
}

#[test]
fn model_add_replace_remove_normalizes_versions_and_preserves_target_dependencies() {
    let (_root, package, source) = model_fixture();
    let before = snapshot(&package);
    let result = apply(
        &package,
        json!({"kind":"modelAdd","sourceDir":text(&source),"modelName":"added"}),
    );
    assert_eq!(result["models"].as_array().unwrap().len(), 2);
    let added = result["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["name"] == "added")
        .unwrap();
    let added_path = added["modelPath"].as_str().unwrap().to_owned();
    for field in ["meshPath", "skeletonPath"] {
        assert!(package.join(added[field].as_str().unwrap()).is_file());
    }
    for path in added["materialPaths"].as_array().unwrap() {
        let material = MatlData::from_file(package.join(path.as_str().unwrap())).unwrap();
        assert_eq!((material.major_version, material.minor_version), (1, 5));
    }
    let skeleton_before =
        std::fs::read(package.join(added["skeletonPath"].as_str().unwrap())).unwrap();
    let joint_before = std::fs::read(package.join(added["jnttblPath"].as_str().unwrap())).unwrap();
    let preview=run(gvs_unit_model_preview_modding(text(&package),json!({"kind":"modelReplace","targetModelPath":added_path,"sourceDir":text(&source),"scope":"numshbOnly"}))).unwrap();
    assert_eq!(preview["numshbPreview"]["stats"]["sourceVertexCount"], 3);
    assert_eq!(preview["numshbPreview"]["stats"]["sourceTriangleCount"], 1);
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":added_path,"sourceDir":text(&source),"scope":"numshbOnly"}),
    );
    assert_eq!(
        std::fs::read(package.join(added["skeletonPath"].as_str().unwrap())).unwrap(),
        skeleton_before
    );
    assert_eq!(
        std::fs::read(package.join(added["jnttblPath"].as_str().unwrap())).unwrap(),
        joint_before
    );
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":added_path,"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    apply(
        &package,
        json!({"kind":"modelRemove","targetModelPath":added_path}),
    );
    let after = snapshot(&package);
    for (path, bytes) in before.iter().filter(|(path, _)| path != "sidecar") {
        assert_eq!(
            after
                .iter()
                .find(|(candidate, _)| candidate == path)
                .unwrap()
                .1,
            *bytes
        );
    }
}

#[test]
fn raw_tree_version_change_and_path_escape_never_write_live_package() {
    let (_root, package, source) = model_fixture();
    let before = snapshot(&package);
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let manifest = package::load_manifest(&package).unwrap();
    let mat_index = manifest
        .files
        .iter()
        .position(|file| file.path.ends_with(".numatb"))
        .unwrap();
    let mut changed = MatlData::from_file(source.join("donor__maya__.numatb")).unwrap();
    changed.entries[0].shader_label = "changed-source-profile".into();
    changed
        .write_to_file(source.join("donor__maya__.numatb"))
        .unwrap();
    let request = json!({"kind":"treeEdit","action":"replaceFile","fileIndex":mat_index,"source":text(&source.join("donor__maya__.numatb"))});
    let preview = run(gvs_unit_model_preview_modding(text(&package), request)).unwrap();
    assert!(!preview["blockers"].as_array().unwrap().is_empty());
    assert_eq!(snapshot(&package), before);
    assert!(inventory["models"].as_array().unwrap().len() == 1);
    let request = json!({"kind":"textureBatch","edits":[{"kind":"replace","path":"../outside.nutexb","source":text(&source.join("donor.numshb"))}]});
    let preview = run(gvs_unit_model_preview_modding(text(&package), request)).unwrap();
    assert!(!preview["blockers"].as_array().unwrap().is_empty());
    assert_eq!(snapshot(&package), before);
}

fn stage_dae(root: &Path, package: &Path, materials: &Path) -> PathBuf {
    let dae = root.join("triangle.dae");
    std::fs::write(&dae,r##"<COLLADA version="1.4.1"><asset><up_axis>Y_UP</up_axis></asset><library_geometries><geometry id="Triangle" name="Triangle"><mesh><source id="Triangle-positions"><float_array id="positions-array" count="9">0 0 0 1 0 0 0 1 0</float_array><technique_common><accessor source="#positions-array" count="3" stride="3"><param name="X" type="float"/><param name="Y" type="float"/><param name="Z" type="float"/></accessor></technique_common></source><source id="Triangle-uv"><float_array id="uv-array" count="6">0 0 1 0 0 1</float_array><technique_common><accessor source="#uv-array" count="3" stride="2"><param name="S" type="float"/><param name="T" type="float"/></accessor></technique_common></source><vertices id="Triangle-vertices"><input semantic="POSITION" source="#Triangle-positions"/></vertices><triangles count="1" material="mat"><input semantic="VERTEX" source="#Triangle-vertices" offset="0"/><input semantic="TEXCOORD" source="#Triangle-uv" offset="1" set="0"/><p>0 0 1 1 2 2</p></triangles></mesh></geometry></library_geometries><library_visual_scenes><visual_scene id="Scene"><node id="ROOT" name="ROOT" type="JOINT"><matrix>1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1</matrix><instance_geometry url="#Triangle"/></node></visual_scene></library_visual_scenes><scene><instance_visual_scene url="#Scene"/></scene></COLLADA>"##).unwrap();
    let output = root.join("dae-stage");
    let maya =
        serde_json::to_value(MatlData::from_file(materials.join("donor__maya__.numatb")).unwrap())
            .unwrap();
    let nust =
        serde_json::to_value(MatlData::from_file(materials.join("donor__nust__.numatb")).unwrap())
            .unwrap();
    let config=serde_json::from_value(json!({"loadToScene":false,"convertToSsbh":true,"generateHkt":false,"ssbhConfig":{"baseFilename":"dae_added","scaleFactor":1.0,"upAxis":"none","flipUv":false,"writeNumdlb":true,"writeNumshb":true,"writeNusktb":true,"writeNumatb":true,"writeJnttbl":true,"writeMayaProfile":true,"materialTemplate":null,"mayaFile":maya,"nustFile":nust,"numdlbEntries":[{"meshObjectName":"Triangle","meshObjectSubindex":0,"materialLabel":"mat"}]}})).unwrap();
    let options = UnitModelStaticMeshStageOptions {
        model_type: Default::default(),
        model_root: text(package),
        output_dir: text(&output),
        source_path: text(&dae),
        config,
        include_geometry_names: vec!["Triangle".into()],
        joint_mapping: None,
    };
    run(unit_model_stage_static_mesh(
        options,
        tauri::ipc::Channel::new(|_| Ok(())),
    ))
    .unwrap();
    output
}

#[test]
fn shared_dae_stage_then_gvs_normalize_preview_commit_is_complete() {
    let (root, package, materials) = model_fixture();
    let source = stage_dae(root.path(), &package, &materials);
    let result = apply(
        &package,
        json!({"kind":"modelAdd","sourceDir":text(&source),"modelName":"dae_added"}),
    );
    let model = result["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["name"] == "dae_added")
        .unwrap();
    let mesh = MeshData::from_file(package.join(model["meshPath"].as_str().unwrap())).unwrap();
    assert_eq!((mesh.major_version, mesh.minor_version), (1, 8));
    assert_eq!(mesh.objects[0].vertex_indices.len(), 3);
    assert!(package
        .join(model["jnttblPath"].as_str().unwrap())
        .is_file());
    assert!(exvs_gvs::model_validation::validate_unit_model(&package).valid);
}

#[test]
fn shared_dds_format_names_and_reencode_color_space_match_ui_choices() {
    let (root, package, _source) = fixture();
    let image = root.path().join("format.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([40, 80, 120, 255]))
        .save(&image)
        .unwrap();
    let result = apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"format.nutexb","folder":"textures","format":"Rgba8Unorm"}]}),
    );
    let path = result["selectedTexturePath"].as_str().unwrap().to_owned();
    for (format, expected) in [
        ("Rgba8UnormSrgb", 0x405),
        ("BC4RUnorm", 0x180),
        ("BC5RgUnorm", 0x280),
        ("BC6hRgbUfloat", 0x4d7),
        ("BC7RgbaUnormSrgb", 0x4e5),
        ("Rgba8Unorm", 0x400),
    ] {
        let result = apply(
            &package,
            json!({"kind":"textureBatch","edits":[{"kind":"reencode","path":path,"format":format}]}),
        );
        let texture = result["textures"]
            .as_array()
            .unwrap()
            .iter()
            .find(|texture| texture["path"] == path)
            .unwrap();
        assert_eq!(texture["formatId"], expected, "{format}");
        assert_eq!(texture["version"], json!([1, 2]));
    }
}

#[test]
#[ignore = "explicit read-only real package acceptance; writes only repository tmp"]
fn real_package_model_texture_icon_dae_and_verified_repack() {
    let source = PathBuf::from(
        std::env::var("GVS_MODDING_REAL_PACKAGE").expect("Set GVS_MODDING_REAL_PACKAGE"),
    );
    let before = snapshot(&source);
    let manifest = package::load_manifest(&source).unwrap();
    let archive = PathBuf::from(manifest.source_path.clone().unwrap());
    let archive_before = sha256_file(&archive).unwrap();
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap();
    let base = repository.join("tmp/gvs-unit-model-editor/modding-v2");
    std::fs::create_dir_all(&base).unwrap();
    let sandbox = base.join(format!("real-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&sandbox).unwrap();
    assert!(sandbox
        .canonicalize()
        .unwrap()
        .starts_with(repository.join("tmp").canonicalize().unwrap()));
    let copied = sandbox.join(source.file_name().unwrap());
    std::fs::create_dir(&copied).unwrap();
    for (path, bytes) in &before {
        if path == "sidecar" {
            continue;
        }
        let target = copied.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes).unwrap();
    }
    std::fs::copy(
        package::structure_sidecar(&source),
        package::structure_sidecar(&copied),
    )
    .unwrap();
    let inventory = run(gvs_unit_model_inventory(text(&copied))).unwrap();
    assert_eq!(inventory["models"].as_array().unwrap().len(), 15);
    assert_eq!(manifest.files.len(), 560);
    let donor = inventory["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["name"].as_str().unwrap().contains("wep_bazooka"))
        .unwrap();
    let prepared = sandbox.join("real-prepared");
    std::fs::create_dir(&prepared).unwrap();
    let donor_folder = copied
        .join(donor["modelPath"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_path_buf();
    for entry in std::fs::read_dir(&donor_folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, prepared.join(path.file_name().unwrap())).unwrap();
        }
    }
    for texture in inventory["textures"].as_array().unwrap() {
        if texture["role"] == "textures" {
            let path = copied.join(texture["path"].as_str().unwrap());
            std::fs::copy(&path, prepared.join(path.file_name().unwrap())).unwrap();
        }
    }
    let mut mutations = Vec::new();
    let result = apply(
        &copied,
        json!({"kind":"modelAdd","sourceDir":text(&prepared),"modelName":"acceptance_added"}),
    );
    assert_eq!(result["models"].as_array().unwrap().len(), 16);
    let added = result["selectedModelPath"].as_str().unwrap().to_owned();
    mutations.push(result);
    mutations.push(apply(&copied,json!({"kind":"modelReplace","targetModelPath":added,"sourceDir":text(&prepared),"scope":"modelFolder"})));
    mutations.push(apply(&copied,json!({"kind":"modelReplace","targetModelPath":added,"sourceDir":text(&prepared),"scope":"numshbOnly"})));
    let image = sandbox.join("acceptance.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([40, 80, 120, 255]))
        .save(&image)
        .unwrap();
    let result = apply(
        &copied,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"acceptance_texture.nutexb","folder":"textures","format":"BC7RgbaUnormSrgb"},{"kind":"add","source":text(&image),"name":"acceptance_icon.nutexb","folder":"weapon_icon"}]}),
    );
    mutations.push(result);
    mutations.push(apply(&copied,json!({"kind":"textureBatch","edits":[{"kind":"replace","path":"textures/acceptance_texture.nutexb","source":text(&image),"format":"Rgba8Unorm"},{"kind":"reencode","path":"textures/acceptance_texture.nutexb","format":"BC1RgbaUnorm","mips":2}]})));
    let inventory = run(gvs_unit_model_inventory(text(&copied))).unwrap();
    let icons: Vec<_> = inventory["textures"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|texture| texture["role"] == "weapon_icon")
        .collect();
    let order: Vec<_> = icons
        .iter()
        .rev()
        .map(|texture| texture["path"].clone())
        .collect();
    mutations.push(apply(&copied,json!({"kind":"textureBatch","edits":[{"kind":"reorder","folderPath":icons[0]["folderPath"],"orderedPaths":order}]})));
    mutations.push(apply(&copied,json!({"kind":"textureBatch","edits":[{"kind":"remove","path":"weapon_icon/acceptance_icon.nutexb"}]})));
    let synthetic = sandbox.join("synthetic");
    std::fs::create_dir(&synthetic).unwrap();
    let materials = self::prepared(&synthetic);
    let dae_source = stage_dae(&synthetic, &copied, &materials);
    mutations.push(apply(
        &copied,
        json!({"kind":"modelAdd","sourceDir":text(&dae_source),"modelName":"dae_added"}),
    ));
    mutations.push(apply(
        &copied,
        json!({"kind":"modelRemove","targetModelPath":added}),
    ));
    let validation = exvs_gvs::model_validation::validate_unit_model(&copied);
    assert!(validation.valid, "{validation:?}");
    let output = sandbox.join("output/7C45E54C.bin");
    exvs_gvs::model_validation::repack_unit_model(&copied, &output, None, &[]).unwrap();
    let archive_index = exvs_ps4_common::archive::ArchiveIndex::read_path(&output).unwrap();
    let final_manifest = package::load_manifest(&copied).unwrap();
    assert_eq!(archive_index.files.len(), final_manifest.files.len());
    for (index, file) in final_manifest.files.iter().enumerate() {
        assert_eq!(
            std::fs::read(copied.join(&file.path)).unwrap(),
            archive_index.read_file(&output, index as u32).unwrap()
        );
    }
    for (path, bytes) in before.iter().filter(|(path, _)| path != "sidecar") {
        assert_eq!(
            std::fs::read(copied.join(path)).unwrap(),
            *bytes,
            "Untouched original member changed: {path}"
        );
    }
    assert_eq!(snapshot(&source), before);
    assert_eq!(sha256_file(&archive).unwrap(), archive_before);
    std::fs::write(base.join("real-acceptance.json"),serde_json::to_vec_pretty(&json!({"sandbox":text(&sandbox),"output":text(&output),"sourceUnchanged":true,"sourceArchiveUnchanged":true,"sourceArchiveSha256":archive_before,"outputSha256":sha256_file(&output).unwrap(),"sourceMemberSha256":before.iter().map(|(path,bytes)|(path.clone(),exvs_ps4_common::digest::sha256_hex(bytes))).collect::<std::collections::BTreeMap<_,_>>(),"originalMemberCount":560,"finalMemberCount":final_manifest.files.len(),"nativeGroupEvidence":{"modelGroups":15,"allGroupFields":{"nameHash":0,"kind":0,"reservedA":0,"link":0,"reservedB":0},"materialTextureFolders":30,"allMaterialFolderFields":{"nameHash":0,"kind":32,"reservedA":0,"link":1,"reservedB":0},"newGroupIdentity":"appended native child position plus new MODL model_name and dependency members"},"mutations":mutations})).unwrap()).unwrap();
}

#[test]
fn inventory_reports_manifest_texture_identity_and_preview_is_read_only() {
    let (_root, package, source) = fixture();
    let before = snapshot(&package);
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    assert_eq!(inventory["format"], "gvs");
    assert_eq!(inventory["textures"].as_array().unwrap().len(), 1);
    let request = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"textures"}]});
    let preview = run(gvs_unit_model_preview_modding(text(&package), request)).unwrap();
    assert!(
        preview["blockers"].as_array().unwrap().is_empty(),
        "{preview}"
    );
    assert_eq!(snapshot(&package), before);
}

#[test]
fn failed_texture_batch_and_stale_preview_preserve_payloads_and_manifest() {
    let (root, package, source) = fixture();
    let before = snapshot(&package);
    let invalid = root.path().join("bad.nutexb");
    std::fs::write(&invalid, b"not-a-texture").unwrap();
    let request = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"textures"},{"kind":"add","source":text(&invalid),"folder":"textures"}]});
    let preview = run(gvs_unit_model_preview_modding(
        text(&package),
        request.clone(),
    ))
    .unwrap();
    assert!(!preview["blockers"].as_array().unwrap().is_empty());
    assert!(run(gvs_unit_model_apply_modding(
        text(&package),
        request,
        preview["fingerprint"].as_str().unwrap().into()
    ))
    .is_err());
    assert_eq!(snapshot(&package), before);
    let valid = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"textures"}]});
    let preview = run(gvs_unit_model_preview_modding(
        text(&package),
        valid.clone(),
    ))
    .unwrap();
    std::fs::write(
        &source,
        Nutexb::new_from_rgba("new", 2, 2, &[64; 16], PixelLayout::Rgba8, false).unwrap(),
    )
    .unwrap();
    assert!(run(gvs_unit_model_apply_modding(
        text(&package),
        valid,
        preview["fingerprint"].as_str().unwrap().into()
    ))
    .is_err());
    assert_eq!(snapshot(&package), before);
}

#[test]
fn texture_add_commit_repack_and_readback_preserve_opaque_stock() {
    let (root, package, source) = fixture();
    let request = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&source),"folder":"textures"}]});
    let preview = run(gvs_unit_model_preview_modding(
        text(&package),
        request.clone(),
    ))
    .unwrap();
    let result: Value = run(gvs_unit_model_apply_modding(
        text(&package),
        request,
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap();
    assert_eq!(result["textures"].as_array().unwrap().len(), 2);
    assert!(exvs_gvs::model_validation::validate_unit_model(&package).valid);
    let output = root.path().join("output").join("7C45E54C.bin");
    exvs_gvs::model_validation::repack_unit_model(&package, &output, None, &[]).unwrap();
    let archive = exvs_ps4_common::archive::ArchiveIndex::read_path(&output).unwrap();
    assert_eq!(archive.files.len(), 3);
    assert!(
        archive
            .files
            .iter()
            .any(|entry| archive.read_file(&output, entry.index).unwrap()
                == b"opaque-stock-unchanged")
    );
}
