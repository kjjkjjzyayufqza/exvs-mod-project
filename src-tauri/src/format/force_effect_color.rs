//! Source CPU color packet execution for EXVS Mod Project's Force adapters.
//!
//! This owns the caller-selected direct, parent-free byte writers and the
//! source byte-to-F32 model tint expansion. Ordinary initialization consumes
//! the caller's current model RNG. Parent/context color, complete initializer
//! scheduling, callback selection and GPU packed arithmetic remain separate.
//! Numeric results require RN/scalar/FZ=0/DN=0/no traps. FPSCR output flags are
//! deliberately not modeled or changed by this data conversion API.

use serde::{Deserialize, Serialize};

use super::force_effect_motion::{add, mul, sub, ForceAngularFpState};
use super::force_effect_rng::advance_force_effect_rng;
use super::force_efxbn_profile::Force54ModelProperties;

const SIGN: u32 = 0x8000_0000;
const MAX_MAGNITUDE: u32 = 0x4B80_8080;
const SUPPORTED_FPSCR: u32 = 0xF800_009F;
const RECIPROCAL_SIGNIFICAND: u64 = 0x0080_8081;

pub const FORCE_MODEL_PACKET_BYTES: usize = 212;
pub const FORCE_MODEL_PACKET_TINT_OFFSET: usize = 192;

/// Caller-owned source controls. Existing cumulative exception/NZCV/QC bits
/// may be supplied, but the returned result makes no FPSCR flag parity claim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceColorCpuControls {
    pub fpscr: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceColorPacket {
    pub packed_rgba: [u8; 4],
    pub model_tint_bits: [u32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceColorInitializationDefinition {
    pub rgb_selector: u32,
    pub alpha_selector: u32,
    /// Native byte: every nonzero value selects one shared RGB random draw.
    pub rgb_random_selector: u8,
    pub rgb_base_bits: [u32; 3],
    pub rgb_amplitude_bits: [u32; 3],
    pub alpha_base_bits: u32,
    pub alpha_amplitude_bits: u32,
}

impl From<&Force54ModelProperties> for ForceColorInitializationDefinition {
    fn from(properties: &Force54ModelProperties) -> Self {
        Self {
            rgb_selector: properties.selectors.color,
            alpha_selector: properties.selectors.alpha,
            rgb_random_selector: properties.selectors.color_random_selector,
            rgb_base_bits: properties.color_rgb.base.map(f32::to_bits),
            rgb_amplitude_bits: properties.color_rgb.random_amplitude.map(f32::to_bits),
            alpha_base_bits: properties.alpha.to_bits(),
            alpha_amplitude_bits: properties.alpha_random_amplitude.to_bits(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceColorInitialization {
    /// Particle+176..188 after the alpha-then-RGB initialization pair.
    pub particle_rgba_bits: [u32; 4],
    pub rng_draws: u8,
}

/// Execute the ordinary alpha initializer followed by the ordinary RGB
/// initializer, the last two entries in the source's ordered initializer list.
/// RGB clamps all four lanes, including alpha. Only numeric words are returned;
/// NEON FPSCR flags, the preceding sixteen callbacks and model lifetime are not
/// modeled. Rejected selectors/controls/arithmetic leave the supplied RNG intact.
pub fn initialize_force_color(
    definition: &ForceColorInitializationDefinition,
    shared_model_rng: &mut [u32; 4],
    controls: ForceColorCpuControls,
) -> Result<ForceColorInitialization, String> {
    validate_controls(controls)?;
    if definition.rgb_selector != 0 || definition.alpha_selector != 0 {
        return Err(
            "Curve color initialization requires its selected native curve operation".into(),
        );
    }
    let mut next_rng = *shared_model_rng;
    let mut fp = ForceAngularFpState {
        fpscr: controls.fpscr,
    };
    const ONE: u32 = 0x3F80_0000;
    let sample = |base, amplitude, rng: &mut [u32; 4], fp: &mut ForceAngularFpState| {
        let uniform = sub(ONE | (advance_force_effect_rng(rng) >> 9), ONE, fp)?;
        let doubled = add(amplitude, amplitude, fp)?;
        let product = mul(uniform, doubled, fp)?;
        let accumulated = add(base, product, fp)?;
        sub(accumulated, amplitude, fp)
    };
    let alpha = sample(
        definition.alpha_base_bits,
        definition.alpha_amplitude_bits,
        &mut next_rng,
        &mut fp,
    )?;
    let mut rgba = [0; 4];
    rgba[3] = alpha;
    if definition.rgb_random_selector == 0 {
        for (axis, output) in rgba[..3].iter_mut().enumerate() {
            *output = sample(
                definition.rgb_base_bits[axis],
                definition.rgb_amplitude_bits[axis],
                &mut next_rng,
                &mut fp,
            )?;
        }
    } else {
        let uniform = sub(
            ONE | (advance_force_effect_rng(&mut next_rng) >> 9),
            ONE,
            &mut fp,
        )?;
        let doubled = mul(uniform, 0x4000_0000, &mut fp)?;
        let signed_uniform = sub(doubled, ONE, &mut fp)?;
        for (axis, output) in rgba[..3].iter_mut().enumerate() {
            let product = mul(definition.rgb_amplitude_bits[axis], signed_uniform, &mut fp)?;
            *output = add(product, definition.rgb_base_bits[axis], &mut fp)?;
        }
    }
    // Original NEON comparison/select normalizes nonpositive values to +0.
    // Nonfinite and nonzero-subnormal arithmetic already rejected above.
    for output in &mut rgba {
        *output = if *output & SIGN != 0 || *output == 0 {
            0
        } else {
            (*output).min(ONE)
        };
    }
    *shared_model_rng = next_rng;
    Ok(ForceColorInitialization {
        particle_rgba_bits: rgba,
        rng_draws: if definition.rgb_random_selector == 0 {
            4
        } else {
            2
        },
    })
}

fn validate_controls(controls: ForceColorCpuControls) -> Result<(), String> {
    if controls.fpscr & !SUPPORTED_FPSCR != 0 {
        return Err("Color packet requires RN, scalar mode, FZ=0, DN=0 and disabled traps".into());
    }
    Ok(())
}

/// Round a positive exact integer significand to 24 bits, ties to even.
/// Both callers have at most 32 significant bits; no general FPU is needed.
fn nearest_24(value: u64) -> (u32, i32) {
    debug_assert!(value != 0 && value <= u64::from(u32::MAX));
    let mut high = 63 - value.leading_zeros() as i32;
    let shift = high - 23;
    let mut significand = if shift <= 0 {
        value << (-shift) as u32
    } else {
        let shift = shift as u32;
        let base = value >> shift;
        let remainder = value & ((1u64 << shift) - 1);
        let half = 1u64 << (shift - 1);
        base + u64::from(remainder > half || (remainder == half && base & 1 != 0))
    };
    if significand == 1 << 24 {
        significand >>= 1;
        high += 1;
    }
    (significand as u32, high)
}

/// Exact source F32(byte) * F32bits(0x3B808081), evaluated with integer RN
/// rounding. This differs from authored floats and can differ from byte/255.
fn expand_byte(value: u8) -> u32 {
    if value == 0 {
        return 0;
    }
    let (significand, high) = nearest_24(u64::from(value) * RECIPROCAL_SIGNIFICAND);
    // The reciprocal is exactly 0x808081 * 2^-31.
    (((high + 96) as u32) << 23) | (significand & 0x007F_FFFF)
}

/// Execute direct F32*255, U32 truncation and low-byte storage. Source init
/// may clamp before this stage; the direct writer itself does not clamp high
/// positive values to 255. Negative ordinary values convert to unsigned zero.
fn direct_byte(bits: u32) -> Result<u8, String> {
    let magnitude = bits & !SIGN;
    if magnitude == 0 {
        return Ok(0);
    }
    if !(0x0080_0000..=MAX_MAGNITUDE).contains(&magnitude) {
        return Err(
            "Direct color writer admits finite normals/zeros through 0x4B808080 only".into(),
        );
    }
    if bits & SIGN != 0 {
        return Ok(0);
    }
    let mantissa = u64::from((magnitude & 0x007F_FFFF) | 0x0080_0000);
    let (significand, high) = nearest_24(mantissa * 255);
    let exponent = high + ((magnitude >> 23) & 255) as i32 - 150;
    if exponent < 0 {
        return Ok(0);
    }
    // The admitted maximum rounds to 0xFFFFFF00, below 2^32.
    debug_assert!(exponent < 32);
    let integer = if exponent >= 23 {
        significand << (exponent - 23) as u32
    } else {
        significand >> (23 - exponent) as u32
    };
    Ok(integer as u8)
}

/// Expand already produced source RGBA bytes to exact raw model-packet words.
pub fn decode_force_color_packet(
    packed_rgba: [u8; 4],
    controls: ForceColorCpuControls,
) -> Result<ForceColorPacket, String> {
    validate_controls(controls)?;
    Ok(ForceColorPacket {
        packed_rgba,
        model_tint_bits: packed_rgba.map(expand_byte),
    })
}

/// Run only the direct, parent-free source RGB/alpha writers, then expand
/// their bytes. The caller must establish that these callbacks were selected.
pub fn pack_force_direct_color(
    particle_rgba_bits: [u32; 4],
    controls: ForceColorCpuControls,
) -> Result<ForceColorPacket, String> {
    validate_controls(controls)?;
    let mut packed_rgba = [0; 4];
    for (output, bits) in packed_rgba.iter_mut().zip(particle_rgba_bits) {
        *output = direct_byte(bits)?;
    }
    decode_force_color_packet(packed_rgba, controls)
}

/// Write the native 212-byte packet's tint only after all controls, input
/// domains and packet shape pass. Rejection leaves every packet byte intact.
pub fn write_force_direct_color_packet(
    packet: &mut [u8],
    particle_rgba_bits: [u32; 4],
    controls: ForceColorCpuControls,
) -> Result<ForceColorPacket, String> {
    if packet.len() != FORCE_MODEL_PACKET_BYTES {
        return Err("Source model color requires an exact 212-byte packet".into());
    }
    let result = pack_force_direct_color(particle_rgba_bits, controls)?;
    for (lane, bits) in result.model_tint_bits.into_iter().enumerate() {
        let start = FORCE_MODEL_PACKET_TINT_OFFSET + lane * 4;
        packet[start..start + 4].copy_from_slice(&bits.to_le_bytes());
    }
    Ok(result)
}
