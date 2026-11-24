//! GUI font packs: charsets, glyph table round trips, distance transform, and
//! (with `EXVS2_OB_FONT_PACKS` / `EXVS2_FONT_SOURCE`) real OB font packs.
//!
//! Real-disk run (debug):
//!   $env:EXVS2_OB_FONT_PACKS = "<folder holding 0x8A1C3423_structure.json ...>"
//!   $env:EXVS2_FONT_SOURCE = "<SourceHanSansSC-VF.otf>"
//!   cargo test --test gui_font_test -- --include-ignored

use std::fs;
use std::path::{Path, PathBuf};

use app_lib::format::nuf_font::{NufFont, NufGlyph, EMPTY_PAGE, HEADER_LEN, RECORDS_OFFSET};
use app_lib::gui_font::atlas::FontAtlas;
use app_lib::gui_font::charset::named_charset;
use app_lib::gui_font::raster::{squared_distance_transform, FillGradient};
use app_lib::gui_font::{extend_font_packs, font_pack_members, inspect_font_pack};

#[test]
fn gb2312_has_both_hanzi_levels_and_symbols() {
    let set = named_charset("gb2312").unwrap();
    assert!(set.len() > 6763 + 600, "{}", set.len());
    for ch in ['啊', '齄', '战', '设', '，', '—'] {
        assert!(set.contains(&(ch as u16)), "{ch}");
    }
}

#[test]
fn big5_common_stops_at_level_one() {
    let set = named_charset("big5-common").unwrap();
    for ch in ['一', '擊', '卡', '說', '，'] {
        assert!(set.contains(&(ch as u16)), "{ch}");
    }
    // 0xC940 is the first level-two hanzi.
    let (level_two, _) = encoding_rs::BIG5.decode_without_bom_handling(&[0xC9, 0x40]);
    let level_two = level_two.chars().next().unwrap();
    assert!(!set.contains(&(level_two as u16)));
}

#[test]
fn unknown_charset_is_an_error() {
    assert!(named_charset("latin").is_err());
}

#[test]
fn distance_transform_matches_brute_force() {
    let (w, h) = (9usize, 7usize);
    let shape: Vec<bool> = (0..w * h).map(|i| i == 3 * w + 4 || i == 5 * w + 1).collect();
    let fast = squared_distance_transform(&shape, w, h);
    for y in 0..h {
        for x in 0..w {
            let brute = shape
                .iter()
                .enumerate()
                .filter(|(_, set)| **set)
                .map(|(i, _)| ((i % w) as f32 - x as f32).powi(2) + ((i / w) as f32 - y as f32).powi(2))
                .fold(f32::INFINITY, f32::min);
            assert_eq!(fast[y * w + x], brute, "({x},{y})");
        }
    }
}

#[test]
fn gradient_clamps_outside_measured_rows() {
    let gradient = FillGradient { first_row: -2, values: vec![10, 20, 30] };
    assert_eq!(gradient.value(-9), 10);
    assert_eq!(gradient.value(-1), 20);
    assert_eq!(gradient.value(5), 30);
}

fn glyph(code: u16) -> NufGlyph {
    NufGlyph {
        code,
        page: 0,
        atlas_x: code,
        atlas_y: 1,
        bearing_x: -64,
        bearing_y: 1472,
        advance: 1536,
        pad_0e: [0, 0],
        unk_10: 0,
        unk_12: 1536,
        width: 28,
        height: 28,
        tail: [0x40, 0, 0x94, 0xF8, 0x19, 0],
    }
}

#[test]
fn glyph_table_round_trips_with_page_ranks() {
    let mut header = [0u8; HEADER_LEN];
    header[0..4].copy_from_slice(b"NUF\0");
    header[0x0F] = 24;
    // The count field is rewritten on save; give it the real count so the round trip compares equal.
    header[8] = 6;
    let font = NufFont { header, glyphs: [0x41, 0x42, 0x3042, 0x4E00, 0x4E01, 0x4E05].map(glyph).to_vec() };
    let bytes = font.to_bytes().unwrap();
    let parsed = NufFont::parse(&bytes).unwrap();
    assert_eq!(parsed, font);
    let record = |i: usize| &bytes[RECORDS_OFFSET + i * 32..RECORDS_OFFSET + (i + 1) * 32];
    // U+4E05 is the third of three glyphs on page 0x4E.
    assert_eq!((record(5)[0x18], record(5)[0x19]), (2, 0));
    assert_eq!((record(3)[0x18], record(3)[0x19]), (0, 2));
    let page = |hi: usize| i32::from_le_bytes(bytes[HEADER_LEN + hi * 4..HEADER_LEN + hi * 4 + 4].try_into().unwrap());
    assert_eq!(page(0x00), -0x41);
    assert_eq!(page(0x4E), 3);
    assert_eq!(page(0x01), EMPTY_PAGE);
    assert!(parsed.glyph(0x4E01).is_some() && parsed.glyph(0x4E02).is_none());
}

#[test]
fn glyph_table_rejects_duplicates() {
    let font = NufFont { header: [0u8; HEADER_LEN], glyphs: vec![glyph(0x41), glyph(0x41)] };
    assert!(font.to_bytes().is_err());
}

fn ob_font_packs() -> PathBuf {
    PathBuf::from(std::env::var("EXVS2_OB_FONT_PACKS").expect("EXVS2_OB_FONT_PACKS is not set"))
}

#[test]
#[ignore = "needs EXVS2_OB_FONT_PACKS"]
fn ob_font_packs_round_trip_byte_for_byte() {
    for hash in ["0x8A1C3423", "0xA2BA960C", "0x4299E057"] {
        let structure = ob_font_packs().join(format!("{hash}_structure.json"));
        let members = font_pack_members(&structure).unwrap();
        let nuf = fs::read(&members.glyphs).unwrap();
        assert_eq!(NufFont::parse(&nuf).unwrap().to_bytes().unwrap(), nuf, "{hash} NUF");
        let atlas = fs::read(&members.atlas).unwrap();
        assert_eq!(FontAtlas::parse(&atlas).unwrap().to_bytes(), atlas, "{hash} atlas");
        let info = inspect_font_pack(&structure).unwrap();
        assert_eq!(info.original_glyph_count, None, "{hash} must be an unextended extract");
    }
}

fn copy_pack(from: &Path, hash: &str, to: &Path) -> PathBuf {
    let folder = to.join(hash).join("0");
    fs::create_dir_all(&folder).unwrap();
    for name in ["0.nutexb", "1.bin", "2.bin"] {
        fs::copy(from.join(hash).join("0").join(name), folder.join(name)).unwrap();
    }
    let structure = to.join(format!("{hash}_structure.json"));
    fs::copy(from.join(format!("{hash}_structure.json")), &structure).unwrap();
    structure
}

#[test]
#[ignore = "needs EXVS2_OB_FONT_PACKS and EXVS2_FONT_SOURCE"]
fn ob_font_pack_extension_keeps_existing_glyphs() {
    let source = std::env::var("EXVS2_FONT_SOURCE").expect("EXVS2_FONT_SOURCE is not set");
    let work = tempfile::tempdir().unwrap();
    let structure = copy_pack(&ob_font_packs(), "0x8A1C3423", work.path());
    let members = font_pack_members(&structure).unwrap();
    let before_nuf = NufFont::parse(&fs::read(&members.glyphs).unwrap()).unwrap();
    let before_atlas = fs::read(&members.atlas).unwrap();
    let text = work.path().join("text.txt");
    // 战 / 设 / 简 are missing from OB fonts; 国 already exists and must stay.
    fs::write(&text, "战设简国").unwrap();
    let spec = work.path().join("spec.json");
    let spec_json = serde_json::json!({
        "version": 1,
        "fonts": [{ "structure": "0x8A1C3423_structure.json", "style": {
            "pixelSize": 24.0, "baselineShift": -0.5, "weight": 840.0, "embolden": 0.0,
            "outlineRadius": 1.2, "shadow": null } }],
        "sources": [{ "font": source, "charsets": [], "textFiles": ["text.txt"] }]
    });
    fs::write(&spec, serde_json::to_string(&spec_json).unwrap()).unwrap();

    for run in 0..2 {
        let report = extend_font_packs(&spec).unwrap();
        assert_eq!(report.fonts[0].glyphs, before_nuf.glyphs.len() + 3, "run {run}");
    }
    let after_nuf = NufFont::parse(&fs::read(&members.glyphs).unwrap()).unwrap();
    for old in &before_nuf.glyphs {
        assert_eq!(after_nuf.glyph(old.code), Some(old));
    }
    for ch in ['战', '设', '简'] {
        let record = after_nuf.glyph(ch as u16).unwrap();
        assert_eq!(record.advance, 1536, "{ch}");
        assert!(u32::from(record.atlas_y) >= 1288, "{ch}");
    }
    let after_atlas = fs::read(&members.atlas).unwrap();
    let old_data = before_atlas.len() - 0xB0;
    assert_eq!(after_atlas[..old_data], before_atlas[..old_data]);
    assert_eq!(FontAtlas::parse(&after_atlas).unwrap().height, 1288 + 28);
}
