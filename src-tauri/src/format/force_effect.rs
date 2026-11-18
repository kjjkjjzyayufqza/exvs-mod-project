//! Read-only EXVS-Force effect resources for EXVS Mod Project.
//!
//! EIDX and GXT have typed structural readers. BR3M's observed single-material
//! profile exposes its geometry. IBMB preserves unknown regions and raw words;
//! string-pool paths are evidence, not a complete particle-behavior conversion.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_RECORDS: usize = 16_384;
const MAX_VERTICES: usize = 1_000_000;
const MAX_INDICES: usize = 3_000_000;
const MAX_IBMB_TEXT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEffectSpan {
    pub offset: usize,
    pub length: usize,
}

impl ForceEffectSpan {
    fn end(&self) -> usize {
        self.offset + self.length
    }
}

fn span(
    bytes: &[u8],
    offset: usize,
    length: usize,
    label: &str,
) -> Result<ForceEffectSpan, String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| format!("{label}: offset overflow"))?;
    if end > bytes.len() {
        return Err(format!(
            "{label}: 0x{offset:X}+0x{length:X} exceeds 0x{:X} bytes",
            bytes.len()
        ));
    }
    Ok(ForceEffectSpan { offset, length })
}

fn check_input(bytes: &[u8], magic: &[u8; 4], minimum: usize) -> Result<(), String> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "Force effect resource exceeds {MAX_INPUT_BYTES} bytes"
        ));
    }
    if bytes.len() < minimum || bytes.get(..4) != Some(magic.as_slice()) {
        return Err(format!(
            "Expected {:?} resource with at least 0x{minimum:X} bytes",
            String::from_utf8_lossy(magic)
        ));
    }
    Ok(())
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    span(bytes, offset, 4, "u32")?;
    Ok(u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("checked four bytes"),
    ))
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    span(bytes, offset, 2, "u16")?;
    Ok(u16::from_le_bytes(
        bytes[offset..offset + 2]
            .try_into()
            .expect("checked two bytes"),
    ))
}

fn u64_at(bytes: &[u8], offset: usize) -> Result<u64, String> {
    span(bytes, offset, 8, "u64")?;
    Ok(u64::from_le_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .expect("checked eight bytes"),
    ))
}

fn finite_f32(bytes: &[u8], offset: usize, label: &str) -> Result<f32, String> {
    let value = f32::from_bits(u32_at(bytes, offset)?);
    if !value.is_finite() {
        return Err(format!("{label}: non-finite float at 0x{offset:X}"));
    }
    Ok(value)
}

fn vector3(bytes: &[u8], offset: usize, label: &str) -> Result<[f32; 3], String> {
    Ok([
        finite_f32(bytes, offset, label)?,
        finite_f32(bytes, offset + 4, label)?,
        finite_f32(bytes, offset + 8, label)?,
    ])
}

fn count(value: u32, limit: usize, label: &str) -> Result<usize, String> {
    let value = value as usize;
    if value > limit {
        return Err(format!("{label}: {value} exceeds limit {limit}"));
    }
    Ok(value)
}

fn ascii_name(bytes: &[u8], area: &ForceEffectSpan, label: &str) -> Result<String, String> {
    let raw = &bytes[area.offset..area.end()];
    let end = raw
        .iter()
        .position(|b| *b == 0)
        .ok_or_else(|| format!("{label}: missing NUL terminator"))?;
    if raw[..end].iter().any(|b| !(0x20..=0x7E).contains(b)) {
        return Err(format!("{label}: name is not printable ASCII"));
    }
    Ok(String::from_utf8(raw[..end].to_vec()).expect("checked ASCII"))
}

fn unknown_regions(
    bytes: &[u8],
    mut known: Vec<ForceEffectSpan>,
) -> Result<Vec<ForceEffectSpan>, String> {
    known.retain(|area| area.length != 0);
    known.sort_by_key(|area| area.offset);
    let mut cursor = 0;
    let mut regions = Vec::new();
    for area in known {
        if area.offset < cursor {
            return Err(format!(
                "Force effect regions overlap at 0x{:X}",
                area.offset
            ));
        }
        if area.offset > cursor {
            regions.push(ForceEffectSpan {
                offset: cursor,
                length: area.offset - cursor,
            });
        }
        cursor = area.end();
    }
    if cursor < bytes.len() {
        regions.push(ForceEffectSpan {
            offset: cursor,
            length: bytes.len() - cursor,
        });
    }
    Ok(regions)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEidxEffect {
    pub child_index: u32,
    pub name_crc32: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEidxResource {
    pub child_index: u32,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEidx {
    pub version: u32,
    pub owner: String,
    pub shared_owner: String,
    pub effects: Vec<ForceEidxEffect>,
    pub textures: Vec<ForceEidxResource>,
    pub models: Vec<ForceEidxResource>,
    pub unknown_regions: Vec<ForceEffectSpan>,
}

/// Parse Force's LE EIDX v2, whose texture/model records are 132 bytes.
/// External FHM child bounds and resource signatures are checked separately.
pub fn parse_eidx(bytes: &[u8]) -> Result<ForceEidx, String> {
    check_input(bytes, b"EIDX", 0x60)?;
    let version = u32_at(bytes, 4)?;
    if version != 2 {
        return Err(format!("Unsupported Force EIDX version {version}"));
    }
    let mut areas = vec![span(bytes, 0, 0x60, "EIDX header")?];
    let mut tables = Vec::new();
    let mut total = 0usize;
    for (at, stride) in [(8, 8usize), (0x10, 132), (0x18, 132)] {
        let n = count(u32_at(bytes, at)?, MAX_RECORDS, "EIDX count")?;
        total = total
            .checked_add(n)
            .ok_or("EIDX aggregate count overflow")?;
        if total > MAX_RECORDS {
            return Err("EIDX aggregate record limit exceeded".to_string());
        }
        let offset = u32_at(bytes, at + 4)? as usize;
        if n != 0 && offset < 0x60 {
            return Err("EIDX table overlaps header".to_string());
        }
        let area = span(bytes, offset, n * stride, "EIDX table")?;
        areas.push(area.clone());
        tables.push((n, area));
    }
    let mut effects = Vec::with_capacity(tables[0].0);
    for i in 0..tables[0].0 {
        let at = tables[0].1.offset + i * 8;
        effects.push(ForceEidxEffect {
            child_index: u32_at(bytes, at)?,
            name_crc32: u32_at(bytes, at + 4)?,
        });
    }
    let read_resources =
        |n: usize, table: &ForceEffectSpan| -> Result<Vec<ForceEidxResource>, String> {
            let mut records = Vec::with_capacity(n);
            for i in 0..n {
                let at = table.offset + i * 132;
                records.push(ForceEidxResource {
                    child_index: u32_at(bytes, at)?,
                    name: ascii_name(
                        bytes,
                        &span(bytes, at + 4, 128, "EIDX resource name")?,
                        "EIDX resource",
                    )?,
                });
            }
            Ok(records)
        };
    Ok(ForceEidx {
        version,
        owner: ascii_name(bytes, &span(bytes, 0x20, 32, "EIDX owner")?, "EIDX owner")?,
        shared_owner: ascii_name(
            bytes,
            &span(bytes, 0x40, 32, "EIDX shared owner")?,
            "EIDX shared owner",
        )?,
        effects,
        textures: read_resources(tables[1].0, &tables[1].1)?,
        models: read_resources(tables[2].0, &tables[2].1)?,
        unknown_regions: unknown_regions(bytes, areas)?,
    })
}

/// Check every indexed child without copying any FHM payload.
pub fn validate_eidx_children(index: &ForceEidx, children: &[&[u8]]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for (child, expected) in index
        .effects
        .iter()
        .map(|item| (item.child_index, b"IBMB" as &[u8; 4]))
        .chain(
            index
                .textures
                .iter()
                .map(|item| (item.child_index, b"GXT\0")),
        )
        .chain(index.models.iter().map(|item| (item.child_index, b"BR3M")))
    {
        if !seen.insert(child) {
            return Err(format!("EIDX child {child} is indexed more than once"));
        }
        let payload = children
            .get(child as usize)
            .ok_or_else(|| format!("EIDX child {child} is absent"))?;
        if payload.get(..4) != Some(expected.as_slice()) {
            return Err(format!(
                "EIDX child {child} expected {:?}",
                String::from_utf8_lossy(expected)
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbString {
    /// Includes the NUL byte. CP932 labels remain byte spans when not ASCII.
    pub span: ForceEffectSpan,
    pub ascii: Option<String>,
    pub text_cp932: String,
    pub decode_errors: bool,
    pub resource_path_candidate: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbReference {
    pub field_offset: usize,
    pub base_kind: &'static str,
    pub raw_offset: u64,
    pub target_offset: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbParameter {
    pub entry: ForceEffectSpan,
    pub name: Option<ForceIbmbString>,
    pub kind: u32,
    pub reserved_word: u32,
    pub value_low_u32: u32,
    pub value_high_u32: u32,
    pub referenced_string: Option<ForceIbmbString>,
    pub body_reference: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbParameterTable {
    pub header: ForceEffectSpan,
    pub reserved_word: u32,
    pub entries: Vec<ForceIbmbParameter>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbBodyLink {
    pub node_field_offset: usize,
    /// These two words precede the native-relocated pointer. They are retained
    /// without inventing a key count, interpolation mode, or key-record stride.
    pub preceding_words: [u32; 2],
    pub target_offset: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbNode {
    pub index: usize,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub kind: u32,
    pub record: ForceEffectSpan,
    pub subtree: ForceEffectSpan,
    pub header_words: [u32; 6],
    pub native_child_pointer_storage: Option<ForceEffectSpan>,
    pub references: Vec<ForceIbmbReference>,
    pub referenced_strings: Vec<ForceIbmbString>,
    pub body_links: Vec<ForceIbmbBodyLink>,
    pub parameter_tables: Vec<ForceIbmbParameterTable>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmb {
    pub file_size: usize,
    pub header_words: Vec<u32>,
    pub string_region: ForceEffectSpan,
    pub strings: Vec<ForceIbmbString>,
    pub resource_paths: Vec<String>,
    pub body_region: ForceEffectSpan,
    pub header_references: Vec<ForceIbmbReference>,
    pub root_parameters: ForceIbmbParameterTable,
    pub nodes: Vec<ForceIbmbNode>,
    pub node_region: ForceEffectSpan,
    pub unknown_regions: Vec<ForceEffectSpan>,
    pub semantic_status: &'static str,
}

type IbmbNodeSchema = (&'static [usize], &'static [usize], Option<usize>);

/// Relative field offsets transcribed from sub_8133AEC4's actual type cases.
/// The third value is the embedded named-parameter table, when present.
fn ibmb_node_schema(kind: u32) -> Option<IbmbNodeSchema> {
    Some(match kind {
        0 => (
            &[416, 424, 432],
            &[24, 584, 600, 632, 648, 664, 680, 696, 712, 728],
            None,
        ),
        2 => (
            &[1376, 1384, 1392, 1400, 1408, 1416, 1424],
            &[
                24, 1632, 1672, 1688, 1704, 1720, 1752, 1768, 1784, 1800, 1816, 1832, 1848, 1864,
                1880, 1896, 1912, 1928, 1944, 1960, 1976, 1992, 2008, 2024, 2040, 2056, 2072, 2088,
                2104, 2120, 2136, 2240, 2256,
            ],
            Some(1624),
        ),
        3 => (
            &[1120, 1128, 1136, 1144, 1152, 1160, 1168],
            &[
                24, 1368, 1408, 1424, 1440, 1456, 1488, 1504, 1520, 1536, 1552, 1568, 1584, 1600,
                1616, 1632, 1648, 1664, 1680, 1696, 1712, 1728, 1744, 1760, 1776, 1792, 1808, 1912,
                1928,
            ],
            Some(1360),
        ),
        4 => (
            &[224, 232, 240, 248, 256],
            &[24, 416, 456, 472, 488, 504, 536, 552, 568],
            Some(408),
        ),
        5 => (
            &[240, 248, 256, 264, 272, 280, 288],
            &[24, 456, 504, 544],
            Some(448),
        ),
        6 => (
            &[1152, 1160, 1168, 1176, 1184, 1192, 1200, 1208, 1216],
            &[
                24, 1432, 1472, 1488, 1504, 1520, 1552, 1568, 1584, 1600, 1616, 1632, 1648, 1664,
                1680, 1696, 1712, 1728, 1744, 1760, 1776, 1792, 1808, 1824, 1840, 1856, 1872, 1976,
                1992,
            ],
            Some(1424),
        ),
        7 => (
            &[1152, 1160, 1168, 1176, 1184, 1192, 1200],
            &[
                24, 1408, 1448, 1464, 1480, 1496, 1528, 1544, 1560, 1576, 1592, 1608, 1624, 1640,
                1656, 1672, 1688, 1704, 1720, 1736, 1752, 1768, 1784, 1800, 1816, 1832, 1848, 1864,
                1968, 1984,
            ],
            Some(1400),
        ),
        9 => (&[64], &[24, 112, 136], None),
        10 => (&[112], &[24, 160, 176, 192, 224], None),
        11 => (&[80], &[24, 136, 152, 192, 208], None),
        12 => (&[64], &[24, 120, 136, 160], None),
        13 => (&[48], &[24, 96], None),
        14 => (&[112], &[24, 176, 192, 208], None),
        15 => (&[112, 120, 128], &[24, 208], None),
        17 => (&[48, 56, 64], &[24], None),
        _ => return None,
    })
}

struct IbmbTreeReader<'a> {
    bytes: &'a [u8],
    strings: &'a ForceEffectSpan,
    body: &'a ForceEffectSpan,
    nodes: Vec<ForceIbmbNode>,
    parameter_budget: usize,
    text_budget: usize,
}

impl IbmbTreeReader<'_> {
    fn charge_text(&mut self, bytes: usize) -> Result<(), String> {
        self.text_budget = self
            .text_budget
            .checked_sub(bytes)
            .ok_or("IBMB tree text budget exceeded")?;
        Ok(())
    }

    fn node(&mut self, at: usize, parent: Option<usize>, depth: usize) -> Result<usize, String> {
        if depth > 128 || self.nodes.len() >= 4096 {
            return Err("IBMB tree depth or node count exceeds limit".to_string());
        }
        if at < 96 || at >= self.strings.offset {
            return Err("IBMB node is outside serialized node region".to_string());
        }
        span(self.bytes, at, 32, "IBMB node header")?;
        let kind = u32_at(self.bytes, at)?;
        let size = u32_at(self.bytes, at + 4)? as usize;
        let child_count = count(u32_at(self.bytes, at + 8)?, 4096, "IBMB child count")?;
        let (string_fields, body_fields, parameter_field) = ibmb_node_schema(kind)
            .ok_or_else(|| format!("Unsupported native IBMB node kind {kind}"))?;
        if size < 32
            || at
                .checked_add(size)
                .is_none_or(|end| end > self.strings.offset)
        {
            return Err("IBMB node record exceeds node region".to_string());
        }
        let record = span(self.bytes, at, size, "IBMB node record")?;
        let mut references = Vec::new();
        let mut referenced_strings = Vec::new();
        let mut body_links = Vec::new();
        for (fields, base, base_kind) in [
            (string_fields, self.strings.offset, "strings"),
            (body_fields, self.body.offset, "body"),
        ] {
            for field in fields {
                if field + 8 > size {
                    return Err(format!(
                        "IBMB kind {kind} has short record for field {field}"
                    ));
                }
                let raw_offset = u64_at(self.bytes, at + field)?;
                let target_offset =
                    relative_target(self.bytes, base, raw_offset, "IBMB node reference")?;
                if base_kind == "strings" {
                    if let Some(target) = target_offset {
                        let text = ibmb_string_at(self.bytes, self.strings, target)?;
                        self.charge_text(text.span.length)?;
                        referenced_strings.push(text);
                    }
                } else if *field != 24 && Some(*field) != parameter_field.map(|value| value + 8) {
                    body_links.push(ForceIbmbBodyLink {
                        node_field_offset: *field,
                        preceding_words: [
                            u32_at(self.bytes, at + field - 8)?,
                            u32_at(self.bytes, at + field - 4)?,
                        ],
                        target_offset,
                    });
                }
                references.push(ForceIbmbReference {
                    field_offset: at + field,
                    base_kind,
                    raw_offset,
                    target_offset,
                });
            }
        }
        let child_storage_at = relative_target(
            self.bytes,
            self.body.offset,
            u64_at(self.bytes, at + 24)?,
            "IBMB native child pointers",
        )?;
        let native_child_pointer_storage = if child_count == 0 {
            None
        } else {
            Some(span(
                self.bytes,
                child_storage_at.ok_or("IBMB children have null pointer storage")?,
                child_count * 4,
                "IBMB native child-pointer writes",
            )?)
        };
        let mut parameter_tables = Vec::new();
        if let Some(field) = parameter_field {
            if field + 16 > size {
                return Err("IBMB embedded parameter table exceeds record".to_string());
            }
            let n = count(
                u32_at(self.bytes, at + field)?,
                MAX_RECORDS,
                "IBMB node parameter count",
            )?;
            self.parameter_budget = self
                .parameter_budget
                .checked_sub(n)
                .ok_or("IBMB aggregate parameter budget exceeded")?;
            let table = ibmb_parameter_table(self.bytes, self.strings, self.body, at + field)?;
            for entry in &table.entries {
                self.charge_text(
                    entry.name.as_ref().map_or(0, |value| value.span.length)
                        + entry
                            .referenced_string
                            .as_ref()
                            .map_or(0, |value| value.span.length),
                )?;
            }
            parameter_tables.push(table);
        }
        let index = self.nodes.len();
        self.nodes.push(ForceIbmbNode {
            index,
            parent,
            children: Vec::with_capacity(child_count),
            kind,
            record: record.clone(),
            subtree: record,
            header_words: [
                u32_at(self.bytes, at)?,
                u32_at(self.bytes, at + 4)?,
                u32_at(self.bytes, at + 8)?,
                u32_at(self.bytes, at + 12)?,
                u32_at(self.bytes, at + 16)?,
                u32_at(self.bytes, at + 20)?,
            ],
            native_child_pointer_storage,
            references,
            referenced_strings,
            body_links,
            parameter_tables,
        });
        let mut cursor = at + size;
        for _ in 0..child_count {
            let child = self.nodes.len();
            cursor = self.node(cursor, Some(index), depth + 1)?;
            self.nodes[index].children.push(child);
        }
        self.nodes[index].subtree.length = cursor - at;
        Ok(cursor)
    }
}

fn relative_target(
    bytes: &[u8],
    base: usize,
    raw: u64,
    label: &str,
) -> Result<Option<usize>, String> {
    if raw == u64::MAX {
        return Ok(None);
    }
    let relative =
        usize::try_from(raw).map_err(|_| format!("{label}: relative offset does not fit host"))?;
    let target = base
        .checked_add(relative)
        .ok_or_else(|| format!("{label}: relative offset overflow"))?;
    span(bytes, target, 0, label)?;
    Ok(Some(target))
}

fn ibmb_string_at(
    bytes: &[u8],
    region: &ForceEffectSpan,
    at: usize,
) -> Result<ForceIbmbString, String> {
    if at < region.offset || at >= region.end() {
        return Err(format!(
            "IBMB string reference 0x{at:X} is outside string region"
        ));
    }
    let length = bytes[at..region.end()]
        .iter()
        .position(|b| *b == 0)
        .ok_or_else(|| format!("IBMB string at 0x{at:X} lacks terminator"))?;
    if length > 4096 {
        return Err("IBMB string exceeds 4096 bytes".to_string());
    }
    let raw = &bytes[at..at + length];
    let ascii = raw
        .iter()
        .all(|b| (0x20..=0x7E).contains(b))
        .then(|| String::from_utf8(raw.to_vec()).expect("checked ASCII"));
    let (text, decode_errors) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(raw);
    let resource_path_candidate = ascii.as_ref().is_some_and(|name| name.contains("/eff_"));
    Ok(ForceIbmbString {
        span: ForceEffectSpan {
            offset: at,
            length: length + 1,
        },
        ascii,
        text_cp932: text.into_owned(),
        decode_errors,
        resource_path_candidate,
    })
}

fn ibmb_parameter_table(
    bytes: &[u8],
    string_region: &ForceEffectSpan,
    body: &ForceEffectSpan,
    at: usize,
) -> Result<ForceIbmbParameterTable, String> {
    let header = span(bytes, at, 16, "IBMB parameter table")?;
    let n = count(u32_at(bytes, at)?, MAX_RECORDS, "IBMB parameter count")?;
    let array = relative_target(
        bytes,
        body.offset,
        u64_at(bytes, at + 8)?,
        "IBMB parameter entries",
    )?;
    if n != 0 && array.is_none() {
        return Err("IBMB nonempty parameter table has null array".to_string());
    }
    let mut entries = Vec::with_capacity(n);
    let mut text_bytes = 0usize;
    if let Some(array) = array {
        span(bytes, array, n * 24, "IBMB parameter entries")?;
        for i in 0..n {
            let entry_at = array + i * 24;
            let name_at = relative_target(
                bytes,
                string_region.offset,
                u64_at(bytes, entry_at)?,
                "IBMB parameter name",
            )?;
            let kind = u32_at(bytes, entry_at + 8)?;
            let value_raw = u64_at(bytes, entry_at + 16)?;
            let referenced_string = if kind == 2 {
                relative_target(
                    bytes,
                    string_region.offset,
                    value_raw,
                    "IBMB string parameter",
                )?
                .map(|at| ibmb_string_at(bytes, string_region, at))
                .transpose()?
            } else {
                None
            };
            let body_reference = if kind == 3 || kind == 4 {
                relative_target(bytes, body.offset, value_raw, "IBMB body parameter")?
            } else {
                None
            };
            let name = name_at
                .map(|at| ibmb_string_at(bytes, string_region, at))
                .transpose()?;
            text_bytes += name.as_ref().map_or(0, |name| name.span.length)
                + referenced_string
                    .as_ref()
                    .map_or(0, |value| value.span.length);
            if text_bytes > MAX_IBMB_TEXT_BYTES {
                return Err("IBMB parameter text exceeds aggregate byte budget".to_string());
            }
            entries.push(ForceIbmbParameter {
                entry: ForceEffectSpan {
                    offset: entry_at,
                    length: 24,
                },
                name,
                kind,
                reserved_word: u32_at(bytes, entry_at + 12)?,
                value_low_u32: value_raw as u32,
                value_high_u32: (value_raw >> 32) as u32,
                referenced_string,
                body_reference,
            });
        }
    }
    Ok(ForceIbmbParameterTable {
        header,
        reserved_word: u32_at(bytes, at + 4)?,
        entries,
    })
}

/// Parse the observed IBMB 0x54/0x41 profile's string region and references.
/// Numeric header words and all unclassified bytes remain available by span.
/// This does not interpret emitter flags, curves, lifetime, or rendering state.
pub fn parse_ibmb(bytes: &[u8]) -> Result<ForceIbmb, String> {
    check_input(bytes, b"IBMB", 0x340)?;
    if u32_at(bytes, 4)? != 0x54 || bytes[8] != 0x41 {
        return Err("Unsupported IBMB profile; expected words 0x54/0x41".to_string());
    }
    if bytes[9] & 1 != 0 {
        return Err("IBMB already contains relocated runtime pointers".to_string());
    }
    let begin = u32_at(bytes, 0x58)? as usize;
    let end = u32_at(bytes, 0x5C)? as usize;
    if begin < 0x340 || end < begin {
        return Err("IBMB string-region offsets are reversed or overlap header".to_string());
    }
    let string_region = span(bytes, begin, end - begin, "IBMB observed string region")?;
    if string_region.length > MAX_IBMB_TEXT_BYTES {
        return Err("IBMB string region exceeds text byte budget".to_string());
    }
    let body_region = span(bytes, end, bytes.len() - end, "IBMB body region")?;
    let mut at = begin;
    let mut strings = Vec::new();
    let mut resource_paths = BTreeSet::new();
    while at < end {
        if bytes[at] == 0xBA {
            if bytes[at..end].iter().any(|byte| *byte != 0xBA) {
                return Err("IBMB string-region padding has non-0xBA bytes".to_string());
            }
            break;
        }
        if strings.len() >= MAX_RECORDS {
            return Err("IBMB string count exceeds limit".to_string());
        }
        let item = ibmb_string_at(bytes, &string_region, at)?;
        if let Some(name) = item.ascii.as_ref().filter(|_| item.resource_path_candidate) {
            resource_paths.insert(name.clone());
        }
        at = item.span.end();
        strings.push(item);
    }
    let mut header_references = Vec::new();
    for (offsets, base, base_kind) in [
        (&[512usize, 520, 528][..], begin, "strings"),
        (
            &[120usize, 680, 696, 728, 744, 760, 776, 792, 808, 824][..],
            end,
            "body",
        ),
    ] {
        for field_offset in offsets {
            let raw_offset = u64_at(bytes, *field_offset)?;
            let target_offset = relative_target(bytes, base, raw_offset, "IBMB header reference")?;
            if base_kind == "strings" {
                if let Some(target) = target_offset {
                    ibmb_string_at(bytes, &string_region, target)?;
                }
            }
            header_references.push(ForceIbmbReference {
                field_offset: *field_offset,
                base_kind,
                raw_offset,
                target_offset,
            });
        }
    }
    let root_at = end
        .checked_add(u32_at(bytes, 64)? as usize)
        .ok_or("IBMB root parameter offset overflow")?;
    let root_parameters = ibmb_parameter_table(bytes, &string_region, &body_region, root_at)?;
    let root_text_bytes: usize = root_parameters
        .entries
        .iter()
        .map(|entry| {
            entry.name.as_ref().map_or(0, |value| value.span.length)
                + entry
                    .referenced_string
                    .as_ref()
                    .map_or(0, |value| value.span.length)
        })
        .sum();
    let mut tree = IbmbTreeReader {
        bytes,
        strings: &string_region,
        body: &body_region,
        nodes: Vec::new(),
        parameter_budget: MAX_RECORDS
            .checked_sub(root_parameters.entries.len())
            .ok_or("IBMB parameter budget exceeded")?,
        text_budget: MAX_IBMB_TEXT_BYTES
            .checked_sub(root_text_bytes)
            .ok_or("IBMB text budget exceeded")?,
    };
    let tree_end = tree.node(96, None, 0)?;
    if tree_end != begin {
        return Err("IBMB serialized node tree does not end at string base".to_string());
    }
    let nodes = tree.nodes;
    let node_region = span(bytes, 96, begin - 96, "IBMB serialized node region")?;
    let mut known_regions = vec![
        ForceEffectSpan {
            offset: 0,
            length: 0x60,
        },
        string_region.clone(),
        root_parameters.header.clone(),
    ];
    known_regions.extend(header_references.iter().map(|reference| ForceEffectSpan {
        offset: reference.field_offset,
        length: 8,
    }));
    known_regions.extend(
        root_parameters
            .entries
            .iter()
            .map(|parameter| parameter.entry.clone()),
    );
    let unclassified = unknown_regions(bytes, known_regions)?;
    Ok(ForceIbmb {
        file_size: bytes.len(),
        header_words: (0..24)
            .map(|word| u32_at(bytes, word * 4))
            .collect::<Result<_, _>>()?,
        strings,
        resource_paths: resource_paths.into_iter().collect(),
        unknown_regions: unclassified,
        string_region,
        body_region,
        header_references,
        root_parameters,
        nodes, node_region,
        semantic_status:
            "Native-backed node tree, references and parameters; curve evaluation/render behavior incomplete",
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbResourceMatch {
    pub index_owner: String,
    pub child_index: u32,
    pub name: String,
    pub resource_kind: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbResourceResolution {
    pub source_path: String,
    /// Multiple matches are deliberately retained, including a model and image
    /// with the same stem. String-pool presence does not establish usage kind.
    pub candidates: Vec<ForceIbmbResourceMatch>,
    pub status: &'static str,
}

/// Join observed IBMB resource paths to supplied EIDX namespaces. This reports
/// missing shared owners and ambiguous stems instead of silently taking the
/// first candidate or assuming that EIDX.sharedOwner is the entire closure.
pub fn resolve_ibmb_resource_paths(
    definition: &ForceIbmb,
    indexes: &[ForceEidx],
) -> Result<Vec<ForceIbmbResourceResolution>, String> {
    if indexes.len() > 256 {
        return Err("IBMB resource resolution exceeds 256 index namespaces".to_string());
    }
    let entry_count = indexes
        .iter()
        .try_fold(0usize, |total, index| {
            total
                .checked_add(index.textures.len())?
                .checked_add(index.models.len())
        })
        .ok_or("IBMB resource-index count overflow")?;
    if entry_count > MAX_RECORDS || definition.resource_paths.len() > MAX_RECORDS {
        return Err("IBMB resource resolution exceeds aggregate record budget".to_string());
    }
    let mut by_name: BTreeMap<(&str, &str), Vec<(&ForceEidxResource, &'static str)>> =
        BTreeMap::new();
    for index in indexes {
        for (resource, suffix, kind) in index
            .textures
            .iter()
            .map(|item| (item, ".gxt", "texture"))
            .chain(index.models.iter().map(|item| (item, ".m3r", "model")))
        {
            if let Some(stem) = resource.name.strip_suffix(suffix) {
                by_name
                    .entry((&index.owner, stem))
                    .or_default()
                    .push((resource, kind));
            }
        }
    }
    let mut result = Vec::with_capacity(definition.resource_paths.len());
    let mut candidate_budget = MAX_RECORDS;
    for source_path in &definition.resource_paths {
        let (owner, stem) = source_path
            .split_once('/')
            .ok_or("IBMB resource path lacks namespace")?;
        if owner.is_empty() || stem.is_empty() || stem.contains('/') {
            return Err("IBMB resource path has unsupported nested namespace".to_string());
        }
        let mut candidates = Vec::new();
        if let Some(matches) = by_name.get(&(owner, stem)) {
            for (resource, kind) in matches {
                candidate_budget = candidate_budget
                    .checked_sub(1)
                    .ok_or("IBMB resource candidate budget exceeded")?;
                candidates.push(ForceIbmbResourceMatch {
                    index_owner: owner.to_string(),
                    child_index: resource.child_index,
                    name: resource.name.clone(),
                    resource_kind: *kind,
                });
            }
        }
        let status = match candidates.len() {
            0 => "unresolved",
            1 => "matched",
            _ => "ambiguous",
        };
        result.push(ForceIbmbResourceResolution {
            source_path: source_path.clone(),
            candidates,
            status,
        });
    }
    Ok(result)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceGxtMip {
    pub level: usize,
    pub width: u32,
    pub height: u32,
    pub payload: ForceEffectSpan,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceGxtTexture {
    pub palette_index: u32,
    pub flags: u32,
    pub texture_type: u32,
    pub format: u32,
    pub width: u16,
    pub height: u16,
    pub mip_count: u8,
    pub reserved: [u8; 3],
    pub payload: ForceEffectSpan,
    pub bcn_block_bytes: Option<usize>,
    /// Source swizzled storage; this reader does not label it linear DDS data.
    pub mips: Vec<ForceGxtMip>,
    pub unclassified_payload: Option<ForceEffectSpan>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceGxt {
    pub version: u32,
    pub data: ForceEffectSpan,
    pub palette_count_p4: u32,
    pub palette_count_p8: u32,
    pub header_padding: u32,
    pub textures: Vec<ForceGxtTexture>,
    pub unknown_regions: Vec<ForceEffectSpan>,
}

/// Read SceGxtHeader/SceGxtTextureInfo as defined by VitaSDK's psp2/gxt.h.
/// BC1/2/3 mip extents are exposed only for supported 2D layouts, without a
/// claim that the platform-specific swizzle has already been converted.
pub fn parse_gxt(bytes: &[u8]) -> Result<ForceGxt, String> {
    check_input(bytes, b"GXT\0", 0x20)?;
    let version = u32_at(bytes, 4)?;
    if version != 0x1000_0003 {
        return Err(format!("Unsupported GXT version 0x{version:08X}"));
    }
    let n = count(u32_at(bytes, 8)?, MAX_RECORDS, "GXT texture count")?;
    let metadata = span(bytes, 0, 0x20 + n * 0x20, "GXT texture-info table")?;
    let data = span(
        bytes,
        u32_at(bytes, 0x0C)? as usize,
        u32_at(bytes, 0x10)? as usize,
        "GXT data",
    )?;
    if data.offset < metadata.end() {
        return Err("GXT data overlaps texture-info table".to_string());
    }
    let mut textures = Vec::with_capacity(n);
    for i in 0..n {
        let at = 0x20 + i * 0x20;
        let payload = span(
            bytes,
            u32_at(bytes, at)? as usize,
            u32_at(bytes, at + 4)? as usize,
            "GXT texture payload",
        )?;
        if payload.offset < data.offset || payload.end() > data.end() {
            return Err(format!("GXT texture {i} is outside header data region"));
        }
        let texture_type = u32_at(bytes, at + 0x10)?;
        let format = u32_at(bytes, at + 0x14)?;
        let width = u16_at(bytes, at + 0x18)?;
        let height = u16_at(bytes, at + 0x1A)?;
        let mip_count = bytes[at + 0x1C];
        if width == 0 || height == 0 || mip_count == 0 || mip_count > 16 {
            return Err(format!(
                "GXT texture {i} has invalid dimensions or mip count"
            ));
        }
        let block_bytes = match format {
            0x8500_0000 => Some(8usize),
            0x8600_0000 | 0x8700_0000 => Some(16usize),
            _ => None,
        };
        let mut mips = Vec::new();
        let mut cursor = payload.offset;
        if let Some(block_bytes) = block_bytes.filter(|_| texture_type == 0) {
            if texture_type == 0 && (!width.is_power_of_two() || !height.is_power_of_two()) {
                return Err(
                    "GXT power-of-two swizzled texture has arbitrary dimensions".to_string()
                );
            }
            let maximum_mips = 16 - width.max(height).leading_zeros() as u8;
            if mip_count > maximum_mips {
                return Err("GXT mip count exceeds dimensions".to_string());
            }
            for level in 0..usize::from(mip_count) {
                let w = (u32::from(width) >> level).max(1);
                let h = (u32::from(height) >> level).max(1);
                let length = (w.div_ceil(4) as usize)
                    .checked_mul(h.div_ceil(4) as usize)
                    .and_then(|blocks| blocks.checked_mul(block_bytes))
                    .ok_or("GXT mip size overflow")?;
                let area = span(bytes, cursor, length, "GXT BC mip")?;
                if area.end() > payload.end() {
                    return Err(format!("GXT texture {i} mip {level} exceeds payload"));
                }
                cursor = area.end();
                mips.push(ForceGxtMip {
                    level,
                    width: w,
                    height: h,
                    payload: area,
                });
            }
        }
        textures.push(ForceGxtTexture {
            palette_index: u32_at(bytes, at + 8)?,
            flags: u32_at(bytes, at + 0x0C)?,
            texture_type,
            format,
            width,
            height,
            mip_count,
            reserved: bytes[at + 0x1D..at + 0x20]
                .try_into()
                .expect("checked info table"),
            payload: payload.clone(),
            bcn_block_bytes: block_bytes,
            mips,
            unclassified_payload: (cursor < payload.end()).then_some(ForceEffectSpan {
                offset: cursor,
                length: payload.end() - cursor,
            }),
        });
    }
    Ok(ForceGxt {
        version,
        data: data.clone(),
        palette_count_p4: u32_at(bytes, 0x14)?,
        palette_count_p8: u32_at(bytes, 0x18)?,
        header_padding: u32_at(bytes, 0x1C)?,
        textures,
        unknown_regions: unknown_regions(bytes, vec![metadata, data])?,
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBr3mVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color_raw: u32,
    pub uv: [f32; 2],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBr3m {
    pub header_words: Vec<u32>,
    pub material_words: Vec<u32>,
    pub texture_name: String,
    pub vertex_stride: usize,
    pub vertices: Vec<ForceBr3mVertex>,
    pub indices: Vec<u16>,
    /// Observed one f32 per triangle; its rendering/physics meaning is unknown.
    pub triangle_values_raw: Vec<u32>,
    pub unknown_regions: Vec<ForceEffectSpan>,
    pub semantic_status: &'static str,
}

/// Decode the observed single-material BR3M profile. Positions, normals, raw
/// colors, UVs and U16 triangles are exposed, with all padding/unknown bytes
/// retained as spans. No target shader equivalence is implied.
pub fn parse_br3m(bytes: &[u8]) -> Result<ForceBr3m, String> {
    check_input(bytes, b"BR3M", 0x40)?;
    if u32_at(bytes, 4)? != 0x20 || u32_at(bytes, 8)? != 1 {
        return Err("Unsupported BR3M profile; expected words 0x20/1".to_string());
    }
    let offsets = (0..7)
        .map(|i| u32_at(bytes, 0x10 + i * 4).map(|value| value as usize))
        .collect::<Result<Vec<_>, _>>()?;
    if offsets[0] < 0x40
        || offsets.windows(2).any(|pair| pair[0] > pair[1])
        || offsets[6] != bytes.len()
    {
        return Err("BR3M section offsets are unordered or end does not match file".to_string());
    }
    let name = span(
        bytes,
        offsets[0],
        offsets[1] - offsets[0],
        "BR3M texture name",
    )?;
    let material = span(bytes, offsets[1], 80, "BR3M material")?;
    if material.end() > offsets[2] {
        return Err("BR3M material overlaps indices".to_string());
    }
    let vertex_stride = u32_at(bytes, material.offset + 0x20)? as usize;
    if vertex_stride != 36 {
        return Err(format!("Unsupported BR3M vertex stride {vertex_stride}"));
    }
    let vertex_count = count(
        u32_at(bytes, material.offset + 0x24)?,
        MAX_VERTICES,
        "BR3M vertex count",
    )?;
    let index_count = count(
        u32_at(bytes, material.offset + 0x2C)?,
        MAX_INDICES,
        "BR3M index count",
    )?;
    if vertex_count == 0 || index_count % 3 != 0 {
        return Err("BR3M requires vertices and triangle-list index count".to_string());
    }
    let indices_span = span(bytes, offsets[2], index_count * 2, "BR3M indices")?;
    let vertices_span = span(bytes, offsets[3], vertex_count * 36, "BR3M vertices")?;
    let triangle_span = span(
        bytes,
        offsets[4],
        index_count / 3 * 4,
        "BR3M triangle values",
    )?;
    if indices_span.end() > offsets[3]
        || vertices_span.end() > offsets[4]
        || triangle_span.end() > offsets[5]
    {
        return Err("BR3M buffer exceeds its next section".to_string());
    }
    let mut vertices = Vec::new();
    vertices
        .try_reserve_exact(vertex_count)
        .map_err(|_| "BR3M vertex allocation failed")?;
    for i in 0..vertex_count {
        let at = vertices_span.offset + i * 36;
        vertices.push(ForceBr3mVertex {
            position: vector3(bytes, at, "BR3M position")?,
            normal: vector3(bytes, at + 12, "BR3M normal")?,
            color_raw: u32_at(bytes, at + 24)?,
            uv: [
                finite_f32(bytes, at + 28, "BR3M UV")?,
                finite_f32(bytes, at + 32, "BR3M UV")?,
            ],
        });
    }
    let mut indices = Vec::new();
    indices
        .try_reserve_exact(index_count)
        .map_err(|_| "BR3M index allocation failed")?;
    for i in 0..index_count {
        let index = u16_at(bytes, indices_span.offset + i * 2)?;
        if usize::from(index) >= vertex_count {
            return Err(format!("BR3M index {i} references missing vertex {index}"));
        }
        indices.push(index);
    }
    let triangle_values_raw = (0..index_count / 3)
        .map(|i| u32_at(bytes, triangle_span.offset + i * 4))
        .collect::<Result<_, _>>()?;
    Ok(ForceBr3m {
        header_words: (0..16)
            .map(|i| u32_at(bytes, i * 4))
            .collect::<Result<_, _>>()?,
        material_words: (0..20)
            .map(|i| u32_at(bytes, material.offset + i * 4))
            .collect::<Result<_, _>>()?,
        texture_name: ascii_name(bytes, &name, "BR3M texture name")?,
        vertex_stride,
        vertices,
        indices,
        triangle_values_raw,
        unknown_regions: unknown_regions(
            bytes,
            vec![
                ForceEffectSpan {
                    offset: 0,
                    length: 0x40,
                },
                name,
                material,
                indices_span,
                vertices_span,
                triangle_span,
            ],
        )?,
        semantic_status:
            "Observed geometry profile; material and triangle-value semantics incomplete",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn rejects_malicious_eidx_counts_and_table_overlap() {
        let mut bytes = vec![0; 0x68];
        bytes[..4].copy_from_slice(b"EIDX");
        put(&mut bytes, 4, 2);
        put(&mut bytes, 8, u32::MAX);
        assert!(parse_eidx(&bytes).is_err());
        put(&mut bytes, 8, 1);
        put(&mut bytes, 0x0C, 0x20);
        assert!(parse_eidx(&bytes).is_err());
    }

    #[test]
    fn ibmb_keeps_non_ascii_labels_as_spans_and_rejects_bad_terminators() {
        let mut bytes = vec![0; 0x400];
        bytes[..4].copy_from_slice(b"IBMB");
        put(&mut bytes, 4, 0x54);
        put(&mut bytes, 8, 0x41);
        put(&mut bytes, 0x58, 0x360);
        put(&mut bytes, 0x5C, 0x3A0);
        put(&mut bytes, 0x64, 0x300);
        bytes[0x360..0x3A0].fill(0xBA);
        bytes[0x360..0x36E].copy_from_slice(b"00common/eff_x");
        bytes[0x36E] = 0;
        bytes[0x36F..0x372].copy_from_slice(&[0x83, 0x41, 0]);
        let result = parse_ibmb(&bytes).expect("bounded pool");
        assert_eq!(result.resource_paths, vec!["00common/eff_x"]);
        assert!(result.strings.iter().any(|item| item.ascii.is_none()));
        bytes[0x371..0x3A0].fill(1);
        assert!(parse_ibmb(&bytes).is_err());
    }

    #[test]
    fn gxt_checks_mip_payload_before_allocating_decoded_data() {
        let mut bytes = vec![0; 0x50];
        bytes[..4].copy_from_slice(b"GXT\0");
        put(&mut bytes, 4, 0x1000_0003);
        put(&mut bytes, 8, 1);
        put(&mut bytes, 0x0C, 0x40);
        put(&mut bytes, 0x10, 16);
        put(&mut bytes, 0x20, 0x40);
        put(&mut bytes, 0x24, 16);
        put(&mut bytes, 0x34, 0x8700_0000);
        bytes[0x38..0x3C].copy_from_slice(&[4, 0, 4, 0]);
        bytes[0x3C] = 1;
        let parsed = parse_gxt(&bytes).expect("one BC3 block");
        assert_eq!(parsed.textures[0].mips[0].payload.length, 16);
        bytes[0x38..0x3C].copy_from_slice(&[8, 0, 8, 0]);
        assert!(parse_gxt(&bytes).is_err());
    }
}
