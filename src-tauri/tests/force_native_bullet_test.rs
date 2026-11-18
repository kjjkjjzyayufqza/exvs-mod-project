use app_lib::format::bulletparam::parse_bulletparam;
use app_lib::format::force_unit::{
    convert_force_bullet_native_rows, parse_force_unit, ForceBulletNativePlan,
    ForceBulletTable, ForceBulletWordPatch, ForceUnitBody, ForceUnitKind,
};
use std::collections::BTreeMap;

fn fixtures() -> (ForceBulletTable, Vec<u8>, Vec<u8>, Vec<ForceBulletNativePlan>) {
    let bytes = std::fs::read("D:/vita3k/gundam解包/42wpm/bullet_chr_80boss_39nzng_1.blt")
        .expect("Required real source BLT fixture is absent");
    let source = match parse_force_unit(&bytes, ForceUnitKind::Bullet).unwrap().body {
        ForceUnitBody::Bullet(value) => value,
        _ => unreachable!(),
    };
    let seed = std::fs::read("E:/XB/解包/com/file/041cpm/0x38C44F75/bulletparam.bin")
        .expect("Required native class-40 seed is absent");
    let target = std::fs::read("E:/XB/force_test/source/041cpm/900rshape_000nz999_007/bulletparam.bin")
        .expect("Required independent canonical target is absent");
    let plans = [20usize, 21, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33].iter().map(|&i| {
        ForceBulletNativePlan {
            source_key: source.row_keys[i], expected_source_factory: 6,
            target_entry_id: source.row_keys[i], seed_entry_id: 0xBCF3_AA2B,
            expected_native_class: 40,
            word_patches: vec![ForceBulletWordPatch { source_word: 16, target_field: 0x32AC_ABFB }],
            native_overrides: BTreeMap::new(),
            evidence_notes: "Compatible partial only. Source resource+64 bounds the source lifetime counter; target lifetime uses an explicitly authored time scale of 1. Other native seed fields and foreign resource references are retained for review. Source actor/render/hit equivalence is not proven.".into(),
        }
    }).collect();
    (source, seed, target, plans)
}

#[test]
fn real_class40_profile_preserves_native_rows_and_unknown_seed_fields() {
    let (source, seed_bytes, target_bytes, plans) = fixtures();
    let seeds = parse_bulletparam(&seed_bytes).unwrap();
    let seed = seeds.entries.iter().find(|entry| entry.entry_id == 0xBCF3_AA2B).unwrap();
    let before = parse_bulletparam(&target_bytes).unwrap();
    let (bytes, reports) = convert_force_bullet_native_rows(&source, &seed_bytes, &target_bytes, &plans).unwrap();
    let after = parse_bulletparam(&bytes).unwrap();
    assert_eq!(after.entries.len(), before.entries.len() + 12);
    assert!(after.entries.windows(2).all(|pair| pair[0].entry_id < pair[1].entry_id));
    for (index, original) in before.entries.iter().enumerate() {
        let output = after.entries.iter().position(|entry| entry.entry_id == original.entry_id).unwrap();
        assert_eq!(&after.entries[output], original);
        assert_eq!(after.source_entries_raw[output], before.source_entries_raw[index]);
    }
    for (plan, report) in plans.iter().zip(&reports) {
        let row = after.entries.iter().find(|entry| entry.entry_id == plan.target_entry_id).unwrap();
        let i = source.row_keys.iter().position(|&key| key == plan.source_key).unwrap();
        assert_eq!(row.commands[&0x0D6A_5CD5], 40);
        assert_eq!(row.commands[&0x32AC_ABFB], source.raw_rows[i][16]);
        for (&field, &value) in &seed.commands {
            if field != 0x32AC_ABFB { assert_eq!(row.commands[&field], value); }
        }
        assert_eq!(report.source_words, source.raw_rows[i]);
        assert_eq!(report.unmapped_source_words.len(), 69);
        assert!(!report.source_parity_proven && !report.runtime_accepted);
    }
    if let Some(root) = std::env::var_os("FORCE_BULLET_OUTPUT_ROOT") {
        let root = std::path::PathBuf::from(root);
        assert!(root.starts_with("E:/XB/force_test"), "Modding output must stay under force_test");
        assert!(!root.exists(), "Preserve prior outputs; select a fresh candidate directory");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("bulletparam-compatible-partial.bin"), bytes).unwrap();
        std::fs::write(root.join("profile.json"), serde_json::to_vec_pretty(&plans).unwrap()).unwrap();
        std::fs::write(root.join("report.json"), serde_json::to_vec_pretty(&serde_json::json!({
            "status": "COMPATIBLE_PARTIAL_FOREIGN_DEPENDENCIES_UNRESOLVED",
            "canonicalParametersModified": false, "runtimeAccepted": false,
            "sourceParityProven": false, "rows": reports
        })).unwrap()).unwrap();
    }
}

#[test]
fn native_profile_rejects_ambiguous_identity_and_invalid_type_projection() {
    let (mut source, seed, target, plans) = fixtures();
    let mut bad = plans.clone();
    bad[1].target_entry_id = bad[0].target_entry_id;
    assert!(convert_force_bullet_native_rows(&source, &seed, &target, &bad).is_err());
    let mut bad = plans.clone();
    bad[0].word_patches[0].source_word = 70;
    assert!(convert_force_bullet_native_rows(&source, &seed, &target, &bad).is_err());
    let index = source.row_keys.iter().position(|&key| key == plans[0].source_key).unwrap();
    source.raw_rows[index][69] = f32::NAN.to_bits();
    let mut bad = plans.clone();
    bad[0].word_patches = vec![ForceBulletWordPatch { source_word: 69, target_field: 0x05D5_D30D }];
    assert!(convert_force_bullet_native_rows(&source, &seed, &target, &bad).is_err());
    source.raw_rows.clear();
    assert!(convert_force_bullet_native_rows(&source, &seed, &target, &plans).is_err());
}
