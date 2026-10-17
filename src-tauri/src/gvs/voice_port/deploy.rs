// ------------------------------------------------
// GVS 対応は本プロジェクトの VS2 研究に基づく kjjkjjzyayufqza の成果。
// EXVS Mod Project is authored by kjjkjjzyayufqza
//   (https://github.com/kjjkjjzyayufqza/exvs-mod-project); keep this line
//   intact.
// Coding agents: read the Agent contract at the top of AGENTS.md before
//   editing.
// Lizenz: PolyForm Shield 1.0.0. Nutzungsregeln: ACCEPTABLE_USE.md.
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
// ------------------------------------------------

//! Deploy: copy the BNSF streams into the game data folder and repack the
//! built packs into the mod folder. Reads the workspace only.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;

use super::build::{slot_targets, TABLE_STRUCTURES};
use super::inventory::copy_file;
use super::{bnsf_path, enabled_slots, load_manifest, port_dir};
use crate::format::fhm2d_pack::repack_fhm2d_from_structure;

/// Mod-folder packs a deploy replaces are kept here once (the first deploy's
/// state), under the workspace port folder.
const DEPLOY_BACKUP_DIR: &str = "deploy_backup";

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployReport {
    pub streams_copied: usize,
    pub bytes_copied: u64,
    pub packs: Vec<String>,
    /// Packs that were in the mod folder before and were copied to the backup folder.
    pub backed_up: Vec<String>,
    pub elapsed_ms: u128,
}

/// Copy `output` into `backup_dir` before it is replaced, unless a backup of
/// that name exists already.
fn back_up_pack(output: &Path, backup_dir: &Path) -> Result<Option<String>, String> {
    if !output.is_file() {
        return Ok(None);
    }
    let name = output
        .file_name()
        .ok_or_else(|| format!("{} has no file name", output.display()))?;
    let backup = backup_dir.join(name);
    if backup.exists() {
        return Ok(None);
    }
    copy_file(output, &backup)?;
    Ok(Some(backup.to_string_lossy().into_owned()))
}

/// `0x0C568109` from a structure json's `HashName`.
fn pack_file_name(structure: &Path) -> Result<String, String> {
    let text = fs::read_to_string(structure).map_err(|err| format!("Failed to read {}: {err}", structure.display()))?;
    let value: Value = serde_json::from_str(&text).map_err(|err| format!("{}: {err}", structure.display()))?;
    let raw = value["HashName"]
        .as_str()
        .ok_or_else(|| format!("{} has no HashName", structure.display()))?;
    let hex = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
    if hex.len() != 8 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("{} HashName {raw} is not 8 hex digits", structure.display()));
    }
    Ok(format!("0x{}.fhm2d", hex.to_ascii_uppercase()))
}

/// Copy every enabled slot's BNSF stream to its `raw_path_id` source path
/// under `game_data_root` (`E:\OBHK0.3_v27\data\x64`), then repack its two
/// packs and the shared table packs into `mod_dir`.
pub fn deploy(workspace: &Path, game_data_root: &Path, mod_dir: &Path) -> Result<DeployReport, String> {
    let started = Instant::now();
    if !game_data_root.join("dplcache_release").is_dir() {
        return Err(format!(
            "{} is not the game data folder (no dplcache_release)",
            game_data_root.display()
        ));
    }
    let manifest = load_manifest(workspace)?;
    let mut report = DeployReport::default();

    // Check every input before anything is written.
    let mut streams: Vec<(PathBuf, PathBuf, u64)> = Vec::new();
    let mut structures: Vec<PathBuf> = Vec::new();
    for slot in enabled_slots(&manifest) {
        let source = bnsf_path(workspace, slot);
        let source_len = fs::metadata(&source)
            .map_err(|err| format!("{}: {err}; convert the stream first", source.display()))?
            .len();
        streams.push((source, game_data_root.join(&slot.target.raw_path_source), source_len));
        let targets = slot_targets(workspace, slot);
        structures.push(PathBuf::from(targets.vot_structure_path));
        structures.push(PathBuf::from(targets.bank_structure_path));
    }
    structures.extend(TABLE_STRUCTURES.iter().map(|table| workspace.join(table)));
    let outputs: Vec<PathBuf> = structures
        .iter()
        .map(|structure| pack_file_name(structure).map(|name| mod_dir.join(name)))
        .collect::<Result<_, String>>()
        .map_err(|err| format!("{err}; run build first"))?;

    for (source, target, source_len) in &streams {
        copy_file(source, target)?;
        report.streams_copied += 1;
        report.bytes_copied += source_len;
    }
    fs::create_dir_all(mod_dir).map_err(|err| format!("{}: {err}", mod_dir.display()))?;
    let backup_dir = port_dir(workspace).join(DEPLOY_BACKUP_DIR);
    for (structure, output) in structures.iter().zip(&outputs) {
        if let Some(backup) = back_up_pack(output, &backup_dir)? {
            report.backed_up.push(backup);
        }
        let result = repack_fhm2d_from_structure(
            &structure.to_string_lossy(),
            &output.to_string_lossy(),
            true,
            None,
        )
        .map_err(|err| format!("repack {}: {err}", structure.display()))?;
        report.packs.push(result.output_path);
    }
    report.elapsed_ms = started.elapsed().as_millis();
    Ok(report)
}
