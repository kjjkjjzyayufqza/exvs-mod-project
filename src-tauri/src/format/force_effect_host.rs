//! Native OB host-side prerequisites for the in-repository Force effect port.
//!
//! The outer caller is resumable at every external service. The caller must
//! perform that service and supply its resulting host state before resuming;
//! acknowledging a boundary is not an implementation of the service. This
//! module does not select a source-stop policy, schedule a frame, dereference
//! process pointers, or claim complete Force/OB effect equivalence.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The visible fields read or written by original OB caller 1402F34C0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectHostObject {
    pub removal_byte: u8,
    pub lifetime_byte: u8,
    pub countdown_bits: u32,
    pub instance_index: u32,
    pub parent_id: u32,
    pub local_stop_request: u32,
    /// First word of the resource descriptor passed by identity at object+112.
    /// External services retain ownership of the complete descriptor/catalog.
    pub resource_key: u32,
}

/// Caller-owned snapshots. Parent IDs and instance indices are distinct.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectHostState {
    /// Logical identity of the currently supplied native manager snapshot.
    /// It is retained across lookup calls and is never dereferenced here.
    pub manager_scope: u64,
    pub object: ForceObEffectHostObject,
    pub parent_stop_requests: BTreeMap<u32, u32>,
}

/// COMISS branch semantics require the caller's denormal-input mode.
/// Floating exception status/traps are outside this host-field contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectHostFloatMode {
    pub denormals_are_zero: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForceObEffectHostCallKind {
    /// Original 1450D0, before the first request-1 parent write. This includes
    /// mutex/resource/command services, not an assumed emission no-op.
    FirstStopScheduling {
        resource_key: u32,
        instance_index: u32,
        parent_id: u32,
    },
    /// Original 172130 receives the INSTANCE index in EDX, not the parent ID.
    SynchronizeFieldEffect { instance_index: u32 },
    LookupResource { resource_key: u32 },
    /// Original virtual+48 receives resource+204 in XMM1.
    Virtual48 { countdown_bits: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectHostCall {
    pub kind: ForceObEffectHostCallKind,
    pub manager_scope_at_call: u64,
    pub object_at_call: ForceObEffectHostObject,
    pub selected_parent_stop_at_call: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
enum ForceObEffectStopStage {
    AfterFirstScheduling,
    AfterFieldSynchronization,
    AfterLookup { manager_scope: u64 },
    AfterVirtual48 { countdown_bits: u32 },
}

/// A continuation is returned only with its required external call. Consume it
/// once, after applying caller-supplied post-service state to the host snapshot.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectStopContinuation {
    request: u32,
    float_mode: ForceObEffectHostFloatMode,
    stage: ForceObEffectStopStage,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ForceObEffectStopProgress {
    Complete,
    Await {
        call: ForceObEffectHostCall,
        continuation: ForceObEffectStopContinuation,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum ForceObEffectHostLookup {
    End,
    Found { field_204_bits: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "camelCase")]
pub enum ForceObEffectHostReply {
    /// The caller has performed the named service, including all its state
    /// changes. The adapter neither supplies nor infers those changes.
    ExternalReturned,
    ResourceLookup { manager_scope: u64, outcome: ForceObEffectHostLookup },
    /// Select only after the actual virtual target is proved to be 195FE0.
    ApplyNativeDefaultVirtual48,
}

fn host_call(
    state: &ForceObEffectHostState,
    request: u32,
    float_mode: ForceObEffectHostFloatMode,
    stage: ForceObEffectStopStage,
    kind: ForceObEffectHostCallKind,
) -> ForceObEffectStopProgress {
    let selected_parent_stop_at_call = if state.object.instance_index == u32::MAX {
        None
    } else {
        state.parent_stop_requests.get(&state.object.parent_id).copied()
    };
    ForceObEffectStopProgress::Await {
        call: ForceObEffectHostCall {
            kind,
            manager_scope_at_call: state.manager_scope,
            object_at_call: state.object,
            selected_parent_stop_at_call,
        },
        continuation: ForceObEffectStopContinuation {
            request,
            float_mode,
            stage,
        },
    }
}

/// Begin the raw native caller. Only local request value TWO is terminal;
/// unknown request words, repeats and a later request zero are retained.
pub fn begin_force_ob_effect_stop(
    state: &mut ForceObEffectHostState,
    request: u32,
    float_mode: ForceObEffectHostFloatMode,
) -> Result<ForceObEffectStopProgress, String> {
    if state.object.local_stop_request == 2 {
        return Ok(ForceObEffectStopProgress::Complete);
    }
    if request == 1 && state.object.local_stop_request == 0 {
        return Ok(host_call(
            state,
            request,
            float_mode,
            ForceObEffectStopStage::AfterFirstScheduling,
            ForceObEffectHostCallKind::FirstStopScheduling {
                resource_key: state.object.resource_key,
                instance_index: state.object.instance_index,
                parent_id: state.object.parent_id,
            },
        ));
    }
    update_parent_request(state, request, float_mode)
}

fn update_parent_request(
    state: &mut ForceObEffectHostState,
    request: u32,
    float_mode: ForceObEffectHostFloatMode,
) -> Result<ForceObEffectStopProgress, String> {
    // Reread after the first service: it may change the handle or parent ID.
    if state.object.instance_index == u32::MAX {
        return Ok(store_local_request(state, request, float_mode));
    }
    let parent = state
        .parent_stop_requests
        .get_mut(&state.object.parent_id)
        .ok_or_else(|| format!("Missing caller-supplied OB parent record {}", state.object.parent_id))?;
    *parent = (*parent).max(request);
    Ok(host_call(
        state,
        request,
        float_mode,
        ForceObEffectStopStage::AfterFieldSynchronization,
        ForceObEffectHostCallKind::SynchronizeFieldEffect {
            instance_index: state.object.instance_index,
        },
    ))
}

fn store_local_request(
    state: &mut ForceObEffectHostState,
    request: u32,
    float_mode: ForceObEffectHostFloatMode,
) -> ForceObEffectStopProgress {
    state.object.local_stop_request = request;
    if request == 2 {
        state.object.removal_byte = 1;
        return ForceObEffectStopProgress::Complete;
    }
    host_call(
        state,
        request,
        float_mode,
        ForceObEffectStopStage::AfterLookup { manager_scope: state.manager_scope },
        ForceObEffectHostCallKind::LookupResource {
            resource_key: state.object.resource_key,
        },
    )
}

/// COMISS/JBE takes the positive branch only for ordered values above zero.
pub fn force_ob_effect_positive_204(bits: u32, mode: ForceObEffectHostFloatMode) -> bool {
    let magnitude = bits & 0x7fff_ffff;
    bits & 0x8000_0000 == 0
        && magnitude != 0
        && magnitude <= 0x7f80_0000
        && !(mode.denormals_are_zero && magnitude < 0x0080_0000)
}

/// Resume only the boundary that was returned. Host state must already include
/// any external service mutations; no initial terminal guard is rechecked.
pub fn resume_force_ob_effect_stop(
    state: &mut ForceObEffectHostState,
    continuation: ForceObEffectStopContinuation,
    reply: ForceObEffectHostReply,
) -> Result<ForceObEffectStopProgress, String> {
    let ForceObEffectStopContinuation { request, float_mode, stage } = continuation;
    match (stage, reply) {
        (ForceObEffectStopStage::AfterFirstScheduling, ForceObEffectHostReply::ExternalReturned) => {
            update_parent_request(state, request, float_mode)
        }
        (ForceObEffectStopStage::AfterFieldSynchronization, ForceObEffectHostReply::ExternalReturned) => {
            Ok(store_local_request(state, request, float_mode))
        }
        (ForceObEffectStopStage::AfterLookup { manager_scope }, ForceObEffectHostReply::ResourceLookup { manager_scope: reply_scope, outcome }) => {
            if manager_scope != reply_scope {
                return Err("OB effect lookup reply belongs to a different captured manager".to_owned());
            }
            match outcome {
                ForceObEffectHostLookup::Found { field_204_bits }
                    if force_ob_effect_positive_204(field_204_bits, float_mode) => Ok(host_call(
                        state,
                        request,
                        float_mode,
                        ForceObEffectStopStage::AfterVirtual48 { countdown_bits: field_204_bits },
                        ForceObEffectHostCallKind::Virtual48 { countdown_bits: field_204_bits },
                    )),
                _ => Ok(ForceObEffectStopProgress::Complete),
            }
        }
        (ForceObEffectStopStage::AfterVirtual48 { .. }, ForceObEffectHostReply::ExternalReturned) => {
            Ok(ForceObEffectStopProgress::Complete)
        }
        (ForceObEffectStopStage::AfterVirtual48 { countdown_bits }, ForceObEffectHostReply::ApplyNativeDefaultVirtual48) => {
            apply_force_ob_effect_default_virtual48(&mut state.object, countdown_bits);
            Ok(ForceObEffectStopProgress::Complete)
        }
        _ => Err("OB effect host reply does not match its pending native boundary".to_owned()),
    }
}

/// Original 195FE0: preserve raw XMM1 bits, then enable the countdown byte.
pub fn apply_force_ob_effect_default_virtual48(object: &mut ForceObEffectHostObject, bits: u32) {
    object.countdown_bits = bits;
    object.lifetime_byte = 1;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectCommandIndexGroup {
    /// Raw queue+80 selector retained for the caller's duplexed ownership join.
    pub selector: u32,
    pub words: Vec<u64>,
    pub min_index: u32,
    pub max_index: u32,
}

/// The caller supplies the actual selected index-group snapshot. This leaf does
/// not invent how the engine rotates groups or publishes them to a GPU pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectCommandPool {
    pub free_head: u32,
    pub live_count: u32,
    pub free_next: Vec<u32>,
    pub slots: Vec<Vec<u8>>,
    pub active_group: ForceObEffectCommandIndexGroup,
}

/// Original 177150 in its valid, nonaliasing, caller-bounded memory domain.
/// Empty free lists return None without changing the pool. Invalid memory
/// layouts return an error before mutation rather than mimicking a native fault.
pub fn allocate_force_ob_effect_command(pool: &mut ForceObEffectCommandPool) -> Result<Option<u32>, String> {
    let index = pool.free_head;
    if index == u32::MAX {
        return Ok(None);
    }
    let at = index as usize;
    let next = *pool.free_next.get(at).ok_or("OB command free-list index is outside supplied storage")?;
    if pool.slots.get(at).map_or(true, |slot| slot.len() != 64) {
        return Err("OB command allocation requires the actual 64-byte slot".to_owned());
    }
    let word_index = at >> 6;
    if word_index >= pool.active_group.words.len() {
        return Err("OB command index bitset is outside supplied storage".to_owned());
    }
    pool.live_count = pool.live_count.wrapping_add(1);
    pool.free_head = next;
    pool.slots[at].fill(0);
    pool.slots[at][16..20].copy_from_slice(&1_u32.to_le_bytes());
    pool.active_group.words[word_index] |= 1_u64 << (index & 63);
    pool.active_group.min_index = pool.active_group.min_index.min(index);
    pool.active_group.max_index = pool.active_group.max_index.max(index);
    Ok(Some(index))
}

/// Original 177040 selects by the target element word at+40. Kind6 tests the
/// complete word at+0, so 0x100 selects the nonzero branch too.
pub fn force_ob_effect_stop_queue_offset(kind: u32, flag_word: u32) -> Option<u32> {
    match kind {
        0 | 2 | 4 => Some(2240),
        1 => Some(5912),
        3 => Some(7136),
        5 => Some(8360),
        6 => Some(if flag_word == 0 { 3464 } else { 4688 }),
        7 => Some(1016),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceObEffectStopCommand {
    pub element_kind: u32,
    pub element_flag_word: u32,
    pub element_index: u32,
    pub instance_index: u32,
    pub parent_id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum ForceObEffectStopEnqueue {
    NativeKindSkipped { raw_kind: u32 },
    Enqueued { queue_offset: u32, index: u32 },
}

/// Evaluate177040 plus its allocator. A known-kind exhausted allocation is an
/// error: the native builder unchecked-indexes FFFFFFFF after allocator failure.
pub fn enqueue_force_ob_effect_stop_command(
    pools: &mut BTreeMap<u32, ForceObEffectCommandPool>,
    command: ForceObEffectStopCommand,
) -> Result<ForceObEffectStopEnqueue, String> {
    let Some(queue_offset) = force_ob_effect_stop_queue_offset(command.element_kind, command.element_flag_word) else {
        return Ok(ForceObEffectStopEnqueue::NativeKindSkipped { raw_kind: command.element_kind });
    };
    let pool = pools.get_mut(&queue_offset).ok_or_else(|| format!("Missing caller-supplied OB command pool at manager+{queue_offset}"))?;
    let index = allocate_force_ob_effect_command(pool)?.ok_or("OB stop-command pool is exhausted; native unchecked-index failure is outside the supported domain")?;
    let slot = &mut pool.slots[index as usize];
    for (offset, value) in [
        (20, command.element_index), (24, u32::MAX), (28, command.parent_id),
        (32, command.element_kind), (36, u32::MAX), (40, command.instance_index),
        (44, 0), (48, u32::MAX), (52, 0), (56, 0), (60, 0),
    ] {
        slot[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok(ForceObEffectStopEnqueue::Enqueued { queue_offset, index })
}

/// Original172130. Only the matched instance clears these recovered fields;
/// all bytes outside the native write set remain unchanged.
pub fn synchronize_force_ob_effect_field_state(bytes: &mut [u8], instance_index: u32) -> Result<bool, String> {
    if bytes.len() < 1388 {
        return Err("OB effect field state requires bytes through1387".to_owned());
    }
    let bound = u32::from_le_bytes(bytes[1384..1388].try_into().expect("checked field-state length"));
    if bound != instance_index {
        return Ok(false);
    }
    bytes[1384..1388].copy_from_slice(&u32::MAX.to_le_bytes());
    for index in 0..5 {
        let base = 72 + 72 * index;
        for offset in [base - 24, base + 336] {
            bytes[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        }
        for offset in [base - 8, base, base + 8, base + 352, base + 360, base + 368] {
            bytes[offset..offset + 8].fill(0);
        }
    }
    for offset in (736..768).step_by(4) {
        bytes[offset..offset + 4].copy_from_slice(&1.0_f32.to_bits().to_le_bytes());
    }
    bytes[768..770].fill(0);
    bytes[800..802].fill(0);
    for offset in [784, 788, 792, 796] {
        bytes[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    }
    Ok(true)
}
