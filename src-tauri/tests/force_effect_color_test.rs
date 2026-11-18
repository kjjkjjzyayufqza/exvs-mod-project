//! Original ARM comparisons for EXVS Mod Project's source CPU color packet.

use app_lib::format::force_effect_color::{
    decode_force_color_packet, initialize_force_color, pack_force_direct_color,
    write_force_direct_color_packet, ForceColorCpuControls, ForceColorInitializationDefinition,
    FORCE_MODEL_PACKET_BYTES, FORCE_MODEL_PACKET_TINT_OFFSET,
};
use app_lib::format::force_effect_rng::reset_force_effect_rng;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn fixture() -> Option<Value> {
    read_fixture("color-packet-arm-oracle.json")
}

fn read_fixture(name: &str) -> Option<Value> {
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
            "Required original color fixture is absent: {}",
            path.display()
        );
        eprintln!("Original color fixture absent; native comparison skipped");
        return None;
    }
    Some(serde_json::from_slice(&fs::read(path).unwrap()).unwrap())
}

#[test]
fn ordered_color_initializers_and_shared_rng_match_original_arm() {
    let Some(oracle) = read_fixture("effect-rng-initializer-oracle.json") else {
        return;
    };
    assert_eq!(oracle["schema"], "force-color-initializer-original-arm-v1");
    assert_eq!(oracle["status"], "PASS");
    assert_eq!(oracle["numericExpectationsFromModel"], false);
    assert!(oracle["suppliedExternalPrimitives"]
        .as_array()
        .unwrap()
        .is_empty());
    let getters = oracle["orderedInitializerGetterPointers"]
        .as_array()
        .unwrap();
    assert_eq!(getters.len(), 18);
    assert_eq!(getters[16], 0x8142E40Du32);
    assert_eq!(getters[17], 0x8142E431u32);
    let mut compared = 0;
    let mut alpha_clamped = 0;
    let mut correlated = 0;
    let mut independent = 0;
    let mut actual = std::collections::BTreeSet::new();
    for row in oracle["cases"].as_array().unwrap() {
        let definition: ForceColorInitializationDefinition =
            serde_json::from_value(row.clone()).unwrap();
        let mut rng = words(&row["rngBefore"]);
        if row["actualSourceRecord"].as_bool().unwrap() {
            actual.insert(row["name"].as_str().unwrap());
        }
        for expected in row["sequentialInitializations"].as_array().unwrap() {
            let result =
                initialize_force_color(&definition, &mut rng, ForceColorCpuControls::default())
                    .unwrap();
            assert_eq!(
                result.particle_rgba_bits,
                words(&expected["particleRgbaBits"]),
                "{} step{compared}",
                row["name"]
            );
            assert_eq!(
                rng,
                words(&expected["rngAfter"]),
                "{} step{compared}",
                row["name"]
            );
            assert_eq!(
                result.rng_draws,
                if definition.rgb_random_selector == 0 {
                    4
                } else {
                    2
                }
            );
            if definition.rgb_random_selector == 0 {
                independent += 1;
            } else {
                correlated += 1;
            }
            alpha_clamped += usize::from(
                expected["alphaBeforeRgbBits"].as_u64().unwrap() as u32
                    != result.particle_rgba_bits[3],
            );
            compared += 1;
        }
    }
    assert_eq!(
        actual.len(),
        oracle["actualOrdinaryDefinitions"].as_u64().unwrap() as usize
    );
    assert_eq!(compared, oracle["initializationCases"].as_u64().unwrap());
    assert_eq!(compared, 351);
    assert!(correlated > 0 && independent > 0 && alpha_clamped > 0);
}

#[test]
fn model_rng_seed_modes_and_shared_counter_wrap_match_original_arm() {
    let Some(oracle) = read_fixture("effect-rng-initializer-oracle.json") else {
        return;
    };
    let rows = oracle["seedCases"].as_array().unwrap();
    assert_eq!(rows.len(), 16);
    for row in rows {
        let mut counter = row["sharedCounterBefore"].as_u64().unwrap() as u32;
        let state = reset_force_effect_rng(
            row["mode"].as_u64().unwrap() as u32,
            row["authoredSeed"].as_u64().unwrap() as u32,
            &mut counter,
        )
        .unwrap();
        assert_eq!(state, words(&row["rngAfter"]));
        assert_eq!(counter, row["sharedCounterAfter"].as_u64().unwrap() as u32);
    }
    let mut counter = 0xDEAD_BEEF;
    assert!(reset_force_effect_rng(2, 5, &mut counter).is_err());
    assert_eq!(counter, 0xDEAD_BEEF);
}

#[test]
fn initializer_unknown_selectors_controls_and_late_arithmetic_reject_atomically() {
    let valid = ForceColorInitializationDefinition {
        rgb_selector: 0,
        alpha_selector: 0,
        rgb_random_selector: 0,
        rgb_base_bits: [0.5f32.to_bits(); 3],
        rgb_amplitude_bits: [0.25f32.to_bits(); 3],
        alpha_base_bits: 0.75f32.to_bits(),
        alpha_amplitude_bits: 0,
    };
    let seed = [1, 2, 3, 4];
    for field in 0..5 {
        let mut definition = valid;
        match field {
            0 => definition.rgb_selector = 1,
            1 => definition.alpha_selector = u32::MAX,
            2 => definition.rgb_base_bits[2] = f32::NAN.to_bits(),
            3 => definition.rgb_amplitude_bits[2] = f32::MAX.to_bits(),
            _ => definition.alpha_base_bits = 1,
        }
        let mut rng = seed;
        assert!(
            initialize_force_color(&definition, &mut rng, ForceColorCpuControls::default())
                .is_err()
        );
        assert_eq!(rng, seed);
    }
    for fpscr in [1 << 22, 1 << 24, 1 << 25, 1 << 8, 1 << 16] {
        let mut rng = seed;
        assert!(initialize_force_color(&valid, &mut rng, ForceColorCpuControls { fpscr }).is_err());
        assert_eq!(rng, seed);
    }
}

fn words(value: &Value) -> [u32; 4] {
    serde_json::from_value(value.clone()).unwrap()
}

fn controls(row: &Value) -> ForceColorCpuControls {
    ForceColorCpuControls {
        fpscr: row["fpscrInput"].as_u64().unwrap() as u32,
    }
}

#[test]
fn every_byte_in_every_lane_matches_original_arm_packet_expansion() {
    let Some(oracle) = fixture() else {
        return;
    };
    assert_eq!(oracle["schema"], "force-color-packet-original-arm-v1");
    assert_eq!(oracle["numericExpectationsFromModel"], false);
    let rows = oracle["byteCases"].as_array().unwrap();
    assert_eq!(rows.len(), 512);
    let mut seen = [[false; 256]; 4];
    for row in rows {
        let rgba: [u8; 4] = serde_json::from_value(row["rgbaBytes"].clone()).unwrap();
        let result = decode_force_color_packet(rgba, controls(row)).unwrap();
        assert_eq!(result.packed_rgba, rgba);
        assert_eq!(
            result.model_tint_bits,
            words(&row["modelTintBits"]),
            "{rgba:?}"
        );
        for (lane, byte) in rgba.into_iter().enumerate() {
            seen[lane][byte as usize] = true;
        }
    }
    assert!(seen.into_iter().flatten().all(|value| value));
}

#[test]
fn direct_writer_thresholds_overbright_wrap_and_packet_bytes_match_original_arm() {
    let Some(oracle) = fixture() else {
        return;
    };
    let rows = oracle["writerCases"].as_array().unwrap();
    assert_eq!(rows.len(), 1584);
    let mut admitted = 0;
    for row in rows {
        let input = words(&row["particleRgbaBits"]);
        let mut packet = [0xA5; FORCE_MODEL_PACKET_BYTES];
        let result = write_force_direct_color_packet(&mut packet, input, controls(row));
        if !row["admitted"].as_bool().unwrap() {
            assert!(result.is_err());
            assert_eq!(packet, [0xA5; FORCE_MODEL_PACKET_BYTES]);
            continue;
        }
        admitted += 1;
        let result = result.unwrap();
        let expected: [u8; 4] = serde_json::from_value(row["packedRgbaBytes"].clone()).unwrap();
        assert_eq!(result.packed_rgba, expected, "{input:08X?}");
        assert_eq!(
            result.model_tint_bits,
            words(&row["modelTintBits"]),
            "{input:08X?}"
        );
        assert!(packet[..FORCE_MODEL_PACKET_TINT_OFFSET]
            .iter()
            .all(|byte| *byte == 0xA5));
        assert!(packet[FORCE_MODEL_PACKET_TINT_OFFSET + 16..]
            .iter()
            .all(|byte| *byte == 0xA5));
        for lane in 0..4 {
            let start = FORCE_MODEL_PACKET_TINT_OFFSET + lane * 4;
            assert_eq!(
                &packet[start..start + 4],
                result.model_tint_bits[lane].to_le_bytes()
            );
        }
    }
    assert_eq!(admitted, 1578);
    // The original direct writer truncates and stores low bits; it does not
    // apply the earlier initializer's normalized clamp here.
    assert_eq!(
        pack_force_direct_color([2.0f32.to_bits(); 4], ForceColorCpuControls::default())
            .unwrap()
            .packed_rgba,
        [254; 4]
    );
}

#[test]
fn source_packet_keeps_native_green_and_alpha_instead_of_authored_values() {
    let input = [1.0f32, 0.2, 0.0, 0.75].map(f32::to_bits);
    let result = pack_force_direct_color(input, ForceColorCpuControls::default()).unwrap();
    assert_eq!(result.packed_rgba, [255, 51, 0, 191]);
    assert_eq!(
        result.model_tint_bits,
        [0x3F80_0000, 0x3E4C_CCCE, 0, 0x3F3F_BFC0]
    );
    assert_ne!(
        result.model_tint_bits, input,
        "Authored-float shortcut is a semantic negative control"
    );
}

#[test]
fn unproved_input_controls_and_packet_shapes_reject_before_mutation() {
    let valid = [0.5f32.to_bits(); 4];
    for bad in [
        1,
        0x8000_0001,
        0x007F_FFFF,
        0x7F80_0000,
        0xFF80_0000,
        0x7FC1_2345,
        0x4B80_8081,
        0xCB80_8081,
    ] {
        let mut input = valid;
        input[3] = bad;
        let mut packet = [0x5A; FORCE_MODEL_PACKET_BYTES];
        assert!(write_force_direct_color_packet(
            &mut packet,
            input,
            ForceColorCpuControls::default()
        )
        .is_err());
        assert_eq!(packet, [0x5A; FORCE_MODEL_PACKET_BYTES]);
    }
    for fpscr in [1 << 22, 1 << 23, 1 << 24, 1 << 25, 1 << 8, 1 << 16, 1 << 20] {
        let mut packet = [0x5A; FORCE_MODEL_PACKET_BYTES];
        assert!(write_force_direct_color_packet(
            &mut packet,
            valid,
            ForceColorCpuControls { fpscr }
        )
        .is_err());
        assert_eq!(packet, [0x5A; FORCE_MODEL_PACKET_BYTES]);
        assert!(decode_force_color_packet([255; 4], ForceColorCpuControls { fpscr }).is_err());
    }
    let mut wrong_shape = [0x5A; FORCE_MODEL_PACKET_BYTES - 1];
    assert!(write_force_direct_color_packet(
        &mut wrong_shape,
        valid,
        ForceColorCpuControls::default()
    )
    .is_err());
    assert!(wrong_shape.iter().all(|value| *value == 0x5A));
}
