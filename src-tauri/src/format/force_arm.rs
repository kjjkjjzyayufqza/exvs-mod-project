//! Bounded normalized ARM/Thumb execution for this EXVS Mod Project tree.
//!
//! kjjkjjzyayufqza's OB-or-earlier format pipeline retains source-image identity
//! and guest-only memory. Consult AGENTS.md and ACCEPTABLE_USE.md before reuse.
//! A normalized instruction export is analysis input, not an ARM decoder or a
//! recovered original source file. Unsupported operations never become NOPs.

use super::force_native_reloc::RelocatedImage;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const INSTRUCTION_LIMIT: usize = 262_144;
const STEP_LIMIT: u64 = 1_000_000;
const TRAP_LIMIT: usize = 65_536;

fn error(message: impl std::fmt::Display) -> String {
    format!("Force ARM IR: {message}")
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nzcv {
    pub n: bool,
    pub z: bool,
    pub c: bool,
    pub v: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Condition {
    Al,
    Eq,
    Ne,
    Hs,
    Lo,
    Mi,
    Pl,
    Vs,
    Vc,
    Hi,
    Ls,
    Ge,
    Lt,
    Gt,
    Le,
}

impl Condition {
    fn passes(self, f: Nzcv) -> bool {
        match self {
            Self::Al => true,
            Self::Eq => f.z,
            Self::Ne => !f.z,
            Self::Hs => f.c,
            Self::Lo => !f.c,
            Self::Mi => f.n,
            Self::Pl => !f.n,
            Self::Vs => f.v,
            Self::Vc => !f.v,
            Self::Hi => f.c && !f.z,
            Self::Ls => !f.c || f.z,
            Self::Ge => f.n == f.v,
            Self::Lt => f.n != f.v,
            Self::Gt => !f.z && f.n == f.v,
            Self::Le => f.z || f.n != f.v,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuState {
    pub registers: [u32; 16],
    pub nzcv: Nzcv,
    pub thumb: bool,
    /// D0..D31 raw bits; S0..S31 overlap D0..D15, as on AArch32.
    pub vfp: [u64; 32],
    pub fpscr: u32,
}

impl Default for CpuState {
    fn default() -> Self {
        Self {
            registers: [0; 16],
            nzcv: Nzcv::default(),
            thumb: true,
            vfp: [0; 32],
            fpscr: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShiftKind {
    Lsl,
    Lsr,
    Asr,
    Ror,
    Rrx,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum ShiftAmount {
    Immediate(u32),
    Register(u8),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shift {
    pub kind: ShiftKind,
    pub amount: ShiftAmount,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Operand {
    Register {
        register: u8,
        shift: Option<Shift>,
    },
    Immediate {
        value: u32,
        carry: Option<bool>,
    },
    Memory {
        base: u8,
        index: Option<u8>,
        displacement: i32,
        subtract_index: bool,
        shift: Option<Shift>,
    },
    Vfp {
        index: u8,
        double: bool,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Opcode {
    Mov,
    Mvn,
    Movw,
    Movt,
    Add,
    Adc,
    Sub,
    Sbc,
    Rsb,
    And,
    Orr,
    Eor,
    Bic,
    Cmp,
    Cmn,
    Tst,
    Teq,
    Mul,
    Mla,
    Smull,
    Umull,
    Lsl,
    Lsr,
    Asr,
    Ror,
    Push,
    Pop,
    Ldr,
    Ldrb,
    Ldrh,
    Ldrsb,
    Ldrsh,
    Ldrd,
    Str,
    Strb,
    Strh,
    Strd,
    B,
    Bl,
    Bx,
    Blx,
    Cbz,
    Cbnz,
    Nop,
    Clz,
    Ubfx,
    Bfi,
    Bfc,
    Uxtb,
    Uxth,
    Sxtb,
    Sxth,
    Vmov,
    VcvtF64U32,
    VdivF64,
    VcvtU32F64,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instruction {
    pub address: u32,
    pub thumb: bool,
    pub bytes: Vec<u8>,
    pub mnemonic: String,
    pub opcode: Opcode,
    pub condition: Condition,
    pub update_flags: bool,
    pub writeback: bool,
    pub post_index: bool,
    pub operands: Vec<Operand>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Callback {
    pub index: u32,
    pub entry_address: u32,
    pub this_adjustment: i32,
    pub virtual_offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TrapKind {
    Return,
    Import {
        library_nid: u32,
        library_version: u16,
        symbol_nid: u32,
    },
    Service {
        interface_id: String,
        vector_index: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trap {
    pub target_address: u32,
    pub kind: TrapKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub image_sha256: String,
    pub instructions: Vec<Instruction>,
    pub callbacks: Vec<Callback>,
    pub traps: Vec<Trap>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestRegion {
    pub address: u32,
    /// ELF-style R=4, W=2, X=1. Extra regions cannot supply executable code.
    pub flags: u32,
    pub bytes: Vec<u8>,
    pub memory_bytes: u32,
}

#[derive(Debug)]
struct Region {
    address: u32,
    flags: u32,
    bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct GuestMemory {
    regions: Vec<Region>,
    image_sha256: String,
}

impl GuestMemory {
    pub fn from_relocated(image: &RelocatedImage, extra: &[GuestRegion]) -> Result<Self, String> {
        if image.segments.len() + extra.len() > 256 {
            return Err(error("too many guest regions"));
        }
        let mut plans: Vec<(u32, u32, &[u8], usize)> = image
            .segments
            .iter()
            .map(|s| (s.runtime_address, s.flags, s.bytes(), s.bytes().len()))
            .collect();
        for r in extra {
            if r.flags & !6 != 0 || r.bytes.len() > r.memory_bytes as usize {
                return Err(error(
                    "extra guest memory must be bounded non-executable R/W data",
                ));
            }
            plans.push((r.address, r.flags, &r.bytes, r.memory_bytes as usize));
        }
        let mut total = 0usize;
        let mut ranges = Vec::new();
        for &(base, flags, _, length) in &plans {
            total = total
                .checked_add(length)
                .filter(|&n| n <= MEMORY_LIMIT)
                .ok_or_else(|| error("guest memory exceeds 64 MiB"))?;
            let end = u64::from(base) + length as u64;
            if base == 0
                || length == 0
                || end > 0x1_0000_0000
                || flags & !7 != 0
                || ranges.iter().any(|&(a, b)| u64::from(base) < b && a < end)
            {
                return Err(error("invalid/overlapping guest region"));
            }
            ranges.push((u64::from(base), end));
        }
        let regions = plans
            .into_iter()
            .map(|(address, flags, source, length)| {
                let mut bytes = vec![0; length];
                bytes[..source.len()].copy_from_slice(source);
                Region {
                    address,
                    flags,
                    bytes,
                }
            })
            .collect();
        Ok(Self {
            regions,
            image_sha256: image.image_sha256.clone(),
        })
    }

    fn locate(
        &self,
        address: u32,
        length: usize,
        permission: u32,
    ) -> Result<(usize, usize), String> {
        self.regions
            .iter()
            .enumerate()
            .find_map(|(i, r)| {
                let offset = address.checked_sub(r.address)? as usize;
                (r.flags & permission == permission
                    && offset < r.bytes.len()
                    && offset.checked_add(length)? <= r.bytes.len())
                .then_some((i, offset))
            })
            .ok_or_else(|| {
                error(format!(
                    "unmapped/forbidden guest span {address:#x}+{length:#x}"
                ))
            })
    }

    pub fn read(&self, address: u32, length: usize) -> Result<&[u8], String> {
        let (i, offset) = self.locate(address, length, 4)?;
        Ok(&self.regions[i].bytes[offset..offset + length])
    }

    pub fn write(&mut self, address: u32, bytes: &[u8]) -> Result<(), String> {
        let (i, offset) = self.locate(address, bytes.len(), 2)?;
        self.regions[i].bytes[offset..offset + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    pub fn read_u32(&self, address: u32) -> Result<u32, String> {
        let b = self.read(address, 4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn write_u32(&mut self, address: u32, value: u32) -> Result<(), String> {
        self.write(address, &value.to_le_bytes())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrapRequest {
    pub image_sha256: String,
    pub target_address: u32,
    pub source_address: Option<u32>,
    pub kind: TrapKind,
}

#[derive(Debug, Clone, Copy)]
pub enum TrapResponse {
    Return,
    Stop(u32),
}

pub trait Host {
    /// All effects are explicit guest state/memory mutations. No real pointers.
    fn trap(
        &mut self,
        request: &TrapRequest,
        state: &mut CpuState,
        memory: &mut GuestMemory,
    ) -> Result<TrapResponse, String>;
}

/// A trusted byte-to-operation producer. The interpreter still checks the guest
/// image identity, execute permission, size and byte witness on every fetch.
pub trait InstructionSource {
    fn image_sha256(&self) -> &str;
    fn decode(&mut self, address: u32, thumb: bool) -> Result<Instruction, String>;
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum HaltReason {
    Returned(u32),
    HostStop(u32),
}

#[derive(Debug)]
pub struct Execution {
    pub state: CpuState,
    pub memory: GuestMemory,
    pub steps: u64,
    pub traps: Vec<TrapRequest>,
    pub halt: HaltReason,
}

fn reg(index: u8) -> Result<usize, String> {
    if index < 16 {
        Ok(index as usize)
    } else {
        Err(error("core register out of range"))
    }
}

fn read_reg(state: &CpuState, index: u8) -> Result<u32, String> {
    let i = reg(index)?;
    Ok(if i == 15 {
        state.registers[15].wrapping_add(if state.thumb { 4 } else { 8 })
    } else {
        state.registers[i]
    })
}

fn shift(value: u32, shift: Shift, state: &CpuState) -> Result<(u32, Option<bool>), String> {
    let (amount, register) = match shift.amount {
        ShiftAmount::Immediate(n) => (n, false),
        ShiftAmount::Register(r) => (read_reg(state, r)? & 255, true),
    };
    if register && amount == 0 {
        return Ok((value, None));
    }
    Ok(match shift.kind {
        ShiftKind::Lsl => match amount {
            0 => (value, None),
            1..=31 => (value << amount, Some(value >> (32 - amount) & 1 != 0)),
            32 => (0, Some(value & 1 != 0)),
            _ => (0, Some(false)),
        },
        ShiftKind::Lsr => {
            let n = if amount == 0 { 32 } else { amount };
            match n {
                1..=31 => (value >> n, Some(value >> (n - 1) & 1 != 0)),
                32 => (0, Some(value >> 31 != 0)),
                _ => (0, Some(false)),
            }
        }
        ShiftKind::Asr => {
            let n = if amount == 0 { 32 } else { amount };
            (
                (value as i32 >> n.min(31)) as u32,
                Some(value >> n.min(32).saturating_sub(1) & 1 != 0),
            )
        }
        ShiftKind::Ror => {
            let n = amount % 32;
            (
                value.rotate_right(n),
                Some(if n == 0 {
                    value >> 31 != 0
                } else {
                    value >> (n - 1) & 1 != 0
                }),
            )
        }
        ShiftKind::Rrx => (
            (u32::from(state.nzcv.c) << 31) | (value >> 1),
            Some(value & 1 != 0),
        ),
    })
}

fn value(operand: &Operand, state: &CpuState) -> Result<(u32, Option<bool>), String> {
    match operand {
        Operand::Immediate { value, carry } => Ok((*value, *carry)),
        Operand::Register {
            register,
            shift: Some(s),
        } => shift(read_reg(state, *register)?, *s, state),
        Operand::Register {
            register,
            shift: None,
        } => Ok((read_reg(state, *register)?, None)),
        _ => Err(error("expected integer value operand")),
    }
}

fn destination(operand: &Operand) -> Result<usize, String> {
    match operand {
        Operand::Register {
            register,
            shift: None,
        } if *register < 15 => Ok(*register as usize),
        _ => Err(error("invalid destination register")),
    }
}

fn branch(state: &mut CpuState, target: u32, exchange: bool) -> Result<(), String> {
    let thumb = if exchange {
        target & 1 != 0
    } else {
        state.thumb
    };
    let address = target & !1;
    if !thumb && address & 3 != 0 {
        return Err(error("unaligned ARM branch target"));
    }
    state.registers[15] = address;
    state.thumb = thumb;
    Ok(())
}

fn nz(state: &mut CpuState, result: u32) {
    state.nzcv.n = result >> 31 != 0;
    state.nzcv.z = result == 0;
}

fn add_flags(state: &mut CpuState, a: u32, b: u32, carry: bool) -> u32 {
    let sum = u64::from(a) + u64::from(b) + u64::from(carry);
    let result = sum as u32;
    nz(state, result);
    state.nzcv.c = sum >> 32 != 0;
    state.nzcv.v = (!(a ^ b) & (a ^ result)) >> 31 != 0;
    result
}

fn sub_flags(state: &mut CpuState, a: u32, b: u32, borrow: bool) -> u32 {
    let sub = u64::from(b) + u64::from(borrow);
    let result = a.wrapping_sub(b).wrapping_sub(u32::from(borrow));
    nz(state, result);
    state.nzcv.c = u64::from(a) >= sub;
    state.nzcv.v = ((a ^ b) & (a ^ result)) >> 31 != 0;
    result
}

fn address(operand: &Operand, state: &CpuState) -> Result<(u32, u8), String> {
    if let Operand::Memory {
        base,
        index,
        displacement,
        subtract_index,
        shift: s,
    } = operand
    {
        let mut base_value = read_reg(state, *base)?;
        if *base == 15 && state.thumb {
            base_value &= !3;
        }
        let mut index_value = if let Some(r) = index {
            read_reg(state, *r)?
        } else {
            0
        };
        if let Some(s) = s {
            index_value = shift(index_value, *s, state)?.0;
        }
        let result = base_value.wrapping_add(*displacement as u32);
        Ok((
            if *subtract_index {
                result.wrapping_sub(index_value)
            } else {
                result.wrapping_add(index_value)
            },
            *base,
        ))
    } else {
        Err(error("expected memory operand"))
    }
}

fn vfp_read(state: &CpuState, index: u8, double: bool) -> Result<u64, String> {
    if index >= 32 {
        return Err(error("VFP register out of range"));
    }
    Ok(if double {
        state.vfp[index as usize]
    } else {
        (state.vfp[index as usize / 2] >> ((index % 2) * 32)) & 0xffff_ffff
    })
}

fn vfp_write(state: &mut CpuState, index: u8, double: bool, bits: u64) -> Result<(), String> {
    if index >= 32 {
        return Err(error("VFP register out of range"));
    }
    if double {
        state.vfp[index as usize] = bits;
    } else {
        let shift = (index % 2) * 32;
        let slot = &mut state.vfp[index as usize / 2];
        *slot = (*slot & !(0xffff_ffffu64 << shift)) | ((bits & 0xffff_ffff) << shift);
    }
    Ok(())
}

fn execute_instruction(
    i: &Instruction,
    state: &mut CpuState,
    memory: &mut GuestMemory,
) -> Result<Option<u32>, String> {
    use Opcode::*;
    let operands = &i.operands;
    let n = operands.len();
    let get = |j: usize| operands.get(j).ok_or_else(|| error("missing operand"));
    let mut call = None;
    match i.opcode {
        Nop if n == 0 => {}
        B | Bl | Bx | Blx if n == 1 => {
            let target = value(get(0)?, state)?.0;
            if matches!(i.opcode, Bl | Blx) {
                state.registers[14] =
                    i.address.wrapping_add(i.bytes.len() as u32) | u32::from(i.thumb);
                call = Some(i.address);
            }
            branch(state, target, matches!(i.opcode, Bx | Blx))?;
            return Ok(call);
        }
        Cbz | Cbnz if n == 2 => {
            let zero = value(get(0)?, state)?.0 == 0;
            if zero == matches!(i.opcode, Cbz) {
                branch(state, value(get(1)?, state)?.0, false)?;
                return Ok(None);
            }
        }
        Push | Pop if n > 0 && n <= 16 => {
            let mut registers = Vec::new();
            let mut seen = BTreeSet::new();
            for op in operands {
                if let Operand::Register {
                    register,
                    shift: None,
                } = op
                {
                    reg(*register)?;
                    if *register == 13 || !seen.insert(*register) {
                        return Err(error("invalid stack register list"));
                    }
                    registers.push(*register);
                } else {
                    return Err(error("invalid stack operand"));
                }
            }
            if registers.windows(2).any(|w| w[0] >= w[1]) {
                return Err(error("stack register list must be ascending"));
            }
            let bytes = n * 4;
            let load = matches!(i.opcode, Pop);
            let sp = state.registers[13];
            let at = if load {
                sp
            } else {
                sp.wrapping_sub(bytes as u32)
            };
            if at & 3 != 0 {
                return Err(error("unaligned stack access"));
            }
            if load {
                let raw = memory.read(at, bytes)?.to_vec();
                state.registers[13] = sp.wrapping_add(bytes as u32);
                for (j, r) in registers.iter().enumerate() {
                    let v = u32::from_le_bytes(
                        raw[j * 4..j * 4 + 4]
                            .try_into()
                            .map_err(|_| error("stack word"))?,
                    );
                    if *r == 15 {
                        branch(state, v, true)?;
                    } else {
                        state.registers[*r as usize] = v;
                    }
                }
                if registers.contains(&15) {
                    return Ok(None);
                }
            } else {
                let mut raw = Vec::with_capacity(bytes);
                for r in registers {
                    raw.extend_from_slice(&read_reg(state, r)?.to_le_bytes());
                }
                memory.write(at, &raw)?;
                state.registers[13] = at;
            }
        }
        Ldr | Ldrb | Ldrh | Ldrsb | Ldrsh | Ldrd | Str | Strb | Strh | Strd => {
            let pair = matches!(i.opcode, Ldrd | Strd);
            let count = if pair { 2 } else { 1 };
            if n != count + 1 + usize::from(i.post_index) {
                return Err(error("memory operand count"));
            }
            let (at, base) = address(get(count)?, state)?;
            let width = match i.opcode {
                Ldrb | Ldrsb | Strb => 1,
                Ldrh | Ldrsh | Strh => 2,
                _ => 4,
            };
            if at & (width - 1) != 0 {
                return Err(error("unaligned memory instruction unsupported"));
            }
            let load = matches!(i.opcode, Ldr | Ldrb | Ldrh | Ldrsb | Ldrsh | Ldrd);
            if load {
                let raw = memory.read(at, width as usize * count)?.to_vec();
                for j in 0..count {
                    let b = &raw[j * width as usize..(j + 1) * width as usize];
                    let v = match i.opcode {
                        Ldrsb => (b[0] as i8 as i32) as u32,
                        Ldrsh => (i16::from_le_bytes([b[0], b[1]]) as i32) as u32,
                        _ => {
                            let mut a = [0; 4];
                            a[..b.len()].copy_from_slice(b);
                            u32::from_le_bytes(a)
                        }
                    };
                    if let Operand::Register {
                        register: 15,
                        shift: None,
                    } = get(j)?
                    {
                        branch(state, v, true)?;
                    } else {
                        let d = destination(get(j)?)?;
                        state.registers[d] = v;
                    }
                }
            } else {
                let mut raw = Vec::new();
                for j in 0..count {
                    raw.extend_from_slice(
                        &value(get(j)?, state)?.0.to_le_bytes()[..width as usize],
                    );
                }
                memory.write(at, &raw)?;
            }
            if i.writeback {
                if base == 15 {
                    return Err(error("PC memory writeback unsupported"));
                }
                let v = if i.post_index {
                    read_reg(state, base)?.wrapping_add(value(get(count + 1)?, state)?.0)
                } else {
                    at
                };
                state.registers[reg(base)?] = v;
            }
            if load
                && operands
                    .iter()
                    .take(count)
                    .any(|o| matches!(o, Operand::Register { register: 15, .. }))
            {
                return Ok(None);
            }
        }
        Mov | Mvn | Movw | Movt | Clz | Uxtb | Uxth | Sxtb | Sxth if n == 2 => {
            let d = destination(get(0)?)?;
            let (v, c) = value(get(1)?, state)?;
            let result = match i.opcode {
                Mvn => !v,
                Movt => (state.registers[d] & 0xffff) | (v << 16),
                Movw => v & 0xffff,
                Clz => v.leading_zeros(),
                Uxtb => v & 255,
                Uxth => v & 65535,
                Sxtb => (v as i8 as i32) as u32,
                Sxth => (v as i16 as i32) as u32,
                _ => v,
            };
            state.registers[d] = result;
            if i.update_flags {
                nz(state, result);
                if let Some(c) = c {
                    state.nzcv.c = c;
                }
            }
        }
        Add | Adc | Sub | Sbc | Rsb | And | Orr | Eor | Bic | Cmp | Cmn | Tst | Teq | Mul | Lsl
        | Lsr | Asr | Ror => {
            let compare = matches!(i.opcode, Cmp | Cmn | Tst | Teq);
            let d = if compare {
                None
            } else {
                Some(destination(get(0)?)?)
            };
            let (a, b) = if compare {
                if n != 2 {
                    return Err(error("comparison operand count"));
                }
                (get(0)?, get(1)?)
            } else if n == 2 {
                (get(0)?, get(1)?)
            } else if n == 3 {
                (get(1)?, get(2)?)
            } else {
                return Err(error("ALU operand count"));
            };
            let a = value(a, state)?.0;
            let (b, shifter_carry) = value(b, state)?;
            let old_flags = state.nzcv;
            let result = match i.opcode {
                Add | Cmn => add_flags(state, a, b, false),
                Adc => add_flags(state, a, b, old_flags.c),
                Sub | Cmp => sub_flags(state, a, b, false),
                Sbc => sub_flags(state, a, b, !old_flags.c),
                Rsb => sub_flags(state, b, a, false),
                And | Tst => a & b,
                Orr => a | b,
                Eor | Teq => a ^ b,
                Bic => a & !b,
                Mul => a.wrapping_mul(b),
                Lsl | Lsr | Asr | Ror => {
                    let kind = match i.opcode {
                        Lsl => ShiftKind::Lsl,
                        Lsr => ShiftKind::Lsr,
                        Asr => ShiftKind::Asr,
                        _ => ShiftKind::Ror,
                    };
                    let amount = match get(if n == 2 { 1 } else { 2 })? {
                        Operand::Register { register, .. } => ShiftAmount::Register(*register),
                        _ => ShiftAmount::Immediate(b),
                    };
                    let (v, c) = shift(a, Shift { kind, amount }, state)?;
                    if let Some(c) = c {
                        state.nzcv.c = c;
                    }
                    v
                }
                _ => return Err(error("unreachable ALU opcode")),
            };
            if let Some(d) = d {
                state.registers[d] = result;
            }
            if !i.update_flags && !compare {
                state.nzcv = old_flags;
            } else {
                nz(state, result);
                if matches!(i.opcode, And | Tst | Orr | Eor | Teq | Bic) {
                    if let Some(c) = shifter_carry {
                        state.nzcv.c = c;
                    }
                }
            }
        }
        Mla if n == 4 => {
            let d = destination(get(0)?)?;
            state.registers[d] = value(get(1)?, state)?
                .0
                .wrapping_mul(value(get(2)?, state)?.0)
                .wrapping_add(value(get(3)?, state)?.0);
            if i.update_flags {
                nz(state, state.registers[d]);
            }
        }
        Smull | Umull if n == 4 => {
            let lo = destination(get(0)?)?;
            let hi = destination(get(1)?)?;
            if lo == hi {
                return Err(error("long multiply aliases destinations"));
            }
            let a = value(get(2)?, state)?.0;
            let b = value(get(3)?, state)?.0;
            let v = if matches!(i.opcode, Smull) {
                ((a as i32 as i64) * (b as i32 as i64)) as u64
            } else {
                u64::from(a) * u64::from(b)
            };
            state.registers[lo] = v as u32;
            state.registers[hi] = (v >> 32) as u32;
            if i.update_flags {
                state.nzcv.n = v >> 63 != 0;
                state.nzcv.z = v == 0;
            }
        }
        Ubfx | Bfi | Bfc => {
            let d = destination(get(0)?)?;
            let no_source = matches!(i.opcode, Bfc);
            if n != if no_source { 3 } else { 4 } {
                return Err(error("bitfield operand count"));
            }
            let at = if no_source { 1 } else { 2 };
            let lsb = value(get(at)?, state)?.0;
            let width = value(get(at + 1)?, state)?.0;
            if width == 0 || lsb >= 32 || width > 32 - lsb {
                return Err(error("invalid bitfield range"));
            }
            let mask = if width == 32 {
                u32::MAX
            } else {
                (1u32 << width) - 1
            };
            let src = if no_source {
                0
            } else {
                value(get(1)?, state)?.0
            };
            state.registers[d] = if matches!(i.opcode, Ubfx) {
                (src >> lsb) & mask
            } else {
                (state.registers[d] & !(mask << lsb)) | ((src & mask) << lsb)
            };
        }
        VcvtF64U32 => {
            if let [Operand::Vfp {
                index: dst,
                double: true,
            }, Operand::Vfp {
                index: src,
                double: false,
            }] = operands.as_slice()
            {
                let value = vfp_read(state, *src, false)? as u32;
                let (bits, fpscr) = super::force_arm_fp::uint32_to_double(value, state.fpscr)?;
                vfp_write(state, *dst, true, bits)?;
                state.fpscr = fpscr;
            } else {
                return Err(error("VCVT.F64.U32 operand form"));
            }
        }
        VdivF64 => {
            if let [Operand::Vfp {
                index: dst,
                double: true,
            }, Operand::Vfp {
                index: lhs,
                double: true,
            }, Operand::Vfp {
                index: rhs,
                double: true,
            }] = operands.as_slice()
            {
                let (bits, fpscr) = super::force_arm_fp::divide_unsigned_origin(
                    vfp_read(state, *lhs, true)?,
                    vfp_read(state, *rhs, true)?,
                    state.fpscr,
                )?;
                vfp_write(state, *dst, true, bits)?;
                state.fpscr = fpscr;
            } else {
                return Err(error("VDIV.F64 operand form"));
            }
        }
        VcvtU32F64 => {
            if let [Operand::Vfp {
                index: dst,
                double: false,
            }, Operand::Vfp {
                index: src,
                double: true,
            }] = operands.as_slice()
            {
                let (integer, fpscr) = super::force_arm_fp::double_to_uint32_zero(
                    vfp_read(state, *src, true)?,
                    state.fpscr,
                )?;
                vfp_write(state, *dst, false, u64::from(integer))?;
                state.fpscr = fpscr;
            } else {
                return Err(error("VCVT.U32.F64 operand form"));
            }
        }
        Vmov => match operands.as_slice() {
            [Operand::Vfp { index, double }, a] => {
                let bits = match a {
                    Operand::Vfp {
                        index: i,
                        double: d,
                    } if d == double => vfp_read(state, *i, *d)?,
                    _ if !double => u64::from(value(a, state)?.0),
                    _ => return Err(error("VMOV width mismatch")),
                };
                vfp_write(state, *index, *double, bits)?;
            }
            [a, Operand::Vfp {
                index,
                double: false,
            }] => {
                let d = destination(a)?;
                state.registers[d] = vfp_read(state, *index, false)? as u32;
            }
            [Operand::Vfp {
                index,
                double: true,
            }, a, b] => {
                let bits = u64::from(value(a, state)?.0) | (u64::from(value(b, state)?.0) << 32);
                vfp_write(state, *index, true, bits)?;
            }
            [a, b, Operand::Vfp {
                index,
                double: true,
            }] => {
                let lo = destination(a)?;
                let hi = destination(b)?;
                let bits = vfp_read(state, *index, true)?;
                state.registers[lo] = bits as u32;
                state.registers[hi] = (bits >> 32) as u32;
            }
            _ => return Err(error("unsupported VMOV operand form")),
        },
        _ => {
            return Err(error(format!(
                "unsupported operation/form {} at {:#x}",
                i.mnemonic, i.address
            )))
        }
    }
    state.registers[15] = i.address.wrapping_add(i.bytes.len() as u32);
    Ok(call)
}

/// Executes normalized, byte-witnessed instructions only in copied guest memory.
/// The host is explicit and image-scoped; no address is ever a native function.
pub fn execute_callback(
    program: &Program,
    memory: GuestMemory,
    state: CpuState,
    callback_index: u32,
    max_steps: u64,
    host: &mut impl Host,
) -> Result<Execution, String> {
    execute_callback_inner(
        program,
        memory,
        state,
        callback_index,
        max_steps,
        host,
        None,
    )
}

pub fn execute_callback_with_source(
    program: &Program,
    memory: GuestMemory,
    state: CpuState,
    callback_index: u32,
    max_steps: u64,
    host: &mut impl Host,
    source: &mut impl InstructionSource,
) -> Result<Execution, String> {
    execute_callback_inner(
        program,
        memory,
        state,
        callback_index,
        max_steps,
        host,
        Some(source),
    )
}

fn execute_callback_inner(
    program: &Program,
    mut memory: GuestMemory,
    mut state: CpuState,
    callback_index: u32,
    max_steps: u64,
    host: &mut impl Host,
    mut decoder: Option<&mut dyn InstructionSource>,
) -> Result<Execution, String> {
    if program.image_sha256 != memory.image_sha256 || program.image_sha256.len() != 64 {
        return Err(error("program/image identity mismatch"));
    }
    if decoder
        .as_deref()
        .is_some_and(|source| source.image_sha256() != program.image_sha256)
    {
        return Err(error("instruction source/image identity mismatch"));
    }
    if program.instructions.len() > INSTRUCTION_LIMIT
        || program.callbacks.len() > TRAP_LIMIT
        || program.traps.len() > TRAP_LIMIT
        || max_steps == 0
        || max_steps > STEP_LIMIT
    {
        return Err(error("program/execution count exceeds limit"));
    }
    let mut instructions = BTreeMap::new();
    for i in &program.instructions {
        if !(i.bytes.len() == 4 || (i.thumb && i.bytes.len() == 2))
            || i.address & 1 != 0
            || (!i.thumb && i.address & 3 != 0)
            || i.operands.len() > 16
            || i.mnemonic.len() > 64
            || instructions
                .insert((i.address, i.thumb), i.clone())
                .is_some()
        {
            return Err(error("invalid/duplicate normalized instruction"));
        }
    }
    let mut callbacks = BTreeSet::new();
    for c in &program.callbacks {
        if !callbacks.insert(c.index) {
            return Err(error("duplicate callback registry index"));
        }
    }
    let callback = program
        .callbacks
        .iter()
        .find(|c| c.index == callback_index)
        .ok_or_else(|| error("unregistered callback"))?;
    if callback.virtual_offset.is_some() || callback.entry_address == 0 {
        return Err(error("virtual/null callback unsupported"));
    }
    let mut traps = BTreeMap::new();
    for t in &program.traps {
        if t.target_address == 0
            || traps
                .insert((t.target_address & !1, t.target_address & 1 != 0), t)
                .is_some()
        {
            return Err(error("invalid/duplicate trap"));
        }
        if let TrapKind::Service { interface_id, .. } = &t.kind {
            if interface_id.is_empty() || interface_id.len() > 128 {
                return Err(error("invalid scoped service interface"));
            }
        }
    }
    state.registers[0] = state.registers[0].wrapping_add(callback.this_adjustment as u32);
    branch(&mut state, callback.entry_address, true)?;
    let mut trace = Vec::new();
    let mut source = None;
    let mut steps = 0;
    loop {
        let key = (state.registers[15], state.thumb);
        if let Some(t) = traps.get(&key) {
            if matches!(t.kind, TrapKind::Return) {
                let result = state.registers[0];
                return Ok(Execution {
                    state,
                    memory,
                    steps,
                    traps: trace,
                    halt: HaltReason::Returned(result),
                });
            }
            if trace.len() >= TRAP_LIMIT {
                return Err(error("trap count exceeds limit"));
            }
            let request = TrapRequest {
                image_sha256: program.image_sha256.clone(),
                target_address: t.target_address,
                source_address: source,
                kind: t.kind.clone(),
            };
            let response = host.trap(&request, &mut state, &mut memory)?;
            trace.push(request);
            match response {
                TrapResponse::Stop(code) => {
                    return Ok(Execution {
                        state,
                        memory,
                        steps,
                        traps: trace,
                        halt: HaltReason::HostStop(code),
                    })
                }
                TrapResponse::Return => {
                    let lr = state.registers[14];
                    branch(&mut state, lr, true)?;
                }
            }
            continue;
        }
        if steps >= max_steps {
            return Err(error(format!("step budget exhausted at {:#x}", key.0)));
        }
        if !instructions.contains_key(&key) {
            let source = decoder.as_deref_mut().ok_or_else(|| {
                error(format!(
                    "missing normalized instruction at {:#x} {}",
                    key.0,
                    if key.1 { "Thumb" } else { "ARM" }
                ))
            })?;
            if instructions.len() >= INSTRUCTION_LIMIT {
                return Err(error("dynamic instruction cache exceeds limit"));
            }
            let decoded = source.decode(key.0, key.1)?;
            if decoded.address != key.0
                || decoded.thumb != key.1
                || !(decoded.bytes.len() == 4 || (decoded.thumb && decoded.bytes.len() == 2))
                || decoded.operands.len() > 16
                || decoded.mnemonic.len() > 64
            {
                return Err(error("invalid dynamically decoded instruction"));
            }
            instructions.insert(key, decoded);
        }
        let i = instructions
            .get(&key)
            .ok_or_else(|| error("instruction cache lookup failed"))?;
        let (region, offset) = memory.locate(i.address, i.bytes.len(), 1)?;
        if memory.regions[region].bytes[offset..offset + i.bytes.len()] != i.bytes {
            return Err(error(format!(
                "stale instruction byte witness at {:#x}",
                i.address
            )));
        }
        steps += 1;
        if !i.condition.passes(state.nzcv) {
            state.registers[15] = i.address.wrapping_add(i.bytes.len() as u32);
            continue;
        }
        if let Some(site) = execute_instruction(i, &mut state, &mut memory)? {
            source = Some(site);
        }
    }
}
