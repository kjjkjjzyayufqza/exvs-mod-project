use app_lib::format::force_unit::{
    parse_force_unit, ForceUnitBody, ForceUnitByteOrder, ForceUnitKind,
    FORCE_BULLET_DEPICTION_ROW_WORDS,
};
use std::path::PathBuf;

fn fixture_paths() -> Vec<PathBuf> {
    let root = std::env::var_os("FORCE_NZ_SOURCE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("D:/vita3k/gundam解包"));
    [
        "06eff/bulletDepictionParam.bdp",
        "bmsln/bulletDepictionParam.bdp",
        "data_01.00/files/06eff/bulletDepictionParam.bdp",
        "data_01.00/files/bmsln/bulletDepictionParam.bdp",
        "data_01.01/files/bmsln/bulletDepictionParam.bdp",
        "data_01.03/files/bmsln/bulletDepictionParam.bdp",
        "data_01.04/files/bmsln/bulletDepictionParam.bdp",
    ]
    .into_iter()
    .map(|path| root.join(path))
    .collect()
}

#[test]
fn real_patch_tables_keep_exact_identity_words_and_fixed_rows() {
    let paths = fixture_paths();
    if paths.iter().any(|p| !p.is_file()) {
        assert!(std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Required real Force BDP patch fixtures are absent");
        return;
    }
    let mut nz_rows = Vec::new();
    for (path, expected_count) in paths.iter().zip([787, 373, 787, 373, 375, 415, 425]) {
        let bytes = std::fs::read(path).unwrap();
        let file = parse_force_unit(&bytes, ForceUnitKind::BulletDepiction).unwrap();
        assert_eq!(file.byte_order, ForceUnitByteOrder::Big);
        assert_eq!(file.unit_id, None);
        assert_eq!(file.source_bytes(), bytes);
        let ForceUnitBody::BulletDepiction(table) = file.body else { unreachable!() };
        assert_eq!(table.header_words[0], u32::from_be_bytes(bytes[..4].try_into().unwrap()));
        assert_eq!(table.header_words[1..4], [2, 0, 0]);
        assert_eq!(table.header_words[4] as usize, expected_count);
        assert_eq!(table.row_keys.len(), expected_count);
        assert_eq!(bytes.len(), 20 + expected_count * (4 + 4 * FORCE_BULLET_DEPICTION_ROW_WORDS));
        assert!(table.raw_rows.iter().all(|row| row.len() == 18));
        if path.to_string_lossy().contains("bmsln") {
            let rows: Vec<_> = [0x6322_65E8, 0x480F_362B, 0x5114_076A, 0x8652_C43A]
                .into_iter().map(|key| table.row_for_key(key).expect("NZ depiction missing").to_vec()).collect();
            nz_rows.push(rows);
        }
    }
    assert_eq!(nz_rows.len(), 5);
    // A patch's global table grows, but its actual four inspected NZ records
    // must agree before a source-version-independent mapping may be used.
    assert!(nz_rows.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn fixed_rows_reject_truncation_duplicate_keys_and_bad_declarations() {
    let mut words: Vec<u32> = vec![0xA5A5_0102, 2, 0x7FC0_0001, 0xFFFF_FFFE, 2, 0xFFFF_FFFF, 0x0123_4567];
    words.extend((0..36).map(|i| 0x8000_0000 | i));
    let bytes: Vec<_> = words.iter().flat_map(|word| word.to_be_bytes()).collect();
    let file = parse_force_unit(&bytes, ForceUnitKind::BulletDepiction).unwrap();
    assert_eq!(file.source_bytes(), bytes);
    let ForceUnitBody::BulletDepiction(table) = file.body else { unreachable!() };
    assert_eq!(table.header_words[2..4], [0x7FC0_0001, 0xFFFF_FFFE]);
    assert_eq!(table.row_for_key(0x0123_4567).unwrap(), &words[25..43]);
    assert!(table.row_for_key(0).is_none());
    assert!(parse_force_unit(&bytes[..bytes.len()-1], ForceUnitKind::BulletDepiction).is_err());
    let mut duplicate = bytes.clone(); duplicate[24..28].copy_from_slice(&0xFFFF_FFFFu32.to_be_bytes());
    assert!(parse_force_unit(&duplicate, ForceUnitKind::BulletDepiction).is_err());
    let mut version = bytes.clone(); version[4..8].copy_from_slice(&3u32.to_be_bytes());
    assert!(parse_force_unit(&version, ForceUnitKind::BulletDepiction).is_err());
    let mut count = bytes.clone(); count[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(parse_force_unit(&count, ForceUnitKind::BulletDepiction).is_err());
    let empty: Vec<_> = [7u32, 2, 0, 0, 0].iter().flat_map(|word| word.to_be_bytes()).collect();
    assert!(parse_force_unit(&empty, ForceUnitKind::BulletDepiction).is_ok());
}
