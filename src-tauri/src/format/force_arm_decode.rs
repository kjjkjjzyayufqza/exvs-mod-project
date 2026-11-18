//! Byte-to-IR validation for EXVS Mod Project's bounded Force native pipeline.
//!
//! This in-repository OB-or-earlier adapter belongs to kjjkjjzyayufqza's project;
//! AGENTS.md and ACCEPTABLE_USE.md govern adaptations. A maintained Rust decoder
//! supplies typed fields; this layer accepts a narrower explicit execution subset.

use super::{force_arm as ir, force_native_reloc::RelocatedImage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use yaxpeax_arch::{Decoder, U8Reader};
use yaxpeax_arm::armv7::{
    ConditionCode as NativeCondition, InstDecoder, Opcode as NativeOpcode,
    Operand as NativeOperand, RegShift, RegShiftStyle, ShiftStyle,
};

const MAX_INSTRUCTIONS: usize = 262_144;
const MAX_EDGES: usize = 1_048_576;

fn error(message: impl std::fmt::Display) -> String {
    format!("Force ARM decode: {message}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeSite {
    pub address: u32,
    pub thumb: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeLimits {
    pub instructions: usize,
    pub edges: usize,
    pub pending: usize,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            instructions: 4096,
            edges: 16_384,
            pending: 4096,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeEdge {
    pub source: DecodeSite,
    pub target: Option<DecodeSite>,
    pub kind: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeGap {
    pub site: DecodeSite,
    pub reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeGraph {
    pub instructions: Vec<ir::Instruction>,
    pub edges: Vec<DecodeEdge>,
    pub gaps: Vec<DecodeGap>,
    /// No unresolved edge or unsupported decode was encountered, not game parity.
    pub complete: bool,
}

fn register(r: u8) -> ir::Operand {
    ir::Operand::Register {
        register: r,
        shift: None,
    }
}
fn immediate(value: u32) -> ir::Operand {
    ir::Operand::Immediate { value, carry: None }
}

fn shifted(s: RegShift) -> (u8, Option<ir::Shift>) {
    let (r, style, amount) = match s.into_shift() {
        RegShiftStyle::RegImm(s) => (
            s.shiftee().number(),
            s.stype(),
            ir::ShiftAmount::Immediate(u32::from(s.imm())),
        ),
        RegShiftStyle::RegReg(s) => (
            s.shiftee().number(),
            s.stype(),
            ir::ShiftAmount::Register(s.shifter().number()),
        ),
    };
    let kind = match style {
        ShiftStyle::LSL => ir::ShiftKind::Lsl,
        ShiftStyle::LSR => ir::ShiftKind::Lsr,
        ShiftStyle::ASR => ir::ShiftKind::Asr,
        ShiftStyle::ROR => ir::ShiftKind::Ror,
        ShiftStyle::RRX => ir::ShiftKind::Rrx,
    };
    let noop = matches!(style, ShiftStyle::LSL) && matches!(amount, ir::ShiftAmount::Immediate(0));
    (
        r,
        if noop {
            None
        } else {
            Some(ir::Shift { kind, amount })
        },
    )
}

fn condition(c: NativeCondition) -> ir::Condition {
    match c {
        NativeCondition::EQ => ir::Condition::Eq,
        NativeCondition::NE => ir::Condition::Ne,
        NativeCondition::HS => ir::Condition::Hs,
        NativeCondition::LO => ir::Condition::Lo,
        NativeCondition::MI => ir::Condition::Mi,
        NativeCondition::PL => ir::Condition::Pl,
        NativeCondition::VS => ir::Condition::Vs,
        NativeCondition::VC => ir::Condition::Vc,
        NativeCondition::HI => ir::Condition::Hi,
        NativeCondition::LS => ir::Condition::Ls,
        NativeCondition::GE => ir::Condition::Ge,
        NativeCondition::LT => ir::Condition::Lt,
        NativeCondition::GT => ir::Condition::Gt,
        NativeCondition::LE => ir::Condition::Le,
        NativeCondition::AL => ir::Condition::Al,
    }
}

fn opcode(op: NativeOpcode) -> Result<ir::Opcode, String> {
    use ir::Opcode as I;
    use NativeOpcode as N;
    Ok(match op {
        N::MOV => I::Mov,
        N::MVN => I::Mvn,
        N::MOVT => I::Movt,
        N::ADD => I::Add,
        N::ADC => I::Adc,
        N::SUB => I::Sub,
        N::SBC => I::Sbc,
        N::RSB => I::Rsb,
        N::AND => I::And,
        N::ORR => I::Orr,
        N::EOR => I::Eor,
        N::BIC => I::Bic,
        N::CMP => I::Cmp,
        N::CMN => I::Cmn,
        N::TST => I::Tst,
        N::TEQ => I::Teq,
        N::MUL => I::Mul,
        N::MLA => I::Mla,
        N::SMULL => I::Smull,
        N::UMULL => I::Umull,
        N::LSL => I::Lsl,
        N::LSR => I::Lsr,
        N::ASR => I::Asr,
        N::ROR => I::Ror,
        N::PUSH => I::Push,
        N::POP => I::Pop,
        N::LDR => I::Ldr,
        N::LDRB => I::Ldrb,
        N::LDRH => I::Ldrh,
        N::LDRSB => I::Ldrsb,
        N::LDRSH => I::Ldrsh,
        N::LDRD => I::Ldrd,
        N::STR => I::Str,
        N::STRB => I::Strb,
        N::STRH => I::Strh,
        N::STRD => I::Strd,
        N::B => I::B,
        N::BL => I::Bl,
        N::BX => I::Bx,
        N::BLX => I::Blx,
        N::CBZ => I::Cbz,
        N::CBNZ => I::Cbnz,
        N::NOP => I::Nop,
        N::CLZ => I::Clz,
        N::UBFX => I::Ubfx,
        N::BFI => I::Bfi,
        N::BFC => I::Bfc,
        N::UXTB => I::Uxtb,
        N::UXTH => I::Uxth,
        N::SXTB => I::Sxtb,
        N::SXTH => I::Sxth,
        _ => return Err(error(format!("unsupported opcode {op:?}"))),
    })
}

fn memory_operand(
    base: u8,
    index: Option<u8>,
    displacement: i32,
    subtract_index: bool,
    shift: Option<ir::Shift>,
) -> ir::Operand {
    ir::Operand::Memory {
        base,
        index,
        displacement,
        subtract_index,
        shift,
    }
}

fn signed_bits(value: u32, bits: u32) -> u32 {
    (((value << (32 - bits)) as i32) >> (32 - bits)) as u32
}

fn branch_target(bytes: &[u8], site: DecodeSite, opcode: NativeOpcode) -> Result<u32, String> {
    let first = u16::from_le_bytes([bytes[0], bytes[1]]);
    if !site.thumb {
        let word = u32::from_le_bytes(bytes.try_into().map_err(|_| error("ARM branch width"))?);
        if matches!(opcode, NativeOpcode::BLX) && word & 0xfe00_0000 == 0xfa00_0000 {
            let displacement = ((word & 0x00ff_ffff) << 2) | ((word >> 23) & 2);
            return Ok(site
                .address
                .wrapping_add(8)
                .wrapping_add(signed_bits(displacement, 26))
                | 1);
        }
        if matches!(opcode, NativeOpcode::B | NativeOpcode::BL)
            && word & 0x0e00_0000 == 0x0a00_0000
            && word >> 28 != 15
        {
            return Ok(site
                .address
                .wrapping_add(8)
                .wrapping_add(signed_bits((word & 0x00ff_ffff) << 2, 26)));
        }
        return Err(error("unsupported ARM branch encoding"));
    }
    if bytes.len() == 2 {
        let displacement = if matches!(opcode, NativeOpcode::B) && first & 0xf800 == 0xe000 {
            signed_bits(u32::from(first & 0x7ff) << 1, 12)
        } else if matches!(opcode, NativeOpcode::B)
            && first & 0xf000 == 0xd000
            && (first >> 8) & 15 < 14
        {
            signed_bits(u32::from(first & 255) << 1, 9)
        } else if matches!(opcode, NativeOpcode::CBZ | NativeOpcode::CBNZ)
            && first & 0xf500 == 0xb100
        {
            (u32::from((first >> 9) & 1) << 6) | (u32::from((first >> 3) & 31) << 1)
        } else {
            return Err(error("unsupported Thumb16 branch encoding"));
        };
        return Ok(site.address.wrapping_add(4).wrapping_add(displacement));
    }
    let second = u16::from_le_bytes([bytes[2], bytes[3]]);
    if first & 0xf800 != 0xf000 {
        return Err(error("unsupported Thumb32 branch prefix"));
    }
    let s = u32::from((first >> 10) & 1);
    let j1 = u32::from((second >> 13) & 1);
    let j2 = u32::from((second >> 11) & 1);
    if matches!(opcode, NativeOpcode::B) && second & 0xd000 == 0x8000 && (first >> 6) & 15 < 14 {
        let displacement = (s << 20)
            | (j2 << 19)
            | (j1 << 18)
            | (u32::from(first & 63) << 12)
            | (u32::from(second & 0x7ff) << 1);
        return Ok(site
            .address
            .wrapping_add(4)
            .wrapping_add(signed_bits(displacement, 21)));
    }
    let exchange = matches!(opcode, NativeOpcode::BLX) && second & 0xd001 == 0xc000;
    let ordinary = (matches!(opcode, NativeOpcode::B) && second & 0xd000 == 0x9000)
        || (matches!(opcode, NativeOpcode::BL) && second & 0xd000 == 0xd000);
    if !exchange && !ordinary {
        return Err(error("unsupported Thumb32 branch form"));
    }
    let i1 = (j1 ^ s ^ 1) & 1;
    let i2 = (j2 ^ s ^ 1) & 1;
    let displacement = (s << 24)
        | (i1 << 23)
        | (i2 << 22)
        | (u32::from(first & 0x3ff) << 12)
        | (u32::from(second & 0x7ff) << 1);
    let base = site.address.wrapping_add(4);
    Ok((if exchange { base & !3 } else { base }).wrapping_add(signed_bits(displacement, 25)))
}

fn mapped_operand(
    op: NativeOperand,
    site: DecodeSite,
    native: NativeOpcode,
    bytes: &[u8],
) -> Result<ir::Operand, String> {
    Ok(match op {
        NativeOperand::Reg(r) => register(r.number()),
        NativeOperand::Imm12(n) => immediate(u32::from(n)),
        NativeOperand::Imm32(n) => immediate(n),
        NativeOperand::BranchOffset(_) | NativeOperand::BranchThumbOffset(_) => {
            immediate(branch_target(bytes, site, native)?)
        }
        NativeOperand::RegShift(s) => {
            let (register, shift) = shifted(s);
            ir::Operand::Register { register, shift }
        }
        NativeOperand::RegDeref(r) => memory_operand(r.number(), None, 0, false, None),
        NativeOperand::RegDerefPreindexOffset(r, n, add, false) => memory_operand(
            r.number(),
            None,
            if add { i32::from(n) } else { -i32::from(n) },
            false,
            None,
        ),
        NativeOperand::RegDerefPreindexReg(r, index, add, false) => {
            memory_operand(r.number(), Some(index.number()), 0, !add, None)
        }
        NativeOperand::RegDerefPreindexRegShift(r, s, add, false) => {
            let (index, shift) = shifted(s);
            memory_operand(r.number(), Some(index), 0, !add, shift)
        }
        // Writeback/post-index forms are intentionally not accepted in this profile.
        _ => return Err(error(format!("unsupported operand/form {op:?}"))),
    })
}

fn raw_bytes(image: &RelocatedImage, site: DecodeSite) -> Result<&[u8], String> {
    if site.address & 1 != 0 || (!site.thumb && site.address & 3 != 0) {
        return Err(error("ISA/address alignment mismatch"));
    }
    for segment in &image.segments {
        let Some(offset) = site.address.checked_sub(segment.runtime_address) else {
            continue;
        };
        if offset < segment.file_bytes && segment.flags & 1 != 0 {
            let count = (segment.file_bytes - offset).min(4) as usize;
            if count < if site.thumb { 2 } else { 4 } {
                return Err(error("truncated instruction at segment end"));
            }
            return segment
                .bytes()
                .get(offset as usize..offset as usize + count)
                .ok_or_else(|| error("inconsistent segment payload"));
        }
    }
    Err(error(
        "instruction is not file-backed executable image data",
    ))
}

fn compare_opcode(op: ir::Opcode) -> bool {
    matches!(
        op,
        ir::Opcode::Cmp | ir::Opcode::Cmn | ir::Opcode::Tst | ir::Opcode::Teq
    )
}

fn raw_condition(bits: u32, thumb: bool) -> Result<ir::Condition, String> {
    let condition = bits >> 28;
    if thumb && condition != 14 {
        return Err(error("invalid Thumb VFP condition prefix"));
    }
    Ok(match condition {
        0 => ir::Condition::Eq,
        1 => ir::Condition::Ne,
        2 => ir::Condition::Hs,
        3 => ir::Condition::Lo,
        4 => ir::Condition::Mi,
        5 => ir::Condition::Pl,
        6 => ir::Condition::Vs,
        7 => ir::Condition::Vc,
        8 => ir::Condition::Hi,
        9 => ir::Condition::Ls,
        10 => ir::Condition::Ge,
        11 => ir::Condition::Lt,
        12 => ir::Condition::Gt,
        13 => ir::Condition::Le,
        14 => ir::Condition::Al,
        _ => return Err(error("reserved VFP condition")),
    })
}

fn vfp_operand(index: u8, double: bool) -> ir::Operand {
    ir::Operand::Vfp { index, double }
}

fn decode_vfp(bytes: &[u8], site: DecodeSite) -> Option<Result<ir::Instruction, String>> {
    if bytes.len() < 4 {
        return None;
    }
    let first = u16::from_le_bytes([bytes[0], bytes[1]]);
    let second = u16::from_le_bytes([bytes[2], bytes[3]]);
    let bits = if site.thumb {
        (u32::from(first) << 16) | u32::from(second)
    } else {
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    };
    let d = (((bits >> 12) & 15) | (((bits >> 22) & 1) << 4)) as u8;
    let sd = ((((bits >> 12) & 15) << 1) | ((bits >> 22) & 1)) as u8;
    let m = ((bits & 15) | (((bits >> 5) & 1) << 4)) as u8;
    let sm = (((bits & 15) << 1) | ((bits >> 5) & 1)) as u8;
    let decoded = if bits & 0x0fbf_0fd0 == 0x0eb8_0b40 {
        (
            ir::Opcode::VcvtF64U32,
            "vcvt.f64.u32",
            vec![vfp_operand(d, true), vfp_operand(sm, false)],
        )
    } else if bits & 0x0fbf_0fd0 == 0x0ebc_0bc0 {
        (
            ir::Opcode::VcvtU32F64,
            "vcvt.u32.f64",
            vec![vfp_operand(sd, false), vfp_operand(m, true)],
        )
    } else if bits & 0x0fb0_0f50 == 0x0e80_0b00 {
        let n = (((bits >> 16) & 15) | (((bits >> 7) & 1) << 4)) as u8;
        (
            ir::Opcode::VdivF64,
            "vdiv.f64",
            vec![
                vfp_operand(d, true),
                vfp_operand(n, true),
                vfp_operand(m, true),
            ],
        )
    } else if bits & 0x0fe0_0f7f == 0x0e00_0a10 {
        let core = ((bits >> 12) & 15) as u8;
        if core == 15 {
            return Some(Err(error("VMOV PC core register unsupported")));
        }
        let single = ((((bits >> 16) & 15) << 1) | ((bits >> 7) & 1)) as u8;
        let operands = if bits & (1 << 20) == 0 {
            vec![vfp_operand(single, false), register(core)]
        } else {
            vec![register(core), vfp_operand(single, false)]
        };
        (ir::Opcode::Vmov, "vmov", operands)
    } else if bits & 0x0fe0_0fd0 == 0x0c40_0b10 {
        let low = ((bits >> 12) & 15) as u8;
        let high = ((bits >> 16) & 15) as u8;
        if low == 15 || high == 15 || low == high {
            return Some(Err(error("VMOV pair register form unsupported")));
        }
        let operands = if bits & (1 << 20) == 0 {
            vec![vfp_operand(m, true), register(low), register(high)]
        } else {
            vec![register(low), register(high), vfp_operand(m, true)]
        };
        (ir::Opcode::Vmov, "vmov", operands)
    } else {
        return None;
    };
    Some(
        raw_condition(bits, site.thumb).map(|condition| ir::Instruction {
            address: site.address,
            thumb: site.thumb,
            bytes: bytes[..4].to_vec(),
            mnemonic: decoded.1.into(),
            opcode: decoded.0,
            condition,
            update_flags: false,
            writeback: false,
            post_index: false,
            operands: decoded.2,
        }),
    )
}

fn decode_bitfield_insert(
    bytes: &[u8],
    site: DecodeSite,
) -> Option<Result<ir::Instruction, String>> {
    if bytes.len() < 4 {
        return None;
    }
    let word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let (source, target, lsb, msb, condition) = if site.thumb {
        let first = u16::from_le_bytes([bytes[0], bytes[1]]);
        let second = u16::from_le_bytes([bytes[2], bytes[3]]);
        if first & 0xfff0 != 0xf360 {
            return None;
        }
        if second & 0x8020 != 0 {
            return Some(Err(error("reserved Thumb bitfield encoding")));
        }
        (
            (first & 15) as u8,
            ((second >> 8) & 15) as u8,
            u32::from(((second >> 12) & 7) << 2 | ((second >> 6) & 3)),
            u32::from(second & 31),
            ir::Condition::Al,
        )
    } else {
        if word & 0x0fe0_0070 != 0x07c0_0010 {
            return None;
        }
        if word >> 28 == 15 {
            return Some(Err(error("reserved ARM bitfield condition")));
        }
        (
            (word & 15) as u8,
            ((word >> 12) & 15) as u8,
            (word >> 7) & 31,
            (word >> 16) & 31,
            match raw_condition(word, false) {
                Ok(value) => value,
                Err(error) => return Some(Err(error)),
            },
        )
    };
    if target == 15 || (site.thumb && (target == 13 || source == 13)) {
        return Some(Err(error("PC or Thumb SP bitfield form outside profile")));
    }
    if msb < lsb {
        return Some(Err(error("invalid encoded bitfield range")));
    }
    // BFI/BFC store the inclusive most-significant bit, not a width. Rn=PC
    // selects the zero-source BFC alias and must not become an integer operand.
    let clear = source == 15;
    let mut operands = vec![register(target)];
    if !clear {
        operands.push(register(source));
    }
    operands.extend([immediate(lsb), immediate(msb - lsb + 1)]);
    Some(Ok(ir::Instruction {
        address: site.address,
        thumb: site.thumb,
        bytes: bytes[..4].to_vec(),
        mnemonic: if clear { "bfc" } else { "bfi" }.into(),
        opcode: if clear {
            ir::Opcode::Bfc
        } else {
            ir::Opcode::Bfi
        },
        condition,
        update_flags: false,
        writeback: false,
        post_index: false,
        operands,
    }))
}

fn decode_post_ldr(bytes: &[u8], site: DecodeSite) -> Option<Result<ir::Instruction, String>> {
    if !site.thumb || bytes.len() < 4 {
        return None;
    }
    let first = u16::from_le_bytes([bytes[0], bytes[1]]);
    let second = u16::from_le_bytes([bytes[2], bytes[3]]);
    if first & 0xfff0 != 0xf850 || second & 0x0f00 != 0x0b00 {
        return None;
    }
    let base = (first & 15) as u8;
    let target = (second >> 12) as u8;
    if base == 15 || target == 15 || base == target {
        return Some(Err(error("unpredictable/PC post-index LDR form")));
    }
    Some(Ok(ir::Instruction {
        address: site.address,
        thumb: true,
        bytes: bytes[..4].to_vec(),
        mnemonic: "ldr".into(),
        opcode: ir::Opcode::Ldr,
        condition: ir::Condition::Al,
        update_flags: false,
        writeback: true,
        post_index: true,
        operands: vec![
            register(target),
            memory_operand(base, None, 0, false, None),
            immediate(u32::from(second & 255)),
        ],
    }))
}

fn canonicalize(i: &mut ir::Instruction) -> Result<(), String> {
    // Some producers spell an unflagged 16-bit immediate MOVW as MOV. These
    // operations are equivalent only for the actual MOVW encoding and value.
    if matches!(i.opcode, ir::Opcode::Mov) && !i.update_flags && i.bytes.len() == 4 {
        let first = u16::from_le_bytes([i.bytes[0], i.bytes[1]]);
        let word = u32::from_le_bytes(
            i.bytes
                .as_slice()
                .try_into()
                .map_err(|_| error("MOVW width"))?,
        );
        let encoded_movw = if i.thumb {
            first & 0xfbf0 == 0xf240
        } else {
            word & 0x0ff0_0000 == 0x0300_0000
        };
        if encoded_movw
            && matches!(
                i.operands.as_slice(),
                [
                    ir::Operand::Register { shift: None, .. },
                    ir::Operand::Immediate {
                        value: 0..=65535,
                        ..
                    }
                ]
            )
        {
            i.opcode = ir::Opcode::Movw;
        }
    }
    // Make implicit-destination and shifted-MOV aliases structurally unambiguous.
    if matches!(i.opcode, ir::Opcode::Mov) && i.operands.len() == 2 {
        if let ir::Operand::Register {
            register,
            shift: Some(s),
        } = i.operands[1].clone()
        {
            i.opcode = match s.kind {
                ir::ShiftKind::Lsl => ir::Opcode::Lsl,
                ir::ShiftKind::Lsr => ir::Opcode::Lsr,
                ir::ShiftKind::Asr => ir::Opcode::Asr,
                ir::ShiftKind::Ror => ir::Opcode::Ror,
                ir::ShiftKind::Rrx => return Err(error("standalone RRX form unsupported")),
            };
            i.operands[1] = self::register(register);
            i.operands.push(match s.amount {
                ir::ShiftAmount::Immediate(n) => immediate(n),
                ir::ShiftAmount::Register(r) => self::register(r),
            });
        }
    }
    if matches!(
        i.opcode,
        ir::Opcode::Add
            | ir::Opcode::Adc
            | ir::Opcode::Sub
            | ir::Opcode::Sbc
            | ir::Opcode::Rsb
            | ir::Opcode::And
            | ir::Opcode::Orr
            | ir::Opcode::Eor
            | ir::Opcode::Bic
            | ir::Opcode::Mul
            | ir::Opcode::Lsl
            | ir::Opcode::Lsr
            | ir::Opcode::Asr
            | ir::Opcode::Ror
    ) && i.operands.len() == 2
    {
        i.operands.insert(1, i.operands[0].clone());
    }
    if compare_opcode(i.opcode) {
        i.update_flags = true;
    }
    Ok(())
}

fn validate_form(i: &ir::Instruction) -> Result<(), String> {
    use ir::Opcode as O;
    let n = i.operands.len();
    let expected = match i.opcode {
        O::Nop => 0,
        O::B | O::Bl | O::Bx | O::Blx => 1,
        O::Ldr if i.writeback && i.post_index => 3,
        O::VcvtF64U32 | O::VcvtU32F64 => 2,
        O::VdivF64 => 3,
        O::Vmov if n == 2 || n == 3 => n,
        O::Mov
        | O::Mvn
        | O::Movw
        | O::Movt
        | O::Cmp
        | O::Cmn
        | O::Tst
        | O::Teq
        | O::Clz
        | O::Cbz
        | O::Cbnz
        | O::Uxtb
        | O::Uxth
        | O::Sxtb
        | O::Sxth
        | O::Ldr
        | O::Ldrb
        | O::Ldrh
        | O::Ldrsb
        | O::Ldrsh
        | O::Str
        | O::Strb
        | O::Strh => 2,
        O::Ldrd
        | O::Strd
        | O::Add
        | O::Adc
        | O::Sub
        | O::Sbc
        | O::Rsb
        | O::And
        | O::Orr
        | O::Eor
        | O::Bic
        | O::Mul
        | O::Lsl
        | O::Lsr
        | O::Asr
        | O::Ror
        | O::Bfc => 3,
        O::Mla | O::Smull | O::Umull | O::Ubfx | O::Bfi => 4,
        O::Push | O::Pop if n > 0 && n <= 16 => n,
        _ => return Err(error("unsupported normalized opcode/form")),
    };
    let supported_post = matches!(i.opcode, O::Ldr)
        && i.writeback
        && i.post_index
        && matches!(i.operands.as_slice(), [ir::Operand::Register {register:target,shift:None}, ir::Operand::Memory {base,index:None,displacement:0,subtract_index:false,shift:None}, ir::Operand::Immediate {value:0..=255,carry:None}] if *base < 15 && *target < 15 && base != target);
    if n != expected || ((i.writeback || i.post_index) && !supported_post) {
        return Err(error("unsupported operand count/writeback"));
    }
    if i.thumb
        && matches!(i.opcode, O::Add | O::Sub)
        && i.operands
            .iter()
            .any(|op| matches!(op, ir::Operand::Register { register: 15, .. }))
    {
        return Err(error(
            "Thumb ADR/PC arithmetic requires aligned-PC lowering and is unsupported",
        ));
    }
    if matches!(i.opcode, O::Push | O::Pop) {
        let mut previous = None;
        for operand in &i.operands {
            if let ir::Operand::Register {
                register,
                shift: None,
            } = operand
            {
                if *register == 13
                    || (matches!(i.opcode, O::Push) && *register == 15)
                    || previous.is_some_and(|p| p >= *register)
                {
                    return Err(error("unpredictable stack register list"));
                }
                previous = Some(*register);
            } else {
                return Err(error("invalid stack register operand"));
            }
        }
    }
    let writes_first = !matches!(
        i.opcode,
        O::B | O::Bl
            | O::Bx
            | O::Blx
            | O::Cbz
            | O::Cbnz
            | O::Nop
            | O::Cmp
            | O::Cmn
            | O::Tst
            | O::Teq
            | O::Push
            | O::Pop
            | O::Str
            | O::Strb
            | O::Strh
            | O::Strd
    );
    if writes_first
        && matches!(
            i.operands.first(),
            Some(ir::Operand::Register { register: 15, .. })
        )
        && !matches!(i.opcode, O::Ldr)
    {
        return Err(error("unsupported PC destination"));
    }
    if matches!(i.opcode, O::Bx | O::Blx)
        && matches!(
            i.operands.first(),
            Some(ir::Operand::Register { register: 15, .. })
        )
    {
        return Err(error("PC exchange operand unsupported"));
    }
    if matches!(i.opcode, O::Smull | O::Umull) {
        if let [ir::Operand::Register { register: a, .. }, ir::Operand::Register { register: b, .. }, ..] =
            i.operands.as_slice()
        {
            if a == b || *a == 15 || *b == 15 {
                return Err(error("unpredictable long multiply destinations"));
            }
        }
    }
    Ok(())
}

/// Decode only actual relocated executable bytes; unknown forms fail closed.
pub fn decode_instruction(
    image: &RelocatedImage,
    address: u32,
    thumb: bool,
) -> Result<ir::Instruction, String> {
    let site = DecodeSite { address, thumb };
    let bytes = raw_bytes(image, site)?;
    if let Some(decoded) = decode_bitfield_insert(bytes, site) {
        let instruction = decoded?;
        validate_form(&instruction)?;
        return Ok(instruction);
    }
    if let Some(decoded) = decode_post_ldr(bytes, site) {
        let instruction = decoded?;
        validate_form(&instruction)?;
        return Ok(instruction);
    }
    if let Some(decoded) = decode_vfp(bytes, site) {
        let instruction = decoded?;
        validate_form(&instruction)?;
        return Ok(instruction);
    }
    let decoder = InstDecoder::default()
        .with_thumb_mode(thumb)
        .allow_nonconforming(false);
    let mut reader = U8Reader::new(bytes);
    let native =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decoder.decode(&mut reader)))
            .map_err(|_| error("upstream decoder rejected input by panic"))?
            .map_err(|e| error(format!("decode failure at {address:#x}: {e}")))?;
    let size = if native.thumb() && !native.wide() {
        2
    } else {
        4
    };
    if native.thumb() != thumb || bytes.len() < size {
        return Err(error("decoded width/state mismatch"));
    }
    let bytes = &bytes[..size];
    let mut op;
    let mut operands = Vec::new();
    match native.opcode {
        NativeOpcode::STM(false, true, false, false)
        | NativeOpcode::LDM(true, false, false, false) => {
            if let [NativeOperand::RegWBack(base, true), NativeOperand::RegList(mask), NativeOperand::Nothing, NativeOperand::Nothing] =
                native.operands
            {
                if base.number() != 13 {
                    return Err(error("non-stack block transfer unsupported"));
                }
                op = if matches!(native.opcode, NativeOpcode::STM(..)) {
                    ir::Opcode::Push
                } else {
                    ir::Opcode::Pop
                };
                for r in 0..16 {
                    if mask & (1 << r) != 0 {
                        operands.push(register(r));
                    }
                }
            } else {
                return Err(error("unsupported block transfer form"));
            }
        }
        _ => {
            op = opcode(native.opcode)?;
            let mut ended = false;
            for operand in native.operands {
                if matches!(operand, NativeOperand::Nothing) {
                    ended = true;
                    continue;
                }
                if ended {
                    return Err(error("non-contiguous operand array"));
                }
                if let NativeOperand::RegList(mask) = operand {
                    if !matches!(op, ir::Opcode::Push | ir::Opcode::Pop) {
                        return Err(error("register list outside stack form"));
                    }
                    for r in 0..16 {
                        if mask & (1 << r) != 0 {
                            operands.push(register(r));
                        }
                    }
                } else {
                    operands.push(mapped_operand(operand, site, native.opcode, bytes)?);
                }
            }
        }
    }
    let first = u16::from_le_bytes([bytes[0], bytes[1]]);
    if matches!(op, ir::Opcode::Mov)
        && size == 4
        && ((thumb && first & 0xfbf0 == 0xf240)
            || (!thumb
                && u32::from_le_bytes(bytes.try_into().map_err(|_| error("instruction width"))?)
                    & 0x0ff0_0000
                    == 0x0300_0000))
    {
        op = ir::Opcode::Movw;
    }
    let mut instruction = ir::Instruction {
        address,
        thumb,
        bytes: bytes.to_vec(),
        mnemonic: format!("{:?}", native.opcode),
        opcode: op,
        condition: condition(native.condition),
        update_flags: native.s(),
        writeback: false,
        post_index: false,
        operands,
    };
    canonicalize(&mut instruction)?;
    if instruction.update_flags
        && matches!(
            instruction.opcode,
            ir::Opcode::Mov
                | ir::Opcode::Mvn
                | ir::Opcode::And
                | ir::Opcode::Orr
                | ir::Opcode::Eor
                | ir::Opcode::Bic
                | ir::Opcode::Tst
                | ir::Opcode::Teq
        )
    {
        for operand in &mut instruction.operands {
            if let ir::Operand::Immediate { value, carry } = operand {
                if size == 4 {
                    let second = u16::from_le_bytes([bytes[2], bytes[3]]);
                    let rotated = if thumb {
                        ((((first >> 10) & 1) << 11) | (((second >> 12) & 7) << 8) | (second & 255))
                            & 0xc00
                            != 0
                    } else {
                        u32::from_le_bytes(
                            bytes.try_into().map_err(|_| error("instruction width"))?,
                        ) & 0xf00
                            != 0
                    };
                    *carry = if rotated {
                        Some(*value >> 31 != 0)
                    } else {
                        None
                    };
                }
            }
        }
    }
    validate_form(&instruction)?;
    Ok(instruction)
}

fn semantic_value(i: &ir::Instruction) -> Result<serde_json::Value, String> {
    let mut value = serde_json::to_value(i).map_err(|e| error(e.to_string()))?;
    value
        .as_object_mut()
        .ok_or_else(|| error("instruction serialization"))?
        .remove("mnemonic");
    Ok(value)
}

/// Validate supplied semantics against newly decoded bytes, not their witness alone.
/// Callback/trap ownership remains explicit caller data; traps cannot mask image code.
pub fn validate_program(
    image: &RelocatedImage,
    claimed: &ir::Program,
) -> Result<ir::Program, String> {
    if claimed.image_sha256 != image.image_sha256
        || claimed.instructions.len() > MAX_INSTRUCTIONS
        || claimed.callbacks.len() > 65_536
        || claimed.traps.len() > 65_536
    {
        return Err(error("program identity/count mismatch"));
    }
    let mut instructions = Vec::with_capacity(claimed.instructions.len());
    let mut sites = BTreeSet::new();
    let mut lanes = BTreeSet::new();
    for supplied in &claimed.instructions {
        if !matches!(supplied.bytes.len(), 2 | 4)
            || supplied.operands.len() > 16
            || supplied.mnemonic.len() > 64
        {
            return Err(error("claimed instruction metadata exceeds bounds"));
        }
        let site = DecodeSite {
            address: supplied.address,
            thumb: supplied.thumb,
        };
        if !sites.insert(site) {
            return Err(error("duplicate instruction site"));
        }
        let decoded = decode_instruction(image, site.address, site.thumb)?;
        for n in 0..decoded.bytes.len() {
            if !lanes.insert((site.thumb, u64::from(site.address) + n as u64)) {
                return Err(error("overlapping instruction sites"));
            }
        }
        let mut supplied = supplied.clone();
        canonicalize(&mut supplied)?;
        if semantic_value(&supplied)? != semantic_value(&decoded)? {
            return Err(error(format!("claimed instruction semantics differ from bytes at {:#x}: supplied {supplied:?}; decoded {decoded:?}",site.address)));
        }
        instructions.push(decoded);
    }
    let mut callbacks = BTreeSet::new();
    for callback in &claimed.callbacks {
        let site = DecodeSite {
            address: callback.entry_address & !1,
            thumb: callback.entry_address & 1 != 0,
        };
        if callback.entry_address == 0
            || callback.virtual_offset.is_some()
            || !callbacks.insert(callback.index)
            || !sites.contains(&site)
        {
            return Err(error("callback entry/state/registry not decoded"));
        }
    }
    let mut traps = BTreeSet::new();
    for trap in &claimed.traps {
        if trap.target_address == 0 || !traps.insert(trap.target_address) {
            return Err(error("invalid/duplicate trap"));
        }
        if trap.target_address & 1 == 0 && trap.target_address & 3 != 0 {
            return Err(error("unaligned ARM trap target"));
        }
        if let ir::TrapKind::Service { interface_id, .. } = &trap.kind {
            if interface_id.is_empty() || interface_id.len() > 128 {
                return Err(error("service interface identity exceeds bounds"));
            }
        }
        let address = trap.target_address & !1;
        if image.segments.iter().any(|s| {
            address
                .checked_sub(s.runtime_address)
                .is_some_and(|o| o < s.memory_bytes)
        }) {
            return Err(error("trap would bypass image instructions/data"));
        }
    }
    Ok(ir::Program {
        image_sha256: image.image_sha256.clone(),
        instructions,
        callbacks: claimed.callbacks.clone(),
        traps: claimed.traps.clone(),
    })
}

/// Public byte-validated entry point. The lower-level interpreter remains useful
/// for deliberately authored IR; this route never trusts its claimed operations.
pub fn execute_validated_callback(
    image: &RelocatedImage,
    claimed: &ir::Program,
    memory: ir::GuestMemory,
    state: ir::CpuState,
    callback_index: u32,
    max_steps: u64,
    host: &mut impl ir::Host,
) -> Result<ir::Execution, String> {
    let decoded = validate_program(image, claimed)?;
    ir::execute_callback(&decoded, memory, state, callback_index, max_steps, host)
}

/// Result of a path-driven source session. Sites count decoded instructions, not
/// executed callbacks or semantic coverage of the original game's interfaces.
#[derive(Debug)]
pub struct NativeExecution {
    pub execution: ir::Execution,
    pub decoded_sites: Vec<DecodeSite>,
}

struct ImageInstructions<'a> {
    image: &'a RelocatedImage,
    sites: BTreeSet<DecodeSite>,
}

impl ir::InstructionSource for ImageInstructions<'_> {
    fn image_sha256(&self) -> &str {
        &self.image.image_sha256
    }

    fn decode(&mut self, address: u32, thumb: bool) -> Result<ir::Instruction, String> {
        let instruction = decode_instruction(self.image, address, thumb)?;
        self.sites.insert(DecodeSite { address, thumb });
        Ok(instruction)
    }
}

/// Decode only reached image bytes, including ordinary shared-helper calls.
/// No claimed instruction list or host-native pointer participates. The core
/// checks execute permission and the guest byte witness on every instruction;
/// its 64 MiB memory, one-million-step and 262,144-site cache caps still apply.
pub fn execute_native_callback(
    image: &RelocatedImage,
    callbacks: &[ir::Callback],
    traps: &[ir::Trap],
    memory: ir::GuestMemory,
    state: ir::CpuState,
    callback_index: u32,
    max_steps: u64,
    host: &mut impl ir::Host,
) -> Result<NativeExecution, String> {
    if callbacks.len() > 65_536 || traps.len() > 65_536 {
        return Err(error("native registry exceeds bounds"));
    }
    let mut indices = BTreeSet::new();
    for callback in callbacks {
        if !indices.insert(callback.index)
            || callback.entry_address == 0
            || callback.virtual_offset.is_some()
        {
            return Err(error("invalid/virtual/duplicate native registry entry"));
        }
        raw_bytes(
            image,
            DecodeSite {
                address: callback.entry_address & !1,
                thumb: callback.entry_address & 1 != 0,
            },
        )?;
    }
    let mut targets = BTreeSet::new();
    for trap in traps {
        if trap.target_address == 0
            || !targets.insert(trap.target_address)
            || (trap.target_address & 1 == 0 && trap.target_address & 3 != 0)
        {
            return Err(error("invalid/duplicate native trap"));
        }
        if let ir::TrapKind::Service { interface_id, .. } = &trap.kind {
            if interface_id.is_empty() || interface_id.len() > 128 {
                return Err(error("native service identity exceeds bounds"));
            }
        }
        let address = trap.target_address & !1;
        if image.segments.iter().any(|s| {
            address
                .checked_sub(s.runtime_address)
                .is_some_and(|offset| offset < s.memory_bytes)
        }) {
            return Err(error("native trap would bypass image code/data"));
        }
    }
    let program = ir::Program {
        image_sha256: image.image_sha256.clone(),
        instructions: Vec::new(),
        callbacks: callbacks.to_vec(),
        traps: traps.to_vec(),
    };
    let mut source = ImageInstructions {
        image,
        sites: BTreeSet::new(),
    };
    let execution = ir::execute_callback_with_source(
        &program,
        memory,
        state,
        callback_index,
        max_steps,
        host,
        &mut source,
    )?;
    Ok(NativeExecution {
        execution,
        decoded_sites: source.sites.into_iter().collect(),
    })
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberTable {
    pub address: u32,
    pub first_index: u32,
    pub count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallbackRegistry {
    pub callbacks: Vec<ir::Callback>,
    pub null_indices: Vec<u32>,
}

/// Read the ARM ABI two-word member-pointer representation from a caller-named
/// relocated table. The low adjustment bit marks virtual dispatch; the signed
/// this adjustment is the arithmetic right shift of that word. Virtual records
/// fail explicitly until object/vtable resolution is supplied, never as code.
pub fn read_member_registry(
    image: &RelocatedImage,
    table: MemberTable,
) -> Result<CallbackRegistry, String> {
    if table.count == 0
        || table.count > 65_536
        || table.address & 3 != 0
        || table.first_index.checked_add(table.count - 1).is_none()
    {
        return Err(error("invalid member-table bounds"));
    }
    let width = (table.count as usize)
        .checked_mul(8)
        .ok_or_else(|| error("member-table overflow"))?;
    let bytes = image.read(table.address, width)?;
    let mut callbacks = Vec::new();
    let mut null_indices = Vec::new();
    for (row, record) in bytes.chunks_exact(8).enumerate() {
        let pointer = u32::from_le_bytes(
            record[..4]
                .try_into()
                .map_err(|_| error("member pointer width"))?,
        );
        let adjustment = u32::from_le_bytes(
            record[4..]
                .try_into()
                .map_err(|_| error("member adjustment width"))?,
        );
        let index = table.first_index + row as u32;
        if adjustment & 1 != 0 {
            return Err(error(format!(
                "virtual member index {index} requires explicit vtable resolution"
            )));
        }
        if pointer == 0 {
            null_indices.push(index);
            continue;
        }
        raw_bytes(
            image,
            DecodeSite {
                address: pointer & !1,
                thumb: pointer & 1 != 0,
            },
        )?;
        callbacks.push(ir::Callback {
            index,
            entry_address: pointer,
            this_adjustment: (adjustment as i32) >> 1,
            virtual_offset: None,
        });
    }
    Ok(CallbackRegistry {
        callbacks,
        null_indices,
    })
}

/// Conservative direct-flow traversal. Unknown instructions and indirect calls
/// remain gaps; count limits reject without publishing a misleading complete CFG.
pub fn decode_cfg(
    image: &RelocatedImage,
    roots: &[DecodeSite],
    limits: DecodeLimits,
) -> Result<DecodeGraph, String> {
    if roots.is_empty()
        || roots.len() > limits.pending
        || limits.instructions == 0
        || limits.instructions > MAX_INSTRUCTIONS
        || limits.pending == 0
        || limits.pending > MAX_INSTRUCTIONS
        || limits.edges == 0
        || limits.edges > MAX_EDGES
    {
        return Err(error("invalid CFG limits/roots"));
    }
    let mut scheduled: BTreeSet<_> = roots.iter().copied().collect();
    let mut queue: VecDeque<_> = scheduled.iter().copied().collect();
    let mut instructions = BTreeMap::new();
    let mut edges = Vec::new();
    let mut gaps = Vec::new();
    let mut attempts = 0usize;
    while let Some(site) = queue.pop_front() {
        if attempts >= limits.instructions {
            return Err(error("CFG instruction limit"));
        }
        attempts += 1;
        let i = match decode_instruction(image, site.address, site.thumb) {
            Ok(i) => i,
            Err(reason) => {
                gaps.push(DecodeGap { site, reason });
                continue;
            }
        };
        let next = DecodeSite {
            address: site
                .address
                .checked_add(i.bytes.len() as u32)
                .ok_or_else(|| error("CFG fallthrough overflow"))?,
            thumb: site.thumb,
        };
        let mut targets: Vec<(Option<DecodeSite>, &str)> = Vec::new();
        let direct = matches!(
            i.opcode,
            ir::Opcode::B | ir::Opcode::Bl | ir::Opcode::Blx | ir::Opcode::Cbz | ir::Opcode::Cbnz
        );
        let mut falls = true;
        if direct {
            if let Some(ir::Operand::Immediate { value, .. }) = i.operands.last() {
                targets.push((
                    Some(DecodeSite {
                        address: *value & !1,
                        thumb: if matches!(i.opcode, ir::Opcode::Blx) {
                            !site.thumb
                        } else {
                            site.thumb
                        },
                    }),
                    "direct",
                ));
                if matches!(i.opcode, ir::Opcode::B) && matches!(i.condition, ir::Condition::Al) {
                    falls = false;
                }
            } else {
                gaps.push(DecodeGap {
                    site,
                    reason: "unresolved indirect call target".into(),
                });
                targets.push((None, "indirect"));
            }
        }
        if matches!(i.opcode, ir::Opcode::Bx) {
            falls = !matches!(i.condition, ir::Condition::Al);
            targets.push((None, "returnOrIndirect"));
            if !matches!(
                i.operands.first(),
                Some(ir::Operand::Register { register: 14, .. })
            ) {
                gaps.push(DecodeGap {
                    site,
                    reason: "unresolved register branch".into(),
                });
            }
        }
        if matches!(i.opcode, ir::Opcode::Pop)
            && i.operands
                .iter()
                .any(|o| matches!(o, ir::Operand::Register { register: 15, .. }))
        {
            falls = !matches!(i.condition, ir::Condition::Al);
            targets.push((None, "stackReturn"));
        }
        if matches!(i.opcode, ir::Opcode::Ldr)
            && matches!(
                i.operands.first(),
                Some(ir::Operand::Register { register: 15, .. })
            )
        {
            falls = !matches!(i.condition, ir::Condition::Al);
            gaps.push(DecodeGap {
                site,
                reason: "unresolved memory-loaded PC".into(),
            });
            targets.push((None, "indirect"));
        }
        if falls {
            targets.push((Some(next), "fallthrough"));
        }
        for (target, kind) in targets {
            if edges.len() >= limits.edges {
                return Err(error("CFG edge limit"));
            }
            edges.push(DecodeEdge {
                source: site,
                target,
                kind: kind.into(),
            });
            if let Some(target) = target {
                if scheduled.insert(target) {
                    if queue.len() >= limits.pending {
                        return Err(error("CFG pending limit"));
                    }
                    queue.push_back(target);
                }
            }
        }
        instructions.insert(site, i);
    }
    Ok(DecodeGraph {
        instructions: instructions.into_values().collect(),
        edges,
        complete: gaps.is_empty(),
        gaps,
    })
}
