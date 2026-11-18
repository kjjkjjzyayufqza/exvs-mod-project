//! Original ARM fade leaf results remain in required private evidence fixtures.
use app_lib::format::force_effect_lifecycle::{
    force_root_stop_dispatch, step_force_root_fade, transition_force_root_stop,
    ForceRootFadeNonfinite, ForceRootFadeSettings, ForceRootFadeState, ForceRootStopDispatch,
    ForceRootStopEffect, ForceRootStopState, ForceRootUnregisterSource,
};
use serde_json::Value;
use std::{fs, path::PathBuf};

fn compare_factor(actual: u32, expected: u32, newly_written: bool, label: &str) {
    if newly_written && f32::from_bits(expected).is_nan() {
        // The source-memory contract does not model FPSCR or certify host NaN
        // sign/payload. Untouched NaNs must still retain their exact raw bits.
        assert!(
            f32::from_bits(actual).is_nan(),
            "{label}: computed NaN class"
        );
    } else {
        assert_eq!(actual, expected, "{label}: exact raw factor bits");
    }
}

#[test]
fn source_root_fade_matches_original_arm_memory_domain() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("profile-fade-arm-oracle.json");
    let oracle: Value =
        serde_json::from_slice(&fs::read(&path).unwrap_or_else(|error| {
            panic!("Required native fade oracle {}: {error}", path.display())
        }))
        .unwrap();
    assert_eq!(
        oracle["imageSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(
        oracle["sourceLeafSha256"],
        "2809c6c61d3dc74c72153aab0450d9081728f9a285ef1a4e41c7f51fbd5a06eb"
    );
    assert_eq!(oracle["nativeEntry"], "0x813363C6");
    assert_eq!(oracle["fpscrBeforeEachCase"], 0);
    assert_eq!(oracle["expectedOutputsFromRust"], false);
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 24);
    let mut nan_cases = 0;
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let settings: ForceRootFadeSettings =
            serde_json::from_value(case["settings"].clone()).unwrap();
        let mut state: ForceRootFadeState =
            serde_json::from_value(case["stateBefore"].clone()).unwrap();
        let expected: ForceRootFadeState =
            serde_json::from_value(case["stateAfter"].clone()).unwrap();
        let complete = case["engineCompleteRaw"].as_u64().unwrap() as u32;
        let result = step_force_root_fade(&settings, &mut state, complete);
        assert_eq!(state.flags, expected.flags, "{name}: flags");
        assert_eq!(state.fade_counter, expected.fade_counter, "{name}: counter");
        assert_eq!(state.remaining, expected.remaining, "{name}: remaining");
        assert_eq!(
            state.watchdog_counter, expected.watchdog_counter,
            "{name}: watchdog"
        );
        assert_eq!(result.engine_complete_low_byte, complete as u8);
        assert_eq!(result.removal_requested, state.removal_requested());
        compare_factor(
            state.alpha_factor_bits,
            expected.alpha_factor_bits,
            result.wrote_alpha,
            name,
        );
        for axis in 0..3 {
            compare_factor(
                state.scale_factor_bits[axis],
                expected.scale_factor_bits[axis],
                result.wrote_scale[axis],
                name,
            );
        }
        if let Some(capture) = case["nativeCapture"].as_object() {
            assert_eq!(
                result.effective_duration_bits,
                Some(capture["effectiveDurationBits"].as_u64().unwrap() as u32)
            );
            let expected_ratio = capture["ratioBits"].as_u64().unwrap() as u32;
            if f32::from_bits(expected_ratio).is_nan() {
                nan_cases += 1;
                assert_eq!(result.nonfinite_ratio, Some(ForceRootFadeNonfinite::Nan));
                assert!(f32::from_bits(result.ratio_bits.unwrap()).is_nan());
            } else {
                assert_eq!(
                    result.ratio_bits,
                    Some(expected_ratio),
                    "{name}: native pre-store ratio"
                );
            }
        } else {
            assert_eq!(result.ratio_bits, None);
            assert_eq!(result.effective_duration_bits, None);
        }
        assert_eq!(case["returnedToSentinel"], true);
    }
    assert!(
        nan_cases > 0,
        "NaN classification boundary must remain exercised"
    );
    eprintln!("24 original ARM root-fade cases match; computed NaN class only, FPSCR/payload not certified");
}

#[test]
fn instance_fade_counts_calls_and_removes_before_zero_factor() {
    let settings = ForceRootFadeSettings {
        disappearance_mode: 0,
        fade_enabled: true,
        fade_duration: 23,
        fade_alpha: true,
        fade_scale: [false, true, false],
    };
    let mut state = ForceRootFadeState::default();
    for invocation in 0..23 {
        let result = step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(state.fade_counter, invocation + 1);
        assert_eq!(result.removal_requested, invocation == 22);
        assert_eq!(state.scale_factor_bits[0], 1.0_f32.to_bits());
        assert_eq!(state.scale_factor_bits[2], 1.0_f32.to_bits());
    }
    assert_eq!(state.alpha_factor_bits, (1.0_f32 / 23.0).to_bits());
    assert_eq!(state.scale_factor_bits[1], state.alpha_factor_bits);
    // The caller, rather than this leaf, owns removal and whether another call
    // occurs. The leaf itself does not treat a previous removal bit as a guard.
    step_force_root_fade(&settings, &mut state, 0);
    assert_eq!(state.alpha_factor_bits, 0.0_f32.to_bits());
}

#[test]
fn source_stop_transition_matches_original_arm_state_and_call_order() {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("profile-stop-transition-arm-oracle.json");
    let oracle: Value =
        serde_json::from_slice(&fs::read(&path).unwrap_or_else(|error| {
            panic!("Required native stop oracle {}: {error}", path.display())
        }))
        .unwrap();
    assert_eq!(
        oracle["imageSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(
        oracle["sourceMethodSha256"],
        "357c3f682415bacd0774e279cf9cfcbc636956e2ebb6f07decdd821499823f87"
    );
    assert_eq!(oracle["nativeEntry"].as_u64(), Some(0x8133_6338));
    assert_eq!(oracle["expectedOutputsFromRust"], false);
    assert_eq!(oracle["expectedOutputsFromPythonReference"], false);
    assert_eq!(oracle["originalHelperEntry"].as_u64(), Some(0x8133_AEAE));
    assert_eq!(
        oracle["interceptedExternalEntry"].as_u64(),
        Some(0x8132_940C)
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 72);
    let addresses = &oracle["addresses"];
    let root_address = addresses["rootObjectAddress"].as_u64().unwrap() as u32;
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let before: ForceRootStopState =
            serde_json::from_value(case["stateBefore"].clone()).unwrap();
        let expected: ForceRootStopState =
            serde_json::from_value(case["stateAfter"].clone()).unwrap();
        let mut state = before.clone();
        let reason = case["reason"].as_u64().unwrap() as u32;
        let remaining = case["remainingArgument"].as_u64().unwrap() as u32;
        let disappearance_mode = case["disappearanceMode"].as_i64().unwrap() as i32;
        let transition =
            transition_force_root_stop(&mut state, reason, remaining, disappearance_mode);
        assert_eq!(case["returnedToSentinel"], true);
        assert_eq!(state, expected, "{name}: exact raw state");
        assert_eq!(transition.previous_stop_state, before.stop_state);
        assert_eq!(transition.requested_reason, reason);
        assert_eq!(
            transition.dispatch,
            force_root_stop_dispatch(state.stop_state)
        );
        let native_calls = case["nativeCalls"].as_array().unwrap();
        assert_eq!(
            transition.effects.len(),
            native_calls.len(),
            "{name}: calls"
        );
        for (effect, native) in transition.effects.iter().zip(native_calls) {
            let root_at_call: ForceRootStopState =
                serde_json::from_value(native["rootAtCall"].clone()).unwrap();
            match effect {
                ForceRootStopEffect::StopEmission {
                    root_at_call: observed,
                } => {
                    assert_eq!(native["kind"], "stopEmission", "{name}: call order");
                    assert_eq!(*observed, root_at_call, "{name}: helper entry snapshot");
                    assert_eq!(
                        native["argumentAddress"].as_u64().unwrap() as u32,
                        root_address + 16
                    );
                }
                ForceRootStopEffect::Unregister {
                    source,
                    root_at_call: observed,
                } => {
                    assert_eq!(native["kind"], "unregister", "{name}: call order");
                    assert_eq!(*observed, root_at_call, "{name}: unregister snapshot");
                    assert_eq!(
                        native["rootArgument"].as_u64().unwrap() as u32,
                        root_address
                    );
                    let context = match source {
                        ForceRootUnregisterSource::GlobalRegistry => {
                            assert_eq!(root_at_call.registration_handle, u32::MAX);
                            addresses["globalRegistryContext"].as_u64().unwrap() as u32
                        }
                        ForceRootUnregisterSource::RegistrationObject { handle } => {
                            assert_eq!(*handle, root_at_call.registration_handle);
                            assert_eq!(
                                *handle,
                                addresses["registrationObjectAddress"].as_u64().unwrap() as u32
                            );
                            addresses["registrationObjectContext"].as_u64().unwrap() as u32
                        }
                    };
                    assert_eq!(native["contextArgument"].as_u64().unwrap() as u32, context);
                }
            }
        }
    }
    eprintln!("72 original ARM stop transitions match raw state and external call-entry order");
}

#[test]
fn source_stop_dispatch_keeps_reason_two_out_of_authored_fade() {
    use ForceRootStopDispatch::{
        CompletionOnly, FadeThenCompletion, NormalCompletionOrRestart, RequestRemovalThenCompletion,
    };
    let native_table = [
        (0, NormalCompletionOrRestart),
        (1, FadeThenCompletion),
        (2, CompletionOnly),
        (3, FadeThenCompletion),
        (4, RequestRemovalThenCompletion),
        (5, CompletionOnly),
        (u32::MAX, CompletionOnly),
    ];
    for (state, dispatch) in native_table {
        assert_eq!(force_root_stop_dispatch(state), dispatch);
    }
}
