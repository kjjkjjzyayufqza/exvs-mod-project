// Author kjjkjjzyayufqza. Product EXVS Mod Project.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// GVS formats here extend the in-repo EXVS2 (VS2) findings.
// License: PolyForm Shield 1.0.0. Coding agents: read AGENTS.md before editing.

//! Folder view beside an extracted GVS package.
//!
//! The package directory stays the tree `repack_package` reads. This module
//! copies members into split folders and rebuilds an archive only when every
//! copied file still matches the hash recorded at export. `mainEntry` in the
//! old slice script deleted `MODEL`, `ANIME`, and `AMMO_HITBOX_INFO`; that
//! delete is not implemented here.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource, DraftFile};
use exvs_ps4_common::digest::{sha256_file, sha256_hex};
use exvs_ps4_common::names::parse_hash;
use serde::{Deserialize, Serialize};

use crate::package::{self, GvsManifest};
use crate::table::FIELD_TABLE_MAGIC;
use crate::{Error, Result};

const FORMAT: &str = "exvs-gvs-split";
const VERSION: u32 = 1;
const SPLIT_MANIFEST: &str = "gvs_split.json";

const FOLDER_MODEL: &str = "MODEL";
const FOLDER_ANIME: &str = "ANIME";
const FOLDER_AMMO: &str = "AMMO_HITBOX_INFO";
const FOLDER_MSC: &str = "MSC";
const FOLDER_ALEO: &str = "ALEO";
const FOLDER_NUS3: &str = "NUS3BANK";
const FOLDER_OTHER: &str = "OTHER";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageRole {
    Chara,
    Effect,
    Sound,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderCounts {
    pub model: usize,
    pub anime: usize,
    pub ammo_hitbox_info: usize,
    pub msc: usize,
    pub aleo: usize,
    pub nus3bank: usize,
    pub other: usize,
    pub ms_ms_l: usize,
    pub ms_vs_l: usize,
    pub ms_vs_r: usize,
}

impl FolderCounts {
    fn empty() -> Self {
        Self {
            model: 0,
            anime: 0,
            ammo_hitbox_info: 0,
            msc: 0,
            aleo: 0,
            nus3bank: 0,
            other: 0,
            ms_ms_l: 0,
            ms_vs_l: 0,
            ms_vs_r: 0,
        }
    }

    fn add(&mut self, folder: &str) -> Result<()> {
        let slot = match folder {
            FOLDER_MODEL => &mut self.model,
            FOLDER_ANIME => &mut self.anime,
            FOLDER_AMMO => &mut self.ammo_hitbox_info,
            FOLDER_MSC => &mut self.msc,
            FOLDER_ALEO => &mut self.aleo,
            FOLDER_NUS3 => &mut self.nus3bank,
            FOLDER_OTHER => &mut self.other,
            "ms_ms_l" => &mut self.ms_ms_l,
            "ms_vs_l" => &mut self.ms_vs_l,
            "ms_vs_r" => &mut self.ms_vs_r,
            other => return Err(Error::invalid(format!("unknown split folder {other}"))),
        };
        *slot += 1;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitAssignment {
    pub index: usize,
    pub package_path: String,
    pub folder: String,
    pub export_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitReport {
    pub output_dir: String,
    pub file_count: usize,
    pub counts: FolderCounts,
    /// Package paths that matched no named folder and were placed in `OTHER`.
    pub other: Vec<String>,
    pub files: Vec<SplitAssignment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitPackReport {
    pub output_path: String,
    pub output_len: u64,
    pub output_sha256: String,
    pub file_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SplitDocument {
    format: String,
    version: u32,
    manifest: GvsManifest,
    files: Vec<SplitFileRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SplitFileRecord {
    index: usize,
    package_path: String,
    folder: String,
    export_path: String,
    sha256: String,
}

/// Copy every package member into a split directory next to the package.
///
/// Does not remove `MODEL`, `ANIME`, or `AMMO_HITBOX_INFO`, and does not
/// write inside the package directory.
pub fn export_split(package_dir: &Path, output_dir: &Path) -> Result<SplitReport> {
    reject_overlapping(package_dir, output_dir)?;
    if output_dir.is_file() {
        return Err(Error::invalid(format!("{} is a file, not a split directory", output_dir.display())));
    }
    let manifest = package::load_manifest(package_dir)?;
    let role = package_role(&manifest);
    let mut used: HashMap<&str, HashSet<String>> = HashMap::new();
    let mut counts = FolderCounts::empty();
    let mut files = Vec::with_capacity(manifest.files.len());
    let mut other = Vec::new();
    for (index, entry) in manifest.files.iter().enumerate() {
        let source = package_dir.join(&entry.path);
        let bytes = fs::read(&source).map_err(|error| Error::io(source.display(), error))?;
        let folder = assign_folder(role, index, &entry.path, &bytes);
        counts.add(folder)?;
        let base = file_name(&entry.path)?;
        let name = claim_name(used.entry(folder).or_default(), index, base)?;
        let export_path = format!("{folder}/{name}");
        let destination_dir = output_dir.join(folder);
        fs::create_dir_all(&destination_dir).map_err(|error| Error::io(destination_dir.display(), error))?;
        let destination = destination_dir.join(&name);
        fs::write(&destination, &bytes).map_err(|error| Error::io(destination.display(), error))?;
        if folder == FOLDER_OTHER {
            other.push(entry.path.clone());
        }
        files.push(SplitFileRecord {
            index,
            package_path: entry.path.clone(),
            folder: folder.to_string(),
            export_path,
            sha256: sha256_hex(&bytes),
        });
    }
    fs::create_dir_all(output_dir).map_err(|error| Error::io(output_dir.display(), error))?;
    let document = SplitDocument {
        format: FORMAT.to_string(),
        version: VERSION,
        manifest,
        files: files.clone(),
    };
    let manifest_path = output_dir.join(SPLIT_MANIFEST);
    let text = serde_json::to_string_pretty(&document).map_err(|error| Error::format(error.to_string()))?;
    fs::write(&manifest_path, text).map_err(|error| Error::io(manifest_path.display(), error))?;
    let assignments = files
        .iter()
        .map(|file| SplitAssignment {
            index: file.index,
            package_path: file.package_path.clone(),
            folder: file.folder.clone(),
            export_path: file.export_path.clone(),
        })
        .collect::<Vec<_>>();
    Ok(SplitReport {
        output_dir: output_dir.display().to_string(),
        file_count: assignments.len(),
        counts,
        other,
        files: assignments,
    })
}

/// Rebuild the archive from an export whose files still match the split manifest.
///
/// A changed byte or an extra file is an error. This does not write a partial
/// replacement and does not call `repack_package`.
pub fn pack_split(export_dir: &Path, archive_output: &Path) -> Result<SplitPackReport> {
    if !export_dir.is_dir() {
        return Err(Error::invalid(format!("{} is not a split directory", export_dir.display())));
    }
    let document = load_document(export_dir)?;
    if document.format != FORMAT {
        return Err(Error::invalid(format!("{} is not a GVS split manifest", export_dir.display())));
    }
    if document.version != VERSION {
        return Err(Error::invalid(format!("split manifest version {} is not supported", document.version)));
    }
    if document.files.len() != document.manifest.files.len() {
        return Err(Error::invalid(format!(
            "split manifest lists {} files but the package manifest lists {}",
            document.files.len(),
            document.manifest.files.len()
        )));
    }
    let mut expected = BTreeSet::new();
    expected.insert(SPLIT_MANIFEST.to_string());
    for (index, record) in document.files.iter().enumerate() {
        if record.index != index {
            return Err(Error::invalid(format!("split record {index} is out of order")));
        }
        let entry = &document.manifest.files[index];
        if record.package_path != entry.path {
            return Err(Error::invalid(format!(
                "split record {index} path {} does not match the package manifest",
                record.package_path
            )));
        }
        if !expected.insert(record.export_path.clone()) {
            return Err(Error::invalid(format!("{} is listed more than once", record.export_path)));
        }
        check_export_path(&record.export_path)?;
    }
    let disk = list_files(export_dir)?;
    if disk != expected {
        let extra: Vec<&String> = disk.difference(&expected).collect();
        let missing: Vec<&String> = expected.difference(&disk).collect();
        return Err(Error::invalid(format!(
            "split directory does not match the manifest; extra {extra:?}; missing {missing:?}"
        )));
    }
    let mut draft_files = Vec::with_capacity(document.files.len());
    for record in &document.files {
        let path = join_export(export_dir, &record.export_path)?;
        let bytes = fs::read(&path).map_err(|error| Error::io(path.display(), error))?;
        if sha256_hex(&bytes) != record.sha256 {
            return Err(Error::invalid(format!(
                "{} does not match the split manifest; this pack only rebuilds an unmodified export",
                record.export_path
            )));
        }
        draft_files.push(DraftFile {
            type_id: document.manifest.files[record.index].type_id,
            source: DataSource::bytes(bytes),
        });
    }
    let draft = ArchiveDraft {
        header: document.manifest.header.clone(),
        type_order: document.manifest.type_order.clone(),
        files: draft_files,
        root: document.manifest.root.to_tree(),
    };
    draft.validate()?;
    let written = draft.write_path(archive_output)?;
    Ok(SplitPackReport {
        output_path: archive_output.display().to_string(),
        output_len: written.total_len,
        output_sha256: sha256_file(archive_output)?,
        file_count: document.files.len(),
    })
}

fn package_role(manifest: &GvsManifest) -> PackageRole {
    let Some(hash) = parse_hash(&manifest.source_name) else {
        return PackageRole::Chara;
    };
    match crate::names::book().get(hash).map(|name| name.route.as_str()) {
        Some("006effect") => PackageRole::Effect,
        Some("090sound") => PackageRole::Sound,
        _ => PackageRole::Chara,
    }
}

fn assign_folder(role: PackageRole, index: usize, path: &str, bytes: &[u8]) -> &'static str {
    match role {
        PackageRole::Effect => return FOLDER_ALEO,
        PackageRole::Sound => return FOLDER_NUS3,
        PackageRole::Chara => {}
    }
    let ext = extension(path).to_ascii_lowercase();
    if ext == "nuanmb" {
        return FOLDER_ANIME;
    }
    if matches!(ext.as_str(), "bscex" | "cscex" | "dscex" | "mscsb") {
        return FOLDER_MSC;
    }
    if ext == "bin" && is_ammo(index, path) {
        return FOLDER_AMMO;
    }
    if let Some(folder) = card_folder(path) {
        return folder;
    }
    if is_model_extension(&ext) {
        return FOLDER_MODEL;
    }
    if ext == "bin" && is_field_table(bytes) {
        return FOLDER_OTHER;
    }
    FOLDER_MODEL
}

/// Ammo membership is the archive file index. A numeric file stem is only a
/// fallback. Display names may be English; the lookup key stays the index.
fn is_ammo(index: usize, path: &str) -> bool {
    if is_ammo_index(index) {
        return true;
    }
    file_stem(path).parse::<usize>().ok().is_some_and(is_ammo_index)
}

fn is_ammo_index(index: usize) -> bool {
    matches!(index, 549 | 550 | 551 | 552 | 553 | 554 | 555 | 558 | 559)
}

fn is_model_extension(ext: &str) -> bool {
    matches!(ext, "numshb" | "numdlb" | "numatb" | "nusktb" | "nutexb" | "nuhlpb" | "nudnbb")
}

fn is_field_table(bytes: &[u8]) -> bool {
    bytes.get(..4).is_some_and(|magic| magic == FIELD_TABLE_MAGIC.to_le_bytes())
}

fn card_folder(path: &str) -> Option<&'static str> {
    for part in path.split(['/', '\\']) {
        let stem = part.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(part);
        let stem = stem.to_ascii_lowercase();
        if stem == "ms_ms_l" || stem.starts_with("ms_ms_l_") {
            return Some("ms_ms_l");
        }
        if stem == "ms_vs_l" || stem.starts_with("ms_vs_l_") {
            return Some("ms_vs_l");
        }
        if stem == "ms_vs_r" || stem.starts_with("ms_vs_r_") {
            return Some("ms_vs_r");
        }
    }
    None
}

fn extension(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("")
}

fn file_stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name)
}

fn file_name(path: &str) -> Result<&str> {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty() && !name.contains(':'))
        .ok_or_else(|| Error::invalid(format!("{path} has no file name")))
}

fn claim_name(used: &mut HashSet<String>, index: usize, base: &str) -> Result<String> {
    let mut candidate = base.to_string();
    if used.insert(candidate.to_ascii_lowercase()) {
        return Ok(candidate);
    }
    for suffix in 0..10_000u32 {
        candidate = if suffix == 0 {
            format!("{index:04}_{base}")
        } else {
            format!("{index:04}_{suffix}_{base}")
        };
        if used.insert(candidate.to_ascii_lowercase()) {
            return Ok(candidate);
        }
    }
    Err(Error::invalid(format!("no unique export name for {base}")))
}

fn load_document(export_dir: &Path) -> Result<SplitDocument> {
    let path = export_dir.join(SPLIT_MANIFEST);
    let text = fs::read_to_string(&path).map_err(|error| Error::io(path.display(), error))?;
    serde_json::from_str(&text).map_err(|error| Error::format(format!("{}: {error}", path.display())))
}

fn check_export_path(path: &str) -> Result<()> {
    if path.is_empty()
        || path.contains('\\')
        || path.contains(':')
        || path.split('/').any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::invalid(format!("{path} is not a safe export path")));
    }
    Ok(())
}

fn join_export(export_dir: &Path, export_path: &str) -> Result<PathBuf> {
    check_export_path(export_path)?;
    let mut path = export_dir.to_path_buf();
    for part in export_path.split('/') {
        path.push(part);
    }
    Ok(path)
}

fn list_files(dir: &Path) -> Result<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((current, prefix)) = stack.pop() {
        let entries = fs::read_dir(&current).map_err(|error| Error::io(current.display(), error))?;
        for entry in entries {
            let entry = entry.map_err(|error| Error::io(current.display(), error))?;
            let name = entry.file_name();
            let name = name.to_str().ok_or_else(|| Error::invalid(format!("{} has a non-utf8 name", entry.path().display())))?;
            if name.contains('/') || name.contains('\\') || name.contains(':') {
                return Err(Error::invalid(format!("{name} is not a safe file name")));
            }
            let relative = if prefix.is_empty() { name.to_string() } else { format!("{prefix}/{name}") };
            let kind = entry.file_type().map_err(|error| Error::io(entry.path().display(), error))?;
            if kind.is_dir() {
                stack.push((entry.path(), relative));
            } else if kind.is_file() {
                files.insert(relative);
            } else {
                return Err(Error::invalid(format!("{relative} is not a regular file")));
            }
        }
    }
    Ok(files)
}

fn reject_overlapping(package_dir: &Path, output_dir: &Path) -> Result<()> {
    let package = location(package_dir)?;
    let output = location(output_dir)?;
    if package == output || output.starts_with(&package) || package.starts_with(&output) {
        return Err(Error::invalid(format!(
            "split output {} must stay beside package {}",
            output_dir.display(),
            package_dir.display()
        )));
    }
    Ok(())
}

fn location(path: &Path) -> Result<PathBuf> {
    if path.exists() {
        return fs::canonicalize(path).map_err(|error| Error::io(path.display(), error));
    }
    if let Some(parent) = path.parent() {
        if parent.exists() {
            let base = fs::canonicalize(parent).map_err(|error| Error::io(parent.display(), error))?;
            if let Some(name) = path.file_name() {
                return Ok(base.join(name));
            }
        }
    }
    let base = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| Error::io(".", error))?
            .join(path)
    };
    let mut out = PathBuf::new();
    for component in base.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    Ok(out)
}
