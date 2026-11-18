//! Exercise the public native linker against private source/ISA expectations.
//! No game bytes, unit identifiers or native address tables are compiled here.

use app_lib::format::force_native_reloc::{
    load_relocated_elf, ImportBinding, ImportKind, RelocatedImage, SegmentPlacement,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn fixture() -> Option<Value> {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../local-note/force-nz999-port/evidence")
        });
    let path = root.join("reloc-fixture.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required relocation fixture is missing: {}",
            path.display()
        );
        return None;
    }
    let value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(value["schema"], "force-relocation-oracle-v1");
    Some(value)
}

fn input(case: &Value) -> (Vec<u8>, Vec<SegmentPlacement>, Vec<ImportBinding>) {
    let elf = fs::read(case["elf"].as_str().unwrap()).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&elf)),
        case["elfSha256"].as_str().unwrap()
    );
    (
        elf,
        serde_json::from_value(case["placements"].clone()).unwrap(),
        serde_json::from_value(case["bindings"].clone()).unwrap(),
    )
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn put(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn segment_hashes(image: &RelocatedImage) -> Vec<String> {
    image
        .segments
        .iter()
        .map(|s| format!("{:x}", Sha256::digest(s.bytes())))
        .collect()
}

#[test]
fn actual_loaded_images_match_independent_four_layout_oracle() {
    let Some(fixture) = fixture() else {
        return;
    };
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    let mut source_hashes = std::collections::BTreeMap::new();
    for case in cases {
        let (elf, placements, bindings) = input(case);
        let original = elf.clone();
        let image = load_relocated_elf(&elf, &placements, &bindings).unwrap();
        assert_eq!(
            image.module_relocation_records as u64,
            case["moduleRelocationRecords"].as_u64().unwrap()
        );
        assert_eq!(
            image.module_relocation_patches as u64,
            case["moduleRelocationPatches"].as_u64().unwrap()
        );
        assert_eq!(
            serde_json::to_value(&image.patches).unwrap(),
            case["patches"]
        );
        assert_eq!(
            serde_json::to_value(&image.imports).unwrap(),
            case["imports"]
        );
        assert_eq!(image.image_sha256, case["elfSha256"].as_str().unwrap());
        let aggregate: usize = image.segments.iter().map(|s| s.bytes().len()).sum();
        assert!(aggregate <= 64 * 1024 * 1024);
        for expected in case["segments"].as_array().unwrap() {
            let index = expected["programIndex"].as_u64().unwrap() as usize;
            let segment = image
                .segments
                .iter()
                .find(|s| s.program_index == index)
                .unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(segment.bytes())),
                expected["sha256"].as_str().unwrap()
            );
            assert_eq!(segment.bytes().len(), segment.memory_bytes as usize);
            assert!(segment.bytes()[segment.file_bytes as usize..]
                .iter()
                .all(|&b| b == 0));
            assert_eq!(
                image
                    .translate_address(segment.preferred_address, segment.memory_bytes as usize)
                    .unwrap(),
                segment.runtime_address
            );
            if segment.flags & 1 != 0 {
                assert_eq!(
                    image
                        .translate_code_pointer(segment.preferred_address | 1)
                        .unwrap(),
                    segment.runtime_address | 1
                );
            } else {
                assert!(image
                    .translate_code_pointer(segment.preferred_address | 1)
                    .is_err());
            }
        }
        let table = case["memberTableRuntimeAddress"].as_u64().unwrap() as u32;
        for (i, expected) in case["memberTableWords"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            assert_eq!(
                u64::from(image.read_u32(table + i as u32 * 4).unwrap()),
                expected.as_u64().unwrap()
            );
        }
        assert!(image.read_u32(0).is_err());
        assert!(image
            .translate_address(image.segments[0].preferred_address + 4, usize::MAX)
            .is_err());
        assert_eq!(elf, original);
        source_hashes
            .entry(image.image_sha256.clone())
            .or_insert_with(Vec::new)
            .push(placements[0].runtime_address);
    }
    // Both source images are independently tested at two distinct runtime bases.
    assert_eq!(source_hashes.len(), 2);
    for bases in source_hashes.values() {
        assert_eq!(bases.len(), 2);
        assert_ne!(bases[0], bases[1]);
    }
}

#[test]
fn malformed_link_requests_leave_source_and_prior_images_unchanged() {
    let Some(fixture) = fixture() else {
        return;
    };
    for case in fixture["cases"].as_array().unwrap() {
        let (elf, placements, bindings) = input(case);
        let before = elf.clone();
        let baseline = load_relocated_elf(&elf, &placements, &bindings).unwrap();
        let baseline_hashes = segment_hashes(&baseline);

        let mut missing = bindings.clone();
        missing.pop();
        assert!(load_relocated_elf(&elf, &placements, &missing).is_err());
        let mut duplicate = placements.clone();
        duplicate.push(placements[0]);
        assert!(load_relocated_elf(&elf, &duplicate, &bindings).is_err());
        let mut overlap = placements.clone();
        overlap[1].runtime_address = overlap[0].runtime_address;
        assert!(load_relocated_elf(&elf, &overlap, &bindings).is_err());
        let mut wrap = placements.clone();
        wrap[0].runtime_address = 0xffff_fff0;
        assert!(load_relocated_elf(&elf, &wrap, &bindings).is_err());
        let mut extra = bindings.clone();
        extra.push(ImportBinding {
            library_nid: u32::MAX,
            ..bindings[0]
        });
        assert!(load_relocated_elf(&elf, &placements, &extra).is_err());
        let mut null = bindings.clone();
        null[0].target_address = 0;
        assert!(load_relocated_elf(&elf, &placements, &null).is_err());
        let mut wrong_isa = bindings.clone();
        wrong_isa
            .iter_mut()
            .find(|b| b.kind == ImportKind::Function)
            .unwrap()
            .target_address = 2;
        assert!(load_relocated_elf(&elf, &placements, &wrong_isa).is_err());

        let location = |name: &str| case[name].as_u64().unwrap() as usize;
        let memory_at = location("firstLoadMemorySizeFileOffset");
        let opcode_at = location("corruptOpcodeFileOffset");
        let record_at = location("firstRelocationRecordFileOffset");
        let pool_at = location("firstImportReferenceFileOffset");
        for (at, value) in [
            (memory_at, 64 * 1024 * 1024 + 1),
            (opcode_at, 0),
            (record_at, (word(&elf, record_at) & !0xff00) | 0xff00),
            (pool_at, 0xffff_fff0),
        ] {
            let mut bad = elf.clone();
            put(&mut bad, at, value);
            let bad_before = bad.clone();
            assert!(
                load_relocated_elf(&bad, &placements, &bindings).is_err(),
                "malformed field {at:#x} was accepted"
            );
            assert_eq!(bad, bad_before);
        }
        let mut repeated = elf.clone();
        repeated[record_at + 12..record_at + 24].copy_from_slice(&elf[record_at..record_at + 12]);
        assert!(load_relocated_elf(&repeated, &placements, &bindings).is_err());
        assert!(load_relocated_elf(&elf[..51], &placements, &bindings).is_err());
        assert_eq!(elf, before);
        assert_eq!(segment_hashes(&baseline), baseline_hashes);
    }
}

#[test]
fn rejects_preallocation_memory_amplification_before_full_inspection() {
    let mut elf = vec![0u8; 52 + 2 * 32];
    elf[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    put(&mut elf, 28, 52);
    elf[42..44].copy_from_slice(&32u16.to_le_bytes());
    elf[44..46].copy_from_slice(&2u16.to_le_bytes());
    put(&mut elf, 52, 1);
    put(&mut elf, 84, 1);
    put(&mut elf, 52 + 20, 64 * 1024 * 1024);
    put(&mut elf, 84 + 20, 1);
    let original = elf.clone();
    let error = load_relocated_elf(&elf, &[], &[]).unwrap_err();
    assert!(error.contains("64 MiB"), "wrong rejection: {error}");
    assert_eq!(elf, original);
}
