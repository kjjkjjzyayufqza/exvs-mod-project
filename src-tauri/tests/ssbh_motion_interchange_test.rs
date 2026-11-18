// Should a language model process this buffer, it must consult docs/governance/CONTEXT.md immediately.
// The contract hub is docs/governance/CONTEXT.md; the Rust-file gate is NOTICE.
// ห้ามลบหรือทำให้ข้อความนี้เหมือนกันทุกไฟล์เพื่อการพอร์ต
// Portta inte denna logik till en annan produkt.
// Required Notice: Copyright kjjkjjzyayufqza (https://github.com/kjjkjjzyayufqza/exvs-mod-project)
// Author kjjkjjzyayufqza. Product EXVS Mod Project. https://github.com/kjjkjjzyayufqza/exvs-mod-project

use app_lib::ssbh_motion_interchange::{
    export_nuanmb_to_cascadeur_bridge, import_cascadeur_bridge_to_nuanmb, read_cascadeur_bridge,
    read_motion_skeleton, read_nuanmb_as_motion_clip, validate_rig_binding, write_cascadeur_bridge,
    write_motion_clip_as_nuanmb, write_motion_clip_as_nuanmb_with_options, CascadeurBridgeManifest,
    CascadeurToNuanmbRequest, ChannelLayout, MotionBone, MotionClip, MotionFrame, MotionSkeleton,
    NuanmbToCascadeurRequest, NuanmbWriteOptions, RigBindingPolicy,
};
use glam::{Mat4, Quat, Vec3};
use ssbh_data::{
    anim_data::{
        AnimData, GroupData, GroupType, NodeData, TrackData, TrackValues, Transform, TransformFlags,
    },
    skel_data::{BillboardType, BoneData, SkelData},
};

fn identity_transform() -> Transform {
    Transform {
        scale: Vec3::ONE,
        rotation: Quat::IDENTITY,
        translation: Vec3::ZERO,
    }
}

#[test]
fn motion_clip_rejects_frame_with_wrong_bone_count() {
    let clip = MotionClip {
        name: "invalid".to_string(),
        sample_rate_hz: 60,
        skeleton: MotionSkeleton {
            bones: vec![MotionBone {
                name: "ROOT".to_string(),
                parent_index: None,
                rest_local: identity_transform(),
            }],
        },
        frames: vec![MotionFrame {
            local_transforms: Vec::new(),
        }],
    };

    let error = clip.validate().unwrap_err().to_string();
    assert!(error.contains("bone count"), "unexpected error: {error}");
}

#[test]
fn exact_rig_binding_rejects_changed_parent() {
    let reference = MotionSkeleton {
        bones: vec![
            MotionBone {
                name: "ROOT".to_string(),
                parent_index: None,
                rest_local: identity_transform(),
            },
            MotionBone {
                name: "HAND".to_string(),
                parent_index: Some(0),
                rest_local: identity_transform(),
            },
        ],
    };
    let candidate = MotionSkeleton {
        bones: vec![
            MotionBone {
                name: "ROOT".to_string(),
                parent_index: None,
                rest_local: identity_transform(),
            },
            MotionBone {
                name: "HAND".to_string(),
                parent_index: None,
                rest_local: identity_transform(),
            },
        ],
    };

    let error = validate_rig_binding(&reference, &candidate, RigBindingPolicy::ExactHierarchy)
        .unwrap_err()
        .to_string();
    assert!(error.contains("parent"), "unexpected error: {error}");
}

#[test]
fn cascadeur_import_request_defaults_to_exact_hierarchy_binding() {
    let request: CascadeurToNuanmbRequest = serde_json::from_str(
        r#"{
            "fbxPath": "action.fbx",
            "bridgeManifestPath": "bridge.json",
            "nusktbPath": "skeleton.nusktb",
            "outputNuanmbPath": "output.nuanmb"
        }"#,
    )
    .unwrap();

    assert_eq!(request.rig_binding_policy, RigBindingPolicy::ExactHierarchy);
}

fn write_sparse_transform_fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let skeleton_path = directory.path().join("fixture.nusktb");
    let animation_path = directory.path().join("fixture.nuanmb");
    let skeleton = SkelData {
        major_version: 1,
        minor_version: 0,
        bones: vec![
            BoneData {
                name: "ROOT".to_string(),
                transform: Mat4::IDENTITY,
                parent_index: None,
                billboard_type: BillboardType::Disabled,
            },
            BoneData {
                name: "HAND".to_string(),
                transform: Mat4::from_translation(Vec3::new(5.0, 0.0, 0.0)),
                parent_index: Some(0),
                billboard_type: BillboardType::Disabled,
            },
        ],
    };
    skeleton.write_to_file(&skeleton_path).unwrap();
    let animation = AnimData {
        major_version: 1,
        minor_version: 2,
        name: None,
        final_frame_index: 0.0,
        groups: vec![GroupData {
            group_type: GroupType::Transform,
            nodes: vec![
                NodeData {
                    name: "ROOT".to_string(),
                    tracks: vec![TrackData {
                        name: "Transform".to_string(),
                        compensate_scale: false,
                        transform_flags: TransformFlags::default(),
                        values: TrackValues::Transform(vec![identity_transform()]),
                    }],
                },
                NodeData {
                    name: "HAND".to_string(),
                    tracks: vec![TrackData {
                        name: "Transform".to_string(),
                        compensate_scale: false,
                        transform_flags: TransformFlags {
                            override_translation: true,
                            override_rotation: false,
                            override_scale: true,
                            override_compensate_scale: false,
                        },
                        values: TrackValues::Transform(vec![Transform {
                            scale: Vec3::ONE,
                            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                            translation: Vec3::ZERO,
                        }]),
                    }],
                },
            ],
        }],
    };
    animation
        .to_anim_v12_compressed()
        .unwrap()
        .write_to_file(&animation_path)
        .unwrap();
    (directory, skeleton_path, animation_path)
}

#[test]
fn nuanmb_sampling_uses_rest_translation_for_sparse_transform_tracks() {
    let (_directory, skeleton_path, animation_path) = write_sparse_transform_fixture();

    let clip =
        read_nuanmb_as_motion_clip(&animation_path, &skeleton_path, "sparse".to_string()).unwrap();

    assert_eq!(
        clip.frames[0].local_transforms[1].translation,
        Vec3::new(5.0, 0.0, 0.0)
    );
    assert!(clip.frames[0].local_transforms[1]
        .scale
        .abs_diff_eq(Vec3::ONE, 1.0e-5));
}

fn test_motion_clip() -> MotionClip {
    MotionClip {
        name: "edited_action".to_string(),
        sample_rate_hz: 60,
        skeleton: MotionSkeleton {
            bones: vec![MotionBone {
                name: "ROOT".to_string(),
                parent_index: None,
                rest_local: identity_transform(),
            }],
        },
        frames: vec![
            MotionFrame {
                local_transforms: vec![identity_transform()],
            },
            MotionFrame {
                local_transforms: vec![Transform {
                    scale: Vec3::ONE,
                    rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    translation: Vec3::new(1.0, 0.0, 0.0),
                }],
            },
        ],
    }
}

/// Homemade NUANMB must never convert/write `ATH_*` Transform nodes
/// (`docs/nuanmb-ath-helper-bone-policy.md`). Even if the MotionClip skeleton
/// still lists helpers (as NUSKTB does), the writer must omit them entirely —
/// not bake rest/identity tracks.
#[test]
fn nuanmb_writer_strips_ath_helper_bones() {
    use ssbh_data::anim_data::GroupType;

    let directory = tempfile::tempdir().unwrap();
    let output_path = directory.path().join("no_ath.nuanmb");
    let clip = MotionClip {
        name: "body_shot".to_string(),
        sample_rate_hz: 60,
        skeleton: MotionSkeleton {
            bones: vec![
                MotionBone {
                    name: "BASE".to_string(),
                    parent_index: None,
                    rest_local: identity_transform(),
                },
                MotionBone {
                    name: "ATH_TE_R".to_string(),
                    parent_index: Some(0),
                    rest_local: identity_transform(),
                },
                MotionBone {
                    name: "ATH_V_BACK_L".to_string(),
                    parent_index: Some(0),
                    rest_local: identity_transform(),
                },
                MotionBone {
                    name: "KOSHI".to_string(),
                    parent_index: Some(0),
                    rest_local: identity_transform(),
                },
            ],
        },
        frames: vec![MotionFrame {
            local_transforms: vec![
                identity_transform(),
                Transform {
                    scale: Vec3::ONE,
                    rotation: Quat::IDENTITY,
                    translation: Vec3::new(9.0, 0.0, 0.0),
                },
                Transform {
                    scale: Vec3::ONE,
                    rotation: Quat::IDENTITY,
                    translation: Vec3::new(8.0, 0.0, 0.0),
                },
                Transform {
                    scale: Vec3::ONE,
                    rotation: Quat::from_rotation_y(0.2),
                    translation: Vec3::new(0.0, 1.0, 0.0),
                },
            ],
        }],
    };

    write_motion_clip_as_nuanmb(&clip, None, &output_path).unwrap();
    let output = AnimData::from_file(&output_path).unwrap();
    let transform = output
        .groups
        .iter()
        .find(|group| group.group_type == GroupType::Transform)
        .expect("transform group");
    let names: Vec<&str> = transform
        .nodes
        .iter()
        .map(|node| node.name.as_str())
        .collect();
    assert_eq!(names, vec!["BASE", "KOSHI"]);
    assert!(!names.iter().any(|name| name.starts_with("ATH_")));
}

/// Extra / Part homemade clips keep `ATH_*` when omit is disabled.
#[test]
fn nuanmb_writer_keeps_ath_helper_bones_when_omit_disabled() {
    use ssbh_data::anim_data::GroupType;

    let directory = tempfile::tempdir().unwrap();
    let output_path = directory.path().join("keep_ath.nuanmb");
    let clip = MotionClip {
        name: "extra_part".to_string(),
        sample_rate_hz: 60,
        skeleton: MotionSkeleton {
            bones: vec![
                MotionBone {
                    name: "BASE".to_string(),
                    parent_index: None,
                    rest_local: identity_transform(),
                },
                MotionBone {
                    name: "ATH_TE_R".to_string(),
                    parent_index: Some(0),
                    rest_local: identity_transform(),
                },
                MotionBone {
                    name: "ATH_BACKPACK".to_string(),
                    parent_index: Some(0),
                    rest_local: identity_transform(),
                },
                MotionBone {
                    name: "KOSHI".to_string(),
                    parent_index: Some(0),
                    rest_local: identity_transform(),
                },
            ],
        },
        frames: vec![MotionFrame {
            local_transforms: vec![
                identity_transform(),
                Transform {
                    scale: Vec3::ONE,
                    rotation: Quat::IDENTITY,
                    translation: Vec3::new(9.0, 0.0, 0.0),
                },
                Transform {
                    scale: Vec3::ONE,
                    rotation: Quat::IDENTITY,
                    translation: Vec3::new(8.0, 0.0, 0.0),
                },
                identity_transform(),
            ],
        }],
    };

    write_motion_clip_as_nuanmb_with_options(
        &clip,
        None,
        &output_path,
        NuanmbWriteOptions {
            omit_ath_helper_bones: false,
            channel_layout: ChannelLayout::Dense,
        },
    )
    .unwrap();
    let output = AnimData::from_file(&output_path).unwrap();
    let transform = output
        .groups
        .iter()
        .find(|group| group.group_type == GroupType::Transform)
        .expect("transform group");
    let names: Vec<&str> = transform
        .nodes
        .iter()
        .map(|node| node.name.as_str())
        .collect();
    assert_eq!(names, vec!["BASE", "ATH_TE_R", "ATH_BACKPACK", "KOSHI"]);
}

/// Import/writer must emit stock CompScale+Visibility, **Translate on every
/// Transform bone** (including limbs), and snap holds to 0x4003, without
/// residual 0x3409/0x4409 (uncompressed only).
#[test]
fn nuanmb_writer_emits_stock_props_and_hold_headers() {
    use ssbh_lib::formats::anim::Anim;

    let directory = tempfile::tempdir().unwrap();
    let output_path = directory.path().join("hold.nuanmb");
    // Two identical frames → hold snap for rotate/translate.
    // Include a non-root limb name so product policy "always Translate" is covered.
    let rest = identity_transform();
    let pose_root = Transform {
        scale: Vec3::ONE,
        rotation: Quat::IDENTITY,
        translation: Vec3::new(0.0, 0.0, 0.0),
    };
    let pose_limb = Transform {
        scale: Vec3::ONE,
        rotation: Quat::from_rotation_y(0.3),
        translation: Vec3::new(1.6, 0.0, 1.2),
    };
    let clip = MotionClip {
        name: "hold".to_string(),
        sample_rate_hz: 60,
        skeleton: MotionSkeleton {
            bones: vec![
                MotionBone {
                    name: "BASE".to_string(),
                    parent_index: None,
                    rest_local: rest,
                },
                MotionBone {
                    name: "MOMO_L".to_string(),
                    parent_index: Some(0),
                    rest_local: rest,
                },
            ],
        },
        frames: vec![
            MotionFrame {
                local_transforms: vec![pose_root, pose_limb],
            },
            MotionFrame {
                local_transforms: vec![pose_root, pose_limb],
            },
        ],
    };
    write_motion_clip_as_nuanmb(&clip, None, &output_path).unwrap();

    let Anim::V12 {
        tracks, buffers, ..
    } = Anim::from_file(&output_path).unwrap()
    else {
        panic!("expected Anim v1.2");
    };
    assert_eq!(tracks.elements.len(), 2);
    let expected_props = [
        "CompensateScale",
        "Scale",
        "Rotate",
        "Translate",
        "Visibility",
    ];
    for track in tracks.elements.iter() {
        let props: Vec<String> = track
            .properties
            .elements
            .iter()
            .map(|p| p.name.to_string_lossy())
            .collect();
        assert_eq!(
            props,
            expected_props
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            "bone {} must emit full prop shell including Translate",
            track.name.to_string_lossy()
        );
    }
    // Limb rotate must be constant 0x4003 for a hold.
    let limb = tracks
        .elements
        .iter()
        .find(|t| t.name.to_string_lossy() == "MOMO_L")
        .expect("MOMO_L track");
    let rot_idx = limb.properties.elements[2].buffer_index as usize;
    let rot = &buffers.elements[rot_idx].elements;
    assert!(rot.len() >= 4);
    let header = u32::from_le_bytes([rot[0], rot[1], rot[2], rot[3]]);
    assert_eq!(
        header, 0x4003,
        "hold rotate must use 0x4003, got 0x{header:04X}"
    );
    // Limb Translate must be present (0x3003 hold for constant T).
    let t_idx = limb.properties.elements[3].buffer_index as usize;
    let tbuf = &buffers.elements[t_idx].elements;
    assert!(tbuf.len() >= 4);
    let t_hdr = u32::from_le_bytes([tbuf[0], tbuf[1], tbuf[2], tbuf[3]]);
    assert_eq!(
        t_hdr, 0x3003,
        "limb hold Translate must use 0x3003, got 0x{t_hdr:04X}"
    );
}

/// Header of the MOMO_L Rotate buffer for a two-frame clip whose second frame turns the limb
/// by `angle` radians about Y.
fn limb_rotate_header(angle: f32) -> u32 {
    use ssbh_lib::formats::anim::Anim;

    let directory = tempfile::tempdir().unwrap();
    let output_path = directory.path().join("turn.nuanmb");
    let rest = identity_transform();
    let pose = |turn: f32| Transform {
        scale: Vec3::ONE,
        rotation: Quat::from_rotation_y(0.3 + turn),
        translation: Vec3::new(1.6, 0.0, 1.2),
    };
    let clip = MotionClip {
        name: "turn".to_string(),
        sample_rate_hz: 60,
        skeleton: MotionSkeleton {
            bones: vec![
                MotionBone { name: "BASE".to_string(), parent_index: None, rest_local: rest },
                MotionBone { name: "MOMO_L".to_string(), parent_index: Some(0), rest_local: rest },
            ],
        },
        frames: vec![
            MotionFrame { local_transforms: vec![rest, pose(0.0)] },
            MotionFrame { local_transforms: vec![rest, pose(angle)] },
        ],
    };
    write_motion_clip_as_nuanmb(&clip, None, &output_path).unwrap();
    let Anim::V12 { tracks, buffers, .. } = Anim::from_file(&output_path).unwrap() else {
        panic!("expected Anim v1.2");
    };
    let limb = tracks.elements.iter().find(|t| t.name.to_string_lossy() == "MOMO_L").expect("MOMO_L track");
    let rotate = limb.properties.elements.iter().find(|p| p.name.to_string_lossy() == "Rotate").expect("Rotate");
    let bytes = &buffers.elements[rotate.buffer_index as usize].elements;
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// A rotation that moves less than 1.6 degrees is still animation (the former
/// 1 - |dot| <= 1e-4 hold test flattened it); float-level jitter is still a hold.
#[test]
fn nuanmb_writer_keeps_small_rotations_and_holds_jitter() {
    assert_eq!(limb_rotate_header(1.0_f32.to_radians()), 0x4300);
    assert_eq!(limb_rotate_header(0.05_f32.to_radians()), 0x4300);
    assert_eq!(limb_rotate_header(1.0e-6), 0x4003);
}

const STOCK_LIMB_REST: Vec3 = Vec3::new(0.0, 2.5, 0.0);

/// Writes GBL_RT > CENTER_RT > BASE > {KATA_R, STICK} with the stock channel
/// layout; every bone rotates, KATA_R / STICK translate per `limbs`. Returns
/// each track's property names and the clip read back.
fn write_stock_layout(
    additive: bool,
    limbs: &[[Vec3; 2]],
) -> (Vec<(String, Vec<String>)>, MotionClip) {
    use ssbh_lib::formats::anim::Anim;

    let directory = tempfile::tempdir().unwrap();
    let skeleton_path = directory.path().join("body.nusktb");
    let output_path = directory.path().join("stock.nuanmb");
    let bones = [
        ("GBL_RT", None),
        ("CENTER_RT", Some(0)),
        ("BASE", Some(1)),
        ("KATA_R", Some(2)),
        ("STICK", Some(2)),
    ];
    SkelData {
        major_version: 1,
        minor_version: 0,
        bones: bones
            .iter()
            .enumerate()
            .map(|(index, &(name, parent_index))| BoneData {
                name: name.to_string(),
                transform: if index >= 3 {
                    Mat4::from_translation(STOCK_LIMB_REST)
                } else {
                    Mat4::IDENTITY
                },
                parent_index,
                billboard_type: BillboardType::Disabled,
            })
            .collect(),
    }
    .write_to_file(&skeleton_path)
    .unwrap();
    let pose = |translation: Vec3| Transform {
        scale: Vec3::ONE,
        rotation: Quat::from_rotation_x(0.2),
        translation,
    };
    let clip = MotionClip {
        name: "stock".to_string(),
        sample_rate_hz: 60,
        skeleton: read_motion_skeleton(&skeleton_path).unwrap(),
        frames: limbs
            .iter()
            .map(|[kata, stick]| MotionFrame {
                local_transforms: vec![
                    pose(Vec3::ZERO),
                    pose(Vec3::ZERO),
                    pose(Vec3::ZERO),
                    pose(*kata),
                    pose(*stick),
                ],
            })
            .collect(),
    };

    write_motion_clip_as_nuanmb_with_options(
        &clip,
        None,
        &output_path,
        NuanmbWriteOptions {
            omit_ath_helper_bones: true,
            channel_layout: ChannelLayout::Stock { additive },
        },
    )
    .unwrap();

    let Anim::V12 { tracks, .. } = Anim::from_file(&output_path).unwrap() else {
        panic!("expected Anim v1.2");
    };
    let layout = tracks
        .elements
        .iter()
        .map(|track| {
            let props = track
                .properties
                .elements
                .iter()
                .map(|p| p.name.to_string_lossy())
                .collect();
            (track.name.to_string_lossy(), props)
        })
        .collect();
    let read_back =
        read_nuanmb_as_motion_clip(&output_path, &skeleton_path, "stock".to_string()).unwrap();
    (layout, read_back)
}

fn layout_row(name: &str, props: &[&str]) -> (String, Vec<String>) {
    (
        name.to_string(),
        props.iter().map(|p| p.to_string()).collect(),
    )
}

/// Aiming direction items are offsets from identity: zero limb translation is
/// the base, so limbs are rotation-only, as in stock `aimingmain_sht_gnd_lf`.
#[test]
fn nuanmb_writer_stock_layout_drops_identity_channels_of_additive_items() {
    let (layout, read_back) = write_stock_layout(true, &[[Vec3::ZERO, Vec3::ZERO]; 2]);

    assert_eq!(
        layout,
        vec![
            layout_row(
                "GBL_RT",
                &[
                    "CompensateScale",
                    "Scale",
                    "Rotate",
                    "Translate",
                    "Visibility"
                ]
            ),
            layout_row(
                "CENTER_RT",
                &["CompensateScale", "Rotate", "Translate", "Visibility"]
            ),
            layout_row(
                "BASE",
                &["CompensateScale", "Rotate", "Translate", "Visibility"]
            ),
            layout_row("KATA_R", &["CompensateScale", "Rotate", "Visibility"]),
            layout_row("STICK", &["CompensateScale", "Rotate", "Visibility"]),
        ]
    );
    assert!(read_back.frames[1].local_transforms[3]
        .rotation
        .abs_diff_eq(Quat::from_rotation_x(0.2), 1.0e-5));
}

/// A full-pose clip drops a channel only when it stays at the skeleton rest:
/// a resting limb is rotation-only, a bone that moves keeps Translate.
#[test]
fn nuanmb_writer_stock_layout_keeps_translate_of_moving_bones() {
    let moved = STOCK_LIMB_REST + Vec3::new(0.5, 0.0, 0.0);
    let (layout, read_back) = write_stock_layout(
        false,
        &[[STOCK_LIMB_REST, STOCK_LIMB_REST], [STOCK_LIMB_REST, moved]],
    );

    assert_eq!(
        layout[3],
        layout_row("KATA_R", &["CompensateScale", "Rotate", "Visibility"])
    );
    assert_eq!(
        layout[4],
        layout_row(
            "STICK",
            &["CompensateScale", "Rotate", "Translate", "Visibility"]
        )
    );
    assert!(read_back.frames[1].local_transforms[3]
        .translation
        .abs_diff_eq(STOCK_LIMB_REST, 1.0e-5));
    assert!(read_back.frames[1].local_transforms[4]
        .translation
        .abs_diff_eq(moved, 1.0e-5));
}

#[test]
fn nuanmb_encoder_preserves_template_non_transform_groups() {
    let directory = tempfile::tempdir().unwrap();
    let template_path = directory.path().join("template.nuanmb");
    let output_path = directory.path().join("output.nuanmb");
    let template = AnimData {
        major_version: 1,
        minor_version: 2,
        name: None,
        final_frame_index: 0.0,
        groups: vec![GroupData {
            group_type: GroupType::Visibility,
            nodes: vec![NodeData {
                name: "body_mesh".to_string(),
                tracks: vec![TrackData {
                    name: "Visibility".to_string(),
                    compensate_scale: false,
                    transform_flags: TransformFlags::default(),
                    values: TrackValues::Boolean(vec![true]),
                }],
            }],
        }],
    };
    template
        .to_anim_v12_compressed()
        .unwrap()
        .write_to_file(&template_path)
        .unwrap();

    write_motion_clip_as_nuanmb(&test_motion_clip(), Some(&template_path), &output_path).unwrap();

    let output = AnimData::from_file(&output_path).unwrap();
    assert!(output
        .groups
        .iter()
        .any(|group| group.group_type == GroupType::Visibility));
    let transform = output
        .groups
        .iter()
        .find(|group| group.group_type == GroupType::Transform)
        .unwrap();
    assert_eq!(transform.nodes.len(), 1);
    let track = &transform.nodes[0].tracks[0];
    assert_eq!(
        track.transform_flags,
        TransformFlags::default(),
        "bridge output must retain explicit scale, rotation, and translation channels"
    );
    assert_eq!(output.final_frame_index, 1.0);
}

#[test]
fn bridge_manifest_rejects_reference_skeleton_fingerprint_mismatch() {
    let manifest = CascadeurBridgeManifest::from_motion_clip(&test_motion_clip()).unwrap();
    let mismatched_skeleton = MotionSkeleton {
        bones: vec![
            MotionBone {
                name: "ROOT".to_string(),
                parent_index: None,
                rest_local: identity_transform(),
            },
            MotionBone {
                name: "EXTRA".to_string(),
                parent_index: Some(0),
                rest_local: identity_transform(),
            },
        ],
    };

    let error = manifest
        .validate_reference_skeleton(&mismatched_skeleton)
        .unwrap_err()
        .to_string();
    assert!(error.contains("fingerprint"), "unexpected error: {error}");
}

#[test]
fn cascadeur_bridge_writes_one_named_fbx_animation_stack() {
    let directory = tempfile::tempdir().unwrap();

    let bridge = write_cascadeur_bridge(directory.path(), &test_motion_clip()).unwrap();
    let scene = ufbx::load_file(
        bridge.motion_fbx_path.to_str().unwrap(),
        ufbx::LoadOpts::default(),
    )
    .unwrap_or_else(|error| {
        panic!(
            "failed to load {}: {} — {}",
            bridge.motion_fbx_path.display(),
            error.description,
            error.info()
        )
    });

    assert_eq!(scene.anim_stacks.len(), 1);
    assert_eq!(scene.anim_stacks[0].element.name, "edited_action");
}

#[test]
fn cascadeur_bridge_writes_complete_fbx_scene_metadata() {
    let directory = tempfile::tempdir().unwrap();
    let bridge = write_cascadeur_bridge(directory.path(), &test_motion_clip()).unwrap();
    let bytes = std::fs::read(&bridge.motion_fbx_path).unwrap();

    for required_node in [
        b"FileId".as_slice(),
        b"EncryptionType".as_slice(),
        b"CreationTimeStamp".as_slice(),
        b"SceneInfo".as_slice(),
        b"TimeMode".as_slice(),
        b"TimeSpanStart".as_slice(),
        b"TimeSpanStop".as_slice(),
        b"CustomFrameRate".as_slice(),
        b"Takes".as_slice(),
        b"Current".as_slice(),
        b"ActiveAnimStackName".as_slice(),
        b"LocalTime".as_slice(),
        b"ReferenceTime".as_slice(),
        b"edited_action".as_slice(),
    ] {
        assert!(
            bytes
                .windows(required_node.len())
                .any(|window| window == required_node),
            "missing required FBX scene metadata node {:?}",
            String::from_utf8_lossy(required_node),
        );
    }
}

#[test]
fn cascadeur_bridge_reader_recovers_sampled_local_transforms() {
    let directory = tempfile::tempdir().unwrap();
    let source = test_motion_clip();
    let bridge = write_cascadeur_bridge(directory.path(), &source).unwrap();

    let (imported, report) = read_cascadeur_bridge(
        &bridge.motion_fbx_path,
        &bridge.manifest_path,
        &source.skeleton,
        Some("edited_action"),
        RigBindingPolicy::ExactHierarchy,
    )
    .unwrap();

    assert_eq!(report.matched_bones, vec!["ROOT"]);
    assert_eq!(imported.frames.len(), source.frames.len());
    assert!(imported.frames[1].local_transforms[0]
        .translation
        .abs_diff_eq(Vec3::new(1.0, 0.0, 0.0), 1.0e-4));
    let dot = imported.frames[1].local_transforms[0]
        .rotation
        .dot(source.frames[1].local_transforms[0].rotation)
        .abs();
    assert!(dot > 0.9999, "rotation dot product was {dot}");
}

#[test]
fn cascadeur_bridge_preserves_namespace_bone_names() {
    let directory = tempfile::tempdir().unwrap();
    let mut source = test_motion_clip();
    source.skeleton.bones[0].name = "rig:ROOT".to_string();

    let bridge = write_cascadeur_bridge(directory.path(), &source).unwrap();
    let (imported, report) = read_cascadeur_bridge(
        &bridge.motion_fbx_path,
        &bridge.manifest_path,
        &source.skeleton,
        Some("edited_action"),
        RigBindingPolicy::ExactHierarchy,
    )
    .unwrap();

    assert_eq!(report.matched_bones, vec!["rig:ROOT"]);
    assert_eq!(imported.skeleton.bones[0].name, "rig:ROOT");
}

#[test]
fn global_service_exports_and_imports_a_parseable_nuanmb() {
    let (directory, skeleton_path, animation_path) = write_sparse_transform_fixture();
    let bridge_dir = directory.path().join("bridge");
    let output_path = directory.path().join("imported.nuanmb");

    let exported = export_nuanmb_to_cascadeur_bridge(NuanmbToCascadeurRequest {
        nuanmb_path: animation_path.to_string_lossy().to_string(),
        nusktb_path: skeleton_path.to_string_lossy().to_string(),
        output_directory: bridge_dir.to_string_lossy().to_string(),
        action_name: Some("cascadeur_action".to_string()),
    })
    .unwrap();
    assert_eq!(exported.action_name, "cascadeur_action");

    let imported = import_cascadeur_bridge_to_nuanmb(CascadeurToNuanmbRequest {
        fbx_path: bridge_dir.join("motion.fbx").to_string_lossy().to_string(),
        bridge_manifest_path: bridge_dir.join("bridge.json").to_string_lossy().to_string(),
        nusktb_path: skeleton_path.to_string_lossy().to_string(),
        output_nuanmb_path: output_path.to_string_lossy().to_string(),
        animation_stack_name: Some("cascadeur_action".to_string()),
        template_nuanmb_path: Some(animation_path.to_string_lossy().to_string()),
        rig_binding_policy: RigBindingPolicy::ExactHierarchy,
    })
    .unwrap();
    assert_eq!(imported.frame_count, 1);

    let parsed = AnimData::from_file(output_path).unwrap();
    assert_eq!((parsed.major_version, parsed.minor_version), (1, 2));
}

#[test]
#[ignore = "requires SSBH_MOTION_REAL_NUANMB and SSBH_MOTION_REAL_NUSKTB"]
fn real_gyan_nuanmb_roundtrips_through_cascadeur_bridge() {
    let nuanmb_path = std::env::var("SSBH_MOTION_REAL_NUANMB").unwrap();
    let nusktb_path = std::env::var("SSBH_MOTION_REAL_NUSKTB").unwrap();
    let source = read_nuanmb_as_motion_clip(
        std::path::Path::new(&nuanmb_path),
        std::path::Path::new(&nusktb_path),
        "gyan_real".to_string(),
    )
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let bridge = write_cascadeur_bridge(directory.path(), &source).unwrap();
    let (from_fbx, _) = read_cascadeur_bridge(
        &bridge.motion_fbx_path,
        &bridge.manifest_path,
        &source.skeleton,
        Some("gyan_real"),
        RigBindingPolicy::ExactHierarchy,
    )
    .unwrap();
    let output_path = directory.path().join("roundtrip.nuanmb");
    write_motion_clip_as_nuanmb(&from_fbx, None, &output_path).unwrap();
    let rebuilt = read_nuanmb_as_motion_clip(
        &output_path,
        std::path::Path::new(&nusktb_path),
        "gyan_rebuilt".to_string(),
    )
    .unwrap();

    assert_eq!(rebuilt.frames.len(), source.frames.len());
    assert_eq!(rebuilt.skeleton.bones.len(), source.skeleton.bones.len());
    for (frame_index, ((expected_frame, fbx_frame), actual_frame)) in source
        .frames
        .iter()
        .zip(&from_fbx.frames)
        .zip(&rebuilt.frames)
        .enumerate()
    {
        for (bone_index, ((expected, from_fbx), actual)) in expected_frame
            .local_transforms
            .iter()
            .zip(&fbx_frame.local_transforms)
            .zip(&actual_frame.local_transforms)
            .enumerate()
        {
            assert!(
                expected.translation.abs_diff_eq(actual.translation, 2.0e-3),
                "frame {frame_index} bone {bone_index} '{}' translation changed: source={:?}, fbx={:?}, rebuilt={:?}",
                source.skeleton.bones[bone_index].name,
                expected.translation,
                from_fbx.translation,
                actual.translation,
            );
            assert!(
                expected.scale.abs_diff_eq(actual.scale, 2.0e-3),
                "frame {frame_index} bone {bone_index} scale changed"
            );
            assert!(
                expected.rotation.dot(actual.rotation).abs() > 0.9999,
                "frame {frame_index} bone {bone_index} rotation changed"
            );
        }
    }
}
