//! Exact bounded VFP arithmetic for the source u32-division support routine.
//!
//! EXVS Mod Project / kjjkjjzyayufqza, OB-or-earlier in-repository work only;
//! read AGENTS.md and ACCEPTABLE_USE.md before adapting this source. Arithmetic
//! uses integer significands and remainders, never a guessed host f64 division.
//! NaN, infinity, negative operands and unproved FPSCR modes fail explicitly.

const FRACTION_MASK: u64 = (1u64 << 52) - 1;
const IXC: u32 = 1 << 4;
const EXCEPTION_ENABLES: u32 = 0x0000_9f00;
const VECTOR_FIELDS: u32 = 0x0037_0000;

fn error(message: &str) -> String {
    format!("Force VFP subset: {message}")
}

fn scalar_mode(fpscr: u32) -> Result<(), String> {
    if fpscr & EXCEPTION_ENABLES != 0 {
        return Err(error("enabled FP exception traps are unsupported"));
    }
    if fpscr & VECTOR_FIELDS != 0 {
        return Err(error("VFP vector length/stride mode is unsupported"));
    }
    Ok(())
}

/// VCVT.F64.U32 reads a raw unsigned integer from a single-register lane.
/// Every u32 is exactly representable in binary64, regardless of rounding mode.
pub fn uint32_to_double(value: u32, fpscr: u32) -> Result<(u64, u32), String> {
    scalar_mode(fpscr)?;
    if value == 0 {
        return Ok((0, fpscr));
    }
    let exponent = 31 - value.leading_zeros();
    let significand = u64::from(value) << (52 - exponent);
    Ok((
        (u64::from(exponent + 1023) << 52) | (significand & FRACTION_MASK),
        fpscr,
    ))
}

fn exact_unsigned_origin(bits: u64) -> Result<u32, String> {
    if bits == 0 {
        return Ok(0);
    }
    if bits >> 63 != 0 {
        return Err(error(
            "negative/negative-zero operand is outside u32 origin",
        ));
    }
    let exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
    if !(0..=31).contains(&exponent) {
        return Err(error(
            "nonfinite/fractional/out-of-range u32-origin operand",
        ));
    }
    let significand = (1u64 << 52) | (bits & FRACTION_MASK);
    let discarded = 52 - exponent as u32;
    if significand & ((1u64 << discarded) - 1) != 0 {
        return Err(error("division operand is not an exact u32 value"));
    }
    u32::try_from(significand >> discarded).map_err(|_| error("division operand exceeds u32"))
}

/// VDIV.F64 for the proved domain: nonnegative exact-u32 operands and nonzero
/// denominator. Implements RN-even, +infinity, -infinity and zero modes exactly.
/// Source division-by-zero branches before this instruction; it is not emulated
/// by manufacturing NaN/Inf or guessing an imported failure routine's behavior.
pub fn divide_unsigned_origin(
    numerator_bits: u64,
    denominator_bits: u64,
    fpscr: u32,
) -> Result<(u64, u32), String> {
    scalar_mode(fpscr)?;
    let numerator = exact_unsigned_origin(numerator_bits)?;
    let denominator = exact_unsigned_origin(denominator_bits)?;
    if denominator == 0 {
        return Err(error("zero denominator is outside the proved FP path"));
    }
    if numerator == 0 {
        return Ok((0, fpscr));
    }
    let mut exponent =
        (31 - numerator.leading_zeros()) as i32 - (31 - denominator.leading_zeros()) as i32;
    let below_power = if exponent >= 0 {
        u128::from(numerator) < (u128::from(denominator) << exponent as u32)
    } else {
        (u128::from(numerator) << (-exponent) as u32) < u128::from(denominator)
    };
    if below_power {
        exponent -= 1;
    }
    // The u32 ratio has exponent -32..31, so its normalized 53-bit quotient
    // requires a numerator shift of 21..84, safely within this u128 bound.
    let shift = u32::try_from(52 - exponent).map_err(|_| error("ratio exponent"))?;
    let scaled = u128::from(numerator)
        .checked_shl(shift)
        .ok_or_else(|| error("significand shift overflow"))?;
    let denominator = u128::from(denominator);
    let mut significand = scaled / denominator;
    let remainder = scaled % denominator;
    if !(1u128 << 52..1u128 << 53).contains(&significand) {
        return Err(error("ratio normalization failed"));
    }
    let increment = match (fpscr >> 22) & 3 {
        0 => remainder * 2 > denominator || (remainder * 2 == denominator && significand & 1 != 0),
        1 => remainder != 0,
        2 | 3 => false, // Positive numbers: toward -infinity and zero coincide.
        _ => unreachable!(),
    };
    if increment {
        significand += 1;
    }
    if significand == 1u128 << 53 {
        significand >>= 1;
        exponent += 1;
    }
    let biased = u64::try_from(exponent + 1023).map_err(|_| error("ratio exponent"))?;
    let result = (biased << 52) | ((significand as u64) & FRACTION_MASK);
    Ok((result, fpscr | if remainder != 0 { IXC } else { 0 }))
}

/// VCVT.U32.F64, the source encoding's round-toward-zero form (not VCVTR).
/// The proved ratio range is positive normal binary64 with exponent -32..31.
pub fn double_to_uint32_zero(bits: u64, fpscr: u32) -> Result<(u32, u32), String> {
    scalar_mode(fpscr)?;
    if bits == 0 {
        return Ok((0, fpscr));
    }
    if bits >> 63 != 0 {
        return Err(error("negative conversion is outside the proved domain"));
    }
    let exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
    if !(-32..=31).contains(&exponent) {
        return Err(error("nonfinite/subnormal/out-of-range conversion"));
    }
    if exponent < 0 {
        return Ok((0, fpscr | IXC));
    }
    let significand = (1u64 << 52) | (bits & FRACTION_MASK);
    let shift = 52 - exponent as u32;
    let integer = significand >> shift;
    let inexact = significand & ((1u64 << shift) - 1) != 0;
    let integer = u32::try_from(integer).map_err(|_| error("conversion exceeds u32"))?;
    Ok((integer, fpscr | if inexact { IXC } else { 0 }))
}
