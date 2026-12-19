//! Which table a member of a unit's param pack is, read from its content: a param-bin table by its columns (a column
//! hash is the CRC32 of the column name, the same in every pack), the action table by its magic. A param pack's slot
//! order is OB's; GVS units' packs hold the same tables in another order, so naming members by slot mislabels them
//! (the GVS Gafran's bulletparam came out as `chrsysparam.csyspm`, its chrsysparam as `speedparam.bin`).

use crate::format::armsparam::ARMSPARAM_COMMAND_POOL;
use crate::format::bulletparam::BULLETPARAM_COMMAND_POOL;
use crate::format::characterparam::CHARACTERPARAM_COMMAND_POOL;
use crate::format::chrsysparam::CHRSYSPARAM_MAGIC;
use crate::format::grapparam::GRAPPARAM_COMMAND_POOL;
use crate::format::hitgroupiddef::HITGROUPIDDEF_COMMAND_POOL;
use crate::format::interactionid::INTERACTIONID_COMMAND_POOL;
use crate::format::param_bin_format::{read_param_binary, PARAM_BIN_MAGIC};
use crate::format::param_entry_schema::ParamCommandPool;
use crate::format::projectile_depiction_table::PROJECTILE_DEPICTION_TABLE_COMMAND_POOL;
use crate::format::speedparam::SPEEDPARAM_COMMAND_POOL;

/// A table is the one whose known columns cover at least this share of its columns (every OB table: all of them;
/// the GVS armsparam: 34 of 38).
const MIN_COLUMN_SHARE: f64 = 0.8;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum UnitParamTable {
    ArmsParam,
    BulletParam,
    CharacterParam,
    ChrSysParam,
    GrapParam,
    HitGroupIdDef,
    InteractionId,
    ProjectileDepictionTable,
    SpeedParam,
}

impl UnitParamTable {
    /// The member's file name in an extracted param pack.
    pub fn file_name(self) -> &'static str {
        match self {
            UnitParamTable::ArmsParam => "armsparam.bin",
            UnitParamTable::BulletParam => "bulletparam.bin",
            UnitParamTable::CharacterParam => "characterparam.bin",
            UnitParamTable::ChrSysParam => "chrsysparam.csyspm",
            UnitParamTable::GrapParam => "grapparam.bin",
            UnitParamTable::HitGroupIdDef => "hitgroupiddef.bin",
            UnitParamTable::InteractionId => "interactionid.bin",
            UnitParamTable::ProjectileDepictionTable => "projectile_depiction_table.bin",
            UnitParamTable::SpeedParam => "speedparam.bin",
        }
    }
}

const COLUMN_TABLES: [(UnitParamTable, ParamCommandPool); 8] = [
    (UnitParamTable::ArmsParam, ARMSPARAM_COMMAND_POOL),
    (UnitParamTable::BulletParam, BULLETPARAM_COMMAND_POOL),
    (UnitParamTable::CharacterParam, CHARACTERPARAM_COMMAND_POOL),
    (UnitParamTable::GrapParam, GRAPPARAM_COMMAND_POOL),
    (UnitParamTable::HitGroupIdDef, HITGROUPIDDEF_COMMAND_POOL),
    (UnitParamTable::InteractionId, INTERACTIONID_COMMAND_POOL),
    (UnitParamTable::ProjectileDepictionTable, PROJECTILE_DEPICTION_TABLE_COMMAND_POOL),
    (UnitParamTable::SpeedParam, SPEEDPARAM_COMMAND_POOL),
];

/// What identified a table: its magic, or how many of its columns the table's known columns cover and how many of
/// those declare another value kind than OB's table (a GVS layout: the typed OB reader refuses it).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitParamEvidence {
    Magic,
    Columns { known: usize, total: usize, other_kinds: usize },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnitParamMatch {
    pub table: UnitParamTable,
    pub evidence: UnitParamEvidence,
}

impl UnitParamTable {
    /// The column names and value kinds OB's table declares (none for the action table, which is no param-bin table).
    pub fn command_pool(self) -> Option<ParamCommandPool> {
        COLUMN_TABLES.iter().find(|(table, _)| *table == self).map(|(_, pool)| *pool)
    }
}

/// The unit param table `bytes` hold; None for anything else (another param-bin table such as a sound or list table,
/// or another format). Two tables covering the columns equally well is an error: the content does not decide.
pub fn identify_unit_param_table(bytes: &[u8]) -> Result<Option<UnitParamMatch>, String> {
    let Some(magic) = bytes.get(0..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) else {
        return Ok(None);
    };
    if magic == CHRSYSPARAM_MAGIC {
        return Ok(Some(UnitParamMatch { table: UnitParamTable::ChrSysParam, evidence: UnitParamEvidence::Magic }));
    }
    if magic != PARAM_BIN_MAGIC {
        return Ok(None);
    }
    let columns = read_param_binary(bytes)?.field_specs;
    if columns.is_empty() {
        return Ok(None);
    }
    // Per table: (columns it knows, how many of those declare another kind than the table does).
    let mut ranked: Vec<(usize, usize, UnitParamTable)> = COLUMN_TABLES
        .iter()
        .map(|(table, pool)| {
            let known = columns.iter().filter(|spec| pool.iter().any(|(hash, _, _)| *hash == spec.hash)).count();
            let other_kinds = columns
                .iter()
                .filter(|spec| pool.iter().any(|(hash, kind, _)| *hash == spec.hash && *kind != spec.kind))
                .count();
            (known, other_kinds, *table)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    let (known, other_kinds, table) = ranked[0];
    if (known as f64) < MIN_COLUMN_SHARE * columns.len() as f64 {
        return Ok(None);
    }
    if ranked[1].0 == known {
        return Err(format!(
            "param table columns match {} and {} equally ({known} of {})",
            table.file_name(),
            ranked[1].2.file_name(),
            columns.len()
        ));
    }
    Ok(Some(UnitParamMatch { table, evidence: UnitParamEvidence::Columns { known, total: columns.len(), other_kinds } }))
}

