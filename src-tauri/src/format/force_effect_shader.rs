//! Force native shader catalogs and programmable RGB blend evidence.
//!
//! The catalog is read from the supplied Force ELF and an explicit build layout.
//! No unit identity, shader filename list, game bytes, or material policy is baked
//! into this reader. A matching RGB blend tail alone is not shader equivalence.

use serde::Serialize;

use crate::ale_port::efx::{Block, Curve, Slot, TYPE_MODEL};

#[derive(Clone, Copy, Debug)]
pub struct ForceShaderCatalogLayout {
    pub key_count: usize,
    pub vertex_key_table: u32,
    pub fragment_key_table: u32,
    pub vertex_name_table: u32,
    pub vertex_count: usize,
    pub fragment_name_table: u32,
    pub fragment_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceShaderPair {
    pub vertex_id: u32,
    pub fragment_id: u32,
    pub vertex_basename: String,
    pub fragment_basename: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceShaderCatalog {
    pub vertex_names: Vec<String>,
    pub fragment_names: Vec<String>,
    pub key_pairs: Vec<[u32; 2]>,
}

impl ForceShaderCatalog {
    pub fn resolve(&self, key: usize) -> Result<ForceShaderPair, String> {
        let pair = self.key_pairs.get(key).ok_or("Force shader key exceeds catalog")?;
        Ok(ForceShaderPair {
            vertex_id: pair[0],
            fragment_id: pair[1],
            vertex_basename: self.vertex_names.get(pair[0] as usize)
                .ok_or("Force shader vertex ID exceeds catalog")?.clone(),
            fragment_basename: self.fragment_names.get(pair[1] as usize)
                .ok_or("Force shader fragment ID exceeds catalog")?.clone(),
        })
    }
}

fn span(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    offset.checked_add(length).and_then(|end| bytes.get(offset..end))
        .ok_or_else(|| "Force shader range exceeds input".to_string())
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(span(bytes, offset, 2)?.try_into().expect("checked halfword")))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(span(bytes, offset, 4)?.try_into().expect("checked word")))
}

struct ElfLoad {
    address: u32,
    file_offset: usize,
    file_size: usize,
}

fn elf_loads(bytes: &[u8]) -> Result<Vec<ElfLoad>, String> {
    if bytes.get(..4) != Some(b"\x7fELF".as_slice()) {
        return Err("Force shader catalog requires a reconstructed ELF".into());
    }
    let module = super::force_native::inspect(bytes)?;
    let mut loads = Vec::new();
    for program in module.programs {
        if program.kind != 1 { continue; }
        loads.push(ElfLoad { address: program.preferred_address,
            file_offset: program.file_offset as usize, file_size: program.file_bytes as usize });
    }
    Ok(loads)
}

fn at_address<'a>(bytes: &'a [u8], loads: &[ElfLoad], address: u32, length: usize)
    -> Result<&'a [u8], String>
{
    let mut result = None;
    for load in loads {
        if address < load.address { continue; }
        let relative = (address - load.address) as usize;
        if relative.checked_add(length).is_some_and(|end| end <= load.file_size) {
            if result.is_some() { return Err("Force shader ELF address has overlapping loads".into()); }
            result = Some(span(bytes, load.file_offset + relative, length)?);
        }
    }
    result.ok_or_else(|| "Force shader address is not file-backed".to_string())
}

/// Read the caller-selected native build's tables; IDs are never inferred from
/// file sorting or from a unit/effect name.
pub fn parse_force_shader_catalog(bytes: &[u8], layout: ForceShaderCatalogLayout)
    -> Result<ForceShaderCatalog, String>
{
    for count in [layout.key_count, layout.vertex_count, layout.fragment_count] {
        if count == 0 || count > 65_536 { return Err("Force shader catalog count exceeds limit".into()); }
    }
    let loads = elf_loads(bytes)?;
    let names = |address, count| -> Result<Vec<String>, String> {
        let table = at_address(bytes, &loads, address, count * 4)?;
        (0..count).map(|index| {
            let pointer = u32_at(table, index * 4)?;
            let mut name = Vec::new();
            for index in 0..128u32 {
                let byte = at_address(bytes, &loads, pointer.checked_add(index)
                    .ok_or("Force shader name address overflow")?, 1)?[0];
                if byte == 0 {
                    if name.is_empty() { return Err("Force shader basename is empty".into()); }
                    return String::from_utf8(name).map_err(|_| "Force shader basename is not ASCII".into());
                }
                if !byte.is_ascii_alphanumeric() && byte != b'_' {
                    return Err("Force shader basename contains unsupported characters".into());
                }
                name.push(byte);
            }
            Err("Force shader basename has no bounded terminator".into())
        }).collect()
    };
    let vertex_names = names(layout.vertex_name_table, layout.vertex_count)?;
    let fragment_names = names(layout.fragment_name_table, layout.fragment_count)?;
    let vertices = at_address(bytes, &loads, layout.vertex_key_table, layout.key_count * 4)?;
    let fragments = at_address(bytes, &loads, layout.fragment_key_table, layout.key_count * 4)?;
    let mut key_pairs = Vec::with_capacity(layout.key_count);
    for index in 0..layout.key_count {
        let pair = [u32_at(vertices, index * 4)?, u32_at(fragments, index * 4)?];
        if pair[0] as usize >= vertex_names.len() || pair[1] as usize >= fragment_names.len() {
            return Err("Force shader key contains an out-of-range program ID".into());
        }
        key_pairs.push(pair);
    }
    Ok(ForceShaderCatalog { vertex_names, fragment_names, key_pairs })
}

/// Exact model-key consumer 8133867C. `has_primary_texture` is the resolved
/// presence of either BR3M material lane zero or the node's primary override;
/// its caller must validate the actual referenced strings before calling.
pub fn force_model_shader_key(record: &[u8], has_primary_texture: bool) -> Result<usize, String> {
    if u32_at(record, 0)? != 6 || u32_at(record, 4)? as usize != record.len() {
        return Err("Force model shader key requires one complete kind-6 record".into());
    }
    span(record, 0, 1936)?;
    let alpha = if record[1233] != 0 { u32_at(record, 1900)? } else { 7 };
    let mut key = 1536 + match alpha { 0 | 1 => 1, 2 | 3 => 2, 4 | 5 => 3, _ => 0 };
    for (offset, weight) in [(1240, 4), (1239, 8), (1236, 32)] {
        if record[offset] != 0 { key += weight; }
    }
    let threshold = f32::from_bits(u32_at(record, 1384)?);
    if !threshold.is_finite() { return Err("Force model shader threshold is not finite".into()); }
    if threshold != 0.0 { key += 16; }
    if u32_at(record, 1932)? == 1 { key += 64; }
    if u32_at(record, 1928)? == 1 { key += 128; }
    if has_primary_texture {
        key += match u32_at(record, 1908)? {
            0 => 256, 1 => 1024, 2 => 512, 3 => 768,
            4 => 1280, 5 => 1536, 6 => 1792, _ => 0,
        };
    }
    Ok(key)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceRgbBlend {
    /// S*As + D*(1-As).
    SourceAlpha,
    /// S*As + D.
    SourceAlphaAdd,
    /// D*(1-As).
    DestinationFade,
    /// S + D.
    Add,
    /// D*(1-S).
    InverseSourceMultiply,
    /// S*(1-D) + D*(1-S).
    Exclusion,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceBlendTail {
    pub instruction_index: usize,
    pub raw_instruction: u64,
    pub rgb: ForceRgbBlend,
    pub preserves_destination_register_alpha: bool,
    pub destination_bank: u8,
    pub destination_number: u8,
    /// Program selector: 0 uses packed framebuffer output; 1 stages it through
    /// PA registers before packing the final result to the other output format.
    pub output_lane: u8,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFragmentProgram {
    pub index: usize,
    pub offset: usize,
    pub padded_size: usize,
    pub declared_size: usize,
    pub flags: u32,
    pub primary_instruction_count: usize,
    pub primary_offset: usize,
    pub blend_tail: Option<ForceBlendTail>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFragmentPack {
    pub programs: Vec<ForceFragmentProgram>,
}

fn bits(word: u64, shift: u32, count: u32) -> u64 { (word >> shift) & ((1 << count) - 1) }

fn blend_tail(word: u64, index: usize) -> Option<ForceBlendTail> {
    // SOP2M hardware encoding. Restrict recognition to the observed unconditional
    // RGB-add forms and the exact source/destination register routes.
    if word & 0xF800_0000_0000_0000 != 0x9000_0000_0000_0000
        || bits(word, 57, 2) != 0 || bits(word, 52, 2) != 0
        || bits(word, 48, 4) != 0 || bits(word, 43, 4) != 14
        || bits(word, 41, 2) != 0 || bits(word, 47, 1) != 1
    { return None; }
    let routing = (bits(word, 32, 2), bits(word, 30, 2), bits(word, 28, 2),
        bits(word, 21, 7), bits(word, 7, 7), bits(word, 0, 7));
    let output_lane = match routing {
        (1, 2, 1, 0, 0, 0) => 0,
        (2, 2, 2, 64, 66, 64) => 1,
        (2, 2, 2, 66, 64, 66) => 1,
        (0, 2, 0, 64, 64, 64) => 1,
        _ => return None,
    };
    let rgb = match (bits(word, 56, 1), bits(word, 38, 3), bits(word, 35, 3)) {
        (0, 3, 3) => ForceRgbBlend::SourceAlpha,
        (0, 3, 0) => ForceRgbBlend::SourceAlphaAdd,
        (0, 0, 3) => ForceRgbBlend::DestinationFade,
        (1, 0, 0) => ForceRgbBlend::Add,
        (0, 0, 2) => ForceRgbBlend::InverseSourceMultiply,
        (1, 6, 2) => ForceRgbBlend::Exclusion,
        _ => return None,
    };
    Some(ForceBlendTail { instruction_index: index, raw_instruction: word, rgb,
        preserves_destination_register_alpha: true, destination_bank: routing.0 as u8,
        destination_number: routing.3 as u8, output_lane })
}

fn final_output_pack(word: u64, tail: &ForceBlendTail) -> bool {
    // VPCK C10 -> F16, encoded PA0.xyzw -> OUTPUT0.xyzw. The preceding
    // SOP2M uses the PA64 route; exact hardware alias/precision is not inferred.
    word & 0xF800_0000_0000_0000 == 0x4000_0000_0000_0000
        && bits(word, 56, 3) == 0 && bits(word, 51, 1) == 0
        && bits(word, 49, 1) == 0 && bits(word, 48, 1) == 1
        && bits(word, 44, 4) == 0 && bits(word, 41, 3) == 7
        && bits(word, 38, 3) == 5 && bits(word, 34, 4) == 15
        && bits(word, 32, 2) == 1 && bits(word, 30, 2) == u64::from(tail.destination_bank)
        && bits(word, 28, 2) == 2 && bits(word, 21, 7) == 0
        && bits(word, 19, 2) == 3 && bits(word, 18, 1) == 1
        && bits(word, 16, 2) == 1 && bits(word, 14, 2) == 2
        && bits(word, 8, 6) == u64::from((tail.destination_number - 64) >> 1)
        && bits(word, 7, 1) == u64::from((tail.destination_number - 64) & 1)
        && bits(word, 1, 6) == 0 && bits(word, 0, 1) == 0
}

/// Read the source `.pp` container and recognize only proven programmable blend
/// kernels. `None` is unknown (including variant-zero's overwrite program), not
/// a request to assume opaque blending. Prefix texture/color arithmetic remains
/// a separate equivalence obligation.
pub fn parse_force_fragment_pack(bytes: &[u8]) -> Result<ForceFragmentPack, String> {
    let count = usize::from(u16_at(bytes, 0)?);
    if count == 0 || count > 256 { return Err("Force PP program count exceeds limit".into()); }
    let mut offset = (2 + count * 2 + 15) & !15;
    span(bytes, 0, offset)?;
    let mut programs = Vec::with_capacity(count);
    for index in 0..count {
        let padded_size = usize::from(u16_at(bytes, 2 + index * 2)?);
        if padded_size < 156 || padded_size % 16 != 0 {
            return Err("Force PP program extent is not a padded GXP header".into());
        }
        let program = span(bytes, offset, padded_size)?;
        if program.get(..4) != Some(b"GXP\0".as_slice()) { return Err("Force PP program lacks GXP magic".into()); }
        let declared_size = u32_at(program, 8)? as usize;
        if declared_size < 156 || declared_size > padded_size {
            return Err("Force PP GXP declared extent exceeds its container member".into());
        }
        let flags = u32_at(program, 20)?;
        if flags & 1 == 0 { return Err("Force PP member is not a fragment program".into()); }
        let instruction_count = u32_at(program, 60)? as usize;
        if instruction_count == 0 || instruction_count > 65_536 {
            return Err("Force GXP primary instruction count exceeds limit".into());
        }
        let primary_offset = 64usize.checked_add(u32_at(program, 64)? as usize)
            .ok_or("Force GXP primary offset overflow")?;
        let instructions = span(&program[..declared_size], primary_offset,
            instruction_count.checked_mul(8).ok_or("Force GXP instruction extent overflow")?)?;
        let mut found = None;
        let mut sop_count = 0;
        for (instruction_index, raw) in instructions.chunks_exact(8).enumerate() {
            let word = u64::from_le_bytes(raw.try_into().expect("instruction width"));
            if word & 0xF800_0000_0000_0000 == 0x9000_0000_0000_0000 {
                sop_count += 1;
                found = blend_tail(word, instruction_index);
            }
        }
        if sop_count != 1 { found = None; }
        if let Some(tail) = &found {
            let last = instruction_count - 1;
            let reaches_output = match tail.output_lane {
                0 => tail.instruction_index == last,
                1 => tail.instruction_index + 1 == last && final_output_pack(u64::from_le_bytes(
                    instructions[last * 8..last * 8 + 8].try_into().expect("last instruction")), tail),
                _ => false,
            };
            if !reaches_output { found = None; }
        }
        programs.push(ForceFragmentProgram { index, offset, padded_size, declared_size, flags,
            primary_instruction_count: instruction_count, primary_offset, blend_tail: found });
        offset = offset.checked_add(padded_size).ok_or("Force PP extent overflow")?;
    }
    if offset != bytes.len() { return Err("Force PP has unclaimed trailing bytes".into()); }
    Ok(ForceFragmentPack { programs })
}

impl ForceFragmentPack {
    /// Native loader pairs two output formats and two MSAA groups. Selection is
    /// valid only for the observed 28-program layout; other layouts stay explicit.
    pub fn select(&self, variant: u32, output_lane: u8, multisample: bool)
        -> Result<&ForceFragmentProgram, String>
    {
        if self.programs.len() != 28 || variant > 6 || output_lane > 1 {
            return Err("Force fragment selection layout/selector is unsupported".into());
        }
        self.programs.get(usize::from(multisample) * 14 + variant as usize * 2 + usize::from(output_lane))
            .ok_or_else(|| "Force fragment selection exceeds pack".into())
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObBlendCandidate {
    pub blend_state: u32,
    pub requirements: Vec<String>,
}

/// These are RGB-equivalent candidates, not a material-conversion approval.
/// Source output alpha, packed arithmetic, and all prefix shader operations must
/// be accounted for by the target binding before the candidate can be accepted.
pub fn force_ob_rgb_blend_candidate(blend: ForceRgbBlend) -> Option<ForceObBlendCandidate> {
    let blend_state = match blend {
        ForceRgbBlend::SourceAlpha => 1,
        ForceRgbBlend::SourceAlphaAdd => 2,
        _ => return None,
    };
    Some(ForceObBlendCandidate { blend_state, requirements: vec![
        "Target shader must reproduce the source pre-blend S and As expressions".into(),
        "Target alpha factors must preserve the source destination alpha, or its irrelevance must be proved".into(),
        "Source C10 packing/SOP2M precision and target framebuffer precision must be reconciled".into(),
        "Source ColorScale and target effect color scaling must be matched explicitly".into(),
    ] })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceObShaderGeometry {
    Model,
    Face,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceObShaderStage {
    Vertex,
    Pixel,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceObShaderFeature {
    AddMix,
    ColorEx,
    Light,
    MultiUv,
    Soft,
    HighLight,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObShaderSelection {
    pub geometry: ForceObShaderGeometry,
    /// Native append order. HighLight always also selects Light.
    pub features: Vec<ForceObShaderFeature>,
    /// Native channels other than zero/four leave the family name unsuffixed.
    /// Such a result must not be treated as a resolved vertex/pixel program.
    pub stage: Option<ForceObShaderStage>,
    pub program_name: String,
}

/// Reproduce the OB native shader-name consumer at 140188E30. These inputs are
/// already normalized runtime render-kind, draw flags and caller channel state;
/// serialized EFXBN fields or Force IBMB flags are not interchangeable with them.
/// The six suffix spellings come from their native static initializer, rather
/// than the uninitialized BSS image. Selecting a name does not prove shader
/// availability, low-alpha discard equivalence or complete material fidelity.
pub fn select_force_ob_shader(
    render_kind: u32,
    normalized_draw_flags: u32,
    channel_state: u32,
) -> ForceObShaderSelection {
    let geometry = if render_kind == 3 {
        ForceObShaderGeometry::Model
    } else {
        ForceObShaderGeometry::Face
    };
    let mut program_name = match geometry {
        ForceObShaderGeometry::Model => "efxDrawModel",
        ForceObShaderGeometry::Face => "efxDrawFace",
    }.to_owned();
    let mut features = Vec::with_capacity(6);
    for (mask, feature, suffix) in [
        (0x40, ForceObShaderFeature::AddMix, "AddMix"),
        (0x280, ForceObShaderFeature::ColorEx, "ColorEx"),
        (0x20804, ForceObShaderFeature::Light, "Light"),
        (0x1000, ForceObShaderFeature::MultiUv, "MultiUV"),
        (0x10001, ForceObShaderFeature::Soft, "Soft"),
        (0x20000, ForceObShaderFeature::HighLight, "HLight"),
    ] {
        if normalized_draw_flags & mask != 0 {
            features.push(feature);
            program_name.push_str(suffix);
        }
    }
    let stage = match channel_state {
        0 => {
            program_name.push_str("VS");
            Some(ForceObShaderStage::Vertex)
        }
        4 => {
            program_name.push_str("PS");
            Some(ForceObShaderStage::Pixel)
        }
        _ => None,
    };
    ForceObShaderSelection { geometry, features, stage, program_name }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceObKineticFamily {
    Null,
    Billboard,
    Model,
    Strip,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObKineticSelection {
    pub target_pool_type: u32,
    pub raw_field_effect_flags: u32,
    pub family: ForceObKineticFamily,
    pub field_effect_enabled: bool,
    pub program_name: &'static str,
}

/// Select the target kinetic program from the supplied OB pool type and the
/// first raw FieldEffectConstantBuffer word. Native 194CE0 excludes only bit16
/// when publishing manager+10768; 199990 enables one of the two jobs created by
/// 1992E0, whose 199AF0 name consumer uses target pool types zero through four.
/// Force node kinds and serialized flags are not target pool types/CB13 flags.
/// Unknown pools retain the native fallback name in an explicit rejection.
/// A selected name does not prove resource availability or complete fidelity.
pub fn select_force_ob_kinetic_program(
    target_pool_type: u32,
    raw_field_effect_flags: u32,
) -> Result<ForceObKineticSelection, String> {
    let family = match target_pool_type {
        0 | 1 => ForceObKineticFamily::Null,
        2 => ForceObKineticFamily::Billboard,
        3 => ForceObKineticFamily::Model,
        4 => ForceObKineticFamily::Strip,
        _ => return Err(format!(
            "OB kinetic target pool type {target_pool_type} selects native fallback efxKineticParticle3rd; no typed pool contract is proved"
        )),
    };
    let field_effect_enabled = raw_field_effect_flags & 0xFFFE_FFFF != 0;
    let program_name = match (family, field_effect_enabled) {
        (ForceObKineticFamily::Null, false) => "efxKineticParticleNull3rd",
        (ForceObKineticFamily::Null, true) => "efxKineticParticleNullFieldEffect3rd",
        (ForceObKineticFamily::Billboard, false) => "efxKineticParticleBillboard3rd",
        (ForceObKineticFamily::Billboard, true) => "efxKineticParticleBillboardFieldEffect3rd",
        (ForceObKineticFamily::Model, false) => "efxKineticParticleModel3rd",
        (ForceObKineticFamily::Model, true) => "efxKineticParticleModelFieldEffect3rd",
        (ForceObKineticFamily::Strip, false) => "efxKineticParticleStrip3rd",
        (ForceObKineticFamily::Strip, true) => "efxKineticParticleStripFieldEffect3rd",
    };
    Ok(ForceObKineticSelection {
        target_pool_type,
        raw_field_effect_flags,
        family,
        field_effect_enabled,
        program_name,
    })
}

/// Native BR3M material+4 unpacking at 8133D97C. Multiplication by the exact
/// source f32 reciprocal is intentional: host division is not bit-identical.
pub fn force_material_rgba(raw: u32) -> [f32; 4] {
    raw.to_le_bytes().map(|value| f32::from(value) * f32::from_bits(0x3B80_8081))
}

fn finite_float(bytes: &[u8], offset: usize) -> Result<f32, String> {
    let value = f32::from_bits(u32_at(bytes, offset)?);
    if !value.is_finite() { return Err("Force model shader input is not finite".into()); }
    Ok(value)
}

fn uniform_matrix(bytes: &[u8], offset: usize) -> Result<[f32; 16], String> {
    let mut result = [0.0; 16];
    for row in 0..4 {
        for column in 0..4 {
            // Exact in-place transpose 813396D2, applied by the draw consumer.
            result[row * 4 + column] = finite_float(bytes, offset + (column * 4 + row) * 4)?;
        }
    }
    Ok(result)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceModelShaderInputs {
    pub world_matrix: [f32; 16],
    pub texture_matrices: [[f32; 16]; 2],
    pub material_rgba: [f32; 4],
    pub particle_tint: [f32; 4],
    pub diffuse_color: [f32; 4],
    pub fragment_color_scale: [f32; 4],
    pub auxiliary_word: u32,
}

/// Decode one native 212-byte model draw packet and its standard 160-byte
/// fragment-parameter buffer. Descriptor initializers 8106DEC2/8106E75E and
/// consumer 81110258 establish the named uniform destinations. This is source
/// packet interpretation, not permission to ignore the selected shader family.
pub fn decode_force_model_shader_inputs(
    packet: &[u8],
    material_color_raw: u32,
    fragment_parameters: &[u8],
) -> Result<ForceModelShaderInputs, String> {
    if packet.len() != 212 || fragment_parameters.len() != 160 {
        return Err("Force model shader inputs require native 212/160-byte profiles".into());
    }
    let material_rgba = force_material_rgba(material_color_raw);
    let mut particle_tint = [0.0; 4];
    let mut diffuse_color = [0.0; 4];
    let mut fragment_color_scale = [0.0; 4];
    for component in 0..4 {
        let tint = finite_float(packet, 192 + component * 4)?;
        if !(0.0..=1.0).contains(&tint) {
            return Err("Force model packet tint is outside normalized byte range".into());
        }
        particle_tint[component] = tint;
        diffuse_color[component] = material_rgba[component] * tint;
        fragment_color_scale[component] = finite_float(fragment_parameters, 64 + component * 4)?;
    }
    Ok(ForceModelShaderInputs {
        world_matrix: uniform_matrix(packet, 0)?,
        texture_matrices: [uniform_matrix(packet, 64)?, uniform_matrix(packet, 128)?],
        material_rgba, particle_tint, diffuse_color, fragment_color_scale,
        auxiliary_word: u32_at(packet, 208)?,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceMaterialRequirement {
    SourceVertexFamilyBinding,
    SourceFragmentFamilyBinding,
    TargetShaderFamilyBinding,
    SourceParticleTintBytePacking,
    SourcePackedShaderArithmetic,
    TargetAlphaDiscardDomain,
    DestinationAlphaPolicy,
    TextureColorSpace,
    SamplerAndUvTransforms,
    SceneColorModulation,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceModelColorLowering {
    pub source_material_rgba: [f32; 4],
    pub source_fragment_color_scale: [f32; 4],
    pub target_pixel_rgb_gain: f32,
    pub effective_target_extra_flags: u32,
    pub target_curve_multipliers: [f32; 4],
    /// Only the linear color product is mapped; these obligations still prevent
    /// treating the result as a complete material conversion.
    pub residual_requirements: Vec<ForceMaterialRequirement>,
}

fn scaled_color_curve(curve: &Curve, scale: f32) -> Result<Curve, String> {
    let sample = |value: f32| -> Result<f32, String> {
        let result = value * scale;
        if !value.is_finite() || !result.is_finite() {
            return Err("Force target color curve multiplication is not finite".into());
        }
        Ok(result)
    };
    Ok(match curve {
        Curve::Const(value) => Curve::Const(sample(*value)?),
        Curve::Keys(keys) => {
            if keys.len() < 2 || keys.len() > 16
                || keys.iter().any(|(time, _)| !time.is_finite() || !(0.0..=100.0).contains(time))
                || keys.windows(2).any(|pair| pair[0].0 >= pair[1].0)
            { return Err("Force target color curve has an unsupported key layout".into()); }
            Curve::Keys(keys.iter().map(|(time, value)| Ok((*time, sample(*value)?)))
                .collect::<Result<_, String>>()?)
        }
    })
}

/// Lower the proved unlit single-base-texture color *product* into the existing
/// OB model writer's four color curves. The incoming curves represent the source
/// particle tint; the immutable BR3M material and source ColorScale multiply them
/// once. This deliberately does not square model alpha as the MB adapter does.
///
/// The caller must bind this operation to the proved source program family.
/// Target authored extraFlags is preserved. The caller supplies its effective
/// value after loader/ancestor propagation; its 0x2000 bit selects a pixel RGB
/// gain of one instead of one half. Residual source packing, alpha discard and scene
/// policies remain explicit; this function never approves a complete material.
/// All checks precede mutation, so a rejected mapping leaves the block intact.
pub fn lower_force_unlit_model_color_product(
    block: &mut Block,
    material_color_raw: u32,
    fragment_color_scale: [f32; 4],
    effective_target_extra_flags: u32,
) -> Result<ForceModelColorLowering, String> {
    let data = &block.data;
    if data.effect_type != TYPE_MODEL || data.lighting_flags != 0
        || data.normal_map_hash != 0 || data.enable_soft_particle != 0
        || data.special_shader_type != 0 || data.pass2_blend_type != 0
        || data.color_texture_parameter_index[1] != -1
        || data.uv_texture_parameter_index != [-1; 2]
        || data.action_flags & (0x0100_0000 | 0x0200_0000) != 0
    { return Err("Force linear model color product requires the unlit one-texture OB shader path".into()); }
    if fragment_color_scale.iter().any(|value| !value.is_finite() || *value < 0.0) {
        return Err("Force source ColorScale is not a finite nonnegative factor".into());
    }
    if data.extra_flags & 0x2000 != 0 && effective_target_extra_flags & 0x2000 == 0 {
        return Err("Force target brightness context contradicts the authored full-brightness flag".into());
    }
    let material = force_material_rgba(material_color_raw);
    let gain = if effective_target_extra_flags & 0x2000 != 0 { 1.0 } else { 0.5 };
    let multipliers = std::array::from_fn(|component| {
        material[component] * fragment_color_scale[component]
            / if component == 3 { 1.0 } else { gain }
    });
    if multipliers.iter().any(|value| !value.is_finite()) {
        return Err("Force material-to-target color multiplier overflows".into());
    }
    let slots = [Slot::ColorR, Slot::ColorG, Slot::ColorB, Slot::ColorA];
    let curves = slots.iter().enumerate().map(|(component, slot)|
        scaled_color_curve(block.curve(*slot), multipliers[component]))
        .collect::<Result<Vec<_>, _>>()?;
    for (slot, curve) in slots.into_iter().zip(curves) { block.set(slot, curve); }
    Ok(ForceModelColorLowering {
        source_material_rgba: material,
        source_fragment_color_scale: fragment_color_scale,
        target_pixel_rgb_gain: gain,
        effective_target_extra_flags,
        target_curve_multipliers: multipliers,
        residual_requirements: vec![
            ForceMaterialRequirement::SourceVertexFamilyBinding,
            ForceMaterialRequirement::SourceFragmentFamilyBinding,
            ForceMaterialRequirement::TargetShaderFamilyBinding,
            ForceMaterialRequirement::SourceParticleTintBytePacking,
            ForceMaterialRequirement::SourcePackedShaderArithmetic,
            ForceMaterialRequirement::TargetAlphaDiscardDomain,
            ForceMaterialRequirement::DestinationAlphaPolicy,
            ForceMaterialRequirement::TextureColorSpace,
            ForceMaterialRequirement::SamplerAndUvTransforms,
            ForceMaterialRequirement::SceneColorModulation,
        ],
    })
}
