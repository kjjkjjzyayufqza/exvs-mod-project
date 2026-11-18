//! External game fixtures stay local. These tests separate target readability,
//! source compiler plumbing, numerical approximation and semantic rejection.

use app_lib::ale_port::efx::{self, Block};
use app_lib::format::effect_folder::{parse_efxbn_file, EfxbnSummary};
use app_lib::format::force_container::ForceArchive;
use app_lib::format::force_effect::{parse_eidx, parse_ibmb, ForceEffectSpan};
use app_lib::format::force_effect_curve::{
    evaluate_force_curve, ForceCurve, ForceCurveData, ForceCurveEvaluationContext, ForceFlipbook,
    ForceFlipbookFrame, ForceScalarKey,
};
use app_lib::format::force_effect_resources::{
    catalog_from_pack, ForceBr3mMapping, ForceColorByteOrder, ForceTextureColorSpace, ForceUvPolicy,
};
use app_lib::format::force_efxbn::*;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

fn reopen_target(bytes: &[u8], name: &str) -> EfxbnSummary {
    let directory = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("exvs_force_efxbn_test_{}", std::process::id()))
        });
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(format!("test_generated_{name}.efxbn"));
    fs::write(&path, bytes).unwrap();
    parse_efxbn_file(path.to_str().unwrap()).unwrap()
}

fn empty_profile() -> ForceEfxbnProfile {
    ForceEfxbnProfile {
        name: "synthetic_test_profile_not_native_parity".into(),
        node_rules: vec![],
        node_overrides: vec![],
        root_metadata: vec![],
        resource_prefix: "force_test".into(),
        texture_color_space: ForceTextureColorSpace::Linear,
        model_mapping: ForceBr3mMapping {
            color_order: ForceColorByteOrder::Rgba,
            uv_policy: ForceUvPolicy::Preserve,
            material_label: "force_test".into(),
        },
        fragment_variants: vec![],
        depth_functions: vec![],
        clockwise_cull_target: None,
        cull_native_evidence: None,
    }
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// A real serialized source tree with one group node and no resource/curve
/// pointers. The test profile explicitly authors its target interpretation.
fn synthetic_ibmb() -> Vec<u8> {
    let mut bytes = vec![0; 0x400];
    bytes[..4].copy_from_slice(b"IBMB");
    put_u32(&mut bytes, 4, 0x54);
    put_u32(&mut bytes, 8, 0x41);
    put_u32(&mut bytes, 0x58, 0x360);
    put_u32(&mut bytes, 0x5C, 0x3A0);
    put_u32(&mut bytes, 0x64, 0x300);
    bytes[0x360..0x3A0].fill(0xBA);
    for offset in [
        512, 520, 528, 120, 680, 696, 728, 744, 760, 776, 792, 808, 824,
    ] {
        bytes[offset..offset + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    }
    for offset in [
        416, 424, 432, 24, 584, 600, 632, 648, 664, 680, 696, 712, 728,
    ] {
        bytes[96 + offset..104 + offset].copy_from_slice(&u64::MAX.to_le_bytes());
    }
    bytes[0x3A8..0x3B0].copy_from_slice(&u64::MAX.to_le_bytes());
    put_u32(&mut bytes, 96 + 32, 30.0_f32.to_bits());
    bytes
}

#[test]
fn source_compiler_emits_real_target_and_reopens_it() {
    let source = synthetic_ibmb();
    let definition = parse_ibmb(&source).expect("actual serialized IBMB fixture");
    assert_eq!(definition.nodes.len(), 1);
    let mut profile = empty_profile();
    profile.node_rules.push(ForceNodeLoweringRule {
        source_kind: 0,
        target_kind: Some(ForceTargetKind::Emitter),
        disabled_target_kind: None,
        native_evidence: "synthetic fixture authorship; not a Force native mapping claim".into(),
        fields: vec![ForceFieldBinding {
            target: ForceTargetField::LifeTime,
            source: ForceScalarSource::NodeF32 { offset: 32 },
            scale: 1.0,
            bias: 0.0,
        }],
        constant_curves: vec![ForceConstantCurveBinding {
            target: ForceCurveSlot::ColorA,
            source: ForceScalarSource::Constant { value: 1.0 },
            scale: 1.0,
            bias: 0.0,
        }],
        curves: vec![],
        static_uv_bindings: vec![],
        emitter_expansion: None,
        texture_reference_field: None,
        model_reference_field: None,
        // A configured optional native string field may legitimately be null.
        secondary_texture_reference_field: Some(424),
        unsupported_features: vec![],
    });
    let result = convert_force_ibmb_to_efxbn(&source, "synthetic_force_emitter", &profile, &[])
        .expect("source compiler and target serialization");
    assert!(result.target_reopened);
    assert!(!result.runtime_parity_proven);
    assert_eq!((result.source_nodes, result.target_blocks), (1, 1));
    assert_eq!(
        result.node_lineage,
        vec![ForceEfxbnNodeLineage {
            source_node_index: 0,
            entry_block: Some(0),
            payload_block: Some(0),
        }]
    );
    assert!(result.emitter_links.is_empty());
    // Preserved successful pre-lineage output, not bytes regenerated as an
    // expected value by the implementation under test.
    assert_eq!(
        format!("{:x}", Sha256::digest(&result.efxbn)),
        "ac8ab59a39525840c201407ddeabd459ca7a5cb18f8b53cc6b912660e21149e0"
    );
    assert!(result.resource_files.is_empty());
    let reopened = reopen_target(&result.efxbn, "synthetic_force_emitter");
    assert_eq!(reopened.effect_count, 1);
    assert_eq!(reopened.effects[0].life_time_base, 30.0);

    profile.node_rules[0]
        .unsupported_features
        .push("unmapped native update".into());
    let failure = convert_force_ibmb_to_efxbn(&source, "incomplete", &profile, &[]).unwrap_err();
    assert!(failure
        .issues
        .iter()
        .any(|issue| issue.node_index == Some(0) && issue.feature == "unmapped native update"));
}

#[test]
fn native_node_expansion_preserves_descendant_particle_context() {
    let original = synthetic_ibmb();
    let mut source = vec![0; 0x700];
    source[..96].copy_from_slice(&original[..96]);
    source[96..0x360].copy_from_slice(&original[96..0x360]);
    source[0x360..0x660].copy_from_slice(&original[96..0x360]);
    source[0x660..0x6A0].fill(0xBA);
    put_u32(&mut source, 0x58, 0x660);
    put_u32(&mut source, 0x5C, 0x6A0);
    put_u32(&mut source, 96 + 8, 1);
    source[96 + 24..96 + 32].copy_from_slice(&0x20_u64.to_le_bytes());
    source[0x6A8..0x6B0].copy_from_slice(&u64::MAX.to_le_bytes());
    put_u32(&mut source, 0x360 + 32, 3.0_f32.to_bits());
    assert_eq!(parse_ibmb(&source).unwrap().nodes.len(), 2);
    let base = ForceNodeLoweringRule {
        source_kind: 0,
        target_kind: Some(ForceTargetKind::Null),
        disabled_target_kind: None,
        native_evidence: "synthetic expansion topology contract".into(),
        fields: vec![ForceFieldBinding {
            target: ForceTargetField::LifeTime,
            source: ForceScalarSource::NodeF32 { offset: 32 },
            scale: 1.0,
            bias: 0.0,
        }],
        constant_curves: vec![],
        curves: vec![],
        static_uv_bindings: vec![],
        emitter_expansion: None,
        texture_reference_field: None,
        model_reference_field: None,
        secondary_texture_reference_field: None,
        unsupported_features: vec![],
    };
    let mut expanded = base.clone();
    expanded.emitter_expansion = Some(ForceEmitterExpansionRule {
        native_evidence: "synthetic separate scheduler/particle fixture".into(),
        fields: vec![ForceFieldBinding {
            target: ForceTargetField::LifeTime,
            source: ForceScalarSource::Constant { value: 6.0 },
            scale: 1.0,
            bias: 0.0,
        }],
        constant_curves: vec![],
    });
    let mut profile = empty_profile();
    profile.node_rules.push(base);
    profile.node_overrides.push(ForceNodeLoweringOverride {
        source_node_index: 0,
        rule: expanded,
    });
    let converted =
        convert_force_ibmb_to_efxbn(&source, "source_expansion", &profile, &[]).unwrap();
    let target = reopen_target(&converted.efxbn, "source_expansion");
    assert_eq!((converted.source_nodes, converted.target_blocks), (2, 3));
    assert_eq!(
        converted.node_lineage,
        vec![
            ForceEfxbnNodeLineage {
                source_node_index: 0,
                entry_block: Some(0),
                payload_block: Some(1),
            },
            ForceEfxbnNodeLineage {
                source_node_index: 1,
                entry_block: Some(2),
                payload_block: Some(2),
            },
        ]
    );
    assert_eq!(
        converted.emitter_links,
        vec![ForceEfxbnEmitterLink {
            source_node_index: 0,
            emitter_block: 0,
            payload_block: 1,
        }]
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(&converted.efxbn)),
        "3d2c48e59f30363f76c4662dc992697514147e151918d33f57f938e6562745b0"
    );
    assert_eq!(target.effects[0].effect_type, efx::TYPE_EMITTER);
    assert_eq!(target.effects[0].child_index_array[0], 1);
    assert_eq!(target.effects[1].child_index_array[0], 2);
    assert_eq!(target.effects[2].level, 2);
    assert_eq!(target.effects[0].life_time_base, 6.0);
    assert_eq!(target.effects[2].life_time_base, 3.0);

    // An explicitly structural source ancestor stays visible in the lineage
    // without inventing a target block or shifting its descendant's source ID.
    let structural_root = &mut profile.node_overrides[0].rule;
    structural_root.target_kind = None;
    structural_root.fields.clear();
    structural_root.constant_curves.clear();
    structural_root.emitter_expansion = None;
    let omitted =
        convert_force_ibmb_to_efxbn(&source, "structural_omission", &profile, &[]).unwrap();
    assert_eq!(
        omitted.node_lineage,
        vec![
            ForceEfxbnNodeLineage {
                source_node_index: 0,
                entry_block: None,
                payload_block: None,
            },
            ForceEfxbnNodeLineage {
                source_node_index: 1,
                entry_block: Some(0),
                payload_block: Some(0),
            },
        ]
    );
    assert!(omitted.emitter_links.is_empty());
    assert_eq!(
        serde_json::to_value(&omitted.node_lineage).unwrap(),
        serde_json::json!([
            {"sourceNodeIndex": 0, "entryBlock": null, "payloadBlock": null},
            {"sourceNodeIndex": 1, "entryBlock": 0, "payloadBlock": 0},
        ])
    );
    let target = reopen_target(&omitted.efxbn, "structural_omission");
    assert_eq!(target.effect_count, 1);
    assert_eq!(target.effects[0].effect_type, efx::TYPE_NULL);
    assert_eq!(target.effects[0].level, 0);
    assert_eq!(target.effects[0].life_time_base, 3.0);
}

#[test]
fn target_forest_has_valid_child_levels_and_rejects_aliases() {
    let blocks = [Block::new(efx::TYPE_EMITTER), Block::new(efx::TYPE_NULL)];
    let bytes = build_target_efxbn("target_contract", &blocks, &[vec![1], vec![]], &[]).unwrap();
    let target = reopen_target(&bytes, "target_contract");
    assert_eq!(target.effect_count, 2);
    assert_eq!(target.effects[1].level, 1);
    assert_eq!(target.effects[0].child_index_array[0], 1);
    assert!(build_target_efxbn("cycle", &blocks, &[vec![1], vec![0]], &[]).is_err());
    assert!(build_target_efxbn("alias", &blocks, &[vec![1, 1], vec![]], &[]).is_err());
}

fn scalar_curve(interpolation: u32, start: f32, end: f32) -> ForceCurve {
    ForceCurve {
        node_index: 0,
        node_kind: 6,
        descriptor_offset: 1480,
        keys_span: ForceEffectSpan {
            offset: 0x400,
            length: 40,
        },
        data: ForceCurveData::Scalar {
            keys: vec![
                ForceScalarKey {
                    interpolation,
                    out_tangent: 0.0,
                    in_tangent: 0.0,
                    value: start,
                    time: 0.0,
                },
                ForceScalarKey {
                    interpolation,
                    out_tangent: 0.0,
                    in_tangent: 0.0,
                    value: end,
                    time: 1.0,
                },
            ],
        },
        random_amplitude: [0.0; 3],
        native_consumer: "synthetic numerical contract".into(),
        runtime_output_offset: Some(188),
        native_clock: "normalizedAgePlusPhase".into(),
        postprocess: "clampZeroOne".into(),
    }
}

fn curve_binding() -> ForceCurveBinding {
    ForceCurveBinding {
        descriptor_offset: 1480,
        component: 0,
        target: ForceCurveSlot::ColorA,
        clock: Some(ForceCurveClock::LifeRange {
            start: 0.0,
            end: 1.0,
        }),
        postprocess: None,
        value_scale: 1.0,
        value_bias: 0.0,
        policy: ForceCurveBakePolicy {
            maximum_absolute_error: 0.0,
            maximum_rms_error: 0.0,
            validation_samples: 513,
        },
    }
}

#[test]
fn curve_policy_proves_exact_constants_and_measures_hermite_approximation() {
    let constant = scalar_curve(1, 0.5, 0.5);
    let mut binding = curve_binding();
    let (_, exact) = bake_force_curve(&constant, &binding).unwrap();
    assert!(exact.exact_representation_proven);
    assert_eq!(exact.maximum_absolute_error, 0.0);
    assert_eq!(exact.target_samples, 16);

    let hermite = scalar_curve(2, 0.0, 1.0);
    assert!(bake_force_curve(&hermite, &binding).is_err());
    binding.policy.maximum_absolute_error = 0.05;
    binding.policy.maximum_rms_error = 0.05;
    let (_, approximate) = bake_force_curve(&hermite, &binding).unwrap();
    assert!(!approximate.exact_representation_proven);
    assert!(approximate.maximum_absolute_error > 0.0001);
    assert!(approximate.maximum_absolute_error < 0.05);
    assert!(approximate.rms_error > 0.0);
    assert_eq!(approximate.validation_samples, 513);

    binding.clock = None;
    assert!(bake_force_curve(&constant, &binding).is_err());
    binding.clock = Some(ForceCurveClock::Constant { time: 0.0 });
    binding.component = 1;
    assert!(bake_force_curve(&constant, &binding).is_err());
    binding.component = 0;
    let mut random = constant;
    random.random_amplitude[0] = 0.1;
    assert!(bake_force_curve(&random, &binding).is_err());
}

#[test]
fn duplicate_time_jumps_do_not_receive_an_exact_lut_proof() {
    let mut curve = scalar_curve(1, 0.0, 1.0);
    if let ForceCurveData::Scalar { keys } = &mut curve.data {
        keys.insert(
            1,
            ForceScalarKey {
                interpolation: 1,
                out_tangent: 0.0,
                in_tangent: 0.0,
                value: 1.0,
                time: 0.0,
            },
        );
    }
    curve.keys_span.length = 60;
    let mut binding = curve_binding();
    assert!(bake_force_curve(&curve, &binding).is_err());
    binding.policy.maximum_absolute_error = 1.0;
    binding.policy.maximum_rms_error = 1.0;
    let (_, report) = bake_force_curve(&curve, &binding).unwrap();
    assert!(!report.exact_representation_proven);
    assert!(report.maximum_absolute_error > 0.0);

    // Redundant equal-valued keys keep the native equal-time support and a
    // genuinely constant function remains exactly representable.
    if let ForceCurveData::Scalar { keys } = &mut curve.data {
        for key in keys {
            key.value = 0.5;
        }
    }
    binding.policy.maximum_absolute_error = 0.0;
    binding.policy.maximum_rms_error = 0.0;
    let (_, report) = bake_force_curve(&curve, &binding).unwrap();
    assert!(report.exact_representation_proven);
    assert_eq!(report.maximum_absolute_error, 0.0);
}

#[test]
fn approximate_grid_alignment_cannot_hide_a_one_ulp_pulse_in_exact_mode() {
    let grid = (1.0_f32 / 15.0).to_bits();
    let times = [
        0.0,
        f32::from_bits(grid + 1),
        f32::from_bits(grid + 2),
        f32::from_bits(grid + 3),
        1.0,
    ];
    let mut curve = scalar_curve(1, 0.0, 0.0);
    curve.data = ForceCurveData::Scalar {
        keys: times
            .into_iter()
            .zip([0.0, 0.0, 1.0, 0.0, 0.0])
            .map(|(time, value)| ForceScalarKey {
                interpolation: 1,
                out_tangent: 0.0,
                in_tangent: 0.0,
                value,
                time,
            })
            .collect(),
    };
    curve.keys_span.length = 100;
    let mut binding = curve_binding();
    assert_eq!(
        evaluate_force_curve(
            &curve,
            &ForceCurveEvaluationContext {
                // A sub-epsilon interval snaps t to0, so the following key's
                // sample observes the previous peak value.
                time: times[3],
                file_address: 0,
                particle_address: 0
            }
        )
        .unwrap()[0],
        1.0
    );
    assert!(bake_force_curve(&curve, &binding).is_err());

    // Finite sampled error remains an approximation metric. Its zero value
    // must not be promoted into a continuous-domain representability proof.
    binding.policy.maximum_absolute_error = 1.0;
    binding.policy.maximum_rms_error = 1.0;
    let (_, report) = bake_force_curve(&curve, &binding).unwrap();
    assert_eq!(report.maximum_absolute_error, 0.0);
    assert!(!report.exact_representation_proven);
}

#[test]
fn native_sub_epsilon_intervals_are_not_a_continuous_linear_lut_proof() {
    let mut curve = scalar_curve(1, 0.0, 1.0);
    if let ForceCurveData::Scalar { keys } = &mut curve.data {
        keys[1].time = 2.0e-7;
    }
    let mut binding = curve_binding();
    binding.clock = Some(ForceCurveClock::LifeRange {
        start: 0.0,
        end: 2.0e-7,
    });
    binding.policy.maximum_absolute_error = 1.0;
    binding.policy.maximum_rms_error = 1.0;
    let (_, report) = bake_force_curve(&curve, &binding).unwrap();
    assert!(!report.exact_representation_proven);
    assert!(report.maximum_absolute_error > 0.0);
}

#[test]
fn one_frame_uv_rectangles_preserve_deterministic_mirrors_and_reject_rng() {
    let mut track = ForceFlipbook {
        node_index: 3,
        node_kind: 6,
        descriptor_offset: 1968,
        loop_flag: 1,
        random_frame: false,
        base_duration: 1,
        initial_random_window: 0,
        stored_total_duration_units: 1,
        mirror_modes: [1, 0],
        frames: vec![ForceFlipbookFrame {
            record: ForceEffectSpan {
                offset: 0x400,
                length: 20,
            },
            duration_units: 1,
            coordinate_values: [0.5, 0.25, 0.25, 0.5],
            raw_words: [0; 5],
        }],
        native_evidence: "synthetic UV fixture".into(),
    };
    let binding = ForceStaticUvBinding {
        descriptor_offset: 1968,
        texture_pass: 0,
        normalized_base_corners: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        native_evidence: "test-authored corner order; not a native target order claim".into(),
    };
    let report = bake_force_static_uv(&track, &binding, 128, 64).unwrap();
    assert_eq!(report.source_offset, [0.75, 0.25]);
    assert_eq!(report.source_scale, [-0.25, 0.5]);
    assert_eq!(
        report.target_pixel_corners,
        [[96.0, 16.0], [64.0, 16.0], [64.0, 48.0], [96.0, 48.0]]
    );
    track.mirror_modes[0] = 2;
    assert!(bake_force_static_uv(&track, &binding, 128, 64).is_err());
    track.mirror_modes[0] = 0;
    track.random_frame = true;
    assert!(bake_force_static_uv(&track, &binding, 128, 64).is_err());
}

#[test]
fn actual_source_incomplete_profile_reports_every_node_without_false_conversion() {
    let root = std::env::var_os("FORCE_NZ_SOURCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包"));
    let path = root.join("data_01.00/files/85pack/chr/pack_chr_80boss_39nzng_1.fhm");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required Force fixture absent: {}",
            path.display()
        );
        eprintln!("Force external fixture absent; source semantic rejection fixture skipped");
        return;
    }
    let source = fs::read(&path).unwrap();
    let archive = ForceArchive::parse(&source).unwrap();
    let index = parse_eidx(archive.member_bytes(&[9, 0]).unwrap()).unwrap();
    let resources = catalog_from_pack(&archive, &[9], None).unwrap();
    let mut records = Vec::new();
    let mut total_nodes = 0usize;
    for effect in &index.effects {
        let bytes = archive
            .member_bytes(&[9, effect.child_index as usize])
            .unwrap();
        let parsed = parse_ibmb(bytes).unwrap();
        total_nodes += parsed.nodes.len();
        let failure = convert_force_ibmb_to_efxbn(
            bytes,
            &format!("source_{:08X}", effect.name_crc32),
            &empty_profile(),
            &resources,
        )
        .unwrap_err();
        for node in &parsed.nodes {
            assert!(
                failure
                    .issues
                    .iter()
                    .any(|issue| issue.node_index == Some(node.index)
                        && issue.node_kind == Some(node.kind)
                        && issue.feature == "source node kind has no native lowering rule"),
                "Missing per-node coverage for source child {} node {}",
                effect.child_index,
                node.index
            );
        }
        records.push(serde_json::json!({
            "sourceChild": effect.child_index, "sourceNameCrc32": format!("{:08X}", effect.name_crc32),
            "sourceNodes": parsed.nodes.len(), "converted": false, "issues": failure.issues,
        }));
    }
    assert_eq!(
        index.effects.len(),
        43,
        "external NZ regression fixture count"
    );
    assert_eq!(total_nodes, 320, "external NZ regression node count");
    let report = serde_json::json!({
        "schema": 1, "purpose": "strict incomplete-profile rejection coverage, not conversion success",
        "effectsInspected": records.len(), "nodesInspected": total_nodes,
        "effectsConverted": 0, "runtimeParityProven": false, "effects": records,
    });
    if let Some(output) = std::env::var_os("FORCE_EFXBN_COVERAGE_REPORT") {
        fs::write(
            PathBuf::from(output),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
    }
    eprintln!(
        "Force EFXBN strict rejection coverage: {} effects, {total_nodes} nodes, 0 converted",
        index.effects.len()
    );
}
