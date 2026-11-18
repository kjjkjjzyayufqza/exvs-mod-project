// Author kjjkjjzyayufqza. Product EXVS Mod Project.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// GVS support derives from this project's VS2 research. PolyForm Shield 1.0.0.
// Coding agents: read AGENTS.md before editing. Preserve this notice.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use exvs_gvs::kinds::group_folder;
use exvs_gvs::model_bundle;
use exvs_gvs::package::{self, GvsManifest};
use exvs_ps4_common::archive::{ArchiveIndex, TreeNode};
use exvs_ps4_common::digest::{sha256_file, sha256_hex};
use serde_json::json;

fn first_paths(node: &TreeNode, path: &mut Vec<usize>, out: &mut BTreeMap<u32, Vec<usize>>) {
    match node {
        TreeNode::Item { file, .. } => {
            out.entry(*file).or_insert_with(|| path.clone());
        }
        TreeNode::Folder { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                first_paths(child, path, out);
                path.pop();
            }
        }
    }
}

fn category(type_id: u32, bytes: &[u8]) -> &'static str {
    match group_folder(type_id, bytes) {
        "model" | "mesh" | "skeleton" | "material" | "joint" => "Models",
        "image" => "Textures",
        "animation" => "Motion",
        "havok" => "HKT",
        "rgdprm" => "Ragdoll",
        "helper" => "Helpers",
        "dynamics" => "Nudnbb",
        "shell" => "SHL",
        "msc" => "MSC",
        "table" => "Param",
        _ => "Unknown",
    }
}

#[test]
fn real_archive_directory_layout_and_legacy_aliases_roundtrip() {
    let source = std::env::var_os("EXVS_GVS_DIRECTORY_SOURCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"E:\shadps4\PKG\GundamV\archives\7C\7C45E54C.bin"));
    if !source.is_file() && std::env::var_os("EXVS_GVS_DIRECTORY_SOURCE").is_none() {
        eprintln!("SKIP: optional real GVS archive is unavailable");
        return;
    }
    let legacy = std::env::var_os("EXVS_GVS_DIRECTORY_LEGACY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"E:\XB\gvs_mod\002chara\001gundam_001gundam_001"));
    let legacy_sidecar = package::structure_sidecar(&legacy);
    let source_bytes = fs::read(&source).expect("read original archive without modifying it");
    let source_hash = sha256_hex(&source_bytes);
    let index = ArchiveIndex::parse(&source_bytes).expect("original archive index");
    let legacy_text = fs::read(&legacy_sidecar).expect("read original flat sidecar without package migration");
    let legacy_manifest: GvsManifest = serde_json::from_slice(&legacy_text).expect("flat sidecar");
    assert_eq!(legacy_manifest.root.to_tree(), index.root);
    assert_eq!(legacy_manifest.files.len(), index.files.len());

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tmp/gvs-unit-model-editor/directory-layout")
        .join(format!("run-{stamp}"));
    fs::create_dir_all(&evidence).unwrap();
    let extracted = evidence.join("native-hierarchy");
    package::extract_package(&source, &extracted, false).expect("fresh extract only under tmp");
    let manifest = package::load_manifest(&extracted).unwrap();
    assert_eq!(manifest.root.to_tree(), index.root);
    assert_eq!(manifest.header, index.header);
    assert_eq!(manifest.type_order, index.groups.iter().map(|group| group.type_id).collect::<Vec<_>>());

    let mut native_paths = BTreeMap::new();
    first_paths(&index.root, &mut Vec::new(), &mut native_paths);
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut differences = String::from("index\ttype\tcategory\tnative_node_path\tbefore_path\tafter_path\tpayload_sha256\n");
    let mut legacy_hashes = Vec::new();
    let legacy_copy = evidence.join("legacy-flat-copy");
    fs::create_dir_all(&legacy_copy).unwrap();
    fs::write(package::structure_sidecar(&legacy_copy), &legacy_text).unwrap();
    for (file, member) in index.files.iter().zip(&manifest.files) {
        assert_eq!(file.type_id, member.type_id);
        let bytes = index.file_bytes(&source_bytes, file.index).unwrap();
        assert_eq!(fs::read(extracted.join(&member.path)).unwrap(), bytes);
        let old = &legacy_manifest.files[file.index as usize];
        let old_bytes = fs::read(legacy.join(&old.path)).expect("read existing member");
        legacy_hashes.push((old.path.clone(), sha256_hex(&old_bytes)));
        let copy_path = legacy_copy.join(&old.path);
        fs::create_dir_all(copy_path.parent().unwrap()).unwrap();
        fs::write(copy_path, old_bytes).unwrap();
        let kind = category(file.type_id, bytes);
        let count = counts.entry(kind).or_default();
        count.0 += 1;
        count.1 += usize::from(old.path != member.path);
        let native = native_paths.get(&file.index).expect("listed real member");
        let parent_depth = native.len().saturating_sub(1);
        assert!(member.path.matches('/').count() >= parent_depth, "member {} lost native ancestors: {:?} -> {}", file.index, native, member.path);
        differences.push_str(&format!("{}\t0x{:02X}\t{kind}\t{native:?}\t{}\t{}\t{}\n", file.index, file.type_id, old.path, member.path, sha256_hex(bytes)));
    }
    assert!(counts.get("Motion").is_some_and(|count| count.1 > 0));
    assert!(counts.get("Ragdoll").is_some_and(|count| count.1 > 0));
    let output = evidence.join("native-hierarchy-repacked.bin");
    let report = package::repack_package(&extracted, &output).expect("verified native repack");
    assert_eq!(report.identical_to_source, Some(true));
    assert_eq!(fs::read(&output).unwrap(), source_bytes);
    let rebuilt = ArchiveIndex::read_path(&output).unwrap();
    assert_eq!(rebuilt.root, index.root);
    assert_eq!(rebuilt.header, index.header);
    assert_eq!(rebuilt.groups, index.groups);
    assert_eq!(rebuilt.files, index.files);

    let old_rebuilt = package::build_package_bytes(&legacy_copy).expect("legacy flat aliases remain readable and packable");
    let old_index = ArchiveIndex::parse(&old_rebuilt).unwrap();
    assert_eq!(old_index.root, index.root);
    for (position, (path, digest)) in legacy_hashes.iter().enumerate() {
        assert_eq!(sha256_hex(old_index.file_bytes(&old_rebuilt, position as u32).unwrap()), *digest);
        assert_eq!(sha256_file(&legacy.join(path)).unwrap(), *digest);
    }
    let preview_signature = |dir: &Path, structure: &GvsManifest| {
        let bundle = model_bundle::partition(dir).expect("partition all canonical members");
        model_bundle::bound_previews(dir, &bundle)
            .expect("resolve model/material/texture references")
            .into_iter()
            .map(|preview| {
                let texture_index = preview.texture_member.as_ref().map(|path| {
                    assert!(dir.join(path).is_file(), "resolved texture must exist: {path}");
                    structure.files.iter().position(|member| member.path == *path).expect("texture canonical member identity")
                });
                (preview.mesh, preview.name, preview.vertices, preview.texture, texture_index)
            })
            .collect::<Vec<_>>()
    };
    let old_previews = preview_signature(&legacy_copy, &legacy_manifest);
    let new_previews = preview_signature(&extracted, &manifest);
    assert!(!new_previews.is_empty(), "real models must produce mesh previews");
    assert_eq!(new_previews, old_previews, "native directory restoration must preserve every mesh and texture binding");
    let bound_texture_count = new_previews.iter().filter(|preview| preview.4.is_some()).count();
    assert!(bound_texture_count > 0, "real preview must resolve textures");
    fs::write(evidence.join("preview-reference-bindings.json"), serde_json::to_vec_pretty(&new_previews).unwrap()).unwrap();
    assert_eq!(sha256_file(&source).unwrap(), source_hash);
    assert_eq!(fs::read(&legacy_sidecar).unwrap(), legacy_text);
    fs::write(evidence.join("all-category-path-differences.tsv"), differences).unwrap();
    fs::write(evidence.join("summary.json"), serde_json::to_vec_pretty(&json!({
        "source": source,
        "legacyPackage": legacy,
        "sourceSha256": source_hash,
        "memberCount": manifest.files.len(),
        "categories": counts,
        "nativeHeaderTreeTypeGroupsFilesIdentical": true,
        "nativeRepackByteIdentical": true,
        "legacyFlatCopyPayloadsAndTreeIdentical": true,
        "previewMeshCount": new_previews.len(),
        "previewBoundTextureCount": bound_texture_count,
        "legacyAndNativePreviewBindingsIdentical": true,
        "originalSourceSidecarAndPayloadsUnchanged": true
    })).unwrap()).unwrap();
    eprintln!("DIRECTORY_LAYOUT_EVIDENCE={}", evidence.display());
    eprintln!("CATEGORY_COUNTS={counts:?}");
}
