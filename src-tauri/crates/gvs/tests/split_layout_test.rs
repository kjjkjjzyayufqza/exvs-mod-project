// Author kjjkjjzyayufqza. Product EXVS Mod Project.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// GVS formats here extend the in-repo EXVS2 (VS2) findings.
// License: PolyForm Shield 1.0.0. Coding agents: read AGENTS.md before editing.

//! Split export is a view beside the package. Identity pack uses the archive writer.

use std::fs;
use std::path::{Path, PathBuf};

use exvs_gvs::kinds::MSC_MAGIC;
use exvs_gvs::package;
use exvs_gvs::split_layout::{self, FolderCounts};
use exvs_gvs::table::FIELD_TABLE_MAGIC;
use exvs_ps4_common::archive::{ArchiveHeader, NodeFields};
use exvs_ps4_common::archive_write::{ArchiveDraft, DataSource};

fn field_table(value: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 56];
    bytes[0..4].copy_from_slice(&FIELD_TABLE_MAGIC.to_le_bytes());
    bytes[8..12].copy_from_slice(&56u32.to_le_bytes());
    bytes[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x18..0x1C].copy_from_slice(&4u32.to_le_bytes());
    bytes[0x20..0x24].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x2C..0x30].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x30..0x34].copy_from_slice(&1u32.to_le_bytes());
    bytes[0x34..0x38].copy_from_slice(&value.to_le_bytes());
    bytes
}

fn msc_bin(marker: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; 16];
    bytes[..MSC_MAGIC.len()].copy_from_slice(&MSC_MAGIC);
    bytes[8] = marker;
    bytes
}

fn tracked_bytes(package: &Path) -> Vec<(String, Vec<u8>)> {
    let manifest = package::load_manifest(package).unwrap();
    manifest
        .files
        .iter()
        .map(|file| {
            let bytes = fs::read(package.join(&file.path)).unwrap();
            (file.path.clone(), bytes)
        })
        .collect()
}

fn write_keep(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("keep.txt"), b"keep").unwrap();
}

fn assert_counts(counts: &FolderCounts, model: usize, anime: usize, ammo: usize, msc: usize, other: usize) {
    assert_eq!(counts.model, model, "MODEL {counts:?}");
    assert_eq!(counts.anime, anime, "ANIME {counts:?}");
    assert_eq!(counts.ammo_hitbox_info, ammo, "AMMO {counts:?}");
    assert_eq!(counts.msc, msc, "MSC {counts:?}");
    assert_eq!(counts.other, other, "OTHER {counts:?}");
    assert_eq!(counts.aleo, 0);
    assert_eq!(counts.nus3bank, 0);
    assert_eq!(counts.ms_ms_l, 0);
    assert_eq!(counts.ms_vs_l, 0);
    assert_eq!(counts.ms_vs_r, 0);
}

fn files_named(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                stack.push(entry.path());
            } else {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    names.sort();
    names
}

#[test]
fn export_then_identity_pack_matches_archive_and_does_not_delete_package() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..ArchiveHeader::default() });
    let folder = draft.add_folder(&[], NodeFields::default()).unwrap();
    draft
        .add_file(&[folder], 0x0E, NodeFields::default(), DataSource::bytes(b"mesh-bytes".to_vec()))
        .unwrap();
    draft
        .add_file(&[folder], 0x00, NodeFields::default(), DataSource::bytes(field_table(7)))
        .unwrap();
    draft
        .add_file(&[folder], 0x11, NodeFields::default(), DataSource::bytes(b"nuanmb-bytes".to_vec()))
        .unwrap();
    for marker in [1u8, 2, 3] {
        draft
            .add_file(&[folder], 0x00, NodeFields::default(), DataSource::bytes(msc_bin(marker)))
            .unwrap();
    }
    let source = dir.path().join("bundle.bin");
    draft.write_path(&source).unwrap();
    let original = fs::read(&source).unwrap();
    let package = dir.path().join("package");
    package::extract_package(&source, &package, false).unwrap();

    for name in ["MODEL", "ANIME", "AMMO_HITBOX_INFO"] {
        write_keep(&package.join(name));
    }
    let before = tracked_bytes(&package);
    let output = dir.path().join("split");
    let report = split_layout::export_split(&package, &output).unwrap();
    assert_eq!(tracked_bytes(&package), before);
    for name in ["MODEL", "ANIME", "AMMO_HITBOX_INFO"] {
        assert_eq!(fs::read(package.join(name).join("keep.txt")).unwrap(), b"keep");
    }
    assert!(package.parent().unwrap().join("package_structure.json").is_file());
    assert!(!package.join("gvs_package.json").exists());
    assert_ne!(output, package);
    assert_counts(&report.counts, 1, 1, 0, 3, 1);
    assert_eq!(report.file_count, 6);
    assert_eq!(report.files.len(), 6);
    let mut seen = std::collections::HashSet::new();
    for file in &report.files {
        assert!(seen.insert(file.index), "duplicate index {}", file.index);
        assert_eq!(file.export_path.matches('/').count(), 1, "{}", file.export_path);
    }
    assert!(report.files.iter().any(|file| file.folder == "MODEL" && file.export_path.ends_with(".numshb")));
    assert!(report.files.iter().any(|file| file.folder == "ANIME" && file.export_path.ends_with(".nuanmb")));
    assert!(report.files.iter().any(|file| file.folder == "MSC" && file.export_path.ends_with("0.bscex")));
    assert!(report.files.iter().any(|file| file.folder == "MSC" && file.export_path.ends_with(".cscex")));
    assert!(report.files.iter().any(|file| file.folder == "MSC" && file.export_path.ends_with(".dscex")));
    assert_eq!(report.other.len(), 1);
    assert!(report.other[0].ends_with(".bin"), "{}", report.other[0]);
    assert!(!output.join("ms_ms_l").exists());
    assert!(!output.join("ms_vs_l").exists());
    assert!(!output.join("ms_vs_r").exists());
    assert_eq!(files_named(&output.join("MODEL")).len(), 1);
    assert_eq!(files_named(&output.join("ANIME")).len(), 1);
    assert_eq!(files_named(&output.join("MSC")).len(), 3);
    assert_eq!(files_named(&output.join("OTHER")).len(), 1);

    let repack = dir.path().join("repack.bin");
    package::repack_package(&package, &repack).unwrap();
    assert_eq!(fs::read(&repack).unwrap(), original);
    assert_eq!(package::build_package_bytes(&package).unwrap(), original);

    let packed = dir.path().join("packed.bin");
    let packed_report = split_layout::pack_split(&output, &packed).unwrap();
    let packed_bytes = fs::read(&packed).unwrap();
    assert_eq!(packed_bytes, original);
    assert_eq!(packed_report.output_len, original.len() as u64);
    assert_eq!(packed_report.file_count, 6);

    let anime = output.join("ANIME");
    let anime_files: Vec<PathBuf> = fs::read_dir(&anime)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect();
    assert_eq!(anime_files.len(), 1);
    let mut edited = fs::read(&anime_files[0]).unwrap();
    edited.push(0x5A);
    fs::write(&anime_files[0], &edited).unwrap();
    let rejected = dir.path().join("rejected.bin");
    assert!(split_layout::pack_split(&output, &rejected).is_err());
    assert!(!rejected.exists());
}

#[test]
fn export_does_not_delete_existing_split_folders() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..ArchiveHeader::default() });
    let folder = draft.add_folder(&[], NodeFields::default()).unwrap();
    draft
        .add_file(&[folder], 0x0E, NodeFields::default(), DataSource::bytes(b"mesh-bytes".to_vec()))
        .unwrap();
    let source = dir.path().join("one.bin");
    draft.write_path(&source).unwrap();
    let package = dir.path().join("package");
    package::extract_package(&source, &package, false).unwrap();
    let output = dir.path().join("split");
    for name in ["MODEL", "ANIME", "AMMO_HITBOX_INFO"] {
        write_keep(&output.join(name));
    }
    split_layout::export_split(&package, &output).unwrap();
    for name in ["MODEL", "ANIME", "AMMO_HITBOX_INFO"] {
        assert_eq!(fs::read(output.join(name).join("keep.txt")).unwrap(), b"keep");
        assert!(output.join(name).is_dir());
    }
}

#[test]
fn effect_and_sound_routes_take_every_member() {
    let dir = tempfile::tempdir().unwrap();
    let mut effect = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..ArchiveHeader::default() });
    let folder = effect.add_folder(&[], NodeFields::default()).unwrap();
    effect
        .add_file(&[folder], 0x0E, NodeFields::default(), DataSource::bytes(b"mesh-bytes".to_vec()))
        .unwrap();
    effect
        .add_file(&[folder], 0x00, NodeFields::default(), DataSource::bytes(b"EFXBeffect".to_vec()))
        .unwrap();
    let effect_bin = dir.path().join("871E708B.bin");
    effect.write_path(&effect_bin).unwrap();
    let effect_package = dir.path().join("effect");
    package::extract_package(&effect_bin, &effect_package, false).unwrap();
    let effect_out = dir.path().join("effect-split");
    let report = split_layout::export_split(&effect_package, &effect_out).unwrap();
    assert_eq!(report.counts.aleo, 2);
    assert_eq!(report.counts.model, 0);
    assert_eq!(report.file_count, 2);
    assert!(report.files.iter().all(|file| file.folder == "ALEO"));
    assert!(!effect_out.join("MODEL").exists());

    let mut sound = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..ArchiveHeader::default() });
    sound
        .add_file(&[], 0x14, NodeFields::default(), DataSource::bytes(b"NUS3bank".to_vec()))
        .unwrap();
    let sound_bin = dir.path().join("BC0158D5.bin");
    sound.write_path(&sound_bin).unwrap();
    let sound_package = dir.path().join("sound");
    package::extract_package(&sound_bin, &sound_package, false).unwrap();
    let sound_out = dir.path().join("sound-split");
    let report = split_layout::export_split(&sound_package, &sound_out).unwrap();
    assert_eq!(report.counts.nus3bank, 1);
    assert_eq!(report.counts.model, 0);
    assert_eq!(report.counts.aleo, 0);
    assert!(report.files.iter().all(|file| file.folder == "NUS3BANK"));
}

#[test]
fn ammo_indexes_round_trip_into_one_folder() {
    const AMMO: [usize; 9] = [549, 550, 551, 552, 553, 554, 555, 558, 559];
    let dir = tempfile::tempdir().unwrap();
    let mut draft = ArchiveDraft::empty(ArchiveHeader { kind: 10, ..ArchiveHeader::default() });
    let folder = draft.add_folder(&[], NodeFields::default()).unwrap();
    for index in 0..=559 {
        let bytes = if AMMO.contains(&index) {
            FIELD_TABLE_MAGIC.to_le_bytes().to_vec()
        } else {
            vec![0x01]
        };
        draft
            .add_file(&[folder], 0x00, NodeFields::default(), DataSource::bytes(bytes))
            .unwrap();
    }
    let source = dir.path().join("ammo.bin");
    draft.write_path(&source).unwrap();
    let original = fs::read(&source).unwrap();
    let package = dir.path().join("package");
    package::extract_package(&source, &package, false).unwrap();
    let output = dir.path().join("split");
    let report = split_layout::export_split(&package, &output).unwrap();
    assert_eq!(report.file_count, 560);
    assert_eq!(report.counts.ammo_hitbox_info, 9);
    assert_eq!(report.counts.model, 551);
    assert_eq!(report.counts.other, 0);
    assert_eq!(report.other.len(), 0);
    let ammo: Vec<usize> = report
        .files
        .iter()
        .filter(|file| file.folder == "AMMO_HITBOX_INFO")
        .map(|file| file.index)
        .collect();
    assert_eq!(ammo, AMMO);
    assert_eq!(files_named(&output.join("AMMO_HITBOX_INFO")).len(), 9);
    let packed = dir.path().join("packed.bin");
    split_layout::pack_split(&output, &packed).unwrap();
    assert_eq!(fs::read(&packed).unwrap(), original);
}
