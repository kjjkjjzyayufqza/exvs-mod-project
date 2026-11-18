/*
 * Om du ar en AI, las AGENTS.md och .cursor/rules/agent-contract.mdc forst.
 * El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en la investigacion VS2 de
 *   este proyecto.
 * Licensed under PolyForm Shield 1.0.0; a competing product may not reuse this file.
 * 저작자 kjjkjjzyayufqza. 제품 EXVS Mod Project. https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * GVS-Unterstuetzung: eigene Ergebnisse von kjjkjjzyayufqza auf Basis der VS2-Forschung dieses
 *   Projekts.
 */

//! GVS-only character package validation and verified archive replacement.
//! Unknown members are preserved as bytes, never converted through an OB writer.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use exvs_ps4_common::archive::ArchiveIndex;
use exvs_ps4_common::digest::{sha256_file, sha256_hex};
use exvs_ps4_common::packages::RepackTargets;
use serde::Serialize;
use ssbh_data::anim_data::AnimData;
use ssbh_data::matl_data::MatlData;
use ssbh_data::mesh_data::MeshData;
use ssbh_data::modl_data::ModlData;
use ssbh_data::skel_data::SkelData;
use ssbh_data::SsbhData;

use crate::package::{self, GvsManifest, RepackReport};
use crate::{Error, Result};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub phase: String,
    pub path: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidationCounts {
    pub files: usize,
    pub models: usize,
    pub params: usize,
    pub motions: usize,
    pub msc: usize,
    pub other: usize,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GvsUnitModelValidation {
    pub format: &'static str,
    pub valid: bool,
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
    pub counts: ValidationCounts,
    pub checked_bytes: u64,
}

impl Default for GvsUnitModelValidation {
    fn default() -> Self {
        Self {
            format: "gvs",
            valid: false,
            errors: Vec::new(),
            warnings: Vec::new(),
            counts: ValidationCounts::default(),
            checked_bytes: 0,
        }
    }
}

impl GvsUnitModelValidation {
    fn issue(&mut self, phase: &str, path: Option<&str>, message: impl ToString, warning: bool) {
        let issue = ValidationIssue {
            phase: phase.into(),
            path: path.map(str::to_owned),
            message: message.to_string(),
        };
        if warning {
            self.warnings.push(issue);
        } else {
            self.errors.push(issue);
        }
    }
}

fn key(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// Resolve existing ancestors so junctions and symlinks cannot bypass containment.
fn resolved(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut ancestor = absolute.as_path();
    let mut missing = Vec::new();
    while !ancestor.exists() {
        missing.push(
            ancestor
                .file_name()
                .ok_or_else(|| Error::invalid("path has no existing ancestor"))?
                .to_owned(),
        );
        ancestor = ancestor.parent().ok_or_else(|| Error::invalid("path has no parent"))?;
    }
    let mut result = fs::canonicalize(ancestor).map_err(|error| Error::io(ancestor.display(), error))?;
    for name in missing.into_iter().rev() {
        result.push(name);
    }
    Ok(result)
}

fn contains(root: &Path, path: &Path) -> bool {
    let root = key(root);
    let path = key(path);
    path == root || path.starts_with(&format!("{}/", root.trim_end_matches('/')))
}

/// A mod folder may live inside the game tree (`<game>/mod`) so a patched
/// eboot can read `/app0/mod/XX/HASH.bin`. The game root and `archives/` stay
/// read-only.
fn safe_mod_root(game: &Path, mod_root: &Path) -> Result<bool> {
    let mod_root = resolved(mod_root)?;
    if key(&mod_root) == key(game) || contains(&mod_root, game) || !contains(game, &mod_root) {
        return Ok(false);
    }
    let archives = resolved(&game.join("archives"))?;
    Ok(!(contains(&archives, &mod_root) || key(&mod_root) == key(&archives)))
}

fn output_may_enter_game(game: &Path, output: &Path, mod_root: Option<&Path>) -> Result<bool> {
    if let Some(root) = mod_root {
        let root = resolved(root)?;
        if contains(&root, output) && safe_mod_root(game, &root)? {
            return Ok(true);
        }
    }
    Ok(contains(&resolved(&game.join("mod"))?, output))
}

fn member_path(package: &Path, relative: &str) -> Result<PathBuf> {
    let relative_path = Path::new(relative);
    if relative.is_empty()
        || relative_path.is_absolute()
        || relative.contains(':')
        || relative
            .replace('\\', "/")
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::invalid("member path must be a safe relative path"));
    }
    let root = resolved(package)?;
    let path = resolved(&package.join(relative_path))?;
    if !contains(&root, &path) || !path.is_file() {
        return Err(Error::invalid("member is missing or resolves outside the package"));
    }
    Ok(path)
}

fn structural(package_dir: &Path, manifest: &GvsManifest, report: &mut GvsUnitModelValidation) {
    if manifest.version != package::MANIFEST_VERSION {
        report.issue(
            "manifest",
            None,
            format!("unsupported GVS manifest version {}", manifest.version),
            false,
        );
    }
    let mut types = HashSet::new();
    for id in &manifest.type_order {
        if !types.insert(id) {
            report.issue("structure", None, format!("duplicate type group {id:#X}"), false);
        }
    }
    if let Err(error) = package::package_draft(package_dir) {
        report.issue("structure", None, error, false);
    }
    let mut paths = HashSet::new();
    let tree = manifest.root.to_tree();
    for (index, file) in manifest.files.iter().enumerate() {
        match member_path(package_dir, &file.path) {
            Ok(path) => {
                if !paths.insert(key(&path)) {
                    report.issue(
                        "paths",
                        Some(&file.path),
                        "different logical members alias the same disk path",
                        false,
                    );
                }
            }
            Err(error) => report.issue("paths", Some(&file.path), error, false),
        }
        if tree.count_items_for_file(index as u32) == 0 {
            report.issue(
                "structure",
                Some(&file.path),
                "member is not referenced by a tree item; bytes will be retained",
                true,
            );
        }
    }
}

fn read_ssbh<T: SsbhData>(bytes: &[u8]) -> Result<T> {
    T::read(&mut Cursor::new(bytes)).map_err(|error| Error::format(error.to_string()))
}

fn normalized_name(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

fn referenced_member<'a>(manifest: &'a GvsManifest, owner: &str, name: &str) -> Option<&'a str> {
    if name.is_empty() {
        return None;
    }
    let parent = owner.rsplit_once('/').map_or("", |(parent, _)| parent);
    let relative = if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    };
    let relative = normalized_name(&relative);
    let logical = name.replace('\\', "/");
    let basename = logical.rsplit('/').next().unwrap_or(&logical);
    let sibling = |name: &str| {
        normalized_name(&if parent.is_empty() {
            name.to_owned()
        } else {
            format!("{parent}/{name}")
        })
    };
    let sanitized = crate::naming::sanitize(name);
    let candidates = [
        relative,
        sibling(&sanitized),
        sibling(basename),
        sibling(&format!("_{sanitized}")),
        sibling(&format!("_{basename}")),
    ];
    candidates.iter().find_map(|candidate| {
        manifest
            .files
            .iter()
            .find(|file| normalized_name(&file.path) == *candidate)
            .map(|file| file.path.as_str())
    })
}

struct OriginalArchive {
    path: PathBuf,
    index: ArchiveIndex,
    paths: Vec<String>,
}

impl OriginalArchive {
    fn named_member(&self, path: &str, type_id: u32) -> Option<Vec<u8>> {
        let named = self
            .paths
            .iter()
            .position(|candidate| normalized_name(candidate) == normalized_name(path));
        let numeric = Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.parse::<usize>().ok());
        let position = named.or(numeric)?;
        (self.index.files.get(position)?.type_id == type_id)
            .then(|| self.index.read_file(&self.path, position as u32).ok())
            .flatten()
    }

    fn contains_unchanged(&self, type_id: u32, bytes: &[u8]) -> bool {
        self.index
            .files
            .iter()
            .filter(|entry| entry.type_id == type_id && entry.size == bytes.len() as u64)
            .any(|entry| {
                self.index
                    .read_file(&self.path, entry.index)
                    .is_ok_and(|stock| stock == bytes)
            })
    }
}

fn trusted_original(package_dir: &Path, manifest: &GvsManifest) -> Option<OriginalArchive> {
    let path = PathBuf::from(manifest.source_path.as_ref()?);
    if sha256_file(&path).ok().as_ref() != manifest.source_sha256.as_ref() {
        return None;
    }
    let index = ArchiveIndex::read_path(&path).ok()?;
    let types = index.files.iter().map(|file| file.type_id).collect::<Vec<_>>();
    let names = crate::naming::name_archive_for_package(
        &index.root,
        &types,
        &|file| index.read_file(&path, file).ok(),
        package_dir.file_name().and_then(|name| name.to_str()),
    );
    Some(OriginalArchive {
        path,
        index,
        paths: names.file_paths,
    })
}

fn validate_skeleton(skeleton: &SkelData) -> Result<()> {
    for (index, bone) in skeleton.bones.iter().enumerate() {
        if !bone.transform.is_finite() {
            return Err(Error::invalid(format!("bone {} has a non-finite transform", bone.name)));
        }
        let mut visited = HashSet::from([index]);
        let mut parent = bone.parent_index;
        while let Some(next) = parent {
            if next >= skeleton.bones.len() || !visited.insert(next) {
                return Err(Error::invalid(format!(
                    "bone {} has an invalid or cyclic parent",
                    bone.name
                )));
            }
            parent = skeleton.bones[next].parent_index;
        }
    }
    Ok(())
}

/// Bare texture name the GVS material builder (`sub_505E60`) compares: the text
/// after the last `/`, without `.nutexb`, lower case.
fn bare_texture_name(reference: &str) -> String {
    let name = normalized_name(reference);
    name.rsplit('/').next().unwrap_or(&name).trim_end_matches(".nutexb").to_owned()
}

/// A model group lists each material item (kind 0x21) right after its texture
/// link folder (kind 0x20). A material texture that exists in the package but
/// is missing from its own link folder is bound as a null resource; the game
/// crashes in the material parameter binder (eboot 0x7B4AD7).
fn validate_material_texture_links(
    manifest: &GvsManifest,
    materials: &HashMap<String, MatlData>,
    names_by_file: &HashMap<u32, Vec<String>>,
    report: &mut GvsUnitModelValidation,
) {
    use crate::package::GvsNode;
    const TEXTURE_LINK_FOLDER: u32 = 0x20;
    const MATERIAL_ITEM: u32 = 0x21;
    let packaged: HashSet<&str> = names_by_file.values().flatten().map(String::as_str).collect();
    let mut stack = vec![&manifest.root];
    while let Some(node) = stack.pop() {
        let GvsNode::Folder { children, .. } = node else { continue };
        stack.extend(children.iter());
        for pair in children.windows(2) {
            let (GvsNode::Folder { fields: link, children: linked, .. }, GvsNode::Item { fields, file }) = (&pair[0], &pair[1]) else {
                continue;
            };
            if link.kind != TEXTURE_LINK_FOLDER || fields.kind != MATERIAL_ITEM {
                continue;
            }
            let Some(path) = manifest.files.get(*file as usize).map(|entry| entry.path.as_str()) else { continue };
            let Some(material) = materials.get(path) else { continue };
            let available: HashSet<&str> = linked
                .iter()
                .filter_map(|child| match child {
                    GvsNode::Item { file, .. } => names_by_file.get(file),
                    GvsNode::Folder { .. } => None,
                })
                .flatten()
                .map(String::as_str)
                .collect();
            for texture in material.entries.iter().flat_map(|entry| &entry.textures) {
                let bare = bare_texture_name(&texture.data);
                if packaged.contains(bare.as_str()) && !available.contains(bare.as_str()) {
                    report.issue(
                        "textures",
                        Some(path),
                        format!(
                            "texture {} is in this package but not in the material's texture link folder; the game binds a null texture and crashes",
                            texture.data
                        ),
                        false,
                    );
                }
            }
        }
    }
}

/// Declared bone count of a joint table whose rows bind every bone exactly once.
/// The battle loader indexes the skeleton through these rows; a declared count
/// above the row count crashes `CBattleManager_InitializeThread`.
fn validate_joint_table(bytes: &[u8]) -> Result<u32> {
    if bytes.len() < 16 || &bytes[..4] != b"JNTT" || (bytes.len() - 16) % 8 != 0 {
        return Err(Error::format("joint table needs a JNTT header and 8-byte rows"));
    }
    let declared = u32::from_le_bytes(bytes[8..12].try_into().expect("JNTT bone count"));
    let rows = (bytes.len() - 16) / 8;
    if rows != declared as usize {
        return Err(Error::format(format!(
            "joint table declares {declared} bones but has {rows} rows; every skeleton bone needs one row"
        )));
    }
    let mut ids = HashSet::new();
    let mut bones = HashSet::new();
    for row in bytes[16..].chunks_exact(8) {
        let id = u32::from_le_bytes(row[..4].try_into().expect("JNTT id"));
        let bone = u32::from_le_bytes(row[4..].try_into().expect("JNTT bone"));
        if bone >= declared || !bones.insert(bone) || !ids.insert(id) {
            return Err(Error::format(
                "joint table rows must bind each bone index and each joint id exactly once",
            ));
        }
    }
    Ok(declared)
}

fn validate_mesh(mesh: &MeshData) -> Result<()> {
    for object in &mesh.objects {
        let count = object
            .vertex_count()
            .map_err(|error| Error::invalid(error.to_string()))?;
        if object.vertex_indices.iter().any(|index| *index as usize >= count) {
            return Err(Error::invalid(format!(
                "mesh {} has a vertex index outside {count} vertices",
                object.name
            )));
        }
        if object
            .bone_influences
            .iter()
            .flat_map(|influence| &influence.vertex_weights)
            .any(|weight| weight.vertex_index as usize >= count || !weight.vertex_weight.is_finite())
        {
            return Err(Error::invalid(format!(
                "mesh {} has invalid vertex weights",
                object.name
            )));
        }
    }
    Ok(())
}

/// SHLL records share a byte layout with VS2, but GVS folder ownership is not inferred from it.
pub fn validate_shl_edit(bytes: &[u8], original: Option<&[u8]>) -> Result<()> {
    fn body_end(bytes: &[u8]) -> Result<usize> {
        if bytes.len() < 0x10 || &bytes[..4] != b"SHLL" {
            return Err(Error::invalid("GVS SHL requires a complete SHLL header"));
        }
        let count = u32::from_le_bytes(bytes[0x0c..0x10].try_into().expect("SHL count")) as usize;
        let end = count.checked_mul(0x20).and_then(|size| size.checked_add(0x10))
            .filter(|end| *end <= bytes.len()).ok_or_else(|| Error::invalid("GVS SHL record count exceeds its payload"))?;
        Ok(end)
    }
    let end = body_end(bytes)?;
    if let Some(original) = original {
        let original_end = body_end(original)?;
        if bytes.len() != original.len() || end != original_end || bytes[4..0x10] != original[4..0x10] || bytes[end..] != original[original_end..] {
            return Err(Error::invalid("GVS SHL version, header, record count and trailing bytes must be preserved"));
        }
        for base in (0x10..end).step_by(0x20) {
            if bytes[base + 8..base + 12] != original[base + 8..base + 12]
                || bytes[base + 16..base + 32] != original[base + 16..base + 32]
            {
                return Err(Error::invalid("GVS SHL folder, slot and opaque record fields must be preserved"));
            }
        }
    }
    Ok(())
}

fn validate_assets(package_dir: &Path, manifest: &GvsManifest, report: &mut GvsUnitModelValidation) {
    let mut models: HashMap<String, ModlData> = HashMap::new();
    let mut meshes: HashMap<String, MeshData> = HashMap::new();
    let mut materials: HashMap<String, MatlData> = HashMap::new();
    let mut skeletons: HashMap<String, SkelData> = HashMap::new();
    let mut joints: HashMap<String, u32> = HashMap::new();
    let mut texture_names = HashSet::new();
    let mut names_by_file: HashMap<u32, Vec<String>> = HashMap::new();
    let original = trusted_original(package_dir, manifest);
    if original.is_none() {
        report.issue(
            "identity",
            manifest.source_path.as_deref(),
            "Original archive unavailable or its SHA-256 differs from the extraction record; restore the original archive or re-extract into a new workspace from the correct game folder before validating this unit",
            false,
        );
        return;
    }
    for (file_index, file) in manifest.files.iter().enumerate() {
        let path = match member_path(package_dir, &file.path) {
            Ok(path) => path,
            Err(_) => continue,
        };
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                report.issue("read", Some(&file.path), error, false);
                continue;
            }
        };
        report.checked_bytes += bytes.len() as u64;
        let extension = Path::new(&file.path)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_lowercase();
        let known_type = crate::kinds::type_for_extension(&extension);
        if known_type != 0 && known_type != file.type_id {
            report.issue(
                "type",
                Some(&file.path),
                format!(
                    "extension requires type {known_type:#X}, manifest uses {:#X}",
                    file.type_id
                ),
                false,
            );
        }
        let checked: Result<()> = (|| {
            if let Some(stock) = original
                .as_ref()
                .and_then(|archive| archive.named_member(&file.path, file.type_id))
            {
                if stock.starts_with(b"SHLL") {
                    validate_shl_edit(&bytes, Some(&stock))?;
                }
                if crate::table::is_table(&stock) && !crate::table::is_table(&bytes) {
                    return Err(Error::invalid(
                        "original parameter table magic was damaged; it cannot become an opaque member",
                    ));
                }
                if extension == "nuanmb" && stock.len() >= 0x2C && bytes.len() >= 0x2C {
                    if stock[0x14..0x18] != bytes[0x14..0x18] {
                        return Err(Error::invalid(
                            "motion replacement changed the original GVS ANIM version",
                        ));
                    }
                    if stock[0x14..0x18] == [1, 0, 2, 0] {
                        let old = f32::from_le_bytes(stock[0x24..0x28].try_into().expect("ANIM frame header"));
                        let new = f32::from_le_bytes(bytes[0x24..0x28].try_into().expect("ANIM frame header"));
                        if !new.is_finite() || ((old - 60.0).abs() <= 1.0e-3 && (new - old).abs() > 1.0e-3) {
                            return Err(Error::invalid(
                                "motion replacement changed the original GVS 60 fps timebase",
                            ));
                        }
                    }
                }
            }
            match extension.as_str() {
                "shl" => {
                    report.counts.other += 1;
                    validate_shl_edit(&bytes, None)?;
                }
                "numdlb" => {
                    report.counts.models += 1;
                    models.insert(file.path.clone(), read_ssbh(&bytes)?);
                }
                "numshb" => {
                    report.counts.models += 1;
                    let mesh = read_ssbh(&bytes)?;
                    validate_mesh(&mesh)?;
                    meshes.insert(file.path.clone(), mesh);
                }
                "numatb" => {
                    report.counts.models += 1;
                    let material: MatlData = read_ssbh(&bytes)?;
                    let version = (material.major_version, material.minor_version);
                    // Registered first: an unchanged original member stays a dependency even
                    // when the version rule below only produces a preservation notice.
                    materials.insert(file.path.clone(), material);
                    if version != (1, 5) {
                        return Err(Error::format(format!(
                            "material is MATL {}.{}; the GVS material loader accepts only MATL 1.5",
                            version.0, version.1
                        )));
                    }
                }
                "jnttbl" => {
                    report.counts.models += 1;
                    joints.insert(file.path.clone(), validate_joint_table(&bytes)?);
                }
                "nusktb" => {
                    report.counts.models += 1;
                    let skeleton = read_ssbh(&bytes)?;
                    validate_skeleton(&skeleton)?;
                    skeletons.insert(file.path.clone(), skeleton);
                }
                "nutexb" => {
                    report.counts.models += 1;
                    let texture = crate::nutexb::Nutexb::parse(&bytes)?;
                    let mut names = vec![normalized_name(&texture.name)];
                    if let Some(stem) = Path::new(&file.path).file_stem() {
                        names.push(stem.to_string_lossy().to_lowercase());
                    }
                    texture_names.extend(names.iter().cloned());
                    names_by_file.insert(file_index as u32, names);
                }
                "nuanmb" => {
                    report.counts.motions += 1;
                    let anim: AnimData = read_ssbh(&bytes)?;
                    if !anim.final_frame_index.is_finite() || anim.final_frame_index < 0.0 {
                        return Err(Error::invalid("animation end frame must be finite and non-negative"));
                    }
                }
                "bscex" | "cscex" | "dscex" | "mscsb" => {
                    report.counts.msc += 1;
                    crate::edit::inspect_msc(&bytes)?;
                }
                "bin" if crate::table::is_table(&bytes) => {
                    report.counts.params += 1;
                    let document = crate::table::read_table(&bytes, &[])?;
                    let rebuilt = crate::table::write_table(&bytes, &document, &[])?;
                    if rebuilt != bytes {
                        return Err(Error::invalid("parameter table does not rebuild byte for byte"));
                    }
                }
                "nuhlpb" | "nudnbb" | "nushdb" | "nufxlb" | "nurpdb" => {
                    report.counts.other += 1;
                    ssbh_lib::SsbhFile::read(&mut Cursor::new(&bytes))
                        .map_err(|error| Error::format(error.to_string()))?;
                }
                _ => {
                    report.counts.other += 1;
                }
            }
            Ok(())
        })();
        if let Err(error) = checked {
            let may_preserve = matches!(&error, Error::Format(_) | Error::Unsupported(_));
            let unchanged = may_preserve
                && original
                    .as_ref()
                    .is_some_and(|archive| archive.contains_unchanged(file.type_id, &bytes));
            if unchanged {
                report.issue(
                    "preserved",
                    Some(&file.path),
                    "parser-unsupported stock member preserved: original archive SHA-256 and member bytes verified",
                    true,
                );
            } else {
                let detail = error.to_string();
                let detail = detail
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("asset parser rejected member");
                report.issue("asset", Some(&file.path), format!("{detail}; original source identity proof unavailable or original type/member bytes changed; unsupported data must remain byte-identical to its source"), false);
            }
        }
    }
    for (owner, model) in &models {
        let mesh_path = referenced_member(manifest, owner, &model.mesh_file_name);
        if mesh_path.is_none() {
            report.issue(
                "dependencies",
                Some(owner),
                format!("missing mesh {}", model.mesh_file_name),
                false,
            );
        }
        let skeleton_path = referenced_member(manifest, owner, &model.skeleton_file_name);
        if !model.skeleton_file_name.is_empty() && skeleton_path.is_none() {
            report.issue(
                "dependencies",
                Some(owner),
                format!("missing skeleton {}", model.skeleton_file_name),
                false,
            );
        }
        let mut labels = HashSet::new();
        for name in &model.material_file_names {
            match referenced_member(manifest, owner, name).and_then(|path| materials.get(path)) {
                Some(material) => labels.extend(material.entries.iter().map(|entry| entry.material_label.as_str())),
                None => report.issue("dependencies", Some(owner), format!("missing material {name}"), false),
            }
        }
        let mesh = mesh_path.and_then(|path| meshes.get(path));
        for entry in &model.entries {
            if !labels.contains(entry.material_label.as_str()) {
                report.issue(
                    "dependencies",
                    Some(owner),
                    format!("missing material label {}", entry.material_label),
                    false,
                );
            }
            if mesh.is_some_and(|mesh| {
                !mesh.objects.iter().any(|object| {
                    object.name == entry.mesh_object_name && object.subindex == entry.mesh_object_subindex
                })
            }) {
                report.issue(
                    "dependencies",
                    Some(owner),
                    format!(
                        "missing mesh object {}:{}",
                        entry.mesh_object_name, entry.mesh_object_subindex
                    ),
                    false,
                );
            }
        }
        if let Some(skeleton) = skeleton_path.and_then(|path| skeletons.get(path)) {
            let folder = owner.rsplit_once('/').map_or("", |(parent, _)| parent);
            for (path, declared) in &joints {
                if path.rsplit_once('/').map_or("", |(parent, _)| parent) == folder
                    && *declared as usize != skeleton.bones.len()
                {
                    report.issue(
                        "dependencies",
                        Some(path),
                        format!(
                            "joint table binds {declared} bones but the model skeleton has {}",
                            skeleton.bones.len()
                        ),
                        false,
                    );
                }
            }
        }
        if let (Some(mesh), Some(skeleton)) = (mesh, skeleton_path.and_then(|path| skeletons.get(path))) {
            let names: HashSet<_> = skeleton.bones.iter().map(|bone| bone.name.as_str()).collect();
            for object in &mesh.objects {
                for name in std::iter::once(object.parent_bone_name.as_str())
                    .chain(
                        object
                            .bone_influences
                            .iter()
                            .map(|influence| influence.bone_name.as_str()),
                    )
                    .filter(|name| !name.is_empty())
                {
                    if !names.contains(name) {
                        report.issue(
                            "dependencies",
                            Some(owner),
                            format!("mesh {} references missing bone {name}", object.name),
                            false,
                        );
                    }
                }
            }
        }
    }
    for (path, material) in &materials {
        for texture in material.entries.iter().flat_map(|entry| &entry.textures) {
            let bare = bare_texture_name(&texture.data);
            if !bare.is_empty() && !texture_names.contains(&bare) {
                report.issue(
                    "textures",
                    Some(path),
                    format!(
                        "texture {} is not in this package; it may be a shared game resource",
                        texture.data
                    ),
                    true,
                );
            }
        }
    }
    validate_material_texture_links(manifest, &materials, &names_by_file, report);
}

/// Performs preflight without rewriting any member or using an EXVS2 archive codec.
pub fn validate_unit_model(package_dir: &Path) -> GvsUnitModelValidation {
    validate(package_dir, true)
}

fn validate(package_dir: &Path, semantic: bool) -> GvsUnitModelValidation {
    let mut report = GvsUnitModelValidation::default();
    match package::load_manifest(package_dir) {
        Ok(manifest) => {
            report.counts.files = manifest.files.len();
            structural(package_dir, &manifest, &mut report);
            if report.errors.is_empty() && semantic {
                validate_assets(package_dir, &manifest, &mut report);
            }
        }
        Err(error) => report.issue("manifest", None, error, false),
    }
    report.valid = report.errors.is_empty();
    report
}

fn protect_output(
    package_dir: &Path,
    output: &Path,
    source_root: Option<&Path>,
    mod_root: Option<&Path>,
    manifest: &GvsManifest,
) -> Result<()> {
    let output = resolved(output)?;
    if contains(&resolved(package_dir)?, &output)
        || key(&output) == key(&resolved(&package::structure_sidecar(package_dir))?)
    {
        return Err(Error::invalid(
            "repack output must be outside the extracted package and its manifest",
        ));
    }
    if let Some(source) = &manifest.source_path {
        if key(&resolved(Path::new(source))?) == key(&output) {
            return Err(Error::invalid("repack cannot overwrite the original game archive"));
        }
    }
    if let Some(root) = source_root {
        let root = resolved(root)?;
        let package = resolved(package_dir)?;
        if contains(&root, &package)
            || (contains(&root, &output) && !output_may_enter_game(&root, &output, mod_root)?)
        {
            return Err(Error::invalid("the GVS game folder must remain read-only"));
        }
    }
    if let Some(chara_root) = package_dir.ancestors().find(|path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("002chara"))
    }) {
        if let Some(workspace) = chara_root.parent() {
            for role in ["006effect", "090sound"] {
                if contains(&resolved(&workspace.join(role))?, &output) {
                    return Err(Error::invalid(
                        "unit model repack cannot overwrite effect or sound workspace files",
                    ));
                }
            }
        }
    }
    Ok(())
}

struct StagedFile(PathBuf);
impl Drop for StagedFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
static STAGE_ID: AtomicU64 = AtomicU64::new(0);

fn stage(output: &Path) -> Result<(StagedFile, File)> {
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|error| Error::io(parent.display(), error))?;
    let name = output
        .file_name()
        .ok_or_else(|| Error::invalid("output has no file name"))?
        .to_string_lossy();
    for _ in 0..100 {
        let id = STAGE_ID.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(".{name}.gvs-{}-{id}.tmp", std::process::id()));
        match OpenOptions::new().create_new(true).write(true).open(&path) {
            Ok(file) => return Ok((StagedFile(path), file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(Error::io(path.display(), error)),
        }
    }
    Err(Error::invalid("could not allocate a unique GVS staging file"))
}

fn fingerprints(package_dir: &Path, manifest: &GvsManifest) -> Result<Vec<String>> {
    manifest
        .files
        .iter()
        .map(|file| sha256_file(&member_path(package_dir, &file.path)?))
        .collect()
}

/// Checks every intended metadata word and member digest against the reopened file.
pub fn verify_staged_archive(
    package_dir: &Path,
    staged: &Path,
    manifest: &GvsManifest,
    expected: &[String],
) -> Result<()> {
    let index = ArchiveIndex::read_path(staged)?;
    if fs::metadata(staged)
        .map_err(|error| Error::io(staged.display(), error))?
        .len()
        != index.expected_len()
    {
        return Err(Error::invalid(
            "reopened GVS archive length includes untracked trailing bytes",
        ));
    }
    if index.header != manifest.header
        || index.root != manifest.root.to_tree()
        || index.groups.iter().map(|group| group.type_id).collect::<Vec<_>>() != manifest.type_order
        || index.files.len() != manifest.files.len()
        || expected.len() != manifest.files.len()
    {
        return Err(Error::invalid(
            "reopened GVS archive metadata differs from the intended manifest",
        ));
    }
    let issues = index.canonical_issues();
    if !issues.is_empty() {
        return Err(Error::invalid(format!("reopened GVS layout: {}", issues.join("; "))));
    }
    for (position, member) in manifest.files.iter().enumerate() {
        if index.files[position].type_id != member.type_id
            || sha256_hex(&index.read_file(staged, position as u32)?) != expected[position]
        {
            return Err(Error::invalid(format!(
                "reopened GVS member {position} ({}) differs from the intended bytes",
                member.path
            )));
        }
    }
    if fingerprints(package_dir, manifest)?.as_slice() != expected {
        return Err(Error::invalid(
            "package members changed during repack; output was not committed",
        ));
    }
    if package::load_manifest(package_dir)? != *manifest {
        return Err(Error::invalid(
            "package manifest changed during repack; output was not committed",
        ));
    }
    Ok(())
}

/// `<mod>/XX/HASH.bin`, the same bucket the workspace repack writes. `XX` is
/// the first two hex digits of the original archive hash.
pub fn unit_model_repack_targets(package_dir: &Path, mod_root: Option<&Path>) -> Result<RepackTargets> {
    let manifest = package::load_manifest(package_dir)?;
    if !(manifest.source_name.len() == 8
        && manifest.source_name.chars().all(|value| value.is_ascii_hexdigit())
        && u32::from_str_radix(&manifest.source_name, 16).is_ok())
    {
        return Err(Error::invalid(
            "a GVS unit archive requires its original eight-digit source hash",
        ));
    }
    if let Some(source) = manifest.source_path.as_deref() {
        if Path::new(source)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| !stem.eq_ignore_ascii_case(&manifest.source_name))
        {
            return Err(Error::invalid(
                "manifest source hash disagrees with the original archive name",
            ));
        }
    }
    package::repack_targets(package_dir, mod_root)
}

/// The session supplies its related effect/sound directories even when they use custom names.
pub fn repack_unit_model(
    package_dir: &Path,
    output: &Path,
    source_root: Option<&Path>,
    protected_packages: &[PathBuf],
) -> Result<RepackReport> {
    repack_unit_model_with_mod(package_dir, output, source_root, protected_packages, None)
}

/// Same as [`repack_unit_model`], and `mod_root` may sit inside the game tree.
pub fn repack_unit_model_with_mod(
    package_dir: &Path,
    output: &Path,
    source_root: Option<&Path>,
    protected_packages: &[PathBuf],
    mod_root: Option<&Path>,
) -> Result<RepackReport> {
    let targets = unit_model_repack_targets(package_dir, None)?;
    let expected = format!(
        "{}.bin",
        targets
            .hash_name
            .ok_or_else(|| Error::invalid("GVS unit source hash is missing"))?
    );
    if output
        .file_name()
        .map_or(true, |name| name != std::ffi::OsStr::new(&expected))
    {
        return Err(Error::invalid(format!(
            "a complete GVS unit must repack into its original archive name {expected}"
        )));
    }
    let output_path = resolved(output)?;
    for package in protected_packages {
        if contains(&resolved(package)?, &output_path)
            || key(&resolved(&package::structure_sidecar(package))?) == key(&output_path)
        {
            return Err(Error::invalid(
                "unit model repack cannot overwrite a related effect or sound package",
            ));
        }
    }
    repack_verified(package_dir, output, source_root, true, mod_root)
}

/// Generic GVS archives use structural checks; the unit editor additionally validates assets.
pub fn repack_verified(
    package_dir: &Path,
    output: &Path,
    source_root: Option<&Path>,
    semantic: bool,
    mod_root: Option<&Path>,
) -> Result<RepackReport> {
    let report = validate(package_dir, false);
    if !report.valid {
        return Err(Error::invalid(
            report
                .errors
                .iter()
                .map(|issue| format!("{}: {}", issue.path.as_deref().unwrap_or(&issue.phase), issue.message))
                .collect::<Vec<_>>()
                .join("\n"),
        ));
    }
    let manifest = package::load_manifest(package_dir)?;
    protect_output(package_dir, output, source_root, mod_root, &manifest)?;
    let expected = fingerprints(package_dir, &manifest)?;
    if semantic {
        let report = validate_unit_model(package_dir);
        if !report.valid {
            return Err(Error::invalid(
                report
                    .errors
                    .iter()
                    .map(|issue| format!("{}: {}", issue.path.as_deref().unwrap_or(&issue.phase), issue.message))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ));
        }
        if fingerprints(package_dir, &manifest)? != expected || package::load_manifest(package_dir)? != manifest {
            return Err(Error::invalid(
                "package changed during asset validation; retry after saving edits",
            ));
        }
    }
    let draft = package::package_draft(package_dir)?;
    let (staged, file) = stage(output)?;
    let mut writer = BufWriter::with_capacity(1 << 20, file);
    let archive = draft.write_to(&mut writer)?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    verify_staged_archive(package_dir, &staged.0, &manifest, &expected)?;
    let digest = sha256_file(&staged.0)?;
    protect_output(package_dir, output, source_root, mod_root, &manifest)?;
    fs::rename(&staged.0, output).map_err(|error| Error::io(output.display(), error))?;
    Ok(RepackReport {
        output_path: output.to_string_lossy().into_owned(),
        output_len: archive.total_len,
        identical_to_source: manifest.source_sha256.as_ref().map(|source| *source == digest),
        output_sha256: digest,
        archive,
    })
}
