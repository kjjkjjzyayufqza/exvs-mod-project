//! Original-instruction angular state/RNG/FPSCR comparisons; assets stay local.

use app_lib::format::force_effect_motion::{
    advance_force_angular, initialize_force_angular, select_force_angular, ForceAngularDefinition,
    ForceAngularFpState, ForceAngularProperty, ForceAngularSelection, ForceAngularState,
};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn fixture(name: &str) -> Option<Value> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join(name);
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required original angular fixture is absent: {}",
            path.display()
        );
        eprintln!("Original angular fixture is absent; native comparison skipped");
        return None;
    }
    Some(serde_json::from_slice(&fs::read(path).unwrap()).unwrap())
}

fn word(value: &Value) -> u32 {
    u32::try_from(value.as_u64().unwrap()).unwrap()
}

fn selection(name: &Value) -> ForceAngularSelection {
    serde_json::from_value(name.clone()).unwrap()
}

fn state(value: &Value) -> ForceAngularState {
    serde_json::from_value(value.clone()).unwrap()
}

fn property(base: [f32; 3], amplitude: [f32; 3]) -> ForceAngularProperty {
    ForceAngularProperty {
        base_bits: base.map(f32::to_bits),
        random_amplitude_bits: amplitude.map(f32::to_bits),
    }
}

fn definition() -> ForceAngularDefinition {
    ForceAngularDefinition {
        mode: 1,
        angle_degrees: property([1.0, 2.0, 3.0], [0.0; 3]),
        velocity_degrees: property([1.0, -2.0, 3.0], [0.0; 3]),
        acceleration_degrees: property([0.0; 3], [0.0; 3]),
    }
}

fn sentinel() -> ForceAngularState {
    ForceAngularState {
        angle_bits: [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()],
        velocity_bits: [4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()],
        acceleration_bits: [0; 3],
        homogeneous_bits: [0x7FA01234, 0x80000000, 0x7FC05678],
    }
}

#[test]
fn selected_initializers_and_continuous_updates_match_original_arm() {
    let Some(oracle) = fixture("motion-arm-oracle.json") else {
        return;
    };
    assert_eq!(oracle["schema"], "force-motion-original-arm-v1");
    assert_eq!(oracle["status"], "PASS");
    assert_eq!(
        oracle["imageSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(oracle["numericExpectationsFromPythonOrRust"], false);
    let rows = oracle["callbacks"].as_array().unwrap();
    assert!(
        rows.len() >= 50,
        "Native initialization corpus is unexpectedly empty"
    );
    for row in rows {
        let name = row["name"].as_str().unwrap();
        let definition: ForceAngularDefinition =
            serde_json::from_value(row["definition"].clone()).unwrap();
        let expected_selection = selection(&row["selection"]);
        let mut selected_fp = ForceAngularFpState {
            fpscr: word(&row["fpscrBefore"]),
        };
        assert_eq!(
            select_force_angular(&definition, &mut selected_fp).unwrap(),
            expected_selection,
            "{name} selector"
        );
        assert_eq!(
            selected_fp.fpscr,
            word(&row["fpscrAfterSelect"]),
            "{name} selector FPSCR"
        );
        let mut actual = state(&row["stateBefore"]);
        let mut rng: [u32; 4] = serde_json::from_value(row["rngBefore"].clone()).unwrap();
        let mut fp = ForceAngularFpState {
            fpscr: word(&row["fpscrBefore"]),
        };
        let initialized = initialize_force_angular(&definition, &mut actual, &mut rng, &mut fp)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(initialized.selection, expected_selection, "{name}");
        assert_eq!(
            u32::from(initialized.rng_draws),
            word(&row["draws"]),
            "{name}"
        );
        assert_eq!(
            actual,
            state(&row["stateAfter"]),
            "{name} initialized particle"
        );
        let expected_rng: [u32; 4] = serde_json::from_value(row["rngAfter"].clone()).unwrap();
        assert_eq!(rng, expected_rng, "{name} engine RNG");
        assert_eq!(
            fp.fpscr,
            word(&row["fpscrAfterInitialize"]),
            "{name} initializer FPSCR"
        );
        assert_eq!(
            fp.fpscr,
            word(&row["fpscrAfterUpdateSelect"]),
            "{name} retained callback selection"
        );
        for (index, update) in row["updates"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                actual,
                state(&update["stateBefore"]),
                "{name} tick{index} before"
            );
            assert_eq!(
                fp.fpscr,
                word(&update["fpscrBefore"]),
                "{name} tick{index} FPSCR before"
            );
            advance_force_angular(
                expected_selection,
                &mut actual,
                word(&update["deltaBits"]),
                &mut fp,
            )
            .unwrap_or_else(|error| panic!("{name} tick{index}: {error}"));
            assert_eq!(
                actual,
                state(&update["stateAfter"]),
                "{name} tick{index} particle"
            );
            assert_eq!(
                fp.fpscr,
                word(&update["fpscrAfter"]),
                "{name} tick{index} FPSCR"
            );
            assert_eq!(
                rng, expected_rng,
                "{name} update cannot advance the engine RNG"
            );
        }
    }
}

#[test]
fn every_motion_lane_observes_the_original_selector_threshold() {
    let Some(oracle) = fixture("angular-arm-oracle.json") else {
        return;
    };
    let rows = oracle["epsilon_selector_cases"].as_array().unwrap();
    assert_eq!(rows.len(), 36);
    for row in rows {
        let mut definition = definition();
        definition.velocity_degrees = property([0.0; 3], [0.0; 3]);
        definition.acceleration_degrees = property([0.0; 3], [0.0; 3]);
        let offset = word(&row["field_offset"]);
        let (value, base) = if offset < 240 {
            (&mut definition.velocity_degrees, 208)
        } else {
            (&mut definition.acceleration_degrees, 240)
        };
        let relative = offset - base;
        if relative < 12 {
            value.base_bits[(relative / 4) as usize] = word(&row["field_bits"]);
        } else {
            value.random_amplitude_bits[((relative - 16) / 4) as usize] = word(&row["field_bits"]);
        }
        let expected = match word(&row["start"]["return_word"]) {
            0x81425615 => ForceAngularSelection::Static,
            0x81425719 => ForceAngularSelection::Kinematic,
            _ => panic!("Unrecognized native initializer selection"),
        };
        let mut fp = ForceAngularFpState::default();
        assert_eq!(
            select_force_angular(&definition, &mut fp).unwrap(),
            expected
        );
        assert_eq!(fp.fpscr, word(&row["start"]["fpscr_after"]));
    }
}

#[test]
fn ties_signed_zero_and_cancellation_match_original_update_and_fpscr() {
    let Some(oracle) = fixture("motion-arm-oracle.json") else {
        return;
    };
    let rows = oracle["updateOnly"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        let mut actual = state(&row["stateBefore"]);
        let mut fp = ForceAngularFpState {
            fpscr: word(&row["fpscrBefore"]),
        };
        advance_force_angular(
            ForceAngularSelection::Kinematic,
            &mut actual,
            word(&row["deltaBits"]),
            &mut fp,
        )
        .unwrap();
        assert_eq!(actual, state(&row["stateAfter"]), "{}", row["name"]);
        assert_eq!(fp.fpscr, word(&row["fpscrAfter"]), "{}", row["name"]);
    }
}

#[test]
fn rejected_domains_preserve_particle_rng_and_context_before_commit() {
    let before = sentinel();
    let seed = [1, 2, 3, 4];
    let mut invalid_definitions = Vec::new();
    for mode in [2, 3, 4, u32::MAX] {
        let mut value = definition();
        value.mode = mode;
        invalid_definitions.push(value);
    }
    for bits in [0x7FC01234, 0x7F800000, 1, 0x00800000] {
        let mut value = definition();
        value.angle_degrees.base_bits[2] = bits;
        invalid_definitions.push(value);
    }
    let mut overflow = definition();
    overflow.angle_degrees.random_amplitude_bits[2] = 0x7F7FFFFF;
    invalid_definitions.push(overflow);
    for value in invalid_definitions {
        let mut actual = before;
        let mut rng = seed;
        let mut fp = ForceAngularFpState { fpscr: 0xA8000080 };
        let before_fp = fp;
        assert!(initialize_force_angular(&value, &mut actual, &mut rng, &mut fp).is_err());
        assert_eq!((actual, rng, fp), (before, seed, before_fp));
    }
    for fpscr in [1 << 22, 1 << 24, 1 << 25, 1 << 8, 1 << 16] {
        let mut actual = before;
        let mut rng = seed;
        let mut fp = ForceAngularFpState { fpscr };
        assert!(initialize_force_angular(&definition(), &mut actual, &mut rng, &mut fp).is_err());
        assert_eq!((actual, rng, fp.fpscr), (before, seed, fpscr));
        assert!(select_force_angular(&definition(), &mut fp).is_err());
        assert_eq!(fp.fpscr, fpscr);
    }
    for delta in [0x7FC01234, 0x7F800000, 1] {
        let mut actual = before;
        let mut fp = ForceAngularFpState::default();
        assert!(advance_force_angular(
            ForceAngularSelection::Kinematic,
            &mut actual,
            delta,
            &mut fp
        )
        .is_err());
        assert_eq!((actual, fp.fpscr), (before, 0));
    }
    for acceleration in [0x7F7FFFFF, 0x00800000] {
        let mut actual = before;
        actual.acceleration_bits[2] = acceleration;
        let original = actual;
        let delta = if acceleration == 0x7F7FFFFF {
            2.0f32
        } else {
            0.5f32
        };
        let mut fp = ForceAngularFpState::default();
        assert!(advance_force_angular(
            ForceAngularSelection::Kinematic,
            &mut actual,
            delta.to_bits(),
            &mut fp
        )
        .is_err());
        assert_eq!((actual, fp.fpscr), (original, 0));
    }
}

#[test]
fn absent_static_update_preserves_even_inactive_unproved_raw_words() {
    let mut actual = sentinel();
    actual.angle_bits = [0x7FA01234, 1, 0xFF800000];
    actual.velocity_bits = [0x7FC05678, 0x80000001, 0];
    let before = actual;
    let mut fp = ForceAngularFpState { fpscr: 0xFFFFFFFF };
    advance_force_angular(
        ForceAngularSelection::Static,
        &mut actual,
        0x7FA0ABCD,
        &mut fp,
    )
    .unwrap();
    assert_eq!((actual, fp.fpscr), (before, 0xFFFFFFFF));
    let mut definition = definition();
    definition.mode = 0;
    definition.velocity_degrees.base_bits = [0x7FC01234, 1, 0x7F800000];
    definition.acceleration_degrees.random_amplitude_bits = [0x7FA01234, 1, 0xFF800000];
    let mut initialized = sentinel();
    initialized.velocity_bits = [0x7FC01234; 3];
    initialized.acceleration_bits = [0x7FA05678; 3];
    let old = initialized;
    let mut rng = [1, 2, 3, 4];
    let mut fp = ForceAngularFpState::default();
    let step = initialize_force_angular(&definition, &mut initialized, &mut rng, &mut fp).unwrap();
    assert_eq!(
        (step.selection, step.rng_draws),
        (ForceAngularSelection::Static, 3)
    );
    assert_eq!(initialized.velocity_bits, old.velocity_bits);
    assert_eq!(initialized.acceleration_bits, old.acceleration_bits);
    assert_eq!(initialized.homogeneous_bits[1..], old.homogeneous_bits[1..]);
}
