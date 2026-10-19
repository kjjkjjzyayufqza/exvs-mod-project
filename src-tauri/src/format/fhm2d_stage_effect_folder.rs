//! A stage's own effect package: folder `1` beside the content folder `0` in the pack root `0/`.
//!
//! Vanilla layout (`201stage201`, `203stage203`): colour maps first (item type 0x01), then the
//! effect model folders (folder unk3 2, unk5 = hash; skeleton, mesh, model, joint table), then the
//! EFXBN (item type 0, fhm2d type 0). Every hash is the CRC-32 of the lower-case file stem: an
//! EFFECT placement row's `VDK_EFFECT_ID` is lower-cased and hashed (`sub_140177BE0`), and an
//! EFXBN names its colour maps and models by hash.
//!
//! Only a folder that holds `.efxbn` files (converted effects) is packed this way. An extracted
//! vanilla effect folder names its files by index (`864.bin`), which carries no hash, and keeps
//! the generic layout.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::format::fhm2d_stage::{collect_sorted_entries, ext_of};
use crate::format::fhm2d_stage_model_folder::is_stage_model_folder;

/// Name of the effect folder inside the pack root `0/`.
pub(crate) const STAGE_EFFECT_FOLDER: &str = "1";
const STAGE_CONTENT_FOLDER: &str = "0";
const STAGE_PACK_ROOT: &str = "0";
pub(crate) const EFFECT_TEXTURE_UNK2: &str = "01000000";
pub(crate) const EFFECT_FILE_UNK2: &str = "00000000";
pub(crate) const EFFECT_MODEL_FOLDER_UNK3: i32 = 2;

/// The converted effect folder of a stage, in pack order.
pub(crate) struct StageEffectFolder {
    pub textures: Vec<PathBuf>,
    pub models: Vec<PathBuf>,
    pub effects: Vec<PathBuf>,
}

/// The effect folder `<stage>/0/1` when it holds converted effects; `None` when the stage has no
/// pack root, no effect folder, or an extracted vanilla one.
pub(crate) fn converted_effect_folder(stage_root: &Path) -> Result<Option<StageEffectFolder>, String> {
    let pack_root = stage_root.join(STAGE_PACK_ROOT);
    let folder = pack_root.join(STAGE_EFFECT_FOLDER);
    if !pack_root.join(STAGE_CONTENT_FOLDER).is_dir() || !folder.is_dir() {
        return Ok(None);
    }
    let (dirs, files) = collect_sorted_entries(&folder);
    if !files.iter().any(|file| file_ext(file) == ".efxbn") {
        return Ok(None);
    }
    let (root_dirs, root_files) = collect_sorted_entries(&pack_root);
    if !root_files.is_empty() || root_dirs.len() != 2 {
        return Err(format!(
            "{} must hold only the content folder 0 and the effect folder 1",
            pack_root.display()
        ));
    }
    let mut textures = Vec::new();
    let mut effects = Vec::new();
    for file in files {
        match file_ext(&file).as_str() {
            ".nutexb" => textures.push(file),
            ".efxbn" => effects.push(file),
            _ => {
                return Err(format!(
                    "{}: a stage effect folder holds only .nutexb, .efxbn and effect model folders",
                    file.display()
                ))
            }
        }
    }
    for dir in &dirs {
        let (sub_dirs, model_files) = collect_sorted_entries(dir);
        if !sub_dirs.is_empty() || !is_stage_model_folder(&model_files) {
            return Err(format!(
                "{}: an effect model folder holds one model's files and no sub-folders",
                dir.display()
            ));
        }
    }
    let folder = StageEffectFolder { textures, models: dirs, effects };
    check_unique_hashes(&folder)?;
    Ok(Some(folder))
}

/// CRC-32 of the lower-case stem of an effect file or model folder.
pub(crate) fn effect_hash(path: &Path) -> Result<i32, String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .ok_or_else(|| format!("{}: no file name", path.display()))?;
    let stem = if path.is_dir() {
        name
    } else {
        name.rsplit_once('.').map(|(stem, _)| stem.to_string()).unwrap_or(name)
    };
    if stem.is_empty() || stem.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!(
            "{}: an effect file is hashed by its name; an index name carries no hash",
            path.display()
        ));
    }
    Ok(crc32fast::hash(stem.to_ascii_lowercase().as_bytes()) as i32)
}

/// Each kind is looked up in its own registry, so a texture, a model and an effect may share a
/// name; two entries of one kind may not share a hash.
fn check_unique_hashes(folder: &StageEffectFolder) -> Result<(), String> {
    for (kind, paths) in [("texture", &folder.textures), ("model", &folder.models), ("effect", &folder.effects)] {
        let mut seen: BTreeMap<i32, &PathBuf> = BTreeMap::new();
        for path in paths {
            if let Some(other) = seen.insert(effect_hash(path)?, path) {
                return Err(format!(
                    "{kind} {} and {} have the same hash",
                    other.display(),
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

fn file_ext(path: &Path) -> String {
    path.file_name().map(|name| ext_of(&name.to_string_lossy())).unwrap_or_default()
}
