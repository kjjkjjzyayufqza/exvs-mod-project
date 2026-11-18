// EXVS Mod Project by kjjkjjzyayufqza. Keep repository attribution and the
// AGENTS.md / ACCEPTABLE_USE.md contract with this in-repository implementation.

//! JSON-driven ordinary MSC helpers for a paired-projectile action.
//! No callback interpreter, ARM runtime, action registration or filesystem writes.
//! Source-clock ownership, effect retirement and full phase integration remain
//! explicit requirements; successful emission does not accept those bindings.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt::Write};

const SCHEMA: &str = "force-direct-paired-action-v1";
const MAX_JSON_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceAction {
    pub module_sha256: String,
    pub installer: u32,
    pub phase_callbacks: [u32; 4],
    pub continuation: u32,
    /// Source centi-clock thresholds, not target engine ticks or wall time.
    pub ordered_shot_thresholds100: Vec<i32>,
    pub hide_threshold100: i32,
    pub source_owner_lane: u32,
    pub effect_stops: Vec<EffectStop>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EffectStop {
    pub group: u32,
    pub slot: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImmediatePartScale {
    pub joint: u32,
    /// Signed integer percentages consumed by OB sys_47 case0x12, not float bits.
    pub percent: [i32; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnedPart {
    pub model: u32,
    pub parent: u32,
    pub joint: u32,
    pub initial_pose: u32,
    pub entry_scale: ImmediatePartScale,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetAction {
    pub unit_id: u32,
    pub namespace: String,
    pub action_hash: u32,
    pub handler: String,
    pub motion: u32,
    pub arms_id: u32,
    pub paid_slot: u32,
    pub continuation_slot: u32,
    pub ordered_request_keys: [u32; 2],
    pub parts: [OwnedPart; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativeActionProfile {
    pub schema: String,
    pub source_action: SourceAction,
    pub target: TargetAction,
    pub unresolved_contracts: Vec<String>,
    pub registered: bool,
    pub clock_adapter_resolved: bool,
    pub source_parity_accepted: bool,
    pub runtime_accepted: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectActionArtifact {
    pub source: String,
    pub exported_symbols: Vec<String>,
    pub native_syscalls: [String; 3],
    pub event_bits: [(&'static str, u32); 4],
    pub required_event_order: [&'static str; 4],
    pub required_entry_order: [&'static str; 5],
    pub effect_retirement_stages: [&'static str; 2],
    pub effect_stops: Vec<EffectStop>,
    pub unresolved_contracts: Vec<String>,
    pub registered: bool,
    pub clock_adapter_resolved: bool,
    pub source_parity_accepted: bool,
    pub runtime_accepted: bool,
}

fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 64
        && bytes.next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn validate_native_action_profile(profile: &NativeActionProfile) -> Result<(), String> {
    let source = &profile.source_action;
    let target = &profile.target;
    if profile.schema != SCHEMA || !identifier(&target.namespace) || !identifier(&target.handler) {
        return Err("Unsupported action schema or invalid MSC identifier".into());
    }
    if source.module_sha256.len() != 64
        || !source.module_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("Source action requires an exact image SHA-256".into());
    }
    let thresholds = &source.ordered_shot_thresholds100;
    if thresholds.is_empty() || thresholds.len() > 8
        || thresholds.iter().any(|value| *value < 0)
        || thresholds.windows(2).any(|pair| pair[0] >= pair[1])
        || source.hide_threshold100 < 0
    {
        return Err("Paired action requires bounded, nonnegative, strictly ordered thresholds".into());
    }
    if source.installer == 0 || source.continuation == 0
        || source.phase_callbacks[0] == 0 || source.phase_callbacks[1] == 0
        || source.phase_callbacks[3] == 0
    {
        return Err("Source phase identities are incomplete".into());
    }
    // These are existing OB controller roles, not a source owner-lane mapping.
    if target.paid_slot > 4 || target.continuation_slot != 5 {
        return Err("Paired player action requires an owned slot0..4 and native continuation slot5".into());
    }
    if [target.unit_id, target.action_hash, target.motion, target.arms_id]
        .into_iter().chain(target.ordered_request_keys).any(|key| key == 0)
        || target.ordered_request_keys[0] == target.ordered_request_keys[1]
    {
        return Err("Target identities must be explicit and the ordered pair must be distinct".into());
    }
    if target.parts[0].model == target.parts[1].model
        || target.parts.iter().any(|part| part.model == 0 || part.parent == 0
            || part.initial_pose == 0 || part.model == part.parent
            || part.entry_scale.percent.iter().any(|percent| *percent <= 0))
    {
        return Err("Owned parts need distinct models, explicit parent/pose identities and positive scale percentages".into());
    }
    let mut stops = BTreeSet::new();
    if source.effect_stops.is_empty() || source.effect_stops.len() > 8
        || source.effect_stops.iter().any(|stop| stop.group >= 9 || stop.slot >= 16
            || !stops.insert((stop.group, stop.slot)))
    {
        return Err("Effect-retirement requirements need unique source groups0..8 and slots0..15".into());
    }
    if profile.unresolved_contracts.is_empty() || profile.unresolved_contracts.len() > 32
        || profile.unresolved_contracts.iter().any(|s| s.is_empty() || s.len() > 256)
    {
        return Err("This fragment requires an explicit bounded unresolved-contract ledger".into());
    }
    if profile.registered || profile.clock_adapter_resolved
        || profile.source_parity_accepted || profile.runtime_accepted
    {
        return Err("Direct event fragments cannot claim action activation or completed integration".into());
    }
    Ok(())
}

pub fn parse_native_action_profile(text: &str) -> Result<NativeActionProfile, String> {
    if text.len() > MAX_JSON_BYTES { return Err("Native action JSON exceeds64KiB".into()); }
    let profile: NativeActionProfile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    validate_native_action_profile(&profile)?;
    Ok(profile)
}

/// Generate directly compiled helpers. No generic instruction dispatcher is
/// emitted. The caller must supply source-clock samples already converted by
/// the native float32-times-100, truncate-to-i32 rule, after source query
/// admission. The helper does not perform model/visibility or ring selection.
/// The caller also supplies completion; no
/// target tick accumulator, guessed duration or silent effect-stop stub exists.
pub fn emit_event_msc(profile: &NativeActionProfile) -> Result<DirectActionArtifact, String> {
    validate_native_action_profile(profile)?;
    let p = &profile.target;
    let n = &p.namespace;
    let mut output = String::new();
    writeln!(output, "// AI decision: emit private direct MSC helpers without action or phase registration.").unwrap();
    writeln!(output, "// Origin: source image {}; explicit caller-clock and integration boundaries.", profile.source_action.module_sha256).unwrap();
    writeln!(output, "// Source clocks/completion and all unresolved adapters remain caller-owned.").unwrap();
    writeln!(output, "int {n}_paid;\nint {n}_owned_left;\nint {n}_owned_right;\n").unwrap();
    writeln!(output, "int {n}_crossed(int previous100, int current100, int threshold100) {{").unwrap();
    writeln!(output, "    if (threshold100 < 0) {{ return 0; }}").unwrap();
    writeln!(output, "    return threshold100 - 1 > previous100 && threshold100 - 1 <= current100;\n}}\n").unwrap();
    writeln!(output, "int {n}_event_flags(int shot_predicate, int hide_predicate, int source_complete) {{").unwrap();
    writeln!(output, "    int result = 0;\n    if (shot_predicate) {{ result = result | 1; }}").unwrap();
    writeln!(output, "    if (hide_predicate) {{ result = result | 6; }}").unwrap();
    writeln!(output, "    if (source_complete) {{ result = result | 8; }}\n    return result;\n}}\n").unwrap();
    writeln!(output, "int {n}_sample(int previous100, int current100, int source_complete) {{").unwrap();
    let disjunction = profile.source_action.ordered_shot_thresholds100.iter()
        .map(|t| format!("{n}_crossed(previous100, current100, {t})"))
        .collect::<Vec<_>>().join(" || ");
    writeln!(output, "    int shot = {disjunction};").unwrap();
    writeln!(output, "    int hide = {n}_crossed(previous100, current100, {});", profile.source_action.hide_threshold100).unwrap();
    writeln!(output, "    return {n}_event_flags(shot, hide, source_complete);\n}}\n").unwrap();
    writeln!(output, "void {n}_cleanup_parts() {{").unwrap();
    for (side, part) in ["left", "right"].into_iter().zip(&p.parts) {
        writeln!(output, "    if ({n}_owned_{side}) {{\n        {n}_owned_{side} = 0;\n        sys_4B(3, 0x{:08X});\n    }}", part.model).unwrap();
    }
    writeln!(output, "}}\n").unwrap();
    writeln!(output, "void {n}_reset() {{\n    {n}_cleanup_parts();\n    {n}_paid = 0;\n}}\n").unwrap();
    writeln!(output, "int {n}_attach_parts(int bindings_ready) {{\n    if (bindings_ready == 0) {{ return 0; }}\n    {n}_reset();").unwrap();
    for (side, part) in ["left", "right"].into_iter().zip(&p.parts) {
        writeln!(output, "    {n}_owned_{side} = 1;\n    sys_4B(2, 0x{:08X}, {}, 0x{:08X}, 0x{:08X});",
            part.model, part.joint, part.initial_pose, part.parent).unwrap();
    }
    // The source entry attaches both parts before its two local-root modifiers.
    // This emits the proved native writer only. Pose composition, modifier
    // lifetime and reset acceptance remain explicit integration requirements.
    for part in &p.parts {
        let scale = &part.entry_scale;
        writeln!(output, "    sys_47(0x12, 0x{:08X}, {}, {}, {}, {}, 0);",
            part.model, scale.joint, scale.percent[0], scale.percent[1], scale.percent[2]).unwrap();
    }
    writeln!(output, "    return 1;\n}}\n").unwrap();
    writeln!(output, "int {n}_emit_pair(int bindings_ready, int ammo_ready) {{\n    if (bindings_ready == 0) {{ return 0; }}").unwrap();
    writeln!(output, "    if ({n}_paid == 0) {{\n        if (ammo_ready == 0) {{ return 0; }}\n        {n}_paid = 1;").unwrap();
    writeln!(output, "        sys_4F(0, {}, 0x{:08X});\n    }} else {{\n        sys_4F(0, {}, 0x{:08X});\n    }}",
        p.paid_slot, p.ordered_request_keys[0], p.continuation_slot, p.ordered_request_keys[0]).unwrap();
    writeln!(output, "    sys_4F(0, {}, 0x{:08X});\n    return 1;\n}}\n", p.continuation_slot, p.ordered_request_keys[1]).unwrap();
    writeln!(output, "// End, origin is the source-image contract and the existing OB native syscalls.").unwrap();
    if output.len() > MAX_JSON_BYTES { return Err("Generated MSC fragment exceeds64KiB".into()); }
    let symbols = ["crossed", "event_flags", "sample", "cleanup_parts", "reset", "attach_parts", "emit_pair"]
        .into_iter().map(|role| format!("{n}_{role}")).collect();
    Ok(DirectActionArtifact {
        source: output, exported_symbols: symbols,
        native_syscalls: ["sys_4B".into(), "sys_4F".into(), "sys_47".into()],
        event_bits: [("orderedPair", 1), ("hideOwnedParts", 2), ("retireSourceEffectSlots", 4), ("sourceCompletion", 8)],
        required_event_order: ["orderedPair", "hideOwnedParts", "retireSourceEffectSlots", "sourceCompletion"],
        required_entry_order: ["attachOwnedParts", "applySourceScale", "retireSourceEffectSlots", "startMotion", "applySourceMixing"],
        effect_retirement_stages: ["entryBeforeMotion", "hideAfterOwnedParts"],
        effect_stops: profile.source_action.effect_stops.clone(),
        unresolved_contracts: profile.unresolved_contracts.clone(),
        registered: false, clock_adapter_resolved: false,
        source_parity_accepted: false, runtime_accepted: false,
    })
}
