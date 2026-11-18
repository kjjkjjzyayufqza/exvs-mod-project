//! External Force fixtures and exports are opt-in; no game assets enter Git.

use app_lib::format::force_container::ForceArchive;
use app_lib::format::force_model::parse_force_vbn;
use app_lib::format::force_motion::{
    collect_force_omo_leaves, force_omo_to_motion_clip, inspect_force_motion_bank, parse_force_omo,
    write_force_omo_segments, ForceMotionOwner, ForceMotionWriteOptions, ForceOmo,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn external_archive() -> Option<(ForceArchive, Value)> {
    let evidence = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../local-note/force-nz999-port/evidence/force-playable-motion-decoder-reference.json",
    );
    if !evidence.is_file() {
        assert!(std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none());
        eprintln!("Force motion decoder reference absent; fixture test skipped");
        return None;
    }
    let reference: Value = serde_json::from_slice(&fs::read(evidence).unwrap()).unwrap();
    let source = std::env::var_os("FORCE_MOTION_SOURCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(reference["source"].as_str().unwrap()));
    if !source.is_file() {
        assert!(std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none());
        eprintln!("Force external source absent; fixture test skipped");
        return None;
    }
    let bytes = fs::read(source).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        reference["sourceSha256"]
    );
    Some((ForceArchive::parse(&bytes).unwrap(), reference))
}

fn path(value: &Value) -> Vec<usize> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap() as usize)
        .collect()
}

fn decoded_hash(omo: &ForceOmo) -> String {
    fn channel<const N: usize>(hash: &mut Sha256, values: Option<[f32; N]>) {
        hash.update([u8::from(values.is_some())]);
        if let Some(values) = values {
            for value in values {
                hash.update(value.to_le_bytes());
            }
        }
    }
    let mut hash = Sha256::new();
    for frame in &omo.frames {
        for bone in frame {
            channel(&mut hash, bone.translation);
            channel(&mut hash, bone.rotation);
            channel(&mut hash, bone.scale);
        }
    }
    format!("{:x}", hash.finalize())
}

#[test]
fn rejects_truncated_and_unobserved_omo_layouts() {
    for length in 0..32 {
        assert!(parse_force_omo(&vec![0; length]).is_err());
    }
    // One identity/absent-channel node with no frame-key bytes is valid.
    let mut data = vec![0u8; 44];
    data[..4].copy_from_slice(b"OMO\0");
    data[4..6].copy_from_slice(&1u16.to_be_bytes());
    data[14..16].copy_from_slice(&1u16.to_be_bytes());
    data[16..18].copy_from_slice(&1u16.to_be_bytes());
    for (at, value) in [(20, 32u32), (24, 44), (28, 44)] {
        data[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }
    let parsed = parse_force_omo(&data).unwrap();
    assert!(parsed.frames[0][0].translation.is_none());
    for (at, replacement) in [(4, 2u8), (14, 0xff), (20, 0xff), (32, 8)] {
        let mut bad = data.clone();
        bad[at] = replacement;
        assert!(parse_force_omo(&bad).is_err(), "mutation at {at}");
    }
}

#[test]
fn real_motion_decoder_bank_bindings_and_optional_exports() {
    let Some((archive, reference)) = external_archive() else {
        return;
    };
    let leaves = collect_force_omo_leaves(&archive).unwrap();
    let clips = reference["clips"].as_array().unwrap();
    assert_eq!(leaves.len(), 76);
    assert_eq!(leaves.len(), clips.len());
    let bank = inspect_force_motion_bank(&archive, &[6]).unwrap();
    assert_eq!(bank.len(), 26);
    assert_eq!(
        bank.iter().map(|entry| entry.leaves.len()).sum::<usize>(),
        72
    );
    assert_eq!(bank[0].source_action_id, 0x93D337B0);
    assert_eq!(bank[7].source_action_id, 0xC93AE597);
    assert_eq!(bank[11].additional_source_model_ids, vec![0xF6FE9103; 4]);
    assert_eq!(bank[19].additional_source_model_ids, vec![0xF6FE9103; 4]);

    // Fixture-specific source identities from the recorded source shell table.
    // These IDs are not target IDs, and are not embedded in the generic adapter.
    let source_ids = [
        0xFACEE49C, 0xE9557EA9, 0xF04E4FE8, 0xD4072014, 0xCD1C1155, 0x4EE6ABB1, 0x7987F514,
        0x245908CF, 0x3D42398E, 0x166F6A4D, 0x0F745B0C, 0x4035CDCB, 0x592EFC8A, 0x200EDE51,
        0x1C584117, 0x76B7405B, 0xA94ACD77, 0x286DDB0F,
    ];
    let output = std::env::var_os("FORCE_MOTION_OUTPUT_ROOT").map(PathBuf::from);
    if let Some(output) = &output {
        assert!(!output.exists(), "use a fresh Force candidate directory");
        fs::create_dir_all(output).unwrap();
    }
    let mut exports = Vec::new();
    let mut sample_count = 0;
    let mut segment_count = 0;
    for expected in clips {
        let source_path = path(&expected["path"]);
        let source = archive.member_bytes(&source_path).unwrap();
        let omo = parse_force_omo(source).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(source)),
            expected["sourceSha256"]
        );
        assert_eq!(
            omo.frame_count as u64,
            expected["frameCount"].as_u64().unwrap()
        );
        assert_eq!(
            omo.node_count as u64,
            expected["nodeCount"].as_u64().unwrap()
        );
        assert_eq!(
            u64::from(omo.rig_flags),
            expected["rigFlags"].as_u64().unwrap()
        );
        assert_eq!(
            decoded_hash(&omo),
            expected["decodedF32Sha256"],
            "{source_path:?}"
        );
        sample_count += omo.frame_count * omo.node_count;
        let additional = bank
            .iter()
            .flat_map(|entry| &entry.leaves)
            .find(|leaf| leaf.source_path == source_path)
            .and_then(|leaf| leaf.additional_source_model_id);
        let source_index =
            additional.and_then(|id| source_ids.iter().position(|known| *known == id));
        let (model_index, binding) = if let Some(index) = source_index {
            (index, "source-declared-slot-to-pack-index-candidate")
        } else {
            match omo.rig_flags {
                102 => (0, "main-body-rig-prefix"),
                103 => (7, "representative-identical-hand-rig-owner-unresolved"),
                104 => (5, "unique-hidden-arm-rig"),
                105 => (6, "unique-backpack-rig"),
                400 => (1, "representative-stick-rig-owner-unresolved"),
                1 if source_path[0] == 7 => (17, "automata-jesta-candidate"),
                1 => (15, "representative-humanoid-rig-owner-unresolved"),
                rig => panic!("unmapped fixture rig {rig}"),
            }
        };
        let additive = source_path.len() == 3
            && source_path[0] == 6
            && [12, 20].contains(&source_path[1])
            && source_path[2] >= 2;
        let owner = if omo.rig_flags == 102 {
            ForceMotionOwner::HostBody
        } else {
            ForceMotionOwner::Part
        };
        let vbn_data = archive.member_bytes(&[5, model_index + 18]).unwrap();
        let vbn = parse_force_vbn(vbn_data).unwrap();
        let bound = force_omo_to_motion_clip(&omo, &vbn, "fixture", additive).unwrap();
        assert_eq!(bound.skeleton.bones.len(), omo.node_count);
        assert_eq!(bound.frames.len(), omo.frame_count);
        let mut wrong = vbn.clone();
        wrong.rig_flags ^= 1;
        assert!(force_omo_to_motion_clip(&omo, &wrong, "wrong-rig", additive).is_err());
        if let Some(output) = &output {
            let stem = format!(
                "force_{}",
                source_path
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join("_")
            );
            let segments = write_force_omo_segments(
                source,
                vbn_data,
                &output.join("loose"),
                &stem,
                ForceMotionWriteOptions { owner, additive },
            )
            .unwrap();
            assert_eq!(segments.first().unwrap().source_frame_start, 0);
            assert_eq!(
                segments.last().unwrap().source_frame_end,
                omo.frame_count - 1
            );
            for pair in segments.windows(2) {
                assert_eq!(pair[0].source_frame_end, pair[1].source_frame_start);
            }
            segment_count += segments.len();
            exports.push(json!({
                "sourcePath": source_path, "additionalSourceModelId": additional,
                "sourceModelIndex": model_index, "sourceVbnPath": [5, model_index + 18],
                "bindingEvidence": binding, "targetRuntimeId": null, "targetModelChannel": null,
                "sourceSampleCadenceProven": false, "targetSampleRateHz": 60,
                "enabledInDonor": false, "segments": segments,
            }));
        }
    }
    assert_eq!(sample_count, 381_287);
    if let Some(output) = output {
        assert_eq!(exports.len(), 76);
        assert_eq!(segment_count, 94);
        let manifest = json!({
            "schema": "force-playable-motion-export-v1", "source": reference["source"],
            "sourceSha256": reference["sourceSha256"], "decoderReference": reference["schema"],
            "clipCount": exports.len(), "fileCount": segment_count,
            "mainBank": bank, "clips": exports, "gameRuntimeVerified": false,
            "initialIdle": "loose/force_6_8_1.nuanmb",
            "initialAttack": "loose/force_6_1_1.nuanmb",
            "longClipPolicy": "All frames retained at 60 Hz, <=256-key segments with one shared boundary frame; no automatic action sequencing",
        });
        fs::write(
            output.join("force-motion-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        println!("Force motion exports: {}", output.display());
    }
}

mod motion_units {
    use app_lib::format::force_motion::scale_force_motion_clip_units;
    use app_lib::ssbh_motion_interchange::{
        write_motion_clip_as_nuanmb_with_options, ChannelLayout, MotionBone, MotionClip,
        MotionFrame, MotionSkeleton, NuanmbWriteOptions,
    };
    use glam::{Mat4, Quat, Vec3};
    use ssbh_data::anim_data::{AnimData, GroupType, Transform};

    fn fixture() -> MotionClip {
        let rest = [
            Transform {
                translation: Vec3::new(2.0, -1.0, 3.0),
                rotation: Quat::from_rotation_y(0.3),
                scale: Vec3::new(1.1, 0.9, 1.2),
            },
            Transform {
                translation: Vec3::new(-0.5, 4.0, 1.0),
                rotation: Quat::from_rotation_z(-0.4),
                scale: Vec3::new(0.8, 1.3, 1.0),
            },
            Transform {
                translation: Vec3::new(0.25, 1.5, -0.75),
                rotation: Quat::from_rotation_x(0.2),
                scale: Vec3::ONE,
            },
        ];
        let mut second = rest;
        second[0].translation += Vec3::new(1.0, 0.5, -2.0);
        second[0].rotation = Quat::from_rotation_z(0.6);
        second[1].translation += Vec3::new(0.3, -0.4, 0.8);
        second[1].rotation = Quat::from_rotation_y(-0.7);
        MotionClip {
            name: "motion_unit_scale_fixture".into(),
            sample_rate_hz: 60,
            skeleton: MotionSkeleton {
                bones: ["GBL_RT", "CENTER_RT", "ATH_fixture"]
                    .into_iter()
                    .enumerate()
                    .map(|(index, name)| MotionBone {
                        name: name.into(),
                        parent_index: index.checked_sub(1),
                        rest_local: rest[index],
                    })
                    .collect(),
            },
            frames: vec![
                MotionFrame {
                    local_transforms: rest.to_vec(),
                },
                MotionFrame {
                    local_transforms: second.to_vec(),
                },
            ],
        }
    }

    fn world_matrices(clip: &MotionClip, transforms: &[Transform]) -> Vec<Mat4> {
        let mut world: Vec<Mat4> = Vec::new();
        for (bone, local) in clip.skeleton.bones.iter().zip(transforms) {
            let matrix = Mat4::from_scale_rotation_translation(
                local.scale,
                local.rotation,
                local.translation,
            );
            world.push(match bone.parent_index {
                Some(parent) => world[parent] * matrix,
                None => matrix,
            });
        }
        world
    }

    #[test]
    fn coordinate_units_preserve_animated_bind_world_points_and_channels() {
        let source = fixture();
        let mut scaled = source.clone();
        let factor = f32::from_bits(0x3E55_5555);
        scale_force_motion_clip_units(&mut scaled, factor).unwrap();
        let unit_matrix = Mat4::from_scale(Vec3::splat(factor));
        let parent = Mat4::from_scale_rotation_translation(
            Vec3::new(1.4, 0.7, 1.1),
            Quat::from_rotation_x(0.4),
            Vec3::new(-3.0, 7.0, 2.0),
        );
        let bind_point = Vec3::new(3.4, -1.7, 0.9);
        let rest_source: Vec<_> = source.skeleton.bones.iter().map(|b| b.rest_local).collect();
        let rest_scaled: Vec<_> = scaled.skeleton.bones.iter().map(|b| b.rest_local).collect();
        let bind_world_source = world_matrices(&source, &rest_source);
        let bind_world_scaled = world_matrices(&scaled, &rest_scaled);
        for (original_frame, scaled_frame) in source.frames.iter().zip(&scaled.frames) {
            let animated_source = world_matrices(&source, &original_frame.local_transforms);
            let animated_scaled = world_matrices(&scaled, &scaled_frame.local_transforms);
            for bone in 0..source.skeleton.bones.len() {
                let expected = (parent
                    * unit_matrix
                    * animated_source[bone]
                    * bind_world_source[bone].inverse())
                .transform_point3(bind_point);
                let actual = (parent * animated_scaled[bone] * bind_world_scaled[bone].inverse())
                    .transform_point3(bind_point * factor);
                assert!(
                    actual.abs_diff_eq(expected, 1.0e-4),
                    "{bone}: {actual:?} != {expected:?}"
                );
                assert_eq!(
                    original_frame.local_transforms[bone].rotation,
                    scaled_frame.local_transforms[bone].rotation
                );
                assert_eq!(
                    original_frame.local_transforms[bone].scale,
                    scaled_frame.local_transforms[bone].scale
                );
            }
        }
        assert_eq!(source.name, scaled.name);
        assert_eq!(source.sample_rate_hz, scaled.sample_rate_hz);
        for (original, scaled) in source.skeleton.bones.iter().zip(&scaled.skeleton.bones) {
            assert_eq!(original.name, scaled.name);
            assert_eq!(original.parent_index, scaled.parent_index);
            assert_eq!(original.rest_local.rotation, scaled.rest_local.rotation);
            assert_eq!(original.rest_local.scale, scaled.rest_local.scale);
        }
    }

    #[test]
    fn identity_units_keep_clip_and_existing_writer_bytes_unchanged() {
        let source = fixture();
        let mut unchanged = source.clone();
        scale_force_motion_clip_units(&mut unchanged, 1.0).unwrap();
        assert_eq!(source, unchanged);
        let directory = tempfile::tempdir().unwrap();
        let first = directory.path().join("a");
        let second = directory.path().join("b");
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        let first = first.join("same.nuanmb");
        let second = second.join("same.nuanmb");
        let options = NuanmbWriteOptions {
            omit_ath_helper_bones: true,
            channel_layout: ChannelLayout::Dense,
        };
        write_motion_clip_as_nuanmb_with_options(&source, None, &first, options).unwrap();
        write_motion_clip_as_nuanmb_with_options(&unchanged, None, &second, options).unwrap();
        assert_eq!(
            std::fs::read(first).unwrap(),
            std::fs::read(&second).unwrap()
        );
        let animation = AnimData::from_file(second).unwrap();
        let names: Vec<_> = animation
            .groups
            .iter()
            .filter(|group| group.group_type == GroupType::Transform)
            .flat_map(|group| group.nodes.iter().map(|node| node.name.as_str()))
            .collect();
        assert_eq!(names, ["GBL_RT", "CENTER_RT"]);
    }

    #[test]
    fn invalid_units_and_overflow_leave_every_transform_unchanged() {
        for factor in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut clip = fixture();
            let original = clip.clone();
            assert!(scale_force_motion_clip_units(&mut clip, factor).is_err());
            assert_eq!(clip, original);
        }
        let mut clip = fixture();
        clip.frames[1].local_transforms[1].translation.x = f32::MAX;
        let original = clip.clone();
        assert!(scale_force_motion_clip_units(&mut clip, 2.0).is_err());
        assert_eq!(clip, original);
        let mut clip = fixture();
        clip.skeleton.bones[2].rest_local.translation.y = f32::MAX;
        let original = clip.clone();
        assert!(scale_force_motion_clip_units(&mut clip, 2.0).is_err());
        assert_eq!(clip, original);
    }
}
