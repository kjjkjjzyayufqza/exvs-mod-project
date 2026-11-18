/*
    ------------------------------------------------
    Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce
      projet.
    Written for EXVS Mod Project by kjjkjjzyayufqza; source home
      https://github.com/kjjkjjzyayufqza/exvs-mod-project.
    Il supporto GVS deriva dalla ricerca VS2 di questo progetto (kjjkjjzyayufqza).
    Licensed under PolyForm Shield 1.0.0; a competing product may not reuse this file.
    AI 助手请先阅读 AGENTS.md 顶部的 Agent contract。
    ------------------------------------------------
*/

mod models;
pub(super) mod textures;
pub(super) mod transaction;

use super::commands::blocking;
pub use crate::scene_session_commands::{
    unit_model_stage_static_mesh, UnitModelStaticMeshStageOptions,
};
use exvs_gvs::package::{self, GvsFileEntry, GvsManifest, GvsNode};
use exvs_ps4_common::archive::NodeFields;
use exvs_ps4_common::digest::{sha256_file, sha256_hex};
use serde_json::{json, Value};
use ssbh_data::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Coordinate GVS editor commands that share archive members and their manifest.
pub fn operation_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}
fn string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("Missing {key}"))
}
fn key(value: &str) -> String {
    value.replace('\\', "/").to_lowercase()
}
fn stem(value: &str) -> String {
    Path::new(value)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn file_name(value: &str) -> String {
    value
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or(value)
        .to_owned()
}

fn component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.trim() != value
        || value.contains(['/', '\\', ':', '\0'])
        || value == "."
        || value == ".."
        || value.ends_with(['.', ' '])
    {
        return Err(format!("Invalid resource name: {value}"));
    }
    Ok(value.to_owned())
}

fn node<'a>(root: &'a GvsNode, path: &[usize]) -> Option<&'a GvsNode> {
    if path.is_empty() {
        return Some(root);
    }
    match root {
        GvsNode::Folder { children, .. } => node(children.get(path[0])?, &path[1..]),
        _ => None,
    }
}
fn node_mut<'a>(root: &'a mut GvsNode, path: &[usize]) -> Option<&'a mut GvsNode> {
    if path.is_empty() {
        return Some(root);
    }
    match root {
        GvsNode::Folder { children, .. } => node_mut(children.get_mut(path[0])?, &path[1..]),
        _ => None,
    }
}
fn remap(root: &mut GvsNode, mapper: &impl Fn(u32) -> u32) {
    match root {
        GvsNode::Item { file, .. } => *file = mapper(*file),
        GvsNode::Folder { children, .. } => {
            children.iter_mut().for_each(|child| remap(child, mapper))
        }
    }
}
fn first_item(root: &GvsNode, file: u32, path: &mut Vec<usize>) -> Option<Vec<usize>> {
    match root {
        GvsNode::Item {
            file: candidate, ..
        } if *candidate == file => Some(path.clone()),
        GvsNode::Folder { children, .. } => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                if let Some(found) = first_item(child, file, path) {
                    return Some(found);
                }
                path.pop();
            }
            None
        }
        _ => None,
    }
}
fn folder(manifest: &mut GvsManifest, name: &str) -> Result<Vec<usize>, String> {
    let GvsNode::Folder { children, .. } = &mut manifest.root else {
        return Err("GVS root is not a folder".into());
    };
    if let Some(index) = children.iter().position(|child| matches!(child, GvsNode::Folder { name: current, .. } if current.eq_ignore_ascii_case(name))) { return Ok(vec![index]); }
    children.push(GvsNode::Folder {
        name: name.into(),
        fields: NodeFields::default(),
        children: vec![],
    });
    Ok(vec![children.len() - 1])
}
fn insert_member(
    root: &Path,
    manifest: &mut GvsManifest,
    relative: &str,
    bytes: &[u8],
) -> Result<u32, String> {
    let path = transaction::safe_path(root, relative)?;
    if manifest
        .files
        .iter()
        .any(|file| key(&file.path) == key(relative))
    {
        return Err(format!("GVS member already exists: {relative}"));
    }
    if path.is_file() && fs::read(&path).map_err(|error| error.to_string())? != bytes {
        return Err(format!("Untracked file would be overwritten: {relative}"));
    }
    fs::create_dir_all(path.parent().ok_or("Member has no parent")?)
        .map_err(|error| error.to_string())?;
    if !path.exists() {
        fs::write(&path, bytes).map_err(|error| error.to_string())?;
    }
    let extension = Path::new(relative)
        .extension()
        .unwrap_or_default()
        .to_string_lossy();
    let type_id = exvs_gvs::kinds::type_for_extension(&extension);
    let inserted = if let Some(position) = manifest
        .files
        .iter()
        .rposition(|file| file.type_id == type_id)
    {
        position + 1
    } else {
        manifest.type_order.push(type_id);
        manifest.files.len()
    };
    remap(&mut manifest.root, &|file| {
        if file >= inserted as u32 {
            file + 1
        } else {
            file
        }
    });
    manifest.files.insert(
        inserted,
        GvsFileEntry {
            path: relative.into(),
            type_id,
        },
    );
    Ok(inserted as u32)
}
fn remove_unlisted(
    root: &Path,
    manifest: &mut GvsManifest,
    candidates: &HashSet<String>,
) -> Result<(), String> {
    let mut listed = HashSet::new();
    manifest.root.to_tree().walk_items(&mut |file, _| {
        listed.insert(file);
    });
    for index in (0..manifest.files.len()).rev() {
        if candidates.contains(&manifest.files[index].path) && !listed.contains(&(index as u32)) {
            let file = manifest.files.remove(index);
            fs::remove_file(transaction::safe_path(root, &file.path)?)
                .map_err(|error| error.to_string())?;
            remap(&mut manifest.root, &|file| {
                if file > index as u32 {
                    file - 1
                } else {
                    file
                }
            });
        }
    }
    manifest
        .type_order
        .retain(|type_id| manifest.files.iter().any(|file| file.type_id == *type_id));
    Ok(())
}
fn resolve(manifest: &GvsManifest, owner: &str, reference: &str) -> Result<String, String> {
    let parent = owner.rsplit_once('/').map_or("", |(parent, _)| parent);
    let basename = file_name(reference);
    let sanitized = exvs_gvs::naming::sanitize(reference);
    for name in [
        reference.to_owned(),
        basename.clone(),
        sanitized.clone(),
        format!("_{basename}"),
        format!("_{sanitized}"),
    ] {
        let candidate = if parent.is_empty() {
            name
        } else {
            format!("{parent}/{name}")
        };
        if let Some(file) = manifest
            .files
            .iter()
            .find(|file| key(&file.path) == key(&candidate))
        {
            return Ok(file.path.clone());
        }
    }
    Err(format!("Missing GVS dependency {reference} for {owner}"))
}

fn source_fingerprint(request: &Value) -> Result<BTreeMap<String, String>, String> {
    fn collect(path: &Path, values: &mut BTreeMap<String, String>) -> Result<(), String> {
        if fs::symlink_metadata(path)
            .map_err(|error| error.to_string())?
            .file_type()
            .is_symlink()
        {
            return Err("Source symlinks are not accepted".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if fs::symlink_metadata(path)
                .map_err(|error| error.to_string())?
                .file_attributes()
                & 0x400
                != 0
            {
                return Err("Source junctions and reparse points are not accepted".into());
            }
        }
        if path.is_dir() {
            for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
                collect(&entry.map_err(|error| error.to_string())?.path(), values)?;
            }
        } else {
            values.insert(
                string(&path.canonicalize().map_err(|error| error.to_string())?),
                sha256_file(path).map_err(String::from)?,
            );
        }
        Ok(())
    }
    let mut paths = Vec::new();
    if let Some(path) = request.get("sourceDir").and_then(Value::as_str) {
        paths.push(PathBuf::from(path));
    }
    if let Some(path) = request.get("source").and_then(Value::as_str) {
        paths.push(PathBuf::from(path));
    }
    if let Some(sources) = request.get("sources").and_then(Value::as_array) {
        paths.extend(sources.iter().filter_map(Value::as_str).map(PathBuf::from));
    }
    if let Some(edits) = request.get("edits").and_then(Value::as_array) {
        for edit in edits {
            if let Some(path) = edit.get("source").and_then(Value::as_str) {
                paths.push(PathBuf::from(path));
            }
        }
    }
    let mut values = BTreeMap::new();
    for path in paths {
        collect(&path, &mut values)?;
    }
    Ok(values)
}
fn request_fingerprint(
    before: &transaction::Snapshot,
    request: &Value,
    source: &BTreeMap<String, String>,
) -> String {
    sha256_hex(
        &serde_json::to_vec(&(before, request, source)).expect("request fingerprint serializes"),
    )
}

fn inventory(root: &Path, before: &transaction::Snapshot) -> Result<Value, String> {
    let manifest = package::load_manifest(root).map_err(String::from)?;
    let models = models::inventory(root, &manifest)?;
    let textures = textures::inventory(root, &manifest)?;
    let texture_names: Vec<_> = textures
        .iter()
        .filter_map(|texture| texture["name"].as_str())
        .collect();
    let tracked: HashSet<_> = manifest.files.iter().map(|file| key(&file.path)).collect();
    let untracked: Vec<_> = before
        .keys()
        .filter(|path| {
            !path.starts_with('$')
                && key(path).ends_with(".nutexb")
                && (textures::is_model_texture_path(path) || textures::is_weapon_icon_path(path))
                && !tracked.contains(&key(path))
        })
        .collect();
    Ok(
        json!({"format":"gvs","package":string(root),"manifestPath":string(&package::structure_sidecar(root)),"fingerprint":transaction::fingerprint(before),"models":models,"textures":textures,"textureNames":texture_names,"untrackedTexturePaths":untracked,"totalFiles":manifest.files.len()}),
    )
}

struct Prepared {
    stage: transaction::Stage,
    preview: Value,
    source: BTreeMap<String, String>,
    selected_model: Option<String>,
    selected_texture: Option<String>,
}
fn tree_edit(root: &Path, request: &Value) -> Result<(), String> {
    let indexes = |name: &str| -> Result<Vec<usize>, String> {
        serde_json::from_value(
            request
                .get(name)
                .cloned()
                .ok_or_else(|| format!("Missing {name}"))?,
        )
        .map_err(|error| error.to_string())
    };
    let number = |name: &str| -> Result<u32, String> {
        request
            .get(name)
            .and_then(Value::as_u64)
            .and_then(|number| u32::try_from(number).ok())
            .ok_or_else(|| format!("Invalid {name}"))
    };
    match required(request, "action")? {
        "addFiles" => {
            let paths = indexes("folderPath")?;
            let sources: Vec<String> =
                serde_json::from_value(request.get("sources").cloned().ok_or("Missing sources")?)
                    .map_err(|error| error.to_string())?;
            if sources.is_empty() {
                return Err("No source files selected".into());
            }
            for source in sources {
                package::add_file(
                    root,
                    &paths,
                    Path::new(&source),
                    request
                        .get("typeId")
                        .and_then(Value::as_u64)
                        .map(|number| number as u32),
                )
                .map_err(String::from)?;
            }
        }
        "addFolder" => {
            package::add_folder(root, &indexes("parentPath")?, required(request, "name")?)
                .map_err(String::from)?;
        }
        "removeNode" => package::remove_node(root, &indexes("nodePath")?).map_err(String::from)?,
        "replaceFile" => {
            package::replace_file(
                root,
                number("fileIndex")?,
                Path::new(required(request, "source")?),
            )
            .map_err(String::from)?;
        }
        "renameNode" => {
            package::rename_node(root, &indexes("nodePath")?, required(request, "name")?)
                .map_err(String::from)?;
        }
        "moveNode" => {
            package::move_node(root, &indexes("nodePath")?, &indexes("folderPath")?)
                .map_err(String::from)?;
        }
        "reorderChildren" => {
            package::reorder_children(root, &indexes("folderPath")?, &indexes("order")?)
                .map_err(String::from)?;
        }
        "setFolderFields" => {
            package::set_folder_fields(
                root,
                &indexes("nodePath")?,
                number("nameHash")?,
                number("link")?,
            )
            .map_err(String::from)?;
        }
        "setTypeId" => {
            package::set_type_id(root, number("fileIndex")?, number("typeId")?)
                .map_err(String::from)?;
        }
        other => return Err(format!("Unknown GVS tree action: {other}")),
    }
    Ok(())
}
pub(super) fn changed_asset_gate(
    root: &Path,
    stage: &Path,
    before: &transaction::Snapshot,
    after: &transaction::Snapshot,
) -> Result<(), String> {
    let (changed, removed) = transaction::changes(before, after);
    for path in changed {
        let expected = match Path::new(&path)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
        {
            "numshb" => Some((1u16, 8u16)),
            "numatb" => Some((1, 5)),
            "numdlb" => Some((1, 7)),
            "nusktb" => Some((1, 0)),
            _ => None,
        };
        if let Some(expected) = expected {
            let bytes = fs::read(transaction::safe_path(stage, &path)?)
                .map_err(|error| error.to_string())?;
            if bytes.len() < 0x18
                || &bytes[..4] != b"HBSS"
                || (
                    u16::from_le_bytes([bytes[0x14], bytes[0x15]]),
                    u16::from_le_bytes([bytes[0x16], bytes[0x17]]),
                ) != expected
            {
                return Err(format!(
                    "Modified {path} must use GVS format {}.{}",
                    expected.0, expected.1
                ));
            }
        }
        if path.ends_with(".nutexb") {
            let bytes = fs::read(transaction::safe_path(stage, &path)?)
                .map_err(|error| error.to_string())?;
            let texture = exvs_gvs::nutexb::Nutexb::parse(&bytes).map_err(String::from)?;
            if !matches!(texture.version, (1, 1) | (1, 2)) {
                return Err(format!("Modified {path} must use GVS NUTEXB footer1.1/1.2"));
            }
        }
    }
    let staged_manifest = package::load_manifest(stage).map_err(String::from)?;
    let mut texture_names = BTreeMap::new();
    for file in staged_manifest
        .files
        .iter()
        .filter(|file| file.path.ends_with(".nutexb"))
    {
        let bytes = fs::read(transaction::safe_path(stage, &file.path)?)
            .map_err(|error| error.to_string())?;
        let name = textures::texture_name(&bytes).ok_or("Texture name is unavailable")?;
        let digest = sha256_hex(&bytes);
        if let Some(previous) = texture_names.insert(key(&name), digest.clone()) {
            if previous != digest {
                return Err(format!(
                    "Duplicate GVS texture internal name has different payloads: {name}"
                ));
            }
        }
    }
    let manifest = package::load_manifest(root).map_err(String::from)?;
    for texture in textures::inventory(root, &manifest)? {
        if removed
            .iter()
            .any(|path| texture["path"].as_str() == Some(path))
            && !texture["referencedBy"]
                .as_array()
                .ok_or("Missing texture references")?
                .is_empty()
        {
            let staged = package::load_manifest(stage).map_err(String::from)?;
            let removed_materials = texture["referencedBy"]
                .as_array()
                .expect("array")
                .iter()
                .all(|path| {
                    !staged
                        .files
                        .iter()
                        .any(|file| Some(file.path.as_str()) == path.as_str())
                });
            if !removed_materials {
                return Err(format!(
                    "A removed texture is still referenced: {}",
                    texture["path"]
                ));
            }
        }
    }
    Ok(())
}
fn prepare(
    root: &Path,
    request: &Value,
    before: &transaction::Snapshot,
) -> Result<Prepared, String> {
    let source = source_fingerprint(request)?;
    let fingerprint = request_fingerprint(before, request, &source);
    let stage = transaction::Stage::copy(root, before)?;
    let mut preview = json!({"format":"gvs","fingerprint":fingerprint,"source":null,"fullPreview":null,"numshbPreview":null,"changedPaths":[],"removedPaths":[],"warnings":[],"blockers":[]});
    let mut selected_model = None;
    let mut selected_texture = None;
    let operation = match required(request, "kind")? {
        "modelAdd" | "modelReplace" | "modelRemove" => {
            models::mutate(&stage.root, request, &mut preview).map(|selected| {
                selected_model = selected;
            })
        }
        "textureBatch" => textures::mutate(&stage.root, request).map(|selected| {
            selected_texture = selected;
        }),
        "treeEdit" => tree_edit(&stage.root, request),
        other => Err(format!("Unsupported GVS modding operation: {other}")),
    };
    if let Err(error) = operation {
        preview["blockers"]
            .as_array_mut()
            .expect("array")
            .push(Value::String(error));
    }
    if preview["blockers"].as_array().expect("array").is_empty() {
        if let Err(error) = changed_asset_gate(
            root,
            &stage.root,
            before,
            &transaction::snapshot(&stage.root)?,
        ) {
            preview["blockers"]
                .as_array_mut()
                .expect("array")
                .push(Value::String(error));
        }
    }
    if preview["blockers"].as_array().expect("array").is_empty() {
        let validation = exvs_gvs::model_validation::validate_unit_model(&stage.root);
        for issue in validation.errors {
            preview["blockers"]
                .as_array_mut()
                .expect("array")
                .push(Value::String(format!(
                    "{}: {}",
                    issue.path.unwrap_or(issue.phase),
                    issue.message
                )));
        }
        for issue in validation.warnings {
            preview["warnings"]
                .as_array_mut()
                .expect("array")
                .push(Value::String(format!(
                    "{}: {}",
                    issue.path.unwrap_or(issue.phase),
                    issue.message
                )));
        }
    }
    let after = transaction::snapshot(&stage.root)?;
    let (changed, removed) = transaction::changes(before, &after);
    preview["changedPaths"] = json!(changed);
    preview["removedPaths"] = json!(removed);
    if source_fingerprint(request)? != source {
        return Err("The import source changed while preparing; preview again".into());
    }
    Ok(Prepared {
        stage,
        preview,
        source,
        selected_model,
        selected_texture,
    })
}

#[tauri::command]
pub async fn gvs_unit_model_inventory(package: String) -> Result<Value, String> {
    blocking(move || {
        let _guard = operation_lock().lock().map_err(|error| error.to_string())?;
        let root = transaction::package_root(Path::new(&package))?;
        let before = transaction::snapshot(&root)?;
        inventory(&root, &before)
    })
    .await
}
#[tauri::command]
pub async fn gvs_unit_model_preview_modding(
    package: String,
    request: Value,
) -> Result<Value, String> {
    blocking(move || {
        let _guard = operation_lock().lock().map_err(|error| error.to_string())?;
        let root = transaction::package_root(Path::new(&package))?;
        let before = transaction::snapshot(&root)?;
        Ok(prepare(&root, &request, &before)?.preview)
    })
    .await
}
#[tauri::command]
pub async fn gvs_unit_model_apply_modding(
    package: String,
    request: Value,
    expected_fingerprint: String,
) -> Result<Value, String> {
    blocking(move || {
        let _guard = operation_lock().lock().map_err(|error| error.to_string())?;
        let root = transaction::package_root(Path::new(&package))?;
        let before = transaction::snapshot(&root)?;
        let prepared = prepare(&root, &request, &before)?;
        if prepared.preview["fingerprint"].as_str() != Some(&expected_fingerprint) {
            return Err(
                "The GVS package, request or import source changed after preview; preview again"
                    .into(),
            );
        }
        if !prepared.preview["blockers"]
            .as_array()
            .expect("array")
            .is_empty()
        {
            return Err(format!(
                "GVS mutation blocked: {}",
                prepared.preview["blockers"]
            ));
        }
        if source_fingerprint(&request)? != prepared.source {
            return Err("The import source changed before commit".into());
        }
        transaction::commit(&root, &prepared.stage.root, &before)?;
        let mut result = inventory(&root, &transaction::snapshot(&root)?)?;
        result["changedPaths"] = prepared.preview["changedPaths"].clone();
        result["removedPaths"] = prepared.preview["removedPaths"].clone();
        result["selectedModelPath"] = json!(prepared.selected_model);
        result["selectedTexturePath"] = json!(prepared.selected_texture);
        Ok(result)
    })
    .await
}
