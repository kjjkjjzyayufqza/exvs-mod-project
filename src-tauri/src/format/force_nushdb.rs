//! Dynamic Force shader-resource transport for kjjkjjzyayufqza's EXVS Mod Project.
//! This in-repository OB adapter retains the AgentContract and source identity.
//! Serialized resources do not establish native registration or rendering parity.

use super::force_dxbc::{parse_dxbc, DxbcStage};
use serde::Serialize;
use ssbh_lib::formats::shdr::{Shader, ShaderStage, Shdr};
use ssbh_lib::{SsbhArray, SsbhByteBuffer};
use std::{collections::BTreeSet, io::Cursor};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_PROGRAM_BYTES: usize = 8 * 1024 * 1024;
const MAX_PROGRAMS: usize = 1024;
const HEADER_BYTES: usize = 40;
const RECORD_BYTES: usize = 56;
const MAX_NAME_BYTES: usize = 64;

/// Native factory order, deliberately independent of the DXBC token order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum NativeShaderStage {
    Vertex,
    Hull,
    Domain,
    Geometry,
    Pixel,
    Compute,
}

impl NativeShaderStage {
    pub fn code(self) -> u32 {
        match self {
            Self::Vertex => 0,
            Self::Hull => 1,
            Self::Domain => 2,
            Self::Geometry => 3,
            Self::Pixel => 4,
            Self::Compute => 5,
        }
    }

    fn from_code(value: u32) -> Result<Self, String> {
        match value {
            0 => Ok(Self::Vertex),
            1 => Ok(Self::Hull),
            2 => Ok(Self::Domain),
            3 => Ok(Self::Geometry),
            4 => Ok(Self::Pixel),
            5 => Ok(Self::Compute),
            _ => Err(error("unknown native shader stage")),
        }
    }

    pub fn from_dxbc(value: DxbcStage) -> Self {
        match value {
            DxbcStage::Vertex => Self::Vertex,
            DxbcStage::Hull => Self::Hull,
            DxbcStage::Domain => Self::Domain,
            DxbcStage::Geometry => Self::Geometry,
            DxbcStage::Pixel => Self::Pixel,
            DxbcStage::Compute => Self::Compute,
        }
    }

    fn ssbh_stage(self) -> Result<ShaderStage, String> {
        match self {
            Self::Vertex => Ok(ShaderStage::Vertex),
            Self::Geometry => Ok(ShaderStage::Geometry),
            Self::Pixel => Ok(ShaderStage::Fragment),
            Self::Compute => Ok(ShaderStage::Compute),
            Self::Hull | Self::Domain => Err(error(
                "the pinned SSBH writer has no Hull/Domain variant; no stage cast is permitted",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum NativeShaderMode {
    Direct,
    Debug,
    Optimized,
}

impl NativeShaderMode {
    pub fn code(self) -> u32 {
        match self {
            Self::Direct => 0,
            Self::Debug => 1,
            Self::Optimized => 2,
        }
    }

    fn from_code(value: u32) -> Result<Self, String> {
        match value {
            0 => Ok(Self::Direct),
            1 => Ok(Self::Debug),
            2 => Ok(Self::Optimized),
            _ => Err(error("portable writer policy admits only mode0/1/2")),
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Direct => "",
            Self::Debug => ":Dbg",
            Self::Optimized => ":Opt",
        }
    }
}

/// ASCII and no-truncation are authored-resource policy, not native rejection
/// claims: the native helper accepts raw bytes and truncates at64 bytes.
pub fn effective_shader_name(name: &str, mode: NativeShaderMode) -> Result<String, String> {
    if name.is_empty()
        || name.len() + mode.suffix().len() > MAX_NAME_BYTES
        || !name.bytes().all(|value| (0x21..=0x7e).contains(&value))
    {
        return Err(error(
            "portable shader names require printable ASCII and fit64 bytes with mode suffix",
        ));
    }
    Ok(format!("{name}{}", mode.suffix()))
}

#[derive(Debug, Serialize)]
pub struct NushdbEntry<'a> {
    pub name: &'a str,
    pub effective_name: String,
    pub stage: NativeShaderStage,
    pub mode: NativeShaderMode,
    pub record_offset: usize,
    pub name_offset: usize,
    pub bytecode_offset: usize,
    pub bytecode_bytes: usize,
    /// Preserved rather than assigned an invented native meaning.
    pub reserved: [u8; 16],
    #[serde(skip)]
    pub bytecode: &'a [u8],
}

#[derive(Debug, Serialize)]
pub struct NushdbResource<'a> {
    pub entries: Vec<NushdbEntry<'a>>,
}

pub struct NushdbProgram<'a> {
    pub name: &'a str,
    pub stage: NativeShaderStage,
    pub mode: NativeShaderMode,
    pub bytecode: &'a [u8],
}

fn error(message: impl std::fmt::Display) -> String {
    format!("Force NUSHDB: {message}")
}

fn span(bytes: &[u8], at: usize, count: usize) -> Result<&[u8], String> {
    bytes
        .get(
            at..at
                .checked_add(count)
                .ok_or_else(|| error("range overflow"))?,
        )
        .ok_or_else(|| error("range exceeds resource"))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        span(bytes, at, 4)?.try_into().expect("checked word"),
    ))
}

fn u64_at(bytes: &[u8], at: usize) -> Result<u64, String> {
    Ok(u64::from_le_bytes(
        span(bytes, at, 8)?.try_into().expect("checked qword"),
    ))
}

fn relative(bytes: &[u8], field: usize) -> Result<usize, String> {
    let raw = u64_at(bytes, field)?;
    if raw == 0 || raw & 1 != 0 {
        return Err(error(
            "requires non-null serialized relative offsets; tagged process pointers are not disk data",
        ));
    }
    field
        .checked_add(usize::try_from(raw).map_err(|_| error("relative offset too large"))?)
        .filter(|&at| at < bytes.len())
        .ok_or_else(|| error("relative offset exceeds resource"))
}

fn data_range(
    bytes: &[u8],
    start: usize,
    count: usize,
    table_start: usize,
    table_end: usize,
) -> Result<&[u8], String> {
    let value = span(bytes, start, count)?;
    let end = start + count;
    if start < HEADER_BYTES || (start < table_end && end > table_start) {
        return Err(error("data overlaps header or record array"));
    }
    Ok(value)
}

/// Borrow and preflight the portable disk1.2 profile before any SSBH allocation.
/// Equal count/size/SM5 extent and bounded names are explicit policy. Native
/// 287BC0 ignores the array count and reads only the low32 size bits.
/// Padding is retained; no runtime pointers, factories or graphics calls execute.
pub fn parse_force_nushdb(bytes: &[u8]) -> Result<NushdbResource<'_>, String> {
    if bytes.len() > MAX_BYTES
        || span(bytes, 0, 4)? != b"HBSS"
        || u64_at(bytes, 4)? != 64
        || u32_at(bytes, 12)? != 0
        || span(bytes, 16, 4)? != b"RDHS"
        || span(bytes, 20, 4)? != [1, 0, 2, 0]
    {
        return Err(error(
            "requires bounded standard SSBH SHDR1.2 disk resource",
        ));
    }
    let count = usize::try_from(u64_at(bytes, 32)?).map_err(|_| error("count too large"))?;
    if count > MAX_PROGRAMS {
        return Err(error("program count exceeds1024"));
    }
    if count == 0 {
        if u64_at(bytes, 24)? != 0 {
            return Err(error("empty portable array requires null offset"));
        }
        return Ok(NushdbResource { entries: vec![] });
    }
    let table = relative(bytes, 24)?;
    if table < HEADER_BYTES || table & 7 != 0 {
        return Err(error(
            "record array overlaps header or is not8-byte aligned",
        ));
    }
    let table_bytes = count
        .checked_mul(RECORD_BYTES)
        .ok_or_else(|| error("record size overflow"))?;
    span(bytes, table, table_bytes)?;
    let table_end = table + table_bytes;
    let mut entries = Vec::with_capacity(count);
    let mut names = BTreeSet::new();
    let mut provider_keys = BTreeSet::new();
    let mut total_code = 0usize;
    for index in 0..count {
        let record = table + index * RECORD_BYTES;
        let name_offset = relative(bytes, record)?;
        let scan = span(bytes, name_offset, (bytes.len() - name_offset).min(65))?;
        let length = scan
            .iter()
            .position(|&value| value == 0)
            .ok_or_else(|| error("name is unterminated or exceeds64 bytes"))?;
        data_range(bytes, name_offset, length + 1, table, table_end)?;
        let name = std::str::from_utf8(&scan[..length])
            .map_err(|_| error("portable names require ASCII"))?;
        let stage = NativeShaderStage::from_code(u32_at(bytes, record + 8)?)?;
        let mode = NativeShaderMode::from_code(u32_at(bytes, record + 12)?)?;
        let effective_name = effective_shader_name(name, mode)?;
        if !provider_keys.insert(name) {
            return Err(error("duplicate unsuffixed provider key"));
        }
        if !names.insert(effective_name.clone()) {
            return Err(error("duplicate effective descriptor name"));
        }
        let bytecode_offset = relative(bytes, record + 16)?;
        let size = u64_at(bytes, record + 32)?;
        if size == 0 || size > MAX_PROGRAM_BYTES as u64 || size != u64_at(bytes, record + 24)? {
            return Err(error(
                "portable byte buffer count and bounded32-bit code size must agree",
            ));
        }
        let size = size as usize;
        total_code = total_code
            .checked_add(size)
            .filter(|&sum| sum <= MAX_BYTES)
            .ok_or_else(|| error("aggregate bytecode budget exceeded"))?;
        let bytecode = data_range(bytes, bytecode_offset, size, table, table_end)?;
        let reflected = parse_dxbc(bytecode)?;
        if NativeShaderStage::from_dxbc(reflected.stage) != stage {
            return Err(error("DXBC token stage differs from native resource stage"));
        }
        entries.push(NushdbEntry {
            name,
            effective_name,
            stage,
            mode,
            record_offset: record,
            name_offset,
            bytecode_offset,
            bytecode_bytes: size,
            reserved: span(bytes, record + 40, 16)?
                .try_into()
                .expect("checked reserved bytes"),
            bytecode,
        });
    }
    Ok(NushdbResource { entries })
}

/// Construct new disk1.2 resources using the pinned existing SSBH writer.
/// Caller-selected names/modes/stages remain explicit. This never registers a
/// program, changes a built-in name or installs stage-specific constant buffers.
pub fn build_force_nushdb(programs: &[NushdbProgram<'_>]) -> Result<Vec<u8>, String> {
    if programs.len() > MAX_PROGRAMS {
        return Err(error("program count exceeds1024"));
    }
    let mut names = BTreeSet::new();
    let mut provider_keys = BTreeSet::new();
    let mut budget = HEADER_BYTES + RECORD_BYTES * programs.len();
    for program in programs {
        let name = effective_shader_name(program.name, program.mode)?;
        if !provider_keys.insert(program.name) {
            return Err(error("duplicate unsuffixed provider key"));
        }
        if !names.insert(name) {
            return Err(error("duplicate effective descriptor name"));
        }
        program.stage.ssbh_stage()?;
        if program.bytecode.is_empty() || program.bytecode.len() > MAX_PROGRAM_BYTES {
            return Err(error("program bytecode exceeds1..8MiB policy"));
        }
        if NativeShaderStage::from_dxbc(parse_dxbc(program.bytecode)?.stage) != program.stage {
            return Err(error(
                "DXBC token stage differs from requested native stage",
            ));
        }
        budget = budget
            .checked_add(program.name.len() + 1 + 3 + 15)
            .and_then(|value| value.checked_add(program.bytecode.len()))
            .filter(|&value| value <= MAX_BYTES)
            .ok_or_else(|| error("serialized resource budget exceeds16MiB"))?;
    }
    let shaders = programs
        .iter()
        .map(|program| {
            Ok(Shader {
                name: program.name.into(),
                shader_stage: program.stage.ssbh_stage()?,
                unk3: program.mode.code(),
                shader_binary: SsbhByteBuffer::from_vec(program.bytecode.to_vec()),
                binary_size: program.bytecode.len() as u64,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut output = Cursor::new(Vec::with_capacity(budget));
    Shdr::V12 {
        shaders: SsbhArray::from_vec(shaders),
    }
    .write(&mut output)
    .map_err(error)?;
    let output = output.into_inner();
    if output.len() > MAX_BYTES {
        return Err(error("SSBH writer exceeded preflight budget"));
    }
    parse_force_nushdb(&output)?;
    Ok(output)
}
