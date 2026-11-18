//! Native-derived Force 0x54 source plans for EXVS Mod Project.
//!
//! A source scheduler, a particle and effect-wide stop/fade settings are distinct
//! operations. This module does not turn their raw integers into target shader
//! enums or discard them as editor metadata.

use serde::Serialize;

use super::force_effect::{parse_ibmb, ForceEffectSpan, ForceIbmb, ForceIbmbNode};
use super::force_effect_color::{pack_force_direct_color, ForceColorCpuControls};
use super::force_effect_curve::{
    force_curve_activation, force_curve_randomization, force_curve_update_binding,
    parse_ibmb_curves, ForceCurve, ForceCurveActivation, ForceCurveData, ForceCurveRandomization,
    ForceCurveUpdateBinding,
};
use super::force_effect_lifecycle::ForceRootFadeSettings;
use super::force_effect_render::{parse_ibmb_render, ForceRenderResourceRole};
use super::force_efxbn::{
    bake_force_curve_with_randomization, ForceConstantCurveBinding, ForceCurveBakePolicy,
    ForceCurveBakeReport, ForceCurveBinding, ForceCurveClock, ForceCurvePostprocess,
    ForceCurveSlot, ForceEfxbnProfile, ForceEmitterExpansionRule, ForceFieldBinding,
    ForceNodeLoweringOverride, ForceNodeLoweringRule, ForceScalarSource, ForceTargetField,
    ForceTargetKind,
};

const MAX_EVENTS: usize = 16_384;
const STRUCTURAL_ROOT_EVIDENCE: &str =
    "8133D4EA:file+96;8133A7F0/A7F6/A872/A876:exact pointer to8133DB4A;258 original-ARM initializer cases:root+16/+24 children only;8133E0F2 uses engine+120 child table";
const ROOT_LIFECYCLE_REQUIREMENT: &str =
    "Ordered root runtime culling/clipping/disappearance/fade operations are not lowered to the target";
// Original 81425614/81425718 MOVW/MOVT operand, before scalar VMUL.F32.
// The rounded Hex-Rays decimal 0.017453 has different f32 bits.
const NATIVE_RADIANS_PER_DEGREE: f32 = super::force_effect_curve::FORCE_NATIVE_DEG_TO_RAD;
// Original scale start/update selectors 8142DAB0/8142DEF0 use this f32
// comparison operand. Equality selects a live derivative, not static scale.
const NATIVE_SCALE_DERIVATIVE_THRESHOLD_BITS: u32 = 0x3586_37BD;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54RootSettings {
    pub source_parameter_count: usize,
    /// Native 81335514 writes entries 0..4 unchanged to runtime +232..248.
    pub runtime_words_232_248: [u32; 5],
    pub fade_enabled: bool,
    /// Native signed wrapping add, f32 multiply by .5, then truncation.
    pub fade_duration: i32,
    pub alpha_fade: bool,
    pub scale_fade: [bool; 3],
    pub native_evidence: String,
}

/// Join the ordered source parameter consumer to the recovered source fade
/// leaf. This is not an EFXBN root disposition or an inferred time conversion.
pub fn force54_root_fade_settings(root: &Force54RootSettings) -> ForceRootFadeSettings {
    ForceRootFadeSettings {
        disappearance_mode: root.runtime_words_232_248[4] as i32,
        fade_enabled: root.fade_enabled,
        fade_duration: root.fade_duration,
        fade_alpha: root.alpha_fade,
        fade_scale: root.scale_fade,
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54EmissionEvent {
    pub source_record: ForceEffectSpan,
    /// The event walker reads +12 as float and casts to an unsigned count.
    pub count_value: f32,
    pub normalized_time: f32,
    /// Preserved; the event walker does not evaluate these as spline tangents.
    pub prefix_words: [u32; 3],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54EmissionSchedule {
    pub source_base_offset: usize,
    pub delay: i32,
    pub delay_random_half_width: i32,
    pub particles_per_emission_raw: u32,
    /// Native periodic spawning consumes the low 16 bits of this word.
    pub particles_per_emission: u16,
    pub burst_duration: i32,
    pub burst_limit_raw: u32,
    pub pause_duration: i32,
    /// Native pause RNG uses [0, extent), rather than a symmetric half-width.
    pub pause_random_extent: i32,
    pub interval: f32,
    pub continuous_periodic: bool,
    pub event_mode_raw: u32,
    pub continuous_events: bool,
    pub event_loop_count: i32,
    pub event_period: i32,
    pub events: Vec<Force54EmissionEvent>,
    pub seed_mode: u32,
    pub seed: u32,
    pub native_tick_scale: i32,
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54ParticleLifetime {
    pub center: i32,
    pub random_half_width: i32,
    pub wrap_age: bool,
    /// Group 0 can continue updates after its nominal age while descendants run.
    pub extend_group_updates: Option<bool>,
    pub child_completion_mode: Option<u32>,
    pub native_zero_replacement: i32,
    pub native_tick_scale: i32,
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54VectorProperty {
    pub base_offset: usize,
    pub random_amplitude_offset: usize,
    pub base: [f32; 3],
    pub random_amplitude: [f32; 3],
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54ModelProperties {
    pub position: Force54VectorProperty,
    pub velocity: Force54VectorProperty,
    pub acceleration: Force54VectorProperty,
    pub rotation_degrees: Force54VectorProperty,
    /// Degrees per source context-delta unit, not degrees per wall-clock second.
    /// The selected native initializer converts this to runtime radians.
    pub angular_velocity_degrees: Force54VectorProperty,
    /// Degrees per squared source context-delta unit. Target time mapping is
    /// deliberately separate from preserving the authored native inputs.
    pub angular_acceleration_degrees: Force54VectorProperty,
    pub scale: Force54VectorProperty,
    pub scale_velocity: Force54VectorProperty,
    pub scale_acceleration: Force54VectorProperty,
    /// Complete start/update selection for modes0/1. Curve modes keep their
    /// separate existing per-descriptor binding; None is not a null callback.
    pub scale_selection: Option<Force54ModelScaleSelection>,
    pub color_rgb: Force54VectorProperty,
    /// Particle alpha before the final byte writer and packet reconstruction.
    pub alpha: f32,
    pub alpha_random_amplitude: f32,
    /// Source node +1296 seeds the alpha curve's initial random phase.
    pub alpha_random_phase_window: u32,
    /// Native model reset selects a shared-counter seed(0) or authored seed(1).
    /// Unknown raw values are preserved; the RNG executor rejects them.
    pub rng_seed_mode: u32,
    pub rng_authored_seed: u32,
    pub uniform_scale: bool,
    pub selectors: Force54ModelSelectors,
    pub source_parent_transform_modes: [u32; 3],
    pub source_color_routing: Force54ModelColorRouting,
    pub static_position_adds_spawn_shape: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54ModelScaleSelection {
    pub selector: u32,
    pub broadcast_selector_byte: u8,
    pub inherited_scale_mode: u32,
    pub initialization_flags: [bool; 2],
    pub broadcast_first: bool,
    pub derivative_threshold_bits: u32,
    /// Decisive component set for callback selection, not an instruction read
    /// trace: a uniform live update subsequently checks all twelve words too.
    pub compared_derivative_offsets: Vec<usize>,
    pub selected_derivatives_below_threshold: Option<bool>,
    /// Instruction addresses with the Thumb bit removed, matching curve APIs.
    pub initializer_callback: u32,
    /// None here is the source selector's proved null update, not unknown code.
    pub update_callback: Option<u32>,
    /// A static initializer advances RNG even when all amplitudes are zero.
    /// Counts for derivative initializers are not inferred here.
    pub static_initializer_rng_draws: Option<u32>,
    pub native_evidence: String,
}

fn model_scale_selection(
    selector: u32,
    broadcast_selector_byte: u8,
    inherited_scale_mode: u32,
    initialization_flags: [bool; 2],
    velocity: &Force54VectorProperty,
    acceleration: &Force54VectorProperty,
) -> Option<Force54ModelScaleSelection> {
    if selector > 1 {
        return None;
    }
    let inherited = initialization_flags.iter().any(|flag| *flag);
    let broadcast_first = broadcast_selector_byte != 0 || (inherited && inherited_scale_mode == 1);
    let dimensions = if broadcast_first { 1 } else { 3 };
    let threshold = f32::from_bits(NATIVE_SCALE_DERIVATIVE_THRESHOLD_BITS);
    let mut compared_derivative_offsets = Vec::new();
    let mut derivatives_below = true;
    if selector == 1 {
        for property in [velocity, acceleration] {
            for (offset, values) in [
                (property.base_offset, property.base),
                (property.random_amplitude_offset, property.random_amplitude),
            ] {
                for (axis, value) in values[..dimensions].iter().enumerate() {
                    compared_derivative_offsets.push(offset + axis * 4);
                    derivatives_below &= value.abs() < threshold;
                }
            }
        }
    }
    let static_branch = selector == 0 || derivatives_below;
    let initializer_callback = match (static_branch, broadcast_first) {
        (true, true) => 0x81424670,
        (true, false) => 0x814246F0,
        (false, true) => 0x8142481C,
        (false, false) => 0x81424960,
    };
    Some(Force54ModelScaleSelection {
        selector,
        broadcast_selector_byte,
        inherited_scale_mode,
        initialization_flags,
        broadcast_first,
        derivative_threshold_bits: NATIVE_SCALE_DERIVATIVE_THRESHOLD_BITS,
        compared_derivative_offsets,
        selected_derivatives_below_threshold: (selector == 1).then_some(derivatives_below),
        initializer_callback,
        update_callback: if static_branch {
            None
        } else {
            Some(if inherited { 0x81424EA8 } else { 0x81424F80 })
        },
        static_initializer_rng_draws: static_branch.then_some(if broadcast_first { 1 } else { 3 }),
        native_evidence: "8142DAB0/8142DEF0:node1231 or (context79/80 and node1332==1) selects broadcast; selector1 abs(304/320/336/352 XYZ)<f32bits358637BD selects static init/null update; equality selects derivative; source finite operands only; raw particle values do not prove target world/parent/root scale or RNG ownership".into(),
    })
}

/// Raw ownership/variant inputs consumed by final source color writers. Init
/// mode zero alone does not select the direct writer; variants 4/5 differ.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54ModelColorRouting {
    pub parent_alpha_weight_bits: u32,
    pub parent_rgb_weight_bits: u32,
    pub parent_alpha_combine_mode: u32,
    pub context_color_selector: u32,
    pub fragment_variant: u32,
    pub direct_rgb_writer_selected: bool,
    pub direct_alpha_writer_selected: bool,
}

fn model_color_routing(
    bytes: &[u8],
    node: &ForceIbmbNode,
) -> Result<Force54ModelColorRouting, String> {
    let parent_alpha_weight_bits = word(bytes, node, 1340)?;
    let parent_rgb_weight_bits = word(bytes, node, 1344)?;
    let fragment_variant = word(bytes, node, 1892)?;
    // Original VABS/VCMP against exact epsilon bits, under the admitted source
    // scalar controls. Unordered/nonfinite magnitudes never select direct.
    let below_epsilon = |bits: u32| bits & 0x7FFF_FFFF < 0x3586_37BD;
    Ok(Force54ModelColorRouting {
        parent_alpha_weight_bits,
        parent_rgb_weight_bits,
        parent_alpha_combine_mode: word(bytes, node, 1452)?,
        context_color_selector: word(bytes, node, 2044)?,
        fragment_variant,
        direct_rgb_writer_selected: !matches!(fragment_variant, 4 | 5)
            && below_epsilon(parent_rgb_weight_bits),
        direct_alpha_writer_selected: below_epsilon(parent_alpha_weight_bits),
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54ModelSelectors {
    pub position: u32,
    pub rotation: u32,
    pub scale: u32,
    pub color: u32,
    pub alpha: u32,
    /// Native 1232 selects the shared/independent RGB random callback. Keep the
    /// selector byte until its selected branch is joined to the dispatch proof.
    pub color_random_selector: u8,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54EngineLifetime {
    /// Original file-header word, independent of the structural root payload.
    pub header_word_80: u32,
    /// Original MUL preserves the low32 bits; no target time unit is inferred.
    pub runtime_word_104: u32,
    pub native_tick_scale: u32,
    pub native_evidence: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Force54NodeRuntimeRole {
    /// Validated native file+96 entry record; only its child list is executed.
    StructuralRoot,
    Runtime,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54NodePlan {
    pub node_index: usize,
    pub node_kind: u32,
    pub parent: Option<usize>,
    pub source_record: ForceEffectSpan,
    pub runtime_role: Force54NodeRuntimeRole,
    /// Retain the complete serialized sentinel without evaluating its payload.
    /// Runtime nodes retain their bounded source span instead of another copy.
    pub structural_source_record: Option<Vec<u8>>,
    /// Parsed data in a sentinel is not an evaluated particle property channel.
    pub unexecuted_source_curves: Vec<ForceCurve>,
    pub schedule: Option<Force54EmissionSchedule>,
    pub particle_lifetime: Option<Force54ParticleLifetime>,
    pub model_properties: Option<Force54ModelProperties>,
    pub curves: Vec<Force54CurvePlan>,
    /// A known source reader does not imply a target implementation.
    pub target_requirements: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54CurvePlan {
    /// Retain the original bounded key IR alongside its selected consumer.
    pub source: ForceCurve,
    pub descriptor_offset: usize,
    pub keys_span: ForceEffectSpan,
    pub key_count: usize,
    pub random_amplitude: [f32; 3],
    pub activation: ForceCurveActivation,
    pub randomization: Option<ForceCurveRandomization>,
    pub update: Option<ForceCurveUpdateBinding>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54CurveCensus {
    pub curves: usize,
    pub keys: usize,
    pub active: usize,
    pub inactive: usize,
    pub unexecuted_structural: usize,
    pub activation_unknown: usize,
    pub active_shared_positive: usize,
    pub active_independent_symmetric: usize,
    pub active_randomization_unknown: usize,
    pub active_update_unknown: usize,
    pub active_clock_gated: usize,
    pub active_integration: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54NormalWrapperClock {
    pub delta_per_invocation: f32,
    pub scale: f32,
    pub wall_frequency_proven: bool,
    pub native_evidence: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54NativePlan {
    pub root_settings: Option<Force54RootSettings>,
    pub engine_lifetime: Force54EngineLifetime,
    pub nodes: Vec<Force54NodePlan>,
    pub initialization_flags: [bool; 2],
    pub normal_wrapper_clock: Force54NormalWrapperClock,
    pub curve_census: Force54CurveCensus,
    pub effect_requirements: Vec<String>,
    pub native_plan_complete: bool,
    pub target_parity_proven: bool,
}

/// Target revision choices stay separate from the source 0x54 field schema.
/// Evidence must establish unit conversion, lifecycle and coordinate behavior;
/// accepting a finite number alone is not a parity proof.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54TargetOperationPolicy {
    pub time_scale: f64,
    pub position_scale: f64,
    pub scale_evidence: String,
    pub emitter_action_flags: u32,
    pub emitter_delete_settings: u32,
    pub particle_action_flags: u32,
    pub particle_delete_settings: u32,
    pub wrapped_particle_action_flags: Option<u32>,
    pub lifecycle_evidence: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54ProfileDerivation {
    pub source: Force54NativePlan,
    pub profile: ForceEfxbnProfile,
    pub fully_lowered: bool,
    pub lowered_domains: Vec<Force54LoweredDomain>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Force54LoweredDomain {
    pub source_node_index: usize,
    pub domain: String,
    pub source_descriptor: Option<usize>,
    pub source_callback: Option<u32>,
    pub target_slots: Vec<ForceCurveSlot>,
    pub exact_representability_proven: bool,
    pub native_evidence: String,
    pub curve_reports: Vec<ForceCurveBakeReport>,
}

fn constant_field(target: ForceTargetField, value: f64) -> ForceFieldBinding {
    ForceFieldBinding {
        target,
        source: ForceScalarSource::Constant { value },
        scale: 1.0,
        bias: 0.0,
    }
}

fn constant_curve(target: ForceCurveSlot, value: f32) -> ForceConstantCurveBinding {
    ForceConstantCurveBinding {
        target,
        source: ForceScalarSource::Constant {
            value: f64::from(value),
        },
        scale: 1.0,
        bias: 0.0,
    }
}

fn exact_direct_curve(
    curve: &Force54CurvePlan,
    slots: &[ForceCurveSlot],
    phase_is_zero: bool,
) -> Result<(Vec<ForceCurveBinding>, Force54LoweredDomain), String> {
    if curve.activation.active != Some(true) {
        return Err("source descriptor is not an active update".into());
    }
    let update = curve
        .update
        .as_ref()
        .ok_or("selected source update is not recovered")?;
    let clock = update
        .clock
        .as_ref()
        .ok_or("selected native clock is not recovered")?;
    if clock.zero_until_one_tick
        || clock.age_field.is_none()
        || clock.lifetime_field.is_none()
        || (clock.phase_field.is_some() && !phase_is_zero)
        || update.integration.is_some()
    {
        return Err(
            "source clock gate, phase or integration needs an equivalent target operation".into(),
        );
    }
    let randomization = curve
        .randomization
        .ok_or("source stochastic consumer is not recovered")?;
    let postprocess = match (update.clamp_min, update.clamp_max) {
        (Some(minimum), None) if minimum == 0.0 => ForceCurvePostprocess::ClampNonnegative,
        (Some(minimum), Some(maximum)) if minimum == 0.0 && maximum == 1.0 => {
            ForceCurvePostprocess::ClampZeroOne
        }
        (None, None) => ForceCurvePostprocess::None,
        _ => {
            return Err("selected native clamp requires another target processing operation".into())
        }
    };
    let mut bindings = Vec::new();
    let mut reports = Vec::new();
    for (component, slot) in slots.iter().enumerate() {
        let binding = ForceCurveBinding {
            descriptor_offset: curve.descriptor_offset,
            component: if update.broadcast_first { 0 } else { component },
            target: *slot,
            clock: Some(ForceCurveClock::LifeRange {
                start: 0.0,
                end: 1.0,
            }),
            postprocess: Some(postprocess),
            value_scale: update.value_multiplier,
            value_bias: 0.0,
            policy: ForceCurveBakePolicy {
                maximum_absolute_error: 0.0,
                maximum_rms_error: 0.0,
                validation_samples: 513,
            },
        };
        let (_, report) =
            bake_force_curve_with_randomization(&curve.source, &binding, randomization)?;
        if !report.exact_representation_proven {
            return Err("source curve has no exact16 representation proof".into());
        }
        bindings.push(binding);
        reports.push(report);
    }
    Ok((bindings,Force54LoweredDomain {source_node_index:curve.source.node_index,
        domain:"modelScale".into(),
        source_descriptor:Some(curve.descriptor_offset),source_callback:update.callback_address,
        target_slots:slots.to_vec(),exact_representability_proven:true,
        native_evidence:format!("selected native callback {:?}; normalized age/life; exact16 structural proof and zero measured error; root/material/ownership domains separate",update.callback_address),
        curve_reports:reports}))
}

fn lower_model_scale(
    node: &Force54NodePlan,
    properties: &Force54ModelProperties,
) -> Result<
    (
        Vec<ForceConstantCurveBinding>,
        Vec<ForceCurveBinding>,
        Force54LoweredDomain,
    ),
    String,
> {
    let slots = [
        ForceCurveSlot::ScaleX,
        ForceCurveSlot::ScaleY,
        ForceCurveSlot::ScaleZ,
    ];
    match properties.selectors.scale {
        0 | 1 => {
            let selection = properties
                .scale_selection
                .as_ref()
                .ok_or("scale start/update selection is not recovered")?;
            if selection.update_callback.is_some() {
                return Err("selected scale derivative/physics mode needs target state lowering".into());
            }
            let dimensions = if properties.uniform_scale { 1 } else { 3 };
            if properties.scale.random_amplitude[..dimensions]
                .iter()
                .any(|value| *value != 0.0)
            {
                return Err("static scale has per-instance stochastic output".into());
            }
            let values = if properties.uniform_scale {
                [properties.scale.base[0]; 3]
            } else {
                properties.scale.base
            };
            let constants = slots
                .iter()
                .zip(values)
                .map(|(slot, value)| constant_curve(*slot, if value > 0.0 { value } else { 0.0 }))
                .collect();
            Ok((constants,Vec::new(),Force54LoweredDomain {source_node_index:node.node_index,domain:"modelScale".into(),
                source_descriptor:None,source_callback:Some(selection.initializer_callback),
                target_slots:slots.to_vec(),exact_representability_proven:true,
                native_evidence:if properties.selectors.scale == 0 {
                    "kind6 scale selector0;81424670 broadcastX/814246F0 vector; selected amplitudes zero; clampNonnegative; target sizeBase remains1".into()
                } else {
                    format!("kind6 scale selector1; static initializer{:08X}/null update after native f32 threshold test; selected amplitudes zero; source particle raw values preserved without unit normalization; initializer RNG draws{:?} and target world/parent/root calibration remain unproved",selection.initializer_callback,selection.static_initializer_rng_draws)
                },curve_reports:Vec::new()}))
        }
        2 => {
            let curve = node
                .curves
                .iter()
                .find(|curve| curve.descriptor_offset == 1608)
                .ok_or("selected scale descriptor1608 is absent")?;
            let update = curve
                .update
                .as_ref()
                .ok_or("scale native callback is not recovered")?;
            if update.output_offsets != [28, 32, 36]
                || update.clamp_min != Some(0.0)
                || update.clamp_max.is_some()
            {
                return Err(
                    "selected source scale output/clamp is not the direct scale domain".into(),
                );
            }
            let (bindings, report) = exact_direct_curve(curve, &slots, true)?;
            Ok((Vec::new(), bindings, report))
        }
        _ => Err("selected scale derivative/physics mode needs target state lowering".into()),
    }
}

fn lower_model_packet_tint(
    node: &Force54NodePlan,
    properties: &Force54ModelProperties,
    initialization_flags: [bool; 2],
) -> Result<(Vec<ForceConstantCurveBinding>, Force54LoweredDomain), String> {
    let routing = &properties.source_color_routing;
    if initialization_flags.iter().any(|flag| *flag) {
        return Err(
            "color initialization override flags require a separate native value proof".into(),
        );
    }
    if !routing.direct_rgb_writer_selected || !routing.direct_alpha_writer_selected {
        return Err("final RGB/alpha writer is not direct: parent weights or fragment variant select another native packet operation".into());
    }
    if routing.context_color_selector != 0 {
        return Err(
            "context color selector requires its native ownership/poststep lowering".into(),
        );
    }
    if properties.selectors.color != 0 || properties.selectors.alpha != 0 {
        return Err("active particle color/alpha requires per-sample byte quantization; control-point quantization is not an exact final tint curve".into());
    }
    if properties
        .color_rgb
        .random_amplitude
        .iter()
        .any(|value| *value != 0.0)
        || properties.alpha_random_amplitude != 0.0
        || properties.alpha_random_phase_window != 0
    {
        return Err(
            "constant source packet tint requires zero color/alpha randomness and phase".into(),
        );
    }
    let rgba = [
        properties.color_rgb.base[0],
        properties.color_rgb.base[1],
        properties.color_rgb.base[2],
        properties.alpha,
    ];
    if rgba.iter().any(|value| !(0.0..=1.0).contains(value)) {
        return Err(
            "constant color initialization is proved only for normalized finite source values"
                .into(),
        );
    }
    // Native zero-amplitude ordinary initializers preserve these normalized
    // values across both correlation branches. This does not implement RNG.
    let packet = pack_force_direct_color(rgba.map(f32::to_bits), ForceColorCpuControls::default())?;
    let slots = [
        ForceCurveSlot::ColorR,
        ForceCurveSlot::ColorG,
        ForceCurveSlot::ColorB,
        ForceCurveSlot::ColorA,
    ];
    let constants = slots
        .into_iter()
        .zip(packet.model_tint_bits)
        .map(|(slot, bits)| constant_curve(slot, f32::from_bits(bits)))
        .collect();
    Ok((constants, Force54LoweredDomain {
        source_node_index: node.node_index, domain: "modelPacketTint".into(), source_descriptor: None,
        source_callback: Some(0x81426E38), target_slots: slots.to_vec(), exact_representability_proven: true,
        native_evidence: format!("8142E4C8/8142E55C select direct81426E38/81426FB0; constant normalized ordinary init with zero amplitudes; source byte writes then814222E8 exact0x3B808081 packet expansion; packedRGBA={:?}; source CPU packet only, GPU/material/root domains remain separate", packet.packed_rgba),
        curve_reports: Vec::new(),
    }))
}

/// Populate real source node rules and scheduler/particle expansion from the
/// parsed bytes. Unsupported operations remain hard compiler diagnostics. This
/// never exports a preview or claims that assigning defaults closes a domain.
pub fn derive_force54_profile(
    bytes: &[u8],
    target_policy: &ForceEfxbnProfile,
    operations: &Force54TargetOperationPolicy,
) -> Result<Force54ProfileDerivation, String> {
    if !operations.time_scale.is_finite()
        || operations.time_scale <= 0.0
        || !operations.position_scale.is_finite()
        || operations.position_scale <= 0.0
        || operations.scale_evidence.trim().is_empty()
        || operations.lifecycle_evidence.trim().is_empty()
    {
        return Err(
            "Force54 target operations require finite positive scales and explicit evidence".into(),
        );
    }
    if !target_policy.node_rules.is_empty() || !target_policy.node_overrides.is_empty() {
        return Err("Force54 target policy must not replace native source node rules".into());
    }
    // Root runtime values are not reclassified as unused metadata by this source
    // profile. A future target runtime lowering must consume them explicitly.
    if !target_policy.root_metadata.is_empty() {
        return Err("Force54 ordered root runtime settings cannot be accepted as metadata".into());
    }
    let source = parse_force54_native_plan(bytes)?;
    let mut profile = target_policy.clone();
    let mut lowered_domains = Vec::new();
    for node in &source.nodes {
        let mut rule = ForceNodeLoweringRule {
            source_kind: node.node_kind,
            target_kind: Some(if node.node_kind == 0 {
                ForceTargetKind::Null
            } else {
                ForceTargetKind::Model
            }),
            disabled_target_kind: Some(ForceTargetKind::Null),
            native_evidence: "Force54 native source-plan derivation; reviewed per-domain gates"
                .into(),
            fields: Vec::new(),
            constant_curves: Vec::new(),
            curves: Vec::new(),
            static_uv_bindings: Vec::new(),
            emitter_expansion: None,
            texture_reference_field: None,
            model_reference_field: None,
            secondary_texture_reference_field: None,
            unsupported_features: Vec::new(),
        };
        if node.runtime_role == Force54NodeRuntimeRole::StructuralRoot {
            rule.target_kind = None;
            rule.disabled_target_kind = None;
            rule.native_evidence = STRUCTURAL_ROOT_EVIDENCE.into();
            // These are effect-engine operations, not an extra Group particle.
            // Keeping their errors on the structural rule prevents a caller
            // from converting omission of a sentinel into omission of a fade.
            rule.unsupported_features
                .push(ROOT_LIFECYCLE_REQUIREMENT.into());
            rule.unsupported_features
                .extend(source.effect_requirements.iter().cloned());
            profile.node_overrides.push(ForceNodeLoweringOverride {
                source_node_index: node.node_index,
                rule,
            });
            continue;
        }
        if let (Some(schedule), Some(life)) = (&node.schedule, &node.particle_lifetime) {
            let mut emitter_fields = vec![
                constant_field(
                    ForceTargetField::DelayEmit,
                    f64::from(schedule.delay.max(0)) * operations.time_scale,
                ),
                constant_field(
                    ForceTargetField::LifeTime,
                    f64::from(schedule.burst_duration) * operations.time_scale,
                ),
                constant_field(
                    ForceTargetField::Interval,
                    f64::from(schedule.interval) * operations.time_scale,
                ),
                constant_field(
                    ForceTargetField::NumEmit,
                    f64::from(schedule.particles_per_emission),
                ),
                constant_field(
                    ForceTargetField::ActionFlags,
                    f64::from(operations.emitter_action_flags),
                ),
                constant_field(
                    ForceTargetField::DeleteSettings,
                    f64::from(operations.emitter_delete_settings),
                ),
            ];
            if schedule.event_mode_raw != 0
                || schedule.continuous_periodic
                || schedule.burst_limit_raw != 1
            {
                rule.unsupported_features.push("Native event/continuous/multiple-burst scheduler needs equivalent target event/cycle lowering".into());
            }
            if schedule.delay_random_half_width != 0 || schedule.pause_random_extent != 0 {
                rule.unsupported_features.push("Native integer scheduler RNG needs an equivalent target distribution and state owner".into());
            }
            if schedule.particles_per_emission == 0
                || schedule.particles_per_emission_raw > u32::from(u16::MAX)
                || schedule.burst_duration <= 0
                || schedule.interval <= 0.0
            {
                rule.unsupported_features.push("Periodic source schedule exceeds the implemented positive finite one-burst domain".into());
            }
            // Pauses are not discarded: in the one-burst branch no later burst
            // reads the pause duration. Other branches are rejected above.
            if schedule.event_mode_raw == 0
                && schedule.burst_limit_raw == 1
                && !schedule.continuous_periodic
            {
                emitter_fields.push(constant_field(ForceTargetField::IntervalRandom, 0.0));
            }
            rule.emitter_expansion = Some(ForceEmitterExpansionRule {
                native_evidence: format!(
                    "{};{}",
                    schedule.native_evidence, operations.lifecycle_evidence
                ),
                fields: emitter_fields,
                constant_curves: Vec::new(),
            });
            let center = if life.center == 0 {
                life.native_zero_replacement
            } else {
                life.center
            };
            rule.fields.push(constant_field(
                ForceTargetField::LifeTime,
                f64::from(center) * operations.time_scale,
            ));
            rule.fields.push(constant_field(
                ForceTargetField::DeleteSettings,
                f64::from(operations.particle_delete_settings),
            ));
            let action = if life.wrap_age {
                operations.wrapped_particle_action_flags
            } else {
                Some(operations.particle_action_flags)
            };
            if let Some(action) = action {
                rule.fields.push(constant_field(
                    ForceTargetField::ActionFlags,
                    f64::from(action),
                ));
            } else {
                rule.unsupported_features.push(
                    "Native age wrapping lacks an equivalent target lifecycle mapping".into(),
                );
            }
            if life.center < 0 || life.center > i32::MAX / 10_000 || life.random_half_width != 0 {
                rule.unsupported_features.push("Native signed fixed-point/random particle lifetime needs equivalent target lowering".into());
            }
            if node.node_kind == 0 {
                rule.unsupported_features.push("Native group transform/property selectors and descendant-completion lifetime need target lowering".into());
            }
        } else {
            rule.unsupported_features.push(format!(
                "Native schedule/lifecycle source profile for kind {} is missing",
                node.node_kind
            ));
        }
        if let Some(properties) = &node.model_properties {
            if properties.alpha_random_phase_window != 0 {
                rule.unsupported_features.push(
                    "Native alpha random-phase window1296 needs per-instance target phase lowering"
                        .into(),
                );
            }
            rule.model_reference_field = Some(1184);
            rule.texture_reference_field = Some(1200);
            rule.secondary_texture_reference_field = Some(1216);
            let p = &properties.position;
            for (field, value) in [
                ForceTargetField::PositionX,
                ForceTargetField::PositionY,
                ForceTargetField::PositionZ,
            ]
            .into_iter()
            .zip(p.base)
            {
                rule.fields.push(constant_field(
                    field,
                    f64::from(value) * operations.position_scale,
                ));
            }
            for (field, value) in [
                ForceTargetField::RotationX,
                ForceTargetField::RotationY,
                ForceTargetField::RotationZ,
            ]
            .into_iter()
            .zip(properties.rotation_degrees.base)
            {
                rule.fields.push(constant_field(
                    field,
                    f64::from(value * NATIVE_RADIANS_PER_DEGREE),
                ));
            }
            match lower_model_scale(node, properties) {
                Ok((constants, curves, report)) => {
                    rule.constant_curves.extend(constants);
                    rule.curves.extend(curves);
                    if properties.selectors.scale == 1 {
                        rule.unsupported_features.push(format!(
                            "Native model scale selector1 selects static initialization and no update; initializer RNG still advances {} draws, and target world/parent/root scale calibration remains unproved",
                            properties.scale_selection.as_ref().and_then(|selection| selection.static_initializer_rng_draws).expect("lowered static scale selection")
                        ));
                    }
                    lowered_domains.push(report);
                }
                Err(error) => rule
                    .unsupported_features
                    .push(format!("Native model scale lowering: {error}")),
            }
            match lower_model_packet_tint(node, properties, source.initialization_flags) {
                Ok((constants, report)) => {
                    rule.constant_curves.extend(constants);
                    lowered_domains.push(report);
                }
                Err(error) => rule
                    .unsupported_features
                    .push(format!("Native model final packet tint lowering: {error}")),
            }
            // These are populated source operations, not accepted fallbacks.
            // Each differing selector, shape, space or stochastic callback must
            // be closed before the strict compiler can return a target bundle.
            rule.unsupported_features.extend([
                "Native selected position/rotation/color callbacks need integration, space and RNG correlation lowering".into(),
                "Native spawn-shape offset and parent transform modes need target coordinate/ownership lowering".into(),
                "Target Euler composition and particle/model UV/material use require explicit native equivalence".into(),
            ]);
        }
        for curve in &node.curves {
            if curve.activation.active != Some(true) {
                continue;
            }
            if curve.randomization.is_none() {
                rule.unsupported_features.push(format!(
                    "Native curve +{} randomization variant is unmapped",
                    curve.descriptor_offset
                ));
            }
            if curve
                .random_amplitude
                .iter()
                .any(|amplitude| *amplitude != 0.0)
            {
                rule.unsupported_features.push(format!("Native curve +{} per-instance {:?} randomness needs equivalent target state/distribution",curve.descriptor_offset,curve.randomization));
            }
            if curve
                .update
                .as_ref()
                .is_some_and(|binding| binding.integration.is_some())
            {
                rule.unsupported_features.push(format!("Native curve +{} integrates an output and needs equivalent target state updates",curve.descriptor_offset));
            }
        }
        profile.node_overrides.push(ForceNodeLoweringOverride {
            source_node_index: node.node_index,
            rule,
        });
    }
    Ok(Force54ProfileDerivation {
        source,
        profile,
        fully_lowered: false,
        lowered_domains,
    })
}

/// Ordinary VS2/OB compatibility export. This keeps the strict native plan and
/// all its unresolved requirements, but assigns existing target operations so
/// a playable candidate can be evaluated without a new runtime or shader.
/// `fully_lowered` remains false: seed correlation, root fades, strip geometry,
/// texture animation and platform render precision are not source-equivalent.
pub fn derive_force54_vs2_compatibility_profile(
    bytes: &[u8],
    target_policy: &ForceEfxbnProfile,
    operations: &Force54TargetOperationPolicy,
) -> Result<Force54ProfileDerivation, String> {
    let mut derivation = derive_force54_profile(bytes, target_policy, operations)?;
    let parsed = parse_ibmb(bytes)?;
    let render = parse_ibmb_render(bytes, &parsed)?;
    derivation.profile.name = format!("{}-vs2-compatibility", target_policy.name);
    derivation.profile.root_metadata = (0..parsed.root_parameters.entries.len())
        .map(|parameter_index| super::force_efxbn::ForceRootMetadataRule {
            parameter_index,
            native_evidence: "Explicit compatibility adaptation: retain source root values in the native plan; use ordinary VS2 owner lifecycle instead of Force engine culling/fade callbacks".into(),
        }).collect();
    derivation.profile.fragment_variants = (0..=2).map(|source_variant| {
        super::force_efxbn::ForceFragmentVariantRule {
            source_variant,
            target_blend_state: if source_variant == 2 { 2 } else { 1 },
            target_special_shader_type: 0,
            target_pass2_blend_type: 0,
            native_evidence: "Existing VS2 alpha/additive presets; Force variants1/2 share these RGB blend factors. Variant0, destination-alpha writes, alpha discard and platform packing remain explicit visual adaptations; no source shader is installed".into(),
        }
    }).collect();
    derivation.profile.depth_functions = vec![super::force_efxbn::ForceDepthRule {
        source_function: 1,
        target_z_test_enable: 1,
        native_evidence: "Force command4 LessEqual; ordinary VS2 depth-test enabled preset (no replacement renderer)".into(),
    }];
    derivation.profile.clockwise_cull_target = Some(1);
    derivation.profile.cull_native_evidence = Some("Existing VS2 back-face culling preset; source clockwise orientation requires target model winding and game observation".into());
    for item in &mut derivation.profile.node_overrides {
        let source = &derivation.source.nodes[item.source_node_index];
        let rule = &mut item.rule;
        if source.runtime_role == Force54NodeRuntimeRole::StructuralRoot {
            continue;
        }
        rule.native_evidence
            .push_str("; ordinary VS2 compatibility adaptation, not exact source parity");
        rule.target_kind = Some(match source.node_kind {
            0 | 9 => ForceTargetKind::Null,
            2 => ForceTargetKind::Billboard,
            6 => ForceTargetKind::Model,
            7 => ForceTargetKind::Strip,
            other => {
                return Err(format!(
                    "No ordinary VS2 compatibility primitive for Force kind {other}"
                ))
            }
        });
        // Preserve native field roles for every supported drawable kind.
        if let Some(node) = render
            .nodes
            .iter()
            .find(|n| n.node_index == source.node_index)
        {
            for reference in &node.resources {
                match reference.role {
                    ForceRenderResourceRole::Model => {
                        rule.model_reference_field = Some(reference.node_field_offset)
                    }
                    ForceRenderResourceRole::PrimaryTexture => {
                        rule.texture_reference_field = Some(reference.node_field_offset)
                    }
                    ForceRenderResourceRole::SecondaryTexture => {
                        rule.secondary_texture_reference_field = Some(reference.node_field_offset)
                    }
                }
            }
            if let Some(state) = &node.state {
                rule.unsupported_features.push(format!("Ordinary VS2 material/shader preset replaces Force fragment variant{}; RGB factors, target alpha discard/color scaling and destination-alpha policy do not constitute full material parity", state.fragment_variant));
            }
        }
        // Positive target lifetimes/intervals are required by the existing
        // emitter format. Keep the source values in the derivation evidence.
        if let Some(expansion) = &mut rule.emitter_expansion {
            for field in &mut expansion.fields {
                if let ForceScalarSource::Constant { value } = &mut field.source {
                    match field.target {
                        ForceTargetField::LifeTime => *value = value.max(operations.time_scale),
                        ForceTargetField::Interval => *value = value.max(operations.time_scale),
                        ForceTargetField::ActionFlags
                            if source
                                .schedule
                                .as_ref()
                                .is_some_and(|s| s.continuous_periodic) =>
                        {
                            *value = f64::from(operations.emitter_action_flags | 1)
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(life) = &source.particle_lifetime {
            let center = if life.center == 0 {
                life.native_zero_replacement
            } else {
                life.center
            }
            .max(1);
            if life.random_half_width != 0 {
                rule.fields.push(constant_field(
                    ForceTargetField::LifeTimeRandom,
                    f64::from(life.random_half_width.unsigned_abs()) / f64::from(center),
                ));
            }
        } else {
            // Rare quad/strip/modifier records do not yet have a recovered
            // scheduler schema. One ordinary particle is explicit adaptation.
            rule.fields.extend([
                constant_field(ForceTargetField::LifeTime, 60.0),
                constant_field(
                    ForceTargetField::DeleteSettings,
                    f64::from(operations.particle_delete_settings),
                ),
                constant_field(
                    ForceTargetField::ActionFlags,
                    f64::from(operations.particle_action_flags),
                ),
            ]);
            rule.unsupported_features.push("Source kind lacks a recovered scheduler/lifetime schema: emit one ordinary VS2 particle with60 target-frame lifetime; source curves remain normalized to this duration".into());
        }
        rule.constant_curves.clear();
        rule.curves.clear();
        // These are the standard common transform fields, recovered for model
        // particles. Unrecovered quad/strip properties retain target defaults.
        if let Some(properties) = &source.model_properties {
            let scale = if properties.uniform_scale {
                [properties.scale.base[0]; 3]
            } else {
                properties.scale.base
            };
            for (slot, value) in [
                ForceCurveSlot::ScaleX,
                ForceCurveSlot::ScaleY,
                ForceCurveSlot::ScaleZ,
            ]
            .into_iter()
            .zip(scale)
            {
                rule.constant_curves
                    .push(constant_curve(slot, value.max(0.0)));
            }
            // Preserve the native byte-write/packet-expansion proof when the
            // existing static direct-tint lowering admits this source node.
            // Active color curves keep the explicit compatibility path below.
            if let Ok((constants, _)) =
                lower_model_packet_tint(source, properties, derivation.source.initialization_flags)
            {
                rule.constant_curves.extend(constants);
            } else {
                for (slot, value) in [
                    ForceCurveSlot::ColorR,
                    ForceCurveSlot::ColorG,
                    ForceCurveSlot::ColorB,
                ]
                .into_iter()
                .zip(properties.color_rgb.base)
                {
                    rule.constant_curves
                        .push(constant_curve(slot, value.clamp(0.0, 1.0)));
                }
                rule.constant_curves.push(constant_curve(
                    ForceCurveSlot::ColorA,
                    properties.alpha.clamp(0.0, 1.0),
                ));
            }
            for (field, value) in [
                ForceTargetField::RotationRandomX,
                ForceTargetField::RotationRandomY,
                ForceTargetField::RotationRandomZ,
            ]
            .into_iter()
            .zip(properties.rotation_degrees.random_amplitude)
            {
                rule.fields.push(constant_field(
                    field,
                    f64::from(value.abs() * NATIVE_RADIANS_PER_DEGREE),
                ));
            }
            for (field, value) in [
                ForceTargetField::RotationSpeedX,
                ForceTargetField::RotationSpeedY,
                ForceTargetField::RotationSpeedZ,
            ]
            .into_iter()
            .zip(properties.angular_velocity_degrees.base)
            {
                rule.fields.push(constant_field(
                    field,
                    f64::from(value * NATIVE_RADIANS_PER_DEGREE) / operations.time_scale,
                ));
            }
            for (field, value) in [
                ForceTargetField::SizeRandomX,
                ForceTargetField::SizeRandomY,
                ForceTargetField::SizeRandomZ,
            ]
            .into_iter()
            .enumerate()
            .map(|(axis, field)| {
                let selected = if properties.uniform_scale { 0 } else { axis };
                let base = properties.scale.base[selected].abs();
                (
                    field,
                    if base > 0.0 {
                        properties.scale.random_amplitude[selected].abs() / base
                    } else {
                        0.0
                    },
                )
            }) {
                rule.fields.push(constant_field(field, f64::from(value)));
            }
            if properties.velocity.base.iter().any(|v| *v != 0.0)
                || properties.acceleration.base.iter().any(|v| *v != 0.0)
            {
                rule.unsupported_features.push("Native model velocity/acceleration are retained in the source plan; this compatibility profile retains spawn position and has no Force integration runtime".into());
            }
        }
        for curve in &source.curves {
            if curve.activation.active != Some(true) {
                continue;
            }
            let slots: &[ForceCurveSlot] = match (source.node_kind, curve.descriptor_offset) {
                (6, 1480) | (0, 592) | (7, 1456) | (2, 1680) => &[ForceCurveSlot::ColorA],
                (6, 1608) | (0, 688) | (2, 1808) => &[
                    ForceCurveSlot::ScaleX,
                    ForceCurveSlot::ScaleY,
                    ForceCurveSlot::ScaleZ,
                ],
                (6, 1640) | (2, 1840) => &[
                    ForceCurveSlot::ColorR,
                    ForceCurveSlot::ColorG,
                    ForceCurveSlot::ColorB,
                ],
                _ => continue,
            };
            let Some(update) = &curve.update else {
                continue;
            };
            let postprocess = match (update.clamp_min, update.clamp_max) {
                (Some(0.0), Some(1.0)) => ForceCurvePostprocess::ClampZeroOne,
                (Some(0.0), None) => ForceCurvePostprocess::ClampNonnegative,
                _ => ForceCurvePostprocess::None,
            };
            for (component, slot) in slots.iter().enumerate() {
                rule.constant_curves
                    .retain(|binding| binding.target as usize != *slot as usize);
                rule.curves.push(ForceCurveBinding {
                    descriptor_offset: curve.descriptor_offset,
                    component: if update.broadcast_first
                        || matches!(curve.source.data, ForceCurveData::Scalar { .. })
                    {
                        0
                    } else {
                        component
                    },
                    target: *slot,
                    clock: Some(if curve.source.native_clock == "constantZero" {
                        ForceCurveClock::Constant { time: 0.0 }
                    } else {
                        ForceCurveClock::LifeRange {
                            start: 0.0,
                            end: 1.0,
                        }
                    }),
                    postprocess: Some(postprocess),
                    value_scale: update.value_multiplier,
                    value_bias: 0.0,
                    policy: ForceCurveBakePolicy {
                        maximum_absolute_error: f32::MAX,
                        maximum_rms_error: f32::MAX,
                        validation_samples: 513,
                    },
                });
            }
            rule.unsupported_features.push(format!("Descriptor{} sampled into existing16-point VS2 channels; measured resampling error is reported, random curve amplitude uses authored center, source random-phase/corner variation is not reproduced", curve.descriptor_offset));
        }
    }
    Ok(derivation)
}

fn field<'a>(
    bytes: &'a [u8],
    node: &ForceIbmbNode,
    offset: usize,
    length: usize,
) -> Result<&'a [u8], String> {
    if offset
        .checked_add(length)
        .is_none_or(|end| end > node.record.length)
    {
        return Err(format!(
            "Force54 node {} kind {} field +{offset} exceeds source record",
            node.index, node.kind
        ));
    }
    let at = node
        .record
        .offset
        .checked_add(offset)
        .ok_or("Force54 field address overflow")?;
    bytes
        .get(
            at..at
                .checked_add(length)
                .ok_or("Force54 field extent overflow")?,
        )
        .ok_or_else(|| "Force54 source field exceeds file".into())
}

fn word(bytes: &[u8], node: &ForceIbmbNode, offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        field(bytes, node, offset, 4)?.try_into().expect("word"),
    ))
}

fn float(bytes: &[u8], node: &ForceIbmbNode, offset: usize) -> Result<f32, String> {
    let value = f32::from_bits(word(bytes, node, offset)?);
    if !value.is_finite() {
        return Err(format!(
            "Nonfinite Force54 node {} field +{offset}",
            node.index
        ));
    }
    Ok(value)
}

fn byte(bytes: &[u8], node: &ForceIbmbNode, offset: usize) -> Result<u8, String> {
    Ok(field(bytes, node, offset, 1)?[0])
}

fn vector(
    bytes: &[u8],
    node: &ForceIbmbNode,
    base: usize,
    amplitude: usize,
    evidence: &str,
) -> Result<Force54VectorProperty, String> {
    Ok(Force54VectorProperty {
        base_offset: base,
        random_amplitude_offset: amplitude,
        base: [
            float(bytes, node, base)?,
            float(bytes, node, base + 4)?,
            float(bytes, node, base + 8)?,
        ],
        random_amplitude: [
            float(bytes, node, amplitude)?,
            float(bytes, node, amplitude + 4)?,
            float(bytes, node, amplitude + 8)?,
        ],
        native_evidence: evidence.into(),
    })
}

fn schedule(
    bytes: &[u8],
    node: &ForceIbmbNode,
    body: &ForceEffectSpan,
    budget: &mut usize,
) -> Result<Force54EmissionSchedule, String> {
    let (base, flags, interval, mode, seed_mode, event_descriptor, evidence) = match node.kind {
        0 => (456, 442, 528, 564, 568, 576, "813E1E90;813E10AC;813E1634"),
        6 => (
            1252,
            1227,
            1348,
            1456,
            1460,
            1464,
            "81406268;81401810;8140106C;8140177C",
        ),
        _ => return Err("No native Force54 schedule profile for this node kind".into()),
    };
    let event_mode = word(bytes, node, mode)?;
    let event_count = word(bytes, node, event_descriptor)? as usize;
    *budget = budget
        .checked_sub(event_count)
        .ok_or("Force54 aggregate event budget exceeded")?;
    let link = node
        .body_links
        .iter()
        .find(|link| link.node_field_offset == event_descriptor + 8)
        .ok_or("Force54 source event pointer is missing")?;
    let mut events = Vec::new();
    if event_count > 0 {
        let start = link
            .target_offset
            .ok_or("Force54 nonempty event array has null source pointer")?;
        let length = event_count
            .checked_mul(20)
            .ok_or("Force54 event extent overflow")?;
        let end = start
            .checked_add(length)
            .ok_or("Force54 event address overflow")?;
        if start < body.offset || end > body.offset + body.length || end > bytes.len() {
            return Err("Force54 event array exceeds source body".into());
        }
        for index in 0..event_count {
            let at = start + index * 20;
            let read = |offset| {
                u32::from_le_bytes(
                    bytes[at + offset..at + offset + 4]
                        .try_into()
                        .expect("event word"),
                )
            };
            let count = f32::from_bits(read(12));
            let time = f32::from_bits(read(16));
            if !count.is_finite() || !time.is_finite() {
                return Err("Nonfinite Force54 emission event".into());
            }
            events.push(Force54EmissionEvent {
                source_record: ForceEffectSpan {
                    offset: at,
                    length: 20,
                },
                count_value: count,
                normalized_time: time,
                prefix_words: [read(0), read(4), read(8)],
            });
        }
    }
    let count = word(bytes, node, base + 20)?;
    Ok(Force54EmissionSchedule {
        source_base_offset: base,
        delay: word(bytes, node, base)? as i32,
        delay_random_half_width: word(bytes, node, base + 4)? as i32,
        particles_per_emission_raw: count,
        particles_per_emission: count as u16,
        burst_duration: word(bytes, node, base + 24)? as i32,
        burst_limit_raw: word(bytes, node, base + 28)?,
        pause_duration: word(bytes, node, base + 32)? as i32,
        pause_random_extent: word(bytes, node, base + 36)? as i32,
        interval: float(bytes, node, interval)?,
        continuous_periodic: byte(bytes, node, flags)? != 0,
        event_mode_raw: event_mode,
        continuous_events: byte(bytes, node, flags + 1)? != 0,
        event_loop_count: word(bytes, node, base + 40)? as i32,
        event_period: word(bytes, node, base + 8)? as i32,
        events,
        seed_mode: word(bytes, node, seed_mode)?,
        seed: word(bytes, node, base + 16)?,
        native_tick_scale: 10_000,
        native_evidence: evidence.into(),
    })
}

/// Read native source operations, independently of any target shader policy.
/// Unknown kinds and target gaps remain explicit in the returned plan.
pub fn parse_force54_native_plan(bytes: &[u8]) -> Result<Force54NativePlan, String> {
    let definition = parse_ibmb(bytes)?;
    let structural_root = validate_structural_root(&definition)?;
    let source_curves = parse_ibmb_curves(bytes, &definition)?;
    let initialization_flags = [bytes[78] == 1, bytes[79] == 1];
    let mut curve_census = Force54CurveCensus::default();
    let entries = &definition.root_parameters.entries;
    let root_settings = if entries.len() == 11 {
        let value = |index: usize| entries[index].value_low_u32;
        let duration = ((value(6) as i32).wrapping_add(1) as f32) * 0.5;
        // Values outside ARM's signed-conversion domain are not assigned a
        // Rust saturating cast that the source instruction may not share.
        if !duration.is_finite() || duration < i32::MIN as f32 || duration >= 2147483648.0 {
            return Err(
                "Force54 root fade duration exceeds native signed conversion domain".into(),
            );
        }
        Some(Force54RootSettings {
            source_parameter_count: 11,
            runtime_words_232_248: [value(0), value(1), value(2), value(3), value(4)],
            fade_enabled: value(5) != 0,
            fade_duration: duration as i32,
            alpha_fade: value(7) != 0,
            scale_fade: [value(8) != 0, value(9) != 0, value(10) != 0],
            native_evidence: "81335514:ordered11-entry consumer".into(),
        })
    } else {
        None
    };
    let mut event_budget = MAX_EVENTS;
    let mut nodes = Vec::with_capacity(definition.nodes.len());
    for node in &definition.nodes {
        let is_structural = node.index == structural_root;
        let mut plan = Force54NodePlan {
            node_index: node.index,
            node_kind: node.kind,
            parent: node.parent,
            source_record: node.record.clone(),
            runtime_role: if is_structural {
                Force54NodeRuntimeRole::StructuralRoot
            } else {
                Force54NodeRuntimeRole::Runtime
            },
            structural_source_record: if is_structural {
                Some(field(bytes, node, 0, node.record.length)?.to_vec())
            } else {
                None
            },
            unexecuted_source_curves: Vec::new(),
            schedule: None,
            particle_lifetime: None,
            model_properties: None,
            curves: Vec::new(),
            target_requirements: Vec::new(),
        };
        if is_structural {
            // Do not call a Group scheduler/selector/curve consumer for a node
            // that the original initializer never gives a runtime state.
            for curve in source_curves
                .curves
                .iter()
                .filter(|curve| curve.node_index == node.index)
            {
                curve_census.curves += 1;
                curve_census.keys += match &curve.data {
                    ForceCurveData::Scalar { keys } => keys.len(),
                    ForceCurveData::Vector3 { keys } => keys.len(),
                };
                curve_census.unexecuted_structural += 1;
                plan.unexecuted_source_curves.push(curve.clone());
            }
            nodes.push(plan);
            continue;
        }
        if matches!(node.kind, 0 | 6) {
            let schedule = schedule(bytes, node, &definition.body_region, &mut event_budget)?;
            let life = if node.kind == 0 { 464 } else { 1260 };
            let wrap = if node.kind == 0 { 441 } else { 1225 };
            let completion = if node.kind == 0 {
                Some(word(bytes, node, 504)?)
            } else {
                None
            };
            plan.particle_lifetime = Some(Force54ParticleLifetime {
                center: word(bytes, node, life)? as i32,
                random_half_width: word(bytes, node, life + 4)? as i32,
                wrap_age: byte(bytes, node, wrap)? != 0,
                extend_group_updates: completion.map(|mode| {
                    mode == 1 || schedule.continuous_periodic || schedule.continuous_events
                }),
                child_completion_mode: completion,
                native_zero_replacement: 1,
                native_tick_scale: 10_000,
                native_evidence: if node.kind == 0 {
                    "813E44B8;813E23DC"
                } else {
                    "8140695C;81401810"
                }
                .into(),
            });
            plan.schedule = Some(schedule);
            plan.target_requirements.push("Separate scheduler and per-particle target operations, including stop, age wrap and descendant completion".into());
        } else {
            plan.target_requirements.push(format!(
                "Native lifecycle/schedule source profile for kind {} is not yet implemented",
                node.kind
            ));
        }
        if node.kind == 6 {
            let scale_velocity = vector(bytes, node, 304, 320, "8142DAB0/8142DEF0:scale derivative selector operands")?;
            let scale_acceleration = vector(bytes, node, 336, 352, "8142DAB0/8142DEF0:scale derivative selector operands")?;
            let scale_selector = word(bytes, node, 1884)?;
            let scale_broadcast = byte(bytes, node, 1231)?;
            let inherited_scale_mode = word(bytes, node, 1332)?;
            let scale_selection = model_scale_selection(
                scale_selector, scale_broadcast, inherited_scale_mode,
                initialization_flags, &scale_velocity, &scale_acceleration,
            );
            plan.model_properties = Some(Force54ModelProperties {
                position: vector(bytes, node, 80, 96, "81425E10:runtime124+spawnShape600")?,
                velocity: vector(bytes, node, 112, 128, "81425E10:runtime140")?,
                acceleration: vector(bytes, node, 144, 160, "81425E10:runtime156")?,
                rotation_degrees: vector(
                    bytes,
                    node,
                    176,
                    192,
                    "81425614/81425718:runtime76;angleScaleBits0x3C8EFA35;8142DC88:selector",
                )?,
                angular_velocity_degrees: vector(
                    bytes,
                    node,
                    208,
                    224,
                    "81425718:runtime92;angleScaleBits0x3C8EFA35;81425B84:contextDelta8",
                )?,
                angular_acceleration_degrees: vector(
                    bytes,
                    node,
                    240,
                    256,
                    "81425718:runtime108;angleScaleBits0x3C8EFA35;81425B84:contextDelta8",
                )?,
                scale: vector(bytes, node, 272, 288, "814246F0:runtime28;clampNonnegative")?,
                scale_velocity,
                scale_acceleration,
                scale_selection,
                color_rgb: vector(
                    bytes,
                    node,
                    1008,
                    1024,
                    "8142691C;81426A0C:runtime176;correlation1232",
                )?,
                alpha: float(bytes, node, 1372)?,
                alpha_random_amplitude: float(bytes, node, 1376)?,
                alpha_random_phase_window: word(bytes, node, 1296)?,
                rng_seed_mode: word(bytes, node, 1460)?,
                rng_authored_seed: word(bytes, node, 1268)?,
                uniform_scale: scale_broadcast != 0
                    || (initialization_flags.iter().any(|flag| *flag)
                        && inherited_scale_mode == 1),
                selectors: Force54ModelSelectors {
                    position: word(bytes, node, 1536)?,
                    rotation: word(bytes, node, 1880)?,
                    scale: scale_selector,
                    color: word(bytes, node, 1888)?,
                    alpha: word(bytes, node, 1896)?,
                    color_random_selector: byte(bytes, node, 1232)?,
                },
                source_parent_transform_modes: [
                    word(bytes, node, 1440)?,
                    word(bytes, node, 1444)?,
                    word(bytes, node, 1448)?,
                ],
                source_color_routing: model_color_routing(bytes, node)?,
                static_position_adds_spawn_shape: true,
            });
            plan.target_requirements.push("Selected transform/property callbacks, source RNG correlation, spawn shape and parent-space policy".into());
            plan.target_requirements.push(
                "Explicit target model/material/shader/resource and vertex/UV/color mapping".into(),
            );
        } else if node.kind == 0 {
            plan.target_requirements.push(
                "Group 0 selected transform/color/fade property callbacks need a target operation"
                    .into(),
            );
        }
        for curve in source_curves
            .curves
            .iter()
            .filter(|curve| curve.node_index == node.index)
        {
            let update = force_curve_update_binding(bytes, &definition, curve)?;
            let activation = match update.as_ref() {
                Some(binding) => binding.activation.clone(),
                None => force_curve_activation(bytes, &definition, curve)?,
            };
            let randomization = force_curve_randomization(bytes, &definition, curve)?;
            let key_count = match &curve.data {
                ForceCurveData::Scalar { keys } => keys.len(),
                ForceCurveData::Vector3 { keys } => keys.len(),
            };
            curve_census.curves += 1;
            curve_census.keys += key_count;
            match activation.active {
                Some(false) => curve_census.inactive += 1,
                None => curve_census.activation_unknown += 1,
                Some(true) => {
                    curve_census.active += 1;
                    match randomization {
                        Some(ForceCurveRandomization::SharedPositive) => {
                            curve_census.active_shared_positive += 1
                        }
                        Some(ForceCurveRandomization::IndependentSymmetric) => {
                            curve_census.active_independent_symmetric += 1
                        }
                        None => curve_census.active_randomization_unknown += 1,
                    }
                    match update.as_ref() {
                        None => curve_census.active_update_unknown += 1,
                        Some(binding) => {
                            if binding
                                .clock
                                .as_ref()
                                .is_some_and(|clock| clock.zero_until_one_tick)
                            {
                                curve_census.active_clock_gated += 1;
                            }
                            if binding.integration.is_some() {
                                curve_census.active_integration += 1;
                            }
                        }
                    }
                }
            }
            plan.curves.push(Force54CurvePlan {
                source: curve.clone(),
                descriptor_offset: curve.descriptor_offset,
                keys_span: curve.keys_span.clone(),
                key_count,
                random_amplitude: curve.random_amplitude,
                activation,
                randomization,
                update,
            });
        }
        nodes.push(plan);
    }
    let mut requirements=vec![
        "Effect-wide root culling, clipping, disappearance and fade/axis flags need equivalent target lifecycle operations".into(),
        "Native header+80 engine lifetime and engine+104/+108 age gate need equivalent target lifecycle operations".into(),
        "Source/target update cadence and authored-clock relation require explicit equivalence".into(),
    ];
    if root_settings.is_none() {
        requirements.push("Native ordered root consumer requires exactly 11 entries; no replacement schema was inferred".into());
    }
    Ok(Force54NativePlan {
        root_settings,
        engine_lifetime: Force54EngineLifetime {
            header_word_80: definition.header_words[20],
            runtime_word_104: definition.header_words[20].wrapping_mul(10_000),
            native_tick_scale: 10_000,
            native_evidence: "8133D83A reads IBMB header+80;8133DB4A MUL10000 stores engine+104;8133E0F2 gates engine age+108".into(),
        },
        nodes,
        initialization_flags,
        normal_wrapper_clock:Force54NormalWrapperClock {delta_per_invocation:2.0,scale:1.0,wall_frequency_proven:false,
            native_evidence:"81336FA0 writes delta0x40000000 and scale1;8133ABC0 forwards ctx+8 delta,ctx+12 scale; normal wall invocation frequency unmeasured".into()},
        curve_census,
        effect_requirements: requirements,
        native_plan_complete: false,
        target_parity_proven: false,
    })
}

fn validate_structural_root(definition: &ForceIbmb) -> Result<usize, String> {
    // parse_ibmb already validates the serialized 0x54/0x41 file profile.
    // This additional entry-path contract is deliberately stricter than simply
    // assuming that every root or every kind0 record is structural.
    let root = definition
        .nodes
        .first()
        .ok_or("Force54 native entry has no structural root")?;
    if definition.header_words.get(1) != Some(&0x54)
        || root.index != 0
        || root.parent.is_some()
        || root.record.offset != 96
        || root.kind != 0
        || definition
            .nodes
            .iter()
            .filter(|node| node.parent.is_none())
            .count()
            != 1
    {
        return Err("Force54 native entry requires one kind0 structural root at file+96, index0, parentNone".into());
    }
    Ok(root.index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_duration_uses_native_signed_rounding() {
        let convert = |v: i32| ((v.wrapping_add(1) as f32) * 0.5) as i32;
        assert_eq!(convert(16), 8);
        assert_eq!(convert(45), 23);
        assert_eq!(convert(0), 0);
        assert_eq!(convert(-2), 0);
    }

    #[test]
    fn real_source_schedule_root_and_populated_profile_keep_semantic_gates() {
        use super::super::force_container::ForceArchive;
        use super::super::force_effect_resources::{
            ForceBr3mMapping, ForceColorByteOrder, ForceTextureColorSpace, ForceUvPolicy,
        };
        let directory = std::env::var_os("FORCE_NZ_SOURCE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("D:/vita3k/gundam解包"));
        let path = directory.join("data_01.00/files/85pack/chr/pack_chr_80boss_39nzng_1.fhm");
        if !path.is_file() {
            assert!(
                std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
                "Required Force fixture absent: {}",
                path.display()
            );
            return;
        }
        let stored = std::fs::read(path).unwrap();
        let archive = ForceArchive::parse(&stored).unwrap();
        let bytes = archive.member_bytes(&[9, 14]).unwrap();
        let plan = parse_force54_native_plan(bytes).unwrap();
        let root = plan.root_settings.as_ref().unwrap();
        assert_eq!(root.runtime_words_232_248[1], 30.0_f32.to_bits());
        assert!(root.fade_enabled);
        assert_eq!(root.fade_duration, 23);
        assert_eq!(root.scale_fade, [false; 3]);
        let model = &plan.nodes[1];
        let schedule = model.schedule.as_ref().unwrap();
        assert_eq!(
            (
                schedule.delay,
                schedule.burst_duration,
                schedule.burst_limit_raw
            ),
            (0, 6, 1)
        );
        assert_eq!(
            (schedule.particles_per_emission, schedule.interval),
            (1, 6.0)
        );
        let life = model.particle_lifetime.as_ref().unwrap();
        assert_eq!((life.center, life.random_half_width), (42, 3));
        assert!(!life.wrap_age);
        assert_eq!(
            plan.nodes[0].runtime_role,
            Force54NodeRuntimeRole::StructuralRoot
        );
        assert!(plan.nodes[0].particle_lifetime.is_none());
        assert!(plan.nodes[0].schedule.is_none());
        let target = ForceEfxbnProfile {
            name: "test_source_plan_not_target_parity".into(),
            node_rules: Vec::new(),
            node_overrides: Vec::new(),
            root_metadata: Vec::new(),
            resource_prefix: "force_profile_test".into(),
            texture_color_space: ForceTextureColorSpace::Linear,
            model_mapping: ForceBr3mMapping {
                color_order: ForceColorByteOrder::Rgba,
                uv_policy: ForceUvPolicy::Preserve,
                material_label: "test".into(),
            },
            fragment_variants: Vec::new(),
            depth_functions: Vec::new(),
            clockwise_cull_target: None,
            cull_native_evidence: None,
        };
        let operations = Force54TargetOperationPolicy {
            time_scale: 1.0,
            position_scale: 1.0,
            scale_evidence: "synthetic test choice, not native target equivalence".into(),
            emitter_action_flags: 0,
            emitter_delete_settings: 0,
            particle_action_flags: 0,
            particle_delete_settings: 1,
            wrapped_particle_action_flags: None,
            lifecycle_evidence: "synthetic test policy, not native target equivalence".into(),
        };
        let derived = derive_force54_profile(bytes, &target, &operations).unwrap();
        assert_eq!(derived.profile.node_overrides.len(), 2);
        assert!(derived.profile.node_overrides[0]
            .rule
            .emitter_expansion
            .is_none());
        assert!(derived.profile.node_overrides[0].rule.target_kind.is_none());
        assert!(derived.profile.node_overrides[1]
            .rule
            .emitter_expansion
            .is_some());
        assert!(!derived.fully_lowered);
        let error = super::super::force_efxbn::convert_force_ibmb_to_efxbn(
            bytes,
            "native_profile_contract",
            &derived.profile,
            &[],
        )
        .unwrap_err();
        assert!(error
            .issues
            .iter()
            .any(|issue| issue.feature.contains("Ordered root runtime")));
        assert!(error.issues.iter().any(|issue| issue
            .feature
            .contains("fixed-point/random particle lifetime")));
    }
}
