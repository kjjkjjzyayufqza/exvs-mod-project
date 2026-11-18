//! Profile-driven Force IBMB/curve/resource lowering through the existing OB
//! EFXBN writer. Profiles describe native-backed fields, never a unit identity.
//! Unsupported node/field/clock mappings fail before any target is returned.

use super::effect_binary::{parse_efxbn_bytes, EfxbnModelControlSummary};
use super::force_effect::{parse_ibmb, ForceIbmb, ForceIbmbNode};
use super::force_effect_curve::{
    evaluate_force_curve_with_randomization, force_curve_activation, force_curve_randomization,
    force_curve_update_binding, force_flipbook_uv_transform, parse_ibmb_curves, ForceCurve,
    ForceCurveData, ForceCurveEvaluationContext, ForceCurveRandomization, ForceFlipbook,
};
use super::force_effect_render::{
    parse_ibmb_render, ForceCullMode, ForceDepthFunction, ForceIbmbPrimitive, ForceIbmbRenderNode,
};
use super::force_effect_resources::{
    br3m_to_ssbh_bytes, gxt_to_nutexb_bytes, resolve_typed_resource_closure, resource_target_stem,
    ForceBr3mMapping, ForceEffectResource, ForceEffectResourceKind, ForceTextureColorSpace,
};
use crate::ale_port::efx::{self, Block, Curve, EfxFile, Slot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_BLOCKS: usize = 4096;
const MAX_OUTPUT_BYTES: usize = 256 * 1024 * 1024;
const MAX_ERROR_SAMPLES: usize = 4097;
const MAX_TOTAL_ERROR_SAMPLES: usize = 2_000_000;
// Same native key-time degeneracy threshold as force_effect_curve's original
// scalar/vector consumers. Short intervals snap their interpolation input to0.
const FORCE_INTERPOLATION_TIME_EPSILON: f32 = f32::from_bits(0x3586_37BD);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForceScalarSource {
    Constant { value: f64 },
    NodeF32 { offset: usize },
    NodeU8 { offset: usize },
    NodeU32 { offset: usize },
    NodeI32 { offset: usize },
    RootF32 { index: usize },
    RootU32 { index: usize },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceTargetField {
    LifeTime,
    LifeTimeRandom,
    Interval,
    IntervalRandom,
    NumEmit,
    NumEmitRandom,
    DelayEmit,
    ActionFlags,
    SpawnFormType,
    SpawnX,
    SpawnY,
    SpawnZ,
    SizeX,
    SizeY,
    SizeZ,
    SizeRandomX,
    SizeRandomY,
    SizeRandomZ,
    PositionX,
    PositionY,
    PositionZ,
    RotationX,
    RotationY,
    RotationZ,
    RotationRandomX,
    RotationRandomY,
    RotationRandomZ,
    RotationSpeedX,
    RotationSpeedY,
    RotationSpeedZ,
    BlendState,
    CullingType,
    ZWrite,
    ZTest,
    SoftParticle,
    SoftParticleRange,
    CameraFadeRange,
    DeleteSettings,
    FadeTime,
    ExtraFlags,
    CenterPivotX,
    CenterPivotY,
    EnableDataFlag,
    DrawRepositoryIndex,
    DrawAmountIndex,
    SpecialShaderType,
    Pass2BlendType,
    LightingFlags,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFieldBinding {
    pub target: ForceTargetField,
    pub source: ForceScalarSource,
    pub scale: f64,
    pub bias: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceCurveSlot {
    SpawnForm0,
    SpawnForm1,
    SpawnForm2,
    SpawnForm3,
    SpreadX,
    SpreadY,
    SpeedX,
    SpeedY,
    SpeedZ,
    ScaleX,
    ScaleY,
    ScaleZ,
    ColorR,
    ColorG,
    ColorB,
    ColorA,
    Gravity,
    Direction,
}

impl ForceCurveSlot {
    fn target(self) -> Slot {
        match self {
            Self::SpawnForm0 => Slot::SpawnForm0,
            Self::SpawnForm1 => Slot::SpawnForm1,
            Self::SpawnForm2 => Slot::SpawnForm2,
            Self::SpawnForm3 => Slot::SpawnForm3,
            Self::SpreadX => Slot::SpreadX,
            Self::SpreadY => Slot::SpreadY,
            Self::SpeedX => Slot::SpeedX,
            Self::SpeedY => Slot::SpeedY,
            Self::SpeedZ => Slot::SpeedZ,
            Self::ScaleX => Slot::ScaleX,
            Self::ScaleY => Slot::ScaleY,
            Self::ScaleZ => Slot::ScaleZ,
            Self::ColorR => Slot::ColorR,
            Self::ColorG => Slot::ColorG,
            Self::ColorB => Slot::ColorB,
            Self::ColorA => Slot::ColorA,
            Self::Gravity => Slot::Gravity,
            Self::Direction => Slot::Direction,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForceCurveClock {
    Constant {
        time: f32,
    },
    /// Caller proves how one target particle life maps to raw consumer input.
    LifeRange {
        start: f32,
        end: f32,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveBakePolicy {
    /// Together with zero RMS tolerance, require a structural piecewise-domain
    /// representation proof and zero measured validation error. Sampling alone
    /// is not a proof or a global bound on approximation error.
    pub maximum_absolute_error: f32,
    pub maximum_rms_error: f32,
    pub validation_samples: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveBinding {
    pub descriptor_offset: usize,
    pub component: usize,
    pub target: ForceCurveSlot,
    /// No default: a descriptor's clock must be established explicitly.
    pub clock: Option<ForceCurveClock>,
    /// Required only when the native callback's processing is not already known.
    pub postprocess: Option<ForceCurvePostprocess>,
    pub value_scale: f32,
    pub value_bias: f32,
    pub policy: ForceCurveBakePolicy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceCurvePostprocess {
    None,
    ClampZeroOne,
    ClampNonnegative,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceConstantCurveBinding {
    pub target: ForceCurveSlot,
    pub source: ForceScalarSource,
    pub scale: f64,
    pub bias: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceStaticUvBinding {
    pub descriptor_offset: usize,
    /// 0 is the primary texture parameter; 1 is the secondary parameter.
    pub texture_pass: usize,
    /// The target's base corners, in normalized source UV coordinates. Their
    /// order and use by the selected target primitive require profile evidence.
    pub normalized_base_corners: [[f32; 2]; 4],
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEmitterExpansionRule {
    /// Source nodes that own both a scheduler and a drawable particle need
    /// separate target emitter/particle blocks. This is a schema rule, not a
    /// unit-specific extra particle or a guessed emission default.
    pub native_evidence: String,
    pub fields: Vec<ForceFieldBinding>,
    pub constant_curves: Vec<ForceConstantCurveBinding>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceTargetKind {
    Emitter,
    Billboard,
    Model,
    Strip,
    Null,
}

impl ForceTargetKind {
    fn value(self) -> u32 {
        match self {
            Self::Emitter => efx::TYPE_EMITTER,
            Self::Billboard => efx::TYPE_BILLBOARD,
            Self::Model => efx::TYPE_MODEL,
            Self::Strip => efx::TYPE_STRIP,
            Self::Null => efx::TYPE_NULL,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNodeLoweringRule {
    pub source_kind: u32,
    /// None is an explicitly proved structural node, not an ignored particle.
    pub target_kind: Option<ForceTargetKind>,
    /// Disabled source draw nodes need an explicit non-drawing target policy.
    pub disabled_target_kind: Option<ForceTargetKind>,
    pub native_evidence: String,
    pub fields: Vec<ForceFieldBinding>,
    pub constant_curves: Vec<ForceConstantCurveBinding>,
    pub curves: Vec<ForceCurveBinding>,
    #[serde(default)]
    pub static_uv_bindings: Vec<ForceStaticUvBinding>,
    #[serde(default)]
    pub emitter_expansion: Option<ForceEmitterExpansionRule>,
    /// Offsets of the actual string-reference fields in this node record.
    pub texture_reference_field: Option<usize>,
    pub model_reference_field: Option<usize>,
    pub secondary_texture_reference_field: Option<usize>,
    /// Native semantics still absent for this profile. Any entry is a hard error.
    pub unsupported_features: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFragmentVariantRule {
    pub source_variant: u32,
    pub target_blend_state: u32,
    pub target_special_shader_type: u32,
    pub target_pass2_blend_type: u32,
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceDepthRule {
    pub source_function: u32,
    pub target_z_test_enable: u32,
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceRootMetadataRule {
    pub parameter_index: usize,
    /// Required proof that this parameter needs no target runtime operation.
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNodeLoweringOverride {
    pub source_node_index: usize,
    pub rule: ForceNodeLoweringRule,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnProfile {
    pub name: String,
    pub node_rules: Vec<ForceNodeLoweringRule>,
    /// Native-generated per-node branches override a schema's kind template.
    #[serde(default)]
    pub node_overrides: Vec<ForceNodeLoweringOverride>,
    /// Parameters not read by fields must have a deliberate metadata disposition.
    pub root_metadata: Vec<ForceRootMetadataRule>,
    pub resource_prefix: String,
    pub texture_color_space: ForceTextureColorSpace,
    pub model_mapping: ForceBr3mMapping,
    pub fragment_variants: Vec<ForceFragmentVariantRule>,
    pub depth_functions: Vec<ForceDepthRule>,
    pub clockwise_cull_target: Option<u32>,
    pub cull_native_evidence: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnIssue {
    pub node_index: Option<usize>,
    pub node_kind: Option<u32>,
    pub field_offset: Option<usize>,
    pub feature: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnFailure {
    pub issues: Vec<ForceEfxbnIssue>,
}

impl std::fmt::Display for ForceEfxbnFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Force EFXBN conversion rejected: {}",
            self.issues
                .iter()
                .map(|issue| {
                    format!(
                        "node {:?}, kind {:?}, field {:?}: {}",
                        issue.node_index, issue.node_kind, issue.field_offset, issue.feature
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        )
    }
}
impl std::error::Error for ForceEfxbnFailure {}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveBakeReport {
    pub node_index: usize,
    pub descriptor_offset: usize,
    pub component: usize,
    pub source_clock: String,
    pub native_clock: String,
    pub postprocess: ForceCurvePostprocess,
    /// Conservative proof for the declared mathematical piecewise channel and
    /// clock. Native FP arithmetic, packed GPU precision and final rendering
    /// parity are separate domains; this flag does not assert those.
    pub exact_representation_proven: bool,
    pub maximum_absolute_error: f32,
    pub rms_error: f32,
    pub validation_samples: usize,
    pub target_samples: usize,
    pub randomization: ForceCurveRandomization,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceStaticUvReport {
    pub node_index: usize,
    pub descriptor_offset: usize,
    pub texture_pass: usize,
    pub source_offset: [f32; 2],
    pub source_scale: [f32; 2],
    pub source_mirror_modes: [u32; 2],
    pub target_pixel_corners: [[f32; 2]; 4],
    pub native_evidence: String,
}

/// Source-to-serialized-block lineage only. These ordinals are not native
/// runtime record indices, drawer slots, handles or shader installation keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnNodeLineage {
    pub source_node_index: usize,
    /// First generated block for this node, including an expanded emitter.
    pub entry_block: Option<usize>,
    /// Block that carries this node's lowering and anchors its descendants.
    /// This may be Null or Emitter and does not imply a drawable native record.
    pub payload_block: Option<usize>,
}

/// Explicit generated scheduler-to-payload edge for one source node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnEmitterLink {
    pub source_node_index: usize,
    pub emitter_block: usize,
    pub payload_block: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceEfxbnConversion {
    pub effect_name: String,
    pub profile: String,
    pub efxbn: Vec<u8>,
    pub resource_files: Vec<ForceEfxbnFile>,
    pub source_nodes: usize,
    pub target_blocks: usize,
    /// One row per parsed source node; omitted structural nodes retain None.
    pub node_lineage: Vec<ForceEfxbnNodeLineage>,
    pub emitter_links: Vec<ForceEfxbnEmitterLink>,
    pub curve_reports: Vec<ForceCurveBakeReport>,
    pub static_uv_reports: Vec<ForceStaticUvReport>,
    pub inactive_source_curves: Vec<(usize, usize)>,
    pub unreferenced_source_paths: Vec<String>,
    pub target_reopened: bool,
    /// Explicit changes made by the optional ordinary-VS2 compatibility path.
    /// An empty list does not independently establish source/runtime parity.
    pub compatibility_adaptations: Vec<ForceEfxbnIssue>,
    pub runtime_parity_proven: bool,
}

/// Lower a proven static native UV rectangle into the target parameter's pixel
/// corners. Corner order is explicit; this function never invents a target model
/// affine-UV binding or resolves native RNG to a fixed arbitrary choice.
pub fn bake_force_static_uv(
    track: &ForceFlipbook,
    binding: &ForceStaticUvBinding,
    width: u32,
    height: u32,
) -> Result<ForceStaticUvReport, String> {
    if binding.descriptor_offset != track.descriptor_offset
        || binding.texture_pass > 1
        || binding.native_evidence.trim().is_empty()
        || width == 0
        || height == 0
    {
        return Err("invalid static UV binding or texture dimensions".into());
    }
    if track.frames.len() != 1 {
        return Err("animated/missing flipbook frames need a target timing/atlas mapping".into());
    }
    if track.random_frame || track.initial_random_window != 0 {
        return Err("flipbook RNG consumption needs an equivalent runtime policy".into());
    }
    if track.mirror_modes.iter().any(|mode| *mode > 1) {
        return Err("random flipbook mirroring needs a per-instance target mapping".into());
    }
    let transform = force_flipbook_uv_transform(
        track,
        0,
        [track.mirror_modes[0] == 1, track.mirror_modes[1] == 1],
    )?;
    let mut corners = [[0.0; 2]; 4];
    for (target, source) in corners.iter_mut().zip(&binding.normalized_base_corners) {
        for axis in 0..2 {
            if !source[axis].is_finite() {
                return Err("non-finite target UV base corner".into());
            }
            target[axis] = (transform.offset[axis] + source[axis] * transform.scale[axis])
                * if axis == 0 {
                    width as f32
                } else {
                    height as f32
                };
            if !target[axis].is_finite() {
                return Err("target UV corner overflow".into());
            }
        }
    }
    Ok(ForceStaticUvReport {
        node_index: track.node_index,
        descriptor_offset: track.descriptor_offset,
        texture_pass: binding.texture_pass,
        source_offset: transform.offset,
        source_scale: transform.scale,
        source_mirror_modes: track.mirror_modes,
        target_pixel_corners: corners,
        native_evidence: format!("{};{}", track.native_evidence, binding.native_evidence),
    })
}

/// Evaluate the actual Force curve, then measure the 16-sample linear target
/// representation against it. Random-per-instance source curves need a runtime
/// adapter; freezing one arbitrary source address is not a generic conversion.
pub fn bake_force_curve(
    curve: &ForceCurve,
    binding: &ForceCurveBinding,
) -> Result<(Curve, ForceCurveBakeReport), String> {
    bake_force_curve_with_randomization(
        curve,
        binding,
        ForceCurveRandomization::IndependentSymmetric,
    )
}

/// Explicit source-consumer variant. Source compilation must select this from
/// native node flags, rather than using the compatibility function's default.
pub fn bake_force_curve_with_randomization(
    curve: &ForceCurve,
    binding: &ForceCurveBinding,
    randomization: ForceCurveRandomization,
) -> Result<(Curve, ForceCurveBakeReport), String> {
    if binding.component >= 3
        || (matches!(curve.data, ForceCurveData::Scalar { .. }) && binding.component != 0)
        || curve.random_amplitude.iter().any(|value| *value != 0.0)
    {
        return Err("unsupported curve component or per-instance random amplitude".into());
    }
    let clock = binding.clock.ok_or("source curve clock is unmapped")?;
    let native_postprocess = match curve.postprocess.as_str() {
        "clampZeroOne" => Some(ForceCurvePostprocess::ClampZeroOne),
        "clampNonnegative" => Some(ForceCurvePostprocess::ClampNonnegative),
        "none" => Some(ForceCurvePostprocess::None),
        _ => None,
    };
    if native_postprocess.is_some()
        && binding.postprocess.is_some()
        && native_postprocess != binding.postprocess
    {
        return Err("profile postprocess contradicts the native callback".into());
    }
    let postprocess = native_postprocess
        .or(binding.postprocess)
        .ok_or("source callback postprocessing is unmapped")?;
    let (start, end) = match clock {
        ForceCurveClock::Constant { time } => (time, time),
        ForceCurveClock::LifeRange { start, end } => (start, end),
    };
    let policy = binding.policy;
    if curve.native_clock == "constantZero" && (start != 0.0 || end != 0.0) {
        return Err("source constant-zero clock cannot become a particle-life curve".into());
    }
    if !start.is_finite()
        || !end.is_finite()
        || end < start
        || !binding.value_scale.is_finite()
        || !binding.value_bias.is_finite()
        || !(17..=MAX_ERROR_SAMPLES).contains(&policy.validation_samples)
        || !policy.maximum_absolute_error.is_finite()
        || policy.maximum_absolute_error < 0.0
        || !policy.maximum_rms_error.is_finite()
        || policy.maximum_rms_error < 0.0
    {
        return Err("invalid source-clock range or curve error policy".into());
    }
    let exact_representation =
        exact_representation(curve, binding.component, start, end, postprocess)
            || binding.value_scale == 0.0;
    if policy.maximum_absolute_error == 0.0
        && policy.maximum_rms_error == 0.0
        && !exact_representation
    {
        return Err("exact mode rejects a source curve not proved representable by the 16-sample linear target".into());
    }
    let sample = |ratio: f32| -> Result<f32, String> {
        let output = evaluate_force_curve_with_randomization(
            curve,
            &ForceCurveEvaluationContext {
                time: start + ratio * (end - start),
                particle_address: 0,
                file_address: 0,
            },
            randomization,
        )?;
        let raw = output[binding.component];
        let processed = match postprocess {
            ForceCurvePostprocess::None => raw,
            ForceCurvePostprocess::ClampZeroOne => raw.clamp(0.0, 1.0),
            ForceCurvePostprocess::ClampNonnegative => raw.max(0.0),
        };
        let value = processed * binding.value_scale + binding.value_bias;
        if !value.is_finite() {
            return Err("non-finite lowered curve value".into());
        }
        Ok(value)
    };
    let values = (0..16)
        .map(|index| sample(index as f32 / 15.0))
        .collect::<Result<Vec<_>, _>>()?;
    let mut maximum = 0.0_f32;
    let mut squared = 0.0_f64;
    for index in 0..policy.validation_samples {
        let ratio = index as f32 / (policy.validation_samples - 1) as f32;
        let position = ratio * 15.0;
        let first = (position.floor() as usize).min(14);
        let target =
            values[first] + (values[first + 1] - values[first]) * (position - first as f32);
        let error = (sample(ratio)? - target).abs();
        maximum = maximum.max(error);
        squared += f64::from(error) * f64::from(error);
    }
    let rms = (squared / policy.validation_samples as f64).sqrt() as f32;
    if maximum > policy.maximum_absolute_error || rms > policy.maximum_rms_error {
        return Err(format!(
            "16-sample curve error max={maximum}, rms={rms} exceeds explicit policy"
        ));
    }
    let target = if values.iter().all(|value| *value == values[0]) {
        Curve::Const(values[0])
    } else {
        Curve::Keys(
            values
                .into_iter()
                .enumerate()
                .map(|(index, value)| (100.0 * index as f32 / 15.0, value))
                .collect(),
        )
    };
    Ok((
        target,
        ForceCurveBakeReport {
            node_index: curve.node_index,
            descriptor_offset: curve.descriptor_offset,
            component: binding.component,
            source_clock: format!("{clock:?}"),
            native_clock: curve.native_clock.clone(),
            postprocess,
            exact_representation_proven: exact_representation,
            maximum_absolute_error: maximum,
            rms_error: rms,
            validation_samples: policy.validation_samples,
            target_samples: 16,
            randomization,
        },
    ))
}

/// Build and reopen a target forest using the existing, byte-faithful OB writer.
/// This primitive makes no claim about a source-node interpretation.
pub fn build_target_efxbn(
    name: &str,
    blocks: &[Block],
    children: &[Vec<usize>],
    parameters: &[EfxbnModelControlSummary],
) -> Result<Vec<u8>, String> {
    if blocks.is_empty() || blocks.len() > MAX_BLOCKS || children.len() != blocks.len() {
        return Err("invalid target block count or child table".into());
    }
    let mut parents = vec![None; blocks.len()];
    for (parent, links) in children.iter().enumerate() {
        if links.len() > 8 {
            return Err(format!("target block {parent} exceeds eight children"));
        }
        let mut unique = BTreeSet::new();
        for &child in links {
            if child >= blocks.len()
                || child == parent
                || !unique.insert(child)
                || parents[child].replace(parent).is_some()
            {
                return Err(format!("invalid or multiply-owned target child {child}"));
            }
        }
    }
    let mut queue: VecDeque<(usize, u32)> = parents
        .iter()
        .enumerate()
        .filter_map(|(index, parent)| parent.is_none().then_some((index, 0)))
        .collect();
    let mut levels = vec![None; blocks.len()];
    while let Some((index, level)) = queue.pop_front() {
        if level > 128 {
            return Err("target tree exceeds depth budget".into());
        }
        levels[index] = Some(level);
        queue.extend(children[index].iter().map(|child| (*child, level + 1)));
    }
    if levels.iter().any(Option::is_none) {
        return Err("target graph contains a cycle".into());
    }
    let mut file = EfxFile::default();
    for (index, source) in blocks.iter().enumerate() {
        let mut block = source.clone();
        if ![1, 3, 5, 6, 9].contains(&block.data.effect_type) {
            return Err(format!(
                "unsupported target block type {}",
                block.data.effect_type
            ));
        }
        if !block.data.life_time_base.is_finite() || block.data.life_time_base <= 0.0 {
            return Err(format!(
                "target block {index} needs finite positive lifetime"
            ));
        }
        block.data.level = levels[index].ok_or("missing target level")?;
        block.data.child_index_size = 0;
        block.data.child_index_array = [-1; 8];
        block.data.referenced_effect_index = -1;
        file.add_block(block);
    }
    for (parent, links) in children.iter().enumerate() {
        for child in links {
            file.link(parent, *child)?;
        }
    }
    for parameter in parameters {
        file.add_texture_parameter(parameter.clone());
    }
    let bytes = file.to_bytes(name)?;
    let reopened = parse_efxbn_bytes(&bytes, name)?;
    if reopened.effect_count as usize != blocks.len() {
        return Err("target reopen changed the block count".into());
    }
    Ok(bytes)
}

/// Convert actual IBMB data with an explicit native-derived profile. No default
/// profile, guessed node class, first-candidate resource or dropped curve exists.
pub fn convert_force_ibmb_to_efxbn(
    bytes: &[u8],
    effect_name: &str,
    profile: &ForceEfxbnProfile,
    resources: &[ForceEffectResource],
) -> Result<ForceEfxbnConversion, ForceEfxbnFailure> {
    convert_force_ibmb(bytes, effect_name, profile, resources, false)
}

/// Export with existing VS2 emitters, curves, materials and shader presets.
/// Source operations without a corresponding ordinary target field are reported
/// as compatibility adaptations; the strict entry point remains fail-closed.
pub fn convert_force_ibmb_to_vs2_efxbn(
    bytes: &[u8],
    effect_name: &str,
    profile: &ForceEfxbnProfile,
    resources: &[ForceEffectResource],
) -> Result<ForceEfxbnConversion, ForceEfxbnFailure> {
    convert_force_ibmb(bytes, effect_name, profile, resources, true)
}

fn convert_force_ibmb(
    bytes: &[u8],
    effect_name: &str,
    profile: &ForceEfxbnProfile,
    resources: &[ForceEffectResource],
    compatibility: bool,
) -> Result<ForceEfxbnConversion, ForceEfxbnFailure> {
    let global = |feature: String| ForceEfxbnFailure {
        issues: vec![ForceEfxbnIssue {
            node_index: None,
            node_kind: None,
            field_offset: None,
            feature,
        }],
    };
    validate_profile(profile).map_err(global)?;
    let parsed = parse_ibmb(bytes).map_err(global)?;
    let render = parse_ibmb_render(bytes, &parsed).map_err(global)?;
    let source_curves = parse_ibmb_curves(bytes, &parsed).map_err(global)?;
    let mut rules = BTreeMap::new();
    for rule in &profile.node_rules {
        if rule.native_evidence.trim().is_empty() || rules.insert(rule.source_kind, rule).is_some()
        {
            return Err(global(
                "profile has duplicate node kinds or lacks native evidence".into(),
            ));
        }
    }
    let mut overrides = BTreeMap::new();
    for item in &profile.node_overrides {
        let node = parsed.nodes.get(item.source_node_index).ok_or_else(|| {
            global("profile override points outside the parsed source tree".into())
        })?;
        if node.kind != item.rule.source_kind
            || item.rule.native_evidence.trim().is_empty()
            || overrides
                .insert(item.source_node_index, &item.rule)
                .is_some()
        {
            return Err(global(
                "profile override has wrong kind, duplicate index or missing native evidence"
                    .into(),
            ));
        }
    }
    let mut issues = Vec::new();
    let mut adaptations = Vec::new();
    let mut consumed_roots = BTreeSet::new();
    for entry in &profile.root_metadata {
        if entry.parameter_index >= parsed.root_parameters.entries.len()
            || entry.native_evidence.trim().is_empty()
        {
            issues.push(ForceEfxbnIssue {
                node_index: None,
                node_kind: None,
                field_offset: None,
                feature: "invalid root metadata disposition".into(),
            });
        }
        consumed_roots.insert(entry.parameter_index);
    }
    let mut blocks = Vec::new();
    let mut source_to_target = vec![None; parsed.nodes.len()];
    let mut source_parent_target = vec![None; parsed.nodes.len()];
    let mut expansion_links = Vec::new();
    let mut targets = Vec::new();
    let mut static_uvs = Vec::new();
    let mut curve_reports = Vec::new();
    let mut inactive_source_curves = Vec::new();
    let mut curve_work = 0usize;
    for node in &parsed.nodes {
        let add_issue = |issues: &mut Vec<ForceEfxbnIssue>, offset, feature| {
            issues.push(ForceEfxbnIssue {
                node_index: Some(node.index),
                node_kind: Some(node.kind),
                field_offset: offset,
                feature,
            })
        };
        let Some(rule) = overrides.get(&node.index).or_else(|| rules.get(&node.kind)) else {
            add_issue(
                &mut issues,
                None,
                "source node kind has no native lowering rule".into(),
            );
            continue;
        };
        for feature in &rule.unsupported_features {
            add_issue(
                if compatibility {
                    &mut adaptations
                } else {
                    &mut issues
                },
                None,
                feature.clone(),
            );
        }
        let tracks: Vec<_> = source_curves
            .flipbooks
            .iter()
            .filter(|track| track.node_index == node.index)
            .collect();
        let mut node_uvs = Vec::new();
        let mut uv_passes = BTreeSet::new();
        let mut uv_descriptors = BTreeSet::new();
        for binding in &rule.static_uv_bindings {
            let Some(track) = tracks
                .iter()
                .find(|track| track.descriptor_offset == binding.descriptor_offset)
            else {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "profile static UV descriptor is absent in source node".into(),
                );
                continue;
            };
            uv_descriptors.insert(track.descriptor_offset);
            if !uv_passes.insert(binding.texture_pass) {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "static UV bindings overwrite one texture pass".into(),
                );
                continue;
            }
            match bake_force_static_uv(track, binding, 1, 1) {
                Ok(report) => node_uvs.push(report),
                Err(error) => add_issue(&mut issues, Some(binding.descriptor_offset), error),
            }
        }
        for track in tracks {
            if !uv_descriptors.contains(&track.descriptor_offset) {
                add_issue(
                    if compatibility { &mut adaptations } else { &mut issues },
                    Some(track.descriptor_offset),
                    "source flipbook has no explicit target UV binding; compatibility uses the complete texture rectangle".into(),
                );
            }
        }
        let mut node_curves = Vec::new();
        for curve in source_curves
            .curves
            .iter()
            .filter(|curve| curve.node_index == node.index)
        {
            match force_curve_activation(bytes, &parsed, curve)
                .map_err(global)?
                .active
            {
                Some(true) => node_curves.push(curve),
                Some(false) => {
                    inactive_source_curves.push((curve.node_index, curve.descriptor_offset))
                }
                None => add_issue(
                    &mut issues,
                    Some(curve.descriptor_offset),
                    "source curve activation is not proved".into(),
                ),
            }
        }
        let render_node = render
            .nodes
            .iter()
            .find(|item| item.node_index == node.index)
            .ok_or_else(|| {
                global(format!(
                    "source node {} lacks render classification",
                    node.index
                ))
            })?;
        if matches!(
            render_node.primitive,
            ForceIbmbPrimitive::Unsupported | ForceIbmbPrimitive::Modifier
        ) {
            add_issue(
                if compatibility {
                    &mut adaptations
                } else {
                    &mut issues
                },
                None,
                format!("unsupported source primitive {:?}", render_node.primitive),
            );
        }
        let selected_kind = if render_node.enabled == Some(false) {
            match rule.disabled_target_kind {
                Some(ForceTargetKind::Null) => Some(ForceTargetKind::Null),
                _ => {
                    add_issue(
                        &mut issues,
                        None,
                        "disabled source drawing requires an explicit Null target rule".into(),
                    );
                    rule.target_kind
                }
            }
        } else {
            rule.target_kind
        };
        let Some(kind) = selected_kind else {
            if !node_curves.is_empty()
                || !rule.fields.is_empty()
                || !rule.curves.is_empty()
                || !rule.constant_curves.is_empty()
                || !rule.static_uv_bindings.is_empty()
                || rule.emitter_expansion.is_some()
            {
                add_issue(
                    &mut issues,
                    None,
                    "structural node has runtime bindings requiring a target block".into(),
                );
            }
            continue;
        };
        let mut block = Block::new(kind.value());
        for field in &rule.fields {
            if render_node.state.is_some()
                && matches!(
                    field.target,
                    ForceTargetField::BlendState
                        | ForceTargetField::CullingType
                        | ForceTargetField::ZWrite
                        | ForceTargetField::ZTest
                        | ForceTargetField::SpecialShaderType
                        | ForceTargetField::Pass2BlendType
                )
            {
                add_issue(
                    &mut issues,
                    None,
                    "scalar binding duplicates a render-state mapping".into(),
                );
            }
        }
        for error in apply_bound_values(
            bytes,
            &parsed,
            node,
            &mut block,
            &rule.fields,
            &rule.constant_curves,
            &mut consumed_roots,
        ) {
            add_issue(&mut issues, None, error);
        }
        if let Err(error) = apply_render_state(&mut block, render_node, profile) {
            add_issue(&mut issues, None, error);
        }
        let mut consumed_descriptors = BTreeSet::new();
        let mut written_slots: BTreeSet<usize> = rule
            .constant_curves
            .iter()
            .map(|binding| binding.target.target() as usize)
            .collect();
        for binding in &rule.curves {
            let Some(curve) = node_curves
                .iter()
                .find(|curve| curve.descriptor_offset == binding.descriptor_offset)
            else {
                if inactive_source_curves.contains(&(node.index, binding.descriptor_offset)) {
                    continue;
                }
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "profile curve is absent in source node".into(),
                );
                continue;
            };
            consumed_descriptors.insert(binding.descriptor_offset);
            if !written_slots.insert(binding.target.target() as usize) {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "active bindings overwrite a target curve channel".into(),
                );
                continue;
            }
            curve_work = curve_work
                .checked_add(binding.policy.validation_samples)
                .ok_or_else(|| global("curve validation budget overflow".into()))?;
            if curve_work > MAX_TOTAL_ERROR_SAMPLES {
                return Err(global("curve validation budget exceeded".into()));
            }
            let Some(randomization) =
                force_curve_randomization(bytes, &parsed, curve).map_err(global)?
            else {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "native curve randomization variant is not mapped".into(),
                );
                continue;
            };
            let Some(native) = force_curve_update_binding(bytes, &parsed, curve).map_err(global)?
            else {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "native curve callback/clock/output binding is not mapped".into(),
                );
                continue;
            };
            let Some(clock) = native.clock else {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "selected native curve clock is not mapped".into(),
                );
                continue;
            };
            if native.integration.is_some() {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "native curve integration requires an equivalent target operation".into(),
                );
                continue;
            }
            if clock.zero_until_one_tick {
                add_issue(
                    &mut issues,
                    Some(binding.descriptor_offset),
                    "native first-tick clock gate requires equivalent target time lowering".into(),
                );
                continue;
            }
            let mut centered;
            let sampled: &ForceCurve = if compatibility
                && curve.random_amplitude.iter().any(|v| *v != 0.0)
            {
                centered = (**curve).clone();
                centered.random_amplitude = [0.0; 3];
                add_issue(&mut adaptations, Some(curve.descriptor_offset),
                    format!("curve random amplitude {:?} uses its authored center; target per-instance seed/correlation is not reproduced", curve.random_amplitude));
                &centered
            } else {
                *curve
            };
            match bake_force_curve_with_randomization(sampled, binding, randomization) {
                Ok((target, report)) => {
                    block.set(binding.target.target(), target);
                    curve_reports.push(report);
                }
                Err(error) => add_issue(&mut issues, Some(binding.descriptor_offset), error),
            }
        }
        for curve in node_curves {
            if !consumed_descriptors.contains(&curve.descriptor_offset) {
                add_issue(
                    if compatibility {
                        &mut adaptations
                    } else {
                        &mut issues
                    },
                    Some(curve.descriptor_offset),
                    "source curve has no target channel/clock mapping".into(),
                );
            }
        }
        let mut texture = resource_path(node, rule.texture_reference_field);
        let model = resource_path(node, rule.model_reference_field);
        let secondary = resource_path(node, rule.secondary_texture_reference_field);
        // The Force model consumer falls back to BR3M's own material texture.
        // Resolve by the typed model field, never by first matching stem.
        if compatibility && matches!(&texture, Ok(None)) {
            if let Ok(Some(path)) = &model {
                let closure = resolve_typed_resource_closure(
                    &[(path.clone(), ForceEffectResourceKind::Model)],
                    resources,
                )
                .map_err(global)?;
                let reference = closure.references.iter().find(|r| {
                    r.source_path == *path
                        && r.required_kind == Some(ForceEffectResourceKind::Model)
                });
                if let Some(reference) = reference.filter(|r| r.candidates.len() == 1) {
                    let resource = &resources[reference.candidates[0]];
                    let material =
                        super::force_effect::parse_br3m(resource.source_bytes()).map_err(global)?;
                    texture = Ok(Some(material.texture_name));
                }
            }
        }
        for reference in &render_node.resources {
            if reference.source_path.is_some()
                && ![
                    rule.texture_reference_field,
                    rule.model_reference_field,
                    rule.secondary_texture_reference_field,
                ]
                .contains(&Some(reference.node_field_offset))
            {
                add_issue(&mut issues, Some(reference.node_field_offset), "native render resource is not mapped by this profile (including secondary texture)".into());
            }
        }
        match (texture, model, secondary) {
            (Ok(texture), Ok(model), Ok(secondary)) => {
                for report in &node_uvs {
                    if (report.texture_pass == 0 && texture.is_none())
                        || (report.texture_pass == 1 && secondary.is_none())
                    {
                        add_issue(
                            &mut issues,
                            Some(report.descriptor_offset),
                            "static UV binding has no texture for its target pass".into(),
                        );
                    }
                }
                targets.push((texture, model, secondary));
            }
            (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                add_issue(&mut issues, None, error);
                targets.push((None, None, None));
            }
        }
        source_to_target[node.index] = Some(blocks.len());
        if let Some(expansion) = &rule.emitter_expansion {
            let mut emitter = Block::new(efx::TYPE_EMITTER);
            for error in apply_bound_values(
                bytes,
                &parsed,
                node,
                &mut emitter,
                &expansion.fields,
                &expansion.constant_curves,
                &mut consumed_roots,
            ) {
                add_issue(&mut issues, None, format!("emitter expansion: {error}"));
            }
            let emitter_index = blocks.len();
            blocks.push(emitter);
            targets.insert(emitter_index, (None, None, None));
            static_uvs.push(Vec::new());
            expansion_links.push(ForceEfxbnEmitterLink {
                source_node_index: node.index,
                emitter_block: emitter_index,
                payload_block: blocks.len(),
            });
        }
        source_parent_target[node.index] = Some(blocks.len());
        blocks.push(block);
        static_uvs.push(node_uvs);
    }
    for index in 0..parsed.root_parameters.entries.len() {
        if !consumed_roots.contains(&index) {
            issues.push(ForceEfxbnIssue {
                node_index: Some(0),
                node_kind: parsed.nodes.first().map(|node| node.kind),
                field_offset: None,
                feature: format!("root parameter {index} has no native-backed disposition"),
            });
        }
    }
    for link in &source_curves.unclassified_links {
        issues.push(ForceEfxbnIssue {
            node_index: Some(link.node_index),
            node_kind: Some(link.node_kind),
            field_offset: Some(link.pointer_field_offset),
            feature: format!("unclassified source curve/body link: {link:?}"),
        });
    }
    if !issues.is_empty() {
        return Err(ForceEfxbnFailure { issues });
    }
    let mut children = vec![Vec::new(); blocks.len()];
    for link in &expansion_links {
        children[link.emitter_block].push(link.payload_block);
    }
    for node in &parsed.nodes {
        let Some(child) = source_to_target[node.index] else {
            continue;
        };
        let mut parent = node.parent;
        while let Some(index) = parent {
            if let Some(target_parent) = source_parent_target[index] {
                children[target_parent].push(child);
                break;
            }
            parent = parsed.nodes[index].parent;
        }
    }
    let requested: Vec<(String, ForceEffectResourceKind)> = targets
        .iter()
        .flat_map(|(texture, model, secondary)| {
            texture
                .iter()
                .map(|path| (path.clone(), ForceEffectResourceKind::Texture))
                .chain(
                    model
                        .iter()
                        .map(|path| (path.clone(), ForceEffectResourceKind::Model)),
                )
                .chain(
                    secondary
                        .iter()
                        .map(|path| (path.clone(), ForceEffectResourceKind::Texture)),
                )
        })
        .collect();
    let closure = resolve_typed_resource_closure(&requested, resources).map_err(global)?;
    if !closure.complete || !closure.typed_bindings_complete {
        return Err(global(format!(
            "unresolved/ambiguous source resource closure: {:?}",
            closure.references
        )));
    }
    let mut resolved_paths = BTreeMap::new();
    for reference in &closure.references {
        let resource = &resources[reference.candidates[0]];
        let canonical = format!("{}/{}", resource.namespace, resource.stem);
        if let Some(previous) = resolved_paths.insert(
            (reference.source_path.clone(), resource.kind),
            canonical.clone(),
        ) {
            if previous != canonical {
                return Err(global(format!(
                    "source path {} has different typed bindings",
                    reference.source_path
                )));
            }
        }
    }
    let mut converted = BTreeMap::new();
    let mut output_files = Vec::new();
    let mut output_bytes = 0usize;
    let mut output_paths = BTreeSet::new();
    let mut output_hashes = BTreeMap::new();
    for index in closure.selected_resources {
        let resource = &resources[index];
        let stem = resource_target_stem(resource, &profile.resource_prefix).map_err(global)?;
        let key = format!("{}/{}", resource.namespace, resource.stem);
        let hash = crc32fast::hash(stem.as_bytes());
        if let Some(previous) = output_hashes.insert((resource.kind, hash), key.clone()) {
            return Err(global(format!(
                "target resource hash collision between {previous} and {key}: {hash:08X}"
            )));
        }
        let first_file = output_files.len();
        let dimensions = match resource.kind {
            ForceEffectResourceKind::Texture => {
                let texture =
                    super::force_effect::parse_gxt(resource.source_bytes()).map_err(global)?;
                let image = texture
                    .textures
                    .first()
                    .ok_or_else(|| global("GXT has no image".into()))?;
                if texture.textures.len() != 1 {
                    return Err(global(
                        "multi-image GXT needs an explicit image binding".into(),
                    ));
                }
                let bytes = gxt_to_nutexb_bytes(
                    resource.source_bytes(),
                    0,
                    &stem,
                    profile.texture_color_space,
                )
                .map_err(global)?;
                output_files.push(ForceEfxbnFile {
                    relative_path: format!("texture/{stem}.nutexb"),
                    bytes,
                });
                Some((u32::from(image.width), u32::from(image.height)))
            }
            ForceEffectResourceKind::Model => {
                let files =
                    br3m_to_ssbh_bytes(resource.source_bytes(), &stem, &profile.model_mapping)
                        .map_err(global)?;
                output_files.extend(files.into_iter().map(|(name, bytes)| ForceEfxbnFile {
                    relative_path: format!("model/{stem}/{name}"),
                    bytes,
                }));
                None
            }
        };
        for file in &output_files[first_file..] {
            output_bytes = output_bytes
                .checked_add(file.bytes.len())
                .ok_or_else(|| global("output-size overflow".into()))?;
            if output_bytes > MAX_OUTPUT_BYTES
                || !output_paths.insert(file.relative_path.to_ascii_lowercase())
            {
                return Err(global(
                    "resource output exceeds budget or collides by path".into(),
                ));
            }
        }
        if converted
            .insert((key, resource.kind), (resource.kind, hash, dimensions))
            .is_some()
        {
            return Err(global(
                "source path resolved to multiple resource kinds".into(),
            ));
        }
    }
    let mut parameters = Vec::new();
    for (index, (texture_path, model_path, secondary_path)) in targets.iter().enumerate() {
        for (pass, texture_path) in [texture_path, secondary_path].into_iter().enumerate() {
            if let Some(path) = texture_path {
                let canonical = resolved_paths
                    .get(&(path.clone(), ForceEffectResourceKind::Texture))
                    .ok_or_else(|| {
                        global(format!(
                            "texture path lacks a unique closure binding: {path}"
                        ))
                    })?;
                let (kind, hash, dimensions) = converted
                    .get(&(canonical.clone(), ForceEffectResourceKind::Texture))
                    .ok_or_else(|| global(format!("unconverted texture {path}")))?;
                if *kind != ForceEffectResourceKind::Texture {
                    return Err(global(format!("{path} is not a texture")));
                }
                let (width, height) =
                    dimensions.ok_or_else(|| global("texture dimensions absent".into()))?;
                let parameter = parameters.len() as i32;
                let mut texture_parameter = efx::texture_parameter(*hash, width, height);
                if compatibility {
                    texture_parameter.uv_u = [0.0, width as f32, 0.0, width as f32];
                    texture_parameter.uv_v = [0.0, 0.0, height as f32, height as f32];
                }
                if let Some(report) = static_uvs[index]
                    .iter_mut()
                    .find(|report| report.texture_pass == pass)
                {
                    for (corner, uv) in report.target_pixel_corners.iter_mut().enumerate() {
                        uv[0] *= width as f32;
                        uv[1] *= height as f32;
                        if !uv[0].is_finite() || !uv[1].is_finite() {
                            return Err(global(
                                "static UV texture-dimension multiplication overflow".into(),
                            ));
                        }
                        texture_parameter.uv_u[corner] = uv[0];
                        texture_parameter.uv_v[corner] = uv[1];
                    }
                }
                parameters.push(texture_parameter);
                blocks[index].data.color_texture_parameter_index[pass] = parameter;
                blocks[index].data.uv_texture_parameter_index[pass] = parameter;
                if pass == 0 {
                    blocks[index].data.texture_handle = *hash;
                }
            }
        }
        if let Some(path) = model_path {
            let canonical = resolved_paths
                .get(&(path.clone(), ForceEffectResourceKind::Model))
                .ok_or_else(|| {
                    global(format!("model path lacks a unique closure binding: {path}"))
                })?;
            let (kind, hash, _) = converted
                .get(&(canonical.clone(), ForceEffectResourceKind::Model))
                .ok_or_else(|| global(format!("unconverted model {path}")))?;
            if *kind != ForceEffectResourceKind::Model {
                return Err(global(format!("{path} is not a model")));
            }
            blocks[index].set_model(*hash);
        }
        let kind = blocks[index].data.effect_type;
        if matches!(kind, 1 | 3 | 5) && texture_path.is_none() {
            return Err(global(format!(
                "target block {index} has no explicit texture binding"
            )));
        }
        if kind == 3 && model_path.is_none() {
            return Err(global(format!(
                "target model block {index} has no source model"
            )));
        }
    }
    let efxbn = build_target_efxbn(effect_name, &blocks, &children, &parameters).map_err(global)?;
    if output_bytes
        .checked_add(efxbn.len())
        .is_none_or(|total| total > MAX_OUTPUT_BYTES)
    {
        return Err(global("complete target output exceeds byte budget".into()));
    }
    let requested_set: BTreeSet<_> = requested.iter().map(|(path, _)| path).collect();
    Ok(ForceEfxbnConversion {
        effect_name: effect_name.to_string(),
        profile: profile.name.clone(),
        efxbn,
        resource_files: output_files,
        source_nodes: parsed.nodes.len(),
        target_blocks: blocks.len(),
        node_lineage: parsed
            .nodes
            .iter()
            .map(|node| ForceEfxbnNodeLineage {
                source_node_index: node.index,
                entry_block: source_to_target[node.index],
                payload_block: source_parent_target[node.index],
            })
            .collect(),
        emitter_links: expansion_links,
        curve_reports,
        static_uv_reports: static_uvs.into_iter().flatten().collect(),
        inactive_source_curves,
        unreferenced_source_paths: parsed
            .resource_paths
            .iter()
            .filter(|path| !requested_set.contains(path))
            .cloned()
            .collect(),
        target_reopened: true,
        compatibility_adaptations: adaptations,
        runtime_parity_proven: false,
    })
}

fn exact_representation(
    curve: &ForceCurve,
    component: usize,
    start: f32,
    end: f32,
    postprocess: ForceCurvePostprocess,
) -> bool {
    if start == end {
        return true;
    }
    let keys: Vec<(u32, f32, f32, f32, f32)> = match &curve.data {
        ForceCurveData::Scalar { keys } => keys
            .iter()
            .map(|key| {
                (
                    key.interpolation,
                    key.out_tangent,
                    key.in_tangent,
                    key.value,
                    key.time,
                )
            })
            .collect(),
        ForceCurveData::Vector3 { keys } => keys
            .iter()
            .map(|key| {
                (
                    key.interpolation[component],
                    key.out_tangent[component],
                    key.in_tangent[component],
                    key.value[component],
                    key.time,
                )
            })
            .collect(),
    };
    if keys.is_empty() {
        return true;
    }
    if keys
        .iter()
        .all(|key| key.3 == keys[0].3 && (key.0 <= 1 || (key.1 == 0.0 && key.2 == 0.0)))
    {
        return true;
    }
    // The native reader permits equal/near-equal times, but its epsilon branch
    // snaps interpolation input to0 across short intervals. Unequal values
    // there cannot receive a continuous LUT proof from knot alignment alone.
    // Equal-valued redundant knots remain legal.
    if keys.windows(2).any(|pair| {
        (pair[1].4 - pair[0].4).abs() < FORCE_INTERPOLATION_TIME_EPSILON && pair[0].3 != pair[1].3
    }) {
        return false;
    }
    keys.iter().all(|key| {
        let in_range = key.4 > start && key.4 < end;
        // Test the actual forward f32 sample times. An epsilon or an inverse
        // multiply can admit nearby distinct times and hide a sub-grid pulse
        // from both the target samples and a finite validation grid.
        let on_grid = (0..16).any(|index| {
            let sample_time = start + (index as f32 / 15.0) * (end - start);
            key.4.to_bits() == sample_time.to_bits()
        });
        let clamp_safe = match postprocess {
            ForceCurvePostprocess::None => true,
            ForceCurvePostprocess::ClampZeroOne => (0.0..=1.0).contains(&key.3),
            ForceCurvePostprocess::ClampNonnegative => key.3 >= 0.0,
        };
        key.0 == 1 && clamp_safe && (!in_range || on_grid)
    })
}

fn apply_bound_values(
    bytes: &[u8],
    parsed: &ForceIbmb,
    node: &ForceIbmbNode,
    block: &mut Block,
    fields: &[ForceFieldBinding],
    curves: &[ForceConstantCurveBinding],
    consumed_roots: &mut BTreeSet<usize>,
) -> Vec<String> {
    let mut errors = Vec::new();
    for field in fields {
        if let Err(error) = scalar(bytes, parsed, node, &field.source, consumed_roots)
            .and_then(|value| transformed(value, field.scale, field.bias))
            .and_then(|value| write_field(block, field.target, value))
        {
            errors.push(error);
        }
    }
    for binding in curves {
        match scalar(bytes, parsed, node, &binding.source, consumed_roots)
            .and_then(|value| transformed(value, binding.scale, binding.bias))
            .and_then(as_f32)
        {
            Ok(value) => block.set(binding.target.target(), Curve::Const(value)),
            Err(error) => errors.push(error),
        }
    }
    errors
}

fn validate_profile(profile: &ForceEfxbnProfile) -> Result<(), String> {
    if profile.name.trim().is_empty()
        || profile.node_rules.len() > 256
        || profile.node_overrides.len() > MAX_BLOCKS
        || profile.root_metadata.len() > 4096
        || profile.fragment_variants.len() > 64
        || profile.depth_functions.len() > 8
    {
        return Err("invalid conversion profile identity or record budget".into());
    }
    for rule in profile
        .node_rules
        .iter()
        .chain(profile.node_overrides.iter().map(|item| &item.rule))
    {
        if rule.fields.len() > 256
            || rule.constant_curves.len() > 18
            || rule.curves.len() > 18
            || rule.static_uv_bindings.len() > 2
            || rule.unsupported_features.len() > 256
        {
            return Err("source-kind profile exceeds field/curve budget".into());
        }
        if let Some(expansion) = &rule.emitter_expansion {
            if expansion.native_evidence.trim().is_empty()
                || expansion.fields.len() > 256
                || expansion.constant_curves.len() > 18
            {
                return Err("invalid emitter expansion proof or field/curve budget".into());
            }
        }
        for fields in std::iter::once(rule.fields.as_slice()).chain(
            rule.emitter_expansion
                .iter()
                .map(|expansion| expansion.fields.as_slice()),
        ) {
            let mut targets = BTreeSet::new();
            if fields
                .iter()
                .any(|field| !targets.insert(field.target as usize))
            {
                return Err("profile overwrites a target scalar field".into());
            }
        }
        if let Some(expansion) = &rule.emitter_expansion {
            let mut targets = BTreeSet::new();
            if expansion
                .constant_curves
                .iter()
                .any(|binding| !targets.insert(binding.target.target() as usize))
            {
                return Err("emitter expansion overwrites a target curve channel".into());
            }
        }
        let mut slots = BTreeSet::new();
        for slot in rule
            .constant_curves
            .iter()
            .map(|binding| binding.target.target() as usize)
        {
            if !slots.insert(slot) {
                return Err("profile writes a target curve channel more than once".into());
            }
        }
    }
    let mut variants = BTreeSet::new();
    for rule in &profile.fragment_variants {
        if !variants.insert(rule.source_variant) || rule.native_evidence.trim().is_empty() {
            return Err("fragment mapping is ambiguous or lacks native/shader evidence".into());
        }
    }
    let mut depths = BTreeSet::new();
    for rule in &profile.depth_functions {
        if rule.source_function > 7
            || rule.target_z_test_enable > 1
            || !depths.insert(rule.source_function)
            || rule.native_evidence.trim().is_empty()
        {
            return Err("invalid or unproved depth-function mapping".into());
        }
    }
    Ok(())
}

fn apply_render_state(
    block: &mut Block,
    node: &ForceIbmbRenderNode,
    profile: &ForceEfxbnProfile,
) -> Result<(), String> {
    let Some(state) = &node.state else {
        return Ok(());
    };
    if node.enabled == Some(false) && block.data.effect_type == efx::TYPE_NULL {
        return Ok(());
    }
    if state.alpha_test.enabled {
        return Err(
            "source shader alpha comparison needs an equivalent target shader adapter".into(),
        );
    }
    let variant = profile
        .fragment_variants
        .iter()
        .find(|rule| rule.source_variant == state.fragment_variant)
        .ok_or_else(|| {
            format!(
                "source fragment variant {} has no proved target shader/blend mapping",
                state.fragment_variant
            )
        })?;
    let source_depth = match state.depth_function {
        ForceDepthFunction::Less => 0,
        ForceDepthFunction::LessEqual => 1,
        ForceDepthFunction::Greater => 2,
        ForceDepthFunction::GreaterEqual => 3,
        ForceDepthFunction::Equal => 4,
        ForceDepthFunction::NotEqual => 5,
        ForceDepthFunction::Never => 6,
        ForceDepthFunction::Always => 7,
    };
    let depth = profile
        .depth_functions
        .iter()
        .find(|rule| rule.source_function == source_depth)
        .ok_or_else(|| {
            format!("source depth comparison {source_depth} has no proved target mapping")
        })?;
    block.data.blend_state = variant.target_blend_state;
    block.data.special_shader_type = variant.target_special_shader_type;
    block.data.pass2_blend_type = variant.target_pass2_blend_type;
    block.data.z_test_enable = depth.target_z_test_enable;
    block.data.z_write_enable = u32::from(state.depth_write);
    block.data.culling_type = match state.cull_mode {
        ForceCullMode::None => 0,
        ForceCullMode::Clockwise => {
            if profile
                .cull_native_evidence
                .as_ref()
                .is_none_or(|proof| proof.trim().is_empty())
            {
                return Err("clockwise source culling lacks target-space evidence".into());
            }
            profile
                .clockwise_cull_target
                .filter(|value| *value == 1 || *value == 2)
                .ok_or("clockwise source culling needs explicit front/back target mapping")?
        }
    };
    Ok(())
}

fn resource_path(node: &ForceIbmbNode, field: Option<usize>) -> Result<Option<String>, String> {
    let Some(field) = field else {
        return Ok(None);
    };
    let reference = node
        .references
        .iter()
        .find(|reference| {
            reference.field_offset == node.record.offset + field && reference.base_kind == "strings"
        })
        .ok_or_else(|| format!("node {} lacks string reference field {field}", node.index))?;
    let Some(at) = reference.target_offset else {
        return Ok(None);
    };
    let string = node
        .referenced_strings
        .iter()
        .find(|string| string.span.offset == at)
        .ok_or("resource string was not decoded")?;
    let path = string.ascii.as_ref().ok_or("resource path is not ASCII")?;
    if path.is_empty() {
        return Ok(None);
    }
    Ok(Some(path.clone()))
}

fn scalar(
    bytes: &[u8],
    parsed: &ForceIbmb,
    node: &ForceIbmbNode,
    source: &ForceScalarSource,
    roots: &mut BTreeSet<usize>,
) -> Result<f64, String> {
    let read = |offset: usize| -> Result<u32, String> {
        let end = offset.checked_add(4).ok_or("node field overflow")?;
        if end > node.record.length {
            return Err("mapped scalar field exceeds source node record".into());
        }
        let at = node.record.offset + offset;
        let raw = bytes.get(at..at + 4).ok_or("mapped scalar is truncated")?;
        Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    };
    Ok(match source {
        ForceScalarSource::Constant { value } => *value,
        ForceScalarSource::NodeF32 { offset } => f64::from(f32::from_bits(read(*offset)?)),
        ForceScalarSource::NodeU8 { offset } => {
            if *offset >= node.record.length {
                return Err("mapped byte exceeds source node record".into());
            }
            f64::from(
                *bytes
                    .get(node.record.offset + offset)
                    .ok_or("mapped byte is truncated")?,
            )
        }
        ForceScalarSource::NodeU32 { offset } => f64::from(read(*offset)?),
        ForceScalarSource::NodeI32 { offset } => f64::from(read(*offset)? as i32),
        ForceScalarSource::RootF32 { index } | ForceScalarSource::RootU32 { index } => {
            let entry = parsed
                .root_parameters
                .entries
                .get(*index)
                .ok_or("root parameter index is absent")?;
            roots.insert(*index);
            if matches!(source, ForceScalarSource::RootF32 { .. }) {
                f64::from(f32::from_bits(entry.value_low_u32))
            } else {
                f64::from(entry.value_low_u32)
            }
        }
    })
}

fn transformed(value: f64, scale: f64, bias: f64) -> Result<f64, String> {
    let output = value * scale + bias;
    if !value.is_finite() || !scale.is_finite() || !bias.is_finite() || !output.is_finite() {
        return Err("non-finite mapped source value".into());
    }
    Ok(output)
}

fn as_f32(value: f64) -> Result<f32, String> {
    let value = value as f32;
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "mapped value overflows target f32".into())
}

fn write_field(block: &mut Block, target: ForceTargetField, value: f64) -> Result<(), String> {
    use ForceTargetField::*;
    let data = &mut block.data;
    let integer = || -> Result<u32, String> {
        if value.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&value) {
            return Err("mapped value is not an exact target u32".into());
        }
        Ok(value as u32)
    };
    match target {
        LifeTime => data.life_time_base = as_f32(value)?,
        LifeTimeRandom => data.life_time_random = as_f32(value)?,
        Interval => data.interval_base = as_f32(value)?,
        IntervalRandom => data.interval_random = as_f32(value)?,
        NumEmit => data.num_emit = integer()?,
        NumEmitRandom => data.num_emit_count_random = integer()?,
        DelayEmit => data.delay_emit_time_base = as_f32(value)?,
        ActionFlags => data.action_flags = integer()?,
        SpawnFormType => data.spawn_form_type = integer()?,
        SpawnX => data.spawn_form_length[0] = as_f32(value)?,
        SpawnY => data.spawn_form_length[1] = as_f32(value)?,
        SpawnZ => data.spawn_form_length[2] = as_f32(value)?,
        SizeX => data.size_base[0] = as_f32(value)?,
        SizeY => data.size_base[1] = as_f32(value)?,
        SizeZ => data.size_base[2] = as_f32(value)?,
        SizeRandomX => data.size_random[0] = as_f32(value)?,
        SizeRandomY => data.size_random[1] = as_f32(value)?,
        SizeRandomZ => data.size_random[2] = as_f32(value)?,
        PositionX => data.position_offset[0] = as_f32(value)?,
        PositionY => data.position_offset[1] = as_f32(value)?,
        PositionZ => data.position_offset[2] = as_f32(value)?,
        RotationX => data.rotation_base[0] = as_f32(value)?,
        RotationY => data.rotation_base[1] = as_f32(value)?,
        RotationZ => data.rotation_base[2] = as_f32(value)?,
        RotationRandomX => data.rotation_random[0] = as_f32(value)?,
        RotationRandomY => data.rotation_random[1] = as_f32(value)?,
        RotationRandomZ => data.rotation_random[2] = as_f32(value)?,
        RotationSpeedX => data.rotation_speed[0] = as_f32(value)?,
        RotationSpeedY => data.rotation_speed[1] = as_f32(value)?,
        RotationSpeedZ => data.rotation_speed[2] = as_f32(value)?,
        BlendState => data.blend_state = integer()?,
        CullingType => data.culling_type = integer()?,
        ZWrite => data.z_write_enable = integer()?,
        ZTest => data.z_test_enable = integer()?,
        SoftParticle => data.enable_soft_particle = integer()?,
        SoftParticleRange => data.soft_particle_range = as_f32(value)?,
        CameraFadeRange => data.camera_fade_range = as_f32(value)?,
        DeleteSettings => data.delete_settings = integer()?,
        FadeTime => data.fade_time_base = as_f32(value)?,
        ExtraFlags => data.extra_flags = integer()?,
        CenterPivotX => data.center_pivot[0] = as_f32(value)?,
        CenterPivotY => data.center_pivot[1] = as_f32(value)?,
        EnableDataFlag => data.enable_data_flag = integer()?,
        DrawRepositoryIndex => data.draw_repository_index = integer()?,
        DrawAmountIndex => data.draw_amount_index = integer()?,
        SpecialShaderType => data.special_shader_type = integer()?,
        Pass2BlendType => data.pass2_blend_type = integer()?,
        LightingFlags => data.lighting_flags = integer()?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_target_writer_emits_and_reopens_emitter_null_forest() {
        let blocks = vec![Block::new(efx::TYPE_EMITTER), Block::new(efx::TYPE_NULL)];
        let bytes = build_target_efxbn(
            "synthetic_writer_contract",
            &blocks,
            &[vec![1], vec![]],
            &[],
        )
        .unwrap();
        let parsed = parse_efxbn_bytes(&bytes, "synthetic_writer_contract").unwrap();
        assert_eq!(parsed.effect_count, 2);
        assert_eq!(parsed.effects[1].level, 1);
        assert_eq!(parsed.effects[0].child_index_array[0], 1);
        assert!(!bytes.is_empty());
    }

    #[test]
    fn rejects_cycles_child_aliasing_and_nonfinite_fields() {
        let blocks = vec![Block::new(efx::TYPE_NULL), Block::new(efx::TYPE_NULL)];
        assert!(build_target_efxbn("cycle", &blocks, &[vec![1], vec![0]], &[]).is_err());
        assert!(build_target_efxbn("alias", &blocks, &[vec![1, 1], vec![]], &[]).is_err());
        let mut block = Block::new(efx::TYPE_NULL);
        assert!(write_field(&mut block, ForceTargetField::LifeTime, f64::INFINITY).is_err());
        assert!(write_field(&mut block, ForceTargetField::ActionFlags, 1.5).is_err());
    }
}
