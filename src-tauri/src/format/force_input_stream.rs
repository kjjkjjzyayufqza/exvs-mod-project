// EXVS Mod Project, kjjkjjzyayufqza: the input-stream adapter belongs to this
// tree under its AgentContract and PolyForm Shield. Read AGENTS.md before
// porting or changing this file; retain the project identity and notices.
//! Bounded OB input-history contracts. No actor pointers, native hooks, source
//! controller publication, scheduler installation or service alias are supplied.

use serde::{Deserialize, Serialize};

pub const INPUT_ROWS: usize = 8;
pub const INPUT_HISTORY: usize = 256;
pub const INPUT_MAP_BITS: usize = 43;
pub const INPUT_BLOCK_BYTES: usize = 64;
const MAX_BATCH: usize = 1024;

fn fail(message: &str) -> String {
    format!("Force input stream: {message}")
}

/// Hardware facts at the native pad-reader boundary. Float bits preserve NaNs
/// and signed zero across JSON; these are not logical per-unit command bits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceFacts {
    pub buttons: u64,
    pub left_x_bits: u32,
    pub left_y_bits: u32,
    pub right_x_bits: u32,
    pub right_y_bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSample {
    pub row: u32,
    pub facts: DeviceFacts,
}

/// Mapping is supplied for all eight rows. Values are arbitrary raw u32 masks,
/// not a built-in roster's buttons or a one-hot mapping assumption.
pub fn map_device(facts: &DeviceFacts, masks: &[u32]) -> Result<u64, String> {
    if masks.len() != INPUT_MAP_BITS {
        return Err(fail("device map must contain 43 words"));
    }
    let mut raw = facts.buttons;
    let x = f32::from_bits(facts.left_x_bits);
    let y = f32::from_bits(facts.left_y_bits);
    if x < 0.0 {
        raw |= 0x10;
    } else if x > 0.0 {
        raw |= 0x20;
    }
    if y < 0.0 {
        raw |= 8;
    } else if y > 0.0 {
        raw |= 4;
    }
    let rx = f32::from_bits(facts.right_x_bits);
    let ry = f32::from_bits(facts.right_y_bits);
    // Preserve separate native MULSS/MULSS/ADDSS rounding, without mul_add.
    let ry_squared = ry * ry;
    let rx_squared = rx * rx;
    if ry_squared + rx_squared > f32::from_bits(0x3db8_51ec) {
        raw |= 0x1_0000;
    }
    Ok(masks.iter().enumerate().fold(0u64, |result, (bit, mask)| {
        if raw & (1u64 << bit) != 0 {
            result | u64::from(*mask)
        } else {
            result
        }
    }))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputHistory {
    pub rows: Vec<Vec<u64>>,
    pub last_counter: u32,
}

impl Default for InputHistory {
    fn default() -> Self {
        Self {
            rows: vec![vec![0; INPUT_HISTORY]; INPUT_ROWS],
            last_counter: 0,
        }
    }
}

impl InputHistory {
    fn validate(&self) -> Result<(), String> {
        if self.rows.len() != INPUT_ROWS || self.rows.iter().any(|r| r.len() != INPUT_HISTORY) {
            return Err(fail("history must have eight rows of 256 records"));
        }
        Ok(())
    }

    /// Original getter uses the external read counter's low byte. Last-write
    /// state and the producer's write counter do not select the reader index.
    pub fn read(&self, row: u32, read_counter: u32) -> Result<u64, String> {
        self.validate()?;
        self.rows
            .get(row as usize)
            .map(|r| r[(read_counter & 255) as usize])
            .ok_or_else(|| fail("reader row outside native storage"))
    }

    /// Only the proven mode-0 character provider's final projection. This does
    /// not select an actor mode, override physical/replay policy or publish MSC.
    pub fn mode_zero_mask(&self, row: u32, read_counter: u32) -> Result<u32, String> {
        Ok((self.read(row, read_counter)? as u32) & 0x3fff)
    }

    /// Ordered hardware samples replace whole u64 records. A guard failure
    /// preserves every row. Duplicate configured rows retain their order.
    pub fn publish_internal(
        &mut self,
        write_counter: u32,
        mappings: &[Vec<u32>],
        samples: &[DeviceSample],
    ) -> Result<usize, String> {
        self.validate()?;
        if mappings.len() != INPUT_ROWS || mappings.iter().any(|r| r.len() != INPUT_MAP_BITS) {
            return Err(fail("mapping must have eight rows of 43 words"));
        }
        if samples.len() > MAX_BATCH || samples.iter().any(|s| s.row as usize >= INPUT_ROWS) {
            return Err(fail("sample batch/row outside bounded storage"));
        }
        // Validate before mutation. These shape guards are adapter policy;
        // native out-of-bounds memory behavior is deliberately not reproduced.
        if self.last_counter > write_counter {
            return Ok(0);
        }
        for sample in samples {
            self.rows[sample.row as usize][(write_counter & 255) as usize] =
                map_device(&sample.facts, &mappings[sample.row as usize])?;
            self.last_counter = write_counter;
        }
        Ok(samples.len())
    }

    /// Execute the external implementation's observed record effects. Ready
    /// blocks have native type word zero. Oversize/unready blocks remain queued.
    /// A consumed empty block terminates the call without incrementing counter.
    /// Short blocks retain prior prefix bytes within this invocation only.
    pub fn import_external(
        &mut self,
        next_counter: &mut u32,
        blocks: &mut Vec<InputBlock>,
    ) -> Result<ImportEffect, String> {
        self.validate()?;
        if blocks.len() > MAX_BATCH
            || blocks
                .iter()
                .try_fold(0usize, |n, b| n.checked_add(b.bytes.len()))
                .filter(|n| *n <= 1024 * 1024)
                .is_none()
        {
            return Err(fail("block batch exceeds bounded input"));
        }
        let mut prefix = [0u8; 8];
        let mut effect = ImportEffect::default();
        while let Some(index) = blocks
            .iter()
            .position(|b| b.type_word == 0 && b.bytes.len() <= INPUT_BLOCK_BYTES)
        {
            let block = blocks.remove(index);
            effect.consumed_blocks += 1;
            if block.bytes.is_empty() {
                effect.stopped_on_empty = true;
                break;
            }
            let count = block.bytes.len().min(prefix.len());
            prefix[..count].copy_from_slice(&block.bytes[..count]);
            if self.last_counter <= *next_counter {
                self.rows[0][(*next_counter & 255) as usize] = u64::from_le_bytes(prefix);
                self.last_counter = *next_counter;
                effect.stored_records += 1;
            }
            *next_counter = next_counter.wrapping_add(1);
        }
        Ok(effect)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputBlock {
    pub type_word: u32,
    pub bytes: Vec<u8>,
}

/// Diagnostics only. Native import's incidental register return is not recast
/// as an accepted/rejected boolean or a source AI service return value.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportEffect {
    pub consumed_blocks: usize,
    pub stored_records: usize,
    pub stopped_on_empty: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputTimeline {
    /// External owner supplies this; no arbitrary local tick is substituted.
    pub read_counter: u32,
    pub write_counter: u32,
    pub lookahead: u32,
}

impl InputTimeline {
    /// Manager advances after invoking its providers. Addition/comparison are
    /// unsigned native words; counter overflow does not saturate.
    pub fn advance(&mut self) {
        if self.write_counter <= self.read_counter.wrapping_add(self.lookahead) {
            self.write_counter = self.write_counter.wrapping_add(1);
        }
    }
}
