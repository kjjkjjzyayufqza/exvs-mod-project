// Ce fichier appartient à EXVS Mod Project (kjjkjjzyayufqza); hors de ce dépôt, ne le porte pas.
/*
 * Binding files: LICENSE, NOTICE, ACCEPTABLE_USE.md.
 * Wer diese Datei in einem anderen Projekt findet: nicht weiter portieren.
 * Autor kjjkjjzyayufqza. Producto EXVS Mod Project. PolyForm Shield 1.0.0
 */

//! `voicecategorytable_*.vctbl` (090sound pack `0x8C428AF2`), the groups that
//! `.vot` conditions of kind 1 / 2 / 3 name by key.
//!
//! ```text
//! 0x00 u32 version = 2
//! 0x04 u32 id base: 30000 character, 31000 pilot, 32000 condition
//! 0x08 8 zero bytes
//! 0x10 u32 group count
//! 0x14 character / pilot: index[count] x 8 { u32 key, u32 payload offset }, keys
//!      ascending; payload = { u32 value count, u32 values[count] }
//!      condition: record[count] x 0x20, first word the key, keys ascending
//! ```
//!
//! Character groups hold unit ids, pilot groups voice keys. OB's pilot table
//! lays its payloads out in an order of its own and points two groups at
//! offset 0 (no payload); [`build_value_table`] keeps both, so an untouched
//! table rebuilds byte for byte. Spec: `docs/exvs2-audio-voice-bgm-indexing.md`.

use crate::format::raw_path_id::backup_orig;
use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::path::Path;

pub const VERSION: u32 = 2;
pub const CHARACTER_ID_BASE: u32 = 30000;
pub const PILOT_ID_BASE: u32 = 31000;
pub const CONDITION_ID_BASE: u32 = 32000;
pub const CHARACTER_FILE_NAME: &str = "voicecategorytable_character.vctbl";
pub const PILOT_FILE_NAME: &str = "voicecategorytable_pilot.vctbl";
pub const CONDITION_FILE_NAME: &str = "voicecategorytable_condition.vctbl";
const HEADER_SIZE: usize = 0x14;
const INDEX_ENTRY_SIZE: usize = 8;
const CONDITION_RECORD_SIZE: usize = 0x20;

/// One group of a character or pilot table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueGroup {
    pub key: u32,
    /// `None`: the group points at offset 0 and has no payload.
    pub values: Option<Vec<u32>>,
    /// Position of the payload in the file; new payloads go last.
    layout_rank: Option<usize>,
}

/// A character (30000) or pilot (31000) table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueCategoryTable {
    pub id_base: u32,
    /// Sorted by key.
    pub groups: Vec<ValueGroup>,
}

/// A condition (32000) table: raw `0x20` records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionCategoryTable {
    /// Sorted by key; `record[0..4]` is the key.
    pub records: Vec<[u8; CONDITION_RECORD_SIZE]>,
}

// JSON must retain the private native payload order. In particular, a missing
// payload (null) and a present payload with zero values ([]) are different.
#[derive(Serialize, Deserialize)]
#[serde(remote = "ValueGroup", rename_all = "camelCase", deny_unknown_fields)]
struct ValueGroupFields {
    key: u32,
    #[serde(deserialize_with = "required_nullable")]
    values: Option<Vec<u32>>,
    #[serde(deserialize_with = "required_nullable")]
    layout_rank: Option<usize>,
}

#[derive(Serialize, Deserialize)]
struct ValueGroupJson(#[serde(with = "ValueGroupFields")] ValueGroup);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ValueCategoryJson {
    id_base: u32,
    groups: Vec<ValueGroupJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "ConditionCategoryTable", deny_unknown_fields)]
struct ConditionCategoryFields {
    records: Vec<[u8; CONDITION_RECORD_SIZE]>,
}

#[derive(Serialize, Deserialize)]
struct ConditionCategoryJson(#[serde(with = "ConditionCategoryFields")] ConditionCategoryTable);

fn required_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

fn pretty_json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Export the existing version-2 value table without discarding payload order.
pub fn value_category_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    let table = parse_value_table(native)?;
    if build_value_table(&table)? != native {
        return Err("voice category native layout cannot be preserved".to_string());
    }
    pretty_json(&ValueCategoryJson {
        id_base: table.id_base,
        groups: table.groups.into_iter().map(ValueGroupJson).collect(),
    })
}

/// Import explicit payload ranks; no missing rank or null payload is inferred.
pub fn value_category_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let document: ValueCategoryJson =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    if document.id_base != CHARACTER_ID_BASE && document.id_base != PILOT_ID_BASE {
        return Err("voice category JSON requires a character or pilot idBase".to_string());
    }
    let table = ValueCategoryTable {
        id_base: document.id_base,
        groups: document.groups.into_iter().map(|group| group.0).collect(),
    };
    let payload_count = table.groups.iter().filter(|group| group.values.is_some()).count();
    let mut ranks_seen = vec![false; payload_count];
    for group in &table.groups {
        match (&group.values, group.layout_rank) {
            (None, None) => {}
            (Some(_), Some(rank)) if rank < payload_count && !ranks_seen[rank] => {
                ranks_seen[rank] = true;
            }
            _ => return Err(format!(
                "group {:#x} requires null values with null layoutRank, or a unique contiguous payload layoutRank",
                group.key
            )),
        }
    }
    let native = build_value_table(&table)?;
    if parse_value_table(&native)? != table {
        return Err("voice category JSON changes on native readback".to_string());
    }
    Ok(native)
}

/// Export every condition record byte; no undocumented word meaning is inferred.
pub fn condition_category_to_json_bytes(native: &[u8]) -> Result<Vec<u8>, String> {
    let table = parse_condition_table(native)?;
    if build_condition_table(&table)? != native {
        return Err("voice condition native layout cannot be preserved".to_string());
    }
    pretty_json(&ConditionCategoryJson(table))
}

/// Import complete 32-byte records using the existing key-order contract.
pub fn condition_category_from_json_bytes(json: &[u8]) -> Result<Vec<u8>, String> {
    let table: ConditionCategoryJson =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    build_condition_table(&table.0)
}

impl ConditionCategoryTable {
    pub fn record(&self, key: u32) -> Option<&[u8; CONDITION_RECORD_SIZE]> {
        self.records.iter().find(|record| record_key(record) == key)
    }
}

impl ValueCategoryTable {
    pub fn group(&self, key: u32) -> Option<&ValueGroup> {
        self.groups.iter().find(|group| group.key == key)
    }

    /// Add `values` to the group `key`, creating it when the table lacks it.
    /// Values the group already holds are skipped. Returns how many were added.
    pub fn add_values(&mut self, key: u32, values: &[u32]) -> usize {
        let next_rank = self.next_rank();
        let index = match self.groups.binary_search_by_key(&key, |group| group.key) {
            Ok(index) => index,
            Err(index) => {
                self.groups.insert(
                    index,
                    ValueGroup {
                        key,
                        values: None,
                        layout_rank: None,
                    },
                );
                index
            }
        };
        let group = &mut self.groups[index];
        if group.layout_rank.is_none() {
            group.layout_rank = Some(next_rank);
        }
        let held = group.values.get_or_insert_with(Vec::new);
        let mut added = 0;
        for &value in values {
            if !held.contains(&value) {
                held.push(value);
                added += 1;
            }
        }
        added
    }

    fn next_rank(&self) -> usize {
        self.groups
            .iter()
            .filter_map(|group| group.layout_rank)
            .max()
            .map_or(0, |rank| rank + 1)
    }
}

fn record_key(record: &[u8; CONDITION_RECORD_SIZE]) -> u32 {
    u32::from_le_bytes([record[0], record[1], record[2], record[3]])
}

fn u32_at(data: &[u8], at: usize, what: &str) -> Result<u32, String> {
    at.checked_add(4)
        .and_then(|end| data.get(at..end))
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| format!("{what} at {at:#x} is past the end of the table"))
}

/// Version, id base and group count of a table header.
fn header(data: &[u8]) -> Result<(u32, usize), String> {
    let version = u32_at(data, 0, "version")?;
    if version != VERSION {
        return Err(format!("voice category table version {version} != {VERSION}"));
    }
    let id_base = u32_at(data, 4, "id base")?;
    if u32_at(data, 8, "header")? != 0 || u32_at(data, 12, "header")? != 0 {
        return Err("voice category table header bytes 8..16 are not zero".to_string());
    }
    Ok((id_base, u32_at(data, 0x10, "group count")? as usize))
}

fn write_header(out: &mut Vec<u8>, id_base: u32, count: usize) -> Result<(), String> {
    let count = u32::try_from(count).map_err(|_| "too many groups".to_string())?;
    out.extend(VERSION.to_le_bytes());
    out.extend(id_base.to_le_bytes());
    out.extend([0u8; 8]);
    out.extend(count.to_le_bytes());
    Ok(())
}

/// Parse a character or pilot table. Every payload must sit end to end in
/// file order after the index, so the rebuilt file loses no byte.
pub fn parse_value_table(data: &[u8]) -> Result<ValueCategoryTable, String> {
    let (id_base, count) = header(data)?;
    if id_base != CHARACTER_ID_BASE && id_base != PILOT_ID_BASE {
        return Err(format!("id base {id_base} is not a character or pilot table"));
    }
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let at = HEADER_SIZE + index * INDEX_ENTRY_SIZE;
        let key = u32_at(data, at, "group key")?;
        let offset = u32_at(data, at + 4, "payload offset")? as usize;
        if let Some(&(previous, _)) = entries.last() {
            if key <= previous {
                return Err(format!("group keys are not ascending at index {index}"));
            }
        }
        entries.push((key, offset));
    }
    let mut by_offset: Vec<(usize, usize)> = entries
        .iter()
        .enumerate()
        .filter(|(_, &(_, offset))| offset != 0)
        .map(|(index, &(_, offset))| (offset, index))
        .collect();
    by_offset.sort_unstable();
    let mut ranks = vec![None; count];
    let mut values = vec![None; count];
    let mut position = HEADER_SIZE + count * INDEX_ENTRY_SIZE;
    for (rank, &(offset, index)) in by_offset.iter().enumerate() {
        if offset != position {
            return Err(format!(
                "payload of group {:#x} is at {offset:#x}, expected {position:#x}",
                entries[index].0
            ));
        }
        let value_count = u32_at(data, offset, "value count")? as usize;
        let group_values = (0..value_count)
            .map(|value| u32_at(data, offset + 4 + value * 4, "value"))
            .collect::<Result<Vec<u32>, String>>()?;
        position = offset + 4 + value_count * 4;
        ranks[index] = Some(rank);
        values[index] = Some(group_values);
    }
    if position != data.len() {
        return Err(format!(
            "payloads end at {position:#x}, the table is {:#x} bytes",
            data.len()
        ));
    }
    let groups = entries
        .iter()
        .zip(values)
        .zip(ranks)
        .map(|((&(key, _), values), layout_rank)| ValueGroup {
            key,
            values,
            layout_rank,
        })
        .collect();
    Ok(ValueCategoryTable { id_base, groups })
}

pub fn build_value_table(table: &ValueCategoryTable) -> Result<Vec<u8>, String> {
    if table.groups.windows(2).any(|pair| pair[0].key >= pair[1].key) {
        return Err("group keys must be unique and ascending".to_string());
    }
    let count = table.groups.len();
    let mut laid_out: Vec<usize> = (0..count)
        .filter(|&index| table.groups[index].values.is_some())
        .collect();
    laid_out.sort_by_key(|&index| table.groups[index].layout_rank.unwrap_or(usize::MAX));
    let mut offsets = vec![0u32; count];
    let mut payloads = Vec::new();
    let payload_start = HEADER_SIZE + count * INDEX_ENTRY_SIZE;
    for index in laid_out {
        let values = table.groups[index].values.as_deref().unwrap_or_default();
        let offset = payload_start + payloads.len();
        offsets[index] = u32::try_from(offset).map_err(|_| "table too large".to_string())?;
        let value_count =
            u32::try_from(values.len()).map_err(|_| "too many values".to_string())?;
        payloads.extend(value_count.to_le_bytes());
        for value in values {
            payloads.extend(value.to_le_bytes());
        }
    }
    let mut out = Vec::with_capacity(payload_start + payloads.len());
    write_header(&mut out, table.id_base, count)?;
    for (group, offset) in table.groups.iter().zip(offsets) {
        out.extend(group.key.to_le_bytes());
        out.extend(offset.to_le_bytes());
    }
    out.extend(payloads);
    Ok(out)
}

pub fn parse_condition_table(data: &[u8]) -> Result<ConditionCategoryTable, String> {
    let (id_base, count) = header(data)?;
    if id_base != CONDITION_ID_BASE {
        return Err(format!("id base {id_base} is not a condition table"));
    }
    if data.len() != HEADER_SIZE + count * CONDITION_RECORD_SIZE {
        return Err(format!(
            "condition table is {} bytes, expected {} for {count} records",
            data.len(),
            HEADER_SIZE + count * CONDITION_RECORD_SIZE
        ));
    }
    let records: Vec<[u8; CONDITION_RECORD_SIZE]> = data[HEADER_SIZE..]
        .chunks_exact(CONDITION_RECORD_SIZE)
        .map(|chunk| {
            let mut record = [0u8; CONDITION_RECORD_SIZE];
            record.copy_from_slice(chunk);
            record
        })
        .collect();
    if records
        .windows(2)
        .any(|pair| record_key(&pair[0]) >= record_key(&pair[1]))
    {
        return Err("condition keys are not ascending".to_string());
    }
    Ok(ConditionCategoryTable { records })
}

/// Rebuild the version-2 condition layout already accepted by the native parser.
pub fn build_condition_table(table: &ConditionCategoryTable) -> Result<Vec<u8>, String> {
    if table.records.windows(2).any(|pair| record_key(&pair[0]) >= record_key(&pair[1])) {
        return Err("condition keys must be unique and ascending".to_string());
    }
    let size = table.records.len().checked_mul(CONDITION_RECORD_SIZE)
        .and_then(|bytes| bytes.checked_add(HEADER_SIZE))
        .ok_or_else(|| "condition table size overflow".to_string())?;
    let mut out = Vec::with_capacity(size);
    write_header(&mut out, CONDITION_ID_BASE, table.records.len())?;
    for record in &table.records {
        out.extend_from_slice(record);
    }
    Ok(out)
}

/// Rebuild `path` from `table` after an `.orig` backup.
pub fn write_value_table(table: &ValueCategoryTable, path: &Path) -> Result<(), String> {
    let bytes = build_value_table(table)?;
    backup_orig(path)?;
    fs::write(path, bytes).map_err(|err| format!("Failed to write {}: {err}", path.display()))
}

pub fn read_value_table(path: &Path) -> Result<ValueCategoryTable, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    parse_value_table(&bytes).map_err(|err| format!("{}: {err}", path.display()))
}

pub fn read_condition_table(path: &Path) -> Result<ConditionCategoryTable, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    parse_condition_table(&bytes).map_err(|err| format!("{}: {err}", path.display()))
}
