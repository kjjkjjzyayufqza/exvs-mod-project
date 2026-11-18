//! Continuous real-package acceptance for EXVS Mod Project by kjjkjjzyayufqza.

use super::*;
use app_lib::gvs::material_document_transaction::{
    gvs_write_material_documents, GvsMaterialDocumentWrite,
};
use app_lib::gvs::model_preview::{
    gvs_read_model_document, gvs_write_model_document, GvsAssetType,
};
use std::collections::{BTreeMap, BTreeSet};

fn hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, path: &Path, values: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, values);
            } else {
                values.insert(
                    text(path.strip_prefix(root).unwrap()).replace('\\', "/"),
                    sha256_file(&path).unwrap(),
                );
            }
        }
    }
    let mut values = BTreeMap::new();
    walk(root, root, &mut values);
    values.insert(
        "$sidecar".into(),
        sha256_file(&package::structure_sidecar(root)).unwrap(),
    );
    values
}

fn copy_package(source: &Path, target: &Path) {
    let manifest = package::load_manifest(source).unwrap();
    for member in &manifest.files {
        let destination = target.join(&member.path);
        std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
        std::fs::copy(source.join(&member.path), destination).unwrap();
    }
    std::fs::copy(
        package::structure_sidecar(source),
        package::structure_sidecar(target),
    )
    .unwrap();
}

fn read_document(package: &Path, relative: &str) -> Value {
    run(gvs_read_model_document(
        text(package),
        text(&package.join(relative)),
        GvsAssetType::Gvs,
    ))
    .unwrap()
    .document
}

fn write_document(package: &Path, relative: &str, document: Value) {
    let result = run(gvs_write_model_document(
        text(package),
        text(&package.join(relative)),
        GvsAssetType::Gvs,
        document.clone(),
    ))
    .unwrap();
    assert_eq!(result.document, document);
    assert_eq!(read_document(package, relative), document);
}

fn bump_number(value: &mut Value) -> bool {
    match value {
        Value::Number(number) => {
            *value = json!(number.as_f64().unwrap() + 0.125);
            true
        }
        Value::Array(values) => values.iter_mut().any(bump_number),
        Value::Object(values) => values.values_mut().any(bump_number),
        _ => false,
    }
}

fn material_links(manifest: &package::GvsManifest, model: &Value, material: &str) -> Vec<String> {
    let mut group = &manifest.root;
    for index in model["folderPath"].as_array().unwrap() {
        let package::GvsNode::Folder { children, .. } = group else {
            panic!("model folder missing")
        };
        group = &children[index.as_u64().unwrap() as usize];
    }
    let package::GvsNode::Folder { children, .. } = group else {
        panic!("model group missing")
    };
    let index = manifest
        .files
        .iter()
        .position(|file| file.path == material)
        .unwrap() as u32;
    let position = children
        .iter()
        .position(|node| matches!(node, package::GvsNode::Item { file, .. } if *file == index))
        .unwrap();
    let package::GvsNode::Folder {
        fields, children, ..
    } = &children[position - 1]
    else {
        panic!("texture link folder missing")
    };
    assert_eq!(fields.kind, 0x20);
    children
        .iter()
        .map(|node| {
            let package::GvsNode::Item { file, .. } = node else {
                panic!("texture link is not an item")
            };
            manifest.files[*file as usize].path.clone()
        })
        .collect()
}

#[test]
fn material_document_save_refreshes_native_texture_links() {
    let (root, package, source) = model_fixture();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let model = inventory["models"][0].clone();
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":model["modelPath"],"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let texture = root.path().join("binding.nutexb");
    std::fs::write(
        &texture,
        Nutexb::new_from_rgba("binding", 2, 2, &[90; 16], PixelLayout::Rgba8, false).unwrap(),
    )
    .unwrap();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&texture),"folder":"textures"}]}),
    );
    let material = model["mayaMaterialPath"].as_str().unwrap();
    let mut document = read_document(&package, material);
    document["entries"][0]["textures"] = json!([{"param_id":"DiffuseMap","data":"binding"}]);
    write_document(&package, material, document);
    assert_eq!(
        material_links(&package::load_manifest(&package).unwrap(), &model, material),
        vec!["textures/binding.nutexb"]
    );
}

#[cfg(windows)]
#[test]
fn material_profile_pair_io_failure_preserves_both_documents_and_sidecar() {
    use std::os::windows::fs::OpenOptionsExt;
    let (root, package, source) = model_fixture();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let model = inventory["models"][0].clone();
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":model["modelPath"],"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let maya = model["mayaMaterialPath"].as_str().unwrap();
    let nust = model["nustMaterialPath"].as_str().unwrap();
    let texture = root.path().join("pair_binding.nutexb");
    std::fs::write(
        &texture,
        Nutexb::new_from_rgba("pair_binding", 2, 2, &[60; 16], PixelLayout::Rgba8, false).unwrap(),
    )
    .unwrap();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&texture),"folder":"textures"}]}),
    );
    let mut maya_document = read_document(&package, maya);
    let mut nust_document = read_document(&package, nust);
    maya_document["entries"][0]["textures"] =
        json!([{"param_id":"DiffuseMap","data":"pair_binding"}]);
    nust_document["entries"][0]["textures"] =
        json!([{"param_id":"DiffuseMap","data":"pair_binding"}]);
    let before = hashes(&package);
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(package.join(nust))
        .unwrap();
    let error =
        save_batch(&package, vec![(maya, maya_document), (nust, nust_document)]).unwrap_err();
    assert!(
        error.contains("os error 32") || error.contains("os error 5"),
        "expected native sharing/access failure, got {error}"
    );
    drop(lock);
    let after = hashes(&package);
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let base = repository.join("tmp/gvs-unit-model-editor/extreme-native");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("material-pair-io-acceptance.json"), serde_json::to_vec_pretty(&json!({"api":"gvs_write_material_documents batch","error":error,"mayaChanged":before[maya]!=after[maya],"nustChanged":before[nust]!=after[nust],"sidecarChanged":before["$sidecar"]!=after["$sidecar"],"pairUnchanged":before==after})).unwrap()).unwrap();
    assert_eq!(
        after, before,
        "one failed material profile must leave the whole pair unchanged"
    );
}

fn record_apply(package: &Path, request: Value, events: &mut Vec<Value>) -> Value {
    let before = hashes(package);
    let preview = run(gvs_unit_model_preview_modding(
        text(package),
        request.clone(),
    ))
    .unwrap();
    assert!(
        preview["blockers"].as_array().unwrap().is_empty(),
        "{preview}"
    );
    assert_eq!(hashes(package), before, "preview wrote live package");
    let result = run(gvs_unit_model_apply_modding(
        text(package),
        request.clone(),
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap();
    events.push(json!({"request":request,"changedPaths":result["changedPaths"],"removedPaths":result["removedPaths"],"previewWarnings":preview["warnings"]}));
    println!(
        "native operation {}: {} changed, {} removed",
        request["kind"],
        result["changedPaths"].as_array().unwrap().len(),
        result["removedPaths"].as_array().unwrap().len()
    );
    result
}

fn save_batch(package: &Path, documents: Vec<(&str, Value)>) -> Result<(), String> {
    run(gvs_write_material_documents(
        text(package),
        GvsAssetType::Gvs,
        documents
            .into_iter()
            .map(|(path, document)| GvsMaterialDocumentWrite {
                path: text(&package.join(path)),
                document,
            })
            .collect(),
    ))
    .map(|_| ())
}

#[test]
fn material_batch_rejects_invalid_second_profile_and_new_missing_texture_atomically() {
    let (root, package, source) = model_fixture();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let model = inventory["models"][0].clone();
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":model["modelPath"],"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let texture = root.path().join("atomic_binding.nutexb");
    std::fs::write(
        &texture,
        Nutexb::new_from_rgba("atomic_binding", 2, 2, &[60; 16], PixelLayout::Rgba8, false)
            .unwrap(),
    )
    .unwrap();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&texture),"folder":"textures"}]}),
    );
    let maya = model["mayaMaterialPath"].as_str().unwrap();
    let nust = model["nustMaterialPath"].as_str().unwrap();
    let mut first = read_document(&package, maya);
    first["entries"][0]["textures"] = json!([{"param_id":"DiffuseMap","data":"atomic_binding"}]);
    let mut second = read_document(&package, nust);
    let before = hashes(&package);
    second["entries"] = json!("invalid material entries");
    assert!(save_batch(&package, vec![(maya, first.clone()), (nust, second)]).is_err());
    assert_eq!(hashes(&package), before);
    let mut second = read_document(&package, nust);
    second["entries"][0]["textures"] =
        json!([{"param_id":"DiffuseMap","data":"does_not_exist_new_texture"}]);
    assert!(save_batch(&package, vec![(maya, first.clone()), (nust, second)]).is_err());
    assert_eq!(hashes(&package), before);
    let mut second = read_document(&package, nust);
    second["entries"][0]["textures"] = json!([{"param_id":"DiffuseMap","data":"atomic_binding"}]);
    save_batch(&package, vec![(maya, first), (nust, second)]).unwrap();
    let manifest = package::load_manifest(&package).unwrap();
    for material in [maya, nust] {
        assert_eq!(
            material_links(&manifest, &model, material),
            vec!["textures/atomic_binding.nutexb"]
        );
    }
}

#[test]
fn material_save_ignores_unreferenced_texture_filename_alias_collision() {
    let (root, package, source) = model_fixture();
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let model = inventory["models"][0].clone();
    apply(
        &package,
        json!({"kind":"modelReplace","targetModelPath":model["modelPath"],"sourceDir":text(&source),"scope":"modelFolder"}),
    );
    let mut edits = Vec::new();
    for (name, role, filename, color) in [
        ("native_a", "textures", "foo.nutexb", 20),
        ("native_b", "weapon_icon", "foo.nutexb", 40),
        ("unique_bar", "textures", "bar.nutexb", 60),
    ] {
        let path = root.path().join(format!("{name}.nutexb"));
        std::fs::write(
            &path,
            Nutexb::new_from_rgba(name, 2, 2, &[color; 16], PixelLayout::Rgba8, false).unwrap(),
        )
        .unwrap();
        edits.push(json!({"kind":"add","source":text(&path),"folder":role,"name":filename}));
    }
    apply(&package, json!({"kind":"textureBatch","edits":edits}));
    let material = model["mayaMaterialPath"].as_str().unwrap();
    let mut document = read_document(&package, material);
    document["entries"][0]["textures"] = json!([{"param_id":"DiffuseMap","data":"unique_bar"}]);
    save_batch(&package, vec![(material, document)]).unwrap();
    assert_eq!(
        material_links(&package::load_manifest(&package).unwrap(), &model, material),
        vec!["textures/bar.nutexb"]
    );
}

#[test]
fn material_batch_preserves_existing_external_refs_and_links_shared_pool_texture() {
    let root = tempfile::tempdir().unwrap();
    let source = prepared(root.path());
    for profile in ["maya", "nust"] {
        let path = source.join(format!("donor__{profile}__.numatb"));
        let mut document = serde_json::to_value(MatlData::from_file(&path).unwrap()).unwrap();
        document["minor_version"] = json!(5);
        document["entries"][0]["textures"] =
            json!([{"param_id":"DiffuseMap","data":"external_shared_base"}]);
        let material: MatlData = serde_json::from_value(document).unwrap();
        ssbh_lib::formats::matl::Matl::V15 {
            entries: material
                .entries
                .iter()
                .map(ssbh_lib::formats::matl::MatlEntryV15::from)
                .collect::<Vec<_>>()
                .into(),
        }
        .write_to_file(path)
        .unwrap();
    }
    let (root, package, _) = model_fixture_from(root, source);
    let texture = root.path().join("shared_pool.nutexb");
    std::fs::write(
        &texture,
        Nutexb::new_from_rgba("shared_pool", 2, 2, &[70; 16], PixelLayout::Rgba8, false).unwrap(),
    )
    .unwrap();
    apply(
        &package,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&texture),"folder":"textures"}]}),
    );
    let inventory = run(gvs_unit_model_inventory(text(&package))).unwrap();
    let model = &inventory["models"][0];
    let mut documents = Vec::new();
    for key in ["mayaMaterialPath", "nustMaterialPath"] {
        let path = model[key].as_str().unwrap();
        let mut document = read_document(&package, path);
        document["entries"][0]["textures"]
            .as_array_mut()
            .unwrap()
            .push(json!({"param_id":"NormalMap","data":"shared_pool"}));
        documents.push((path, document));
    }
    save_batch(&package, documents).unwrap();
    let manifest = package::load_manifest(&package).unwrap();
    for key in ["mayaMaterialPath", "nustMaterialPath"] {
        let path = model[key].as_str().unwrap();
        assert!(read_document(&package, path)["entries"][0]["textures"]
            .as_array()
            .unwrap()
            .iter()
            .any(|texture| texture["data"] == "external_shared_base"));
        assert_eq!(
            material_links(&manifest, model, path),
            vec!["textures/shared_pool.nutexb"]
        );
    }
}

fn blocked(package: &Path, request: Value, events: &mut Vec<Value>) {
    let before = hashes(package);
    let preview = run(gvs_unit_model_preview_modding(
        text(package),
        request.clone(),
    ))
    .unwrap();
    assert!(
        !preview["blockers"].as_array().unwrap().is_empty(),
        "request unexpectedly accepted: {request}"
    );
    let error = run(gvs_unit_model_apply_modding(
        text(package),
        request.clone(),
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap_err();
    assert_eq!(
        hashes(package),
        before,
        "failed operation wrote live package"
    );
    events.push(json!({"rejectedRequest":request,"blockers":preview["blockers"],"error":error,"packageUnchanged":true}));
}

fn export_uv_fixture(source: &Path, base: &Path, filename: &str, max_indices: usize) {
    let inventory = run(gvs_unit_model_inventory(text(source))).unwrap();
    let mut models = Vec::new();
    for model in inventory["models"].as_array().unwrap() {
        let relative = model["meshPath"].as_str().unwrap();
        let path = source.join(relative);
        let mesh = MeshData::from_file(&path).unwrap();
        let mut objects = Vec::new();
        for object in &mesh.objects {
            let indices: Vec<_> = object
                .vertex_indices
                .iter()
                .take(max_indices)
                .map(|index| *index as usize)
                .collect();
            let mut channels = Vec::new();
            for attribute in &object.texture_coordinates {
                let values = match &attribute.data {
                    ssbh_data::mesh_data::VectorData::Vector2(values) => indices
                        .iter()
                        .map(|index| json!([values[*index].x, values[*index].y]))
                        .collect::<Vec<_>>(),
                    ssbh_data::mesh_data::VectorData::Vector3(values) => indices
                        .iter()
                        .map(|index| json!([values[*index].x, values[*index].y]))
                        .collect::<Vec<_>>(),
                    ssbh_data::mesh_data::VectorData::Vector4(values) => indices
                        .iter()
                        .map(|index| json!([values[*index].x, values[*index].y]))
                        .collect::<Vec<_>>(),
                };
                channels.push(json!({"name":attribute.name,"rawUvs":values}));
            }
            objects.push(json!({"name":object.name,"subindex":object.subindex,"vertexCount":object.vertex_count().unwrap(),"triangleVertexIndices":indices,"textureCoordinates":channels}));
        }
        models.push(json!({"modelName":model["name"],"meshPath":relative,"sourceSha256":sha256_file(&path).unwrap(),"objects":objects}));
    }
    std::fs::write(base.join(filename), serde_json::to_vec_pretty(&json!({"sourcePackage":text(source),"coordinateConvention":"Raw GVS mesh UVs before FBX export conversion","models":models})).unwrap()).unwrap();
}

fn edit_equivalent_msc(
    package: &Path,
    sandbox: &Path,
    manifest: &package::GvsManifest,
    events: &mut Vec<Value>,
) -> String {
    let member = manifest
        .files
        .iter()
        .find(|file| file.path.ends_with("0.bscex"))
        .unwrap();
    let binary = package.join(&member.path);
    let before = std::fs::read(&binary).unwrap();
    let directory = sandbox.join("combined-msc");
    std::fs::create_dir(&directory).unwrap();
    let msc_directory = binary.parent().unwrap();
    let before_files: BTreeSet<_> = std::fs::read_dir(msc_directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let source = binary.with_extension("c");
    let log = binary.with_extension("txt");
    app_lib::gvs::msc::gvs_decompile_msc(
        text(&binary),
        text(&source),
        text(&log),
        GvsAssetType::Gvs,
    )
    .unwrap();
    let original = std::fs::read_to_string(&source).unwrap();
    assert!(original.contains("return 0;"));
    // H: Integer zero plus zero preserves the original return without changing state ownership.
    // P: The legacy GVS compiler accepts one expression edit and retains opaque header bytes.
    // F: Compile failure, opaque-header drift, or any unrelated member change rejects this run.
    let replacement = "// AI decision (2026-11-08): exercise equivalent integer-return compilation.\n// Origin: AI-assisted toolchain acceptance; original return 0 remains integer zero.\nreturn (0 + 0);\n// End, origin is AI-assisted toolchain acceptance; no lifecycle or resource change.";
    let edited = original.replacen("return 0;", replacement, 1);
    assert_ne!(edited, original);
    std::fs::write(&source, &edited).unwrap();
    app_lib::gvs::msc::gvs_compile_msc(text(&source), text(&binary), GvsAssetType::Gvs).unwrap();
    let after = std::fs::read(&binary).unwrap();
    assert_ne!(
        before, after,
        "equivalent expression must exercise a real bytecode write"
    );
    assert_eq!(
        &before[..0x10],
        &after[..0x10],
        "MSC magic/version/flags changed"
    );
    assert_eq!(
        &before[0x18..0x30],
        &after[0x18..0x30],
        "MSC allocation/string/opaque header changed"
    );
    let mut source_artifacts = Vec::new();
    for entry in std::fs::read_dir(msc_directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() && !before_files.contains(&path) {
            let destination = directory.join(path.file_name().unwrap());
            std::fs::rename(path, &destination).unwrap();
            source_artifacts.push(text(&destination));
        }
    }
    assert!(directory.join("0.c").is_file());
    events.push(json!({"kind":"mscDecompileEquivalentEditCompile","path":member.path,"sourceArtifacts":source_artifacts,"replacement":"func_15: return 0; -> return (0 + 0);","beforeSize":before.len(),"afterSize":after.len(),"opaqueHeaderPreserved":true,"stateOwnership":"all existing lifecycle/global/resource ownership preserved; local integer identity expression only","evidenceGrade":"E1 toolchain; no game runtime tested"}));
    member.path.clone()
}

#[test]
#[ignore = "explicit real-package continuous acceptance; all writes stay in repository tmp"]
fn real_original_model_continuous_workflow_strict_repack_and_failure_rollback() {
    let source = PathBuf::from(
        std::env::var("GVS_MODDING_REAL_PACKAGE").expect("Set GVS_MODDING_REAL_PACKAGE"),
    );
    let original_hashes = hashes(&source);
    let original_manifest = package::load_manifest(&source).unwrap();
    assert_eq!(original_manifest.files.len(), 560);
    let original_archive = PathBuf::from(original_manifest.source_path.as_ref().unwrap());
    let original_archive_hash = sha256_file(&original_archive).unwrap();
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap();
    let base = repository.join("tmp/gvs-unit-model-editor/extreme-native");
    std::fs::create_dir_all(&base).unwrap();
    if !base.join("fbx-uv-fixture.json").is_file() {
        export_uv_fixture(&source, &base, "fbx-uv-fixture.json", 12);
    }
    if !base.join("full-fbx-uv-fixture.json").is_file() {
        export_uv_fixture(&source, &base, "full-fbx-uv-fixture.json", usize::MAX);
    }
    let sandbox = base.join(format!("run-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&sandbox).unwrap();
    let copied = sandbox.join("working-package");
    let donor_package = sandbox.join("donor-package");
    copy_package(&source, &copied);
    copy_package(&source, &donor_package);
    let inventory = run(gvs_unit_model_inventory(text(&copied))).unwrap();
    let target = inventory["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["name"].as_str().unwrap().contains("wep_bazooka"))
        .unwrap()
        .clone();
    let target_path = target["modelPath"].as_str().unwrap();
    let mesh_path = target["meshPath"].as_str().unwrap();
    let skeleton_path = target["skeletonPath"].as_str().unwrap();
    let donor = donor_package
        .join(target_path)
        .parent()
        .unwrap()
        .to_path_buf();
    let mut mesh = read_document(&donor_package, mesh_path);
    assert!(bump_number(&mut mesh["objects"][0]["positions"]));
    write_document(&donor_package, mesh_path, mesh.clone());
    let mut skeleton = read_document(&donor_package, skeleton_path);
    assert!(bump_number(&mut skeleton["bones"][0]["transform"]));
    write_document(&donor_package, skeleton_path, skeleton.clone());
    let mut events = Vec::new();

    let added = record_apply(
        &copied,
        json!({"kind":"modelAdd","sourceDir":text(&donor),"modelName":"extreme_real_bazooka"}),
        &mut events,
    );
    let added_model = added["selectedModelPath"].as_str().unwrap().to_owned();
    assert_eq!(added["models"].as_array().unwrap().len(), 16);
    record_apply(
        &copied,
        json!({"kind":"modelReplace","targetModelPath":target_path,"sourceDir":text(&donor),"scope":"modelFolder"}),
        &mut events,
    );
    assert_eq!(read_document(&copied, mesh_path), mesh);
    assert_eq!(read_document(&copied, skeleton_path), skeleton);
    assert_ne!(
        sha256_file(&copied.join(mesh_path)).unwrap(),
        original_hashes[mesh_path]
    );
    assert_ne!(
        sha256_file(&copied.join(skeleton_path)).unwrap(),
        original_hashes[skeleton_path]
    );
    let before_mesh_only = hashes(&copied);
    assert!(bump_number(&mut mesh["objects"][0]["positions"]));
    write_document(&donor_package, mesh_path, mesh.clone());
    record_apply(
        &copied,
        json!({"kind":"modelReplace","targetModelPath":target_path,"sourceDir":text(&donor),"scope":"numshbOnly"}),
        &mut events,
    );
    assert_eq!(read_document(&copied, mesh_path), mesh);
    for key in ["skeletonPath", "jnttblPath", "nuhlpbPath"] {
        if let Some(path) = target[key].as_str() {
            assert_eq!(
                sha256_file(&copied.join(path)).unwrap(),
                before_mesh_only[path],
                "mesh-only changed {key}"
            );
        }
    }

    let image = sandbox.join("extreme-binding.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([25, 75, 155, 255]))
        .save(&image)
        .unwrap();
    record_apply(
        &copied,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"extreme_binding.nutexb","folder":"textures","format":"BC7RgbaUnormSrgb","mips":3}]}),
        &mut events,
    );
    let texture_path = "textures/extreme_binding.nutexb";
    let texture = Nutexb::parse(&std::fs::read(copied.join(texture_path)).unwrap()).unwrap();
    assert_eq!(
        (texture.width, texture.height, texture.mip_count),
        (8, 8, 3)
    );
    assert!(texture.is_srgb());
    let mut bound_materials = Vec::new();
    let mut material_documents = Vec::new();
    for key in ["mayaMaterialPath", "nustMaterialPath"] {
        let path = target[key].as_str().unwrap();
        let mut material = read_document(&copied, path);
        assert_eq!(
            (
                material["major_version"].as_u64(),
                material["minor_version"].as_u64()
            ),
            (Some(1), Some(5))
        );
        let textures = material["entries"][0]["textures"].as_array_mut().unwrap();
        assert!(!textures.is_empty());
        textures[0]["data"] = json!("extreme_binding");
        bound_materials.push(path.to_owned());
        material_documents.push((path.to_owned(), material));
    }
    let added_inventory = added["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["modelPath"] == added_model)
        .unwrap();
    let shared_material = added_inventory["mayaMaterialPath"].as_str().unwrap();
    let mut shared_document = read_document(&copied, shared_material);
    shared_document["entries"][0]["textures"][0]["data"] = json!("extreme_binding");
    material_documents.push((shared_material.to_owned(), shared_document));
    save_batch(
        &copied,
        material_documents
            .iter()
            .map(|(path, document)| (path.as_str(), document.clone()))
            .collect(),
    )
    .unwrap();
    for (path, document) in &material_documents {
        assert_eq!(read_document(&copied, path), *document);
    }
    for path in &bound_materials {
        assert!(
            material_links(&package::load_manifest(&copied).unwrap(), &target, path)
                .contains(&texture_path.to_owned()),
            "material save left native texture links stale: {path}"
        );
    }
    assert!(material_links(
        &package::load_manifest(&copied).unwrap(),
        added_inventory,
        shared_material
    )
    .contains(&texture_path.to_owned()));
    events.push(json!({"kind":"numatbBindingBatchSave","materials":bound_materials,"sharedAcrossModelMaterial":shared_material,"texture":texture_path,"version":[1,5],"readbackEqual":true,"nativeTextureLinksUpdated":true}));
    let after_binding = hashes(&copied);
    for material in &bound_materials {
        assert_ne!(after_binding[material], original_hashes[material]);
    }

    let request = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"stale_preview.nutexb","folder":"textures"}]});
    let preview = run(gvs_unit_model_preview_modding(
        text(&copied),
        request.clone(),
    ))
    .unwrap();
    record_apply(
        &copied,
        json!({"kind":"textureBatch","edits":[{"kind":"reencode","path":texture_path,"format":"Rgba8Unorm","mips":2}]}),
        &mut events,
    );
    let current = hashes(&copied);
    let error = run(gvs_unit_model_apply_modding(
        text(&copied),
        request.clone(),
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap_err();
    assert!(error.contains("changed after preview"), "{error}");
    assert_eq!(hashes(&copied), current);
    events.push(json!({"kind":"stalePackagePreview","error":error,"packageUnchanged":true}));
    let preview = run(gvs_unit_model_preview_modding(
        text(&copied),
        request.clone(),
    ))
    .unwrap();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 40, 10, 255]))
        .save(&image)
        .unwrap();
    let error = run(gvs_unit_model_apply_modding(
        text(&copied),
        request,
        preview["fingerprint"].as_str().unwrap().into(),
    ))
    .unwrap_err();
    assert!(error.contains("changed after preview"), "{error}");
    assert_eq!(hashes(&copied), current);
    events.push(json!({"kind":"staleSourcePreview","error":error,"packageUnchanged":true}));
    let bad = sandbox.join("broken.nutexb");
    std::fs::write(&bad, b"invalid-native-texture").unwrap();
    blocked(
        &copied,
        json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"must_rollback.nutexb","folder":"textures"},{"kind":"add","source":text(&bad),"folder":"textures"}]}),
        &mut events,
    );
    blocked(
        &copied,
        json!({"kind":"textureBatch","edits":[{"kind":"remove","path":texture_path}]}),
        &mut events,
    );
    blocked(
        &copied,
        json!({"kind":"modelAdd","sourceDir":text(&donor),"modelName":"extreme_real_bazooka"}),
        &mut events,
    );

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(copied.join(texture_path))
            .unwrap();
        let request = json!({"kind":"textureBatch","edits":[{"kind":"add","source":text(&image),"name":"aaaa_io_rollback.nutexb","folder":"textures"},{"kind":"replace","path":texture_path,"source":text(&image)}]});
        let before = hashes(&copied);
        let preview = run(gvs_unit_model_preview_modding(
            text(&copied),
            request.clone(),
        ))
        .unwrap();
        assert!(
            preview["blockers"].as_array().unwrap().is_empty(),
            "{preview}"
        );
        let error = run(gvs_unit_model_apply_modding(
            text(&copied),
            request,
            preview["fingerprint"].as_str().unwrap().into(),
        ))
        .unwrap_err();
        assert_eq!(hashes(&copied), before);
        assert!(!copied.join("textures/aaaa_io_rollback.nutexb").exists());
        drop(lock);
        events.push(json!({"kind":"midCommitWindowsIoFailure","error":error,"payloadsAndSidecarRolledBack":true}));
    }

    record_apply(
        &copied,
        json!({"kind":"modelRemove","targetModelPath":added_model}),
        &mut events,
    );
    let shell_path = original_manifest
        .files
        .iter()
        .find(|file| file.path.ends_with(".shl"))
        .unwrap()
        .path
        .clone();
    let before_shell = std::fs::read(copied.join(&shell_path)).unwrap();
    let mut shell = read_document(&copied, &shell_path);
    shell["records"][0]["unk1"] = json!(shell["records"][0]["unk1"].as_u64().unwrap() + 1);
    write_document(&copied, &shell_path, shell);
    let after_shell = std::fs::read(copied.join(&shell_path)).unwrap();
    assert_eq!(before_shell.len(), after_shell.len());
    for (index, (before, after)) in before_shell.iter().zip(&after_shell).enumerate() {
        if !(0x1c..0x20).contains(&index) {
            assert_eq!(before, after, "SHL opaque byte changed at {index:#x}");
        }
    }
    assert_ne!(before_shell, after_shell);
    events.push(json!({"kind":"shellDocumentSave","path":shell_path,"allowedChangedByteRange":[28,32],"documentReadbackEqual":true,"allOpaqueBytesPreserved":true}));
    let msc_path = edit_equivalent_msc(&copied, &sandbox, &original_manifest, &mut events);
    let final_hashes = hashes(&copied);
    let allowed: BTreeSet<_> = [
        target["modelPath"].as_str(),
        target["meshPath"].as_str(),
        target["skeletonPath"].as_str(),
        target["jnttblPath"].as_str(),
        target["nuhlpbPath"].as_str(),
    ]
    .into_iter()
    .flatten()
    .map(str::to_owned)
    .chain(bound_materials.iter().cloned())
    .chain(std::iter::once(shell_path))
    .chain(std::iter::once(msc_path))
    .collect();
    let changed_original: Vec<_> = original_manifest
        .files
        .iter()
        .filter(|member| original_hashes[&member.path] != final_hashes[&member.path])
        .map(|member| member.path.clone())
        .collect();
    assert!(!changed_original.is_empty());
    for path in &changed_original {
        assert!(
            allowed.contains(path),
            "unallowed original member changed: {path}"
        );
    }
    for member in &original_manifest.files {
        assert!(
            final_hashes.contains_key(&member.path),
            "original member was removed: {}",
            member.path
        );
    }
    let final_manifest = package::load_manifest(&copied).unwrap();
    assert_eq!(final_manifest.files.len(), 561);
    assert_eq!(
        run(gvs_unit_model_inventory(text(&copied))).unwrap()["models"]
            .as_array()
            .unwrap()
            .len(),
        15
    );
    let output = sandbox.join("output/7C45E54C.bin");
    exvs_gvs::model_validation::repack_unit_model(&copied, &output, None, &[]).unwrap();
    let index = exvs_ps4_common::archive::ArchiveIndex::read_path(&output).unwrap();
    assert_eq!(index.files.len(), final_manifest.files.len());
    for (position, member) in final_manifest.files.iter().enumerate() {
        assert_eq!(
            index.read_file(&output, position as u32).unwrap(),
            std::fs::read(copied.join(&member.path)).unwrap(),
            "archive member differs: {}",
            member.path
        );
    }
    assert_eq!(hashes(&source), original_hashes);
    assert_eq!(
        sha256_file(&original_archive).unwrap(),
        original_archive_hash
    );
    let report = json!({"status":"passed","sandbox":text(&sandbox),"workingPackage":text(&copied),"output":text(&output),"originalPackage":text(&source),"originalArchive":text(&original_archive),"originalArchiveSha256":original_archive_hash,"sourcePackageAndSidecarUnchanged":true,"sourceArchiveUnchanged":true,"originalMemberCount":560,"finalMemberCount":final_manifest.files.len(),"repackedPayloadsCompared":index.files.len(),"outputSha256":sha256_file(&output).unwrap(),"allowedOriginalChanges":allowed,"changedOriginalPayloads":changed_original,"unchangedOriginalPayloadCount":560-changed_original.len(),"originalHashes":original_hashes,"finalHashes":final_hashes,"events":events,"limitations":["Native commands and PS4 archive readback only; no GUI or game runtime tested.","Real bazooka geometry was edited, not replaced by an external DCC model."]});
    std::fs::write(
        base.join("acceptance.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    std::fs::write(base.join("acceptance.md"), format!("# GVS extreme native acceptance\n\nPassed continuous existing-model full replacement, mesh-only replacement, add/remove model, texture add/reencode, MATL 1.5 binding save/readback and native link synchronization, same-package SHL save, and equivalent MSC decompile/edit/compile.\n\n- Source: `{}`; all 560 members, sidecar and source archive unchanged.\n- Changed original payloads: {}. Other original payloads unchanged: {}.\n- Repacked payloads compared byte-for-byte: {}.\n- Failures checked: stale package preview, stale source preview, malformed texture after earlier staged add, referenced texture deletion, duplicate model name, Windows mid-commit I/O rollback.\n- Command: `cargo test --test gvs_unit_model_modding_test --test gvs_model_editor_native_test -- --include-ignored --test-threads=1 --nocapture`\n- Output: `{}`\n- No GUI, emulator or in-game test was performed.\n- Complete paths, hashes, requests and errors: `acceptance.json`.\n", source.display(), changed_original.len(), 560-changed_original.len(), index.files.len(), output.display())).unwrap();
    println!(
        "extreme native acceptance: {}",
        base.join("acceptance.json").display()
    );
}

#[test]
#[ignore = "explicit fresh native-hierarchy versus legacy-flat real-package acceptance"]
fn real_nested_directory_all_models_match_legacy_and_strict_repack() {
    let inputs = PathBuf::from(
        std::env::var("GVS_DIRECTORY_PREVIEW_INPUTS").expect("Set GVS_DIRECTORY_PREVIEW_INPUTS"),
    );
    let inputs: Value = serde_json::from_slice(&std::fs::read(inputs).unwrap()).unwrap();
    let nested = PathBuf::from(inputs["packageDir"].as_str().unwrap());
    let legacy = PathBuf::from(inputs["legacyCopy"].as_str().unwrap());
    let before_nested = hashes(&nested);
    let before_legacy = hashes(&legacy);
    let nested_manifest = package::load_manifest(&nested).unwrap();
    let legacy_manifest = package::load_manifest(&legacy).unwrap();
    let archive = PathBuf::from(nested_manifest.source_path.as_ref().unwrap());
    let archive_before = sha256_file(&archive).unwrap();
    assert_eq!(nested_manifest.files.len(), 560);
    assert_eq!(
        nested_manifest
            .files
            .iter()
            .filter(|file| file.path.ends_with(".nuanmb"))
            .count(),
        406
    );
    let models = inputs["numdlbPaths"].as_array().unwrap();
    assert_eq!(models.len(), 15);
    let mut evidence = Vec::new();
    for model in models {
        let model = model.as_str().unwrap();
        let old = run(app_lib::gvs::model_preview::gvs_load_model_preview(
            text(&legacy),
            text(&legacy.join(model)),
        ))
        .unwrap();
        let current = run(app_lib::gvs::model_preview::gvs_load_model_preview(
            text(&nested),
            text(&nested.join(model)),
        ))
        .unwrap();
        assert_eq!(current.modl, old.modl, "MODL changed for {model}");
        assert_eq!(current.skel, old.skel, "skeleton changed for {model}");
        assert_eq!(
            current.warnings, old.warnings,
            "new resource warning for {model}"
        );
        let old_textures: BTreeSet<_> = old
            .resolved_nutexb_paths
            .iter()
            .map(|path| sha256_file(Path::new(path)).unwrap())
            .collect();
        let current_textures: BTreeSet<_> = current
            .resolved_nutexb_paths
            .iter()
            .map(|path| sha256_file(Path::new(path)).unwrap())
            .collect();
        assert_eq!(
            current_textures, old_textures,
            "texture resolution changed for {model}"
        );
        let old_mesh = MeshData::from_file(&old.mesh_path).unwrap();
        let new_mesh = MeshData::from_file(&current.mesh_path).unwrap();
        assert_eq!(
            serde_json::to_value(&new_mesh).unwrap(),
            serde_json::to_value(&old_mesh).unwrap(),
            "decoded mesh changed for {model}"
        );
        assert_eq!(
            current
                .matl_profile_catalog
                .as_ref()
                .map(|value| value.profiles.len()),
            old.matl_profile_catalog
                .as_ref()
                .map(|value| value.profiles.len())
        );
        evidence.push(json!({"model":model,"meshObjects":new_mesh.objects.len(),"resolvedTexturePayloads":current_textures.len(),"warnings":current.warnings,"legacyEquivalent":true}));
    }
    assert!(exvs_gvs::model_validation::validate_unit_model(&nested).valid);
    assert!(exvs_gvs::model_validation::validate_unit_model(&legacy).valid);
    let output = nested
        .parent()
        .unwrap()
        .join("app-verified-output/7C45E54C.bin");
    exvs_gvs::model_validation::repack_unit_model(&nested, &output, None, &[]).unwrap();
    let index = exvs_ps4_common::archive::ArchiveIndex::read_path(&output).unwrap();
    assert_eq!(index.files.len(), nested_manifest.files.len());
    for (position, member) in nested_manifest.files.iter().enumerate() {
        let bytes = index.read_file(&output, position as u32).unwrap();
        assert_eq!(bytes, std::fs::read(nested.join(&member.path)).unwrap());
        assert_eq!(
            bytes,
            std::fs::read(legacy.join(&legacy_manifest.files[position].path)).unwrap()
        );
    }
    assert_eq!(hashes(&nested), before_nested);
    assert_eq!(hashes(&legacy), before_legacy);
    assert_eq!(sha256_file(&archive).unwrap(), archive_before);
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tmp/gvs-unit-model-editor/extreme-native");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("nested-layout-acceptance.json"), serde_json::to_vec_pretty(&json!({"status":"passed","nestedPackage":text(&nested),"legacyPackage":text(&legacy),"modelCount":15,"motionCatalogCount":406,"memberCount":560,"repackedPayloadsCompared":index.files.len(),"sourceArchiveUnchanged":true,"bothPackagePayloadsAndSidecarsUnchanged":true,"output":text(&output),"outputSha256":sha256_file(&output).unwrap(),"models":evidence})).unwrap()).unwrap();
}
