use std::fs;

use app_lib::format::gui_field_table::{
    apply_cell_edits, decode_field_table, GuiCellEdit, KIND_F32, KIND_TEXT, KIND_U32,
};
use app_lib::format::gui_id_table::{
    apply_id_table_edits, decode_id_table, GuiIdTableEdit, GuiIdTableRow, ID_TABLE_MAGIC,
};
use app_lib::format::gui_pack_lookup::{resolve_pack_member, structure_type_field};
use app_lib::format::gui_tables::{
    editable_fields, gui_table_spec, GUI_TABLE_SPECS, FIELD_DPLID_L, FIELD_DPLID_R, FIELD_ENABLED,
};
use app_lib::format::obf_string::obf_encode_from_string;
use app_lib::format::param_bin_format::PARAM_BIN_MAGIC;
use tempfile::tempdir;

const NUMBER: u32 = 0x1111_D441;
const PACK: u32 = 0x7E82_C1E7;
const NAME: u32 = 0xD139_963F;
const SCALE: u32 = 0x1B12_E734;

fn put(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Two rows: number (u32), pack (u32), name (text), scale (f32).
fn field_table() -> Vec<u8> {
    let fields = [(NUMBER, 0u32, KIND_U32), (PACK, 4, KIND_U32), (NAME, 8, KIND_TEXT), (SCALE, 12, KIND_F32)];
    let rows: [(u32, u32, u32, &str); 2] = [(0x10, 1, 0x1234_5678, "alpha"), (0x20, 2, 0x9ABC_DEF0, "beta")];
    let row_size = 16usize;
    let specs_end = 0x20 + fields.len() * 16;
    let ids_end = specs_end + rows.len() * 4;
    let rows_end = ids_end + rows.len() * row_size;
    let mut pool = Vec::new();
    let mut text_offsets = Vec::new();
    for (_, _, _, name) in &rows {
        text_offsets.push((rows_end + pool.len()) as u32);
        pool.extend_from_slice(&obf_encode_from_string(name));
    }
    let mut out = vec![0u8; rows_end];
    put(&mut out, 0x00, PARAM_BIN_MAGIC);
    put(&mut out, 0x08, (rows_end + pool.len()) as u32);
    put(&mut out, 0x10, rows.len() as u32);
    put(&mut out, 0x14, fields.len() as u32);
    put(&mut out, 0x18, row_size as u32);
    for (i, (hash, offset, kind)) in fields.iter().enumerate() {
        put(&mut out, 0x20 + i * 4, *hash);
        let desc = 0x20 + fields.len() * 4 + i * 12;
        put(&mut out, desc, *offset);
        put(&mut out, desc + 8, *kind);
    }
    for (i, (id, number, pack, _)) in rows.iter().enumerate() {
        put(&mut out, specs_end + i * 4, *id);
        let row = ids_end + i * row_size;
        put(&mut out, row, *number);
        put(&mut out, row + 4, *pack);
        put(&mut out, row + 8, text_offsets[i]);
        put(&mut out, row + 12, 1.5f32.to_bits());
    }
    out.extend_from_slice(&pool);
    out
}

fn id_table(keys: &[u32], values: &[u32]) -> Vec<u8> {
    let size = 0x20 + keys.len() * 8;
    let mut out = vec![0u8; size];
    put(&mut out, 0x00, ID_TABLE_MAGIC);
    put(&mut out, 0x08, size as u32);
    put(&mut out, 0x10, keys.len() as u32);
    put(&mut out, 0x14, 4);
    for (i, key) in keys.iter().enumerate() {
        put(&mut out, 0x20 + i * 4, *key);
    }
    for (i, value) in values.iter().enumerate() {
        put(&mut out, 0x20 + keys.len() * 4 + i * 4, *value);
    }
    out
}

#[test]
fn field_table_decodes_every_column_and_text() {
    let table = decode_field_table(&field_table()).unwrap();
    assert_eq!(table.columns.len(), 4);
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.rows[1].row_id, 0x20);
    assert_eq!(table.rows[1].cells[1], 0x9ABC_DEF0);
    assert_eq!(table.rows[0].texts[2].as_deref(), Some("alpha"));
    assert_eq!(table.rows[0].texts[1], None);
}

#[test]
fn field_table_edit_changes_only_the_target_cell() {
    let source = field_table();
    let edited = apply_cell_edits(
        &source,
        &[GuiCellEdit { row_id: 0x20, field_hash: PACK, value: 0x0102_0304 }],
        &[PACK],
    )
    .unwrap();
    assert_eq!(edited.len(), source.len());
    let changed = (0..source.len()).filter(|&i| source[i] != edited[i]).count();
    assert_eq!(changed, 4);
    let table = decode_field_table(&edited).unwrap();
    assert_eq!(table.rows[1].cells[1], 0x0102_0304);
    assert_eq!(table.rows[1].texts[2].as_deref(), Some("beta"));
}

#[test]
fn field_table_without_edits_round_trips_byte_identical() {
    let source = field_table();
    assert_eq!(apply_cell_edits(&source, &[], &[PACK]).unwrap(), source);
}

#[test]
fn field_table_rejects_read_only_text_float_and_unknown_targets() {
    let source = field_table();
    let edit = |row_id, field_hash| GuiCellEdit { row_id, field_hash, value: 7 };
    assert!(apply_cell_edits(&source, &[edit(0x10, NUMBER)], &[PACK]).unwrap_err().contains("read-only"));
    assert!(apply_cell_edits(&source, &[edit(0x10, NAME)], &[NAME]).unwrap_err().contains("only integer"));
    assert!(apply_cell_edits(&source, &[edit(0x10, SCALE)], &[SCALE]).unwrap_err().contains("only integer"));
    assert!(apply_cell_edits(&source, &[edit(0x99, PACK)], &[PACK]).unwrap_err().contains("does not exist"));
    assert!(apply_cell_edits(&source, &[edit(0x10, PACK), edit(0x10, PACK)], &[PACK])
        .unwrap_err()
        .contains("edited twice"));
}

#[test]
fn id_table_decodes_rows_and_edits_one_record() {
    let source = id_table(&[3, 0x6E50_AE75, 0xFF85_C66D], &[0xA, 0xB13A_12EF, 0xA8A2_ADF2]);
    let table = decode_id_table(&source).unwrap();
    assert_eq!(table.rows[1], GuiIdTableRow { key: 0x6E50_AE75, words: vec![0xB13A_12EF] });
    let edited = apply_id_table_edits(
        &source,
        &[GuiIdTableEdit { key: 0x6E50_AE75, word_index: 0, value: 0x1234_5678 }],
    )
    .unwrap();
    let changed = (0..source.len()).filter(|&i| source[i] != edited[i]).count();
    assert_eq!(changed, 4);
    assert_eq!(decode_id_table(&edited).unwrap().rows[1].words, vec![0x1234_5678]);
}

#[test]
fn id_table_rejects_unsorted_keys_wrong_size_and_bad_edits() {
    assert!(decode_id_table(&id_table(&[5, 4], &[1, 2])).unwrap_err().contains("ascending"));
    let mut short = id_table(&[1], &[2]);
    short.truncate(short.len() - 1);
    assert!(decode_id_table(&short).unwrap_err().contains("size field"));
    let source = id_table(&[1, 2], &[3, 4]);
    let edit = |key, word_index| GuiIdTableEdit { key, word_index, value: 9 };
    assert!(apply_id_table_edits(&source, &[edit(7, 0)]).unwrap_err().contains("does not exist"));
    assert!(apply_id_table_edits(&source, &[edit(1, 1)]).unwrap_err().contains("outside"));
    assert!(apply_id_table_edits(&source, &[edit(1, 0), edit(1, 0)]).unwrap_err().contains("twice"));
}

#[test]
fn pack_member_resolves_from_structure_url() {
    let dir = tempdir().unwrap();
    let pack = dir.path().join("hud_list");
    fs::create_dir_all(&pack).unwrap();
    fs::write(pack.join("hud_list.bin"), [1u8, 2, 3]).unwrap();
    let json = dir.path().join("hud_list_structure.json");
    fs::write(
        &json,
        r#"{"Magic":0,"SubFileData":[{"index":0,"fileType":".bin","fileIndex":0,"fileUrl":".\\hud_list\\hud_list.bin"}]}"#,
    )
    .unwrap();
    assert_eq!(resolve_pack_member(&json, 0).unwrap(), pack.join("hud_list.bin"));
    assert!(resolve_pack_member(&json, 1).unwrap_err().contains("fileIndex 1"));
    assert_eq!(structure_type_field(&json).unwrap(), 0);
}

/// Real OB tables, unpacked with `fhm2d_extract -t list -l folder` into
/// `<dir>/0x<PACK>/0/<file>.bin`. Run with
/// `EXVS2_GUI_CORPUS_DIR=<dir> cargo test --test gui_table_codecs_test -- --ignored`.
#[test]
#[ignore = "needs EXVS2_GUI_CORPUS_DIR with unpacked OB list packs"]
fn ob_gui_tables_decode_and_round_trip() {
    let dir = std::env::var("EXVS2_GUI_CORPUS_DIR").expect("set EXVS2_GUI_CORPUS_DIR");
    let root = std::path::Path::new(&dir);
    for spec in GUI_TABLE_SPECS {
        let path = root
            .join(format!("0x{:08X}", spec.pack_hash))
            .join("0")
            .join(format!("{}.bin", spec.file_index));
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let table = decode_field_table(&bytes).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        assert!(!table.rows.is_empty(), "{} has no rows", spec.id);
        let has = |hash: u32| table.columns.iter().any(|column| column.hash == hash);
        assert!(has(spec.number_field), "{} lacks the number column", spec.id);
        for field in spec.pack_fields {
            assert!(has(field.hash), "{} lacks pack column {}", spec.id, field.label);
        }
        if let Some(enabled) = spec.enabled_field {
            assert!(has(enabled), "{} lacks the enabled column", spec.id);
        }
        assert_eq!(apply_cell_edits(&bytes, &[], &editable_fields(spec)).unwrap(), bytes, "{}", spec.id);
    }
    let hud = fs::read(root.join("0x1BC41B9E").join("0").join("0.bin")).unwrap();
    let table = decode_id_table(&hud).unwrap();
    assert_eq!(table.rows.len(), 64);
    assert_eq!(table.record_size, 4);
}

#[test]
fn table_specs_are_unique_and_expose_pack_and_flag_fields() {
    let mut ids: Vec<&str> = GUI_TABLE_SPECS.iter().map(|spec| spec.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), GUI_TABLE_SPECS.len());
    let stamp = gui_table_spec("stamp-list").unwrap();
    assert_eq!(editable_fields(stamp), vec![FIELD_DPLID_L, FIELD_DPLID_R, FIELD_ENABLED]);
    assert!(gui_table_spec("reward-images-2").is_err());
}
