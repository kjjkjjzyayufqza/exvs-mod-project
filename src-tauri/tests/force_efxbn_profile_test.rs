//! Native source plans and strict target gates. Game fixtures remain external.

use app_lib::format::force_container::ForceArchive;
use app_lib::format::force_effect::{parse_eidx, parse_ibmb};
use app_lib::format::force_effect_color::{
    initialize_force_color, ForceColorCpuControls, ForceColorInitializationDefinition,
};
use app_lib::format::force_effect_curve::{parse_ibmb_curves, ForceCurveRandomization};
use app_lib::format::force_effect_lifecycle::{step_force_root_fade, ForceRootFadeState};
use app_lib::format::force_effect_resources::{
    catalog_from_pack, resource_target_stem, ForceBr3mMapping, ForceColorByteOrder,
    ForceTextureColorSpace, ForceUvPolicy,
};
use app_lib::format::force_effect_rng::reset_force_effect_rng;
use app_lib::format::force_efxbn::{
    bake_force_curve_with_randomization, convert_force_ibmb_to_efxbn,
    convert_force_ibmb_to_vs2_efxbn, ForceCurveBakePolicy, ForceCurveBinding, ForceCurveClock,
    ForceCurveSlot, ForceEfxbnProfile, ForceRootMetadataRule, ForceScalarSource, ForceTargetField,
    ForceTargetKind,
};
use app_lib::format::force_efxbn_profile::{
    derive_force54_profile, derive_force54_vs2_compatibility_profile, force54_root_fade_settings,
    parse_force54_native_plan, Force54NodeRuntimeRole, Force54TargetOperationPolicy,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

fn source_root() -> Option<PathBuf> {
    let root = std::env::var_os("FORCE_NZ_SOURCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包"));
    if root.is_dir() {
        Some(root)
    } else {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required Force fixture root absent: {}",
            root.display()
        );
        eprintln!("External Force fixture root absent; native source-plan tests skipped");
        None
    }
}

fn archive(root: &std::path::Path, version: &str) -> ForceArchive {
    let path = root
        .join(version)
        .join("files/85pack/chr/pack_chr_80boss_39nzng_1.fhm");
    ForceArchive::parse(&fs::read(path).expect("external source archive")).unwrap()
}

fn policies() -> (ForceEfxbnProfile, Force54TargetOperationPolicy) {
    (
        ForceEfxbnProfile {
            name: "source_profile_regression_not_target_parity".into(),
            node_rules: vec![],
            node_overrides: vec![],
            root_metadata: vec![],
            resource_prefix: "force_profile_test".into(),
            texture_color_space: ForceTextureColorSpace::Linear,
            model_mapping: ForceBr3mMapping {
                color_order: ForceColorByteOrder::Rgba,
                uv_policy: ForceUvPolicy::Preserve,
                material_label: "test".into(),
            },
            fragment_variants: vec![],
            depth_functions: vec![],
            clockwise_cull_target: None,
            cull_native_evidence: None,
        },
        Force54TargetOperationPolicy {
            time_scale: 1.0,
            position_scale: 1.0,
            scale_evidence: "test-authored scale; no target native-equivalence assertion".into(),
            emitter_action_flags: 0,
            emitter_delete_settings: 0,
            particle_action_flags: 0,
            particle_delete_settings: 1,
            wrapped_particle_action_flags: None,
            lifecycle_evidence: "test-authored policy; strict semantic gates remain".into(),
        },
    )
}

#[test]
fn actual_all_effects_export_with_existing_vs2_operations_and_record_adaptations() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.03");
    let index = parse_eidx(archive.member_bytes(&[9, 0]).unwrap()).unwrap();
    let mut resources = catalog_from_pack(&archive, &[9], None).unwrap();
    let common_path = root.join("bmsln/_fhmlist/00common.fhm");
    let common = ForceArchive::parse(&fs::read(&common_path).unwrap()).unwrap();
    let sidecar = fs::read_to_string(common_path.with_extension("fhm.txt")).unwrap();
    resources.extend(catalog_from_pack(&common, &[], Some(&sidecar)).unwrap());
    let (mut target, mut operations) = policies();
    target.name = "force54-ordinary-ob".into();
    target.resource_prefix = "force_fx".into();
    target.model_mapping.material_label = "effect_lambert".into();
    operations.time_scale = 1.0;
    operations.scale_evidence = "Shared developer candidate policy: one authored source-frame unit maps to one ordinary VS2 target frame, matching motion export. Force wrapper delta2 alone does not establish wall-frequency conversion; duration and spatial calibration require game observation".into();
    operations.wrapped_particle_action_flags = Some(1);
    operations.lifecycle_evidence = "Use existing VS2 emitter, ACTION_LOOP and lifetime/delete fields; root fades and seed/distribution parity remain unproven".into();
    let mut files = std::collections::BTreeMap::<String, Vec<u8>>::new();
    let mut effects = Vec::new();
    for effect in &index.effects {
        let bytes = archive
            .member_bytes(&[9, effect.child_index as usize])
            .unwrap();
        let derived =
            derive_force54_vs2_compatibility_profile(bytes, &target, &operations).unwrap();
        assert!(!derived.fully_lowered && !derived.source.target_parity_proven);
        // The compatibility profile retains unresolved source operations: it
        // must never accidentally make the strict converter approve them.
        assert!(
            convert_force_ibmb_to_efxbn(bytes, "strict_control", &derived.profile, &resources)
                .is_err()
        );
        let name = format!("force_effect_{:03}", effect.child_index);
        let result = convert_force_ibmb_to_vs2_efxbn(bytes, &name, &derived.profile, &resources)
            .unwrap_or_else(|error| panic!("source effect{}: {error}", effect.child_index));
        assert!(result.target_reopened && !result.runtime_parity_proven);
        assert!(!result.compatibility_adaptations.is_empty());
        assert!(result.target_blocks > 0);
        let target_file = format!("efxbn/{name}.efxbn");
        let resource_files = result
            .resource_files
            .iter()
            .map(|f| f.relative_path.clone())
            .collect::<Vec<_>>();
        effects.push(serde_json::json!({
            "sourceChild":effect.child_index,"sourceSha256":format!("{:x}",Sha256::digest(bytes)),
            "targetFile":target_file,"targetSha256":format!("{:x}",Sha256::digest(&result.efxbn)),
            "sourceNodes":result.source_nodes,"targetBlocks":result.target_blocks,
            "nodeLineage":result.node_lineage,"emitterLinks":result.emitter_links,
            "curveReports":result.curve_reports,"adaptations":result.compatibility_adaptations,
            "unreferencedSourcePaths":result.unreferenced_source_paths,"resourceFiles":resource_files,
            "targetReopened":true,"runtimeParityProven":false
        }));
        files.insert(target_file, result.efxbn);
        for file in result.resource_files {
            if let Some(previous) = files.get(&file.relative_path) {
                assert_eq!(previous, &file.bytes, "resource namespace collision");
            } else {
                files.insert(file.relative_path, file.bytes);
            }
        }
    }
    assert_eq!(effects.len(), 43);
    let catalog = resources.iter().map(|resource| serde_json::json!({
        "namespace":resource.namespace,"sourceStem":resource.stem,"sourceFilename":resource.filename,
        "kind":resource.kind,"targetStem":resource_target_stem(resource,&target.resource_prefix).unwrap()
    })).collect::<Vec<_>>();
    let manifest = serde_json::json!({
        "schema":"force54-ordinary-vs2-effect-candidate-v1","effectsConverted":effects.len(),
        "sourceVersion":"data_01.03","targetReopened":true,"runtimeParityProven":false,
        "customShadersGenerated":false,"timeScale":operations.time_scale,"positionScale":operations.position_scale,
        "uniqueOutputFiles":files.len(),"effects":effects,"resourceCatalog":catalog
    });
    if let Some(output) = std::env::var_os("FORCE_EFFECT_OUTPUT_DIR") {
        let output = PathBuf::from(output);
        let allowed = std::path::Path::new("E:/XB/force_test/candidates")
            .canonicalize()
            .unwrap();
        let parent = output
            .parent()
            .expect("candidate run parent")
            .canonicalize()
            .unwrap();
        assert!(
            parent.starts_with(&allowed),
            "effect output must be inside a force_test candidate run"
        );
        assert!(
            !output.exists(),
            "effect export output must be a fresh directory"
        );
        fs::create_dir_all(&output).unwrap();
        for (relative, bytes) in &files {
            let path = output.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        fs::write(
            output.join("effects-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
    }
    eprintln!("Ordinary VS2 compatibility export:43 source effects,{} unique target/resource files; source/runtime parity remains false",files.len());
}

#[test]
fn actual_structural_roots_match_native_dispatch_and_keep_runtime_and_effect_gates() {
    let Some(root) = source_root() else {
        return;
    };
    let evidence = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let oracle_bytes = fs::read(evidence.join("group0-native-sentinel-oracle.json")).unwrap();
    let oracle: serde_json::Value = serde_json::from_slice(&oracle_bytes).unwrap();
    assert_eq!(oracle["schema"], "force-root-sentinel-arm-dispatch-v1");
    assert_eq!(oracle["status"], "PASS");
    assert_eq!(oracle["actualCases"], 86);
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 258);
    assert_eq!(oracle["scope"]["childBodiesExecuted"], false);
    assert_eq!(oracle["scope"]["nativeRelocationLoaderExecuted"], false);
    assert_eq!(
        oracle["sourceImageSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    let (target, operations) = policies();
    let (mut roots, mut groups, mut models, mut raw_bytes, mut no_group_effects) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut versions = Vec::new();
    for version in ["data_01.00", "data_01.03"] {
        let archive = archive(&root, version);
        let index = parse_eidx(archive.member_bytes(&[9, 0]).unwrap()).unwrap();
        let (mut version_roots, mut version_groups, mut version_no_groups) = (0, 0, 0);
        for effect in &index.effects {
            let bytes = archive
                .member_bytes(&[9, effect.child_index as usize])
                .unwrap();
            let native = oracle["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| {
                    case["sourceVersion"] == version
                        && case["sourceChild"].as_u64() == Some(u64::from(effect.child_index))
                        && case["variant"] == "actual"
                })
                .unwrap();
            assert_eq!(
                native["sourceIbmbSha256"].as_str().unwrap(),
                format!("{:x}", Sha256::digest(bytes))
            );
            let derived = derive_force54_profile(bytes, &target, &operations).unwrap();
            let plan = &derived.source;
            let sentinel = &plan.nodes[0];
            assert_eq!(
                sentinel.runtime_role,
                Force54NodeRuntimeRole::StructuralRoot
            );
            assert_eq!(
                (
                    sentinel.node_kind,
                    sentinel.parent,
                    sentinel.source_record.offset
                ),
                (0, None, 96)
            );
            let record = sentinel.structural_source_record.as_ref().unwrap();
            assert_eq!(
                record.as_slice(),
                &bytes[96..96 + sentinel.source_record.length]
            );
            assert!(sentinel.schedule.is_none());
            assert!(sentinel.particle_lifetime.is_none());
            assert!(sentinel.model_properties.is_none());
            assert!(sentinel.curves.is_empty());
            assert!(sentinel.unexecuted_source_curves.is_empty());
            assert!(sentinel.target_requirements.is_empty());
            assert_eq!(plan.curve_census.unexecuted_structural, 0);
            let native_children: Vec<_> = native["runtimeDefinitionOffsets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|offset| offset.as_u64().unwrap() as usize)
                .collect();
            let parsed_children: Vec<_> = plan
                .nodes
                .iter()
                .filter(|node| node.parent == Some(0))
                .map(|node| node.source_record.offset)
                .collect();
            assert_eq!(native_children, parsed_children);
            assert!(!native_children.contains(&96));
            for read in native["nativeRootReads"].as_array().unwrap() {
                assert!(matches!(read["offset"].as_u64(), Some(16 | 24)));
                assert_eq!(read["size"], 4);
            }
            let rule = &derived.profile.node_overrides[0].rule;
            assert!(rule.target_kind.is_none());
            assert!(rule.disabled_target_kind.is_none());
            assert!(
                rule.fields.is_empty() && rule.curves.is_empty() && rule.constant_curves.is_empty()
            );
            assert!(rule.static_uv_bindings.is_empty() && rule.emitter_expansion.is_none());
            assert!(rule.model_reference_field.is_none() && rule.texture_reference_field.is_none());
            assert!(rule.native_evidence.contains("8133D4EA"));
            assert!(!rule
                .unsupported_features
                .iter()
                .any(|feature| feature.contains("Native group transform")));
            for required in [
                "Ordered root runtime",
                "header+80 engine lifetime",
                "Source/target update cadence",
            ] {
                assert!(
                    rule.unsupported_features
                        .iter()
                        .any(|feature| feature.contains(required)),
                    "{required}"
                );
            }
            assert!(plan.root_settings.is_some());
            assert!(
                !plan.target_parity_proven && !plan.native_plan_complete && !derived.fully_lowered
            );
            let actual_header = u32::from_le_bytes(bytes[80..84].try_into().unwrap());
            assert_eq!(plan.engine_lifetime.header_word_80, actual_header);
            assert_eq!(
                plan.engine_lifetime.runtime_word_104,
                actual_header.wrapping_mul(10_000)
            );
            assert_eq!(
                native["engineLifetimeFixedTicks"].as_u64(),
                Some(u64::from(plan.engine_lifetime.runtime_word_104))
            );
            let mut effect_groups = 0;
            for node in plan.nodes.iter().skip(1) {
                assert_eq!(node.runtime_role, Force54NodeRuntimeRole::Runtime);
                assert!(
                    node.structural_source_record.is_none()
                        && node.unexecuted_source_curves.is_empty()
                );
                if node.node_kind == 0 {
                    effect_groups += 1;
                    assert!(node.parent.is_some() && node.source_record.offset > 96);
                    assert!(node.schedule.is_some() && node.particle_lifetime.is_some());
                    let rule = &derived.profile.node_overrides[node.node_index].rule;
                    assert!(matches!(rule.target_kind, Some(ForceTargetKind::Null)));
                    assert!(rule.emitter_expansion.is_some());
                    assert!(rule
                        .unsupported_features
                        .iter()
                        .any(|feature| feature.contains("Native group transform/property")));
                }
                models += usize::from(node.node_kind == 6);
            }
            let failure = convert_force_ibmb_to_efxbn(
                bytes,
                "structural_root_still_strict",
                &derived.profile,
                &[],
            )
            .unwrap_err();
            assert!(failure
                .issues
                .iter()
                .any(|issue| issue.feature.contains("Ordered root runtime")));
            assert!(failure
                .issues
                .iter()
                .any(|issue| issue.feature.contains("header+80 engine lifetime")));
            roots += 1;
            raw_bytes += record.len();
            groups += effect_groups;
            no_group_effects += usize::from(effect_groups == 0);
            version_roots += 1;
            version_groups += effect_groups;
            version_no_groups += usize::from(effect_groups == 0);
        }
        assert_eq!(
            (version_roots, version_groups, version_no_groups),
            (43, 96, 15)
        );
        versions.push(
            serde_json::json!({"sourceVersion":version,"structuralRoots":version_roots,
            "runtimeGroups":version_groups,"effectsWithoutRuntimeGroup":version_no_groups}),
        );
    }
    assert_eq!(
        (roots, groups, models, raw_bytes, no_group_effects),
        (86, 192, 344, 66048, 30)
    );
    if let Some(output) = std::env::var_os("FORCE_STRUCTURAL_ROOT_PROFILE_REPORT") {
        fs::write(
            PathBuf::from(output),
            serde_json::to_vec_pretty(&serde_json::json!({
                "schema":"force-structural-root-profile-regression-v1","status":"PASS",
                "nativeOracleSha256":format!("{:x}",Sha256::digest(&oracle_bytes)),
                "structuralRoots":roots,"runtimeGroups":groups,"runtimeModels":models,
                "retainedRootRecordBytes":raw_bytes,"effectsWithoutRuntimeGroup":no_group_effects,
                "versions":versions,"completeEffectsAccepted":0,"gameRun":false,"deviceRun":false
            }))
            .unwrap(),
        )
        .unwrap();
    }
    eprintln!("structural root profile:86 roots;192 runtime Groups;344 Models;66048 raw root bytes;effect-wide gates retained;0 complete effects");
}

#[test]
fn unused_root_scalars_do_not_become_runtime_properties_but_nested_groups_stay_strict() {
    let Some(root) = source_root() else {
        return;
    };
    let (target, operations) = policies();
    let (mut mutations, mut nested_controls) = (0, 0);
    for version in ["data_01.00", "data_01.03"] {
        let archive = archive(&root, version);
        let index = parse_eidx(archive.member_bytes(&[9, 0]).unwrap()).unwrap();
        let mut checked_nested = false;
        for effect in &index.effects {
            let original = archive
                .member_bytes(&[9, effect.child_index as usize])
                .unwrap();
            let baseline = derive_force54_profile(original, &target, &operations).unwrap();
            let mut source = original.to_vec();
            // Preserve serialized pointers/counts. These fields would fail or
            // change Group schedule/lifetime evaluation if the sentinel ran.
            for (offset, value) in [
                (456, i32::MIN as u32),
                (460, u32::MAX),
                (464, i32::MIN as u32),
                (468, u32::MAX),
                (480, 0),
                (484, u32::MAX),
                (504, u32::MAX),
                (508, u32::MAX),
                (512, u32::MAX),
                (516, u32::MAX),
                (528, 0x7FC01234),
                (564, u32::MAX),
                (568, u32::MAX),
            ] {
                source[96 + offset..100 + offset].copy_from_slice(&value.to_le_bytes());
            }
            let mutated = derive_force54_profile(&source, &target, &operations).unwrap();
            let sentinel = &mutated.source.nodes[0];
            assert_eq!(
                sentinel.runtime_role,
                Force54NodeRuntimeRole::StructuralRoot
            );
            assert!(sentinel.schedule.is_none() && sentinel.particle_lifetime.is_none());
            assert_eq!(
                sentinel
                    .structural_source_record
                    .as_ref()
                    .unwrap()
                    .as_slice(),
                &source[96..96 + sentinel.source_record.length]
            );
            assert_eq!(
                serde_json::to_value(&mutated.source.nodes[1..]).unwrap(),
                serde_json::to_value(&baseline.source.nodes[1..]).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&mutated.source.root_settings).unwrap(),
                serde_json::to_value(&baseline.source.root_settings).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&mutated.source.engine_lifetime).unwrap(),
                serde_json::to_value(&baseline.source.engine_lifetime).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&mutated.profile).unwrap(),
                serde_json::to_value(&baseline.profile).unwrap()
            );
            assert!(!mutated.fully_lowered);
            mutations += 1;
            if !checked_nested {
                if let Some(group) = baseline
                    .source
                    .nodes
                    .iter()
                    .find(|node| node.node_kind == 0 && node.parent.is_some())
                {
                    let mut invalid_runtime = original.to_vec();
                    let at = group.source_record.offset + 528;
                    invalid_runtime[at..at + 4].copy_from_slice(&0x7FC01234u32.to_le_bytes());
                    assert!(parse_force54_native_plan(&invalid_runtime)
                        .unwrap_err()
                        .contains("Nonfinite Force54"));
                    checked_nested = true;
                    nested_controls += 1;
                }
            }
        }
        assert!(checked_nested);
    }
    assert_eq!((mutations, nested_controls), (86, 2));
    eprintln!("structural root controls:86 valid scalar-poisoned roots;2 nested Group nonfinite rejections");
}

#[test]
fn native_root_entry_validation_and_engine_metadata_are_independent_of_sentinel_payload() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let original = archive.member_bytes(&[9, 14]).unwrap();
    let definition = parse_ibmb(original).unwrap();
    let (target, operations) = policies();
    // A parser-valid padded kind17 root is not the proved kind0 entry schema.
    let mut wrong_root = original.to_vec();
    wrong_root[96..100].copy_from_slice(&17u32.to_le_bytes());
    for offset in [48, 56, 64] {
        wrong_root[96 + offset..104 + offset].copy_from_slice(&u64::MAX.to_le_bytes());
    }
    assert_eq!(parse_ibmb(&wrong_root).unwrap().nodes[0].kind, 17);
    assert!(parse_force54_native_plan(&wrong_root)
        .unwrap_err()
        .contains("one kind0 structural root at file+96"));
    let mut wrong_version = original.to_vec();
    wrong_version[4..8].copy_from_slice(&0x53u32.to_le_bytes());
    assert!(parse_force54_native_plan(&wrong_version)
        .unwrap_err()
        .contains("Unsupported IBMB profile"));
    let mut relocated = original.to_vec();
    relocated[9] |= 1;
    assert!(parse_force54_native_plan(&relocated)
        .unwrap_err()
        .contains("relocated runtime pointers"));

    let mut header_lifetime = original.to_vec();
    header_lifetime[80..84].copy_from_slice(&7u32.to_le_bytes());
    let changed = derive_force54_profile(&header_lifetime, &target, &operations).unwrap();
    assert_eq!(changed.source.engine_lifetime.header_word_80, 7);
    assert_eq!(changed.source.engine_lifetime.runtime_word_104, 70000);
    assert_eq!(
        changed.source.nodes[0].runtime_role,
        Force54NodeRuntimeRole::StructuralRoot
    );
    assert!(changed.profile.node_overrides[0]
        .rule
        .unsupported_features
        .iter()
        .any(|f| f.contains("header+80 engine lifetime")));

    let mut root_settings = original.to_vec();
    for (index, value) in [
        (5, 0u32),
        (6, 19u32),
        (7, 1u32),
        (8, 1u32),
        (9, 0u32),
        (10, 1u32),
    ] {
        let at = definition.root_parameters.entries[index].entry.offset + 16;
        root_settings[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    let changed = derive_force54_profile(&root_settings, &target, &operations).unwrap();
    let settings = changed.source.root_settings.as_ref().unwrap();
    assert!(!settings.fade_enabled);
    assert_eq!(settings.fade_duration, 10);
    assert!(settings.alpha_fade);
    assert_eq!(settings.scale_fade, [true, false, true]);
    assert_eq!(
        changed.source.nodes[0].runtime_role,
        Force54NodeRuntimeRole::StructuralRoot
    );
    assert!(changed.profile.node_overrides[0].rule.target_kind.is_none());
    assert!(!changed.fully_lowered);

    let mut missing_settings = original.to_vec();
    let count_at = definition.root_parameters.header.offset;
    missing_settings[count_at..count_at + 4].copy_from_slice(&10u32.to_le_bytes());
    let missing = derive_force54_profile(&missing_settings, &target, &operations).unwrap();
    assert!(missing.source.root_settings.is_none());
    assert!(missing.profile.node_overrides[0]
        .rule
        .unsupported_features
        .iter()
        .any(|f| f.contains("requires exactly 11 entries")));
    let failure = convert_force_ibmb_to_efxbn(
        &missing_settings,
        "missing_root_still_rejected",
        &missing.profile,
        &[],
    )
    .unwrap_err();
    assert!(failure
        .issues
        .iter()
        .any(|issue| issue.feature.contains("requires exactly 11 entries")));

    let mut metadata_policy = target;
    metadata_policy.root_metadata.push(ForceRootMetadataRule {
        parameter_index: 0,
        native_evidence: "negative control: root runtime settings cannot become unused metadata"
            .into(),
    });
    assert!(
        derive_force54_profile(original, &metadata_policy, &operations)
            .unwrap_err()
            .contains("cannot be accepted as metadata")
    );
    eprintln!("structural root entry controls:3 invalid-entry rejections;header80 and ordered fade retained;missing-schema and metadata bypass rejected");
}

#[test]
fn all_actual_source_plans_preserve_activation_clocks_randomization_and_census() {
    let Some(root) = source_root() else {
        return;
    };
    let mut versions = Vec::new();
    for version in ["data_01.00", "data_01.03"] {
        let archive = archive(&root, version);
        let index = parse_eidx(archive.member_bytes(&[9, 0]).unwrap()).unwrap();
        let mut effects = Vec::new();
        let (mut nodes, mut curves, mut keys, mut active, mut inactive) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut shared_positive = 0usize;
        for effect in &index.effects {
            let bytes = archive
                .member_bytes(&[9, effect.child_index as usize])
                .unwrap();
            let plan = parse_force54_native_plan(bytes).unwrap();
            assert_eq!(plan.initialization_flags, [false, false]);
            assert_eq!(plan.normal_wrapper_clock.delta_per_invocation, 2.0);
            assert_eq!(plan.normal_wrapper_clock.scale, 1.0);
            assert!(!plan.normal_wrapper_clock.wall_frequency_proven);
            assert!(!plan.target_parity_proven);
            assert_eq!(
                plan.root_settings.as_ref().unwrap().source_parameter_count,
                11
            );
            for node in &plan.nodes {
                if let Some(model) = &node.model_properties {
                    assert_eq!(model.alpha_random_phase_window, 0);
                }
                for curve in &node.curves {
                    if curve.activation.active == Some(false) {
                        // Inactive arrays retain source identity without requiring
                        // a target channel, native clock or selected callback.
                        continue;
                    }
                    assert_eq!(curve.activation.active, Some(true));
                    assert!(curve.randomization.is_some());
                    assert!(curve.update.is_some());
                    let update = curve.update.as_ref().unwrap();
                    assert_eq!(update.initialization_flags, [false, false]);
                    assert!(update
                        .clock
                        .as_ref()
                        .is_some_and(|clock| !clock.zero_until_one_tick));
                }
            }
            nodes += plan.nodes.len();
            curves += plan.curve_census.curves;
            keys += plan.curve_census.keys;
            active += plan.curve_census.active;
            inactive += plan.curve_census.inactive;
            shared_positive += plan.curve_census.active_shared_positive;
            assert_eq!(plan.curve_census.activation_unknown, 0);
            assert_eq!(plan.curve_census.active_randomization_unknown, 0);
            assert_eq!(plan.curve_census.active_update_unknown, 0);
            assert_eq!(plan.curve_census.active_clock_gated, 0);
            effects.push(serde_json::json!({"sourceChild":effect.child_index,"plan":plan}));
        }
        // Corpus-specific regression expectations do not drive production code.
        assert_eq!((index.effects.len(), nodes), (43, 320));
        assert_eq!((curves, keys, active, inactive), (352, 967, 296, 56));
        assert!(shared_positive > 0);
        versions.push(
            serde_json::json!({"sourceVersion":version,"sourceEffects":index.effects.len(),
            "nodes":nodes,"curves":curves,"keys":keys,"active":active,"inactive":inactive,
            "sharedPositiveActive":shared_positive,"effectsConverted":0,"effects":effects}),
        );
    }
    if let Some(output) = std::env::var_os("FORCE_EFXBN_PROFILE_REPORT") {
        let report = serde_json::json!({"schema":1,"purpose":"native source operation plans; not target conversion or runtime parity",
            "effectsConverted":0,"runtimeParityProven":false,"versions":versions});
        fs::write(
            PathBuf::from(output),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn actual_lifetime_schedule_and_ordered_root_values_populate_strict_profile() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let bytes = archive.member_bytes(&[9, 14]).unwrap();
    let (target, operations) = policies();
    let derived = derive_force54_profile(bytes, &target, &operations).unwrap();
    let root = derived.source.root_settings.as_ref().unwrap();
    assert_eq!(root.runtime_words_232_248[1], 30.0_f32.to_bits());
    assert!(root.fade_enabled);
    assert_eq!(root.fade_duration, 23);
    assert_eq!(root.scale_fade, [false; 3]);
    let model = &derived.source.nodes[1];
    let life = model.particle_lifetime.as_ref().unwrap();
    assert_eq!(
        (life.center, life.random_half_width, life.wrap_age),
        (42, 3, false)
    );
    let schedule = model.schedule.as_ref().unwrap();
    assert_eq!(
        (
            schedule.delay,
            schedule.burst_duration,
            schedule.burst_limit_raw
        ),
        (0, 6, 1)
    );
    assert_eq!(
        (schedule.particles_per_emission, schedule.interval),
        (1, 6.0)
    );
    assert_eq!(derived.profile.node_overrides.len(), 2);
    assert!(derived.profile.node_overrides[0].rule.target_kind.is_none());
    assert!(derived.profile.node_overrides[0]
        .rule
        .emitter_expansion
        .is_none());
    assert!(derived.profile.node_overrides[1]
        .rule
        .emitter_expansion
        .is_some());
    assert!(!derived.fully_lowered);
    let failure =
        convert_force_ibmb_to_efxbn(bytes, "strict_native_profile", &derived.profile, &[])
            .unwrap_err();
    assert!(failure
        .issues
        .iter()
        .any(|issue| issue.feature.contains("Ordered root runtime")));
    assert!(failure.issues.iter().any(|issue| issue
        .feature
        .contains("fixed-point/random particle lifetime")));
    assert!(!failure
        .issues
        .iter()
        .any(|issue| issue.feature == "source node kind has no native lowering rule"));

    // The actual minimum beam graph has selected dynamic rotation despite a
    // zero initial angle: its authored Z velocity is 33 source degrees/unit.
    // Native 81425718 consumes all nine RNG draws before radians conversion;
    // these parsed inputs do not claim a target clock or integration mapping.
    let beam_bytes = archive.member_bytes(&[9, 22]).unwrap();
    let beam = parse_force54_native_plan(beam_bytes).unwrap();
    let beam_model = beam.nodes[1].model_properties.as_ref().unwrap();
    assert_eq!(beam_model.selectors.rotation, 1);
    assert_eq!(beam_model.rotation_degrees.base, [0.0; 3]);
    assert_eq!(beam_model.angular_velocity_degrees.base, [0.0, 0.0, 33.0]);
    assert_eq!(
        beam_model.angular_velocity_degrees.random_amplitude,
        [0.0; 3]
    );
    assert_eq!(beam_model.angular_acceleration_degrees.base, [0.0; 3]);
    assert_eq!(
        beam_model.angular_acceleration_degrees.random_amplitude,
        [0.0; 3]
    );
    assert!(beam.nodes[1].particle_lifetime.as_ref().unwrap().wrap_age);
    assert!(!beam.target_parity_proven);
}

#[test]
fn nonzero_rotation_matches_original_arm_radian_constant() {
    let Some(root) = source_root() else {
        return;
    };
    let evidence = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let oracle: serde_json::Value =
        serde_json::from_slice(&fs::read(evidence.join("angular-arm-oracle.json")).unwrap())
            .unwrap();
    assert_eq!(oracle["schema"], "force-angular-original-arm-v1");
    assert_eq!(
        oracle["image_sha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(oracle["expectations_from_python_or_rust_formulas"], false);
    let native = oracle["synthetic_angular_records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["name"] == "synthetic_all_axes_constant")
        .unwrap();
    assert_eq!(native["initialization"]["rng_draw_stores"], 9);
    assert_eq!(
        native["initialization"]["angle_scale_bits_observed"],
        serde_json::json!([0x3C8EFA35u32])
    );
    let archive = archive(&root, "data_01.00");
    let mut source = archive.member_bytes(&[9, 22]).unwrap().to_vec();
    let parsed = parse_ibmb(&source).unwrap();
    let model_at = parsed.nodes[1].record.offset;
    for (offset, bits) in native["input_fields"].as_object().unwrap() {
        let offset = offset.parse::<usize>().unwrap();
        for (lane, bits) in bits.as_array().unwrap().iter().enumerate() {
            let at = model_at + offset + lane * 4;
            source[at..at + 4].copy_from_slice(&(bits.as_u64().unwrap() as u32).to_le_bytes());
        }
    }
    let (target, operations) = policies();
    let derived = derive_force54_profile(&source, &target, &operations).unwrap();
    assert!(!derived.fully_lowered);
    let rule = &derived.profile.node_overrides[1].rule;
    for (field, native_offset, degrees) in [
        (ForceTargetField::RotationX, "76", 10.0f32),
        (ForceTargetField::RotationY, "80", -20.0f32),
        (ForceTargetField::RotationZ, "84", 30.0f32),
    ] {
        let expected = native["initialization"]["particle_after_words"][native_offset]
            .as_u64()
            .unwrap() as u32;
        // A rounded Hex-Rays decimal is a discriminatory negative control;
        // the expected word itself comes from original ARM execution above.
        assert_ne!((degrees * 0.017453_f32).to_bits(), expected);
        let binding = rule
            .fields
            .iter()
            .find(|binding| {
                std::mem::discriminant(&binding.target) == std::mem::discriminant(&field)
            })
            .unwrap();
        let ForceScalarSource::Constant { value } = &binding.source else {
            panic!("Native constant rotation was not emitted as a constant");
        };
        assert_eq!(*value, f64::from(f32::from_bits(expected)));
    }
}

#[test]
fn actual_phase_and_shared_positive_variants_are_dynamic_and_remain_strict() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let mut phase = archive.member_bytes(&[9, 14]).unwrap().to_vec();
    let parsed = parse_ibmb(&phase).unwrap();
    let at = parsed.nodes[1].record.offset + 1296;
    phase[at..at + 4].copy_from_slice(&3_u32.to_le_bytes());
    let (target, operations) = policies();
    let derived = derive_force54_profile(&phase, &target, &operations).unwrap();
    assert_eq!(
        derived.source.nodes[1]
            .model_properties
            .as_ref()
            .unwrap()
            .alpha_random_phase_window,
        3
    );
    let failure =
        convert_force_ibmb_to_efxbn(&phase, "unmapped_native_phase", &derived.profile, &[])
            .unwrap_err();
    assert!(failure
        .issues
        .iter()
        .any(|issue| issue.feature.contains("window1296")));

    let mut source = archive.member_bytes(&[9, 40]).unwrap().to_vec();
    let plan = parse_force54_native_plan(&source).unwrap();
    let curve = plan.nodes[13]
        .curves
        .iter()
        .find(|curve| curve.descriptor_offset == 1640)
        .unwrap();
    assert_eq!(curve.activation.active, Some(true));
    assert_eq!(
        curve.randomization,
        Some(ForceCurveRandomization::SharedPositive)
    );
    assert_eq!(curve.key_count, 21);
    assert!(curve
        .random_amplitude
        .iter()
        .all(|amplitude| *amplitude != 0.0));
    assert_eq!(
        curve.update.as_ref().unwrap().callback_address,
        Some(0x81426CC8)
    );
    let definition = parse_ibmb(&source).unwrap();
    let arrays = parse_ibmb_curves(&source, &definition).unwrap();
    let mut source_curve = arrays
        .curves
        .iter()
        .find(|curve| curve.node_index == 13 && curve.descriptor_offset == 1640)
        .unwrap()
        .clone();
    let binding = ForceCurveBinding {
        descriptor_offset: 1640,
        component: 0,
        target: ForceCurveSlot::ColorR,
        clock: Some(ForceCurveClock::LifeRange {
            start: 0.0,
            end: 1.0,
        }),
        postprocess: None,
        value_scale: 1.0,
        value_bias: 0.0,
        policy: ForceCurveBakePolicy {
            maximum_absolute_error: 1.0,
            maximum_rms_error: 1.0,
            validation_samples: 65,
        },
    };
    assert!(bake_force_curve_with_randomization(
        &source_curve,
        &binding,
        ForceCurveRandomization::SharedPositive
    )
    .unwrap_err()
    .contains("random amplitude"));
    // An explicitly authored zero-amplitude numerical fixture can be baked;
    // its report must retain the selected consumer, never an implicit default.
    source_curve.random_amplitude = [0.0; 3];
    let (_, report) = bake_force_curve_with_randomization(
        &source_curve,
        &binding,
        ForceCurveRandomization::SharedPositive,
    )
    .unwrap();
    assert_eq!(
        report.randomization,
        ForceCurveRandomization::SharedPositive
    );
    let parsed = parse_ibmb(&source).unwrap();
    source[parsed.nodes[13].record.offset + 1232] = 0;
    let independent = parse_force54_native_plan(&source).unwrap();
    let curve = independent.nodes[13]
        .curves
        .iter()
        .find(|curve| curve.descriptor_offset == 1640)
        .unwrap();
    assert_eq!(
        curve.randomization,
        Some(ForceCurveRandomization::IndependentSymmetric)
    );
    assert_eq!(
        curve.update.as_ref().unwrap().callback_address,
        Some(0x81426D80)
    );
    // Structural parsing still recognizes the same key array after the
    // selector mutation; the changed native consumer is a separate operation.
    let curves = parse_ibmb_curves(&source, &parsed).unwrap();
    assert!(curves
        .curves
        .iter()
        .any(|curve| curve.node_index == 13 && curve.descriptor_offset == 1640));
}

#[test]
fn exact_model_scale_and_packet_tint_keep_particle_alpha_gate() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let original = archive.member_bytes(&[9, 14]).unwrap();
    let definition = parse_ibmb(original).unwrap();
    let node = definition.nodes[1].record.offset;
    let put = |bytes: &mut [u8], offset: usize, word: u32| {
        bytes[offset..offset + 4].copy_from_slice(&word.to_le_bytes())
    };
    let (target, operations) = policies();

    let actual = derive_force54_profile(
        archive.member_bytes(&[9, 15]).unwrap(),
        &target,
        &operations,
    )
    .unwrap();
    for domain in ["modelScale", "modelPacketTint"] {
        assert!(actual
            .lowered_domains
            .iter()
            .any(|proof| proof.source_node_index == 1
                && proof.domain == domain
                && proof.source_descriptor.is_none()
                && proof.exact_representability_proven));
    }
    assert!(!actual.fully_lowered);

    let mut static_source = original.to_vec();
    put(&mut static_source, node + 1884, 0);
    put(&mut static_source, node + 1896, 0);
    static_source[node + 1231] = 1;
    for (offset, value) in [
        (272, -2.0_f32),
        (276, 3.0),
        (280, 4.0),
        (288, 0.0),
        (292, 0.0),
        (296, 0.0),
        (1372, 0.375),
        (1376, 0.0),
    ] {
        put(&mut static_source, node + offset, value.to_bits());
    }
    let uniform = derive_force54_profile(&static_source, &target, &operations).unwrap();
    let values = |derived: &app_lib::format::force_efxbn_profile::Force54ProfileDerivation| {
        let rule = &derived
            .profile
            .node_overrides
            .iter()
            .find(|item| item.source_node_index == 1)
            .unwrap()
            .rule;
        [
            ForceCurveSlot::ScaleX,
            ForceCurveSlot::ScaleY,
            ForceCurveSlot::ScaleZ,
            ForceCurveSlot::ColorA,
        ]
        .map(|slot| {
            let binding = rule
                .constant_curves
                .iter()
                .find(|binding| binding.target as usize == slot as usize)
                .unwrap();
            match &binding.source {
                ForceScalarSource::Constant { value } => *value,
                _ => panic!("expected proven constant channel"),
            }
        })
    };
    let packet_alpha = f64::from(f32::from_bits(0x3EBE_BEBF));
    assert_eq!(values(&uniform), [0.0, 0.0, 0.0, packet_alpha]);
    static_source[node + 1231] = 0;
    let vector = derive_force54_profile(&static_source, &target, &operations).unwrap();
    assert_eq!(values(&vector), [0.0, 3.0, 4.0, packet_alpha]);

    let mut source = original.to_vec();
    put(&mut source, node + 1884, 2);
    put(&mut source, node + 1896, 1);
    put(&mut source, node + 1296, 0);
    source[node + 1231] = 0;
    for offset in [288, 292, 296, 1376] {
        put(&mut source, node + offset, 0);
    }
    let arrays = parse_ibmb_curves(&source, &definition).unwrap();
    let scale = arrays
        .curves
        .iter()
        .find(|curve| curve.node_index == 1 && curve.descriptor_offset == 1608)
        .unwrap();
    let alpha = arrays
        .curves
        .iter()
        .find(|curve| curve.node_index == 1 && curve.descriptor_offset == 1480)
        .unwrap();
    assert!(scale.keys_span.length >= 104 && alpha.keys_span.length >= 40);
    for at in (scale.keys_span.offset..scale.keys_span.offset + scale.keys_span.length).step_by(52)
    {
        for component in 0..3 {
            put(&mut source, at + component * 4, 1);
            put(&mut source, at + 12 + component * 4, 0);
            put(&mut source, at + 24 + component * 4, 0);
            put(
                &mut source,
                at + 36 + component * 4,
                (component as f32 + 2.0).to_bits(),
            );
        }
    }
    for at in (alpha.keys_span.offset..alpha.keys_span.offset + alpha.keys_span.length).step_by(20)
    {
        put(&mut source, at, 1);
        put(&mut source, at + 4, 0);
        put(&mut source, at + 8, 0);
        put(&mut source, at + 12, 0.375_f32.to_bits());
    }
    let derived = derive_force54_profile(&source, &target, &operations).unwrap();
    for descriptor in [1608] {
        let report = derived
            .lowered_domains
            .iter()
            .find(|domain| {
                domain.source_node_index == 1 && domain.source_descriptor == Some(descriptor)
            })
            .unwrap();
        assert!(report.exact_representability_proven);
        assert!(report
            .curve_reports
            .iter()
            .all(|curve| curve.exact_representation_proven
                && curve.maximum_absolute_error == 0.0
                && curve.rms_error == 0.0));
    }
    assert!(!derived
        .lowered_domains
        .iter()
        .any(|domain| domain.source_node_index == 1
            && (domain.domain == "modelAlpha" || domain.domain == "modelPacketTint")));
    assert!(!derived.fully_lowered);
    let failure = convert_force_ibmb_to_efxbn(
        &source,
        "exact_channels_other_domains_open",
        &derived.profile,
        &[],
    )
    .unwrap_err();
    assert!(failure
        .issues
        .iter()
        .any(|issue| issue.feature.contains("Ordered root runtime")));
    assert!(!failure
        .issues
        .iter()
        .any(|issue| issue.node_index == Some(1)
            && issue.field_offset == Some(1608)
            && issue.feature == "source curve has no target channel/clock mapping"));
    assert!(failure
        .issues
        .iter()
        .any(|issue| issue.node_index == Some(1)
            && issue.field_offset == Some(1480)
            && issue.feature == "source curve has no target channel/clock mapping"));

    // A nonlinear Hermite component is not promoted to exact based on dense
    // numerical sampling. The strict source profile retains its hard gate.
    let first = scale.keys_span.offset;
    let last = first + scale.keys_span.length - 52;
    put(&mut source, first + 8, 2);
    put(&mut source, last + 8, 2);
    put(&mut source, first + 44, 0.0_f32.to_bits());
    put(&mut source, last + 44, 1.0_f32.to_bits());
    let nonlinear = derive_force54_profile(&source, &target, &operations).unwrap();
    assert!(!nonlinear
        .lowered_domains
        .iter()
        .any(|domain| domain.source_node_index == 1 && domain.source_descriptor == Some(1608)));
    assert!(nonlinear
        .profile
        .node_overrides
        .iter()
        .find(|item| item.source_node_index == 1)
        .unwrap()
        .rule
        .unsupported_features
        .iter()
        .any(|feature| feature.contains("model scale lowering")
            && feature.contains("exact mode rejects")));
}

#[test]
fn actual_ordered_root_settings_drive_the_recovered_fade_leaf() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let bytes = archive.member_bytes(&[9, 14]).unwrap();
    let plan = parse_force54_native_plan(bytes).unwrap();
    let settings = force54_root_fade_settings(plan.root_settings.as_ref().unwrap());
    assert_eq!(settings.fade_duration, 23);
    assert!(settings.fade_enabled);
    assert!(!settings.fade_alpha && settings.fade_scale == [false; 3]);
    let mut state = ForceRootFadeState::default();
    for invocation in 0..23 {
        let result = step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(
            result.ratio_bits,
            Some(((23.0_f32 - invocation as f32) / 23.0).to_bits())
        );
        assert_eq!(state.fade_counter, invocation + 1);
        assert_eq!(state.removal_requested(), invocation == 22);
        assert_eq!(state.scale_factor_bits, [1.0_f32.to_bits(); 3]);
        assert_eq!(state.alpha_factor_bits, 1.0_f32.to_bits());
    }
    // Source leaf invocation counts are not target frames or wall seconds.
    assert!(!plan.normal_wrapper_clock.wall_frequency_proven);
    assert!(!plan.target_parity_proven);
}

fn color_lowering_oracle() -> Option<serde_json::Value> {
    let directory = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = directory.join("color-lowering-native-oracle.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Missing native color-lowering oracle: {}",
            path.display()
        );
        return None;
    }
    Some(serde_json::from_slice(&fs::read(path).unwrap()).unwrap())
}

#[test]
fn actual_and_controlled_final_color_routes_match_original_selectors_and_packets() {
    let Some(root) = source_root() else {
        return;
    };
    let Some(oracle) = color_lowering_oracle() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let (target, operations) = policies();
    let mut accepted = 0;
    for row in oracle["cases"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        let actual = row["actualSourceRecord"].as_bool().unwrap();
        let (child, node_index) = if actual {
            let parts: Vec<_> = name.split('_').collect();
            (
                parts[1].parse::<usize>().unwrap(),
                parts[2].parse::<usize>().unwrap(),
            )
        } else {
            (22, 1)
        };
        let mut bytes = archive.member_bytes(&[9, child]).unwrap().to_vec();
        if !actual {
            let definition = parse_ibmb(&bytes).unwrap();
            let at = definition.nodes[node_index].record.offset;
            for (offset, key) in [
                (1340, "parentAlphaWeightBits"),
                (1344, "parentRgbWeightBits"),
                (1452, "parentAlphaCombineMode"),
                (2044, "contextColorSelector"),
                (1892, "fragmentVariant"),
                (1888, "rgbInitializerMode"),
                (1896, "alphaInitializerMode"),
            ] {
                bytes[at + offset..at + offset + 4]
                    .copy_from_slice(&(row[key].as_u64().unwrap() as u32).to_le_bytes());
            }
            bytes[at + 1232] = row["rgbRandomSelector"].as_u64().unwrap() as u8;
            for (lane, offset) in [1008, 1012, 1016, 1372].into_iter().enumerate() {
                bytes[at + offset..at + offset + 4].copy_from_slice(
                    &(row["particleRgbaBits"][lane].as_u64().unwrap() as u32).to_le_bytes(),
                );
            }
        }
        let derived = derive_force54_profile(&bytes, &target, &operations).unwrap();
        let route = &derived.source.nodes[node_index]
            .model_properties
            .as_ref()
            .unwrap()
            .source_color_routing;
        assert_eq!(
            route.parent_rgb_weight_bits,
            row["parentRgbWeightBits"].as_u64().unwrap() as u32,
            "{name}"
        );
        assert_eq!(
            route.parent_alpha_weight_bits,
            row["parentAlphaWeightBits"].as_u64().unwrap() as u32,
            "{name}"
        );
        assert_eq!(
            route.parent_alpha_combine_mode,
            row["parentAlphaCombineMode"].as_u64().unwrap() as u32,
            "{name}"
        );
        assert_eq!(
            route.context_color_selector,
            row["contextColorSelector"].as_u64().unwrap() as u32,
            "{name}"
        );
        assert_eq!(
            route.direct_rgb_writer_selected,
            row["rgbWriter"].as_u64().unwrap() == 0x81426E39,
            "{name}"
        );
        assert_eq!(
            route.direct_alpha_writer_selected,
            row["alphaWriter"].as_u64().unwrap() == 0x81426FB1,
            "{name}"
        );
        let proof = derived.lowered_domains.iter().find(|proof| {
            proof.source_node_index == node_index && proof.domain == "modelPacketTint"
        });
        assert_eq!(
            proof.is_some(),
            row["constantDirectAdmitted"].as_bool().unwrap(),
            "{name}"
        );
        if proof.is_some() {
            accepted += 1;
            let rule = &derived
                .profile
                .node_overrides
                .iter()
                .find(|rule| rule.source_node_index == node_index)
                .unwrap()
                .rule;
            for (lane, slot) in [
                ForceCurveSlot::ColorR,
                ForceCurveSlot::ColorG,
                ForceCurveSlot::ColorB,
                ForceCurveSlot::ColorA,
            ]
            .into_iter()
            .enumerate()
            {
                let binding = rule
                    .constant_curves
                    .iter()
                    .find(|binding| binding.target as usize == slot as usize)
                    .unwrap();
                let ForceScalarSource::Constant { value } = binding.source else {
                    panic!("constant source tint expected");
                };
                assert_eq!(
                    (value as f32).to_bits(),
                    row["seeds"][0]["packetTintBits"][lane].as_u64().unwrap() as u32,
                    "{name} lane{lane}"
                );
            }
        }
        assert!(!derived.fully_lowered && !derived.source.target_parity_proven);
    }
    assert_eq!(
        accepted,
        oracle["constantDirectCases"].as_u64().unwrap() as usize
    );
}

#[test]
fn actual_profile_packet_tint_survives_the_existing_ob_writer_reopen() {
    use app_lib::ale_port::efx::{Block, Curve, Slot, TYPE_EMITTER, TYPE_MODEL};
    use app_lib::format::effect_folder::parse_efxbn_file;
    use app_lib::format::force_efxbn::build_target_efxbn;
    let Some(root) = source_root() else {
        return;
    };
    let Some(oracle) = color_lowering_oracle() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let source = archive.member_bytes(&[9, 22]).unwrap();
    let row = oracle["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "actual_22_1")
        .unwrap();
    let (target, operations) = policies();
    let derived = derive_force54_profile(source, &target, &operations).unwrap();
    let rule = &derived
        .profile
        .node_overrides
        .iter()
        .find(|rule| rule.source_node_index == 1)
        .unwrap()
        .rule;
    let mut model = Block::new(TYPE_MODEL);
    for (source_slot, target_slot) in [
        (ForceCurveSlot::ColorR, Slot::ColorR),
        (ForceCurveSlot::ColorG, Slot::ColorG),
        (ForceCurveSlot::ColorB, Slot::ColorB),
        (ForceCurveSlot::ColorA, Slot::ColorA),
    ] {
        let binding = rule
            .constant_curves
            .iter()
            .find(|binding| binding.target as usize == source_slot as usize)
            .unwrap();
        let ForceScalarSource::Constant { value } = binding.source else {
            panic!("constant source tint expected");
        };
        model.set(target_slot, Curve::Const(value as f32));
    }
    let bytes = build_target_efxbn(
        "color_packet_component",
        &[Block::new(TYPE_EMITTER), model],
        &[vec![1], vec![]],
        &[],
    )
    .unwrap();
    let directory = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("force-color-lowering-component"));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("color-lowering-component.efxbn");
    fs::write(&path, bytes).unwrap();
    let reopened = parse_efxbn_file(path.to_str().unwrap()).unwrap();
    let mut actual = [0; 4];
    for (lane, control) in (12..16).enumerate() {
        let reference = &reopened.effects[1].control_references[control];
        actual[lane] = reopened.control_lookup_entries[reference.lookup_index as usize]
            .value
            .to_bits();
        assert_eq!(
            actual[lane],
            row["seeds"][0]["packetTintBits"][lane].as_u64().unwrap() as u32
        );
    }
    assert_eq!(actual, [0x3F800000, 0x3E4CCCCE, 0, 0x3F3FBFC0]);
    assert_ne!(
        actual,
        [1.0f32, 0.2, 0.0, 0.75].map(f32::to_bits),
        "authored-float negative control"
    );
    assert!(convert_force_ibmb_to_efxbn(
        source,
        "full_source_still_blocked",
        &derived.profile,
        &[]
    )
    .is_err());
    assert!(!derived.fully_lowered);
}

#[test]
fn unsupported_parent_context_and_active_color_modes_emit_no_partial_final_tint() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let original = archive.member_bytes(&[9, 22]).unwrap();
    let at = parse_ibmb(original).unwrap().nodes[1].record.offset;
    let (target, operations) = policies();
    let before = serde_json::to_value(&target).unwrap();
    for (offset, value) in [
        (1340, 0.5f32.to_bits()),
        (1344, 0.5f32.to_bits()),
        (1892, 4),
        (1892, 5),
        (2044, 1),
        (1888, 1),
        (1896, 1),
        (1024, 0.1f32.to_bits()),
        (1376, 0.1f32.to_bits()),
        (1296, 1),
    ] {
        let mut source = original.to_vec();
        source[at + offset..at + offset + 4].copy_from_slice(&value.to_le_bytes());
        let derived = derive_force54_profile(&source, &target, &operations).unwrap();
        let rule = &derived
            .profile
            .node_overrides
            .iter()
            .find(|rule| rule.source_node_index == 1)
            .unwrap()
            .rule;
        assert!(
            rule.unsupported_features
                .iter()
                .any(|feature| feature.contains("final packet tint")),
            "field{offset}"
        );
        assert!(
            !rule.constant_curves.iter().any(|binding| matches!(
                binding.target,
                ForceCurveSlot::ColorR
                    | ForceCurveSlot::ColorG
                    | ForceCurveSlot::ColorB
                    | ForceCurveSlot::ColorA
            )),
            "field{offset}"
        );
        assert!(
            !rule.curves.iter().any(|binding| matches!(
                binding.target,
                ForceCurveSlot::ColorR
                    | ForceCurveSlot::ColorG
                    | ForceCurveSlot::ColorB
                    | ForceCurveSlot::ColorA
            )),
            "field{offset}"
        );
        assert!(!derived
            .lowered_domains
            .iter()
            .any(|proof| proof.source_node_index == 1 && proof.domain == "modelPacketTint"));
        assert_eq!(serde_json::to_value(&target).unwrap(), before);
    }
}

#[test]
fn actual_root_boolean_words_are_normalized_before_the_byte_store() {
    let Some(root) = source_root() else {
        return;
    };
    let archive = archive(&root, "data_01.00");
    let original = archive.member_bytes(&[9, 14]).unwrap();
    let definition = parse_ibmb(original).unwrap();
    for (value, expected) in [
        (0x100_u32, true),
        (0x101, true),
        (0xFFFFFF00, true),
        (0xFFFFFFFF, true),
        (0, false),
    ] {
        let mut source = original.to_vec();
        for index in [5, 7, 8, 9, 10] {
            let at = definition.root_parameters.entries[index].entry.offset + 16;
            source[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let plan = parse_force54_native_plan(&source).unwrap();
        let settings = plan.root_settings.as_ref().unwrap();
        assert_eq!(settings.fade_enabled, expected);
        assert_eq!(settings.alpha_fade, expected);
        assert_eq!(settings.scale_fade, [expected; 3]);
        let leaf = force54_root_fade_settings(settings);
        assert_eq!(leaf.fade_enabled, expected);
        assert_eq!(leaf.fade_alpha, expected);
        assert_eq!(leaf.fade_scale, [expected; 3]);
    }
}

#[test]
fn parsed_model_rng_and_color_properties_join_original_initialization_words() {
    let Some(root) = source_root() else {
        return;
    };
    let evidence = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = evidence.join("effect-rng-initializer-oracle.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Missing native initializer fixture"
        );
        return;
    }
    let oracle: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(oracle["schema"], "force-color-initializer-original-arm-v1");
    assert_eq!(oracle["numericExpectationsFromModel"], false);
    let archive = archive(&root, "data_01.00");
    let original = archive.member_bytes(&[9, 22]).unwrap();
    let model_at = parse_ibmb(original).unwrap().nodes[1].record.offset;
    for expected in oracle["seedCases"].as_array().unwrap() {
        let mut source = original.to_vec();
        source[model_at + 1460..model_at + 1464]
            .copy_from_slice(&(expected["mode"].as_u64().unwrap() as u32).to_le_bytes());
        source[model_at + 1268..model_at + 1272]
            .copy_from_slice(&(expected["authoredSeed"].as_u64().unwrap() as u32).to_le_bytes());
        let plan = parse_force54_native_plan(&source).unwrap();
        let model = plan.nodes[1].model_properties.as_ref().unwrap();
        let mut counter = expected["sharedCounterBefore"].as_u64().unwrap() as u32;
        let rng =
            reset_force_effect_rng(model.rng_seed_mode, model.rng_authored_seed, &mut counter)
                .unwrap();
        let words: [u32; 4] = serde_json::from_value(expected["rngAfter"].clone()).unwrap();
        assert_eq!(rng, words);
        assert_eq!(
            counter,
            expected["sharedCounterAfter"].as_u64().unwrap() as u32
        );
        assert!(!plan.target_parity_proven && !plan.native_plan_complete);
    }
    let plan = parse_force54_native_plan(original).unwrap();
    let definition =
        ForceColorInitializationDefinition::from(plan.nodes[1].model_properties.as_ref().unwrap());
    let witness = oracle["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| {
            row["name"] == "actual_22_1" && row["rngBefore"] == serde_json::json!([1, 2, 3, 4])
        })
        .unwrap();
    let mut rng = [1, 2, 3, 4];
    for expected in witness["sequentialInitializations"].as_array().unwrap() {
        let actual =
            initialize_force_color(&definition, &mut rng, ForceColorCpuControls::default())
                .unwrap();
        let color: [u32; 4] = serde_json::from_value(expected["particleRgbaBits"].clone()).unwrap();
        let next_rng: [u32; 4] = serde_json::from_value(expected["rngAfter"].clone()).unwrap();
        assert_eq!(actual.particle_rgba_bits, color);
        assert_eq!(rng, next_rng);
    }
}
