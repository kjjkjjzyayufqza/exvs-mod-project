//! Bounded Force COMP and FHM readers for the existing EXVS Mod Project.
//! Native FHM evidence is recorded in local-note/force-nz999-port/.

use flate2::{Decompress, FlushDecompress, Status};
use serde::Serialize;

const MAX_BYTES: usize = 256 * 1024 * 1024;
const MAX_NODES: usize = 100_000;
const MAX_DEPTH: usize = 16;
const NULL_FLAG: u32 = 0x10000;

#[derive(Debug, Clone, Serialize)]
pub struct ForceFhmMember {
    pub index: usize,
    pub relative_offset: u32,
    pub size_slot: u32,
    pub flags: u32,
    pub fourth_word: u32,
    pub payload_offset: Option<usize>,
    pub payload_size: usize,
    pub folder: Option<ForceFhmFolder>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ForceFhmFolder {
    pub offset: usize,
    pub extent_end: usize,
    pub table_offset: usize,
    pub big_endian: bool,
    pub members: Vec<ForceFhmMember>,
}

#[derive(Debug)]
pub struct ForceArchive {
    decoded: Vec<u8>,
    pub was_compressed: bool,
    pub root: ForceFhmFolder,
}

impl ForceArchive {
    /// Parse one COMP-wrapped or raw FHM. Nested COMP leaves stay opaque.
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let was_compressed = data.starts_with(b"COMP");
        let decoded = if was_compressed {
            decode_force_comp(data)?
        } else {
            if data.len() > MAX_BYTES {
                return Err("Force FHM: input exceeds byte budget".into());
            }
            data.to_vec()
        };
        let mut nodes = 0;
        let root = parse_folder(&decoded, 0, decoded.len(), 0, &mut nodes)?;
        Ok(Self {
            decoded,
            was_compressed,
            root,
        })
    }

    pub fn decoded_bytes(&self) -> &[u8] {
        &self.decoded
    }

    pub fn member(&self, path: &[usize]) -> Result<&ForceFhmMember, String> {
        let mut folder = &self.root;
        let mut indices = path.iter().peekable();
        while let Some(&index) = indices.next() {
            let member = folder
                .members
                .get(index)
                .ok_or_else(|| format!("Force FHM: member index {index} absent"))?;
            if indices.peek().is_none() {
                return Ok(member);
            }
            folder = member
                .folder
                .as_ref()
                .ok_or_else(|| format!("Force FHM: member {index} is not a folder"))?;
        }
        Err("Force FHM: empty member path".into())
    }

    pub fn member_bytes(&self, path: &[usize]) -> Result<&[u8], String> {
        let member = self.member(path)?;
        let start = member
            .payload_offset
            .ok_or("Force FHM: member has no payload")?;
        span(&self.decoded, start, member.payload_size)
    }
}

pub fn decode_force_comp(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || !data.starts_with(b"COMP") {
        return Err("Force COMP: incomplete header or wrong magic".into());
    }
    let expected = word(data, 4, false)? as usize;
    let stored = word(data, 8, false)? as usize;
    if expected > MAX_BYTES || stored != data.len() - 12 {
        return Err("Force COMP: byte budget or stored-length mismatch".into());
    }
    // One extra byte detects a stream that exceeds its declared output size.
    let mut output = vec![0; expected + 1];
    let mut decoder = Decompress::new(true);
    let status = decoder
        .decompress(&data[12..], &mut output, FlushDecompress::Finish)
        .map_err(|error| format!("Force COMP: {error}"))?;
    if status != Status::StreamEnd
        || decoder.total_in() != stored as u64
        || decoder.total_out() != expected as u64
    {
        return Err("Force COMP: output size, stream end or exact consumption mismatch".into());
    }
    output.truncate(expected);
    Ok(output)
}

fn span(data: &[u8], start: usize, size: usize) -> Result<&[u8], String> {
    let end = start.checked_add(size).ok_or("Force FHM: span overflow")?;
    data.get(start..end)
        .ok_or_else(|| format!("Force FHM: span beyond input at {start:#x}"))
}

fn word(data: &[u8], at: usize, big: bool) -> Result<u32, String> {
    let bytes: [u8; 4] = span(data, at, 4)?
        .try_into()
        .map_err(|_| "Force FHM: short word")?;
    Ok(if big {
        u32::from_be_bytes(bytes)
    } else {
        u32::from_le_bytes(bytes)
    })
}

fn parse_folder(
    data: &[u8],
    base: usize,
    limit: usize,
    depth: usize,
    nodes: &mut usize,
) -> Result<ForceFhmFolder, String> {
    if depth > MAX_DEPTH || limit > data.len() || base > limit || limit - base < 16 {
        return Err("Force FHM: folder depth or parent bounds invalid".into());
    }
    if span(data, base, 4)? != b"FHM " {
        return Err(format!("Force FHM: wrong magic at {base:#x}"));
    }
    let big = data[base + 5] != 0;
    let table_bytes: [u8; 2] = span(data, base + 6, 2)?
        .try_into()
        .map_err(|_| "Force FHM: short table offset")?;
    let relative_table = if big {
        u16::from_be_bytes(table_bytes)
    } else {
        u16::from_le_bytes(table_bytes)
    } as usize;
    if relative_table < 8 {
        return Err("Force FHM: table overlaps signature".into());
    }
    let table = base
        .checked_add(relative_table)
        .ok_or("Force FHM: table overflow")?;
    if table.checked_add(4).map_or(true, |end| end > limit) {
        return Err("Force FHM: table count outside parent".into());
    }
    let count = word(data, table, big)? as usize;
    *nodes = nodes
        .checked_add(count + 1)
        .ok_or("Force FHM: node budget overflow")?;
    if count > MAX_NODES || *nodes > MAX_NODES {
        return Err("Force FHM: node budget exceeded".into());
    }
    let table_end = table
        .checked_add(4 + count * 16)
        .ok_or("Force FHM: table size overflow")?;
    if table_end > limit {
        return Err("Force FHM: descriptor arrays outside parent".into());
    }
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        let mut row = [0; 4];
        for (column, value) in row.iter_mut().enumerate() {
            *value = word(data, table + 4 + 4 * (column * count + index), big)?;
        }
        rows.push(row);
    }
    let mut offsets: Vec<usize> = rows
        .iter()
        .filter(|row| row[0] != 0 && row[2] & NULL_FLAG == 0)
        .map(|row| row[0] as usize)
        .collect();
    offsets.sort_unstable();
    offsets.dedup();
    let mut members = Vec::with_capacity(count);
    let mut spans = Vec::new();
    let mut extent_end = table_end;
    for (index, [relative, size, flags, fourth]) in rows.into_iter().enumerate() {
        let mut member = ForceFhmMember {
            index,
            relative_offset: relative,
            size_slot: size,
            flags,
            fourth_word: fourth,
            payload_offset: None,
            payload_size: 0,
            folder: None,
        };
        if relative != 0 && flags & NULL_FLAG == 0 {
            let start = base
                .checked_add(relative as usize)
                .ok_or("Force FHM: member offset overflow")?;
            let declared_end = start
                .checked_add(size as usize)
                .ok_or("Force FHM: member size overflow")?;
            if start < table_end || declared_end > limit {
                return Err(format!("Force FHM: member {index} outside parent"));
            }
            let next_index = offsets.partition_point(|&offset| offset <= relative as usize);
            let next = offsets
                .get(next_index)
                .map(|&offset| base + offset)
                .unwrap_or(limit);
            let nested = start.checked_add(4).is_some_and(|end| end <= limit)
                && span(data, start, 4)? == b"FHM ";
            let end = if nested {
                let bound = if size == 0 {
                    next.min(limit)
                } else {
                    declared_end
                };
                let folder = parse_folder(data, start, bound, depth + 1, nodes)?;
                let end = if size == 0 {
                    folder.extent_end
                } else {
                    declared_end
                };
                member.folder = Some(folder);
                end
            } else {
                declared_end
            };
            if size != 0 || nested {
                member.payload_offset = Some(start);
                member.payload_size = end - start;
                spans.push((start, end));
                extent_end = extent_end.max(end);
            }
        }
        members.push(member);
    }
    spans.sort_unstable();
    for pair in spans.windows(2) {
        if pair[1].0 < pair[0].1 && pair[0] != pair[1] {
            return Err("Force FHM: partial sibling overlap".into());
        }
    }
    Ok(ForceFhmFolder {
        offset: base,
        extent_end,
        table_offset: relative_table,
        big_endian: big,
        members,
    })
}
