//! Force IBMB render semantics traced to the native packet and GXM consumers.
//!
//! This module describes source behavior. A fragment-program variant remains a
//! source selector until a target shader mapping proves equivalent behavior.

use serde::Serialize;

use super::force_effect::{ForceIbmb, ForceIbmbNode};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceIbmbPrimitive {
    Group,
    QuadTriangles,
    ModelTriangles,
    RibbonStrip,
    Modifier,
    Unsupported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceDepthFunction {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    Never,
    Always,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceCullMode {
    None,
    Clockwise,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceAlphaTest {
    pub enabled: bool,
    pub source_function: u32,
    /// Native shader selector; zero disables the shader alpha comparison.
    pub shader_function: u32,
    pub reference: f32,
    /// The native AlphaTestParam value, including strict-comparison adjustment.
    pub uniform: [f32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbRenderState {
    /// A precompiled source fragment-program variant, not a target blend enum.
    pub fragment_variant: u32,
    pub depth_function: ForceDepthFunction,
    pub depth_write: bool,
    pub cull_mode: ForceCullMode,
    pub alpha_test: ForceAlphaTest,
    /// Original file words: fragment variant, depth function, alpha function,
    /// and alpha-reference bits. Conditional packet defaults do not erase them.
    pub source_words: [u32; 4],
    /// Native packet order: alpha enable, depth write, clockwise culling.
    pub source_flags: [u8; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceRenderResourceRole {
    Model,
    PrimaryTexture,
    SecondaryTexture,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbRenderResource {
    pub node_field_offset: usize,
    pub role: ForceRenderResourceRole,
    /// The original source spelling, including a possible external-texture
    /// prefix. Resource conversion must not silently strip or resolve it.
    pub source_path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbRenderNode {
    pub node_index: usize,
    pub node_kind: u32,
    pub primitive: ForceIbmbPrimitive,
    pub enabled: Option<bool>,
    pub state: Option<ForceIbmbRenderState>,
    pub resources: Vec<ForceIbmbRenderResource>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbRenderDefinition {
    pub nodes: Vec<ForceIbmbRenderNode>,
}

struct RenderProfile {
    primitive: ForceIbmbPrimitive,
    enable: usize,
    words: [usize; 4],
    flags: [usize; 3],
    resources: &'static [(usize, ForceRenderResourceRole)],
}

fn profile(kind: u32) -> Option<RenderProfile> {
    use ForceRenderResourceRole::{Model, PrimaryTexture, SecondaryTexture};
    Some(match kind {
        2 => RenderProfile {
            primitive: ForceIbmbPrimitive::QuadTriangles,
            enable: 1432,
            words: [2156, 2168, 2164, 1588],
            flags: [1445, 1447, 1446],
            resources: &[(1408, PrimaryTexture), (1424, SecondaryTexture)],
        },
        6 => RenderProfile {
            primitive: ForceIbmbPrimitive::ModelTriangles,
            enable: 1224,
            words: [1892, 1904, 1900, 1380],
            flags: [1233, 1235, 1234],
            resources: &[
                (1184, Model),
                (1200, PrimaryTexture),
                (1216, SecondaryTexture),
            ],
        },
        7 => RenderProfile {
            primitive: ForceIbmbPrimitive::RibbonStrip,
            enable: 1208,
            words: [1884, 1896, 1892, 1360],
            flags: [1218, 1220, 1219],
            resources: &[(1184, PrimaryTexture), (1200, SecondaryTexture)],
        },
        _ => return None,
    })
}

/// Apply the exact source command-4 normalization and shader-uniform policy.
/// Selector fallbacks match the native switches, including alpha function 6.
pub fn decode_render_state(
    source_words: [u32; 4],
    source_flags: [u8; 3],
) -> Result<ForceIbmbRenderState, String> {
    let reference = f32::from_bits(source_words[3]);
    if !reference.is_finite() {
        return Err("IBMB alpha reference is not finite".to_string());
    }
    let depth_function = match source_words[1] {
        0 => ForceDepthFunction::Less,
        1 => ForceDepthFunction::LessEqual,
        2 => ForceDepthFunction::Greater,
        3 => ForceDepthFunction::GreaterEqual,
        4 => ForceDepthFunction::Equal,
        5 => ForceDepthFunction::NotEqual,
        6 => ForceDepthFunction::Never,
        _ => ForceDepthFunction::Always,
    };
    let shader_function = if source_flags[0] == 0 {
        0
    } else {
        match source_words[2] {
            0..=5 => source_words[2] + 1,
            7 | 8 => source_words[2],
            _ => 0,
        }
    };
    // The ARM consumer loads this exact f32 bit pattern, rather than a rounded
    // decompiler decimal or an f64 division evaluated by the host.
    let alpha_step = f32::from_bits(0x3B80_8081);
    let uniform_reference = match shader_function {
        1 => reference - alpha_step,
        3 => reference + alpha_step,
        _ => reference,
    };
    if !uniform_reference.is_finite() {
        return Err("IBMB alpha-reference adjustment is not finite".to_string());
    }
    Ok(ForceIbmbRenderState {
        fragment_variant: if source_words[0] <= 6 {
            source_words[0]
        } else {
            0
        },
        depth_function,
        depth_write: source_flags[1] != 0,
        cull_mode: if source_flags[2] == 0 {
            ForceCullMode::None
        } else {
            ForceCullMode::Clockwise
        },
        alpha_test: ForceAlphaTest {
            enabled: shader_function != 0,
            source_function: source_words[2],
            shader_function,
            reference,
            uniform: [
                uniform_reference,
                if shader_function == 5 { 1.0 } else { 0.0 },
                0.0,
                0.0,
            ],
        },
        source_words,
        source_flags,
    })
}

fn field<'a>(
    bytes: &'a [u8],
    node: &ForceIbmbNode,
    at: usize,
    length: usize,
) -> Result<&'a [u8], String> {
    let local_end = at.checked_add(length).ok_or("IBMB render field overflow")?;
    if local_end > node.record.length {
        return Err(format!(
            "IBMB node {} kind {} is short for render field +0x{at:X}",
            node.index, node.kind
        ));
    }
    let start = node
        .record
        .offset
        .checked_add(at)
        .ok_or("IBMB render offset overflow")?;
    let end = start
        .checked_add(length)
        .ok_or("IBMB render extent overflow")?;
    bytes
        .get(start..end)
        .ok_or_else(|| "IBMB render field exceeds file".to_string())
}

fn word(bytes: &[u8], node: &ForceIbmbNode, at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        field(bytes, node, at, 4)?.try_into().expect("checked word"),
    ))
}

fn resource(
    bytes: &[u8],
    definition: &ForceIbmb,
    node: &ForceIbmbNode,
    offset: usize,
    role: ForceRenderResourceRole,
) -> Result<ForceIbmbRenderResource, String> {
    let absolute = node
        .record
        .offset
        .checked_add(offset)
        .ok_or("IBMB render string-field overflow")?;
    let reference = node
        .references
        .iter()
        .find(|reference| reference.field_offset == absolute && reference.base_kind == "strings")
        .ok_or_else(|| {
            format!(
                "IBMB node {} lacks parsed render reference +0x{offset:X}",
                node.index
            )
        })?;
    let raw = u64::from_le_bytes(
        field(bytes, node, offset, 8)?
            .try_into()
            .expect("checked relative reference"),
    );
    if raw != reference.raw_offset {
        return Err("IBMB render reference disagrees with source bytes".to_string());
    }
    let target = if raw == u64::MAX {
        None
    } else {
        let relative = usize::try_from(raw).map_err(|_| "IBMB render reference exceeds host")?;
        Some(
            definition
                .string_region
                .offset
                .checked_add(relative)
                .ok_or("IBMB render string offset overflow")?,
        )
    };
    if target != reference.target_offset {
        return Err("IBMB render reference target disagrees with parsed tree".to_string());
    }
    let source_path = reference
        .target_offset
        .map(|target| {
            let text = node
                .referenced_strings
                .iter()
                .find(|text| text.span.offset == target)
                .ok_or("IBMB render reference lacks parsed string")?;
            let value = text
                .ascii
                .as_ref()
                .ok_or("IBMB render resource path is not ASCII")?;
            if value.len() > 4096 {
                return Err("IBMB render resource path exceeds limit".to_string());
            }
            let end = target
                .checked_add(value.len())
                .ok_or("IBMB render resource string overflow")?;
            let region_end = definition
                .string_region
                .offset
                .checked_add(definition.string_region.length)
                .ok_or("IBMB render string region overflow")?;
            if target < definition.string_region.offset
                || end >= region_end
                || bytes.get(target..end) != Some(value.as_bytes())
                || bytes.get(end) != Some(&0)
            {
                return Err("IBMB render resource string disagrees with source bytes".to_string());
            }
            Ok::<_, String>((!value.is_empty()).then(|| value.clone()))
        })
        .transpose()?
        .flatten();
    Ok(ForceIbmbRenderResource {
        node_field_offset: offset,
        role,
        source_path,
    })
}

/// Decode known native render profiles without dispatching on a unit identity.
/// Group and modifier nodes remain explicit; unsupported kinds are never dropped.
/// This does not claim to lower source fragment programs or modifiers to EFXBN.
pub fn parse_ibmb_render(
    bytes: &[u8],
    definition: &ForceIbmb,
) -> Result<ForceIbmbRenderDefinition, String> {
    if bytes.len() != definition.file_size || bytes.get(..4) != Some(b"IBMB".as_slice()) {
        return Err("IBMB render definition does not match source bytes".to_string());
    }
    if definition.nodes.len() > 4096 {
        return Err("IBMB render node count exceeds limit".to_string());
    }
    let mut nodes = Vec::with_capacity(definition.nodes.len());
    for node in &definition.nodes {
        if word(bytes, node, 0)? != node.kind
            || word(bytes, node, 4)? as usize != node.record.length
        {
            return Err("IBMB render node header disagrees with parsed tree".to_string());
        }
        let mut output = ForceIbmbRenderNode {
            node_index: node.index,
            node_kind: node.kind,
            primitive: match node.kind {
                0 => ForceIbmbPrimitive::Group,
                9 => ForceIbmbPrimitive::Modifier,
                _ => ForceIbmbPrimitive::Unsupported,
            },
            enabled: None,
            state: None,
            resources: Vec::new(),
        };
        if let Some(profile) = profile(node.kind) {
            output.primitive = profile.primitive;
            output.enabled = Some(field(bytes, node, profile.enable, 1)?[0] != 0);
            let words = profile.words.map(|offset| word(bytes, node, offset));
            let flags = profile
                .flags
                .map(|offset| field(bytes, node, offset, 1).map(|value| value[0]));
            let [a, b, c, d] = words;
            let [x, y, z] = flags;
            output.state = Some(decode_render_state([a?, b?, c?, d?], [x?, y?, z?])?);
            output.resources = profile
                .resources
                .iter()
                .map(|(offset, role)| resource(bytes, definition, node, *offset, *role))
                .collect::<Result<_, _>>()?;
        }
        nodes.push(output);
    }
    Ok(ForceIbmbRenderDefinition { nodes })
}
