//! Source angular execution for EXVS Mod Project's dynamic Force adapters.
//!
//! This module owns selected angular callbacks, their explicit shared engine
//! RNG input, and scalar FPSCR effects. Birth-age adjustment, callback ordering,
//! parent/world matrices, lifecycle and the eventual OB state bridge belong to
//! their callers. Source instruction witnesses remain private local evidence.

use serde::{Deserialize, Serialize};

use super::force_effect_curve::FORCE_NATIVE_DEG_TO_RAD;
use super::force_effect_rng::advance_force_effect_rng;
use super::force_efxbn_profile::Force54ModelProperties;

const SIGN: u32 = 0x8000_0000;
const INEXACT: u32 = 0x10;
const NZCV: u32 = 0xF000_0000;
const SUPPORTED_FPSCR: u32 = NZCV | 0x0800_009F;
const MOTION_EPSILON: u32 = 0x3586_37BD;
const ONE: u32 = 0x3F80_0000;
const HALF: u32 = 0x3F00_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceAngularProperty {
    pub base_bits: [u32; 3],
    pub random_amplitude_bits: [u32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceAngularDefinition {
    /// Ordinary source selector 0/1. Curve/other selectors require another
    /// operation; they are not silently converted into constant motion.
    pub mode: u32,
    pub angle_degrees: ForceAngularProperty,
    /// Degrees per source context-delta unit, not per wall-clock second.
    pub velocity_degrees: ForceAngularProperty,
    pub acceleration_degrees: ForceAngularProperty,
}

impl From<&Force54ModelProperties> for ForceAngularDefinition {
    fn from(properties: &Force54ModelProperties) -> Self {
        let property =
            |value: &super::force_efxbn_profile::Force54VectorProperty| ForceAngularProperty {
                base_bits: value.base.map(f32::to_bits),
                random_amplitude_bits: value.random_amplitude.map(f32::to_bits),
            };
        Self {
            mode: properties.selectors.rotation,
            angle_degrees: property(&properties.rotation_degrees),
            velocity_degrees: property(&properties.angular_velocity_degrees),
            acceleration_degrees: property(&properties.angular_acceleration_degrees),
        }
    }
}

/// Raw particle words retain inactive state and signed zeros exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceAngularState {
    /// Particle words +76/+80/+84; radians.
    pub angle_bits: [u32; 3],
    /// Particle words +92/+96/+100; radians per context-delta unit.
    pub velocity_bits: [u32; 3],
    /// Particle words +108/+112/+116.
    pub acceleration_bits: [u32; 3],
    /// Particle words +88/+104/+120, preserved when the callback omits them.
    pub homogeneous_bits: [u32; 3],
}

/// FPSCR is execution-context state, not particle-owned state. Supported
/// controls are RN/ties-even, FZ=0, DN=0, disabled traps and scalar mode.
/// Existing cumulative exception flags, QC and NZCV are preserved/updated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceAngularFpState {
    pub fpscr: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceAngularSelection {
    Static,
    Kinematic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceAngularInitialization {
    pub selection: ForceAngularSelection,
    pub rng_draws: u8,
}

fn validate_fp(state: ForceAngularFpState) -> Result<(), String> {
    if state.fpscr & !SUPPORTED_FPSCR != 0 {
        return Err(
            "Angular FPSCR controls require RN, FZ=0, DN=0, no traps and scalar mode".into(),
        );
    }
    Ok(())
}

fn finite_normal_or_zero(bits: u32) -> Result<(), String> {
    let exponent = bits & 0x7F80_0000;
    if exponent == 0x7F80_0000 {
        return Err("Angular nonfinite operands are outside the proved scalar domain".into());
    }
    if exponent == 0 && bits & 0x007F_FFFF != 0 {
        return Err("Angular subnormal operands are outside the proved scalar domain".into());
    }
    Ok(())
}

/// Exact integer significand rounding prevents host FENV, FMA contraction and
/// FTZ behavior from changing a scalar source result. This bounded domain
/// deliberately rejects nonzero subnormal/overflowing results before commit.
fn rounded(
    negative: bool,
    magnitude: u128,
    power: i32,
    fp: &mut ForceAngularFpState,
) -> Result<u32, String> {
    if magnitude == 0 {
        return Ok(u32::from(negative) << 31);
    }
    let top = 127 - magnitude.leading_zeros() as i32;
    let mut exponent = top + power;
    if exponent < -126 {
        return Err("Angular arithmetic produced an unproved subnormal result".into());
    }
    if exponent > 127 {
        return Err("Angular arithmetic overflowed finite binary32".into());
    }
    let mut significand = if top <= 23 {
        magnitude << (23 - top)
    } else {
        let shift = (top - 23) as u32;
        let remainder = magnitude & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        let high = magnitude >> shift;
        if remainder != 0 {
            fp.fpscr |= INEXACT;
        }
        high + u128::from(remainder > half || (remainder == half && high & 1 != 0))
    };
    if significand == 1u128 << 24 {
        significand >>= 1;
        exponent += 1;
        if exponent > 127 {
            return Err("Angular rounded arithmetic overflowed finite binary32".into());
        }
    }
    Ok((u32::from(negative) << 31)
        | ((exponent + 127) as u32) << 23
        | (significand as u32 & 0x007F_FFFF))
}

pub(crate) fn add(a: u32, b: u32, fp: &mut ForceAngularFpState) -> Result<u32, String> {
    finite_normal_or_zero(a)?;
    finite_normal_or_zero(b)?;
    let (aa, bb) = (a & !SIGN, b & !SIGN);
    if aa == 0 && bb == 0 {
        return Ok(a & b & SIGN);
    }
    if aa == 0 {
        return Ok(b);
    }
    if bb == 0 {
        return Ok(a);
    }
    let ea = ((a >> 23) & 255) as i32;
    let eb = ((b >> 23) & 255) as i32;
    // With 24-bit significands a gap above 100 cannot change an RN result,
    // including subtraction at a binade boundary. It does set sticky IXC.
    if (ea - eb).abs() > 100 {
        fp.fpscr |= INEXACT;
        return Ok(if ea > eb { a } else { b });
    }
    let exponent = ea.min(eb);
    let ma = u128::from((a & 0x007F_FFFF) | 0x0080_0000) << (ea - exponent);
    let mb = u128::from((b & 0x007F_FFFF) | 0x0080_0000) << (eb - exponent);
    let (negative, magnitude) = if (a ^ b) & SIGN == 0 {
        (a & SIGN != 0, ma + mb)
    } else if ma >= mb {
        (ma > mb && a & SIGN != 0, ma - mb)
    } else {
        (b & SIGN != 0, mb - ma)
    };
    rounded(negative, magnitude, exponent - 150, fp)
}

pub(crate) fn sub(a: u32, b: u32, fp: &mut ForceAngularFpState) -> Result<u32, String> {
    add(a, b ^ SIGN, fp)
}

pub(crate) fn mul(a: u32, b: u32, fp: &mut ForceAngularFpState) -> Result<u32, String> {
    finite_normal_or_zero(a)?;
    finite_normal_or_zero(b)?;
    let negative = (a ^ b) & SIGN != 0;
    if a & !SIGN == 0 || b & !SIGN == 0 {
        return Ok(u32::from(negative) << 31);
    }
    let ma = u128::from((a & 0x007F_FFFF) | 0x0080_0000);
    let mb = u128::from((b & 0x007F_FFFF) | 0x0080_0000);
    let power = ((a >> 23) & 255) as i32 + ((b >> 23) & 255) as i32 - 300;
    rounded(negative, ma * mb, power, fp)
}

fn selected(
    definition: &ForceAngularDefinition,
    fp: &mut ForceAngularFpState,
) -> Result<ForceAngularSelection, String> {
    match definition.mode {
        0 => Ok(ForceAngularSelection::Static),
        1 => {
            for property in [definition.velocity_degrees, definition.acceleration_degrees] {
                for bits in property
                    .base_bits
                    .into_iter()
                    .chain(property.random_amplitude_bits)
                {
                    finite_normal_or_zero(bits)?;
                    let absolute = bits & !SIGN;
                    let flags = if absolute < MOTION_EPSILON {
                        0x8000_0000
                    } else if absolute == MOTION_EPSILON {
                        0x6000_0000
                    } else {
                        0x2000_0000
                    };
                    fp.fpscr = (fp.fpscr & !NZCV) | flags;
                    if absolute >= MOTION_EPSILON {
                        return Ok(ForceAngularSelection::Kinematic);
                    }
                }
            }
            Ok(ForceAngularSelection::Static)
        }
        _ => Err("Angular curve/other selectors require a separate native operation".into()),
    }
}

/// Select ordinary source callbacks without changing state on rejected input.
pub fn select_force_angular(
    definition: &ForceAngularDefinition,
    fp: &mut ForceAngularFpState,
) -> Result<ForceAngularSelection, String> {
    validate_fp(*fp)?;
    let mut next_fp = *fp;
    let selection = selected(definition, &mut next_fp)?;
    *fp = next_fp;
    Ok(selection)
}

fn sample(
    property: ForceAngularProperty,
    rng: &mut [u32; 4],
    fp: &mut ForceAngularFpState,
) -> Result<[u32; 3], String> {
    let mut values = [0; 3];
    for (axis, value) in values.iter_mut().enumerate() {
        let amplitude = property.random_amplitude_bits[axis];
        let base = property.base_bits[axis];
        finite_normal_or_zero(base)?;
        finite_normal_or_zero(amplitude)?;
        let uniform = sub(ONE | (advance_force_effect_rng(rng) >> 9), ONE, fp)?;
        let twice = add(amplitude, amplitude, fp)?;
        let product = mul(uniform, twice, fp)?;
        let accumulated = add(base, product, fp)?;
        *value = sub(accumulated, amplitude, fp)?;
    }
    Ok(values)
}

/// Execute the selected initializer. Caller supplies the current model RNG;
/// all three mutable inputs commit together only after every operation succeeds.
/// Old inactive particle words are neither validated nor normalized.
pub fn initialize_force_angular(
    definition: &ForceAngularDefinition,
    state: &mut ForceAngularState,
    shared_model_rng: &mut [u32; 4],
    fp: &mut ForceAngularFpState,
) -> Result<ForceAngularInitialization, String> {
    validate_fp(*fp)?;
    let mut next = *state;
    let mut next_rng = *shared_model_rng;
    let mut next_fp = *fp;
    let selection = selected(definition, &mut next_fp)?;
    next.angle_bits = sample(definition.angle_degrees, &mut next_rng, &mut next_fp)?;
    next.homogeneous_bits[0] = ONE;
    if selection == ForceAngularSelection::Kinematic {
        next.velocity_bits = sample(definition.velocity_degrees, &mut next_rng, &mut next_fp)?;
        next.acceleration_bits =
            sample(definition.acceleration_degrees, &mut next_rng, &mut next_fp)?;
        next.homogeneous_bits[1] = ONE;
        next.homogeneous_bits[2] = ONE;
    }
    for bits in &mut next.angle_bits {
        *bits = mul(*bits, FORCE_NATIVE_DEG_TO_RAD.to_bits(), &mut next_fp)?;
    }
    if selection == ForceAngularSelection::Kinematic {
        for bits in next
            .velocity_bits
            .iter_mut()
            .chain(next.acceleration_bits.iter_mut())
        {
            *bits = mul(*bits, FORCE_NATIVE_DEG_TO_RAD.to_bits(), &mut next_fp)?;
        }
    }
    *state = next;
    *shared_model_rng = next_rng;
    *fp = next_fp;
    Ok(ForceAngularInitialization {
        selection,
        rng_draws: if selection == ForceAngularSelection::Static {
            3
        } else {
            9
        },
    })
}

/// Execute the selected update with the caller's actual context+8 bits.
/// Birth-age adjustment/restoration, eligibility and age wrapping stay outside.
/// An absent static callback reads no particle/delta/FP operands at all.
pub fn advance_force_angular(
    selection: ForceAngularSelection,
    state: &mut ForceAngularState,
    context_delta_bits: u32,
    fp: &mut ForceAngularFpState,
) -> Result<(), String> {
    if selection == ForceAngularSelection::Static {
        return Ok(());
    }
    validate_fp(*fp)?;
    finite_normal_or_zero(context_delta_bits)?;
    let mut next = *state;
    let mut next_fp = *fp;
    for axis in 0..3 {
        let acceleration_delta = mul(
            state.acceleration_bits[axis],
            context_delta_bits,
            &mut next_fp,
        )?;
        let half_acceleration_delta = mul(acceleration_delta, HALF, &mut next_fp)?;
        let midpoint_velocity = add(
            state.velocity_bits[axis],
            half_acceleration_delta,
            &mut next_fp,
        )?;
        let displacement = mul(midpoint_velocity, context_delta_bits, &mut next_fp)?;
        next.angle_bits[axis] = add(state.angle_bits[axis], displacement, &mut next_fp)?;
        next.velocity_bits[axis] =
            add(state.velocity_bits[axis], acceleration_delta, &mut next_fp)?;
    }
    *state = next;
    *fp = next_fp;
    Ok(())
}
