//! Bounded readers for the observed Force unit parameter layouts.
//!
//! Values remain raw words until their Force native consumers establish types
//! and gameplay meaning. These source layouts are not OB ParamBinary files.

use serde::{Deserialize, Serialize};

/// Observed parameter files are small; bound hostile declarations before any
/// parsed representation or retained source copy can amplify their allocation.
pub const FORCE_UNIT_MAX_INPUT_BYTES: usize = 32 * 1024 * 1024;
pub const FORCE_UNIT_MAX_RECORDS: usize = 65_536;
pub const FORCE_UNIT_MAX_VALUE_WORDS: usize = 4 * 1024 * 1024;
/// Version-2 Force bullet-depiction records consumed with a native 72-byte stride.
pub const FORCE_BULLET_DEPICTION_ROW_WORDS: usize = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceUnitKind {
    CharacterParam,
    Skill,
    Shell,
    HitGroups,
    Interaction,
    Bullet,
    BulletDepiction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceUnitByteOrder {
    Little,
    Big,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceUnitFile {
    pub kind: ForceUnitKind,
    pub byte_order: ForceUnitByteOrder,
    pub magic: u32,
    pub unit_id: Option<u32>,
    pub body: ForceUnitBody,
    #[serde(skip_serializing)]
    source_bytes: Vec<u8>,
}

impl ForceUnitFile {
    /// Original bytes, including padding, unknown fields and raw float bits.
    /// This reader does not turn edits to the parsed view into a rewritten file.
    pub fn source_bytes(&self) -> &[u8] {
        &self.source_bytes
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum ForceUnitBody {
    CharacterParam(ForceCharacterTable),
    Skill(ForceSkillTable),
    Shell(ForceShellTable),
    HitGroups(ForceHitGroupTable),
    Interaction(ForceInteractionTable),
    Bullet(ForceBulletTable),
    BulletDepiction(ForceBulletDepictionTable),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCharacterTable {
    /// Header words up to the reference chunk; its observed size varies.
    pub header_words: Vec<u32>,
    pub reference_hashes: Vec<u32>,
    pub field_hashes: Vec<u32>,
    /// Source type codes, not an OB type enumeration.
    pub field_type_words: Vec<u32>,
    /// A negative value has no value-set index.
    pub variant_set_indices: Vec<i32>,
    pub value_sets: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceSkillTable {
    pub header_words: Vec<u32>,
    pub field_hashes: Vec<u32>,
    pub rows: Vec<ForceSkillRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceSkillRow {
    pub key: u32,
    pub field_table_offset: u32,
    pub values_offset: u32,
    pub reserved_word: u32,
    pub raw_values: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceShellTable {
    pub header_words: Vec<u32>,
    pub rows: Vec<ForceShellRow>,
}

impl ForceShellTable {
    /// All descriptor positions with this raw model key. Repeated keys are
    /// retained rather than silently selecting a model or collapsing aliases.
    pub fn row_indices_for_model_hash(&self, model_hash: u32) -> impl Iterator<Item = usize> + '_ {
        self.rows
            .iter()
            .enumerate()
            .filter_map(move |(index, row)| (row.model_hash == model_hash).then_some(index))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceShellRow {
    pub model_hash: u32,
    pub type_word: u32,
    pub reserved_word: u32,
    pub slot_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceHitGroupTable {
    pub header_words: Vec<u32>,
    /// Three source count lanes. Their gameplay roles are not inferred here.
    pub lane_counts: [u32; 3],
    pub groups: Vec<ForceHitGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceHitGroup {
    pub key: u32,
    pub record_offset: u32,
    pub linked_key: u32,
    pub lane_index: usize,
    pub element_counts: [u32; 2],
    pub reserved_words: [u32; 3],
    /// Sixteen raw words per observed element; no shape or damage names guessed.
    pub elements: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceInteractionTable {
    pub header_words: Vec<u32>,
    pub field_hashes: Vec<u32>,
    pub row_keys: Vec<u32>,
    pub raw_rows: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBulletTable {
    pub header_words: Vec<u32>,
    pub row_keys: Vec<u32>,
    pub row_word_count: usize,
    pub raw_rows: Vec<Vec<u32>>,
}

impl ForceBulletTable {
    /// Join a source callback's raw key to all matching source record positions.
    /// A match proves key equality, not a native factory or target ABI mapping.
    pub fn row_indices_for_key(&self, key: u32) -> impl Iterator<Item = usize> + '_ {
        self.row_keys
            .iter()
            .enumerate()
            .filter_map(move |(index, candidate)| (*candidate == key).then_some(index))
    }
}

/// Global or mounted depiction rows. The leading identity word is not a unit ID.
/// Field semantics require their native consumers; raw words stay uninterpreted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBulletDepictionTable {
    pub header_words: Vec<u32>,
    pub row_keys: Vec<u32>,
    pub raw_rows: Vec<Vec<u32>>,
}

impl ForceBulletDepictionTable {
    pub fn row_for_key(&self, key: u32) -> Option<&[u32]> {
        self.row_keys
            .iter()
            .position(|candidate| *candidate == key)
            .and_then(|index| self.raw_rows.get(index))
            .map(Vec::as_slice)
    }
}

/// The caller selects the source family explicitly. The leading word is a
/// source identity/version word and is not assumed constant across units.
pub fn parse_force_unit(data: &[u8], kind: ForceUnitKind) -> Result<ForceUnitFile, String> {
    check_input_length(data.len())?;
    let byte_order = match kind {
        ForceUnitKind::CharacterParam | ForceUnitKind::Skill | ForceUnitKind::Shell => {
            ForceUnitByteOrder::Little
        }
        ForceUnitKind::HitGroups
        | ForceUnitKind::Interaction
        | ForceUnitKind::Bullet
        | ForceUnitKind::BulletDepiction => {
            ForceUnitByteOrder::Big
        }
    };
    let magic = word(data, 0, byte_order)?;
    let unit_id = match kind {
        ForceUnitKind::Interaction | ForceUnitKind::BulletDepiction => None,
        ForceUnitKind::Bullet => Some(word(data, 8, byte_order)?),
        _ => Some(word(data, 4, byte_order)?),
    };
    let body = match kind {
        ForceUnitKind::CharacterParam => ForceUnitBody::CharacterParam(character(data)?),
        ForceUnitKind::Skill => ForceUnitBody::Skill(skill(data)?),
        ForceUnitKind::Shell => ForceUnitBody::Shell(shell(data)?),
        ForceUnitKind::HitGroups => ForceUnitBody::HitGroups(hit_groups(data)?),
        ForceUnitKind::Interaction => ForceUnitBody::Interaction(interaction(data)?),
        ForceUnitKind::Bullet => ForceUnitBody::Bullet(bullet(data)?),
        ForceUnitKind::BulletDepiction => {
            ForceUnitBody::BulletDepiction(bullet_depiction(data)?)
        }
    };
    Ok(ForceUnitFile {
        kind,
        byte_order,
        magic,
        unit_id,
        body,
        source_bytes: data.to_vec(),
    })
}

fn character(data: &[u8]) -> Result<ForceCharacterTable, String> {
    let order = ForceUnitByteOrder::Little;
    span(data, 0, 32, "character header")?;
    let refs_at = word(data, 16, order)? as usize;
    let fields_at = word(data, 20, order)? as usize;
    let map_at = word(data, 24, order)? as usize;
    let values_at = word(data, 28, order)? as usize;
    if refs_at < 32 || refs_at % 4 != 0 {
        return Err(
            "force-unit character reference offset is not an aligned header boundary".into(),
        );
    }
    let reference_count = word(data, refs_at, order)? as usize;
    record_budget(reference_count)?;
    let refs_end = extent(refs_at, 4, reference_count, 4)?;
    if fields_at != refs_end {
        return Err("force-unit character metadata does not follow the reference chunk".into());
    }
    let field_count = word(data, fields_at, order)? as usize;
    let fields_end = extent(fields_at, 4, field_count, 8)?;
    if map_at != fields_end {
        return Err("force-unit character set map does not follow field metadata".into());
    }
    let variant_count = word(data, map_at, order)? as usize;
    record_budget(variant_count)?;
    let map_end = extent(map_at, 4, variant_count, 4)?;
    if values_at != map_end {
        return Err("force-unit character values do not follow the set map".into());
    }
    let variant_set_indices: Vec<i32> = words(data, map_at + 4, variant_count, order)?
        .into_iter()
        .map(|value| value as i32)
        .collect();
    if variant_set_indices.iter().any(|&value| value < -1) {
        return Err("force-unit character set map has an index below -1".into());
    }
    let set_count = variant_set_indices
        .iter()
        .copied()
        .filter(|&value| value >= 0)
        .max()
        .map_or(0, |value| value as usize + 1);
    record_budget(set_count)?;
    let value_sets = exact_rows(data, values_at, set_count, field_count, order)?;
    Ok(ForceCharacterTable {
        header_words: words(data, 0, refs_at / 4, order)?,
        reference_hashes: words(data, refs_at + 4, reference_count, order)?,
        field_hashes: words(data, fields_at + 4, field_count, order)?,
        field_type_words: words(
            data,
            extent(fields_at, 4, field_count, 4)?,
            field_count,
            order,
        )?,
        variant_set_indices,
        value_sets,
    })
}

fn skill(data: &[u8]) -> Result<ForceSkillTable, String> {
    let order = ForceUnitByteOrder::Little;
    let header_words = words(data, 0, 4, order)?;
    let count = header_words[2] as usize;
    record_budget(count)?;
    let fields_at = extent(16, 0, count, 16)?;
    span(data, 16, product(count, 16)?, "skill descriptors")?;
    let field_count = word(data, fields_at, order)? as usize;
    let fields = words(data, fields_at + 4, field_count, order)?;
    let values_at = extent(fields_at, 4, field_count, 4)?;
    let values = exact_rows(data, values_at, count, field_count, order)?;
    let mut rows = Vec::with_capacity(count);
    for (index, raw_values) in values.into_iter().enumerate() {
        let descriptor = words(data, 16 + index * 16, 4, order)?;
        let expected_values = extent(values_at, 0, index, product(field_count, 4)?)?;
        if descriptor[1] as usize != fields_at || descriptor[2] as usize != expected_values {
            return Err(format!(
                "force-unit skill row {index} has a noncanonical field/value reference"
            ));
        }
        rows.push(ForceSkillRow {
            key: descriptor[0],
            field_table_offset: descriptor[1],
            values_offset: descriptor[2],
            reserved_word: descriptor[3],
            raw_values,
        });
    }
    Ok(ForceSkillTable {
        header_words,
        field_hashes: fields,
        rows,
    })
}

fn shell(data: &[u8]) -> Result<ForceShellTable, String> {
    let order = ForceUnitByteOrder::Little;
    let header_words = words(data, 0, 4, order)?;
    let count = header_words[2] as usize;
    record_budget(count)?;
    let values = exact_rows(data, 16, count, 4, order)?;
    let rows = values
        .into_iter()
        .map(|row| ForceShellRow {
            model_hash: row[0],
            type_word: row[1],
            reserved_word: row[2],
            slot_index: row[3],
        })
        .collect();
    Ok(ForceShellTable { header_words, rows })
}

fn hit_groups(data: &[u8]) -> Result<ForceHitGroupTable, String> {
    let order = ForceUnitByteOrder::Big;
    let header_words = words(data, 0, 5, order)?;
    let lane_counts = [header_words[2], header_words[3], header_words[4]];
    let lane0 = lane_counts[0] as usize;
    let lane1_end = lane0
        .checked_add(lane_counts[1] as usize)
        .ok_or("force-unit hitgroup count overflows")?;
    let count = lane1_end
        .checked_add(lane_counts[2] as usize)
        .ok_or("force-unit hitgroup count overflows")?;
    record_budget(count)?;
    let mut cursor = extent(20, 0, count, 12)?;
    let keys = words(data, 20, count, order)?;
    let offsets = words(data, extent(20, 0, count, 4)?, count, order)?;
    let links = words(data, extent(20, 0, count, 8)?, count, order)?;
    let mut groups = Vec::with_capacity(count);
    let mut total_elements = 0usize;
    for index in 0..count {
        if offsets[index] as usize != cursor {
            return Err(format!(
                "force-unit hitgroup {index} offset does not match its record boundary"
            ));
        }
        let record = words(data, cursor, 5, order)?;
        let elements = (record[0] as usize)
            .checked_add(record[1] as usize)
            .ok_or("force-unit hitgroup element count overflows")?;
        total_elements = total_elements
            .checked_add(elements)
            .ok_or("force-unit aggregate hitgroup element count overflows")?;
        record_budget(total_elements)?;
        let element_at = extent(cursor, 20, 0, 0)?;
        let element_bytes = product(elements, 64)?;
        span(data, element_at, element_bytes, "hitgroup elements")?;
        let raw_elements = raw_rows(data, element_at, elements, 16, order)?;
        groups.push(ForceHitGroup {
            key: keys[index],
            record_offset: offsets[index],
            linked_key: links[index],
            lane_index: if index < lane0 {
                0
            } else if index < lane1_end {
                1
            } else {
                2
            },
            element_counts: [record[0], record[1]],
            reserved_words: [record[2], record[3], record[4]],
            elements: raw_elements,
        });
        cursor = extent(element_at, 0, elements, 64)?;
    }
    exact_end(data, cursor)?;
    Ok(ForceHitGroupTable {
        header_words,
        lane_counts,
        groups,
    })
}

fn interaction(data: &[u8]) -> Result<ForceInteractionTable, String> {
    let order = ForceUnitByteOrder::Big;
    let header_words = words(data, 0, 5, order)?;
    let keys_at = header_words[1] as usize;
    let values_at = header_words[2] as usize;
    let field_count = header_words[4] as usize;
    if keys_at != extent(20, 0, field_count, 4)? {
        return Err("force-unit interaction key table does not follow field hashes".into());
    }
    let row_count = word(data, keys_at, order)? as usize;
    record_budget(row_count)?;
    if values_at != extent(keys_at, 4, row_count, 4)? {
        return Err("force-unit interaction values do not follow row keys".into());
    }
    Ok(ForceInteractionTable {
        header_words,
        field_hashes: words(data, 20, field_count, order)?,
        row_keys: words(data, keys_at + 4, row_count, order)?,
        raw_rows: exact_rows(data, values_at, row_count, field_count, order)?,
    })
}

fn bullet(data: &[u8]) -> Result<ForceBulletTable, String> {
    let order = ForceUnitByteOrder::Big;
    let header_words = words(data, 0, 5, order)?;
    let values_at = header_words[3] as usize;
    let row_count = header_words[4] as usize;
    record_budget(row_count)?;
    if row_count == 0 || values_at != extent(20, 0, row_count, 4)? {
        return Err("force-unit bullet values do not follow a nonempty key table".into());
    }
    let payload = data
        .len()
        .checked_sub(values_at)
        .ok_or("force-unit bullet values offset is outside the file")?;
    let row_divisor = product(row_count, 4)?;
    if payload == 0 || payload % row_divisor != 0 {
        return Err("force-unit bullet payload does not partition into equal word records".into());
    }
    let row_word_count = payload / row_divisor;
    Ok(ForceBulletTable {
        row_keys: words(data, 20, row_count, order)?,
        raw_rows: exact_rows(data, values_at, row_count, row_word_count, order)?,
        header_words,
        row_word_count,
    })
}

fn bullet_depiction(data: &[u8]) -> Result<ForceBulletDepictionTable, String> {
    let order = ForceUnitByteOrder::Big;
    let header_words = words(data, 0, 5, order)?;
    if header_words[1] != 2 {
        return Err("force-unit bullet depiction requires the observed version-2 layout".into());
    }
    let count = header_words[4] as usize;
    record_budget(count)?;
    // Unlike BLT, words 2/3 are reserved raw values, not table offsets. The
    // version-2 header is followed by count keys and count fixed-width rows.
    let values_at = extent(20, 0, count, 4)?;
    let raw_rows = exact_rows(
        data,
        values_at,
        count,
        FORCE_BULLET_DEPICTION_ROW_WORDS,
        order,
    )?;
    let row_keys = words(data, 20, count, order)?;
    if row_keys.iter().copied().collect::<std::collections::BTreeSet<_>>().len()
        != row_keys.len()
    {
        return Err("force-unit bullet depiction contains ambiguous duplicate row keys".into());
    }
    Ok(ForceBulletDepictionTable {
        header_words,
        row_keys,
        raw_rows,
    })
}

fn word(data: &[u8], offset: usize, order: ForceUnitByteOrder) -> Result<u32, String> {
    let bytes = span(data, offset, 4, "word")?;
    let bytes = [bytes[0], bytes[1], bytes[2], bytes[3]];
    Ok(match order {
        ForceUnitByteOrder::Little => u32::from_le_bytes(bytes),
        ForceUnitByteOrder::Big => u32::from_be_bytes(bytes),
    })
}

fn words(
    data: &[u8],
    offset: usize,
    count: usize,
    order: ForceUnitByteOrder,
) -> Result<Vec<u32>, String> {
    if count > FORCE_UNIT_MAX_VALUE_WORDS {
        return Err("force-unit word array exceeds the value-word limit".into());
    }
    let bytes = span(data, offset, product(count, 4)?, "word array")?;
    Ok(bytes
        .chunks_exact(4)
        .map(|chunk| {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            match order {
                ForceUnitByteOrder::Little => u32::from_le_bytes(bytes),
                ForceUnitByteOrder::Big => u32::from_be_bytes(bytes),
            }
        })
        .collect())
}

fn raw_rows(
    data: &[u8],
    offset: usize,
    count: usize,
    width: usize,
    order: ForceUnitByteOrder,
) -> Result<Vec<Vec<u32>>, String> {
    record_budget(count)?;
    if product(count, width)? > FORCE_UNIT_MAX_VALUE_WORDS {
        return Err("force-unit row block exceeds the aggregate value-word limit".into());
    }
    let row_bytes = product(width, 4)?;
    span(data, offset, product(count, row_bytes)?, "row block")?;
    // Empty rows are unsupported: a hostile count with zero width must not
    // allocate millions of vectors despite consuming no source bytes.
    if count != 0 && width == 0 {
        return Err("force-unit nonempty row table has zero-width records".into());
    }
    (0..count)
        .map(|index| words(data, offset + index * row_bytes, width, order))
        .collect()
}

fn exact_rows(
    data: &[u8],
    offset: usize,
    count: usize,
    width: usize,
    order: ForceUnitByteOrder,
) -> Result<Vec<Vec<u32>>, String> {
    exact_end(data, extent(offset, 0, count, product(width, 4)?)?)?;
    raw_rows(data, offset, count, width, order)
}

fn exact_end(data: &[u8], end: usize) -> Result<(), String> {
    if end != data.len() {
        return Err(format!(
            "force-unit records end at 0x{end:X}, file has 0x{:X} bytes",
            data.len()
        ));
    }
    Ok(())
}

fn product(left: usize, right: usize) -> Result<usize, String> {
    left.checked_mul(right)
        .ok_or_else(|| "force-unit count multiplication overflows".into())
}

fn check_input_length(length: usize) -> Result<(), String> {
    if length > FORCE_UNIT_MAX_INPUT_BYTES {
        return Err(format!(
            "force-unit input exceeds the {}-byte limit",
            FORCE_UNIT_MAX_INPUT_BYTES
        ));
    }
    Ok(())
}

fn record_budget(count: usize) -> Result<(), String> {
    if count > FORCE_UNIT_MAX_RECORDS {
        return Err(format!(
            "force-unit count {count} exceeds the {}-record limit",
            FORCE_UNIT_MAX_RECORDS
        ));
    }
    Ok(())
}

fn extent(start: usize, prefix: usize, count: usize, stride: usize) -> Result<usize, String> {
    start
        .checked_add(prefix)
        .and_then(|value| value.checked_add(count.checked_mul(stride)?))
        .ok_or_else(|| "force-unit extent overflows".into())
}

fn span<'a>(data: &'a [u8], offset: usize, length: usize, label: &str) -> Result<&'a [u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| format!("force-unit {label} extent overflows"))?;
    data.get(offset..end).ok_or_else(|| {
        format!(
            "force-unit {label} at 0x{offset:X}..0x{end:X} exceeds 0x{:X} bytes",
            data.len()
        )
    })
}

/// A reviewed raw-word mapping into an existing OB field. Units and resource
/// equivalence are a profile decision; this function does not infer either.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBulletWordPatch {
    pub source_word: usize,
    pub target_field: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBulletNativePlan {
    pub source_key: u32,
    pub expected_source_factory: u32,
    pub target_entry_id: u32,
    pub seed_entry_id: u32,
    pub expected_native_class: u32,
    pub word_patches: Vec<ForceBulletWordPatch>,
    /// Explicit compatibility decisions, never implicit zero-filled fields.
    #[serde(default)]
    pub native_overrides: std::collections::BTreeMap<u32, u32>,
    pub evidence_notes: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBulletNativeRowReport {
    pub source_key: u32,
    pub target_entry_id: u32,
    pub source_factory: u32,
    pub native_class: u32,
    pub seed_entry_id: u32,
    pub source_words: Vec<u32>,
    pub unmapped_source_words: Vec<usize>,
    pub patched_native_fields: Vec<u32>,
    pub retained_native_seed_fields: Vec<u32>,
    pub evidence_notes: String,
    pub source_parity_proven: bool,
    pub runtime_accepted: bool,
}

/// Add explicitly selected source rows through the existing native bullet
/// reader/writer. Original target rows and unknown seed bytes are preserved.
/// This is a compatibility component, not a faithful source-class translator.
pub fn convert_force_bullet_native_rows(
    source: &ForceBulletTable,
    seed_bytes: &[u8],
    target_bytes: &[u8],
    plans: &[ForceBulletNativePlan],
) -> Result<(Vec<u8>, Vec<ForceBulletNativeRowReport>), String> {
    use super::bulletparam::{build_bulletparam, parse_bulletparam};
    use std::collections::BTreeSet;

    record_budget(plans.len())?;
    if plans.len().checked_mul(source.row_word_count).is_none_or(|n| n > FORCE_UNIT_MAX_VALUE_WORDS) {
        return Err("force-unit expanded native bullet report exceeds its word budget".into());
    }
    for bytes in [seed_bytes, target_bytes] {
        check_input_length(bytes.len())?;
        record_budget(word(bytes, 16, ForceUnitByteOrder::Little)? as usize)?;
    }
    let seeds = parse_bulletparam(seed_bytes)?;
    let mut target = parse_bulletparam(target_bytes)?;
    record_budget(target.entries.len().saturating_add(plans.len()))?;
    if seeds.entries.iter().map(|entry| entry.entry_id).collect::<BTreeSet<_>>().len() != seeds.entries.len() {
        return Err("force-unit native seed has duplicate bullet IDs".into());
    }
    let descriptors = |specs: &[super::param_bin_format::ParamFieldSpec]| {
        specs.iter().map(|s| (s.hash, s.entry_offset, s.flags, s.kind)).collect::<Vec<_>>()
    };
    if descriptors(&seeds.field_specs) != descriptors(&target.field_specs)
        || seeds.header.entry_size != target.header.entry_size
    {
        return Err("force-unit native seed/target bullet schemas differ".into());
    }
    let class_hash = super::bulletparam::BULLETPARAM_COMMAND_POOL.iter()
        .find_map(|(hash, _, name)| (*name == "projectile_id").then_some(*hash))
        .ok_or("force-unit native bullet class field is absent")?;
    let mut pairs: Vec<_> = target.entries.iter().cloned()
        .zip(target.source_entries_raw.iter().cloned()).collect();
    if pairs.len() != target.entries.len() {
        return Err("force-unit target bullet row/raw count mismatch".into());
    }
    let mut ids: BTreeSet<u32> = pairs.iter().map(|(entry, _)| entry.entry_id).collect();
    if ids.len() != pairs.len() {
        return Err("force-unit native target has duplicate bullet IDs".into());
    }
    let mut reports = Vec::with_capacity(plans.len());
    for plan in plans {
        if plan.evidence_notes.trim().is_empty() || !ids.insert(plan.target_entry_id) {
            return Err("force-unit native bullet plan needs evidence and a unique target ID".into());
        }
        let positions: Vec<_> = source.row_indices_for_key(plan.source_key).collect();
        if positions.len() != 1 {
            return Err("force-unit source bullet key is missing or ambiguous".into());
        }
        let words = source.raw_rows.get(positions[0])
            .ok_or("force-unit source bullet row/key counts differ")?;
        if words.len() != source.row_word_count || words.first() != Some(&plan.expected_source_factory) {
            return Err("force-unit source bullet width/factory does not match the reviewed plan".into());
        }
        let seed_index = seeds.entries.iter().position(|entry| entry.entry_id == plan.seed_entry_id)
            .ok_or("force-unit native bullet seed row is absent")?;
        let mut entry = seeds.entries[seed_index].clone();
        if entry.commands.get(&class_hash) != Some(&plan.expected_native_class) {
            return Err("force-unit native bullet seed class does not match the reviewed plan".into());
        }
        entry.entry_id = plan.target_entry_id;
        let mut patched = BTreeSet::new();
        let mut mapped_words = BTreeSet::new();
        let mut values = Vec::new();
        for patch in &plan.word_patches {
            let value = *words.get(patch.source_word)
                .ok_or("force-unit bullet mapping source word is out of range")?;
            mapped_words.insert(patch.source_word);
            values.push((patch.target_field, value));
        }
        values.extend(plan.native_overrides.iter().map(|(hash, value)| (*hash, *value)));
        for (hash, value) in values {
            if !patched.insert(hash) {
                return Err("force-unit native bullet field is written more than once".into());
            }
            let spec = target.field_specs.iter().find(|s| s.hash == hash)
                .ok_or("force-unit bullet mapping targets an absent native field")?;
            if (spec.kind == 5 && !f32::from_bits(value).is_finite())
                || !matches!(spec.kind, 1 | 2 | 5)
                || (hash == class_hash && value != plan.expected_native_class)
            {
                return Err("force-unit bullet mapping is incompatible with its native field type".into());
            }
            entry.commands.insert(hash, value);
        }
        if target.field_specs.iter().any(|s| !entry.commands.contains_key(&s.hash)) {
            return Err("force-unit native bullet seed is missing a target field".into());
        }
        let raw = seeds.source_entries_raw.get(seed_index)
            .ok_or("force-unit native bullet seed raw row is absent")?.clone();
        reports.push(ForceBulletNativeRowReport {
            source_key: plan.source_key, target_entry_id: plan.target_entry_id,
            source_factory: plan.expected_source_factory, native_class: plan.expected_native_class,
            seed_entry_id: plan.seed_entry_id, source_words: words.clone(),
            unmapped_source_words: (0..words.len()).filter(|i| !mapped_words.contains(i)).collect(),
            patched_native_fields: patched.iter().copied().collect(),
            retained_native_seed_fields: target.field_specs.iter().filter_map(|s| (!patched.contains(&s.hash)).then_some(s.hash)).collect(),
            evidence_notes: plan.evidence_notes.clone(), source_parity_proven: false, runtime_accepted: false,
        });
        pairs.push((entry, raw));
    }
    pairs.sort_by_key(|(entry, _)| entry.entry_id);
    target.entries = pairs.iter().map(|(entry, _)| entry.clone()).collect();
    target.entry_ids = target.entries.iter().map(|entry| entry.entry_id).collect();
    target.source_entries_raw = pairs.into_iter().map(|(_, raw)| raw).collect();
    let bytes = build_bulletparam(&target)?;
    let reopened = parse_bulletparam(&bytes)?;
    if reopened.entries != target.entries {
        return Err("force-unit native bullet writer did not preserve the selected rows".into());
    }
    Ok((bytes, reports))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(words: &[u32], order: ForceUnitByteOrder) -> Vec<u8> {
        words
            .iter()
            .flat_map(|word| match order {
                ForceUnitByteOrder::Little => word.to_le_bytes(),
                ForceUnitByteOrder::Big => word.to_be_bytes(),
            })
            .collect()
    }

    #[test]
    fn shell_keeps_unknown_words_and_exact_source() {
        let bytes = table(
            &[1, 42, 1, 99, 0xFACE_E49C, 4, 0x7FC0_0001, 0],
            ForceUnitByteOrder::Little,
        );
        let file = parse_force_unit(&bytes, ForceUnitKind::Shell).unwrap();
        assert_eq!(file.source_bytes(), bytes);
        assert_eq!(file.unit_id, Some(42));
        let ForceUnitBody::Shell(body) = file.body else {
            panic!("wrong family")
        };
        assert_eq!(body.rows[0].reserved_word, 0x7FC0_0001);
        assert_eq!(body.header_words[3], 99);
    }

    #[test]
    fn truncation_and_hostile_counts_return_errors() {
        for kind in [
            ForceUnitKind::CharacterParam,
            ForceUnitKind::Skill,
            ForceUnitKind::Shell,
            ForceUnitKind::HitGroups,
            ForceUnitKind::Interaction,
            ForceUnitKind::Bullet,
        ] {
            assert!(parse_force_unit(&[], kind).is_err());
            assert!(parse_force_unit(&[0xFF; 32], kind).is_err());
        }
        let bytes = table(&[1, 42, 2, 0, 1, 2, 3, 0], ForceUnitByteOrder::Little);
        assert!(parse_force_unit(&bytes, ForceUnitKind::Shell).is_err());
    }

    #[test]
    fn interaction_checks_header_offsets_and_retains_raw_values() {
        let bytes = table(
            &[1, 24, 32, 99, 1, 0x1234, 1, 0x5678, 0xFF80_0000],
            ForceUnitByteOrder::Big,
        );
        let file = parse_force_unit(&bytes, ForceUnitKind::Interaction).unwrap();
        assert_eq!(file.unit_id, None);
        let ForceUnitBody::Interaction(body) = file.body else {
            panic!("wrong family")
        };
        assert_eq!(body.raw_rows, vec![vec![0xFF80_0000]]);
        let mut bad = bytes;
        bad[4..8].copy_from_slice(&20u32.to_be_bytes());
        assert!(parse_force_unit(&bad, ForceUnitKind::Interaction).is_err());
    }

    #[test]
    fn hitgroup_offset_cannot_alias_its_directory() {
        let bytes = table(
            &[1, 42, 1, 0, 0, 0x100, 20, 0x200, 0, 0, 0, 0, 0],
            ForceUnitByteOrder::Big,
        );
        assert!(parse_force_unit(&bytes, ForceUnitKind::HitGroups).is_err());
    }

    #[test]
    fn allocation_budgets_reject_amplified_rows_before_reading_payloads() {
        assert!(check_input_length(FORCE_UNIT_MAX_INPUT_BYTES + 1).is_err());
        let error = raw_rows(
            &[],
            0,
            FORCE_UNIT_MAX_RECORDS + 1,
            1,
            ForceUnitByteOrder::Little,
        )
        .unwrap_err();
        assert!(error.contains("record limit"));
        let error = raw_rows(
            &[],
            0,
            FORCE_UNIT_MAX_RECORDS,
            65,
            ForceUnitByteOrder::Little,
        )
        .unwrap_err();
        assert!(error.contains("aggregate value-word limit"));
    }

    #[test]
    fn raw_key_joins_preserve_unsigned_bits_and_duplicate_records() {
        let table = ForceBulletTable {
            header_words: Vec::new(),
            row_keys: vec![0xA3B6_D83A, 0x77F7_E7E5, 0xA3B6_D83A],
            row_word_count: 1,
            raw_rows: vec![vec![1], vec![2], vec![3]],
        };
        assert_eq!(
            table.row_indices_for_key(0xA3B6_D83A).collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert_eq!(
            table.row_indices_for_key(0x77F7_E7E5).collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(table.row_indices_for_key(0x77F7_E8E5).next(), None);
        let shell = ForceShellTable {
            header_words: Vec::new(),
            rows: vec![ForceShellRow {
                model_hash: 0xFACE_E49C,
                type_word: 1,
                reserved_word: 0,
                slot_index: 7,
            }],
        };
        assert_eq!(
            shell
                .row_indices_for_model_hash(0xFACE_E49C)
                .collect::<Vec<_>>(),
            vec![0]
        );
        assert_eq!(shell.rows[0].slot_index, 7);
    }
}
