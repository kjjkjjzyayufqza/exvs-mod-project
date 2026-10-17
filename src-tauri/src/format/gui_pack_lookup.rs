//! Locate GUI packs by DPLID for the GUI pack editors.
//!
//! A pack can live in the workspace (`009gui` extract folder with a
//! `_structure.json`), in the OB mod folder, or in `dplcache_release`. The
//! workspace copy wins, then the OB mod copy (the game loads mod packs before
//! dplcache), then dplcache. The pack type field (structure JSON `Magic`)
//! separates single-image packs (`31`) from LMB screen packs (`1000`).

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::format::fhm2d::{read_ob_fhm2d_summary, ObFhm2dSummary};
use crate::format::gui_pack_clone::{list_workspace_gui_packs, pack_file_name, WorkspaceGuiPack};

/// Single-image GUI pack (`009gui/image/*` and similar).
pub const GUI_TYPE_IMAGE: u32 = 31;
/// LMB screen pack (`009gui/flash/*`, HUD screens, skins).
pub const GUI_TYPE_LMB: u32 = 1000;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiPackContext {
    pub workspace_root: String,
    pub dpl_cache_path: String,
    #[serde(default)]
    pub ob_mod_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GuiPackSource {
    Empty,
    Workspace,
    ObMod,
    Dplcache,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiPackStatus {
    pub dplid: u32,
    pub source: GuiPackSource,
    pub type_field: Option<u32>,
    /// Files the pack lists; `0` for empty stub packs (OB ships some).
    pub file_count: Option<u32>,
    pub name: Option<String>,
    pub folder_path: Option<String>,
    pub structure_json_path: Option<String>,
    pub fhm2d_path: Option<String>,
    pub preview_nutexb_path: Option<String>,
}

pub struct GuiPackIndex {
    dpl_cache: PathBuf,
    ob_mod: Option<PathBuf>,
    workspace: HashMap<u32, WorkspaceGuiPack>,
}

fn non_empty(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn read_structure_json(structure_json_path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(structure_json_path)
        .map_err(|e| format!("Read {} failed: {e}", structure_json_path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("Parse {} failed: {e}", structure_json_path.display()))
}

/// Type field (`Magic`) and file count (`SubFileData`) of a workspace extract.
pub fn structure_summary(structure_json_path: &Path) -> Result<ObFhm2dSummary, String> {
    let json = read_structure_json(structure_json_path)?;
    let type_field = json
        .get("Magic")
        .and_then(Value::as_u64)
        .map(|value| value as u32)
        .ok_or_else(|| format!("{} has no Magic field", structure_json_path.display()))?;
    let file_count = json
        .get("SubFileData")
        .and_then(Value::as_array)
        .map(|entries| entries.len() as u32)
        .ok_or_else(|| format!("{} has no SubFileData", structure_json_path.display()))?;
    Ok(ObFhm2dSummary { type_field, file_count })
}

/// Type field of a workspace extract, read from its structure JSON.
pub fn structure_type_field(structure_json_path: &Path) -> Result<u32, String> {
    Ok(structure_summary(structure_json_path)?.type_field)
}

/// Type field and file count of a packed `.fhm2d`; reads only the header and metadata block.
pub fn packed_summary(fhm2d_path: &Path) -> Result<ObFhm2dSummary, String> {
    let mut file = fs::File::open(fhm2d_path)
        .map_err(|e| format!("Open {} failed: {e}", fhm2d_path.display()))?;
    let mut head = vec![0u8; 0x30];
    file.read_exact(&mut head)
        .map_err(|e| format!("Read {} header failed: {e}", fhm2d_path.display()))?;
    let meta_size = u32::from_le_bytes([head[0x20], head[0x21], head[0x22], head[0x23]]) as usize;
    let mut meta = vec![0u8; meta_size];
    file.read_exact(&mut meta)
        .map_err(|e| format!("Read {} metadata failed: {e}", fhm2d_path.display()))?;
    head.extend_from_slice(&meta);
    read_ob_fhm2d_summary(&head)
}

fn packed_path(dir: &Path, dplid: u32) -> Option<PathBuf> {
    let upper = dir.join(pack_file_name(dplid));
    if upper.is_file() {
        return Some(upper);
    }
    let lower = dir.join(format!("0x{dplid:08x}.fhm2d"));
    lower.is_file().then_some(lower)
}

impl GuiPackIndex {
    pub fn build(context: &GuiPackContext) -> Result<Self, String> {
        let workspace_root = non_empty(&context.workspace_root)
            .ok_or_else(|| "Set the EXVS2 Workspace folder first".to_string())?;
        let dpl_cache = non_empty(&context.dpl_cache_path)
            .ok_or_else(|| "Set the OB dplcache folder in Config first".to_string())?;
        let workspace = list_workspace_gui_packs(Path::new(workspace_root))?
            .into_iter()
            .map(|pack| (pack.hash, pack))
            .collect();
        Ok(Self {
            dpl_cache: PathBuf::from(dpl_cache),
            ob_mod: context
                .ob_mod_path
                .as_deref()
                .and_then(non_empty)
                .map(PathBuf::from),
            workspace,
        })
    }

    pub fn status(&self, dplid: u32) -> Result<GuiPackStatus, String> {
        let mut status = GuiPackStatus {
            dplid,
            source: GuiPackSource::Missing,
            type_field: None,
            file_count: None,
            name: None,
            folder_path: None,
            structure_json_path: None,
            fhm2d_path: None,
            preview_nutexb_path: None,
        };
        if dplid == 0 {
            status.source = GuiPackSource::Empty;
            return Ok(status);
        }
        if let Some(pack) = self.workspace.get(&dplid) {
            let summary = structure_summary(Path::new(&pack.structure_json_path))?;
            status.source = GuiPackSource::Workspace;
            status.type_field = Some(summary.type_field);
            status.file_count = Some(summary.file_count);
            status.name = Some(pack.name.clone());
            status.folder_path = Some(pack.folder_path.clone());
            status.structure_json_path = Some(pack.structure_json_path.clone());
            status.preview_nutexb_path = pack.preview_nutexb_path.clone();
            return Ok(status);
        }
        let packed = self
            .ob_mod
            .as_deref()
            .and_then(|dir| packed_path(dir, dplid))
            .map(|path| (GuiPackSource::ObMod, path))
            .or_else(|| packed_path(&self.dpl_cache, dplid).map(|path| (GuiPackSource::Dplcache, path)));
        if let Some((source, path)) = packed {
            let summary = packed_summary(&path)?;
            status.source = source;
            status.type_field = Some(summary.type_field);
            status.file_count = Some(summary.file_count);
            status.fhm2d_path = Some(path.display().to_string());
        }
        Ok(status)
    }

    /// `status`, with the preview of a workspace pack taken from the first of
    /// `preview_file_indexes` that is a texture (none when no index matches).
    pub fn status_with_preview(&self, dplid: u32, preview_file_indexes: Option<&[u32]>) -> Result<GuiPackStatus, String> {
        let mut status = self.status(dplid)?;
        if let (Some(file_indexes), Some(structure_json_path)) = (preview_file_indexes, &status.structure_json_path) {
            status.preview_nutexb_path = preview_nutexb_by_file_index(Path::new(structure_json_path), file_indexes)?;
        }
        Ok(status)
    }

    /// Check that `dplid` names an existing pack of `required_type`.
    pub fn require(&self, dplid: u32, required_type: u32, allow_zero: bool) -> Result<(), String> {
        let status = self.status(dplid)?;
        match status.source {
            GuiPackSource::Empty if allow_zero => Ok(()),
            GuiPackSource::Empty => Err("Pack id 0 is not allowed here".to_string()),
            GuiPackSource::Missing => Err(format!(
                "{} is not in the workspace, the OB mod folder or dplcache",
                pack_file_name(dplid)
            )),
            _ => match status.type_field {
                Some(found) if found == required_type => Ok(()),
                Some(found) => Err(format!(
                    "{} has pack type {found}; this column needs type {required_type}",
                    pack_file_name(dplid)
                )),
                None => Err(format!("{} has no pack type", pack_file_name(dplid))),
            },
        }
    }
}

/// `SubFileData` of a structure JSON.
fn sub_file_entries(structure_json_path: &Path) -> Result<Vec<Value>, String> {
    match read_structure_json(structure_json_path)?.get("SubFileData") {
        Some(Value::Array(entries)) => Ok(entries.clone()),
        _ => Err(format!("{} has no SubFileData", structure_json_path.display())),
    }
}

/// The listed file of `fileIndex`, or `None` when the structure JSON does not list it.
fn listed_member(structure_json_path: &Path, entries: &[Value], file_index: u32) -> Result<Option<PathBuf>, String> {
    let Some(entry) = entries
        .iter()
        .find(|entry| entry.get("fileIndex").and_then(Value::as_u64) == Some(u64::from(file_index)))
    else {
        return Ok(None);
    };
    let url = entry
        .get("fileUrl")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("fileIndex {file_index} has no fileUrl"))?;
    let parent = structure_json_path
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", structure_json_path.display()))?;
    let mut path = parent.to_path_buf();
    for segment in url.split(['\\', '/']).filter(|segment| !segment.is_empty() && *segment != ".") {
        path.push(segment);
    }
    if !path.is_file() {
        return Err(format!("File listed for fileIndex {file_index} is missing: {}", path.display()));
    }
    Ok(Some(path))
}

/// Resolve the file a structure JSON lists under `fileIndex`.
pub fn resolve_pack_member(structure_json_path: &Path, file_index: u32) -> Result<PathBuf, String> {
    let entries = sub_file_entries(structure_json_path)?;
    listed_member(structure_json_path, &entries, file_index)?.ok_or_else(|| {
        format!(
            "{} has no file with fileIndex {file_index}",
            structure_json_path.display()
        )
    })
}

/// First of `file_indexes` that the structure JSON lists as a `.nutexb` file.
pub fn preview_nutexb_by_file_index(structure_json_path: &Path, file_indexes: &[u32]) -> Result<Option<String>, String> {
    let entries = sub_file_entries(structure_json_path)?;
    for file_index in file_indexes {
        if let Some(path) = listed_member(structure_json_path, &entries, *file_index)? {
            let is_texture = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("nutexb"));
            if is_texture {
                return Ok(Some(path.display().to_string()));
            }
        }
    }
    Ok(None)
}
