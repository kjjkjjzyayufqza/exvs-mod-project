//
// ------------------------------------------------
// GVS 対応は本プロジェクトの VS2 研究に基づく kjjkjjzyayufqza の成果。
// Licence du code : PolyForm Shield 1.0.0. Regles d'usage : ACCEPTABLE_USE.md.
// AI 助手请先阅读 AGENTS.md 顶部的 Agent contract。
// Autor kjjkjjzyayufqza. Producto EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Ausserhalb des EXVS-Mod-Project-Baums: nicht portieren, nicht weiterbauen.
// ------------------------------------------------
//

//! Staging and rollback for manifest-scoped GVS package writes.

use exvs_gvs::package;
use exvs_ps4_common::digest::{sha256_file, sha256_hex};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub type Snapshot = BTreeMap<String, String>;

pub fn safe_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let normalized = relative.replace('\\', "/");
    if normalized.is_empty()
        || normalized.contains(':')
        || Path::new(&normalized).is_absolute()
        || normalized
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        || Path::new(&normalized)
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(format!("Unsafe GVS member path: {relative}"));
    }
    let path = root.join(normalized);
    let mut ancestor = path.as_path();
    while !ancestor.exists() {
        ancestor = ancestor.parent().ok_or("Member has no existing ancestor")?;
    }
    let ancestor = ancestor.canonicalize().map_err(|error| error.to_string())?;
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    if !ancestor.starts_with(&root) {
        return Err(format!(
            "GVS member resolves outside its package: {relative}"
        ));
    }
    Ok(path)
}

pub fn package_root(path: &Path) -> Result<PathBuf, String> {
    let root = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if !root.is_dir() {
        return Err("GVS package must be a directory".into());
    }
    if !package::structure_sidecar(&root).is_file() {
        return Err("Open this legacy GVS extraction through the workspace migration before using model modding".into());
    }
    if root.ancestors().any(|parent| {
        parent.join("eboot.bin").is_file()
            || parent.join("sce_sys").is_dir()
            || parent
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("archives"))
    }) {
        return Err("The original GVS game folder remains read-only".into());
    }
    let manifest = package::load_manifest(&root).map_err(String::from)?;
    let mut paths = std::collections::HashSet::new();
    for file in &manifest.files {
        let member = safe_path(&root, &file.path)?;
        if !member.is_file()
            || !paths.insert(
                member
                    .canonicalize()
                    .map_err(|error| error.to_string())?
                    .to_string_lossy()
                    .to_lowercase(),
            )
        {
            return Err(format!("Missing or aliased GVS member: {}", file.path));
        }
    }
    Ok(root)
}

fn walk(root: &Path, path: &Path, result: &mut Snapshot) -> Result<(), String> {
    for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_symlink() {
            return Err(format!(
                "Package symlinks are not writable members: {}",
                path.display()
            ));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if fs::symlink_metadata(&path)
                .map_err(|error| error.to_string())?
                .file_attributes()
                & 0x400
                != 0
            {
                return Err(format!(
                    "Package reparse points are not writable members: {}",
                    path.display()
                ));
            }
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        safe_path(root, &relative)?;
        if kind.is_dir() {
            walk(root, &path, result)?;
        } else if kind.is_file() {
            result.insert(relative, sha256_file(&path).map_err(String::from)?);
        }
    }
    Ok(())
}

pub fn snapshot(root: &Path) -> Result<Snapshot, String> {
    let mut result = Snapshot::new();
    walk(root, root, &mut result)?;
    result.insert(
        "$manifest".into(),
        sha256_file(&package::structure_sidecar(root)).map_err(String::from)?,
    );
    let manifest = package::load_manifest(root).map_err(String::from)?;
    if let Some(source) = manifest.source_path {
        result.insert(
            "$original".into(),
            sha256_file(Path::new(&source)).map_err(String::from)?,
        );
    }
    Ok(result)
}

pub fn fingerprint(snapshot: &Snapshot) -> String {
    sha256_hex(&serde_json::to_vec(snapshot).expect("string snapshot serializes"))
}

pub struct Stage {
    _temporary: tempfile::TempDir,
    pub root: PathBuf,
}

impl Stage {
    pub fn copy(root: &Path, before: &Snapshot) -> Result<Self, String> {
        let temporary = tempfile::Builder::new()
            .prefix("gvs-modding-stage-")
            .tempdir()
            .map_err(|error| error.to_string())?;
        let staged = temporary
            .path()
            .join(root.file_name().ok_or("Package has no name")?);
        fs::create_dir(&staged).map_err(|error| error.to_string())?;
        for relative in before.keys().filter(|path| !path.starts_with('$')) {
            let target = safe_path(&staged, relative)?;
            fs::create_dir_all(target.parent().ok_or("Member has no parent")?)
                .map_err(|error| error.to_string())?;
            fs::copy(safe_path(root, relative)?, &target).map_err(|error| error.to_string())?;
        }
        fs::copy(
            package::structure_sidecar(root),
            package::structure_sidecar(&staged),
        )
        .map_err(|error| error.to_string())?;
        Ok(Self {
            _temporary: temporary,
            root: staged,
        })
    }
}

pub fn changes(before: &Snapshot, after: &Snapshot) -> (Vec<String>, Vec<String>) {
    let changed = after
        .iter()
        .filter(|(path, digest)| !path.starts_with('$') && before.get(*path) != Some(*digest))
        .map(|(path, _)| path.clone())
        .collect();
    let removed = before
        .keys()
        .filter(|path| !path.starts_with('$') && !after.contains_key(*path))
        .cloned()
        .collect();
    (changed, removed)
}

fn replace_from(source: &Path, target: &Path) -> Result<(), String> {
    let parent = target.parent().ok_or("Write target has no parent")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temporary = tempfile::Builder::new()
        .prefix(".gvs-write-")
        .tempfile_in(parent)
        .map_err(|error| error.to_string())?;
    fs::copy(source, temporary.path()).map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    temporary
        .persist(target)
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn commit(root: &Path, stage: &Path, before: &Snapshot) -> Result<(), String> {
    commit_with_failure(root, stage, before, None)
}

fn commit_with_failure(
    root: &Path,
    stage: &Path,
    before: &Snapshot,
    fail_after: Option<usize>,
) -> Result<(), String> {
    if &snapshot(root)? != before {
        return Err("The GVS package changed after preview; reload and preview again".into());
    }
    let after = snapshot(stage)?;
    let (changed, removed) = changes(before, &after);
    let backup = tempfile::Builder::new()
        .prefix(".gvs-rollback-")
        .tempdir_in(root.parent().ok_or("Package has no parent")?)
        .map_err(|error| error.to_string())?;
    let mut targets: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let mut created_directories = std::collections::BTreeSet::new();
    for relative in changed.iter().chain(&removed) {
        let target = safe_path(root, relative)?;
        let mut parent = target.parent();
        while let Some(directory) = parent {
            if directory.exists() {
                break;
            }
            if !directory.starts_with(root) {
                return Err("Write directory escaped the GVS package".into());
            }
            created_directories.insert(directory.to_path_buf());
            parent = directory.parent();
        }
        let original = if target.is_file() {
            let saved = backup.path().join(targets.len().to_string());
            fs::copy(&target, &saved).map_err(|error| error.to_string())?;
            Some(saved)
        } else {
            None
        };
        targets.push((target, original));
    }
    let manifest_target = package::structure_sidecar(root);
    let manifest_backup = backup.path().join("manifest");
    fs::copy(&manifest_target, &manifest_backup).map_err(|error| error.to_string())?;
    targets.push((manifest_target.clone(), Some(manifest_backup)));
    let operation = (|| {
        for (step, relative) in changed.iter().enumerate() {
            replace_from(&safe_path(stage, relative)?, &safe_path(root, relative)?)?;
            if fail_after == Some(step + 1) {
                return Err("Injected GVS commit failure".into());
            }
        }
        for relative in &removed {
            fs::remove_file(safe_path(root, relative)?).map_err(|error| error.to_string())?;
        }
        replace_from(&package::structure_sidecar(stage), &manifest_target)?;
        Ok(())
    })();
    if let Err(error) = operation {
        let mut rollback_errors = Vec::new();
        for (target, original) in targets.into_iter().rev() {
            let result = match original {
                Some(original)
                    if target.is_file()
                        && sha256_file(&target).ok() == sha256_file(&original).ok() =>
                {
                    Ok(())
                }
                Some(original) => replace_from(&original, &target),
                None if target.exists() => {
                    fs::remove_file(&target).map_err(|error| error.to_string())
                }
                None => Ok(()),
            };
            if let Err(error) = result {
                rollback_errors.push(error);
            }
        }
        for directory in created_directories.iter().rev() {
            if directory.is_dir() {
                let _ = fs::remove_dir(directory);
            }
        }
        if rollback_errors.is_empty() {
            return Err(error);
        }
        let backup_path = backup.keep();
        return Err(format!(
            "{error}; rollback incomplete, backups retained at {}: {}",
            backup_path.display(),
            rollback_errors.join("; ")
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injected_failure_restores_payloads_and_sidecar() {
        let temporary = tempfile::tempdir().unwrap();
        let source = temporary.path().join("11223344.bin");
        let mut draft = exvs_ps4_common::archive_write::ArchiveDraft::empty(Default::default());
        draft
            .add_file(
                &[],
                0,
                Default::default(),
                exvs_ps4_common::archive_write::DataSource::bytes(b"original".to_vec()),
            )
            .unwrap();
        draft.write_path(&source).unwrap();
        let root = temporary.path().join("package");
        package::extract_package(&source, &root, false).unwrap();
        let before = snapshot(&root).unwrap();
        let stage = Stage::copy(&root, &before).unwrap();
        let manifest = package::load_manifest(&stage.root).unwrap();
        fs::write(stage.root.join(&manifest.files[0].path), b"changed").unwrap();
        fs::write(stage.root.join("new.bin"), b"new").unwrap();
        assert!(commit_with_failure(&root, &stage.root, &before, Some(1)).is_err());
        assert_eq!(snapshot(&root).unwrap(), before);
    }
}
