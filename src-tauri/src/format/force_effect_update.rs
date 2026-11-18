//! Kind-6 particle age and callback eligibility for EXVS Mod Project.
//!
//! Native evidence: Force 81401810's two ring-buffer update loops. This pure
//! age contract owns runtime age/previous-age only. The independent 8140177C
//! completion predicate is read-only; neither API spawns, compacts, dispatches
//! callbacks, selects shaders, or reconstructs a complete scheduler.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceKind6AgeState {
    pub lifetime_ticks: i32,
    pub age_ticks: i32,
    pub previous_age_ticks: i32,
    /// Original runtime byte 24; its wider gameplay meaning is not assigned.
    pub runtime_flag24: bool,
    /// Original runtime byte 25; a nonzero value wraps age above lifetime.
    pub runtime_flag25: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceKind6AgeStep {
    pub before: ForceKind6AgeState,
    pub after: ForceKind6AgeState,
    pub authored_delta_ticks: i32,
    pub previous_age_written: bool,
    pub wrapped_lifetimes: u32,
    pub callback_active: bool,
    /// Temporary context+8 value during the selected callback table.
    pub callback_delta: Option<f32>,
    /// Context+8 must be restored to this value after callback dispatch.
    pub restore_delta: f32,
}

/// Read only the proved ordinary kind-6 age ABI, not an arbitrary node kind.
pub fn parse_force_kind6_age_state(runtime: &[u8]) -> Result<ForceKind6AgeState, String> {
    if runtime.len() < 26 {
        return Err("Kind-6 age runtime requires bytes through offset 25".to_owned());
    }
    let signed = |offset| {
        i32::from_le_bytes(
            runtime[offset..offset + 4]
                .try_into()
                .expect("checked runtime span"),
        )
    };
    Ok(ForceKind6AgeState {
        lifetime_ticks: signed(12),
        age_ticks: signed(16),
        previous_age_ticks: signed(20),
        runtime_flag24: runtime[24] != 0,
        runtime_flag25: runtime[25] != 0,
    })
}

/// Advance age BEFORE property evaluation, as in native 81401810.
///
/// Domain: an eligible positive-delta update from the outer effect dispatcher,
/// positive lifetime, and nonoverflowing signed fixed-point arithmetic. The
/// native loop's repeated lifetime subtraction is evaluated in constant time.
/// No wall-clock FPS, birth scheduling, callback order, or cleanup is inferred.
pub fn advance_force_kind6_age(
    before: ForceKind6AgeState,
    delta: f32,
) -> Result<ForceKind6AgeStep, String> {
    if before.lifetime_ticks <= 0 {
        return Err("Kind-6 age lifetime must be positive".to_owned());
    }
    if !delta.is_finite() || delta <= 0.0 {
        return Err("Kind-6 age step requires an eligible finite positive native delta".to_owned());
    }
    let fixed_delta = delta * 10_000.0;
    // ARM VCVT.S32.F32 is only represented in its nonoverflowing domain.
    if !fixed_delta.is_finite() || fixed_delta >= 2_147_483_648.0 {
        return Err("Kind-6 authored delta exceeds signed tick range".to_owned());
    }
    let authored_delta_ticks = fixed_delta as i32;
    let previous_age_written = before.age_ticks <= before.lifetime_ticks;
    let mut after = before;
    if previous_age_written {
        after.previous_age_ticks = before.age_ticks;
        after.age_ticks = before
            .age_ticks
            .checked_add(authored_delta_ticks)
            .ok_or("Kind-6 age addition exceeds signed tick range")?;
    }
    let wrapped_lifetimes = if before.runtime_flag25 && after.age_ticks > before.lifetime_ticks {
        // Native subtracts only while age > lifetime: exact multiples end at
        // lifetime, never zero. i64 avoids intermediate signed overflow.
        let wraps = (i64::from(after.age_ticks) - 1) / i64::from(before.lifetime_ticks);
        after.age_ticks =
            (i64::from(after.age_ticks) - wraps * i64::from(before.lifetime_ticks)) as i32;
        wraps as u32
    } else {
        0
    };
    let callback_active = after.age_ticks > 0
        && (after.age_ticks <= after.lifetime_ticks
            || before.runtime_flag24
            || before.runtime_flag25);
    let callback_delta = if callback_active {
        let old_age_units = before.age_ticks as f32 * 0.0001;
        let selected = if old_age_units < 0.0 {
            delta + old_age_units
        } else {
            delta
        };
        if !selected.is_finite() {
            return Err("Kind-6 callback delta overflow".to_owned());
        }
        Some(selected)
    } else {
        None
    };
    Ok(ForceKind6AgeStep {
        before,
        after,
        authored_delta_ticks,
        previous_age_written,
        wrapped_lifetimes,
        callback_active,
        callback_delta,
        restore_delta: delta,
    })
}

/// Apply only age fields to the same runtime snapshot; callback execution and
/// temporary context-delta restoration remain the caller's explicit duties.
/// Invalid or stale caller-authored steps leave the byte slice unchanged.
pub fn apply_force_kind6_age_step(
    runtime: &mut [u8],
    step: &ForceKind6AgeStep,
) -> Result<(), String> {
    let current = parse_force_kind6_age_state(runtime)?;
    if current != step.before {
        return Err("Kind-6 age step does not own the current runtime snapshot".to_owned());
    }
    if advance_force_kind6_age(step.before, step.restore_delta)? != *step {
        return Err("Kind-6 age step is inconsistent with native state transition".to_owned());
    }
    if step.previous_age_written {
        runtime[20..24].copy_from_slice(&step.after.previous_age_ticks.to_le_bytes());
    }
    if step.previous_age_written || step.wrapped_lifetimes != 0 {
        runtime[16..20].copy_from_slice(&step.after.age_ticks.to_le_bytes());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceKind6CompletionReason {
    NoSourceNode,
    NoScheduleStates,
    ForcedComplete,
    PendingSchedule,
    LiveParticles,
    AllSchedulesAndParticlesComplete,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceKind6Completion {
    pub complete: bool,
    pub reason: ForceKind6CompletionReason,
    pub schedule_states_inspected: u16,
    pub blocking_schedule: Option<u16>,
    /// Only present when the original predicate reaches the final count read.
    pub live_particles: Option<u16>,
}

fn completion_word(bytes: &[u8], at: usize) -> Result<u32, String> {
    let value = bytes.get(at..at + 4).ok_or_else(|| {
        format!("Kind-6 completion word at {at} is outside its supplied source span")
    })?;
    Ok(u32::from_le_bytes(value.try_into().expect("checked word")))
}

fn completion_half(bytes: &[u8], at: usize) -> Result<u16, String> {
    let value = bytes.get(at..at + 2).ok_or_else(|| {
        format!("Kind-6 completion halfword at {at} is outside its supplied source span")
    })?;
    Ok(u16::from_le_bytes(
        value.try_into().expect("checked halfword"),
    ))
}

fn completion_byte(bytes: &[u8], at: usize) -> Result<u8, String> {
    bytes.get(at).copied().ok_or_else(|| {
        format!("Kind-6 completion byte at {at} is outside its supplied source span")
    })
}

/// Evaluate the read-only original 8140177C predicate. `source_node` and
/// `schedule_states` must represent the runtime pointers at +12/+48; their
/// address-space resolution remains the caller's responsibility.
///
/// Preserves native short-circuit order: a null node completes immediately,
/// zero schedule states do not complete even with the override set, and the
/// forced-complete byte bypasses descriptor/state/particle-count inspection.
/// The routine does not remove particles or compact an array.
pub fn evaluate_force_kind6_completion(
    runtime: &[u8],
    source_node: Option<&[u8]>,
    schedule_states: &[u8],
) -> Result<ForceKind6Completion, String> {
    let mut result = ForceKind6Completion {
        complete: false,
        reason: ForceKind6CompletionReason::NoScheduleStates,
        schedule_states_inspected: 0,
        blocking_schedule: None,
        live_particles: None,
    };
    if completion_word(runtime, 12)? == 0 {
        result.complete = true;
        result.reason = ForceKind6CompletionReason::NoSourceNode;
        return Ok(result);
    }
    let count = completion_half(runtime, 62)?;
    if count == 0 {
        return Ok(result);
    }
    if completion_byte(runtime, 84)? != 0 {
        result.complete = true;
        result.reason = ForceKind6CompletionReason::ForcedComplete;
        return Ok(result);
    }
    let node = source_node.ok_or("Kind-6 completion requires its source node")?;
    let source_array = completion_word(runtime, 48)?;
    let needed = usize::from(count) * 44;
    if source_array == 0 || source_array.checked_add(needed as u32).is_none() {
        return Err("Kind-6 completion state array is null or wraps ARM32".into());
    }
    let states = schedule_states
        .get(..needed)
        .ok_or("Kind-6 completion state count exceeds its supplied array span")?;
    let periodic = completion_word(node, 1456)? != 0;
    for index in 0..count {
        let at = usize::from(index) * 44;
        let state = &states[at..at + 44];
        result.schedule_states_inspected += 1;
        let done = if periodic {
            if state[16] != 0 {
                true
            } else if completion_word(node, 1464)? != 0 {
                completion_byte(node, 1228)? == 0 && completion_word(state, 0)? == 0
            } else {
                true
            }
        } else if state[22] != 0 {
            true
        } else {
            completion_byte(node, 1227)? == 0
                && completion_half(state, 16)? >= completion_half(state, 20)?
        };
        if !done {
            result.reason = ForceKind6CompletionReason::PendingSchedule;
            result.blocking_schedule = Some(index);
            return Ok(result);
        }
    }
    let particles = completion_half(runtime, 68)?;
    result.live_particles = Some(particles);
    result.complete = particles == 0;
    result.reason = if result.complete {
        ForceKind6CompletionReason::AllSchedulesAndParticlesComplete
    } else {
        ForceKind6CompletionReason::LiveParticles
    };
    Ok(result)
}
