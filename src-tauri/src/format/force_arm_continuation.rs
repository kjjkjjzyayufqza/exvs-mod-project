//! Original SceLibc nonlocal-jump storage for EXVS Mod Project's guest execution.
//!
//! This captures the byte-proven library layout, not a host setjmp, native
//! pointer, firmware loader or automatically approved source service. The caller
//! supplies the current guest thread's cookie and owns continuation lifetime.

use super::force_arm::{CpuState, GuestMemory};
use serde::{Deserialize, Serialize};

pub const LIBC_JUMP_BUFFER_BYTES: usize = 108;
const CURRENT_FPSCR_MASK: u32 = 0xf800_00ff;

/// The inspected library preserves these FPSCR bits from the current context;
/// other bits come from the saved buffer. This is not a whole-register restore.
pub const LIBC_CURRENT_FPSCR_MASK: u32 = CURRENT_FPSCR_MASK;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibcJumpBuffer {
    pub saved_r4_r11: [u32; 8],
    pub encoded_stack_pointer: u32,
    pub encoded_return_pointer: u32,
    pub saved_d8_d15: [u64; 8],
    pub saved_fpscr: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpTransfer {
    /// Retains the source ISA tag. The guest executor must validate the target.
    pub return_pointer: u32,
    pub stack_pointer: u32,
    pub return_value: u32,
}

impl LibcJumpBuffer {
    /// Capture the state at the call boundary. The library XORs SP/LR with a
    /// word obtained through its external cookie provider; zero is not assumed.
    pub fn capture(state: &CpuState, cookie: u32) -> Self {
        let mut saved_r4_r11 = [0; 8];
        saved_r4_r11.copy_from_slice(&state.registers[4..12]);
        let mut saved_d8_d15 = [0; 8];
        saved_d8_d15.copy_from_slice(&state.vfp[8..16]);
        Self {
            saved_r4_r11,
            encoded_stack_pointer: state.registers[13] ^ cookie,
            encoded_return_pointer: state.registers[14] ^ cookie,
            saved_d8_d15,
            saved_fpscr: state.fpscr,
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != LIBC_JUMP_BUFFER_BYTES {
            return Err("Force continuation: SceLibc jump buffer must be exactly 108 bytes".into());
        }
        let word = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        Ok(Self {
            saved_r4_r11: std::array::from_fn(|i| word(i * 4)),
            encoded_stack_pointer: word(32),
            encoded_return_pointer: word(36),
            saved_d8_d15: std::array::from_fn(|i| {
                u64::from_le_bytes(bytes[40 + i * 8..48 + i * 8].try_into().unwrap())
            }),
            saved_fpscr: word(104),
        })
    }

    pub fn to_bytes(&self) -> [u8; LIBC_JUMP_BUFFER_BYTES] {
        let mut bytes = [0; LIBC_JUMP_BUFFER_BYTES];
        for (i, value) in self.saved_r4_r11.iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[32..36].copy_from_slice(&self.encoded_stack_pointer.to_le_bytes());
        bytes[36..40].copy_from_slice(&self.encoded_return_pointer.to_le_bytes());
        for (i, value) in self.saved_d8_d15.iter().enumerate() {
            bytes[40 + i * 8..48 + i * 8].copy_from_slice(&value.to_le_bytes());
        }
        bytes[104..108].copy_from_slice(&self.saved_fpscr.to_le_bytes());
        bytes
    }

    pub fn read_guest(memory: &GuestMemory, address: u32) -> Result<Self, String> {
        if address & 3 != 0 {
            return Err("Force continuation: unaligned guest jump buffer".into());
        }
        Self::from_bytes(memory.read(address, LIBC_JUMP_BUFFER_BYTES)?)
    }

    pub fn write_guest(&self, memory: &mut GuestMemory, address: u32) -> Result<(), String> {
        if address & 3 != 0 {
            return Err("Force continuation: unaligned guest jump buffer".into());
        }
        memory.write(address, &self.to_bytes())
    }

    /// Restore only the source library's saved/defined state. R1-R3, R12 and
    /// NZCV remain caller-controlled volatile state, not promised native values.
    /// PC/ISA are left to the guest branch validator. A Host can install this
    /// result and return TrapResponse::Return, which branches via restored LR.
    pub fn restore_saved_state(
        &self,
        state: &mut CpuState,
        cookie: u32,
        requested_value: u32,
    ) -> JumpTransfer {
        let transfer = JumpTransfer {
            return_pointer: self.encoded_return_pointer ^ cookie,
            stack_pointer: self.encoded_stack_pointer ^ cookie,
            return_value: if requested_value == 0 {
                1
            } else {
                requested_value
            },
        };
        state.registers[4..12].copy_from_slice(&self.saved_r4_r11);
        state.registers[13] = transfer.stack_pointer;
        state.registers[14] = transfer.return_pointer;
        state.registers[0] = transfer.return_value;
        state.vfp[8..16].copy_from_slice(&self.saved_d8_d15);
        state.fpscr = (self.saved_fpscr & !CURRENT_FPSCR_MASK) | (state.fpscr & CURRENT_FPSCR_MASK);
        transfer
    }
}
