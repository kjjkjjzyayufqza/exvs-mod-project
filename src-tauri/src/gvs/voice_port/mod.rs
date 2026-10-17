// ------------------------------------------------
// KI-Assistenten: zuerst AGENTS.md und ACCEPTABLE_USE.md lesen.
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Repozytorium
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce
//   projet.
// Licenza: PolyForm Shield 1.0.0; vedere anche ACCEPTABLE_USE.md.
// ------------------------------------------------

//! GVS pilot voices -> Over Boost. The only GVS voice code that imports OB
//! modules (ADR 0010). Plan and research: `docs/mbon-gvs/pilot-voice-port.md`.
//!
//! Every input and output lives in the OB mod workspace:
//!
//! ```text
//! <workspace>/gvs_voice/gvs_voice_port.json        plan (the manifest; may be edited)
//! <workspace>/gvs_voice/at9/gvs_SS/<bank>.nus3audio  GVS streams, ATRAC9, renamed
//! <workspace>/gvs_voice/bnsf/gvs_SS/<bank>.nus3audio BNSF streams (EXVS2-Audio-Editor)
//! <workspace>/gvs_voice/source/vot/<stem>/0.vot|1.kpkp GVS vot pack files
//! <workspace>/gvs_voice/gvs_voice_port_report.json  last build report
//! <workspace>/090sound/vot/0x<vot>/                 OB vot packs
//! <workspace>/091waveform/voice/pilot/<STEM>/        OB bank packs
//! ```
//!
//! Steps: [`inventory::plan`] reads the GVS dump and the workspace and writes
//! the manifest; [`inventory::stage`] copies the GVS files into
//! `gvs_voice/`; EXVS2-Audio-Editor converts `at9/` into `bnsf/`;
//! [`build::build`] reads only the workspace (and the dplcache base bank)
//! and writes every OB file; [`deploy::deploy`] copies the streams into the
//! game data folder and repacks the packs into the mod folder.

pub mod build;
pub mod cli;
pub mod commands;
pub mod convert;
pub mod convert_audio;
pub mod deploy;
pub mod inventory;

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const PORT_DIR: &str = "gvs_voice";
pub const MANIFEST_FILE: &str = "gvs_voice_port.json";
pub const REPORT_FILE: &str = "gvs_voice_port_report.json";
pub const MANIFEST_FORMAT: &str = "exvs.gvs-voice-port";
pub const MANIFEST_VERSION: u32 = 1;
/// The author's OB `character_list` rows for GVS units: `1_000_000_000 + GVS unit id`.
pub const GVS_PORT_ROW_OFFSET: u32 = 1_000_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestProvenance {
    pub generator: String,
    pub author: String,
    pub repository: String,
    pub research_credit: String,
}

/// The plan of a port, written by `plan` and read by every later step.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortManifest {
    pub format: String,
    pub version: u32,
    pub provenance: ManifestProvenance,
    /// The GVS dump root (`E:\shadps4\PKG\GundamV`).
    pub gvs_game_root: String,
    pub slots: Vec<PortSlot>,
    /// Voice records whose data is not in the dump (DLC).
    pub missing_slots: Vec<MissingSlot>,
    pub character_bindings: Vec<CharacterBinding>,
    pub unbound_rows: Vec<UnboundRow>,
    /// Every GVS unit with the OB `character_list` rows that stand for it.
    pub unit_rows: Vec<UnitRows>,
    /// GVS voice category groups (`090sound` members 7 and 5) as GVS ships them.
    pub pilot_groups: Vec<CategoryGroup>,
    pub character_groups: Vec<CategoryGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortSlot {
    /// `GVS_01_P01_0`.
    pub stem: String,
    /// `false` leaves the slot out of stage, build and deploy.
    pub enabled: bool,
    /// `VO_01_P01`.
    pub gvs_voice_key: String,
    /// Voice resource records that share this voice.
    pub gvs_records: Vec<usize>,
    /// Their resource keys (dialogue condition kind 5).
    pub gvs_resource_keys: Vec<u32>,
    pub pilot_ids: Vec<u32>,
    pub pilot: PilotNames,
    pub units: Vec<SlotUnit>,
    pub source: SlotSource,
    pub target: SlotTarget,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PilotNames {
    /// `pilot_list` full name key, `P001A01`.
    pub label: String,
    pub ja: Option<String>,
    pub en: Option<String>,
    pub zh_hant: Option<String>,
    pub short_ja: Option<String>,
    pub actor_ja: Option<String>,
    pub actor_en: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotUnit {
    pub unit_id: u32,
    /// GVS unit shell package name (`001gundam_001gundam_001`).
    pub package: Option<String>,
    pub model_number: Option<String>,
    /// The unit's first pilot (`character_list` `pilot_1`) is this slot's pilot.
    pub first_pilot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotSource {
    pub vot_pack: u32,
    pub memory_bank_pack: u32,
    pub stream_bank_pack: u32,
    pub stream_path_id: u32,
    /// `<sha1>.nus3audio` in the dump root.
    pub stream_file: String,
    pub stream_bytes: u64,
    pub track_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotTarget {
    pub voice_key: u32,
    pub stream_path_id: u32,
    pub vot_package: u32,
    pub bank_package: u32,
    /// `GVS_01_P01_0_01_ST_01`, the BINF name and the stream file name.
    pub bank_name: String,
    pub bank_id: u32,
    /// `raw_path_id` key `STREAMPATH_ST_GVS_01_P01_0`.
    pub raw_path_key: String,
    /// `091waveform/voice/pilot/gvs_01/GVS_01_P01_0_01_ST_01.nus3audio`.
    pub raw_path_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingSlot {
    pub stem: String,
    pub gvs_voice_key: String,
    pub gvs_records: Vec<usize>,
    pub pilot: PilotNames,
    pub unit_ids: Vec<u32>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BindingRule {
    /// The unit's first pilot is the slot's pilot.
    FirstPilot,
    /// The unit (a boss) is named by this slot only.
    SoleSlot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterBinding {
    pub entry_id: u32,
    pub character_name: String,
    pub stem: String,
    pub rule: BindingRule,
    /// Written into the row; `None` keeps the row's current name.
    pub pilot_name_short: Option<String>,
    pub pilot_name_full: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnboundRow {
    pub entry_id: u32,
    pub character_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitRows {
    pub gvs_unit: u32,
    /// OB `character_list` rows that are this unit: the GVS port row, and the
    /// OB row with the same id when both games name the same unit shell.
    pub ob_rows: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroup {
    pub key: u32,
    pub values: Vec<u32>,
}

pub fn port_dir(workspace: &Path) -> PathBuf {
    workspace.join(PORT_DIR)
}

pub fn manifest_path(workspace: &Path) -> PathBuf {
    port_dir(workspace).join(MANIFEST_FILE)
}

pub fn report_path(workspace: &Path) -> PathBuf {
    port_dir(workspace).join(REPORT_FILE)
}

/// `gvs_01` for `GVS_01_P01_0`: the game's stream folder of the series.
pub fn series_folder(stem: &str) -> String {
    format!("gvs_{}", &stem[4..6]).to_lowercase()
}

pub fn at9_path(workspace: &Path, slot: &PortSlot) -> PathBuf {
    stream_path_in(&port_dir(workspace).join("at9"), slot)
}

pub fn bnsf_path(workspace: &Path, slot: &PortSlot) -> PathBuf {
    stream_path_in(&port_dir(workspace).join("bnsf"), slot)
}

fn stream_path_in(root: &Path, slot: &PortSlot) -> PathBuf {
    root.join(series_folder(&slot.stem))
        .join(format!("{}.nus3audio", slot.target.bank_name))
}

/// Folder of the GVS vot pack files of a slot: `0.vot` and `1.kpkp`.
pub fn source_vot_dir(workspace: &Path, slot: &PortSlot) -> PathBuf {
    port_dir(workspace).join("source").join("vot").join(&slot.stem)
}

pub fn load_manifest(workspace: &Path) -> Result<PortManifest, String> {
    let path = manifest_path(workspace);
    let text = fs::read_to_string(&path)
        .map_err(|err| format!("Failed to read {}: {err}; run plan first", path.display()))?;
    let manifest: PortManifest = serde_json::from_str(&text)
        .map_err(|err| format!("{} is not a GVS voice port plan: {err}", path.display()))?;
    if manifest.format != MANIFEST_FORMAT || manifest.version != MANIFEST_VERSION {
        return Err(format!(
            "{} is {} v{}, expected {MANIFEST_FORMAT} v{MANIFEST_VERSION}",
            path.display(),
            manifest.format,
            manifest.version
        ));
    }
    Ok(manifest)
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    fs::write(path, text).map_err(|err| format!("Failed to write {}: {err}", path.display()))
}

/// The slots stage, build and deploy work on.
pub fn enabled_slots(manifest: &PortManifest) -> impl Iterator<Item = &PortSlot> {
    manifest.slots.iter().filter(|slot| slot.enabled)
}
