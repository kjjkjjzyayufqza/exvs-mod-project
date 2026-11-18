//! Bounded SM5.0 DXBC reflection for EXVS Mod Project's source-byte backend.
//!
//! kjjkjjzyayufqza's in-repository OB-or-earlier work retains the AgentContract;
//! consult AGENTS.md, ACCEPTABLE_USE.md and the source-notice rules before reuse.
//! This reader neither executes shaders nor establishes asset provenance. The
//! token framing follows Microsoft's D3D12TokenizedProgramFormat.hpp (SM5 rules).

use serde::Serialize;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_CHUNKS: usize = 64;
const MAX_RESOURCES: usize = 64;
const MAX_BUFFERS: usize = 64;
const MAX_VARIABLES: usize = 1024;
const MAX_NAME: usize = 128;
const MAX_SIGNATURE_PARAMETERS: usize = 128;
// Official Microsoft D3D10_SB_OPCODE_TYPE enum, inherited by SM5 token streams.
const CUSTOM_DATA: u32 = 53;
const DECLARE_THREAD_GROUP: u32 = 155;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DxbcStage {
    Pixel,
    Vertex,
    Geometry,
    Hull,
    Domain,
    Compute,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcResourceBinding {
    pub name: String,
    pub input_type: u32,
    pub return_type: u32,
    pub dimension: u32,
    /// Raw RDEF field: includes structured-resource stride values and sentinels.
    pub samples: u32,
    pub bind_point: u32,
    pub bind_count: u32,
    pub flags: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcVariable {
    pub name: String,
    pub offset: u32,
    pub size: u32,
    pub flags: u32,
    /// Chunk-relative type record; recursive HLSL type reflection is not inferred.
    pub type_offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcConstantBuffer {
    pub name: String,
    pub size: u32,
    pub flags: u32,
    pub buffer_type: u32,
    pub variables: Vec<DxbcVariable>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcChunk {
    pub fourcc: [u8; 4],
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcReflection {
    pub stage: DxbcStage,
    pub major: u8,
    pub minor: u8,
    pub thread_group: Option<[u32; 3]>,
    pub resources: Vec<DxbcResourceBinding>,
    pub constant_buffers: Vec<DxbcConstantBuffer>,
    pub chunks: Vec<DxbcChunk>,
    pub token_count: u32,
    /// Framed standard instructions/custom-data blocks, not executed operations.
    pub instruction_count: u32,
    pub creator: String,
    pub reflection_flags: u32,
}

/// One legacy ISGN/OSGN record. Enum values are preserved from the chunk;
/// semantic spelling does not silently replace its serialized system value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcSignatureParameter {
    pub semantic: String,
    pub semantic_index: u32,
    pub system_value: u32,
    /// D3D_REGISTER_COMPONENT_TYPE: 1=uint32, 2=sint32, 3=float32.
    pub component_type: u32,
    pub register: u32,
    pub mask: u8,
    /// Inputs: components always read. Outputs: components never written.
    /// The latter is not a mask of components consumed by the next stage.
    pub read_write_mask: u8,
    /// Legacy records have no stream field and represent stream zero only.
    pub stream: u32,
}

/// Separate from DxbcReflection so its existing serialized contract is stable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DxbcSignatures {
    pub stage: DxbcStage,
    pub input: Vec<DxbcSignatureParameter>,
    pub output: Vec<DxbcSignatureParameter>,
}

fn error(message: impl std::fmt::Display) -> String {
    format!("Force DXBC reflection: {message}")
}

fn span(bytes: &[u8], at: usize, length: usize) -> Result<&[u8], String> {
    bytes
        .get(
            at..at
                .checked_add(length)
                .ok_or_else(|| error("span overflow"))?,
        )
        .ok_or_else(|| error("span exceeds supplied bytes"))
}

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    let bytes = span(bytes, at, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn table_span(
    bytes: &[u8],
    offset: u32,
    count: usize,
    stride: usize,
) -> Result<(usize, usize), String> {
    let start = offset as usize;
    let length = count
        .checked_mul(stride)
        .ok_or_else(|| error("table multiplication overflow"))?;
    span(bytes, start, length)?;
    Ok((start, start + length))
}

fn claim_range(ranges: &mut Vec<(usize, usize)>, start: usize, end: usize) -> Result<(), String> {
    if start == end {
        return Ok(());
    }
    if ranges.iter().any(|&(a, b)| start < b && a < end) {
        return Err(error("overlapping metadata/chunk ranges"));
    }
    ranges.push((start, end));
    Ok(())
}

fn name(bytes: &[u8], offset: u32, metadata: &[(usize, usize)]) -> Result<String, String> {
    let at = offset as usize;
    let available = bytes
        .len()
        .checked_sub(at)
        .ok_or_else(|| error("name offset exceeds chunk"))?;
    let scan = span(bytes, at, available.min(MAX_NAME + 1))?;
    let length = scan
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| error("name is unterminated or exceeds128 bytes"))?;
    if length > MAX_NAME || !scan[..length].is_ascii() {
        return Err(error("name exceeds ASCII profile"));
    }
    let end = at + length + 1;
    if metadata.iter().any(|&(a, b)| at < b && a < end) {
        return Err(error("name overlaps a metadata table"));
    }
    String::from_utf8(scan[..length].to_vec()).map_err(|_| error("invalid name encoding"))
}

fn program(bytes: &[u8]) -> Result<(DxbcStage, u8, u8, Option<[u32; 3]>, u32, u32), String> {
    if bytes.len() < 8 || bytes.len() & 3 != 0 {
        return Err(error("token program is truncated/unaligned"));
    }
    let version = word(bytes, 0)?;
    let major = ((version >> 4) & 15) as u8;
    let minor = (version & 15) as u8;
    if major != 5 || minor != 0 || version & 0x0000_ff00 != 0 {
        return Err(error("only SM5.0 token programs are supported"));
    }
    let stage = match version >> 16 {
        0 => DxbcStage::Pixel,
        1 => DxbcStage::Vertex,
        2 => DxbcStage::Geometry,
        3 => DxbcStage::Hull,
        4 => DxbcStage::Domain,
        5 => DxbcStage::Compute,
        _ => return Err(error("unknown/non-SM5 program stage")),
    };
    let count = word(bytes, 4)?;
    if count as usize != bytes.len() / 4 {
        return Err(error("token count differs from program chunk size"));
    }
    let mut position = 2usize;
    let mut instructions = 0u32;
    let mut group = None;
    while position < count as usize {
        let token = word(bytes, position * 4)?;
        let opcode = token & 0x7ff;
        let length = if opcode == CUSTOM_DATA {
            word(bytes, (position + 1) * 4)? as usize
        } else {
            ((token >> 24) & 127) as usize
        };
        if length < if opcode == CUSTOM_DATA { 2 } else { 1 } {
            return Err(error("zero/truncated instruction length"));
        }
        let end = position
            .checked_add(length)
            .filter(|&end| end <= count as usize)
            .ok_or_else(|| error("instruction exceeds token program"))?;
        if opcode != CUSTOM_DATA {
            let mut extended = token & 0x8000_0000 != 0;
            let mut cursor = position + 1;
            while extended {
                if cursor >= end {
                    return Err(error("unterminated extended opcode chain"));
                }
                extended = word(bytes, cursor * 4)? & 0x8000_0000 != 0;
                cursor += 1;
            }
        }
        if opcode == DECLARE_THREAD_GROUP {
            if stage != DxbcStage::Compute
                || group.is_some()
                || length != 4
                || token & 0x80ff_f800 != 0
            {
                return Err(error("invalid/duplicate thread-group declaration"));
            }
            let dims = [
                word(bytes, (position + 1) * 4)?,
                word(bytes, (position + 2) * 4)?,
                word(bytes, (position + 3) * 4)?,
            ];
            if dims.iter().any(|&v| v == 0)
                || dims[0] > 1024
                || dims[1] > 1024
                || dims[2] > 64
                || u64::from(dims[0]) * u64::from(dims[1]) * u64::from(dims[2]) > 1024
            {
                return Err(error("thread-group dimensions exceed cs_5_0 bounds"));
            }
            group = Some(dims);
        }
        position = end;
        instructions += 1;
    }
    if stage == DxbcStage::Compute && group.is_none() {
        return Err(error("compute program lacks thread-group declaration"));
    }
    Ok((stage, major, minor, group, count, instructions))
}

fn rdef(
    bytes: &[u8],
    stage: DxbcStage,
) -> Result<
    (
        Vec<DxbcResourceBinding>,
        Vec<DxbcConstantBuffer>,
        String,
        u32,
    ),
    String,
> {
    span(bytes, 0, 60)?;
    let buffers = word(bytes, 0)? as usize;
    let resources = word(bytes, 8)? as usize;
    if buffers > MAX_BUFFERS || resources > MAX_RESOURCES {
        return Err(error("RDEF resource/buffer counts exceed64"));
    }
    let target = word(bytes, 16)?;
    let expected_type = match stage {
        DxbcStage::Pixel => 0xffff,
        DxbcStage::Vertex => 0xfffe,
        DxbcStage::Geometry => 0x4753,
        DxbcStage::Hull => 0x4853,
        DxbcStage::Domain => 0x4453,
        DxbcStage::Compute => 0x4353,
    };
    if target != ((expected_type << 16) | 0x0500) {
        return Err(error("RDEF profile disagrees with SM5.0 program"));
    }
    if &bytes[28..32] != b"RD11"
        || word(bytes, 32)? != 60
        || word(bytes, 36)? != 24
        || word(bytes, 40)? != 32
        || word(bytes, 44)? != 40
        || word(bytes, 48)? != 36
        || word(bytes, 52)? != 12
    {
        return Err(error("unsupported SM5 RDEF descriptor strides"));
    }
    let cb = table_span(bytes, word(bytes, 4)?, buffers, 24)?;
    let rb = table_span(bytes, word(bytes, 12)?, resources, 32)?;
    let mut metadata = vec![(0, 60)];
    claim_range(&mut metadata, cb.0, cb.1)?;
    claim_range(&mut metadata, rb.0, rb.1)?;
    let mut total_variables = 0usize;
    let mut variable_tables = Vec::with_capacity(buffers);
    for index in 0..buffers {
        let at = cb.0 + index * 24;
        let count = word(bytes, at + 4)? as usize;
        total_variables = total_variables
            .checked_add(count)
            .filter(|&v| v <= MAX_VARIABLES)
            .ok_or_else(|| error("aggregate RDEF variables exceed1024"))?;
        let range = table_span(bytes, word(bytes, at + 8)?, count, 40)?;
        claim_range(&mut metadata, range.0, range.1)?;
        variable_tables.push((count, range.0));
    }
    let mut resource_rows = Vec::with_capacity(resources);
    for index in 0..resources {
        let at = rb.0 + index * 32;
        let bind_point = word(bytes, at + 20)?;
        let bind_count = word(bytes, at + 24)?;
        if bind_count == 0 || bind_point.checked_add(bind_count).is_none() {
            return Err(error("zero/unbounded/wrapping resource binding range"));
        }
        resource_rows.push(DxbcResourceBinding {
            name: name(bytes, word(bytes, at)?, &metadata)?,
            input_type: word(bytes, at + 4)?,
            return_type: word(bytes, at + 8)?,
            dimension: word(bytes, at + 12)?,
            samples: word(bytes, at + 16)?,
            bind_point,
            bind_count,
            flags: word(bytes, at + 28)?,
        });
    }
    let mut buffer_rows = Vec::with_capacity(buffers);
    for (index, &(count, variables_at)) in variable_tables.iter().enumerate() {
        let at = cb.0 + index * 24;
        let size = word(bytes, at + 12)?;
        let mut variables = Vec::with_capacity(count);
        for variable in 0..count {
            let field = variables_at + variable * 40;
            let offset = word(bytes, field + 4)?;
            let variable_size = word(bytes, field + 8)?;
            if offset
                .checked_add(variable_size)
                .is_none_or(|end| end > size)
            {
                return Err(error("variable extent exceeds its reflected buffer"));
            }
            let type_offset = word(bytes, field + 16)?;
            span(bytes, type_offset as usize, 36)?;
            let default = word(bytes, field + 20)?;
            if default != 0 {
                span(bytes, default as usize, variable_size as usize)?;
            }
            variables.push(DxbcVariable {
                name: name(bytes, word(bytes, field)?, &metadata)?,
                offset,
                size: variable_size,
                flags: word(bytes, field + 12)?,
                type_offset,
            });
        }
        buffer_rows.push(DxbcConstantBuffer {
            name: name(bytes, word(bytes, at)?, &metadata)?,
            size,
            flags: word(bytes, at + 16)?,
            buffer_type: word(bytes, at + 20)?,
            variables,
        });
    }
    Ok((
        resource_rows,
        buffer_rows,
        name(bytes, word(bytes, 24)?, &metadata)?,
        word(bytes, 20)?,
    ))
}

/// Reflect the deliberately bounded SM5.0+RDEF profile. DXIL, stripped reflection,
/// other shader models and ambiguous/overlapping framing return explicit errors.
/// Shader checksums/provenance and opcode execution are separate responsibilities.
pub fn parse_dxbc(bytes: &[u8]) -> Result<DxbcReflection, String> {
    if bytes.len() > MAX_BYTES || bytes.get(..4) != Some(b"DXBC") {
        return Err(error("requires DXBC no larger than8 MiB"));
    }
    span(bytes, 0, 32)?;
    if word(bytes, 20)? != 1 || word(bytes, 24)? as usize != bytes.len() {
        return Err(error("container version/size mismatch"));
    }
    let count = word(bytes, 28)? as usize;
    if count == 0 || count > MAX_CHUNKS {
        return Err(error("chunk count outside1..64"));
    }
    let header_end = 32 + count * 4;
    span(bytes, 0, header_end)?;
    let mut ranges = vec![(0, header_end)];
    let mut chunks = Vec::with_capacity(count);
    let mut reflection = None;
    let mut code = None;
    for index in 0..count {
        let offset = word(bytes, 32 + index * 4)? as usize;
        if offset & 3 != 0 {
            return Err(error("unaligned chunk offset"));
        }
        let size = word(
            bytes,
            offset
                .checked_add(4)
                .ok_or_else(|| error("chunk offset overflow"))?,
        )? as usize;
        let payload_at = offset
            .checked_add(8)
            .ok_or_else(|| error("chunk header overflow"))?;
        let payload = span(bytes, payload_at, size)?;
        claim_range(&mut ranges, offset, payload_at + size)?;
        let fourcc: [u8; 4] = span(bytes, offset, 4)?
            .try_into()
            .map_err(|_| error("chunk FourCC width"))?;
        match &fourcc {
            b"RDEF" => {
                if reflection.replace(payload).is_some() {
                    return Err(error("duplicate RDEF chunk"));
                }
            }
            b"SHDR" | b"SHEX" => {
                if code.replace(payload).is_some() {
                    return Err(error("duplicate token-program chunk"));
                }
            }
            b"DXIL" => return Err(error("DXIL is outside the SM5 profile")),
            _ => {}
        }
        chunks.push(DxbcChunk {
            fourcc,
            offset: offset as u32,
            size: size as u32,
        });
    }
    let (stage, major, minor, thread_group, token_count, instruction_count) =
        program(code.ok_or_else(|| error("token-program chunk missing"))?)?;
    let (resources, constant_buffers, creator, reflection_flags) = rdef(
        reflection.ok_or_else(|| error("RDEF chunk missing"))?,
        stage,
    )?;
    Ok(DxbcReflection {
        stage,
        major,
        minor,
        thread_group,
        resources,
        constant_buffers,
        chunks,
        token_count,
        instruction_count,
        creator,
        reflection_flags,
    })
}

fn signature(
    bytes: &[u8],
    stage: DxbcStage,
    output: bool,
) -> Result<Vec<DxbcSignatureParameter>, String> {
    span(bytes, 0, 8)?;
    let count = word(bytes, 0)? as usize;
    if count > MAX_SIGNATURE_PARAMETERS || word(bytes, 4)? != 8 {
        return Err(error(
            "unsupported signature count/header; legacy records require offset8",
        ));
    }
    let (_, table_end) = table_span(bytes, 8, count, 24)?;
    let mut rows: Vec<DxbcSignatureParameter> = Vec::with_capacity(count);
    for index in 0..count {
        let at = 8 + index * 24;
        let semantic = name(bytes, word(bytes, at)?, &[(0, table_end)])?;
        if semantic.is_empty()
            || !semantic.as_bytes()[0].is_ascii_alphabetic() && semantic.as_bytes()[0] != b'_'
            || !semantic
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Err(error("signature semantic is not an ASCII identifier"));
        }
        let semantic_index = word(bytes, at + 4)?;
        let system_value = word(bytes, at + 8)?;
        if !matches!(system_value, 0..=16 | 64..=68) {
            return Err(error(
                "system-value enum is outside the supported SM5 signature profile",
            ));
        }
        let component_type = word(bytes, at + 12)?;
        if !matches!(component_type, 1..=3) {
            return Err(error(
                "signature component type is not uint32/sint32/float32",
            ));
        }
        let register = word(bytes, at + 16)?;
        if register >= 32
            && !(register == u32::MAX
                && output
                && stage == DxbcStage::Pixel
                && matches!(system_value, 65..=68))
        {
            return Err(error(
                "signature register is outside the supported SM5 register range",
            ));
        }
        let mask = bytes[at + 20];
        let read_write_mask = bytes[at + 21];
        if mask == 0 || mask & !15 != 0 || read_write_mask & !15 != 0 {
            return Err(error("signature component mask is outside xyzw"));
        }
        if !output && read_write_mask & !mask != 0 {
            return Err(error(
                "signature input reads components outside its declared mask",
            ));
        }
        if bytes[at + 22..at + 24] != [0, 0] {
            return Err(error("legacy signature padding is not zero"));
        }
        for prior in &rows {
            if prior.semantic_index == semantic_index
                && prior.semantic.eq_ignore_ascii_case(&semantic)
            {
                return Err(error("duplicate signature semantic/index on stream zero"));
            }
            if register != u32::MAX && prior.register == register && prior.mask & mask != 0 {
                return Err(error("signature parameters overlap register components"));
            }
        }
        rows.push(DxbcSignatureParameter {
            semantic,
            semantic_index,
            system_value,
            component_type,
            register,
            mask,
            read_write_mask,
            stream: 0,
        });
    }
    Ok(rows)
}

/// Parse bounded legacy ISGN/OSGN records after the existing SM5+RDEF framing
/// checks. Extended/stream/min-precision formats return an explicit error.
/// Graphics stages require both chunks, including explicitly empty signatures;
/// compute shaders may omit them. Patch-constant signatures are not reflected.
/// These declarations do not validate IA formats or execute stage linkage.
pub fn parse_dxbc_signatures(bytes: &[u8]) -> Result<DxbcSignatures, String> {
    let reflected = parse_dxbc(bytes)?;
    let mut input = None;
    let mut output = None;
    for chunk in reflected.chunks {
        let target = match &chunk.fourcc {
            b"ISGN" => &mut input,
            b"OSGN" => &mut output,
            b"ISG1" | b"ISG5" | b"OSG1" | b"OSG5" | b"PSG1" => {
                return Err(error("extended/stream signature formats are unsupported"));
            }
            _ => continue,
        };
        if target.is_some() {
            return Err(error("duplicate input/output signature chunk"));
        }
        let payload = span(bytes, chunk.offset as usize + 8, chunk.size as usize)?;
        *target = Some(signature(
            payload,
            reflected.stage,
            chunk.fourcc == *b"OSGN",
        )?);
    }
    if reflected.stage != DxbcStage::Compute && (input.is_none() || output.is_none()) {
        return Err(error("graphics input/output signature chunk missing"));
    }
    Ok(DxbcSignatures {
        stage: reflected.stage,
        input: input.unwrap_or_default(),
        output: output.unwrap_or_default(),
    })
}
