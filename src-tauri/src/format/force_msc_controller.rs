//! Generate an explicit parent-script controller bank and the Force AI clear shim.
//!
//! One bank belongs to one bootstrapped parent script instance. Its native
//! linework contexts share the bank; their context words are not storage keys.
//! Binding/generation checks are target adapter policy, not source clear logic.
//! This does not publish native input or implement the source AI scheduler.

use super::force_msc::ServiceIdentity;
use super::force_msc_bindings::{MappingEvidence, TargetExecutionScope};
use super::force_msc_ob::MscShim;
use serde::{Deserialize, Serialize};

pub const FORCE_CONTROLLER_RING_WORDS: usize = 180;
pub const FORCE_CONTROLLER_DELAY_WORDS: usize = 60;
pub const FORCE_CONTROLLER_COUNTER_PAIRS: usize = 32;
pub const FORCE_CONTROLLER_UNIT_SNAPSHOT_ROWS: usize = 19;
pub const FORCE_CONTROLLER_STATE_WORDS: usize = FORCE_CONTROLLER_RING_WORDS
    + 2
    + FORCE_CONTROLLER_DELAY_WORDS
    + 2 * FORCE_CONTROLLER_COUNTER_PAIRS
    + 6;

/// Two native age words reset by rising/falling mask transitions. Arithmetic
/// wraps as u32. The native loop's counter index is not the bit number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CounterPair {
    pub rising_age: u32,
    pub falling_age: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerState {
    pub ring: Vec<u32>,
    pub count: u32,
    pub head: u32,
    pub previous_mask: u32,
    pub output_mask: u32,
    pub delay_ring: Vec<u32>,
    pub delay_head: u32,
    /// Raw consumer input. The separate source setter clamps this to 59;
    /// consuming the state itself performs wrapping addition and modulo 60.
    pub delay_offset: u32,
    pub counters: Vec<CounterPair>,
    pub direction_latch: u32,
    pub direction_age: u32,
}

impl Default for ControllerState {
    fn default() -> Self {
        Self {
            ring: vec![0; FORCE_CONTROLLER_RING_WORDS],
            count: 0,
            head: 0,
            previous_mask: 0,
            output_mask: 0,
            delay_ring: vec![0; FORCE_CONTROLLER_DELAY_WORDS],
            delay_head: 0,
            delay_offset: 0,
            counters: vec![CounterPair::default(); FORCE_CONTROLLER_COUNTER_PAIRS],
            direction_latch: 0,
            direction_age: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumeResult {
    pub raw_mask: u32,
    pub output_mask: u32,
}

/// Native indexed snapshot base B has key+8, state+200 and flag+957.
/// If a caller instead names R=B+8 as the record base, these bytes are
/// R+192/R+949. They must not be projected from R+200/R+957.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitInputSnapshot {
    pub unit_key: u32,
    pub state_byte: u8,
    pub secondary_flag_byte: u8,
}

impl Default for UnitInputSnapshot {
    fn default() -> Self {
        Self {
            unit_key: 255,
            state_byte: 0,
            secondary_flag_byte: 0,
        }
    }
}

/// Diagnostic effect information, not a native boolean return convention.
/// Native AI2/1 returns zero whether it writes, suppresses, or finds no owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueEffect {
    pub matched_record: Option<usize>,
    pub ring_index: Option<usize>,
    pub applied: bool,
    pub source_return_word: u32,
}

/// Exact quotient-and-mask index used by the source unsigned-division helper.
/// This constant is the native signed literal converted to an unsigned word.
pub fn counter_index(bit: u32) -> Result<usize, String> {
    if bit >= 32 {
        return Err(fail("counter bit outside native word"));
    }
    Ok((((-77_814_240i32) as u32 >> bit) & 31) as usize)
}

impl ControllerState {
    /// Native AI2/8 writes only delayOffset using an unsigned cap at59.
    /// It neither queries unit snapshots nor advances the controller consumer.
    /// The source service returns zero for every admitted input word.
    pub fn set_delay_offset(&mut self, requested: u32) -> u32 {
        self.delay_offset = requested.min(FORCE_CONTROLLER_DELAY_WORDS as u32 - 1);
        0
    }

    /// Apply the source guarded AI input write to the first matching non-255
    /// snapshot. Facts must come from an independently verified native owner
    /// projection; this method does not read OB actor state or publish input.
    pub fn enqueue(
        &mut self,
        owner_unit_key: u32,
        snapshots: &[UnitInputSnapshot],
        future_offset: u32,
        mask: u32,
    ) -> Result<EnqueueEffect, String> {
        if self.ring.len() != FORCE_CONTROLLER_RING_WORDS
            || self.delay_ring.len() != FORCE_CONTROLLER_DELAY_WORDS
            || self.counters.len() != FORCE_CONTROLLER_COUNTER_PAIRS
            || snapshots.len() != FORCE_CONTROLLER_UNIT_SNAPSHOT_ROWS
        {
            return Err(fail("enqueue bank/snapshot shape outside native storage"));
        }
        let matched_record = snapshots
            .iter()
            .position(|s| s.unit_key != 255 && s.unit_key == owner_unit_key);
        let mut effect = EnqueueEffect {
            matched_record,
            ring_index: None,
            applied: false,
            source_return_word: 0,
        };
        let Some(index) = matched_record else {
            return Ok(effect);
        };
        let snapshot = snapshots[index];
        if snapshot.state_byte == 8 && (snapshot.secondary_flag_byte == 0 || mask & 0x1c0 != 0) {
            return Ok(effect);
        }
        let ring_index = self.head.wrapping_add(future_offset) % FORCE_CONTROLLER_RING_WORDS as u32;
        self.ring[ring_index as usize] |= mask;
        let extended_count = future_offset.wrapping_add(1);
        if extended_count > self.count {
            self.count = extended_count;
        }
        effect.ring_index = Some(ring_index as usize);
        effect.applied = true;
        Ok(effect)
    }

    /// Execute one source consumer step. Invalid memory shapes/indexes fail
    /// before mutation; this bounded rejection is adapter policy, not a claim
    /// that the native function checks corrupt pointers or indexes.
    pub fn consume(&mut self) -> Result<ConsumeResult, String> {
        if self.ring.len() != FORCE_CONTROLLER_RING_WORDS
            || self.delay_ring.len() != FORCE_CONTROLLER_DELAY_WORDS
            || self.counters.len() != FORCE_CONTROLLER_COUNTER_PAIRS
            || (self.count != 0 && self.head >= FORCE_CONTROLLER_RING_WORDS as u32)
            || self.delay_head >= FORCE_CONTROLLER_DELAY_WORDS as u32
        {
            return Err(fail("consumer memory shape/index outside native bank"));
        }
        for bit in 0..32 {
            let counter = &mut self.counters[counter_index(bit)?];
            counter.rising_age = counter.rising_age.wrapping_add(1);
            counter.falling_age = counter.falling_age.wrapping_add(1);
        }
        self.direction_age = self.direction_age.wrapping_add(1);
        let mut raw_mask = 0;
        if self.count != 0 {
            raw_mask = self.ring[self.head as usize];
            self.ring[self.head as usize] = 0;
            self.count = self.count.wrapping_sub(1);
            self.head = self.head.wrapping_add(1) % FORCE_CONTROLLER_RING_WORDS as u32;
        }
        let changed = self.previous_mask ^ raw_mask;
        for bit in 0..32 {
            let mask = 1u32 << bit;
            if changed & mask != 0 {
                let counter = &mut self.counters[counter_index(bit)?];
                if raw_mask & mask != 0 {
                    counter.rising_age = 0;
                } else {
                    counter.falling_age = 0;
                }
            }
        }
        if raw_mask & 0x3c != 0 {
            self.direction_latch = raw_mask & 0x3c;
            self.direction_age = 0;
        }
        self.previous_mask = raw_mask;
        let write_index =
            self.delay_head.wrapping_add(self.delay_offset) % FORCE_CONTROLLER_DELAY_WORDS as u32;
        self.delay_ring[write_index as usize] = raw_mask & 0x00ff_ffff;
        self.output_mask = self.delay_ring[self.delay_head as usize];
        self.delay_head = self.delay_head.wrapping_add(1) % FORCE_CONTROLLER_DELAY_WORDS as u32;
        Ok(ConsumeResult {
            raw_mask,
            output_mask: self.output_mask,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerConfig {
    pub namespace: String,
    pub source_service: ServiceIdentity,
    pub vector_index: u16,
    pub clear_selector: u32,
    pub source_context_count: usize,
    pub target_image_sha256: String,
    pub target_execution_scope: TargetExecutionScope,
    /// An existing generated source-context flags global, never a game address.
    pub context_flags_symbol: String,
    pub source_evidence: Vec<String>,
    pub target_evidence: Vec<String>,
}

/// A separate source operation profile, not approval of a native service map.
/// The generated entry consumes a minted parent-bank token and a context word
/// explicitly bound to that bank; it does not consume a raw source-owner value.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerDelayServiceConfig {
    pub source_service: ServiceIdentity,
    pub vector_index: u16,
    pub selector: u32,
    pub source_evidence: Vec<String>,
    pub target_evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerSymbols {
    pub bind: String,
    pub rebind: String,
    pub invalidate: String,
    pub clear: String,
    /// Token checked, parent-bank scoped native unsigned clamp. Returns zero.
    pub set_delay_offset: String,
    /// Separate arity2 source shim entry; also checks the bound context word.
    pub delay_service: String,
    /// Advance the proved source consumer state once. This does not publish
    /// the returned mask to native OB controls or supply scheduler ownership.
    pub consume: String,
    /// Extra explicit snapshot-fact arguments are adapter inputs, not the
    /// native source service's three-word argv or an approved target alias.
    pub enqueue: String,
    pub read_mask: String,
    /// Diagnostic bank seeding only; not the source AI2/1 guarded writer.
    pub seed_mask: String,
    /// Diagnostic head/count setup; not an input consumer or clock advance.
    pub seed_queue: String,
    pub context_key: String,
    pub service: String,
    pub generation: String,
    pub source_owner: String,
    pub active: String,
    pub count: String,
    pub head: String,
    pub fault: String,
    pub ring: Vec<String>,
    pub previous_mask: String,
    pub output_mask: String,
    pub delay_ring: Vec<String>,
    pub delay_head: String,
    pub delay_offset: String,
    pub rising_ages: Vec<String>,
    pub falling_ages: Vec<String>,
    pub direction_latch: String,
    pub direction_age: String,
    pub contexts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerArtifact {
    pub shim: MscShim,
    pub symbols: ControllerSymbols,
    pub cleared_state_words: usize,
    /// Complete source queue/history/age/latch state; excludes adapter tokens.
    pub reset_source_state_words: usize,
    pub enqueue_argument_words: usize,
    pub ownership: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerServiceComposition {
    /// Distinct CLEAR arity1 and delay arity2 declarations share exact source.
    pub shims: Vec<MscShim>,
    pub symbols: ControllerSymbols,
    pub ownership: String,
}

fn fail(message: impl AsRef<str>) -> String {
    format!("Force controller bridge: {}", message.as_ref())
}
fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 96
        && bytes
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit())
}
fn evidence(values: &[String]) -> bool {
    !values.is_empty() && values.iter().all(|s| !s.trim().is_empty())
}

/// Build an executable MSC state adapter. A native installer/actor bootstrap
/// must supply the parent-instance contract; the artifact does not install it.
pub fn build(config: &ControllerConfig) -> Result<ControllerArtifact, String> {
    if !identifier(&config.namespace)
        || !identifier(&config.context_flags_symbol)
        || !digest(&config.source_service.module_image_sha256)
        || config.source_service.interface_id.trim().is_empty()
        || !digest(&config.target_image_sha256)
        || !evidence(&config.source_evidence)
        || !evidence(&config.target_evidence)
        || config.source_context_count == 0
        || config.source_context_count > 8
        || config.vector_index >= 4096
    {
        return Err(fail(
            "invalid namespace, source/target identity, context count or evidence",
        ));
    }
    config.target_execution_scope.validate().map_err(fail)?;
    let name = |suffix: &str| format!("{}_{}", config.namespace, suffix);
    let symbols = ControllerSymbols {
        bind: name("bind"),
        rebind: name("rebind"),
        invalidate: name("invalidate"),
        clear: name("clear"),
        set_delay_offset: name("set_delay_offset"),
        delay_service: name("delay_service"),
        consume: name("consume"),
        enqueue: name("enqueue"),
        read_mask: name("read_mask"),
        seed_mask: name("seed_mask"),
        seed_queue: name("seed_queue"),
        context_key: name("context_key"),
        service: name("service"),
        generation: name("generation"),
        source_owner: name("source_owner"),
        active: name("active"),
        count: name("count"),
        head: name("head"),
        fault: name("fault"),
        ring: (0..FORCE_CONTROLLER_RING_WORDS)
            .map(|i| name(&format!("ring_{i}")))
            .collect(),
        previous_mask: name("previous_mask"),
        output_mask: name("output_mask"),
        delay_ring: (0..FORCE_CONTROLLER_DELAY_WORDS)
            .map(|i| name(&format!("delay_{i}")))
            .collect(),
        delay_head: name("delay_head"),
        delay_offset: name("delay_offset"),
        rising_ages: (0..FORCE_CONTROLLER_COUNTER_PAIRS)
            .map(|i| name(&format!("rising_age_{i}")))
            .collect(),
        falling_ages: (0..FORCE_CONTROLLER_COUNTER_PAIRS)
            .map(|i| name(&format!("falling_age_{i}")))
            .collect(),
        direction_latch: name("direction_latch"),
        direction_age: name("direction_age"),
        contexts: (0..config.source_context_count)
            .map(|i| name(&format!("context_{i}")))
            .collect(),
    };
    let valid = name("valid");
    let zero = name("zero_queue");
    let zero_full = name("zero_full_state");
    let consumer_fields: Vec<_> = [
        &symbols.previous_mask,
        &symbols.output_mask,
        &symbols.delay_head,
        &symbols.delay_offset,
        &symbols.direction_latch,
        &symbols.direction_age,
    ]
    .into_iter()
    .chain(symbols.delay_ring.iter())
    .chain(symbols.rising_ages.iter())
    .chain(symbols.falling_ages.iter())
    .collect();
    let mut out = String::new();
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    line("// AI decision (2026-11-01): Preserve one source controller bank across parent-owned lineworks.".into());
    line("// Origin: AI-assisted MSC generation; source clear service and pinned OB shared-global calling context.".into());
    for field in [
        &symbols.generation,
        &symbols.source_owner,
        &symbols.active,
        &symbols.count,
        &symbols.head,
        &symbols.fault,
    ]
    .into_iter()
    .chain(symbols.ring.iter())
    .chain(consumer_fields.iter().copied())
    .chain(symbols.contexts.iter())
    {
        line(format!("int {field};"));
    }
    line(format!("void {zero}() {{"));
    for field in &symbols.ring {
        line(format!("{field} = 0;"));
    }
    line(format!("{} = 0; {} = 0; }}", symbols.count, symbols.head));
    line(format!("void {zero_full}() {{ {zero}();"));
    for field in &consumer_fields {
        line(format!("{field} = 0;"));
    }
    line("}".into());
    line(format!("int {valid}(int token) {{"));
    line(format!(
        "if ({} == 0) {{ {} = 1; return 0; }}",
        symbols.active, symbols.fault
    ));
    line(format!(
        "if (token != {}) {{ {} = 1; return 0; }}",
        symbols.generation, symbols.fault
    ));
    line(format!("{} = 0; return 1; }}", symbols.fault));
    line(format!("void {}() {{", symbols.invalidate));
    // Preserve generation through invalidation, so a rebind cannot revive a token.
    line(format!(
        "{} = 0; {} = 0; {} = 0;",
        symbols.active, symbols.source_owner, symbols.fault
    ));
    for field in &symbols.contexts {
        line(format!("{field} = 0;"));
    }
    line(format!("{zero_full}(); }}"));
    let parameters = std::iter::once("int source_owner".to_string())
        .chain((0..config.source_context_count).map(|i| format!("int source_context_{i}")))
        .collect::<Vec<_>>()
        .join(", ");
    line(format!("int {}({parameters}) {{", symbols.bind));
    line(format!(
        "if (source_owner == 0) {{ {} = 2; return 0; }}",
        symbols.fault
    ));
    line(format!(
        "if ({} == 0xFFFFFFFF) {{ {} = 0; {} = 3; return 0; }}",
        symbols.generation, symbols.active, symbols.fault
    ));
    line(format!(
        "{} = {} + 1; {} = source_owner; {} = 1; {} = 0;",
        symbols.generation, symbols.generation, symbols.source_owner, symbols.active, symbols.fault
    ));
    for (i, field) in symbols.contexts.iter().enumerate() {
        line(format!("{field} = source_context_{i};"));
    }
    line(format!("{zero_full}(); return {}; }}", symbols.generation));
    let forwarded = std::iter::once("source_owner".to_string())
        .chain((0..config.source_context_count).map(|i| format!("source_context_{i}")))
        .collect::<Vec<_>>()
        .join(", ");
    line(format!(
        "int {}({parameters}) {{ return {}({forwarded}); }}",
        symbols.rebind, symbols.bind
    ));
    line(format!(
        "int {}(int token, int index) {{",
        symbols.context_key
    ));
    line(format!("if ({valid}(token) == 0) {{ return 0; }}"));
    for (i, field) in symbols.contexts.iter().enumerate() {
        line(format!("if (index == {i}) {{ return {field}; }}"));
    }
    line(format!("{} = 4; return 0; }}", symbols.fault));
    line(format!(
        "int {}(int token, int index) {{",
        symbols.read_mask
    ));
    line(format!("if ({valid}(token) == 0) {{ return 0; }}"));
    for (i, field) in symbols.ring.iter().enumerate() {
        line(format!("if (index == {i}) {{ return {field}; }}"));
    }
    line(format!("{} = 5; return 0; }}", symbols.fault));
    line(format!(
        "int {}(int token, int index, int value) {{",
        symbols.seed_mask
    ));
    line(format!("if ({valid}(token) == 0) {{ return 0; }}"));
    for (i, field) in symbols.ring.iter().enumerate() {
        line(format!(
            "if (index == {i}) {{ {field} = value; return 1; }}"
        ));
    }
    line(format!("{} = 5; return 0; }}", symbols.fault));
    line(format!(
        "int {}(int token, int count, int head) {{",
        symbols.seed_queue
    ));
    line(format!("if ({valid}(token) == 0) {{ return 0; }}"));
    // Preserve raw u32 payload words: these seed APIs deliberately do not invent
    // queue-consumption or argument-clamping behavior.
    line(format!(
        "{} = count; {} = head; return 1; }}",
        symbols.count, symbols.head
    ));
    line(format!("int {}(int token) {{", symbols.clear));
    line(format!("if ({valid}(token) == 0) {{ return 0xFFFFFFFF; }}"));
    line(format!("{zero}(); return 0; }}"));
    line(format!(
        "int {}(int token, int call_context, int value) {{",
        symbols.set_delay_offset
    ));
    line("int found;".into());
    line(format!("if ({valid}(token) == 0) {{ return 0xFFFFFFFF; }}"));
    line("found = 0;".into());
    for context in &symbols.contexts {
        line(format!(
            "if (call_context != 0) {{ if (call_context == {context}) {{ found = 1; }} }}"
        ));
    }
    line(format!(
        "if (found == 0) {{ {} = 4; return 0xFFFFFFFF; }}",
        symbols.fault
    ));
    // MSC comparisons are signed. Explicitly remove the high-bit domain before
    // comparing with60, so0xFFFFFFFF cannot become an admitted negative delay.
    line(
        "if ((value & 0x80000000) != 0) { value = 59; } else { if (value >= 60) { value = 59; } }"
            .into(),
    );
    line(format!("{} = value; return 0; }}", symbols.delay_offset));
    line(format!("int {}(int token) {{", symbols.consume));
    line("int raw_mask; int changed; int delay_sum; int write_index;".into());
    line(format!("if ({valid}(token) == 0) {{ return 0xFFFFFFFF; }}"));
    line(format!(
        "if ({} != 0) {{ if ({} < 0) {{ {} = 7; return 0xFFFFFFFF; }} if ({} >= 180) {{ {} = 7; return 0xFFFFFFFF; }} }}",
        symbols.count, symbols.head, symbols.fault, symbols.head, symbols.fault
    ));
    line(format!(
        "if ({} < 0) {{ {} = 7; return 0xFFFFFFFF; }} if ({} >= 60) {{ {} = 7; return 0xFFFFFFFF; }}",
        symbols.delay_head, symbols.fault, symbols.delay_head, symbols.fault
    ));
    for bit in 0..32 {
        let index = counter_index(bit)?;
        for field in [&symbols.rising_ages[index], &symbols.falling_ages[index]] {
            line(format!("{field} = {field} + 1;"));
        }
    }
    line(format!(
        "{} = {} + 1; raw_mask = 0;",
        symbols.direction_age, symbols.direction_age
    ));
    line(format!("if ({} != 0) {{", symbols.count));
    for (i, field) in symbols.ring.iter().enumerate() {
        line(format!(
            "if ({} == {i}) {{ raw_mask = {field}; {field} = 0; }}",
            symbols.head
        ));
    }
    line(format!(
        "{} = {} - 1; {} = {} + 1; if ({} == 180) {{ {} = 0; }} }}",
        symbols.count, symbols.count, symbols.head, symbols.head, symbols.head, symbols.head
    ));
    line(format!("changed = {} ^ raw_mask;", symbols.previous_mask));
    for bit in 0..32 {
        let index = counter_index(bit)?;
        let mask = 1u32 << bit;
        line(format!(
            "if ((changed & 0x{mask:08X}) != 0) {{ if ((raw_mask & 0x{mask:08X}) != 0) {{ {} = 0; }} else {{ {} = 0; }} }}",
            symbols.rising_ages[index], symbols.falling_ages[index]
        ));
    }
    line(format!(
        "if ((raw_mask & 0x3C) != 0) {{ {} = raw_mask & 0x3C; {} = 0; }}",
        symbols.direction_latch, symbols.direction_age
    ));
    line(format!("{} = raw_mask;", symbols.previous_mask));
    line(format!(
        "delay_sum = {} + {};",
        symbols.delay_head, symbols.delay_offset
    ));
    // MSC integer remainder is signed. Split the unsigned high bit before
    // taking modulo so negative-looking raw words retain unsigned remainders.
    let high_bit_remainder = (1u64 << 31) % FORCE_CONTROLLER_DELAY_WORDS as u64;
    line(format!(
        "if (delay_sum < 0) {{ write_index = (((delay_sum & 0x7FFFFFFF) % 60) + {high_bit_remainder}) % 60; }} else {{ write_index = delay_sum % 60; }}"
    ));
    for (i, field) in symbols.delay_ring.iter().enumerate() {
        line(format!(
            "if (write_index == {i}) {{ {field} = raw_mask & 0x00FFFFFF; }}"
        ));
    }
    for (i, field) in symbols.delay_ring.iter().enumerate() {
        line(format!(
            "if ({} == {i}) {{ {} = {field}; }}",
            symbols.delay_head, symbols.output_mask
        ));
    }
    line(format!(
        "{} = {} + 1; if ({} == 60) {{ {} = 0; }} return {}; }}",
        symbols.delay_head,
        symbols.delay_head,
        symbols.delay_head,
        symbols.delay_head,
        symbols.output_mask
    ));
    let mut enqueue_parameters = vec![
        "int token".to_string(),
        "int future_offset".to_string(),
        "int mask".to_string(),
        "int owner_unit_key".to_string(),
    ];
    for i in 0..FORCE_CONTROLLER_UNIT_SNAPSHOT_ROWS {
        enqueue_parameters.extend([
            format!("int snapshot_key_{i}"),
            format!("int snapshot_state_{i}"),
            format!("int snapshot_flag_{i}"),
        ]);
    }
    line(format!(
        "int {}({}) {{",
        symbols.enqueue,
        enqueue_parameters.join(", ")
    ));
    line(
        "int found; int state_byte; int secondary_flag; int sum; int index; int extended_count;"
            .into(),
    );
    line(format!("if ({valid}(token) == 0) {{ return 0xFFFFFFFF; }}"));
    line("found = 0; state_byte = 0; secondary_flag = 0;".into());
    for i in 0..FORCE_CONTROLLER_UNIT_SNAPSHOT_ROWS {
        line(format!(
            "if (found == 0) {{ if (snapshot_key_{i} != 255) {{ if (snapshot_key_{i} == owner_unit_key) {{ found = 1; state_byte = snapshot_state_{i} & 0xFF; secondary_flag = snapshot_flag_{i} & 0xFF; }} }} }}"
        ));
    }
    line("if (found == 0) { return 0; }".into());
    line("if (state_byte == 8) { if (secondary_flag == 0) { return 0; } if ((mask & 0x1C0) != 0) { return 0; } }".into());
    line(format!("sum = {} + future_offset;", symbols.head));
    let high_bit_remainder_180 = (1u64 << 31) % FORCE_CONTROLLER_RING_WORDS as u64;
    line(format!(
        "if (sum < 0) {{ index = (((sum & 0x7FFFFFFF) % 180) + {high_bit_remainder_180}) % 180; }} else {{ index = sum % 180; }}"
    ));
    for (i, field) in symbols.ring.iter().enumerate() {
        line(format!("if (index == {i}) {{ {field} = {field} | mask; }}"));
    }
    line("extended_count = future_offset + 1;".into());
    line(format!(
        "if ((extended_count ^ 0x80000000) > ({} ^ 0x80000000)) {{ {} = extended_count; }} return 0; }}",
        symbols.count, symbols.count
    ));
    line(format!(
        "int {}(int owner, int call_context, int selector) {{",
        symbols.service
    ));
    line(format!(
        "if (selector != 0x{:08X}) {{ {} = 6; {} = {} | 0x100; return 0xFFFFFFFF; }}",
        config.clear_selector,
        symbols.fault,
        config.context_flags_symbol,
        config.context_flags_symbol
    ));
    line("int result;".into());
    line(format!("result = {}(owner);", symbols.clear));
    line(format!(
        "if (result == 0xFFFFFFFF) {{ {} = {} | 0x100; }}",
        config.context_flags_symbol, config.context_flags_symbol
    ));
    line("return result; }".into());
    line("// End, origin is AI-assisted MSC generation; source clear service and pinned OB shared-global calling context.".into());
    Ok(ControllerArtifact {
        shim:MscShim { service:config.source_service.clone(),vector_index:config.vector_index,selector_prefix:vec![config.clear_selector],argument_words:1,target_image_sha256:config.target_image_sha256.clone(),target_execution_scope:config.target_execution_scope.clone(),evidence_level:MappingEvidence::NativeAbi,source_evidence:config.source_evidence.clone(),target_evidence:config.target_evidence.clone(),state_ownership:"One bank per explicitly bootstrapped parent script instance; all linework contexts share it. Minted owner tokens change on rebind; invalidation preserves generation; generation exhaustion fails closed. Native actor lifetime, one-consumer-step scheduling, actor snapshot fact projection and target input publication require separate integration proof.".into(),model_resource_clock_contract:"Source clear touches exactly180 mask words plus count/head and preserves history/ages/latch. Bind/invalidate reset all312 source state words. Separate consumer preserves32-bit wrap, transition indexing and60-word delay. Guarded enqueue takes61 explicit snapshot-fact words; it is not sourceAI2/1's3wordservice alias. No nativeOB fact extraction/input publication, model/resource/clock operation or scheduler implementation.".into(),function_symbol:symbols.service.clone(),reset_symbol:symbols.invalidate.clone(),msc_source:out },
        symbols,cleared_state_words:FORCE_CONTROLLER_RING_WORDS+2,reset_source_state_words:FORCE_CONTROLLER_STATE_WORDS,enqueue_argument_words:4+3*FORCE_CONTROLLER_UNIT_SNAPSHOT_ROWS,ownership:"Conditional on one live controller being explicitly bound to its actor-owned parent-script bank; a source callback context is not the bank key. Enqueue's extra snapshot facts require a native owner projection; it is not the source three-word service ABI. Registry approval remains separate from building this executable adapter.".into(),
    })
}

/// Build the independent arity2 delay service without changing the existing
/// CLEAR shim API. Its full bank source includes callable CLEAR/enqueue helpers.
/// For simultaneous CLEAR/delay lowering, use build_service_composition so both
/// declarations carry the exact same source and parsed symbol inventory.
pub fn build_delay_shim(
    config: &ControllerConfig,
    delay: &ControllerDelayServiceConfig,
) -> Result<MscShim, String> {
    let controller = build(config)?;
    if !digest(&delay.source_service.module_image_sha256)
        || delay.source_service.interface_id.trim().is_empty()
        || delay.vector_index >= 4096
        || !evidence(&delay.source_evidence)
        || !evidence(&delay.target_evidence)
    {
        return Err(fail(
            "delay shim requires scoped source identity, vector and evidence",
        ));
    }
    if delay.source_service == config.source_service
        && delay.vector_index == config.vector_index
        && delay.selector == config.clear_selector
    {
        return Err(fail(
            "delay operation selector collides with the configured CLEAR service",
        ));
    }
    let s = &controller.symbols;
    let mut shim = controller.shim.clone();
    let mut source = shim.msc_source;
    source.push_str(&format!(
        "int {}(int owner, int call_context, int selector, int value) {{\nint result;\n",
        s.delay_service
    ));
    source.push_str(&format!(
        "if (selector != 0x{:08X}) {{ {} = 6; {} = {} | 0x100; return 0xFFFFFFFF; }}\n",
        delay.selector, s.fault, config.context_flags_symbol, config.context_flags_symbol
    ));
    source.push_str(&format!(
        "result = {}(owner, call_context, value);\nif (result == 0xFFFFFFFF) {{ {} = {} | 0x100; }}\nreturn result;\n}}\n",
        s.set_delay_offset, config.context_flags_symbol, config.context_flags_symbol
    ));
    shim.service = delay.source_service.clone();
    shim.vector_index = delay.vector_index;
    shim.selector_prefix = vec![delay.selector];
    shim.argument_words = 2;
    shim.function_symbol = s.delay_service.clone();
    shim.source_evidence = delay.source_evidence.clone();
    shim.target_evidence = delay.target_evidence.clone();
    shim.state_ownership = "One explicitly bound parent-script bank; owner is its minted generation token, not the source engine-owner pointer. The delay shim additionally requires a nonzero context word bound to this bank; foreign-context equal-token collisions fail. Equal token and context facts reused in multiple banks still require the external parent/owner projection contract. Native actor installation, retirement and input publication are not supplied.".into();
    shim.model_resource_clock_contract = "Native unsigned delay setter writes min(requested,59) and returns0 without19 snapshot facts or consumer advancement. The shim's selector/token/context rejection policy writes fault6/1/4 respectively, ORs source-context flags0x100 and returns0xFFFFFFFF. The separate61-word enqueue contract and existing CLEAR callable remain unchanged. Native service registry approval, source-owner-to-token bridge and actual scheduling remain unresolved.".into();
    shim.msc_source = source;
    Ok(shim)
}

/// Compose both source arities into one parent-owned bank. The emitter checks
/// each declaration independently and emits the exact shared definitions once.
pub fn build_service_composition(
    config: &ControllerConfig,
    delay: &ControllerDelayServiceConfig,
) -> Result<ControllerServiceComposition, String> {
    let controller = build(config)?;
    let delay_shim = build_delay_shim(config, delay)?;
    let mut clear_shim = controller.shim;
    clear_shim.msc_source = delay_shim.msc_source.clone();
    Ok(ControllerServiceComposition {
        shims: vec![clear_shim, delay_shim],
        symbols: controller.symbols,
        ownership: controller.ownership,
    })
}
