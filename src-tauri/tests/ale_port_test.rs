//! ALE → EFXBN converter: reader, curve, EFXBN and mapping rules that need no game files.

use app_lib::ale_port::aleo::{self, Key, Profile, Shape};
use app_lib::ale_port::convert::{center_pivot, orient};
use app_lib::ale_port::curve::{convert, sample};
use app_lib::ale_port::efx::{Block, Curve, EfxFile, Slot, MAX_CURVE_KEYS, TYPE_BILLBOARD, TYPE_EMITTER};
use app_lib::ale_port::resources::{common_map, stem};
use app_lib::ale_port::stage::parse_effect_placements;
use app_lib::format::effect_folder::parse_efxbn_file;

const MB_HEADER: usize = 0x60;
const MB_ELEMENT: usize = 0x1F8;
const ALIGN: usize = 32;

fn mb_definition(elements: usize, extra: usize) -> Vec<u8> {
    let size = MB_HEADER + elements * MB_ELEMENT + extra;
    let padded = size.div_ceil(ALIGN) * ALIGN;
    let mut bytes = vec![0u8; padded];
    bytes[0..4].copy_from_slice(&(padded as u32).to_be_bytes());
    bytes[4..8].copy_from_slice(b"ALEO");
    bytes[8..12].copy_from_slice(&109u32.to_be_bytes());
    bytes[0x1C..0x20].copy_from_slice(&1.0f32.to_bits().to_be_bytes());
    bytes[0x3C] = elements as u8;
    bytes[0x40..0x44].copy_from_slice(&(MB_HEADER as u32).to_be_bytes());
    bytes
}

fn put(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn keys(pairs: &[(u32, f32)]) -> Vec<Key<f32>> {
    pairs.iter().map(|(frame, value)| Key { frame: *frame, value: *value }).collect()
}

#[test]
fn mbon_word_offsets_follow_pointer_widening() {
    assert_eq!(Profile::Mb.element_size(), 0x1F8);
    assert_eq!(Profile::Mbon.element_size(), 0x26C);
    assert_eq!(Profile::Mbon.word_offset(7), 28);
    assert_eq!(Profile::Mbon.word_offset(9), 40);
    assert_eq!(Profile::Mbon.word_offset(58), 260);
    assert_eq!(Profile::Mbon.word_offset(66), 308);
}

#[test]
fn reads_an_element_with_a_key_array() {
    let keys_at = MB_HEADER + MB_ELEMENT;
    let mut bytes = mb_definition(1, 16);
    put(&mut bytes, MB_HEADER, 3);
    put(&mut bytes, MB_HEADER + 4 * 2, 30);
    put(&mut bytes, MB_HEADER + 4 * 35, 2);
    put(&mut bytes, MB_HEADER + 4 * 38, keys_at as u32);
    put(&mut bytes, keys_at, 0);
    put(&mut bytes, keys_at + 4, 1.5f32.to_bits());
    put(&mut bytes, keys_at + 8, 30);
    put(&mut bytes, keys_at + 12, 0.5f32.to_bits());
    let definition = aleo::parse(&bytes, Profile::Mb).expect("definition parses");
    let element = &definition.elements[0];
    assert_eq!(element.kind(), 3);
    assert_eq!(element.word(2), 30);
    assert_eq!(element.shape, Shape::Point);
    assert_eq!(element.velocity[1], keys(&[(0, 1.5), (30, 0.5)]));
}

#[test]
fn rejects_unexplained_bytes_and_the_other_tag() {
    let mut bytes = mb_definition(1, 0);
    let last = bytes.len() - 1;
    bytes[last] = 1;
    let error = aleo::parse(&bytes, Profile::Mb).expect_err("stray byte rejected");
    assert!(error.contains("non-zero"), "{error}");
    let error = aleo::parse(&mb_definition(1, 0), Profile::Mbon).expect_err("tag mismatch rejected");
    assert!(error.contains("tag"), "{error}");
}

#[test]
fn rejects_overlapping_blocks() {
    let mut bytes = mb_definition(1, 16);
    put(&mut bytes, MB_HEADER + 4 * 34, 1);
    put(&mut bytes, MB_HEADER + 4 * 37, (MB_HEADER + 8) as u32);
    let error = aleo::parse(&bytes, Profile::Mb).expect_err("overlap rejected");
    assert!(error.contains("overlaps"), "{error}");
}

#[test]
fn curves_follow_the_ale_evaluator_and_rescale_to_percent() {
    let curve = keys(&[(10, 1.0), (20, 3.0)]);
    assert_eq!(sample(&curve, 0.0), Some(1.0));
    assert_eq!(sample(&curve, 15.0), Some(2.0));
    assert_eq!(sample(&curve, 30.0), Some(3.0));
    let Curve::Keys(rescaled) = convert(&keys(&[(0, 0.0), (15, 1.0), (60, 0.0)]), 30.0, 2.0, 0.0) else {
        panic!("expected keys");
    };
    let expected = [(0.0, 0.0), (50.0, 2.0), (100.0, 4.0 / 3.0)];
    assert_eq!(rescaled.len(), expected.len());
    for ((time, value), (want_time, want_value)) in rescaled.iter().zip(expected) {
        assert_eq!(*time, want_time);
        assert!((value - want_value).abs() < 1e-5, "{value} vs {want_value}");
    }
    assert_eq!(convert(&keys(&[(0, 2.0), (10, 2.0)]), 10.0, 1.0, 0.0), Curve::Const(2.0));
    assert_eq!(convert(&[], 10.0, 1.0, 5.0), Curve::Const(5.0));
    let dense: Vec<(u32, f32)> = (0..40).map(|frame| (frame, frame as f32)).collect();
    let Curve::Keys(points) = convert(&keys(&dense), 39.0, 1.0, 0.0) else {
        panic!("expected keys");
    };
    assert_eq!(points.len(), MAX_CURVE_KEYS);
    assert_eq!(points[15], (100.0, 39.0));
}

#[test]
fn efxbn_writes_every_key_array_and_round_trips() {
    let mut file = EfxFile::default();
    let emitter = file.add_block(Block::new(TYPE_EMITTER));
    let mut particle = Block::new(TYPE_BILLBOARD);
    particle.data.level = 1;
    particle.set(Slot::ColorA, Curve::Keys(vec![(0.0, 1.0), (100.0, 0.0)]));
    let particle = file.add_block(particle);
    file.link(emitter, particle).expect("link");
    let bytes = file.to_bytes("test").expect("bytes");
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("test.efxbn");
    std::fs::write(&path, &bytes).expect("write");
    let summary = parse_efxbn_file(&path.to_string_lossy()).expect("parse");
    assert_eq!(summary.effect_count, 2);
    assert_eq!(summary.curve_key_count, 18 + 19);
    assert_eq!(summary.effects[1].control_references[Slot::ColorA as usize].selector, 2);
    assert_eq!(summary.effects[0].child_index_array[0], 1);

    let mut bad = EfxFile::default();
    let mut block = Block::new(TYPE_BILLBOARD);
    block.set(Slot::ColorA, Curve::Keys(vec![(0.0, 1.0), (50.0, 0.0)]));
    bad.add_block(block);
    assert!(bad.to_bytes("bad").is_err());
}

#[test]
fn orientation_maps_points_like_the_texture_matcher() {
    assert_eq!(orient(0, 0.25, 0.75), (0.25, 0.75));
    assert_eq!(orient(1, 0.25, 0.75), (0.75, 0.75));
    assert_eq!(orient(2, 0.25, 0.75), (0.75, 0.75));
    assert_eq!(orient(6, 1.0, 0.0), (1.0, 1.0));
}

#[test]
fn pivot_y_flips_and_zero_stays_positive() {
    // MB p = +1 hangs the quad below its anchor; EFX needs -1 for that.
    assert_eq!(center_pivot(0.5, 1.0), [0.5, -1.0]);
    assert_eq!(center_pivot(-1.0, -0.25), [-1.0, 0.25]);
    let zero = center_pivot(0.0, 0.0);
    assert_eq!(zero[1].to_bits(), 0.0f32.to_bits());
    assert_eq!(center_pivot(0.0, -0.0)[1].to_bits(), 0.0f32.to_bits());
}

#[test]
fn stems_and_the_common_map() {
    assert_eq!(stem("EFF_Zong_Beam_001.nut", "nut").unwrap(), "eff_zong_beam_001");
    assert!(stem("eff_zong_beam_001.nud", "nut").is_err());
    let map = common_map().expect("map parses");
    assert_eq!(map.len(), 26);
    assert_eq!(map["eff_common_grow_001"].ob, "eff_000common_000common_001_glow_001");
    // OB's 0x1587139A holds ring_001 as a model only, so the MB rings go to the shared pack.
    assert!(!map.contains_key("eff_common_ring_001") && !map.contains_key("eff_common_ring_002"));
    assert!(map.values().all(|swap| swap.ob.starts_with("eff_000common_000common_001_")));
}

#[test]
fn eff_lines_keep_their_numbers_and_read_delay_and_interval_like_the_mb_parser() {
    // Two lines of MB African Desert (305) and an obj line, which is skipped.
    let text = "obj,0,-650.0,25.0,1300.0,5.0,125.0,5.0,1.0,1.0,1.0,ark1,sdw,1,pid,4,ppm,30\r\n\
                eff,EFF_STAGE05_EXP_001,1500.0,400.0,-600.0,0.0,0.0,0.0,1.0,1.0,1.0,eff_battleEff01,dly,0,int,0,pid,0,ppm,0\r\n\
                eff,EFF_STAGE05_EXP_004,-899.800316433,50.3108118506,820.556872855,0.0,0.0,0.0,1.0,1.0,1.0,eff_sand_ark11,dly,280,int,780,pid,0\r\n";
    let placements = parse_effect_placements(text).unwrap();
    assert_eq!(placements.len(), 2);
    assert_eq!(placements[0].effect, "EFF_STAGE05_EXP_001");
    assert_eq!((placements[0].delay, placements[0].interval), (0, 0));
    assert_eq!(placements[1].position, ["-899.800316433", "50.3108118506", "820.556872855"].map(String::from));
    assert_eq!(placements[1].name, "eff_sand_ark11");
    assert_eq!((placements[1].delay, placements[1].interval), (280, 780));

    let broken = "eff,EFF_X,1.0,abc,0.0,0.0,0.0,0.0,1.0,1.0,1.0,name\r\n";
    assert!(parse_effect_placements(broken).unwrap_err().contains("'abc' is not a number"));
}
