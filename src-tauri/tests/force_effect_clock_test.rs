//! Original ARM selector/clock/correlated-color evidence stays in local-note.
//! This focused harness deliberately fails when its external fixtures are absent.
use app_lib::format::{force_container::ForceArchive, force_effect, force_effect_curve as curve};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::OnceLock};

const PACK_SHA256: &str = "6dd8d14f3458a62317d45bf653d0fe21a5d2434fd031ccca2d1ab127d3e2b450";
const ELF_SHA256: &str = "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337";

struct Fixtures {
    archive: ForceArchive,
    selectors: Value,
    clocks: Value,
    shared: Value,
}

fn load_json(name: &str) -> Value {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local-note/force-nz999-port/evidence"));
    let path = root.join(name);
    let data = fs::read(&path).unwrap_or_else(|error| panic!("Required oracle {}: {error}", path.display()));
    let value: Value = serde_json::from_slice(&data).expect("Required oracle must be valid JSON");
    assert_eq!(value["pack_sha256"].as_str(), Some(PACK_SHA256), "Oracle/source pack identity mismatch: {name}");
    assert_eq!(value["elf_sha256"].as_str(), Some(ELF_SHA256), "Oracle/native executable identity mismatch: {name}");
    value
}

fn fixtures() -> &'static Fixtures {
    static FIXTURES: OnceLock<Fixtures> = OnceLock::new();
    FIXTURES.get_or_init(|| {
        let root = std::env::var_os("FORCE_SOURCE")
            .or_else(|| std::env::var_os("FORCE_NZ_SOURCE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包"));
        let path = if root.is_file() { root } else { root.join("85pack/chr/pack_chr_80boss_39nzng_1.fhm") };
        let bytes = fs::read(&path).unwrap_or_else(|error| panic!("Required source pack {}: {error}", path.display()));
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), PACK_SHA256, "Source pack hash changed; regenerate and review the native oracle");
        Fixtures {
            archive: ForceArchive::parse(&bytes).expect("Actual source COMP/FHM must parse"),
            selectors: load_json("clock-selector-oracle.json"),
            clocks: load_json("clock-native-clock-oracle.json"),
            shared: load_json("clock-shared-color-oracle.json"),
        }
    })
}

fn u(value: &Value, field: &str) -> usize {
    usize::try_from(value.get(field).unwrap_or_else(|| panic!("Missing field {field}"))
        .as_u64().unwrap_or_else(|| panic!("Expected unsigned field {field}"))).expect("usize range")
}

fn f(value: &Value, field: &str) -> f32 {
    value.get(field).unwrap_or_else(|| panic!("Missing field {field}"))
        .as_f64().unwrap_or_else(|| panic!("Expected numeric field {field}")) as f32
}

fn optional_u(value: &Value, field: &str) -> Option<usize> {
    match value.get(field).unwrap_or_else(|| panic!("Missing optional field {field}")) {
        Value::Null => None,
        item => Some(usize::try_from(item.as_u64().expect("Optional unsigned value")).expect("usize range")),
    }
}

fn triple(value: &Value, field: &str) -> [f32; 3] {
    let values = value[field].as_array().expect("Three component array");
    assert_eq!(values.len(), 3);
    std::array::from_fn(|axis| values[axis].as_f64().expect("Float component") as f32)
}

fn parsed_effect(fixture: &Fixtures, effect: usize) -> (force_effect::ForceIbmb, curve::ForceIbmbCurves) {
    let bytes = fixture.archive.member_bytes(&[9, effect]).expect("Native oracle effect must exist in source");
    let ibmb = force_effect::parse_ibmb(bytes).expect("Source IBMB must parse");
    let curves = curve::parse_ibmb_curves(bytes, &ibmb).expect("Source curve/flipbook data must parse");
    (ibmb, curves)
}

#[test]
fn source_selected_callbacks_match_original_arm() {
    let fixture = fixtures();
    let cases = fixture.selectors["cases"].as_array().expect("Selector cases");
    assert_eq!(cases.len(), 352, "Empty/partial selector evidence is not a pass");
    assert_eq!(u(&fixture.selectors["summary"], "active_count"), 296);
    let mut parsed = BTreeMap::new();
    let mut active_count = 0;
    let mut shared_count = 0;
    for case in cases {
        let effect = u(case, "effect");
        let (ibmb, curves) = parsed.entry(effect).or_insert_with(|| parsed_effect(fixture, effect));
        let bytes = fixture.archive.member_bytes(&[9, effect]).unwrap();
        let source = curves.curves.iter().find(|c| c.node_index == u(case, "node_index")
            && c.descriptor_offset == u(case, "descriptor_offset")).expect("Every selector source curve must be parsed");
        assert_eq!(source.node_kind as usize, u(case, "node_kind"));
        let binding = curve::force_curve_update_binding(bytes, ibmb, source).unwrap()
            .expect("Every observed descriptor must have a proven update binding");
        let expected_active = case["expected_active"].as_bool().expect("Active boolean");
        assert_eq!(binding.activation.active, Some(expected_active), "Activation effect {effect} node {} field {}", source.node_index, source.descriptor_offset);
        let expected_callback = optional_u(case, "expected_binding_callback").map(|value| u32::try_from(value).unwrap());
        assert_eq!(binding.callback_address, expected_callback, "Callback effect {effect} node {} field {}", source.node_index, source.descriptor_offset);
        let flags = case["initialization_flags"].as_array().expect("Initialization flags");
        assert_eq!(flags.len(), 2);
        assert_eq!(binding.initialization_flags, [flags[0].as_bool().unwrap(), flags[1].as_bool().unwrap()]);
        if expected_active {
            active_count += 1;
            assert!(binding.clock.is_some(), "Active native callback must have a clock definition");
            assert!(!binding.output_offsets.is_empty());
            let randomization = binding.randomization.expect("Every active current source randomization variant is resolved");
            if randomization == curve::ForceCurveRandomization::SharedPositive { shared_count += 1; }
        }
    }
    assert_eq!(active_count, 296);
    assert_eq!(shared_count, 1, "Actual shared-positive source path must remain covered");
    eprintln!("Force callback ARM differential: 352 selectors; 296 active, 56 inactive; one active shared-positive path");
}

#[test]
fn native_update_clocks_match_original_arm() {
    let cases = fixtures().clocks["cases"].as_array().expect("Clock cases");
    assert_eq!(cases.len(), 162, "Empty/partial clock evidence is not a pass");
    let mut worst = 0.0_f32;
    for case in cases {
        let callback = u32::from_str_radix(case["callback"].as_str().expect("Callback address").trim_start_matches("0x"), 16).unwrap();
        let clock = curve::force_curve_clock_for_callback(callback).expect("Every ARM clock callback must be mapped");
        assert_eq!(clock.lifetime_field, optional_u(case, "lifetime_field"));
        assert_eq!(clock.age_field, optional_u(case, "age_field"));
        assert_eq!(clock.phase_field, optional_u(case, "phase_field"));
        assert_eq!(clock.zero_until_one_tick, case["zero_until_one_tick"].as_bool().unwrap());
        let mut runtime = [0u8; 1024];
        for (field, name) in [(clock.lifetime_field, "lifetime"), (clock.age_field, "age")] {
            if let Some(field) = field {
                let value = i32::try_from(case[name].as_i64().unwrap()).unwrap();
                runtime[field..field + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        if let Some(field) = clock.phase_field { runtime[field..field + 4].copy_from_slice(&f(case, "phase").to_le_bytes()); }
        let actual = curve::force_curve_clock_input(&clock, &runtime).unwrap();
        let expected = f(case, "expected");
        let scaled = (actual - expected).abs() / actual.abs().max(expected.abs()).max(1.0);
        worst = worst.max(scaled);
        assert!(scaled <= 2e-6, "Clock {callback:08X}: Rust {actual}, native {expected}");
    }
    assert!(curve::force_curve_clock_for_callback(0).is_none());
    eprintln!("Force clock ARM differential: 162 callback input clocks; worst scaled error {worst}");
}

fn synthetic_shared_curve(group: &Value) -> curve::ForceCurve {
    let keys: Vec<_> = group["keys"].as_array().expect("Shared vector keys").iter().map(|key| curve::ForceVectorKey {
        interpolation: std::array::from_fn(|axis| u32::try_from(key["interpolation"][axis].as_u64().unwrap()).unwrap()),
        out_tangent: triple(key, "out_tangent"), in_tangent: triple(key, "in_tangent"), value: triple(key, "value"), time: f(key, "time"),
    }).collect();
    curve::ForceCurve { node_index: 0, node_kind: 6, descriptor_offset: 1640,
        keys_span: force_effect::ForceEffectSpan { offset: u(group, "keys_span_offset"), length: keys.len() * 52 },
        data: curve::ForceCurveData::Vector3 { keys }, random_amplitude: triple(group, "amplitude"),
        native_consumer: "Independent original 813E5824 ARM oracle".into(), runtime_output_offset: None,
        native_clock: "Explicit original consumer input".into(), postprocess: "Raw curve arithmetic".into() }
}

#[test]
fn shared_positive_random_curves_match_original_arm() {
    let fixture = fixtures();
    let groups = fixture.shared["groups"].as_array().expect("Shared-color groups");
    assert_eq!(groups.len(), 7, "All modes, empty/single and actual source cases are required");
    let mut count = 0;
    let mut source_count = 0;
    let mut worst = 0.0_f32;
    for group in groups {
        let mut source_effect = None;
        if let Some(source) = group.get("source") {
            source_effect = Some(parsed_effect(fixture, u(source, "effect")));
        }
        let source_curve = if let Some((ibmb, curves)) = &source_effect {
            let metadata = &group["source"];
            let c = curves.curves.iter().find(|c| c.node_index == u(metadata, "node_index")
                && c.descriptor_offset == u(metadata, "descriptor_offset")).expect("Affected actual source curve must be parsed");
            assert_eq!(c.keys_span.offset, u(group, "source_keys_offset"));
            assert_eq!(c.random_amplitude, triple(group, "amplitude"));
            let curve::ForceCurveData::Vector3 { keys } = &c.data else { panic!("Shared source must use vector3 keys") };
            let expected_keys = group["keys"].as_array().unwrap();
            assert_eq!(keys.len(), expected_keys.len());
            for (key, expected) in keys.iter().zip(expected_keys) {
                assert_eq!(key.value, triple(expected, "value"));
                assert_eq!(key.out_tangent, triple(expected, "out_tangent"));
                assert_eq!(key.in_tangent, triple(expected, "in_tangent"));
                assert_eq!(key.time, f(expected, "time"));
                assert_eq!(key.interpolation, std::array::from_fn(|axis| expected["interpolation"][axis].as_u64().unwrap() as u32));
            }
            let bytes = fixture.archive.member_bytes(&[9, u(metadata, "effect")]).unwrap();
            assert_eq!(curve::force_curve_randomization(bytes, ibmb, c).unwrap(), Some(curve::ForceCurveRandomization::SharedPositive));
            let binding = curve::force_curve_update_binding(bytes, ibmb, c).unwrap().unwrap();
            assert_eq!(binding.activation.active, Some(true));
            assert_eq!(binding.randomization, Some(curve::ForceCurveRandomization::SharedPositive));
            source_count += 1;
            c.clone()
        } else { synthetic_shared_curve(group) };
        for sample in group["samples"].as_array().unwrap() {
            // Preserve the source key span, while mapping it to the oracle's
            // explicit scratch VA for deterministic address-derived randomness.
            let file_address = (u(sample, "file_address") as u32).wrapping_add(u(group, "keys_span_offset") as u32)
                .wrapping_sub(source_curve.keys_span.offset as u32);
            let context = curve::ForceCurveEvaluationContext { time: f(sample, "time"), file_address,
                particle_address: u(sample, "particle_address") as u32 };
            let actual = curve::evaluate_force_curve_with_randomization(&source_curve, &context, curve::ForceCurveRandomization::SharedPositive).unwrap();
            let expected = triple(sample, "expected");
            for axis in 0..3 {
                let scaled = (actual[axis] - expected[axis]).abs() / actual[axis].abs().max(expected[axis].abs()).max(1.0);
                worst = worst.max(scaled);
                assert!(scaled <= 2e-6, "Shared-positive group {} time {} axis {axis}: Rust {}, native {}", group["name"], context.time, actual[axis], expected[axis]);
            }
            count += 1;
        }
    }
    assert_eq!(source_count, 1);
    assert_eq!(count, 297);
    assert_eq!(u(&fixture.shared, "case_count"), count);
    eprintln!("Force shared-positive ARM differential: 297 samples including actual nonzero-amplitude source curve; worst scaled error {worst}");
}
