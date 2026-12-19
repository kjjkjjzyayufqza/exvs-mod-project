//! `fhm2d_tool story validate --units <character_id_table.bin> --pack-dir <dir> ...`: every unit a chapter puts on
//! the field must exist in the game data. The game loads a unit's six packs by the hashes of its
//! `character_id_table` row; a pack the game does not ship stops the FHM2D loader with an access violation (the
//! first AGE run: `Can't open file 0xC57855F7.fhm2d`, the OB mission mob Gafran), so a missing row or pack is refused
//! at authoring time.

use super::model::{MachineRule, UnitRef};
use super::StoryPack;
use crate::exvs2_json_cli::character_id_table::{parse_character_id_table, CharacterIdTableRow};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// File extensions the game opens a pack under: plain FHM2D and the encrypted VGS4 container.
const PACK_EXTENSIONS: [&str; 2] = ["fhm2d", "vgsht2"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitsReport {
    pub units: Vec<UnitReport>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitReport {
    pub unit: u32,
    /// `chapter key: actor key` (or `stage.machine`) places that use the unit.
    pub used_by: Vec<String>,
    /// Each of the six packs with the folder file it was found as.
    pub packs: BTreeMap<String, String>,
}

/// The numeric units of every chapter, with where each one is used.
fn units_in_use(pack: &StoryPack) -> BTreeMap<u32, Vec<String>> {
    let mut units: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for chapter in &pack.chapters {
        if let MachineRule::Fixed { unit } = chapter.stage.machine {
            units.entry(unit).or_default().push(format!("{}: stage.machine", chapter.key));
        }
        for actor in &chapter.actors {
            if let UnitRef::Id(unit) = actor.unit {
                units.entry(unit).or_default().push(format!("{}: {}", chapter.key, actor.key));
            }
        }
    }
    units
}

/// The upper-case `0x%08X.<ext>` file names of every pack folder.
fn pack_files(pack_dirs: &[&Path]) -> Result<BTreeMap<String, String>, String> {
    if pack_dirs.is_empty() {
        return Err("--units needs at least one --pack-dir (data\\x64\\mod, data\\x64\\dplcache_release)".to_string());
    }
    let mut files = BTreeMap::new();
    for dir in pack_dirs {
        for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((stem, extension)) = name.rsplit_once('.') else {
                continue;
            };
            if PACK_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()) {
                files
                    .entry(stem.to_ascii_uppercase().replace("0X", "0x"))
                    .or_insert_with(|| entry.path().display().to_string());
            }
        }
    }
    Ok(files)
}

fn row_packs(row: &CharacterIdTableRow) -> [(&'static str, u32); 6] {
    [
        ("model", row.model as u32),
        ("effect", row.effect as u32),
        ("sound", row.sound as u32),
        ("param", row.param as u32),
        ("msc", row.msc as u32),
        ("motion", row.motion as u32),
    ]
}

/// Checks every unit of the pack against the id table and the pack folders; any missing row or pack is an error that
/// names the unit, its users and the missing hashes.
pub fn check_units(pack: &StoryPack, id_table: &Path, pack_dirs: &[&Path]) -> Result<UnitsReport, String> {
    let bytes = fs::read(id_table).map_err(|e| format!("{}: {e}", id_table.display()))?;
    let table = parse_character_id_table(&bytes).map_err(|e| format!("{}: {e}", id_table.display()))?;
    let rows: BTreeMap<u32, &CharacterIdTableRow> =
        table.rows.iter().map(|row| (row.character_id as u32, row)).collect();
    let files = pack_files(pack_dirs)?;

    let mut problems: BTreeSet<String> = BTreeSet::new();
    let mut units = Vec::new();
    for (unit, used_by) in units_in_use(pack) {
        let users = used_by.join(", ");
        let Some(row) = rows.get(&unit) else {
            problems.insert(format!("unit {unit} ({users}): no row in {}", id_table.display()));
            continue;
        };
        let mut packs = BTreeMap::new();
        for (column, hash) in row_packs(row) {
            let name = format!("0x{hash:08X}");
            match files.get(&name) {
                Some(path) if hash != 0 => {
                    packs.insert(column.to_string(), path.clone());
                }
                _ => {
                    problems.insert(format!("unit {unit} ({users}): {column} pack {name} is in none of the pack folders"));
                }
            }
        }
        units.push(UnitReport { unit, used_by, packs });
    }
    if problems.is_empty() {
        Ok(UnitsReport { units })
    } else {
        Err(problems.into_iter().collect::<Vec<_>>().join("\n"))
    }
}
