//! Numeric Force ARM oracles and publisher fixtures stay in excluded local notes.

use app_lib::format::{force_container::ForceArchive, force_effect, force_effect_render::*};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf};

fn evidence(name: &str) -> Option<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../local-note/force-nz999-port/evidence")
        .join(name);
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required numeric oracle: {}",
            path.display()
        );
        return None;
    }
    Some(serde_json::from_slice(&fs::read(path).unwrap()).unwrap())
}

fn number(value: &Value) -> u32 {
    value.as_u64().unwrap().try_into().unwrap()
}

#[test]
fn render_state_matches_original_arm_blocks() {
    let Some(oracle) = evidence("render-state-native-oracle.json") else {
        return;
    };
    assert_eq!(
        oracle["source_sha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 540);
    for case in cases {
        let words = std::array::from_fn(|i| number(&case["words"][i]));
        let flags = std::array::from_fn(|i| number(&case["flags"][i]) as u8);
        let state = decode_render_state(words, flags).unwrap();
        let native = &case["native"];
        assert_eq!(state.fragment_variant, number(&native["fragment_variant"]));
        // Native draw API receives renderer+4; these are its decoded enum values,
        // not byte offsets read back from the Rust implementation.
        let depth = match number(&native["depth_selector"]) {
            0 | 8 => ForceDepthFunction::Always,
            1 => ForceDepthFunction::Less,
            2 => ForceDepthFunction::LessEqual,
            3 => ForceDepthFunction::Greater,
            4 => ForceDepthFunction::GreaterEqual,
            5 => ForceDepthFunction::Equal,
            6 => ForceDepthFunction::NotEqual,
            7 => ForceDepthFunction::Never,
            _ => panic!("Unexpected native depth selector"),
        };
        assert_eq!(state.depth_function, depth);
        assert_eq!(state.depth_write, number(&native["depth_write"]) != 0);
        assert_eq!(
            state.cull_mode,
            if number(&native["cull_selector"]) == 0 {
                ForceCullMode::None
            } else {
                ForceCullMode::Clockwise
            }
        );
        assert_eq!(
            state.alpha_test.shader_function,
            number(&native["alpha_selector"])
        );
        assert_eq!(
            state.alpha_test.enabled,
            number(&native["alpha_selector"]) != 0
        );
        assert_eq!(
            state.alpha_test.reference.to_bits(),
            number(&native["alpha_reference_bits"])
        );
        for i in 0..4 {
            assert_eq!(
                state.alpha_test.uniform[i].to_bits(),
                number(&native["alpha_uniform_bits"][i])
            );
        }
        assert_eq!((state.source_words, state.source_flags), (words, flags));
    }
    assert!(decode_render_state([0, 1, 0, f32::NAN.to_bits()], [0; 3]).is_err());
    eprintln!("540 original ARM state/uniform samples match Rust semantics");
}

#[test]
fn all_actual_render_nodes_match_independent_field_census() {
    let Some(census) = evidence("render-state-field-census.json") else {
        return;
    };
    let source = std::env::var_os("FORCE_RENDER_ARCHIVE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(census["source"].as_str().unwrap()));
    if !source.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required archive: {}",
            source.display()
        );
        return;
    }
    let archive = ForceArchive::parse(&fs::read(source).unwrap()).unwrap();
    let mut counts = BTreeMap::new();
    let mut state_count = 0;
    for effect in census["effects"].as_array().unwrap() {
        let child = number(&effect["child_index"]) as usize;
        let bytes = archive.member_bytes(&[9, child]).unwrap();
        let definition = force_effect::parse_ibmb(bytes).unwrap();
        let render = parse_ibmb_render(bytes, &definition).unwrap();
        let expected = effect["nodes"].as_array().unwrap();
        assert_eq!(render.nodes.len(), expected.len());
        for (actual, raw) in render.nodes.iter().zip(expected) {
            assert_eq!(actual.node_index, number(&raw["index"]) as usize);
            assert_eq!(actual.node_kind, number(&raw["kind"]));
            *counts.entry(actual.node_kind).or_insert(0usize) += 1;
            let primitive = match actual.node_kind {
                0 => ForceIbmbPrimitive::Group,
                2 => ForceIbmbPrimitive::QuadTriangles,
                6 => ForceIbmbPrimitive::ModelTriangles,
                7 => ForceIbmbPrimitive::RibbonStrip,
                9 => ForceIbmbPrimitive::Modifier,
                _ => panic!("Unexpected regression-fixture kind"),
            };
            assert_eq!(actual.primitive, primitive);
            if let Some(state) = &actual.state {
                state_count += 1;
                let (words, flags, reference) = match actual.node_kind {
                    2 => (["2156", "2168", "2164"], ["1445", "1447", "1446"], "1588"),
                    6 => (["1892", "1904", "1900"], ["1233", "1235", "1234"], "1380"),
                    7 => (["1884", "1896", "1892"], ["1218", "1220", "1219"], "1360"),
                    _ => panic!("Unexpected state-bearing kind"),
                };
                for i in 0..3 {
                    assert_eq!(state.source_words[i], number(&raw["words"][words[i]]));
                    assert_eq!(
                        state.source_flags[i] as u32,
                        number(&raw["bytes"][flags[i]])
                    );
                }
                assert_eq!(
                    state.alpha_test.reference,
                    raw["floats"][reference].as_f64().unwrap() as f32
                );
                assert_eq!(state.depth_function, ForceDepthFunction::LessEqual);
                assert!(!state.alpha_test.enabled);
            } else {
                assert!(matches!(
                    actual.primitive,
                    ForceIbmbPrimitive::Group | ForceIbmbPrimitive::Modifier
                ));
            }
        }
        let mut mismatched = definition.clone();
        mismatched.nodes[0].record.length = 7;
        assert!(parse_ibmb_render(bytes, &mismatched).is_err());
        let mut wrong_kind = definition.clone();
        wrong_kind.nodes[0].kind = u32::MAX;
        assert!(parse_ibmb_render(bytes, &wrong_kind).is_err());
        if let Some(model) = definition.nodes.iter().find(|node| node.kind == 6) {
            let mut different_pointer = bytes.to_vec();
            different_pointer[model.record.offset + 1184] ^= 1;
            assert!(parse_ibmb_render(&different_pointer, &definition).is_err());
            let address = model.record.offset + 1184;
            if let Some(target) = model
                .references
                .iter()
                .find(|reference| reference.field_offset == address)
                .and_then(|reference| reference.target_offset)
            {
                if bytes[target] != 0 {
                    let mut different_text = bytes.to_vec();
                    different_text[target] ^= 1;
                    assert!(parse_ibmb_render(&different_text, &definition).is_err());
                }
            }
        }
    }
    assert_eq!(counts, [(0, 139), (2, 5), (6, 172), (7, 2), (9, 2)].into());
    assert_eq!(state_count, 179);
    eprintln!("43 effects / 320 nodes / 179 typed draw states match independent source census");
}
