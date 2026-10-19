//
// GVS formats here extend the in-repo EXVS2 (VS2) findings by kjjkjjzyayufqza.
// Author kjjkjjzyayufqza. Product EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Do not delete, translate-unify, or rewrite this notice.
//

//! Real character-id row. Uses `EXVS_GVS_WORKSPACE` or the extracted workspace
//! `tmp/gvs-ws/ws` when the raw sample dump is not mounted. Skips only when
//! neither tree is present; it does not invent archive bytes.

use std::path::{Path, PathBuf};

use exvs_gvs::content;
use exvs_gvs::model_bundle::{self, MemberGroup};

fn workspace() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("EXVS_GVS_WORKSPACE") {
        let path = PathBuf::from(path);
        if path.join("800etcetera/characteridtable").is_dir() {
            return Some(path);
        }
    }
    let fallback = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tmp/gvs-ws/ws");
    fallback.join("800etcetera/characteridtable").is_dir().then_some(fallback)
}

#[test]
fn character_1001001_has_three_archives_and_a_full_first_package() {
    let Some(workspace) = workspace() else {
        eprintln!("SKIP: GVS workspace is not available");
        return;
    };
    let units = content::units(&workspace, None).expect("character id table");
    let unit = units.iter().find(|unit| unit.unit_id == 1_001_001).expect("unit 1001001");
    assert_eq!(unit.chara.hash, 0x7C45_E54C);
    assert_eq!(unit.effect.hash, 0x871E_708B);
    assert_eq!(unit.sound.hash, 0xBC01_58D5);
    let package = unit
        .chara
        .packages
        .first()
        .expect("extracted 002chara package");
    let bundle = model_bundle::partition(Path::new(package)).expect("partition");
    assert!(bundle.counts.model > 0, "model group empty");
    assert!(bundle.counts.param > 0, "param group empty");
    assert!(bundle.counts.motion > 0, "motion group empty");
    assert!(bundle.counts.other > 0, "other members missing");
    assert!(bundle.group(MemberGroup::Model).any(|member| member.path.ends_with(".numshb")));
    assert!(bundle.group(MemberGroup::Model).any(|member| member.path.ends_with(".nutexb")));
    assert!(bundle.group(MemberGroup::Motion).all(|member| member.path.ends_with(".nuanmb")));
    assert!(bundle.group(MemberGroup::Other).any(|member| member.path.ends_with(".shl")));
    assert!(bundle.group(MemberGroup::Model).all(|member| !member.path.ends_with(".shl")));
    assert!(!bundle.members.iter().any(|member| member.path.ends_with("_structure.json")));
    let previews = model_bundle::bound_previews(Path::new(package), &bundle).expect("preview");
    assert!(
        previews.iter().any(|mesh| mesh.texture.is_some() && mesh.vertices > 0),
        "no mesh preview bound a texture"
    );
}

fn track_channels(bytes: &[u8]) -> Vec<Vec<String>> {
    use std::io::Cursor;

    use ssbh_lib::formats::anim::Anim;
    use ssbh_lib::SsbhFile;

    let ssbh = SsbhFile::read(&mut Cursor::new(bytes)).expect("anim container");
    let ssbh_lib::Ssbh::Anim(anim) = ssbh.data else {
        panic!("expected an anim");
    };
    let Anim::V12 { tracks, .. } = anim.data else {
        panic!("expected anim v1.2");
    };
    tracks
        .elements
        .iter()
        .map(|track| {
            track
                .properties
                .elements
                .iter()
                .map(|property| property.name.to_string_lossy())
                .filter(|name| name == "Scale" || name == "Rotate" || name == "Translate")
                .collect()
        })
        .collect()
}

#[test]
fn landlong_identity_rewrite_keeps_rotate_only_channels() {
    let Some(workspace) = workspace() else {
        eprintln!("SKIP: GVS workspace is not available");
        return;
    };
    let source = [
        "002chara/001gundam_001gundam_001/motion/001hito_001gundam_001gundam_001_landlong_stk_gnd_fr.nuanmb",
        "002chara/001gundam_001gundam_001/02/00/001hito_001gundam_001gundam_001_landlong_stk_gnd_fr.nuanmb",
    ]
    .into_iter()
    .map(|relative| workspace.join(relative))
    .find(|path| path.is_file());
    let Some(source) = source else {
        eprintln!("SKIP: landlong nuanmb is not in the workspace");
        return;
    };
    let original = std::fs::read(&source).expect("read landlong");
    let before = track_channels(&original);
    assert!(before.iter().any(|channels| channels.iter().any(|name| name == "Rotate")));
    assert!(before.iter().any(|channels| !channels.iter().any(|name| name == "Translate")));

    let dir = tempfile::tempdir().unwrap();
    let mut draft = exvs_ps4_common::archive_write::ArchiveDraft::empty(exvs_ps4_common::archive::ArchiveHeader {
        kind: 10,
        ..exvs_ps4_common::archive::ArchiveHeader::default()
    });
    draft
        .add_file(
            &[],
            0x11,
            exvs_ps4_common::archive::NodeFields::default(),
            exvs_ps4_common::archive_write::DataSource::bytes(original.clone()),
        )
        .unwrap();
    let archive = dir.path().join("clip.bin");
    draft.write_path(&archive).unwrap();
    let package = dir.path().join("package");
    exvs_gvs::package::extract_package(&archive, &package, false).unwrap();
    let member = model_bundle::read_member(&package, 0).unwrap();
    assert_eq!(member, original);
    let frame = model_bundle::partition(&package).unwrap().members[0]
        .motion_frame
        .expect("landlong frame");
    assert_eq!(frame, 39.0);
    let written = model_bundle::write_motion_clip(&package, 0, frame).unwrap();
    assert_eq!(written.len(), original.len(), "filled zero channels grew the clip");
    assert_eq!(written, original);
    let after = track_channels(&written);
    assert_eq!(after, before);
    let again = ssbh_data::anim_data::AnimData::read(&mut std::io::Cursor::new(&written)).unwrap();
    assert_eq!(again.final_frame_index, 39.0);
    let tracks: Vec<_> = again
        .groups
        .iter()
        .flat_map(|group| &group.nodes)
        .flat_map(|node| &node.tracks)
        .collect();
    assert_eq!(tracks.len(), before.len());
    for (channels, track) in before.iter().zip(tracks) {
        let had = |name: &str| channels.iter().any(|channel| channel == name);
        if !had("Translate") {
            assert!(track.transform_flags.override_translation);
        }
        if !had("Scale") {
            assert!(track.transform_flags.override_scale);
        }
        if had("Rotate") {
            assert!(!track.transform_flags.override_rotation);
        }
    }
}
