//! GUI tables the workspace edits: `hudidtable` (HUD type → screen pack),
//! `hud_list` (battle HUD skins) and the collection tables (titles, tags,
//! stamps, skills, reward images).
//!
//! Only pack columns and the enabled flag are editable, and only on existing
//! rows. Every new pack id must name an existing pack of the column's type:
//! `31` single-image packs or `1000` LMB screen packs. Column roles and types
//! are recorded in `docs/agent-sessions/2026-10-16-boot-packs-and-gui-inventory.md`.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::format::gui_field_table::{apply_cell_edits, decode_field_table, GuiCellEdit, GuiFieldTable};
use crate::format::gui_id_table::{apply_id_table_edits, decode_id_table, GuiIdTable, GuiIdTableEdit};
use crate::format::gui_pack_lookup::{
    resolve_pack_member, GuiPackContext, GuiPackIndex, GuiPackSource, GUI_TYPE_IMAGE, GUI_TYPE_LMB,
};
use crate::format::raw_path_id::backup_orig;

pub const FIELD_NUMBER: u32 = 0x1111_D441;
pub const FIELD_ENABLED: u32 = 0xFE2E_83D0;
pub const FIELD_DEBUG_NAME: u32 = 0xD139_963F;
pub const FIELD_DPLID: u32 = 0x7E82_C1E7;
pub const FIELD_DPL_ID: u32 = 0x3385_58B9;
pub const FIELD_DPLID_L: u32 = 0xC5A2_9798;
pub const FIELD_DPLID_R: u32 = 0x3FAD_AAFB;
pub const FIELD_TITLE_IMAGE: u32 = 0x5E34_905E;
pub const FIELD_TITLE_LMB: u32 = 0xF7F9_6DC3;
pub const FIELD_SKILL_NAME: u32 = 0x4029_052C;
pub const FIELD_SKILL_ICON: u32 = 0x4371_5A34;

/// `hud_list` row of skin number 0 (`hud_000`), the default battle HUD skin.
pub const HUD_LIST_DEFAULT_ROW: u32 = 0x437D_0FBF;
const HUD_LIST_TABLE_ID: &str = "hud-list";

pub const HUD_ID_TABLE_PACK: u32 = 0x1BC4_1B9E;
pub const HUD_LIST_PACK: u32 = 0x5444_0854;
pub const SHOUGOU_LIST_PACK: u32 = 0x0C94_8B3A;
pub const TAG_LIST_PACK: u32 = 0xE492_63F1;
pub const STAMP_LIST_PACK: u32 = 0xED5C_1B36;
pub const SKILL_LIST_PACK: u32 = 0xB338_D64D;
pub const REWARD_IMAGE_PACK: u32 = 0x8940_7144;
pub const NUMBER_IMAGE_PACK: u32 = 0x1E21_646B;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiPackFieldSpec {
    pub hash: u32,
    pub label: &'static str,
    pub required_type: u32,
    pub allow_zero: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiTableSpec {
    pub id: &'static str,
    pub pack_hash: u32,
    pub file_index: u32,
    pub number_field: u32,
    pub enabled_field: Option<u32>,
    pub label_field: Option<u32>,
    pub pack_fields: &'static [GuiPackFieldSpec],
}

const fn pack_field(hash: u32, label: &'static str, required_type: u32, allow_zero: bool) -> GuiPackFieldSpec {
    GuiPackFieldSpec {
        hash,
        label,
        required_type,
        allow_zero,
    }
}

const HUD_LIST_PACKS: &[GuiPackFieldSpec] = &[pack_field(FIELD_DPL_ID, "dpl_id", GUI_TYPE_LMB, false)];
const TITLE_PACKS: &[GuiPackFieldSpec] = &[
    pack_field(FIELD_TITLE_IMAGE, "image", GUI_TYPE_IMAGE, false),
    pack_field(FIELD_TITLE_LMB, "lmb", GUI_TYPE_LMB, false),
];
const LMB_PACK: &[GuiPackFieldSpec] = &[pack_field(FIELD_DPLID, "dplid", GUI_TYPE_LMB, false)];
const LMB_PACK_OR_EMPTY: &[GuiPackFieldSpec] = &[pack_field(FIELD_DPLID, "dplid", GUI_TYPE_LMB, true)];
const IMAGE_PACK: &[GuiPackFieldSpec] = &[pack_field(FIELD_DPLID, "dplid", GUI_TYPE_IMAGE, false)];
const STAMP_PACKS: &[GuiPackFieldSpec] = &[
    pack_field(FIELD_DPLID_L, "dplid_l", GUI_TYPE_IMAGE, true),
    pack_field(FIELD_DPLID_R, "dplid_r", GUI_TYPE_IMAGE, true),
];
const SKILL_PACKS: &[GuiPackFieldSpec] = &[pack_field(FIELD_SKILL_ICON, "icon", GUI_TYPE_IMAGE, false)];

const fn table(
    id: &'static str,
    pack_hash: u32,
    file_index: u32,
    enabled_field: Option<u32>,
    label_field: Option<u32>,
    pack_fields: &'static [GuiPackFieldSpec],
) -> GuiTableSpec {
    GuiTableSpec {
        id,
        pack_hash,
        file_index,
        number_field: FIELD_NUMBER,
        enabled_field,
        label_field,
        pack_fields,
    }
}

/// Every field table the GUI editors open. `0x89407144` file 2 is never read by
/// the OB EXE and is left out on purpose.
pub const GUI_TABLE_SPECS: &[GuiTableSpec] = &[
    table(HUD_LIST_TABLE_ID, HUD_LIST_PACK, 0, Some(FIELD_ENABLED), None, HUD_LIST_PACKS),
    table("shougou-titles", SHOUGOU_LIST_PACK, 0, Some(FIELD_ENABLED), Some(FIELD_DEBUG_NAME), TITLE_PACKS),
    table("shougou-list-1", SHOUGOU_LIST_PACK, 1, Some(FIELD_ENABLED), Some(FIELD_DEBUG_NAME), LMB_PACK),
    table("shougou-list-2", SHOUGOU_LIST_PACK, 2, Some(FIELD_ENABLED), Some(FIELD_DEBUG_NAME), IMAGE_PACK),
    table("shougou-list-3", SHOUGOU_LIST_PACK, 3, Some(FIELD_ENABLED), Some(FIELD_DEBUG_NAME), LMB_PACK),
    table("tag-list-0", TAG_LIST_PACK, 0, None, Some(FIELD_DEBUG_NAME), LMB_PACK_OR_EMPTY),
    table("tag-list-1", TAG_LIST_PACK, 1, None, Some(FIELD_DEBUG_NAME), LMB_PACK),
    table("tag-list-2", TAG_LIST_PACK, 2, None, Some(FIELD_DEBUG_NAME), IMAGE_PACK),
    table("stamp-list", STAMP_LIST_PACK, 0, Some(FIELD_ENABLED), Some(FIELD_DEBUG_NAME), STAMP_PACKS),
    table("skill-list", SKILL_LIST_PACK, 0, None, Some(FIELD_SKILL_NAME), SKILL_PACKS),
    table("reward-images-0", REWARD_IMAGE_PACK, 0, None, Some(FIELD_DEBUG_NAME), LMB_PACK),
    table("reward-images-1", REWARD_IMAGE_PACK, 1, None, Some(FIELD_DEBUG_NAME), LMB_PACK),
    table("number-images", NUMBER_IMAGE_PACK, 0, None, None, LMB_PACK_OR_EMPTY),
];

pub fn gui_table_spec(id: &str) -> Result<&'static GuiTableSpec, String> {
    GUI_TABLE_SPECS
        .iter()
        .find(|spec| spec.id == id)
        .ok_or_else(|| format!("Unknown GUI table {id}"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuiTableDocument {
    pub spec: GuiTableSpec,
    pub file_path: String,
    pub table: GuiFieldTable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudIdTableDocument {
    pub file_path: String,
    pub table: GuiIdTable,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudIdTableEdit {
    pub key: u32,
    pub dplid: u32,
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("Read {} failed: {e}", path.display()))
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    backup_orig(path)?;
    fs::write(path, bytes).map_err(|e| format!("Write {} failed: {e}", path.display()))
}

pub fn read_gui_table(table_id: &str, structure_json_path: &str) -> Result<GuiTableDocument, String> {
    let spec = gui_table_spec(table_id)?;
    let path = resolve_pack_member(Path::new(structure_json_path), spec.file_index)?;
    let table = decode_field_table(&read_bytes(&path)?)?;
    Ok(GuiTableDocument {
        spec: *spec,
        file_path: path.display().to_string(),
        table,
    })
}

/// Check every edit against the table's rules before any byte is written.
pub fn validate_gui_table_edits(
    spec: &GuiTableSpec,
    edits: &[GuiCellEdit],
    index: &GuiPackIndex,
) -> Result<(), String> {
    for edit in edits {
        if Some(edit.field_hash) == spec.enabled_field {
            if edit.value > 1 {
                return Err(format!(
                    "Row 0x{:08X}: enabled must be 0 or 1, got {}",
                    edit.row_id, edit.value
                ));
            }
            if spec.id == HUD_LIST_TABLE_ID && edit.row_id == HUD_LIST_DEFAULT_ROW && edit.value == 0 {
                return Err(format!(
                    "Row 0x{HUD_LIST_DEFAULT_ROW:08X} is the default HUD skin (number 0); it must stay enabled"
                ));
            }
            continue;
        }
        let field = spec
            .pack_fields
            .iter()
            .find(|field| field.hash == edit.field_hash)
            .ok_or_else(|| format!("Field 0x{:08X} is read-only in {}", edit.field_hash, spec.id))?;
        index
            .require(edit.value, field.required_type, field.allow_zero)
            .map_err(|e| format!("Row 0x{:08X} {}: {e}", edit.row_id, field.label))?;
    }
    Ok(())
}

pub fn editable_fields(spec: &GuiTableSpec) -> Vec<u32> {
    spec.pack_fields
        .iter()
        .map(|field| field.hash)
        .chain(spec.enabled_field)
        .collect()
}

pub fn write_gui_table(
    table_id: &str,
    structure_json_path: &str,
    edits: &[GuiCellEdit],
    context: &GuiPackContext,
) -> Result<GuiTableDocument, String> {
    let spec = gui_table_spec(table_id)?;
    let path = resolve_pack_member(Path::new(structure_json_path), spec.file_index)?;
    let source = read_bytes(&path)?;
    let index = GuiPackIndex::build(context)?;
    validate_gui_table_edits(spec, edits, &index)?;
    let edited = apply_cell_edits(&source, edits, &editable_fields(spec))?;
    write_bytes(&path, &edited)?;
    read_gui_table(table_id, structure_json_path)
}

pub fn read_hud_id_table(structure_json_path: &str) -> Result<HudIdTableDocument, String> {
    let path = resolve_pack_member(Path::new(structure_json_path), 0)?;
    let table = decode_id_table(&read_bytes(&path)?)?;
    if table.record_size != 4 {
        return Err(format!(
            "hudidtable records are {} bytes; expected 4",
            table.record_size
        ));
    }
    Ok(HudIdTableDocument {
        file_path: path.display().to_string(),
        table,
    })
}

/// Rows whose current pack does not exist are read-only (their HUD types are
/// not opened by OB); a new pack must exist and be an LMB screen pack.
pub fn validate_hud_id_table_edits(
    table: &GuiIdTable,
    edits: &[HudIdTableEdit],
    index: &GuiPackIndex,
) -> Result<(), String> {
    for edit in edits {
        let row = table
            .rows
            .iter()
            .find(|row| row.key == edit.key)
            .ok_or_else(|| format!("HUD type 0x{:08X} is not in hudidtable", edit.key))?;
        let current = row.words.first().copied().unwrap_or(0);
        if index.status(current)?.source == GuiPackSource::Missing {
            return Err(format!(
                "HUD type {} points at a pack that does not exist in OB; the row is read-only",
                edit.key as i32
            ));
        }
        index
            .require(edit.dplid, GUI_TYPE_LMB, false)
            .map_err(|e| format!("HUD type {}: {e}", edit.key as i32))?;
    }
    Ok(())
}

pub fn write_hud_id_table(
    structure_json_path: &str,
    edits: &[HudIdTableEdit],
    context: &GuiPackContext,
) -> Result<HudIdTableDocument, String> {
    let document = read_hud_id_table(structure_json_path)?;
    let path = Path::new(&document.file_path);
    let source = read_bytes(path)?;
    let index = GuiPackIndex::build(context)?;
    validate_hud_id_table_edits(&document.table, edits, &index)?;
    let word_edits: Vec<GuiIdTableEdit> = edits
        .iter()
        .map(|edit| GuiIdTableEdit {
            key: edit.key,
            word_index: 0,
            value: edit.dplid,
        })
        .collect();
    let edited = apply_id_table_edits(&source, &word_edits)?;
    write_bytes(path, &edited)?;
    read_hud_id_table(structure_json_path)
}
