use app_lib::format::force_effect_update::{
    advance_force_kind6_age, apply_force_kind6_age_step, evaluate_force_kind6_completion,
    parse_force_kind6_age_state, ForceKind6AgeState, ForceKind6CompletionReason,
};
use serde_json::Value;
use std::{fs, path::PathBuf};

const ELF_SHA256: &str = "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337";
const PACK_SHA256: &str = "6dd8d14f3458a62317d45bf653d0fe21a5d2434fd031ccca2d1ab127d3e2b450";

fn integer(row: &Value, name: &str) -> i32 {
    row[name]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .expect("Required signed oracle integer")
}

fn real(row: &Value, name: &str) -> f32 {
    row[name].as_f64().expect("Required oracle float") as f32
}

#[test]
fn kind6_age_and_dispatch_match_original_arm() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("clock-kind6-update-order.json");
    let bytes = fs::read(&path)
        .unwrap_or_else(|e| panic!("Required native update oracle {}: {e}", path.display()));
    let oracle: Value = serde_json::from_slice(&bytes).expect("Native update oracle JSON");
    assert_eq!(oracle["elf_sha256"].as_str(), Some(ELF_SHA256));
    assert_eq!(oracle["pack_sha256"].as_str(), Some(PACK_SHA256));
    assert_eq!(oracle["native_entry"].as_str(), Some("0x81401810"));
    assert_eq!(oracle["stop_before_helper"].as_str(), Some("0x8140177C"));
    let cases = oracle["cases"].as_array().expect("Required native cases");
    assert_eq!(
        cases.len(),
        24,
        "Missing/partial native evidence cannot pass"
    );
    let mut active = 0;
    let mut rings = [0; 2];
    for row in cases {
        rings[usize::from(row["first_ring_loop"].as_bool().expect("Ring selection"))] += 1;
        let before = ForceKind6AgeState {
            lifetime_ticks: integer(row, "lifetime"),
            age_ticks: integer(row, "old_age"),
            previous_age_ticks: integer(row, "initial_previous_age"),
            runtime_flag24: integer(row, "runtime_flag24") != 0,
            runtime_flag25: integer(row, "runtime_flag25") != 0,
        };
        let step = advance_force_kind6_age(before, real(row, "full_delta")).unwrap();
        assert_eq!(step.after.age_ticks, integer(row, "final_age"));
        assert_eq!(
            step.after.previous_age_ticks,
            integer(row, "final_previous_age")
        );
        assert_eq!(step.callback_active, integer(row, "active_count") == 1);
        assert_eq!(step.restore_delta, real(row, "restored_delta"));
        let callbacks = row["callbacks"]
            .as_array()
            .expect("Native callback capture");
        assert_eq!(callbacks.len(), usize::from(step.callback_active));
        if let Some(native) = callbacks.first() {
            active += 1;
            assert_eq!(step.after.age_ticks, integer(native, "age"));
            assert_eq!(
                step.after.previous_age_ticks,
                integer(native, "previous_age")
            );
            let expected = real(native, "callback_delta");
            let actual = step.callback_delta.expect("Active callback delta");
            assert!((actual - expected).abs() <= 2e-6 * expected.abs().max(actual.abs()).max(1.0));
        } else {
            assert_eq!(step.callback_delta, None);
        }
        let mut runtime = [0xA5; 40];
        runtime[12..16].copy_from_slice(&before.lifetime_ticks.to_le_bytes());
        runtime[16..20].copy_from_slice(&before.age_ticks.to_le_bytes());
        runtime[20..24].copy_from_slice(&before.previous_age_ticks.to_le_bytes());
        runtime[24] = if before.runtime_flag24 { 0xFF } else { 0 };
        runtime[25] = if before.runtime_flag25 { 0xFF } else { 0 };
        let original = runtime;
        apply_force_kind6_age_step(&mut runtime, &step).unwrap();
        assert_eq!(parse_force_kind6_age_state(&runtime).unwrap(), step.after);
        assert_eq!(&runtime[..16], &original[..16]);
        assert_eq!(
            &runtime[24..],
            &original[24..],
            "Only age/previous-age fields are owned"
        );
    }
    assert_eq!(active, 14);
    assert_eq!(rings, [13, 11]);
    eprintln!(
        "Force kind-6 update ARM differential: 24 cases, both ring loops, 14 active callbacks"
    );
}

#[test]
fn kind6_update_rejects_invalid_or_stale_state_atomically() {
    let state = ForceKind6AgeState {
        lifetime_ticks: 40000,
        age_ticks: -5000,
        previous_age_ticks: -777,
        runtime_flag24: false,
        runtime_flag25: false,
    };
    for delta in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MAX] {
        assert!(advance_force_kind6_age(state, delta).is_err());
    }
    assert!(advance_force_kind6_age(
        ForceKind6AgeState {
            lifetime_ticks: 0,
            ..state
        },
        2.0
    )
    .is_err());
    assert!(advance_force_kind6_age(
        ForceKind6AgeState {
            lifetime_ticks: i32::MAX,
            age_ticks: i32::MAX,
            ..state
        },
        2.0
    )
    .is_err());
    assert!(parse_force_kind6_age_state(&[0; 25]).is_err());
    let mut runtime = [0xA5; 40];
    runtime[12..16].copy_from_slice(&state.lifetime_ticks.to_le_bytes());
    runtime[16..20].copy_from_slice(&state.age_ticks.to_le_bytes());
    runtime[20..24].copy_from_slice(&state.previous_age_ticks.to_le_bytes());
    runtime[24..26].fill(0);
    let original = runtime;
    let mut step = advance_force_kind6_age(state, 2.0).unwrap();
    step.callback_active = false;
    assert!(apply_force_kind6_age_step(&mut runtime, &step).is_err());
    assert_eq!(runtime, original);
    let step = advance_force_kind6_age(
        ForceKind6AgeState {
            age_ticks: 0,
            ..state
        },
        2.0,
    )
    .unwrap();
    assert!(apply_force_kind6_age_step(&mut runtime, &step).is_err());
    assert_eq!(runtime, original);
}

fn completion_hex(row: &Value, field: &str) -> Vec<u8> {
    let encoded = row[field].as_str().expect("Required native buffer hex");
    assert!(
        encoded.is_ascii() && encoded.len() % 2 == 0,
        "Invalid {field} hex"
    );
    encoded
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).expect("Native hex byte")
        })
        .collect()
}

#[test]
fn kind6_read_only_completion_matches_all_original_arm_cases() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("force-kind6-completion-oracle.json");
    let bytes = fs::read(&path)
        .unwrap_or_else(|e| panic!("Required native completion oracle {}: {e}", path.display()));
    let oracle: Value = serde_json::from_slice(&bytes).expect("Native completion oracle JSON");
    assert_eq!(oracle["schema"], "force-kind6-completion-native-v1");
    assert_eq!(oracle["elfSha256"].as_str(), Some(ELF_SHA256));
    assert_eq!(oracle["nativeEntry"], "0x8140177C");
    assert_eq!(
        oracle["nativeLeafSha256"],
        "683d31d97b5c0129ac312cd6e4ee37f2e5328d8173422b1cb11c7ee389432533"
    );
    assert_eq!(oracle["expectedOutputsFromRust"], false);
    assert_eq!(oracle["loopInstrumentation"]["visitPc"], "0x814017AA");
    assert_eq!(oracle["loopInstrumentation"]["backedgePc"], "0x814017BE");
    assert_eq!(
        oracle["loopInstrumentation"]["hoistedDescriptorLoadPc"],
        "0x814017A6"
    );
    assert_eq!(oracle["caseCount"], 24);
    let cases = oracle["cases"].as_array().expect("Native completion cases");
    assert_eq!(
        cases.len(),
        24,
        "Missing/partial native completion evidence cannot pass"
    );
    for row in cases {
        let runtime = completion_hex(row, "runtimeHex");
        let source = completion_hex(row, "sourceNodeHex");
        let states = completion_hex(row, "scheduleStatesHex");
        let result = evaluate_force_kind6_completion(&runtime, Some(&source), &states)
            .unwrap_or_else(|e| panic!("Native completion {}: {e}", row["name"]));
        assert_eq!(
            result.complete,
            row["complete"].as_bool().expect("Native bool"),
            "{}",
            row["name"]
        );
        assert_eq!(
            u64::from(result.schedule_states_inspected),
            row["scheduleStatesInspected"]
                .as_u64()
                .expect("Native inspected count"),
            "{}",
            row["name"]
        );
        assert_eq!(
            row["dataWrites"], 0,
            "Native predicate must remain read-only"
        );
        assert_eq!(
            row["dataBeforeSha256"], row["dataAfterSha256"],
            "{}",
            row["name"]
        );
    }
    eprintln!("Force kind-6 read-only completion: 24 native cases, complete and inspected counts, zero native writes");
}

#[test]
fn kind6_completion_preserves_short_circuits_and_rejects_unresolved_spans() {
    assert!(evaluate_force_kind6_completion(&[0; 15], None, &[]).is_err());
    let null = evaluate_force_kind6_completion(&[0; 16], None, &[]).unwrap();
    assert!(null.complete);
    assert!(matches!(
        null.reason,
        ForceKind6CompletionReason::NoSourceNode
    ));
    assert_eq!(null.schedule_states_inspected, 0);
    assert_eq!(null.live_particles, None);
    let mut runtime = [0u8; 85];
    runtime[12..16].copy_from_slice(&0x1000u32.to_le_bytes());
    assert!(evaluate_force_kind6_completion(&runtime[..63], None, &[]).is_err());
    let empty = evaluate_force_kind6_completion(&runtime[..64], None, &[]).unwrap();
    assert!(!empty.complete);
    assert!(matches!(
        empty.reason,
        ForceKind6CompletionReason::NoScheduleStates
    ));
    runtime[84] = 0xff;
    assert!(
        !evaluate_force_kind6_completion(&runtime, None, &[])
            .unwrap()
            .complete,
        "Zero count precedes override"
    );
    runtime[62..64].copy_from_slice(&1u16.to_le_bytes());
    assert!(evaluate_force_kind6_completion(&runtime[..84], None, &[]).is_err());
    let forced = evaluate_force_kind6_completion(&runtime, None, &[]).unwrap();
    assert!(forced.complete);
    assert!(matches!(
        forced.reason,
        ForceKind6CompletionReason::ForcedComplete
    ));
    assert_eq!(forced.schedule_states_inspected, 0);
    assert_eq!(forced.live_particles, None);
    runtime[84] = 0;
    assert!(evaluate_force_kind6_completion(&runtime, None, &[]).is_err());
    let mut source = [0u8; 1468];
    let mut states = [0u8; 88];
    assert!(
        evaluate_force_kind6_completion(&runtime, Some(&source), &states).is_err(),
        "Null state-array pointer"
    );
    runtime[48..52].copy_from_slice(&(u32::MAX - 16).to_le_bytes());
    assert!(
        evaluate_force_kind6_completion(&runtime, Some(&source), &states).is_err(),
        "ARM32 state-array extent wraps"
    );
    runtime[48..52].copy_from_slice(&0x2000u32.to_le_bytes());
    assert!(evaluate_force_kind6_completion(&runtime, Some(&source), &states[..43]).is_err());
    assert!(evaluate_force_kind6_completion(&runtime, Some(&source[..1459]), &states).is_err());
    // The periodic done byte avoids a missing later descriptor word.
    source[1456..1460].copy_from_slice(&1u32.to_le_bytes());
    states[16] = 1;
    let done = evaluate_force_kind6_completion(&runtime, Some(&source[..1464]), &states).unwrap();
    assert!(done.complete);
    assert_eq!(done.schedule_states_inspected, 1);
    states[16] = 0;
    assert!(evaluate_force_kind6_completion(&runtime, Some(&source[..1464]), &states).is_err());
    // The first blocking event prevents both later-state and live-count reads.
    source[1456..1460].fill(0);
    runtime[62..64].copy_from_slice(&2u16.to_le_bytes());
    states[20..22].copy_from_slice(&9u16.to_le_bytes());
    states[44..].fill(0xff);
    let pending = evaluate_force_kind6_completion(&runtime, Some(&source), &states).unwrap();
    assert!(!pending.complete);
    assert!(matches!(
        pending.reason,
        ForceKind6CompletionReason::PendingSchedule
    ));
    assert_eq!(pending.schedule_states_inspected, 1);
    assert_eq!(pending.blocking_schedule, Some(0));
    assert_eq!(pending.live_particles, None);
    states[16..18].copy_from_slice(&9u16.to_le_bytes());
    runtime[68..70].copy_from_slice(&1u16.to_le_bytes());
    let live = evaluate_force_kind6_completion(&runtime, Some(&source), &states).unwrap();
    assert!(!live.complete);
    assert!(matches!(
        live.reason,
        ForceKind6CompletionReason::LiveParticles
    ));
    assert_eq!(live.schedule_states_inspected, 2);
    assert_eq!(live.live_particles, Some(1));
}
