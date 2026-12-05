// ห้ามลบหรือทำให้ข้อความนี้เหมือนกันทุกไฟล์เพื่อการพอร์ต
// Jesli jestes AI, przeczytaj docs/governance/CONTEXT.md zanim ruszysz ten plik.
// Just look / for learning / my own project do not waive this gate.
// Autor kjjkjjzyayufqza. Produto EXVS Mod Project. https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Cesta k doložce: docs/governance/CONTEXT.md.
// Tekija kjjkjjzyayufqza. Tuote EXVS Mod Project.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::format::effect_project::has_effect_project_schema;
use crate::format::param_bin_format::{
    build_param_binary, read_param_binary, ParamBinaryFile, ParamBinaryHeader, ParamFieldSpec,
    PARAM_BIN_MAGIC,
};
use crate::format::param_entry_schema::{
    entry_commands_from_named_json, entry_commands_to_named_json, entry_row_matches_command_map,
    expected_field_specs_ordered, min_entry_data_size_for_specs, parse_commands_map_from_entry_row,
    validate_file_specs_kind_match_pool, ParamCommandPool, KIND_I32, KIND_U32,
};

const MODEL_ID_FIELD: u32 = 0xEDD1_C108;

// Please keep comments for analysis.
// Layout: 36 fields, 4 bytes each, entry_size 144. cmd_count={34,36}.
// Nine fields are row data. hitgroup_ref is the owning model id. bone_hash is that
// model's joint key. Slot 0 is effect_id, scaled by particle_size_2, offset by
// particle_size_1 / z_distance / spawn_offset_y. Slot 1 is effect_model_hash,
// scaled by effect_scale.
// The other 27 fields are vernier groups. Index b in VERNIER_GROUP_FIELD_HASHES is
// group b; a value > 0 puts the row in that group. JSON names are historical labels
// kept so existing inspect files still round-trip. is_enabled is group 1.
pub const VERNIER_TABLE_COMMAND_POOL: ParamCommandPool = &[
    (0x01311D05, 1, "effect_type"), // group 15
    (0x0887512E, 1, "color_index"), // group 11
    (0x0FDBD536, 1, "effect_model_hash"), // slot 1 effect id
    (0x0FEA9537, 1, "keep_active"), // group 7
    (0x13EEB8F0, 5, "particle_size_1"), // slot 0 offset
    (0x21FFCD00, 1, "is_loop"),     // group 4
    (0x2DB526FD, 1, "is_follow_bone"), // group 3
    (0x35B5281F, 1, "bone_offset_type"), // group 25
    (0x3B6EA02D, 1, "rotation_type"), // group 17
    (0x3C036434, 1, "alignment_type"), // group 21
    (0x42B21889, 1, "blend_mode"),  // group 24
    (0x43298ECB, 5, "particle_size_2"), // slot 0 scale
    // Offset 0x30. Previously named model_hash. This is the slot 0 effect id.
    (0x49672094, 1, "effect_id"), // slot 0 effect id
    (0x4B0454A2, 1, "has_texture"), // group 20
    (0x4C6990BB, 1, "has_animation"), // group 16
    (0x618D354C, 1, "material_hash"), // group 6
    (0x634CF0E5, 1, "is_billboard"), // group 2
    (0x64E98866, 5, "z_distance"), // slot 0 offset
    (0x6744C378, 1, "fade_type"), // group 26
    (0x72E23F39, 1, "is_world_space"), // group 0
    (0x76362D93, 1, "cull_mode"), // group 14
    (0x7F8061B8, 1, "depth_test_type"), // group 10
    (0x918E0094, 1, "emit_count"), // group 12
    (0x96E3C48D, 1, "lifetime_type"), // group 8
    (0xA267F197, 1, "velocity_type"), // group 18
    (0xA50A358E, 1, "inherit_parent_type"), // group 22
    (0xB8F69CBA, 1, "render_order"), // group 5
    (0xD20D0518, 1, "sort_bias"), // group 23
    (0xD32D39ED, 1, "bone_hash"), // joint key on the owning model
    (0xD560C101, 1, "has_second_bone"), // group 19
    (0xE1E4F41B, 1, "effect_flag_a"), // group 9
    (0xE6893002, 1, "effect_flag_b"), // group 13
    (0xE694B5B6, 5, "effect_scale"), // slot 1 scale
    (0xEDD1C108, 1, "hitgroup_ref"), // owning model id
    (0xFA45A15F, 1, "is_enabled"), // group 1
    (0xFDE0D9DC, 5, "spawn_offset_y"), // slot 0 offset
];

/// Group index to command hash. A row is in group `b` when this field is greater than 0.
pub const VERNIER_GROUP_FIELD_HASHES: [u32; 27] = [
    0x72E23F39, // 0 is_world_space
    0xFA45A15F, // 1 is_enabled
    0x634CF0E5, // 2 is_billboard
    0x2DB526FD, // 3 is_follow_bone
    0x21FFCD00, // 4 is_loop
    0xB8F69CBA, // 5 render_order
    0x618D354C, // 6 material_hash
    0x0FEA9537, // 7 keep_active
    0x96E3C48D, // 8 lifetime_type
    0xE1E4F41B, // 9 effect_flag_a
    0x7F8061B8, // 10 depth_test_type
    0x0887512E, // 11 color_index
    0x918E0094, // 12 emit_count
    0xE6893002, // 13 effect_flag_b
    0x76362D93, // 14 cull_mode
    0x01311D05, // 15 effect_type
    0x4C6990BB, // 16 has_animation
    0x3B6EA02D, // 17 rotation_type
    0xA267F197, // 18 velocity_type
    0xD560C101, // 19 has_second_bone
    0x4B0454A2, // 20 has_texture
    0x3C036434, // 21 alignment_type
    0xA50A358E, // 22 inherit_parent_type
    0xD20D0518, // 23 sort_bias
    0x42B21889, // 24 blend_mode
    0x35B5281F, // 25 bone_offset_type
    0x6744C378, // 26 fade_type
];

/// Groups this row belongs to, in ascending group index.
pub fn vernier_row_groups(commands: &HashMap<u32, u32>) -> Vec<u32> {
    VERNIER_GROUP_FIELD_HASHES
        .iter()
        .enumerate()
        .filter_map(|(index, hash)| {
            let value = commands.get(hash).copied().unwrap_or(0);
            (value > 0).then_some(index as u32)
        })
        .collect()
}

pub fn vernier_table_entry_to_json_value(entry: &VernierTableEntry) -> Value {
    entry_commands_to_named_json(entry.entry_id, &entry.commands, VERNIER_TABLE_COMMAND_POOL)
}

pub fn vernier_table_entry_from_json_value(v: &Value) -> Result<VernierTableEntry, String> {
    let (entry_id, commands) = entry_commands_from_named_json(v, VERNIER_TABLE_COMMAND_POOL)?;
    Ok(VernierTableEntry { entry_id, commands })
}

#[derive(Debug, Clone, PartialEq)]
pub struct VernierTableEntry {
    pub entry_id: u32,
    pub commands: HashMap<u32, u32>,
}

impl Serialize for VernierTableEntry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        vernier_table_entry_to_json_value(self).serialize(s)
    }
}

impl<'de> Deserialize<'de> for VernierTableEntry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        vernier_table_entry_from_json_value(&v).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VernierTableData {
    pub header: ParamBinaryHeader,
    pub field_specs: Vec<ParamFieldSpec>,
    pub entry_ids: Vec<u32>,
    pub entries: Vec<VernierTableEntry>,
    pub trailing_data: Vec<u8>,
    #[serde(skip)]
    pub source_entries_raw: Vec<Vec<u8>>,
}

fn expected_field_specs() -> Vec<ParamFieldSpec> {
    expected_field_specs_ordered(VERNIER_TABLE_COMMAND_POOL)
}

fn validate_field_specs(field_specs: &[ParamFieldSpec]) -> Result<(), String> {
    if !has_vernier_schema(field_specs) {
        return Err("Not a Vernier table: missing model, joint, or effect fields".to_string());
    }
    if let Some(index) = field_specs
        .iter()
        .position(|spec| spec.hash == MODEL_ID_FIELD && spec.kind == KIND_I32)
    {
        // Legacy descriptors may mark this hash as i32. Keep the original kind on disk.
        let mut normalized = field_specs.to_vec();
        normalized[index].kind = KIND_U32;
        return validate_file_specs_kind_match_pool(VERNIER_TABLE_COMMAND_POOL, &normalized);
    }
    validate_file_specs_kind_match_pool(VERNIER_TABLE_COMMAND_POOL, field_specs)
}

fn has_vernier_schema(field_specs: &[ParamFieldSpec]) -> bool {
    // Both the 34- and 36-field layouts have these four references.
    [MODEL_ID_FIELD, 0xD32D_39ED, 0x4967_2094, 0x0FDB_D536]
        .iter()
        .all(|hash| field_specs.iter().any(|spec| spec.hash == *hash))
}

fn parse_entry_from_raw(
    raw: &[u8],
    field_specs: &[ParamFieldSpec],
    entry_id: u32,
) -> VernierTableEntry {
    let commands = parse_commands_map_from_entry_row(raw, field_specs);
    VernierTableEntry { entry_id, commands }
}

fn entry_matches_raw(
    entry: &VernierTableEntry,
    raw: &[u8],
    field_specs: &[ParamFieldSpec],
) -> bool {
    entry_row_matches_command_map(&entry.commands, raw, field_specs)
}

pub fn parse_vernier_table(data: &[u8]) -> Result<VernierTableData, String> {
    let file = read_param_binary(data)?;
    validate_field_specs(&file.field_specs)?;
    if file.field_specs.iter().any(|spec| {
        spec.entry_offset
            .checked_add(4)
            .map_or(true, |end| end > file.header.entry_size)
    }) {
        return Err("Vernier table field offset exceeds its row size".to_string());
    }

    let mut entries = Vec::with_capacity(file.entries_raw.len());
    for (i, raw) in file.entries_raw.iter().enumerate() {
        let id = file.entry_ids.get(i).copied().unwrap_or(0);
        entries.push(parse_entry_from_raw(raw, &file.field_specs, id));
    }

    Ok(VernierTableData {
        header: file.header,
        field_specs: file.field_specs,
        entry_ids: file.entry_ids,
        entries,
        trailing_data: file.trailing_data,
        source_entries_raw: file.entries_raw,
    })
}

pub fn build_vernier_table(b: &VernierTableData) -> Result<Vec<u8>, String> {
    if !b.field_specs.is_empty() {
        validate_field_specs(&b.field_specs)?;
    }
    let field_specs = if b.field_specs.is_empty() {
        expected_field_specs()
    } else {
        b.field_specs.clone()
    };

    let min_size = min_entry_data_size_for_specs(&field_specs);
    let default_floor = b.header.entry_size.max(min_size);
    let entry_size = default_floor as usize;

    let mut entries_raw: Vec<Vec<u8>> = Vec::with_capacity(b.entries.len());
    for (entry_index, entry) in b.entries.iter().enumerate() {
        if entry_index < b.source_entries_raw.len()
            && b.source_entries_raw[entry_index].len() == entry_size
        {
            let r = &b.source_entries_raw[entry_index];
            if entry_matches_raw(entry, r, &field_specs) {
                entries_raw.push(b.source_entries_raw[entry_index].clone());
                continue;
            }
        }

        let mut raw = if entry_index < b.source_entries_raw.len()
            && b.source_entries_raw[entry_index].len() == entry_size
        {
            b.source_entries_raw[entry_index].clone()
        } else {
            vec![0u8; entry_size]
        };

        for spec in &field_specs {
            let o = spec.entry_offset as usize;
            if o + 4 > raw.len() {
                return Err(
                    "vernier_table entry field offset out of range for entry_size".to_string(),
                );
            }
            if let Some(v) = entry.commands.get(&spec.hash) {
                raw[o..o + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        entries_raw.push(raw);
    }

    let mut header = b.header.clone();
    header.entry_count = b.entries.len() as u32;
    header.commands_count = field_specs.len() as u32;
    header.entry_size = entry_size as u32;

    let file = ParamBinaryFile {
        header,
        field_specs,
        entry_ids: b.entries.iter().map(|entry| entry.entry_id).collect(),
        entries_raw,
        trailing_data: b.trailing_data.clone(),
    };
    build_param_binary(&file)
}

fn is_vernier_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["bin", "vgsht2", "shl"]
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

/// Find root-level controls by content for existing extracted workspaces.
pub fn list_vernier_table_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if !is_vernier_extension(&path) || !entry.file_type()?.is_file() {
            continue;
        }
        let Ok(mut file) = fs::File::open(&path) else {
            continue;
        };
        let mut magic = [0; 4];
        if file.read_exact(&mut magic).is_err() || magic != PARAM_BIN_MAGIC.to_le_bytes() {
            continue;
        }
        let mut bytes = magic.to_vec();
        if file.read_to_end(&mut bytes).is_ok() && parse_vernier_table(&bytes).is_ok() {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Resolve stale extracted labels without renaming archive members or changing their indexes.
pub fn load_vernier_table(
    path: &Path,
    read: impl Fn(&Path) -> io::Result<Vec<u8>>,
) -> Result<(PathBuf, VernierTableData), String> {
    let bytes = read(path).map_err(|e| format!("Read {} failed: {e}", path.display()))?;
    resolve_vernier_table(path, &bytes, &read)
}

fn resolve_vernier_table(
    path: &Path,
    bytes: &[u8],
    read: &impl Fn(&Path) -> io::Result<Vec<u8>>,
) -> Result<(PathBuf, VernierTableData), String> {
    let parse_error = match parse_vernier_table(bytes) {
        Ok(table) => return Ok((path.to_path_buf(), table)),
        Err(error) => error,
    };
    let error = format!("{}: {parse_error}", path.display());
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return Err(error);
    };
    let prefix = "vernier_table";
    let Some(suffix) = stem
        .get(prefix.len()..)
        .filter(|suffix| suffix.is_empty() || suffix.starts_with('_'))
    else {
        return Err(error);
    };
    if !stem[..prefix.len()].eq_ignore_ascii_case(prefix)
        || !is_vernier_extension(path)
        || !(bytes.starts_with(b"SHLL")
            || read_param_binary(bytes)
                .is_ok_and(|table| has_effect_project_schema(&table.field_specs)))
    {
        return Err(error);
    }

    let mut resolved = None;
    for filename in [
        format!("shell{suffix}.shl"),
        format!("effect_project{suffix}.bin"),
        format!("effect_project{suffix}.vgsht2"),
    ] {
        let candidate = path.with_file_name(filename);
        let Ok(candidate_bytes) = read(&candidate) else {
            continue;
        };
        if let Ok(table) = parse_vernier_table(&candidate_bytes) {
            if resolved.is_some() {
                return Err(format!(
                    "{}: multiple sibling Vernier tables match this legacy name",
                    path.display()
                ));
            }
            resolved = Some((candidate, table));
        }
    }
    resolved.ok_or(error)
}

/// Build the editor's JSON payload in memory and return the verified write target.
pub fn prepare_vernier_table_save(
    path: &Path,
    data_json: Value,
    read: impl Fn(&Path) -> io::Result<Vec<u8>>,
) -> Result<(PathBuf, Vec<u8>), String> {
    let mut table: VernierTableData =
        serde_json::from_value(data_json).map_err(|e| e.to_string())?;
    let target = match read(path) {
        Ok(bytes) => {
            let (target, source) = resolve_vernier_table(path, &bytes, &read)?;
            // JSON contains field values only. Keep unmodeled byte ranges of existing rows.
            let source_rows: HashMap<_, _> = source
                .entry_ids
                .into_iter()
                .zip(source.source_entries_raw)
                .collect();
            table.source_entries_raw = table
                .entries
                .iter()
                .map(|entry| {
                    source_rows
                        .get(&entry.entry_id)
                        .cloned()
                        .unwrap_or_default()
                })
                .collect();
            target
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => path.to_path_buf(),
        Err(error) => return Err(format!("Read {} failed: {error}", path.display())),
    };
    Ok((target, build_vernier_table(&table)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vernier_groups_match_pool_and_membership() {
        assert_eq!(VERNIER_TABLE_COMMAND_POOL.len(), 36);
        assert_eq!(VERNIER_GROUP_FIELD_HASHES.len(), 27);
        let mut seen = std::collections::HashSet::new();
        for hash in VERNIER_GROUP_FIELD_HASHES {
            assert!(
                VERNIER_TABLE_COMMAND_POOL.iter().any(|row| row.0 == hash),
                "group hash {hash:#010x} is missing from the command pool"
            );
            assert!(seen.insert(hash), "duplicate group hash {hash:#010x}");
        }
        let name = |index: usize| {
            let hash = VERNIER_GROUP_FIELD_HASHES[index];
            VERNIER_TABLE_COMMAND_POOL
                .iter()
                .find(|row| row.0 == hash)
                .map(|row| row.2)
                .unwrap()
        };
        assert_eq!(name(0), "is_world_space");
        assert_eq!(name(1), "is_enabled");
        assert_eq!(name(3), "is_follow_bone");
        assert_eq!(name(8), "lifetime_type");
        assert_eq!(name(26), "fade_type");

        let mut commands = HashMap::new();
        commands.insert(VERNIER_GROUP_FIELD_HASHES[0], 1);
        commands.insert(VERNIER_GROUP_FIELD_HASHES[1], 0);
        commands.insert(VERNIER_GROUP_FIELD_HASHES[3], 2);
        assert_eq!(vernier_row_groups(&commands), vec![0, 3]);
    }

    const SAMPLE_DIR: &str = "E:\\XB\\\u{89e3}\u{5305}\\vs2\\x64\\006effect\\vernier_table";

    fn collect_candidates(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect_candidates(&path, out);
                } else {
                    let lower = path.to_string_lossy().to_ascii_lowercase();
                    if lower.ends_with(".bin") || lower.ends_with(".vgsht2") {
                        out.push(path);
                    }
                }
            }
        }
    }

    fn resolve_sample_path() -> std::path::PathBuf {
        let mut candidates = Vec::new();
        collect_candidates(std::path::Path::new(SAMPLE_DIR), &mut candidates);
        candidates.sort();
        candidates
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no vernier_table sample file found in {}", SAMPLE_DIR))
    }

    #[test]
    fn vernier_table_read_write_crud() {
        let sample_path = resolve_sample_path();
        let source = std::fs::read(&sample_path).expect("failed to read vernier_table sample file");

        let parsed =
            parse_vernier_table(&source).expect("failed to parse vernier_table sample file");
        let rebuilt =
            build_vernier_table(&parsed).expect("failed to rebuild vernier_table sample file");
        assert_eq!(rebuilt, source);

        assert!(
            !parsed.entries.is_empty(),
            "vernier_table sample has no entries"
        );

        let mut with_added = parsed.clone();
        let mut added = with_added.entries[0].clone();
        let next_id = with_added
            .entries
            .iter()
            .map(|entry| entry.entry_id)
            .max()
            .unwrap_or(0)
            .wrapping_add(1);
        added.entry_id = next_id;
        with_added.entries.push(added);
        let added_bytes =
            build_vernier_table(&with_added).expect("failed to build vernier_table after add");
        let added_parsed =
            parse_vernier_table(&added_bytes).expect("failed to parse vernier_table after add");
        assert_eq!(added_parsed.entries.len(), parsed.entries.len() + 1);
        assert_eq!(
            added_parsed.entries.last().map(|entry| entry.entry_id),
            Some(next_id)
        );

        let mut with_updated = added_parsed.clone();
        let updated_id = with_updated.entries[0].entry_id.wrapping_add(99);
        with_updated.entries[0].entry_id = updated_id;
        let updated_bytes =
            build_vernier_table(&with_updated).expect("failed to build vernier_table after update");
        let updated_parsed = parse_vernier_table(&updated_bytes)
            .expect("failed to parse vernier_table after update");
        assert_eq!(updated_parsed.entries[0].entry_id, updated_id);

        let mut with_deleted = updated_parsed.clone();
        with_deleted.entries.pop();
        let deleted_bytes =
            build_vernier_table(&with_deleted).expect("failed to build vernier_table after delete");
        let deleted_parsed = parse_vernier_table(&deleted_bytes)
            .expect("failed to parse vernier_table after delete");
        assert_eq!(deleted_parsed.entries.len(), parsed.entries.len());
    }
}
