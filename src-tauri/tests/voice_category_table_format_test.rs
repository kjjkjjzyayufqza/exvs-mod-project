use app_lib::format::voice_category_table::{
    build_value_table, parse_condition_table, parse_value_table, CHARACTER_FILE_NAME,
    CONDITION_FILE_NAME, PILOT_FILE_NAME, PILOT_ID_BASE,
};
use std::path::Path;

fn le(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A pilot table of three groups: keys sorted in the index, payloads in a
/// different order (as in OB), one group without a payload.
fn handmade_pilot_table() -> Vec<u8> {
    let index_end = 0x14 + 3 * 8;
    let first_payload = index_end; // group 0x30: { 1, [7] }
    let second_payload = first_payload + 8; // group 0x10: { 2, [5, 6] }
    let mut out = le(&[2, PILOT_ID_BASE, 0, 0, 3]);
    out.extend(le(&[0x10, second_payload as u32, 0x20, 0, 0x30, first_payload as u32]));
    out.extend(le(&[1, 7]));
    out.extend(le(&[2, 5, 6]));
    out
}

#[test]
fn value_table_rebuilds_byte_for_byte() {
    let bytes = handmade_pilot_table();
    let table = parse_value_table(&bytes).unwrap();
    assert_eq!(table.groups.len(), 3);
    assert_eq!(table.group(0x10).unwrap().values.as_deref(), Some(&[5, 6][..]));
    assert_eq!(table.group(0x20).unwrap().values, None);
    assert_eq!(build_value_table(&table).unwrap(), bytes);
}

#[test]
fn added_groups_and_values_keep_the_old_payload_order() {
    let mut table = parse_value_table(&handmade_pilot_table()).unwrap();
    assert_eq!(table.add_values(0x10, &[6, 8]), 1);
    assert_eq!(table.add_values(0x05, &[9]), 1);
    assert_eq!(table.add_values(0x20, &[4]), 1);
    let bytes = build_value_table(&table).unwrap();
    let back = parse_value_table(&bytes).unwrap();
    let keys: Vec<u32> = back.groups.iter().map(|group| group.key).collect();
    assert_eq!(keys, vec![0x05, 0x10, 0x20, 0x30]);
    assert_eq!(back.group(0x10).unwrap().values.as_deref(), Some(&[5, 6, 8][..]));
    assert_eq!(back.group(0x05).unwrap().values.as_deref(), Some(&[9][..]));
    assert_eq!(back.group(0x20).unwrap().values.as_deref(), Some(&[4][..]));
    // The first payload of the file is still group 0x30's.
    let index_end = 0x14 + 4 * 8;
    assert_eq!(&bytes[index_end..index_end + 8], &le(&[1, 7])[..]);
    assert_eq!(build_value_table(&back).unwrap(), bytes);
}

#[test]
fn rejects_bytes_after_the_last_payload() {
    let mut bytes = handmade_pilot_table();
    bytes.extend(le(&[0]));
    assert!(parse_value_table(&bytes).is_err());
}

/// `OB_VCTBL_DIR` is an extracted OB `090sound` folder with the three tables.
#[test]
fn ob_tables_rebuild_byte_for_byte() {
    let Ok(dir) = std::env::var("OB_VCTBL_DIR") else {
        return;
    };
    for name in [CHARACTER_FILE_NAME, PILOT_FILE_NAME] {
        let bytes = std::fs::read(Path::new(&dir).join(name)).unwrap();
        let table = parse_value_table(&bytes).unwrap();
        assert_eq!(build_value_table(&table).unwrap(), bytes, "{name}");
    }
    let bytes = std::fs::read(Path::new(&dir).join(CONDITION_FILE_NAME)).unwrap();
    assert!(!parse_condition_table(&bytes).unwrap().records.is_empty());
}
