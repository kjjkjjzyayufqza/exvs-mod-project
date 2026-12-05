//! Repair legacy character control filenames without changing native file indices.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;

use crate::format::effect_project::has_effect_project_schema;
use crate::format::param_bin_format::read_param_binary;
use crate::format::shl::parse_shl;
use crate::format::vernier_table::parse_vernier_table;

static CONTROL_REPAIR: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlNameRepairPreview {
    pub file_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlNameRepairResult {
    pub file_count: usize,
    pub backup_directory: String,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum ControlKind {
    Shell,
    Vernier,
    Effect,
}

struct ControlFile {
    path: PathBuf,
    url: String,
    stem: String,
    row: usize,
    member_index: i64,
    label: ControlKind,
    content_kind: Option<ControlKind>,
    bytes: Vec<u8>,
}

pub struct ControlNameRepairPlan {
    manifest_path: PathBuf,
    manifest_bytes: Vec<u8>,
    new_manifest: Vec<u8>,
    files: Vec<ControlFile>,
    moves: Vec<(usize, usize)>,
}

impl ControlNameRepairPlan {
    pub fn file_count(&self) -> usize {
        self.moves.len()
    }

    /// Replace each destination atomically and commit the manifest last.
    /// Each replacement must leave its destination unchanged on error.
    pub fn apply(
        &self,
        mut replace: impl FnMut(&Path, &[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.moves.is_empty() {
            return Ok(());
        }

        let mut replaced = Vec::with_capacity(self.moves.len());
        let result = (|| {
            for &(source, target) in &self.moves {
                let target = &self.files[target];
                replace(&target.path, &self.files[source].bytes)?;
                replaced.push(target);
            }
            replace(&self.manifest_path, &self.new_manifest)
        })();

        if let Err(error) = result {
            let rollback_errors: Vec<_> = replaced
                .into_iter()
                .rev()
                .filter_map(|file| replace(&file.path, &file.bytes).err())
                .collect();
            if !rollback_errors.is_empty() {
                return Err(format!(
                    "{error}; rollback failed: {}",
                    rollback_errors.join("; ")
                ));
            }
            return Err(error);
        }
        Ok(())
    }

    fn originals(&self) -> impl Iterator<Item = (&Path, &[u8])> {
        std::iter::once((self.manifest_path.as_path(), self.manifest_bytes.as_slice())).chain(
            self.moves.iter().map(|&(source, _)| {
                let file = &self.files[source];
                (file.path.as_path(), file.bytes.as_slice())
            }),
        )
    }
}

fn pack_name(structure_path: &Path) -> Result<&str, String> {
    structure_path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix("_structure.json"))
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            format!(
                "Expected a unit-model *_structure.json: {}",
                structure_path.display()
            )
        })
}

fn label_kind(filename: &str) -> Option<(ControlKind, &str)> {
    let (stem, extension) = filename.rsplit_once('.')?;
    let (kind, suffix) = if extension.eq_ignore_ascii_case("shl") {
        (ControlKind::Shell, stem.strip_prefix("shell_")?)
    } else if extension.eq_ignore_ascii_case("bin") || extension.eq_ignore_ascii_case("vgsht2") {
        if let Some(suffix) = stem.strip_prefix("vernier_table_") {
            (ControlKind::Vernier, suffix)
        } else {
            (ControlKind::Effect, stem.strip_prefix("effect_project_")?)
        }
    } else {
        return None;
    };
    (!suffix.is_empty()).then_some((kind, suffix))
}

fn classify_control(bytes: &[u8]) -> Option<ControlKind> {
    if bytes.starts_with(b"SHLL") {
        return parse_shl(bytes).ok().map(|_| ControlKind::Shell);
    }
    if parse_vernier_table(bytes).is_ok() {
        return Some(ControlKind::Vernier);
    }
    let table = read_param_binary(bytes).ok()?;
    has_effect_project_schema(&table.field_specs).then_some(ControlKind::Effect)
}

fn relative_pack_member(url: &str, pack_name: &str) -> Result<PathBuf, String> {
    let mut segments = url.split(['/', '\\']).peekable();
    if segments.peek() == Some(&".") {
        segments.next();
    }
    let parts: Vec<_> = segments.collect();
    let valid = parts.len() >= 2
        && parts[0].eq_ignore_ascii_case(pack_name)
        && parts.iter().all(|part| {
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !part.contains(':')
                && !part.chars().any(char::is_control)
        });
    if !valid {
        return Err(format!(
            "Control file path is outside the selected pack: {url}"
        ));
    }
    Ok(parts.into_iter().collect())
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_ascii_lowercase()
}

fn url_key(url: &str) -> String {
    let key = url.replace('\\', "/");
    key.trim_start_matches("./").to_ascii_lowercase()
}

fn canonical_control_moves(
    files: &[ControlFile],
    groups: HashMap<(String, String), Vec<usize>>,
) -> Result<Vec<(usize, usize)>, String> {
    let mut moves = Vec::new();
    for group in groups.into_values() {
        if !group.iter().any(|&index| {
            let f = &files[index];
            f.content_kind.is_some_and(|actual| actual != f.label)
        }) {
            continue;
        }

        let mut labels = HashMap::new();
        let mut payloads = HashSet::new();
        for &index in &group {
            let f = &files[index];
            let Some(actual) = f.content_kind else {
                return Err(format!(
                    "Cannot identify control payload {}",
                    f.path.display()
                ));
            };
            if labels.insert(f.label, index).is_some() || !payloads.insert(actual) {
                return Err(format!(
                    "Ambiguous sibling control files at {}",
                    f.path.display()
                ));
            }
        }
        for source in group {
            let f = &files[source];
            let target = labels
                .get(&f.content_kind.expect("validated payload kind"))
                .ok_or_else(|| {
                    format!(
                        "No matching sibling control filename for {}",
                        f.path.display()
                    )
                })?;
            if source != *target {
                moves.push((source, *target));
            }
        }
    }
    moves.sort_unstable();
    Ok(moves)
}

pub fn plan_unit_model_control_repair(
    structure_path: &Path,
    original_structure: &[u8],
    mut read_payload: impl FnMut(&Path) -> Result<Vec<u8>, String>,
) -> Result<ControlNameRepairPlan, String> {
    let pack_name = pack_name(structure_path)?;
    let parent = structure_path.parent().unwrap_or_else(|| Path::new("."));
    let bytes = original_structure
        .strip_prefix(&[0xEF, 0xBB, 0xBF])
        .unwrap_or(original_structure);
    let mut document: Value = serde_json::from_slice(bytes)
        .map_err(|error| format!("Read {}: {error}", structure_path.display()))?;
    if document["Magic"].as_u64() != Some(10) {
        return Err("Expected an EXVS character structure with Magic 10".to_string());
    }
    let registry = document["SubFileData"]
        .as_array_mut()
        .ok_or_else(|| "Missing SubFileData".to_string())?;

    let mut member_indices = HashMap::new();
    let mut url_keys = HashMap::new();
    let mut groups: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut files = Vec::new();
    for (row, value) in registry.iter().enumerate() {
        let member_index = value["fileIndex"]
            .as_i64()
            .ok_or_else(|| format!("Missing fileIndex in SubFileData row {row}"))?;
        *member_indices.entry(member_index).or_insert(0) += 1;
        let url = value["fileUrl"]
            .as_str()
            .ok_or_else(|| format!("Missing fileUrl for fileIndex {member_index}"))?;
        let name_key = url_key(url);
        *url_keys.entry(name_key.clone()).or_insert(0) += 1;
        let filename = name_key.rsplit('/').next().unwrap_or(&name_key);
        let Some((label, suffix)) = label_kind(filename) else {
            continue;
        };
        let relative = relative_pack_member(url, pack_name)?;
        let path = parent.join(&relative);
        let bytes = read_payload(&path)?;
        let stem = relative
            .file_stem()
            .and_then(|name| name.to_str())
            .expect("path from UTF-8");
        groups
            .entry((
                path_key(relative.parent().expect("control contains pack directory")),
                suffix.to_string(),
            ))
            .or_default()
            .push(files.len());
        files.push(ControlFile {
            path,
            url: url.to_string(),
            stem: stem.to_string(),
            row,
            member_index,
            label,
            content_kind: classify_control(&bytes),
            bytes,
        });
    }

    let moves = canonical_control_moves(&files, groups)?;
    let mut names = HashMap::new();
    for &(source, target) in &moves {
        let source = &files[source];
        let target = &files[target];
        if member_indices[&source.member_index] != 1 || url_keys[&url_key(&source.url)] != 1 {
            return Err(format!(
                "Duplicate path or fileIndex {} for {}",
                source.member_index, source.url
            ));
        }
        registry[source.row]["fileUrl"] = Value::String(target.url.clone());
        registry[source.row]["fileBaseName"] = Value::String(target.stem.clone());
        names.insert(source.member_index, &target.stem);
    }
    if !moves.is_empty() {
        let tree = document["SubFileStructure"]
            .as_array_mut()
            .ok_or_else(|| "Missing SubFileStructure".to_string())?;
        let mut seen = HashSet::new();
        for entry in tree {
            if entry["type"] == "Item" {
                if let Some(index) = entry["fileIndex"].as_i64() {
                    if let Some(name) = names.get(&index) {
                        entry["Name"] = Value::String((*name).clone());
                        seen.insert(index);
                    }
                }
            }
        }
        if let Some(missing) = names.keys().find(|index| !seen.contains(index)) {
            return Err(format!("No native Item for control fileIndex {missing}"));
        }
    }
    let mut new_manifest = Vec::new();
    if !moves.is_empty() {
        new_manifest = serde_json::to_vec_pretty(&document).map_err(|error| error.to_string())?;
        new_manifest.push(b'\n');
    }
    Ok(ControlNameRepairPlan {
        manifest_path: structure_path.to_path_buf(),
        manifest_bytes: original_structure.to_vec(),
        new_manifest,
        files,
        moves,
    })
}

fn read_workspace_file(path: &Path) -> Result<Vec<u8>, String> {
    let canonical =
        fs::canonicalize(path).map_err(|error| format!("Resolve {}: {error}", path.display()))?;
    if path_key(&canonical) != path_key(path)
        || !fs::symlink_metadata(path)
            .map_err(|error| error.to_string())?
            .is_file()
    {
        return Err(format!(
            "Expected a regular workspace file at {}",
            path.display()
        ));
    }
    fs::read(path).map_err(|error| format!("Read {}: {error}", path.display()))
}

fn read_plan(structure_path: &Path) -> Result<ControlNameRepairPlan, String> {
    let metadata = fs::symlink_metadata(structure_path)
        .map_err(|error| format!("Read {}: {error}", structure_path.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "Expected a regular manifest at {}",
            structure_path.display()
        ));
    }
    let structure = fs::canonicalize(structure_path)
        .map_err(|error| format!("Resolve {}: {error}", structure_path.display()))?;
    let bytes = read_workspace_file(&structure)?;
    plan_unit_model_control_repair(&structure, &bytes, read_workspace_file)
}

fn write_transaction_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        let parent = path.parent().expect("workspace file has a parent");
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.as_file()
            .set_permissions(fs::metadata(path)?.permissions())?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    };
    write().map_err(|error| format!("Replace {}: {error}", path.display()))
}

pub fn inspect_unit_model_control_repair(
    structure_path: &Path,
) -> Result<ControlNameRepairPreview, String> {
    let _lock = CONTROL_REPAIR.lock().map_err(|error| error.to_string())?;
    let plan = read_plan(structure_path)?;
    Ok(ControlNameRepairPreview {
        file_count: plan.file_count(),
    })
}

pub fn repair_unit_model_control_names(
    structure_path: &Path,
) -> Result<ControlNameRepairResult, String> {
    let _lock = CONTROL_REPAIR.lock().map_err(|error| error.to_string())?;
    let plan = read_plan(structure_path)?;
    let file_count = plan.file_count();
    if file_count == 0 {
        return Ok(ControlNameRepairResult {
            file_count,
            backup_directory: String::new(),
        });
    }

    let parent = plan
        .manifest_path
        .parent()
        .expect("canonical manifest path has a parent");
    let name = pack_name(&plan.manifest_path)?;
    let staging = tempfile::Builder::new()
        .prefix(&format!("_backup_{name}_control_names_"))
        .tempdir_in(parent)
        .map_err(|error| format!("Create workspace backup: {error}"))?;
    for (path, bytes) in plan.originals() {
        let relative = path
            .strip_prefix(parent)
            .map_err(|error| error.to_string())?;
        let backup = staging.path().join(relative);
        let write_backup = || -> std::io::Result<()> {
            fs::create_dir_all(backup.parent().expect("backup file has a parent"))?;
            let mut file = fs::File::create(&backup)?;
            file.write_all(bytes)?;
            file.sync_all()
        };
        write_backup().map_err(|error| format!("Back up {}: {error}", path.display()))?;
    }

    for (path, original) in plan.originals() {
        if read_workspace_file(path)? != original {
            return Err(format!(
                "{} changed while preparing the repair",
                path.display()
            ));
        }
    }
    let backup = staging.keep();
    plan.apply(write_transaction_file)
        .map_err(|error| format!("{error}; backup: {}", backup.display()))?;
    Ok(ControlNameRepairResult {
        file_count,
        backup_directory: backup.to_string_lossy().to_string(),
    })
}
