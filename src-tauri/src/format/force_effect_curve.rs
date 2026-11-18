//! Native EXVS-Force curve readers and arithmetic for EXVS Mod Project.
//!
//! Evidence: original ARM consumers 813E5168 (vector3), 814229F8 (scalar),
//! and their node callbacks. Source addresses identify evidence, never unit IDs.
//! These readers do not claim an EFXBN renderer or a complete emitter simulator.

use serde::Serialize;

use super::force_effect::{ForceEffectSpan, ForceIbmb};

const MAX_INPUT: usize = 64 * 1024 * 1024;
const MAX_CURVES: usize = 16_384;
const MAX_KEYS: usize = 131_072;
const NATIVE_EPSILON: f32 = f32::from_bits(0x3586_37bd);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceScalarKey {
    pub interpolation: u32,
    pub out_tangent: f32,
    pub in_tangent: f32,
    pub value: f32,
    pub time: f32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceVectorKey {
    pub interpolation: [u32; 3],
    pub out_tangent: [f32; 3],
    pub in_tangent: [f32; 3],
    pub value: [f32; 3],
    pub time: f32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForceCurveData {
    Scalar { keys: Vec<ForceScalarKey> },
    Vector3 { keys: Vec<ForceVectorKey> },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurve {
    pub node_index: usize,
    pub node_kind: u32,
    /// Relative to the owning node, rather than the file or body section.
    pub descriptor_offset: usize,
    pub keys_span: ForceEffectSpan,
    pub data: ForceCurveData,
    pub random_amplitude: [f32; 3],
    pub native_consumer: String,
    pub runtime_output_offset: Option<usize>,
    /// The evaluator receives the native input time. This describes its caller.
    pub native_clock: String,
    /// Callback postprocessing is separate from the curve arithmetic.
    pub postprocess: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveUnclassifiedLink {
    pub node_index: usize,
    pub node_kind: u32,
    pub pointer_field_offset: usize,
    pub target_offset: usize,
    pub preceding_words: [u32; 2],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceIbmbCurves {
    pub curves: Vec<ForceCurve>,
    pub flipbooks: Vec<ForceFlipbook>,
    pub unclassified_links: Vec<ForceCurveUnclassifiedLink>,
    pub key_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFlipbookFrame {
    pub record: ForceEffectSpan,
    /// Multiplied by the owning node's integer base duration by the runtime.
    pub duration_units: i32,
    /// Four native float parameters. Texture-coordinate interpretation belongs
    /// to the renderer binding; the timing consumer does not name these lanes.
    pub coordinate_values: [f32; 4],
    pub raw_words: [u32; 5],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFlipbook {
    pub node_index: usize,
    pub node_kind: u32,
    pub descriptor_offset: usize,
    pub loop_flag: i16,
    pub random_frame: bool,
    pub base_duration: i32,
    pub initial_random_window: i32,
    pub stored_total_duration_units: i32,
    pub mirror_modes: [u32; 2],
    pub frames: Vec<ForceFlipbookFrame>,
    pub native_evidence: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFlipbookState {
    pub frame_index: i32,
    pub remaining: f32,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceFlipbookUvTransform {
    pub offset: [f32; 2],
    pub scale: [f32; 2],
}

/// Native UV affine rectangle from 8142CC60 (model) and 81483110 (ribbon).
/// Mirroring moves the origin by the old extent and negates that extent.
/// The caller provides resolved mirror flags; mode 2 needs native RNG context.
pub fn force_flipbook_uv_transform(track: &ForceFlipbook, frame_index: usize, mirror: [bool; 2]) -> Result<ForceFlipbookUvTransform, String> {
    let frame = track.frames.get(frame_index).ok_or("Flipbook UV frame index out of range")?;
    let values = frame.coordinate_values;
    if values.iter().any(|value| !value.is_finite()) { return Err("Non-finite flipbook UV rectangle".to_owned()); }
    let mut result = ForceFlipbookUvTransform { offset: [values[0], values[1]], scale: [values[2], values[3]] };
    for (axis, mirrored) in mirror.iter().enumerate() {
        if *mirrored {
            result.offset[axis] += result.scale[axis];
            result.scale[axis] = -result.scale[axis];
        }
    }
    if result.offset.iter().any(|value| !value.is_finite()) { return Err("Flipbook UV origin overflow".to_owned()); }
    Ok(result)
}

/// Advance an already initialized native flipbook. The caller supplies the
/// runtime's delta and xorshift128 state. Excessive native while-loop work is a
/// diagnostic error; it never silently chooses another frame or seed.
pub fn advance_force_flipbook(track: &ForceFlipbook, state: &mut ForceFlipbookState, delta: f32, random_state: &mut [u32; 4]) -> Result<(), String> {
    if !delta.is_finite() || delta < 0.0 || !state.remaining.is_finite() || track.frames.is_empty() || track.frames.len() > 16_384 || track.base_duration <= 0 {
        return Err("Invalid Force flipbook state/timing".to_owned());
    }
    if state.frame_index < 0 || state.frame_index as usize >= track.frames.len() {
        return Err("Force flipbook frame index out of range".to_owned());
    }
    let mut next = *state;
    let mut random = *random_state;
    next.remaining -= delta;
    if !next.remaining.is_finite() { return Err("Force flipbook remaining time overflow".to_owned()); }
    let mut transitions = 0;
    while next.remaining <= 0.0 {
        if transitions >= 4096 { return Err("Force flipbook transition budget exceeded".to_owned()); }
        transitions += 1;
        if track.random_frame {
            let t = random[0] ^ random[0].wrapping_shl(11);
            let w = random[3] ^ (random[3] >> 19) ^ t ^ (t >> 8);
            random = [random[1], random[2], random[3], w];
            next.frame_index = (w % track.frames.len() as u32) as i32;
        } else {
            next.frame_index += 1;
            if next.frame_index as usize >= track.frames.len() {
                next.frame_index = if track.loop_flag != 0 { 0 } else { track.frames.len() as i32 - 1 };
            }
        }
        let duration = track.frames[next.frame_index as usize].duration_units.checked_mul(track.base_duration)
            .filter(|value| *value > 0).ok_or("Invalid Force flipbook duration product")?;
        let remaining = next.remaining + duration as f32;
        if !remaining.is_finite() || remaining <= next.remaining {
            return Err("Force flipbook duration cannot advance native f32 clock".to_owned());
        }
        next.remaining = remaining;
    }
    *state = next;
    *random_state = random;
    Ok(())
}

/// Addresses are explicit because the original runtime derives endpoint random
/// values from (key runtime address + particle runtime address), with u32 wrap.
/// `time` is the native curve function's input, not a target frame number.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveEvaluationContext {
    pub time: f32,
    pub particle_address: u32,
    pub file_address: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceCurveRandomization {
    /// Original 813E5168/814229F8: one symmetric random value per component.
    IndependentSymmetric,
    /// Original 813E5824: one shared positive random fraction for all RGB lanes.
    SharedPositive,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveUpdateClock {
    pub lifetime_field: Option<usize>,
    pub age_field: Option<usize>,
    pub phase_field: Option<usize>,
    /// Certain selected callbacks pass zero through the first authored tick.
    pub zero_until_one_tick: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveIntegration {
    pub value_field: usize,
    pub destination_field: usize,
    pub direction_field: Option<usize>,
    pub delta_context_field: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveUpdateBinding {
    pub activation: ForceCurveActivation,
    /// Source header bytes 78/79 are compared with 1 by 8133DB4A, then stored
    /// in INITIALIZATION context bytes 79/80 before callback selection.
    pub initialization_flags: [bool; 2],
    pub callback_address: Option<u32>,
    pub clock: Option<ForceCurveUpdateClock>,
    pub randomization: Option<ForceCurveRandomization>,
    pub output_offsets: Vec<usize>,
    pub retained_alpha_offsets: Vec<usize>,
    pub broadcast_first: bool,
    pub value_multiplier: f32,
    pub clamp_min: Option<f32>,
    pub clamp_max: Option<f32>,
    pub integration: Option<ForceCurveIntegration>,
}

/// Exact original callback arithmetic; this intentionally differs slightly
/// from a mathematical PI/180 constant.
pub const FORCE_NATIVE_DEG_TO_RAD: f32 = f32::from_bits(1_016_003_125);

/// Typed clock definitions for recovered callback entries. Unmapped entries
/// remain None instead of receiving a generic normalized-lifetime assumption.
pub fn force_curve_clock_for_callback(callback_address: u32) -> Option<ForceCurveUpdateClock> {
    let callback = callback_address & !1;
    let (lifetime, age, phase, gated) = match callback {
        0x813F0070 | 0x813F0184 => (Some(184), Some(188), None, true),
        0x813F010C | 0x813F0230 | 0x813F1D20 | 0x813F1DDC => (Some(184), Some(188), None, false),
        0x813F2144 => (Some(184), Some(188), Some(380), false),
        0x8144021C | 0x81440328 | 0x8142506C | 0x81425178 | 0x81425C08 | 0x814266EC | 0x81426828 => {
            (Some(12), Some(16), None, true)
        }
        0x814402B4 | 0x814403D0 | 0x81425104 | 0x81425220 | 0x81425C8C | 0x8142679C | 0x814268B4
        | 0x81426CC8 | 0x81426D80 | 0x8142A244 | 0x8142A270 | 0x81454688
        | 0x81453E9C | 0x81464C14 => (Some(12), Some(16), None, false),
        0x814272D0 | 0x81465C4C | 0x8147E444 => (Some(12), Some(16), Some(172), false),
        0x8142A340 | 0x8142B808 | 0x81468CDC | 0x8146A1A4 => (None, None, None, false),
        _ => return None,
    };
    Some(ForceCurveUpdateClock {
        lifetime_field: lifetime,
        age_field: age,
        phase_field: phase,
        zero_until_one_tick: gated,
    })
}

/// Construct the curve consumer's time from the actual native runtime fields.
/// This does not assert a wall-clock FPS conversion: age/life use fixed-point
/// authored ticks, and normal external delta provenance is a separate binding.
pub fn force_curve_clock_input(clock: &ForceCurveUpdateClock, runtime: &[u8]) -> Result<f32, String> {
    let (Some(lifetime_field), Some(age_field)) = (clock.lifetime_field, clock.age_field) else {
        if clock.lifetime_field.is_none() && clock.age_field.is_none() && clock.phase_field.is_none() && !clock.zero_until_one_tick {
            return Ok(0.0);
        }
        return Err("Incomplete native curve clock definition".to_owned());
    };
    if clock.zero_until_one_tick && clock.phase_field.is_some() {
        return Err("Unproven gated-plus-phase native clock combination".to_owned());
    }
    let lifetime = word(runtime, lifetime_field)? as i32;
    let age = word(runtime, age_field)? as i32;
    if lifetime <= 0 { return Err("Native curve lifetime must be positive".to_owned()); }
    let age_float = age as f32;
    let mut time = if clock.zero_until_one_tick && age_float * 0.0001 <= 1.0 {
        0.0
    } else {
        age_float / lifetime as f32
    };
    if let Some(field) = clock.phase_field { time += float(runtime, field)?; }
    if !time.is_finite() { return Err("Native curve clock overflow".to_owned()); }
    Ok(time)
}

/// Resolve the callbacks and postprocessing proved for all 16 descriptor
/// profiles present in the current source fixture. This is a native-format
/// join, not a character/effect-name switch. Other profiles remain explicit.
pub fn force_curve_update_binding(bytes: &[u8], ibmb: &ForceIbmb, curve: &ForceCurve) -> Result<Option<ForceCurveUpdateBinding>, String> {
    let activation = force_curve_activation(bytes, ibmb, curve)?;
    let node = ibmb.nodes.get(curve.node_index).ok_or("Curve binding node is out of range")?;
    let initialization_flags = [checked_slice(bytes, 78, 1)?[0] == 1, checked_slice(bytes, 79, 1)?[0] == 1];
    let inherited = initialization_flags[0] || initialization_flags[1];
    let source_byte = |offset: usize| -> Result<bool, String> {
        if offset >= node.record.length { return Err("Native curve binding byte exceeds node record".to_owned()); }
        Ok(checked_slice(bytes, node.record.offset + offset, 1)?[0] != 0)
    };
    let source_word = |offset: usize| -> Result<u32, String> {
        if offset.checked_add(4).filter(|end| *end <= node.record.length).is_none() {
            return Err("Native curve binding word exceeds node record".to_owned());
        }
        word(bytes, node.record.offset + offset)
    };
    let mut result = ForceCurveUpdateBinding {
        activation, initialization_flags, callback_address: None, clock: None,
        randomization: force_curve_randomization(bytes, ibmb, curve)?, output_offsets: Vec::new(),
        retained_alpha_offsets: Vec::new(), broadcast_first: false, value_multiplier: 1.0,
        clamp_min: None, clamp_max: None, integration: None,
    };
    if result.activation.active != Some(true) { return Ok(Some(result)); }
    let callback = match (curve.node_kind, curve.descriptor_offset) {
        (0, 592) => { result.output_offsets = vec![396]; result.clamp_min = Some(0.0); result.clamp_max = Some(1.0); 0x813F2144 }
        (0, 688) => {
            result.output_offsets = vec![200, 204, 208]; result.clamp_min = Some(0.0);
            result.broadcast_first = source_byte(446)?;
            match (result.broadcast_first, inherited) {
                (true, true) => 0x813F0070, (true, false) => 0x813F010C,
                (false, true) => 0x813F0184, (false, false) => 0x813F0230,
            }
        }
        (2, 1680) => { result.output_offsets = vec![188, 204, 220, 236]; result.clamp_min = Some(0.0); result.clamp_max = Some(1.0); 0x81465C4C }
        (2, 1808) | (6, 1608) => {
            let kind6 = curve.node_kind == 6;
            result.output_offsets = vec![28, 32, 36]; result.clamp_min = Some(0.0);
            result.broadcast_first = source_byte(if kind6 { 1231 } else { 1439 })?
                || (inherited && source_word(if kind6 { 1332 } else { 1540 })? == 1);
            match (kind6, result.broadcast_first, inherited) {
                (true, true, true) => 0x8142506C, (true, true, false) => 0x81425104,
                (true, false, true) => 0x81425178, (true, false, false) => 0x81425220,
                (false, true, true) => 0x8144021C, (false, true, false) => 0x814402B4,
                (false, false, true) => 0x81440328, (false, false, false) => 0x814403D0,
            }
        }
        (2, descriptor @ (1840 | 1856 | 1872 | 1888)) => {
            result.clamp_min = Some(0.0); result.clamp_max = Some(1.0);
            if source_byte(1440)? {
                result.output_offsets = vec![176, 180, 184, 192, 196, 200, 208, 212, 216, 224, 228, 232];
                result.retained_alpha_offsets = vec![188, 204, 220, 236];
                if source_byte(1441)? { 0x81453E9C } else { 0x81454688 }
            } else {
                let output = match descriptor { 1840 => 176, 1856 => 224, 1872 => 192, _ => 208 };
                result.output_offsets = vec![output, output + 4, output + 8];
                result.retained_alpha_offsets = vec![output + 12];
                // Correct addresses returned by 8146CE64. Alternate generated
                // color arithmetic is separately gated by randomization None.
                let mask = ((source_byte(1441)? as usize) << 3) | ((source_byte(1442)? as usize) << 2)
                    | ((source_byte(1443)? as usize) << 1) | source_byte(1444)? as usize;
                const CALLBACKS: [u32; 16] = [0x81464C14, 0x814638B0, 0x81464264, 0x81462820,
                    0x81461E80, 0x8145FD60, 0x81460DEC, 0x8145E5D4, 0x8145DC3C, 0x8145BB18,
                    0x8145CBA8, 0x8145A380, 0x814592F4, 0x81456460, 0x81457BCC, 0x814547A0];
                CALLBACKS[mask]
            }
        }
        (6, 1480) | (7, 1456) => {
            result.output_offsets = if curve.node_kind == 6 { vec![188] } else { vec![188, 204] };
            result.clamp_min = Some(0.0); result.clamp_max = Some(1.0);
            if curve.node_kind == 6 { 0x814272D0 } else { 0x8147E444 }
        }
        (6, 1560) => {
            let direction = source_byte(1230)? && source_word(1528)? != 0;
            result.output_offsets = vec![140, 144, 148];
            result.integration = Some(ForceCurveIntegration { value_field: 140, destination_field: 124,
                direction_field: if direction { Some(616) } else { None }, delta_context_field: 8 });
            match (direction, inherited) { (true, true) => 0x814266EC, (true, false) => 0x8142679C,
                (false, true) => 0x81426828, (false, false) => 0x814268B4 }
        }
        (6, 1576) => {
            result.output_offsets = vec![76, 80, 84]; result.value_multiplier = FORCE_NATIVE_DEG_TO_RAD;
            if inherited { 0x81425C08 } else { 0x81425C8C }
        }
        (6, 1640) => {
            result.output_offsets = vec![176, 180, 184]; result.retained_alpha_offsets = vec![188];
            result.clamp_min = Some(0.0); result.clamp_max = Some(1.0);
            if source_byte(1232)? { 0x81426CC8 } else { 0x81426D80 }
        }
        (6, 1672) => { result.output_offsets = vec![316, 320, 324]; 0x8142A244 }
        (6, 1688) => {
            result.output_offsets = vec![332, 336, 340];
            result.integration = Some(ForceCurveIntegration { value_field: 332, destination_field: 316,
                direction_field: None, delta_context_field: 8 }); 0x8142A270
        }
        _ => return Ok(None),
    };
    result.callback_address = Some(callback);
    result.clock = force_curve_clock_for_callback(callback);
    Ok(Some(result))
}

/// Resolve the actual curve arithmetic variant from the owning native node.
/// This is separate from activation, clock construction and callback output.
pub fn force_curve_randomization(bytes: &[u8], ibmb: &ForceIbmb, curve: &ForceCurve) -> Result<Option<ForceCurveRandomization>, String> {
    let node = ibmb.nodes.get(curve.node_index).ok_or("Curve randomization node is out of range")?;
    if bytes.len() != ibmb.file_size || node.index != curve.node_index || node.kind != curve.node_kind {
        return Err("Curve randomization source/node mismatch".to_owned());
    }
    let flag = match (curve.node_kind, curve.descriptor_offset) {
        (0, 720) => Some((447, true)),
        (6, 1640) => Some((1232, true)),
        // Generated per-corner variants inline their alternate arithmetic.
        // Independent branches are proven; alternate branches stay explicit.
        (2, 1840) => Some((1441, false)),
        (2, 1856) => Some((1442, false)),
        (2, 1872) => Some((1443, false)),
        (2, 1888) => Some((1444, false)),
        (7, 1616 | 1632) => return Ok(None),
        _ => None,
    };
    if let Some((offset, alternate_proven)) = flag {
        if offset >= node.record.length { return Err("Color randomization flag exceeds node record".to_owned()); }
        if checked_slice(bytes, node.record.offset + offset, 1)?[0] != 0 {
            return Ok(if alternate_proven { Some(ForceCurveRandomization::SharedPositive) } else { None });
        }
    }
    Ok(Some(ForceCurveRandomization::IndependentSymmetric))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceCurveActivation {
    /// None means the selected native callback needs more branch evidence.
    pub active: Option<bool>,
    pub selector_field_offset: Option<usize>,
    pub selector_value: Option<u32>,
    pub native_evidence: String,
}

/// Inspect the native callback selector, rather than treating every non-null
/// serialized key array as active. Unsupported selection is explicitly unknown.
pub fn force_curve_activation(bytes: &[u8], ibmb: &ForceIbmb, curve: &ForceCurve) -> Result<ForceCurveActivation, String> {
    let node = ibmb.nodes.get(curve.node_index).ok_or("Curve node index is out of range")?;
    if node.index != curve.node_index || node.kind != curve.node_kind || bytes.len() != ibmb.file_size {
        return Err("Curve activation source/node mismatch".to_owned());
    }
    if curve.node_kind == 2 && matches!(curve.descriptor_offset, 1840 | 1856 | 1872 | 1888) {
        if node.record.length < 2156 { return Err("Corner color selector exceeds node record".to_owned()); }
        let value = word(bytes, node.record.offset + 2152)?;
        if value > 1 { return Err(format!("Unsupported native corner color mode {value}")); }
        let uniform = checked_slice(bytes, node.record.offset + 1440, 1)?[0] != 0;
        return Ok(ForceCurveActivation {
            active: Some(value == 1 && (curve.descriptor_offset == 1840 || !uniform)),
            selector_field_offset: Some(2152), selector_value: Some(value),
            native_evidence: "8146CE64:mode1;byte1440Uniform;81454688BroadcastsDescriptor1840".to_owned(),
        });
    }
    let selection = match (curve.node_kind, curve.descriptor_offset) {
        (0, 592) => Some((748, 1, "813F2EF0")),
        (0, 624) => Some((616, 2, "813F2CF0")),
        (0, 640) => Some((616, 3, "813F2CF0")),
        (0, 656) => Some((736, 2, "813F2B88")),
        (0, 672) => Some((736, 3, "813F2B88")),
        (0, 688) => Some((740, 2, "813F297C")),
        (0, 704) => Some((740, 3, "813F297C")),
        (0, 720) => Some((744, 1, "813F2F10")),
        (6, 1480) => Some((1896, 1, "8142E478")),
        (6, 1496) => Some((2004, 2, "8142F194")),
        (6, 1512) => Some((2024, 2, "8142F57C")),
        (6, 1544) => Some((1536, 2, "8142E278")),
        (6, 1560) => Some((1536, 3, "8142E278")),
        (6, 1576) => Some((1880, 2, "8142E110")),
        (6, 1592) => Some((1880, 3, "8142E110")),
        (6, 1608) => Some((1884, 2, "8142DEF0")),
        (6, 1624) => Some((1884, 3, "8142DEF0")),
        (6, 1640) => Some((1888, 1, "8142E498")),
        (6, 1656) => Some((2000, 2, "8142F1B8")),
        (6, 1672) => Some((2008, 2, "8142F070")),
        (6, 1688) => Some((2008, 3, "8142F070")),
        (6, 1704) => Some((2012, 2, "8142EF4C")),
        (6, 1720) => Some((2012, 3, "8142EF4C")),
        (6, 1736) => Some((2016, 2, "8142EE28")),
        (6, 1752) => Some((2016, 3, "8142EE28")),
        (6, 1768) => Some((2020, 2, "8142F5A0")),
        (6, 1784) => Some((2036, 2, "8142F210")),
        (6, 1800) => Some((2036, 3, "8142F210")),
        (6, 1816) => Some((2032, 2, "8142F334")),
        (6, 1832) => Some((2032, 3, "8142F334")),
        (6, 1848) => Some((2028, 2, "8142F458")),
        (6, 1864) => Some((2028, 3, "8142F458")),
        (7, 1456) => Some((1888, 1, "81484E94")),
        (2, 1680) => Some((2160, 1, "8146CE44")),
        (2, 1696) => Some((2268, 2, "8146F33C")),
        (2, 1712) => Some((2288, 2, "8146F724")),
        (2, 1744) => Some((1736, 2, "8146C79C")),
        (2, 1776) => Some((2144, 2, "8146C634")),
        (2, 1808) => Some((2148, 2, "8146C414")),
        (2, 1824) => Some((2148, 3, "8146C414")),
        (2, 1904) => Some((2264, 2, "8146F360")),
        _ => None,
    };
    if let Some((field, required, native)) = selection {
        if field + 4 > node.record.length { return Err("Curve selector exceeds node record".to_owned()); }
        let value = word(bytes, node.record.offset + field)?;
        let scalar_curve = matches!(&curve.data, ForceCurveData::Scalar { .. });
        let maximum = if required == 1 { 1 } else if scalar_curve { 2 } else { 3 };
        if value > maximum || (scalar_curve && required == 2 && value == 1) {
            return Err(format!("Unsupported native curve selector {value} at node field {field}"));
        }
        return Ok(ForceCurveActivation { active: Some(value == required), selector_field_offset: Some(field),
            selector_value: Some(value), native_evidence: format!("{native}:selectorEquals{required}") });
    }
    Ok(ForceCurveActivation { active: None, selector_field_offset: None, selector_value: None,
        native_evidence: "Selected callback branches have not been fully decoded".to_owned() })
}

#[derive(Clone, Copy)]
struct Binding {
    dimensions: usize,
    amplitude: usize,
    consumer: &'static str,
    output: usize,
    clock: &'static str,
    postprocess: &'static str,
}

fn scalar(amplitude: usize, consumer: &'static str, output: usize, alpha: bool) -> Binding {
    Binding {
        dimensions: 1,
        amplitude,
        consumer,
        output,
        clock: if alpha { "normalizedAgePlusPhase" } else { "constantZero" },
        postprocess: if alpha { "clampZeroOne" } else { "clampNonnegative" },
    }
}

fn vector(amplitude: usize, consumer: &'static str, output: usize) -> Binding {
    Binding {
        dimensions: 3,
        amplitude,
        consumer,
        output,
        // Start/update selectors can choose different callbacks for the same
        // descriptor. A lowerer must bind the clock and callback explicitly.
        clock: "selectedCallbackInput",
        postprocess: "selectedCallbackProcessing",
    }
}

/// Native format profiles. No effect name, resource hash, or character ID is
/// used here. Unproven node fields remain explicit unclassified links.
fn binding(kind: u32, descriptor: usize) -> Option<Binding> {
    let mut result = match (kind, descriptor) {
        (0, 592) => Some(scalar(556, "813F2144:inlineScalar20", 396, true)),
        (0, 624) => Some(vector(96, "813F1650:813E5168", 296)),
        (0, 640) => Some(vector(128, "813F1744:813E5168", 312)),
        (0, 656) => Some(vector(192, "813F0C44:813E5168", 248)),
        (0, 672) => Some(vector(224, "813F0D30:813E5168", 264)),
        (0, 688) => Some(vector(288, "813F0070:813E5168", 200)),
        (0, 704) => Some(vector(320, "813F02B8:813E5168", 216)),
        (0, 720) => Some(vector(400, "813F1DDC:813E5168", 384)),
        (6, 1480) => Some(scalar(1376, "814272D0:814229F8", 188, true)),
        (6, 1496) => Some(scalar(1396, "8142A340:814229F8", 376, false)),
        (6, 1512) => Some(scalar(1404, "8142B808:814229F8", 580, false)),
        (6, 1544) => Some(vector(96, "81426600:813E5168", 124)),
        (6, 1560) => Some(vector(128, "814266EC:813E5168", 140)),
        (6, 1576) => Some(vector(192, "81425C08:813E5168", 76)),
        (6, 1592) => Some(vector(224, "81425CEC:813E5168", 92)),
        (6, 1608) => Some(vector(288, "8142506C:813E5168", 28)),
        (6, 1624) => Some(vector(320, "814252A4:813E5168", 44)),
        (6, 1640) => Some(vector(1024, "81426D80:813E5168", 176)),
        (6, 1656) => Some(vector(1072, "8142A50C:813E5168", 364)),
        (6, 1672) => Some(vector(416, "8142A244:813E5168", 316)),
        (6, 1688) => Some(vector(448, "8142A270:813E5168", 332)),
        (6, 1704) => Some(vector(512, "81429C8C:813E5168", 268)),
        (6, 1720) => Some(vector(544, "81429CEC:813E5168", 268)),
        (6, 1736) => Some(vector(608, "8142962C:813E5168", 220)),
        (6, 1752) => Some(vector(640, "81429658:813E5168", 220)),
        (6, 1768) => Some(vector(1104, "8142B9D4:813E5168", 568)),
        (6, 1784) => Some(vector(720, "8142B70C:813E5168", 520)),
        (6, 1800) => Some(vector(752, "8142B738:813E5168", 536)),
        (6, 1816) => Some(vector(816, "8142B154:813E5168", 472)),
        (6, 1832) => Some(vector(848, "8142B1B4:813E5168", 472)),
        (6, 1848) => Some(vector(912, "8142AAF4:813E5168", 424)),
        (6, 1864) => Some(vector(944, "8142AB20:813E5168", 424)),
        (7, 1456) => Some(scalar(1356, "8147E444:814229F8", 188, true)),
        (7, 1616) => Some(vector(1024, "8147DA84:813E5168", 176)),
        (7, 1632) => Some(vector(1056, "8147DA84:813E5168", 192)),
        (2, 1680) => Some(scalar(1584, "81465C4C:814229F8", 188, true)),
        (2, 1696) => Some(scalar(1604, "81468CDC:814229F8", 424, false)),
        (2, 1712) => Some(scalar(1612, "8146A1A4:814229F8", 628, false)),
        (2, 1744) => Some(vector(96, "814417B0:813E5168", 124)),
        (2, 1776) => Some(vector(192, "81440DB8:813E5168", 76)),
        (2, 1808) => Some(vector(288, "8144021C:813E5168", 28)),
        (2, 1824) => Some(vector(320, "81440708:813E5168", 44)),
        (2, 1840) => Some(vector(1184, "81464C14:813E5168", 176)),
        (2, 1856) => Some(vector(1216, "81464C14:813E5168", 224)),
        (2, 1872) => Some(vector(1248, "81464C14:813E5168", 192)),
        (2, 1888) => Some(vector(1280, "81464C14:813E5168", 208)),
        (2, 1904) => Some(vector(1328, "81468EA8:813E5168", 412)),
        _ => None,
    };
    if let Some(profile) = &mut result {
        if matches!((kind, descriptor), (0, 720) | (6, 1640) | (7, 1616 | 1632) | (2, 1840 | 1856 | 1872 | 1888)) {
            profile.clock = "normalizedAge";
            profile.postprocess = "clampZeroOne";
        }
    }
    result
}

fn checked_slice(bytes: &[u8], at: usize, length: usize) -> Result<&[u8], String> {
    let end = at.checked_add(length).ok_or("Force curve offset overflow")?;
    bytes.get(at..end).ok_or_else(|| format!("Force curve span 0x{at:X}+0x{length:X} exceeds input"))
}

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(checked_slice(bytes, at, 4)?.try_into().expect("four bytes")))
}

fn float(bytes: &[u8], at: usize) -> Result<f32, String> {
    let value = f32::from_bits(word(bytes, at)?);
    if !value.is_finite() { return Err(format!("Non-finite Force curve float at 0x{at:X}")); }
    Ok(value)
}

fn floats(bytes: &[u8], at: usize) -> Result<[f32; 3], String> {
    Ok([float(bytes, at)?, float(bytes, at + 4)?, float(bytes, at + 8)?])
}

fn mode(value: u32) -> Result<u32, String> {
    if value > 3 { return Err(format!("Unsupported Force curve interpolation {value}")); }
    Ok(value)
}

fn read_flipbook(bytes: &[u8], node_index: usize, node_kind: u32, node: &ForceEffectSpan, descriptor: usize, target: usize, body_base: usize) -> Result<ForceFlipbook, String> {
    let (base_field, random_field, mirror_field, evidence) = match (node_kind, descriptor) {
        (2, 2232) => (1508, 1448, 2208, "814671AC:init;814673BC:update"),
        (6, 1968) => (1300, 1237, 1944, "81428808:init;81428A24:update"),
        (7, 1960) => (1280, 1221, 1936, "8147F970:init;8147FB78:update"),
        _ => return Err("Unknown native flipbook profile".to_owned()),
    };
    if descriptor + 16 > node.length || mirror_field + 8 > node.length {
        return Err("Flipbook descriptor exceeds node record".to_owned());
    }
    let at = node.offset + descriptor;
    let loop_flag = i16::from_le_bytes(checked_slice(bytes, at, 2)?.try_into().expect("two bytes"));
    let count = i16::from_le_bytes(checked_slice(bytes, at + 2, 2)?.try_into().expect("two bytes"));
    if count < 0 || count as usize > 16_384 { return Err("Invalid native signed flipbook frame count".to_owned()); }
    let relative = u64::from_le_bytes(checked_slice(bytes, at + 8, 8)?.try_into().expect("eight bytes"));
    if usize::try_from(relative).ok().and_then(|value| body_base.checked_add(value)) != Some(target) {
        return Err("Flipbook pointer disagrees with parsed source reference".to_owned());
    }
    checked_slice(bytes, target, count as usize * 20)?;
    let base_duration = word(bytes, node.offset + base_field)? as i32;
    let initial_random_window = word(bytes, node.offset + base_field + 4)? as i32;
    let stored_total_duration_units = word(bytes, at + 4)? as i32;
    if base_duration <= 0 || initial_random_window < 0 || stored_total_duration_units < 0 {
        return Err("Invalid or nonadvancing native flipbook timing".to_owned());
    }
    let mirror_modes = [word(bytes, node.offset + mirror_field)?, word(bytes, node.offset + mirror_field + 4)?];
    if mirror_modes.iter().any(|value| *value > 2) { return Err("Unknown native flipbook mirror mode".to_owned()); }
    let mut frames = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let at = target + i * 20;
        let raw_words = [word(bytes, at)?, word(bytes, at + 4)?, word(bytes, at + 8)?, word(bytes, at + 12)?, word(bytes, at + 16)?];
        let duration_units = raw_words[0] as i32;
        if duration_units.checked_mul(base_duration).filter(|value| *value > 0).is_none() {
            return Err("Invalid or overflowing native flipbook frame duration".to_owned());
        }
        frames.push(ForceFlipbookFrame { record: ForceEffectSpan { offset: at, length: 20 }, duration_units,
            coordinate_values: [float(bytes, at + 4)?, float(bytes, at + 8)?, float(bytes, at + 12)?, float(bytes, at + 16)?], raw_words });
    }
    Ok(ForceFlipbook { node_index, node_kind, descriptor_offset: descriptor, loop_flag,
        random_frame: bytes[node.offset + random_field] != 0, base_duration, initial_random_window,
        stored_total_duration_units, mirror_modes, frames, native_evidence: evidence.to_owned() })
}

/// Parse only descriptors whose key layout is proven by a native consumer.
/// Pointer storage, named parameter tables, emission events and flipbook records
/// are not mislabeled as scalar curves merely because some share a 20B stride.
pub fn parse_ibmb_curves(bytes: &[u8], ibmb: &ForceIbmb) -> Result<ForceIbmbCurves, String> {
    if bytes.len() > MAX_INPUT || bytes.len() != ibmb.file_size || bytes.get(..4) != Some(b"IBMB") {
        return Err("IBMB curve input does not match the parsed source resource".to_owned());
    }
    let body_end = ibmb.body_region.offset.checked_add(ibmb.body_region.length).ok_or("IBMB body overflow")?;
    if body_end != bytes.len() { return Err("Invalid parsed IBMB body bounds".to_owned()); }
    let mut result = ForceIbmbCurves { curves: Vec::new(), flipbooks: Vec::new(), unclassified_links: Vec::new(), key_count: 0 };
    let mut flipbook_frames = 0usize;
    for node in &ibmb.nodes {
        checked_slice(bytes, node.record.offset, node.record.length)?;
        for link in &node.body_links {
            let Some(target) = link.target_offset else { continue; };
            // Native child pointer output and named property arrays are separate.
            if link.node_field_offset == 24 || node.parameter_tables.iter().any(|table| {
                table.header.offset.checked_add(8) == node.record.offset.checked_add(link.node_field_offset)
            }) { continue; }
            let descriptor = link.node_field_offset.checked_sub(8).ok_or("Invalid curve pointer field")?;
            if matches!((node.kind, descriptor), (2, 2232) | (6, 1968) | (7, 1960)) {
                let track = read_flipbook(bytes, node.index, node.kind, &node.record, descriptor, target, ibmb.body_region.offset)?;
                flipbook_frames = flipbook_frames.checked_add(track.frames.len()).ok_or("Flipbook record budget overflow")?;
                if flipbook_frames > MAX_KEYS.saturating_sub(result.key_count) || result.flipbooks.len() >= MAX_CURVES {
                    return Err("Force curve/flipbook aggregate record budget exceeded".to_owned());
                }
                result.flipbooks.push(track);
                continue;
            }
            let Some(mut profile) = binding(node.kind, descriptor) else {
                if result.unclassified_links.len() >= MAX_CURVES { return Err("Force unclassified link budget exceeded".to_owned()); }
                result.unclassified_links.push(ForceCurveUnclassifiedLink {
                    node_index: node.index, node_kind: node.kind,
                    pointer_field_offset: link.node_field_offset, target_offset: target,
                    preceding_words: link.preceding_words,
                });
                continue;
            };
            if node.kind == 6 && descriptor == 1640 && checked_slice(bytes, node.record.offset + 1232, 1)?[0] != 0 {
                profile.consumer = "81426CC8:813E5824";
            } else if node.kind == 0 && descriptor == 720 && checked_slice(bytes, node.record.offset + 447, 1)?[0] != 0 {
                profile.consumer = "813F1D20:813E5824";
            }
            if descriptor.checked_add(16).ok_or("Curve descriptor overflow")? > node.record.length {
                return Err("Force curve descriptor exceeds its node record".to_owned());
            }
            let at = node.record.offset + descriptor;
            let count = word(bytes, at)? as usize;
            let relative = u64::from_le_bytes(checked_slice(bytes, at + 8, 8)?.try_into().expect("eight bytes"));
            let relative = usize::try_from(relative).map_err(|_| "Force curve pointer exceeds address space")?;
            if ibmb.body_region.offset.checked_add(relative) != Some(target) {
                return Err("Parsed IBMB curve reference disagrees with source bytes".to_owned());
            }
            if count > MAX_KEYS || result.curves.len() >= MAX_CURVES {
                return Err("Force curve descriptor/key limit exceeded".to_owned());
            }
            result.key_count = result.key_count.checked_add(count).ok_or("Force curve key count overflow")?;
            if result.key_count > MAX_KEYS.saturating_sub(flipbook_frames) { return Err("Force curve aggregate key limit exceeded".to_owned()); }
            let stride = if profile.dimensions == 1 { 20 } else { 52 };
            let length = count.checked_mul(stride).ok_or("Force curve key span overflow")?;
            if target < ibmb.body_region.offset { return Err("Force curve keys precede body".to_owned()); }
            checked_slice(bytes, target, length)?;
            if profile.amplitude + profile.dimensions * 4 > node.record.length {
                return Err("Force curve amplitude exceeds node record".to_owned());
            }
            let amplitude_at = node.record.offset + profile.amplitude;
            let random_amplitude = if profile.dimensions == 1 {
                [float(bytes, amplitude_at)?, 0.0, 0.0]
            } else { floats(bytes, amplitude_at)? };
            let mut previous_time = f32::NEG_INFINITY;
            let data = if profile.dimensions == 1 {
                let mut keys = Vec::with_capacity(count);
                for i in 0..count {
                    let at = target + i * stride;
                    let time = float(bytes, at + 16)?;
                    if time < previous_time { return Err("Force scalar key times are not monotonic".to_owned()); }
                    previous_time = time;
                    keys.push(ForceScalarKey { interpolation: mode(word(bytes, at)?)?,
                        out_tangent: float(bytes, at + 4)?, in_tangent: float(bytes, at + 8)?,
                        value: float(bytes, at + 12)?, time });
                }
                ForceCurveData::Scalar { keys }
            } else {
                let mut keys = Vec::with_capacity(count);
                for i in 0..count {
                    let at = target + i * stride;
                    let time = float(bytes, at + 48)?;
                    if time < previous_time { return Err("Force vector key times are not monotonic".to_owned()); }
                    previous_time = time;
                    keys.push(ForceVectorKey { interpolation: [mode(word(bytes, at)?)?, mode(word(bytes, at + 4)?)?, mode(word(bytes, at + 8)?)?],
                        out_tangent: floats(bytes, at + 12)?, in_tangent: floats(bytes, at + 24)?,
                        value: floats(bytes, at + 36)?, time });
                }
                ForceCurveData::Vector3 { keys }
            };
            result.curves.push(ForceCurve { node_index: node.index, node_kind: node.kind,
                descriptor_offset: descriptor, keys_span: ForceEffectSpan { offset: target, length },
                data, random_amplitude, native_consumer: profile.consumer.to_owned(),
                runtime_output_offset: Some(profile.output), native_clock: profile.clock.to_owned(),
                postprocess: profile.postprocess.to_owned() });
        }
    }
    Ok(result)
}

#[cfg(test)]
mod quad_flipbook_regression {
    use super::*;

    #[test]
    fn actual_common_quad_flipbook_is_typed_and_negative_count_is_rejected() {
        let root = std::env::var_os("FORCE_SOURCE_ROOT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "D:/vita3k/gundam\u{89e3}\u{5305}".into());
        let path = root.join("bmsln/00common/common_muzzle_031.bmb");
        if !path.exists() {
            assert!(std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(), "Required source fixture is absent");
            return;
        }
        let bytes = std::fs::read(path).expect("actual common quad effect");
        let parsed = super::super::force_effect::parse_ibmb(&bytes).expect("source IBMB");
        let curves = parse_ibmb_curves(&bytes, &parsed).expect("native kind-2 flipbook layout");
        assert!(curves.unclassified_links.is_empty());
        let track = curves.flipbooks.iter().find(|track| track.node_kind == 2 && track.descriptor_offset == 2232)
            .expect("actual primary quad flipbook");
        assert_eq!(track.loop_flag, 1);
        assert_eq!(track.base_duration, 1);
        assert_eq!(track.frames.len(), 1);
        assert_eq!(track.frames[0].coordinate_values, [0.0, 0.0, 0.5, 0.5]);
        let mut invalid = bytes;
        let count = parsed.nodes[track.node_index].record.offset + 2234;
        invalid[count..count + 2].copy_from_slice(&(-1i16).to_le_bytes());
        let invalid_parsed = super::super::force_effect::parse_ibmb(&invalid).expect("unchanged node/reference structure");
        assert!(parse_ibmb_curves(&invalid, &invalid_parsed).expect_err("negative signed frame count")
            .contains("Invalid native signed flipbook frame count"));
    }
}

fn endpoint_random(seed: u32) -> [f32; 3] {
    let mut state = [0u32; 4];
    let mut value = seed;
    for (i, entry) in state.iter_mut().enumerate() {
        value = 427_229_986u32.wrapping_mul(value ^ (value >> 30)).wrapping_add(i as u32);
        *entry = value;
    }
    let mut result = [0.0; 3];
    for entry in &mut result {
        let t = state[0] ^ state[0].wrapping_shl(11);
        let w = state[3] ^ (state[3] >> 19) ^ t ^ (t >> 8);
        state = [state[1], state[2], state[3], w];
        *entry = f32::from_bits((w >> 9) | 0x3f80_0000) - 1.0;
    }
    result
}

fn interpolate(mode: u32, a: f32, b: f32, outgoing: f32, incoming: f32, t: f32) -> Result<f32, String> {
    Ok(match mode {
        0 => if (t - 1.0).abs() < NATIVE_EPSILON { b } else { a },
        1 => a + (b - a) * t,
        2 | 3 => {
            let t2 = t * t;
            let t3 = t * t2;
            let two_t3 = t3 + t3;
            let three_t2 = (t2 + t2) + t2;
            let h11 = t3 - t2;
            let h10 = (h11 - t2) + t;
            let h00 = (two_t3 - three_t2) + 1.0;
            let h01 = three_t2 - two_t3;
            // Original consumers do not multiply tangents by key time span.
            h11 * incoming + (h10 * outgoing + (h00 * a + h01 * b))
        }
        other => return Err(format!("Unsupported Force curve interpolation {other}")),
    })
}

/// Native scalar/vector arithmetic, including deterministic endpoint randomness.
/// Uses f32 division in place of ARM NEON reciprocal-estimate refinement; tiny
/// architecture rounding differences are measured by the local ARM oracle.
/// Callback clocks, degrees/radians, integration and clamps are caller duties.
pub fn evaluate_force_curve(curve: &ForceCurve, context: &ForceCurveEvaluationContext) -> Result<[f32; 3], String> {
    evaluate_force_curve_with_randomization(curve, context, ForceCurveRandomization::IndependentSymmetric)
}

/// Evaluate an explicitly selected original consumer variant. The shared RGB
/// consumer uses base + amplitude*q, unlike the symmetric independent consumer.
pub fn evaluate_force_curve_with_randomization(curve: &ForceCurve, context: &ForceCurveEvaluationContext, randomization: ForceCurveRandomization) -> Result<[f32; 3], String> {
    if !context.time.is_finite() || curve.random_amplitude.iter().any(|v| !v.is_finite()) {
        return Err("Force curve evaluation requires finite time/amplitudes".to_owned());
    }
    let (count, stride, dimensions) = match &curve.data {
        ForceCurveData::Scalar { keys } => (keys.len(), 20usize, 1usize),
        ForceCurveData::Vector3 { keys } => (keys.len(), 52usize, 3usize),
    };
    if randomization == ForceCurveRandomization::SharedPositive && dimensions != 3 {
        return Err("Native shared-positive curve consumer requires vector3 keys".to_owned());
    }
    if count > MAX_KEYS || count.checked_mul(stride) != Some(curve.keys_span.length) {
        return Err("Force curve key/span invariant failed".to_owned());
    }
    let key = |index: usize| -> ([u32; 3], [f32; 3], [f32; 3], [f32; 3], f32) {
        match &curve.data {
            ForceCurveData::Scalar { keys } => { let k = &keys[index];
                ([k.interpolation, 0, 0], [k.out_tangent, 0.0, 0.0], [k.in_tangent, 0.0, 0.0], [k.value, 0.0, 0.0], k.time) }
            ForceCurveData::Vector3 { keys } => { let k = &keys[index];
                (k.interpolation, k.out_tangent, k.in_tangent, k.value, k.time) }
        }
    };
    // Public serializable IR may be authored by callers, so validate it as well
    // as parsed bytes. Duplicate times are legal; descending/nonfinite are not.
    let mut previous = f32::NEG_INFINITY;
    for i in 0..count {
        let (m, a, b, v, time) = key(i);
        if !time.is_finite() || time < previous || a[..dimensions].iter().chain(&b[..dimensions]).chain(&v[..dimensions]).any(|v| !v.is_finite()) {
            return Err("Invalid Force curve key values/times".to_owned());
        }
        for mode_value in &m[..dimensions] { mode(*mode_value)?; }
        previous = time;
    }
    let endpoint = |index: Option<usize>| {
        let (seed, values) = if let Some(index) = index {
            (context.file_address.wrapping_add(curve.keys_span.offset as u32)
                .wrapping_add((index * stride) as u32).wrapping_add(context.particle_address), key(index).3)
        } else { (context.particle_address, [0.0; 3]) };
        let random = endpoint_random(seed);
        let mut result = [0.0; 3];
        for d in 0..dimensions {
            let amplitude = curve.random_amplitude[d];
            result[d] = match randomization {
                ForceCurveRandomization::IndependentSymmetric => (values[d] + random[d] * (amplitude + amplitude)) - amplitude,
                ForceCurveRandomization::SharedPositive => values[d] + random[0] * amplitude,
            };
        }
        result
    };
    let result = if count == 0 { endpoint(None) }
        else if context.time <= key(0).4 { endpoint(Some(0)) }
        else if context.time >= key(count - 1).4 { endpoint(Some(count - 1)) }
        else {
            let mut lo = 0;
            let mut hi = count;
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                if key(mid).4 < context.time { lo = mid + 1; } else { hi = mid; }
            }
            let next = lo;
            let prev = next.checked_sub(1).ok_or("Force curve interval underflow")?;
            let p = key(prev);
            let n = key(next);
            let dt = n.4 - p.4;
            let t = if dt.abs() < NATIVE_EPSILON { 0.0 } else { (context.time - p.4) / dt };
            let a = endpoint(Some(prev));
            let b = endpoint(Some(next));
            let mut result = [0.0; 3];
            for d in 0..dimensions { result[d] = interpolate(p.0[d], a[d], b[d], p.1[d], n.2[d], t)?; }
            result
        };
    if result.iter().any(|v| !v.is_finite()) { return Err("Force curve arithmetic overflow".to_owned()); }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(mode: u32) -> ForceCurve {
        ForceCurve { node_index: 0, node_kind: 6, descriptor_offset: 1480,
            keys_span: ForceEffectSpan { offset: 0x3000, length: 40 },
            data: ForceCurveData::Scalar { keys: vec![
                ForceScalarKey { interpolation: mode, out_tangent: 4.0, in_tangent: 0.0, value: 0.0, time: 0.0 },
                ForceScalarKey { interpolation: 1, out_tangent: 0.0, in_tangent: -2.0, value: 2.0, time: 2.0 }] },
            random_amplitude: [0.0; 3], native_consumer: "test".to_owned(), runtime_output_offset: None,
            native_clock: "explicit".to_owned(), postprocess: "none".to_owned() }
    }

    #[test]
    fn native_hermite_has_no_time_span_tangent_scale() {
        let context = ForceCurveEvaluationContext { time: 0.5, file_address: 0x1000_0000, particle_address: 0x2000_1000 };
        assert_eq!(evaluate_force_curve(&curve(2), &context).unwrap()[0], 0.96875);
        assert_eq!(evaluate_force_curve(&curve(3), &context).unwrap()[0], 0.96875);
    }

    #[test]
    fn endpoint_seed_is_explicit_and_stable() {
        let mut c = curve(1);
        c.random_amplitude[0] = 0.5;
        let a = ForceCurveEvaluationContext { time: 0.0, file_address: 0x1000_0000, particle_address: 0x2000_1000 };
        let b = ForceCurveEvaluationContext { time: -1.0, ..a };
        assert_eq!(evaluate_force_curve(&c, &a).unwrap(), evaluate_force_curve(&c, &b).unwrap());
        assert_ne!(evaluate_force_curve(&c, &a).unwrap(), evaluate_force_curve(&c, &ForceCurveEvaluationContext { particle_address: a.particle_address + 4, ..a }).unwrap());
    }

    #[test]
    fn rejects_untrusted_ir_and_interpolation() {
        let context = ForceCurveEvaluationContext { time: 0.5, file_address: 0, particle_address: 0 };
        assert!(evaluate_force_curve(&curve(4), &context).is_err());
        let mut c = curve(1);
        c.keys_span.length = usize::MAX;
        assert!(evaluate_force_curve(&c, &context).is_err());
    }
}
