//! Real external Force fixtures and independent ARM execution results stay outside Git.
use app_lib::format::{
    force_container::ForceArchive, force_effect, force_effect_curve as curve,
    force_effect_resources as resource,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf};

fn evidence_root() -> PathBuf {
    std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        })
}

fn source_root() -> PathBuf {
    std::env::var_os("FORCE_SOURCE")
        .or_else(|| std::env::var_os("FORCE_NZ_SOURCE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包"))
}

fn fixture_available(path: &std::path::Path) -> bool {
    if path.is_file() {
        return true;
    }
    assert!(
        std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
        "Required Force fixture absent: {}",
        path.display()
    );
    eprintln!("External Force fixture absent: {}", path.display());
    false
}

fn u(v: &Value, key: &str) -> usize {
    v[key].as_u64().unwrap() as usize
}
fn f(v: &Value, key: &str) -> f32 {
    v[key].as_f64().unwrap() as f32
}

fn compare_native_samples(c: &curve::ForceCurve, case: &Value, worst: &mut f32) -> usize {
    let samples = case["samples"].as_array().unwrap();
    for sample in samples {
        let context = curve::ForceCurveEvaluationContext {
            time: f(sample, "time"),
            particle_address: u(sample, "particle_address") as u32,
            file_address: u(sample, "file_address") as u32,
        };
        let actual = curve::evaluate_force_curve(c, &context).unwrap();
        for (axis, expected) in sample["expected"].as_array().unwrap().iter().enumerate() {
            let expected = expected.as_f64().unwrap() as f32;
            let scaled = (actual[axis] - expected).abs() / expected.abs().max(1.0);
            *worst = worst.max(scaled);
            assert!(
                scaled <= 2.0e-6,
                "ARM differential node {} field {} time {} axis {axis}: Rust {} / ARM {expected}",
                c.node_index,
                c.descriptor_offset,
                context.time,
                actual[axis]
            );
        }
    }
    samples.len()
}

#[test]
fn source_curves_match_original_arm_execution() {
    let path = evidence_root().join("curve-arm-oracle.json");
    if !fixture_available(&path) {
        return;
    }
    let oracle: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let pack = fs::read(source_root().join("85pack/chr/pack_chr_80boss_39nzng_1.fhm")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&pack)),
        oracle["pack_sha256"].as_str().unwrap()
    );
    let archive = ForceArchive::parse(&pack).unwrap();
    let mut parsed = BTreeMap::new();
    for case in oracle["curves"].as_array().unwrap() {
        let effect = u(case, "effect");
        parsed.entry(effect).or_insert_with(|| {
            let bytes = archive.member_bytes(&[9, effect]).unwrap();
            curve::parse_ibmb_curves(bytes, &force_effect::parse_ibmb(bytes).unwrap()).unwrap()
        });
    }
    let mut count = 0;
    let mut worst = 0.0_f32;
    for case in oracle["curves"].as_array().unwrap() {
        let curves = &parsed[&u(case, "effect")];
        let c = curves
            .curves
            .iter()
            .find(|c| {
                c.node_index == u(case, "node_index")
                    && c.descriptor_offset == u(case, "descriptor_offset")
            })
            .expect("Every ARM-tested source curve must be parsed");
        assert_eq!(c.keys_span.offset, u(case, "keys_span_offset"));
        count += compare_native_samples(c, case, &mut worst);
    }
    for case in oracle["synthetic"].as_array().unwrap() {
        let dimensions = u(case, "dimension");
        let keys = case["keys"].as_array().unwrap();
        let scalar = |key: &Value, field: &str| key[field][0].as_f64().unwrap() as f32;
        let triple = |key: &Value, field: &str| {
            std::array::from_fn(|i| key[field][i].as_f64().unwrap() as f32)
        };
        let data = if dimensions == 1 {
            curve::ForceCurveData::Scalar {
                keys: keys
                    .iter()
                    .map(|k| curve::ForceScalarKey {
                        interpolation: k["interpolation"][0].as_u64().unwrap() as u32,
                        out_tangent: scalar(k, "out_tangent"),
                        in_tangent: scalar(k, "in_tangent"),
                        value: scalar(k, "value"),
                        time: f(k, "time"),
                    })
                    .collect(),
            }
        } else {
            curve::ForceCurveData::Vector3 {
                keys: keys
                    .iter()
                    .map(|k| curve::ForceVectorKey {
                        interpolation: std::array::from_fn(|i| {
                            k["interpolation"][i].as_u64().unwrap() as u32
                        }),
                        out_tangent: triple(k, "out_tangent"),
                        in_tangent: triple(k, "in_tangent"),
                        value: triple(k, "value"),
                        time: f(k, "time"),
                    })
                    .collect(),
            }
        };
        let c = curve::ForceCurve {
            node_index: 0,
            node_kind: 0,
            descriptor_offset: 0,
            keys_span: force_effect::ForceEffectSpan {
                offset: u(case, "keys_span_offset"),
                length: keys.len() * if dimensions == 1 { 20 } else { 52 },
            },
            data,
            random_amplitude: triple(case, "random_amplitude"),
            native_consumer: "Independent ARM oracle".into(),
            runtime_output_offset: None,
            native_clock: "Explicit native input".into(),
            postprocess: "None".into(),
        };
        count += compare_native_samples(&c, case, &mut worst);
    }
    let mut flipbook_updates = 0;
    let mut uv_updates = 0;
    for case in oracle["flipbooks"].as_array().unwrap() {
        let effect = u(case, "effect");
        let curves = parsed.entry(effect).or_insert_with(|| {
            let bytes = archive.member_bytes(&[9, effect]).unwrap();
            curve::parse_ibmb_curves(bytes, &force_effect::parse_ibmb(bytes).unwrap()).unwrap()
        });
        let track = curves
            .flipbooks
            .iter()
            .find(|t| {
                t.node_index == u(case, "node_index")
                    && t.descriptor_offset == u(case, "descriptor_offset")
            })
            .expect("Every ARM-tested flipbook must be parsed");
        assert_eq!(track.frames.len(), u(case, "frame_count"));
        for sample in case["samples"].as_array().unwrap() {
            let mut state = curve::ForceFlipbookState {
                frame_index: sample["initial_frame"].as_i64().unwrap() as i32,
                remaining: f(sample, "initial_remaining"),
            };
            let mut random =
                std::array::from_fn(|i| sample["initial_random_state"][i].as_u64().unwrap() as u32);
            curve::advance_force_flipbook(track, &mut state, f(sample, "delta"), &mut random)
                .unwrap();
            assert_eq!(
                state.frame_index,
                sample["expected"]["frame_index"].as_i64().unwrap() as i32
            );
            assert!((state.remaining - f(&sample["expected"], "remaining")).abs() <= 1.0e-6);
            assert_eq!(
                random,
                std::array::from_fn(
                    |i| sample["expected"]["random_state"][i].as_u64().unwrap() as u32
                )
            );
            flipbook_updates += 1;
        }
        for sample in case["uv_samples"].as_array().unwrap() {
            let mirror = std::array::from_fn(|i| sample["mirror"][i].as_bool().unwrap());
            let actual =
                curve::force_flipbook_uv_transform(track, u(sample, "frame_index"), mirror)
                    .unwrap();
            let expected = &sample["expected"];
            assert_eq!(
                actual.offset,
                std::array::from_fn(|i| expected["offset"][i].as_f64().unwrap() as f32)
            );
            assert_eq!(
                actual.scale,
                std::array::from_fn(|i| expected["scale"][i].as_f64().unwrap() as f32)
            );
            uv_updates += 1;
        }
    }
    assert_eq!(count, u(&oracle["summary"], "native_evaluations"));
    assert_eq!(
        flipbook_updates,
        u(&oracle["summary"], "native_flipbook_evaluations")
    );
    assert_eq!(
        uv_updates,
        u(&oracle["summary"], "native_uv_matrix_evaluations")
    );
    assert_eq!(
        parsed.values().map(|p| p.flipbooks.len()).sum::<usize>(),
        u(&oracle["summary"], "flipbook_count")
    );
    assert_eq!(
        parsed
            .values()
            .map(|p| p.unclassified_links.len())
            .sum::<usize>(),
        0
    );
    assert_eq!(
        parsed.values().map(|p| p.curves.len()).sum::<usize>(),
        u(&oracle["summary"], "curve_count")
    );
    assert_eq!(
        parsed.values().map(|p| p.key_count).sum::<usize>(),
        u(&oracle["summary"], "key_count")
    );
    eprintln!("Force curve ARM differential: {count} curve samples, {flipbook_updates} flipbook updates, {uv_updates} UV matrices; worst scaled error {worst}");
}

#[test]
fn actual_local_and_shared_resources_convert_to_ob_containers() {
    let path = source_root().join("data_01.03/files/85pack/chr/pack_chr_80boss_39nzng_1.fhm");
    if !fixture_available(&path) {
        return;
    }
    let archive = ForceArchive::parse(&fs::read(path).unwrap()).unwrap();
    let mut catalog = resource::catalog_from_pack(&archive, &[9], None).unwrap();
    let shared_path = source_root().join("bmsln/_fhmlist/00common.fhm");
    let shared = ForceArchive::parse(&fs::read(&shared_path).unwrap()).unwrap();
    let sidecar = fs::read_to_string(shared_path.with_extension("fhm.txt")).unwrap();
    catalog.extend(resource::catalog_from_pack(&shared, &[], Some(&sidecar)).unwrap());
    let mut requests = Vec::new();
    for child in 1..archive
        .member(&[9])
        .unwrap()
        .folder
        .as_ref()
        .unwrap()
        .members
        .len()
    {
        let bytes = archive.member_bytes(&[9, child]).unwrap();
        if bytes.starts_with(b"IBMB") {
            requests.extend(force_effect::parse_ibmb(bytes).unwrap().resource_paths);
        }
    }
    let closure = resource::resolve_resource_closure(&requests, &catalog).unwrap();
    // Both namespaces and dependencies of referenced BR3M materials are included.
    assert!(
        closure.complete,
        "Missing resources: {:?}",
        closure
            .references
            .iter()
            .filter(|r| r.candidates.is_empty())
            .map(|r| &r.source_path)
            .collect::<Vec<_>>()
    );
    let mapping = resource::ForceBr3mMapping {
        color_order: resource::ForceColorByteOrder::Rgba,
        uv_policy: resource::ForceUvPolicy::Preserve,
        material_label: "effect_lambert".into(),
    };
    let mut textures = 0;
    let mut models = 0;
    for &index in &closure.selected_resources {
        let r = &catalog[index];
        match r.kind {
            resource::ForceEffectResourceKind::Texture => {
                let linear = resource::linearize_gxt_texture(r.source_bytes(), 0).unwrap();
                let dds = resource::gxt_to_dds(r.source_bytes(), 0).unwrap();
                assert_eq!(&dds[..4], b"DDS ");
                assert!(dds.ends_with(linear.mips.last().unwrap()));
                let bytes = resource::gxt_to_nutexb_bytes(
                    r.source_bytes(),
                    0,
                    &format!("force_{textures}"),
                    resource::ForceTextureColorSpace::Linear,
                )
                .unwrap();
                assert!(!bytes.is_empty());
                textures += 1;
            }
            resource::ForceEffectResourceKind::Model => {
                let files = resource::br3m_to_ssbh_bytes(
                    r.source_bytes(),
                    &format!("force_{models}"),
                    &mapping,
                )
                .unwrap();
                assert_eq!(files.len(), 4);
                assert!(files
                    .iter()
                    .all(|(name, bytes)| if name.ends_with(".jnttbl") {
                        bytes.is_empty()
                    } else {
                        !bytes.is_empty()
                    }));
                models += 1;
            }
        }
    }
    assert!(
        textures > 13 && models > 16,
        "Shared-resource corpus was not exercised"
    );
    eprintln!("Force resource conversion: {textures} textures and {models} BR3M models reopened; explicit RGBA/preserve/linear test policy is not shader parity proof");
}
