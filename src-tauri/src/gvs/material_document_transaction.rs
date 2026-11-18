//! Atomic native material and texture-link saves for EXVS Mod Project by kjjkjjzyayufqza.

use super::commands::blocking;
use super::model_preview::{self, GvsAssetType, GvsModelDocument};
use super::unit_model_modding::{self, textures, transaction};
use crate::ssbh_preview::preview_path_to_frontend;
use exvs_gvs::package::{self, GvsManifest, GvsNode};
use exvs_ps4_common::digest::sha256_hex;
use serde::Deserialize;
use serde_json::Value;
use ssbh_data::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GvsMaterialDocumentWrite {
    pub path: String,
    pub document: Value,
}

fn texture_key(value: &str) -> String {
    value
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase()
        .trim_end_matches(".nutexb")
        .to_owned()
}

fn texture_members(
    root: &Path,
    manifest: &GvsManifest,
) -> Result<BTreeMap<String, Option<u32>>, String> {
    let mut members = BTreeMap::new();
    let mut digests = BTreeMap::new();
    for (index, file) in manifest.files.iter().enumerate() {
        if file.type_id != exvs_gvs::kinds::type_for_extension("nutexb") {
            continue;
        }
        let bytes = fs::read(transaction::safe_path(root, &file.path)?)
            .map_err(|error| error.to_string())?;
        let name = textures::texture_name(&bytes)
            .ok_or_else(|| format!("Texture name is unavailable: {}", file.path))?;
        let digest = sha256_hex(&bytes);
        for name in [texture_key(&file.path), texture_key(&name)] {
            if digests
                .insert(name.clone(), digest.clone())
                .is_some_and(|previous| previous != digest)
            {
                members.insert(name, None);
                continue;
            }
            // Identical payloads may be shared by more than one native group.
            members.entry(name).or_insert(Some(index as u32));
        }
    }
    Ok(members)
}

fn sync_links(
    node: &mut GvsNode,
    targets: &BTreeMap<u32, Vec<u32>>,
    found: &mut HashSet<u32>,
) -> Result<(), String> {
    let GvsNode::Folder { children, .. } = node else {
        return Ok(());
    };
    for position in 0..children.len() {
        let GvsNode::Item { file, .. } = &children[position] else {
            continue;
        };
        let material = *file;
        let Some(textures) = targets.get(&material) else {
            continue;
        };
        let link_position = position
            .checked_sub(1)
            .ok_or("Native material has no texture link folder")?;
        let GvsNode::Folder {
            fields,
            children: old,
            ..
        } = &mut children[link_position]
        else {
            return Err("Native material texture link is not a folder".into());
        };
        if fields.kind != 0x20 {
            return Err("Native material texture link has an unexpected kind".into());
        }
        let next = textures
            .iter()
            .map(|index| {
                let fields = old
                    .iter()
                    .find_map(|node| match node {
                        GvsNode::Item { fields, file } if file == index => Some(*fields),
                        _ => None,
                    })
                    .or_else(|| {
                        old.iter().find_map(|node| match node {
                            GvsNode::Item { fields, .. } => Some(*fields),
                            _ => None,
                        })
                    })
                    .unwrap_or_default();
                GvsNode::Item {
                    fields,
                    file: *index,
                }
            })
            .collect();
        *old = next;
        found.insert(material);
    }
    for child in children {
        sync_links(child, targets, found)?;
    }
    Ok(())
}

pub(super) fn write_material_documents(
    package: &Path,
    r#type: GvsAssetType,
    documents: Vec<GvsMaterialDocumentWrite>,
) -> Result<Vec<GvsModelDocument>, String> {
    if documents.is_empty() {
        return Err("GVS material batch is empty".into());
    }
    let _guard = unit_model_modding::operation_lock()
        .lock()
        .map_err(|error| error.to_string())?;
    let root = transaction::package_root(package)?;
    let before = transaction::snapshot(&root)?;
    let mut manifest = package::load_manifest(&root).map_err(String::from)?;
    let mut seen = HashSet::new();
    let mut requests = Vec::new();
    for request in documents {
        let path = model_preview::document_path(&root, Path::new(&request.path))?;
        let index = manifest
            .files
            .iter()
            .position(|file| {
                transaction::safe_path(&root, &file.path)
                    .is_ok_and(|member| member.canonicalize().is_ok_and(|member| member == path))
            })
            .ok_or("Material is not a GVS manifest member")?;
        let file = &manifest.files[index];
        if file.type_id != exvs_gvs::kinds::type_for_extension("numatb")
            || !path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("numatb"))
        {
            return Err("GVS material batch only accepts NUMATB manifest members".into());
        }
        if !seen.insert(index as u32) {
            return Err("GVS material batch contains a duplicate member".into());
        }
        let original = MatlData::from_file(&path).map_err(|error| error.to_string())?;
        if (original.major_version, original.minor_version) != (1, 5) {
            return Err("GVS material documents require native MATL 1.5".into());
        }
        requests.push((
            index as u32,
            path,
            file.path.clone(),
            original,
            request.document,
        ));
    }
    let stage = transaction::Stage::copy(&root, &before)?;
    let members = texture_members(&stage.root, &manifest)?;
    let mut targets = BTreeMap::new();
    let mut saved = Vec::new();
    for (index, path, relative, original, document) in requests {
        let staged = transaction::safe_path(&stage.root, &relative)?;
        let encoded = model_preview::write_document(&staged, document)?;
        let material: MatlData =
            serde_json::from_value(encoded.clone()).map_err(|error| error.to_string())?;
        let previous: HashSet<_> = textures::references(&original).into_iter().collect();
        let mut links = Vec::new();
        for reference in textures::references(&material) {
            match members.get(&reference) {
                Some(Some(index)) => {
                    if !links.contains(index) {
                        links.push(*index);
                    }
                }
                Some(None) => {
                    return Err(format!(
                        "GVS texture reference has conflicting payloads: {reference}"
                    ))
                }
                None if !previous.contains(&reference) => {
                    return Err(format!("Required GVS texture is missing: {reference}"))
                }
                None => {}
            }
            // Existing unresolved references belong to external/shared game resources.
            // They remain in MATL without inventing a local package member.
        }
        targets.insert(index, links);
        saved.push(GvsModelDocument {
            r#type,
            path: preview_path_to_frontend(&path),
            document: encoded,
        });
    }
    let mut found = HashSet::new();
    sync_links(&mut manifest.root, &targets, &mut found)?;
    if found.len() != targets.len() {
        return Err("A material member has no native texture link in the GVS tree".into());
    }
    package::save_manifest(&stage.root, &manifest).map_err(String::from)?;
    unit_model_modding::changed_asset_gate(
        &root,
        &stage.root,
        &before,
        &transaction::snapshot(&stage.root)?,
    )?;
    let validation = exvs_gvs::model_validation::validate_unit_model(&stage.root);
    if !validation.errors.is_empty() {
        return Err(format!(
            "GVS material save blocked: {}",
            validation
                .errors
                .into_iter()
                .map(|issue| {
                    format!("{}: {}", issue.path.unwrap_or(issue.phase), issue.message)
                })
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    transaction::commit(&root, &stage.root, &before)?;
    Ok(saved)
}

#[tauri::command]
pub async fn gvs_write_material_documents(
    package: String,
    r#type: GvsAssetType,
    documents: Vec<GvsMaterialDocumentWrite>,
) -> Result<Vec<GvsModelDocument>, String> {
    blocking(move || write_material_documents(Path::new(&package), r#type, documents)).await
}
