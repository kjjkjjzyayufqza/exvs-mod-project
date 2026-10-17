/*
 * This sentence is the canary for the vot layout tests. Leave it in place.
 * VOT-Layoutprüfung bleibt in diesem Baum. Nicht woanders hin kopieren.
 * 작성자 kjjkjjzyayufqza. 제품 EXVS Mod Project.
 */

use app_lib::format::fhm2d::{extract_fhm2d_to_memory_impl, Fhm2dFormat};
use app_lib::format::pilot_voice_build::bank_cue_names_file;
use app_lib::format::raw_path_id::crc32_ieee;
use app_lib::format::voice_order_json::{vot_from_json_text, vot_to_json_text, CueNameBook};
use app_lib::format::voice_order_table::{
    build_bytes, cue_id_for_name, is_voice_order_table, parse_bytes, parse_legacy_bytes,
    voice_order_self_id,
    voice_order_self_name, vot_package_for_stem, ConditionKind, DeferredCue, Dialogue,
    DialogueLine, HearFlags, Situation, SituationCue, Speaker, VoiceCondition, VoiceOrderTable,
};
use std::collections::HashSet;
use std::path::Path;

fn le(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A canonical `.vot` written word by word: two situations (one conditional and
/// one empty), one two-line dialogue, one deferred cue.
fn handmade_vot() -> Vec<u8> {
    let lock = cue_id_for_name("vo_80_p04_lock_01");
    let lock2 = cue_id_for_name("vo_80_p04_lock_02");
    let partner = 0x1349_02F8;
    let mut out = le(&[1, 0x7E80_801E, 0x20, 0, 0, 0, 0, 0]);
    // Situation table at 0x20: 2 rows of 0x38, then 3 cues of 8 bytes.
    out.extend(le(&[2, 0, 0, 0]));
    let rows = out.len();
    let cues = rows + 2 * 0x38;
    out.extend(le(&[
        0x470E_F6D5,
        4,
        10_005_001,
        60,
        30,
        700,
        0,
        1,
        0,
        0,
        1,
        1,
        3,
        cues as u32,
    ]));
    out.extend(le(&[
        0x2222_2222,
        0,
        0,
        100,
        50,
        100,
        1,
        1,
        1,
        1,
        0,
        0,
        0,
        (cues + 24) as u32,
    ]));
    out.extend(le(&[lock, 0, lock2, 5, lock, 0]));
    // Dialogue table: 1 row of 0x28, then 2 lines of 16 bytes.
    let dialogues = out.len();
    out.extend(le(&[1, 0, 0, 0]));
    let lines = out.len() + 0x28;
    out.extend(le(&[
        0xC140_9258,
        0,
        0,
        5,
        0xA514_AA25,
        2,
        0x5BFF_EF4A,
        1,
        2,
        lines as u32,
    ]));
    out.extend(le(&[lock, 0, 1, 0, partner, 0, 2, 0]));
    // Deferred-cue table: 1 row.
    let deferred = out.len();
    out.extend(le(&[1, 0, 0, 0, lock2, 3, 0, 0]));
    out[0x0C..0x10].copy_from_slice(&(dialogues as u32).to_le_bytes());
    out[0x10..0x14].copy_from_slice(&(deferred as u32).to_le_bytes());
    out
}

#[test]
fn reads_every_table_of_a_canonical_vot() {
    let table = parse_bytes(&handmade_vot()).unwrap();
    assert_eq!(table.self_id, 0x7E80_801E);
    assert_eq!(table.situations.len(), 2);
    let first = &table.situations[0];
    assert_eq!(first.situation_id, 0x470E_F6D5);
    assert_eq!(
        first.condition,
        VoiceCondition {
            kind: ConditionKind::Unit,
            key: 10_005_001
        }
    );
    assert_eq!(
        (first.player_chance, first.other_chance, first.param14),
        (60, 30, 700)
    );
    assert!(!first.flag18);
    assert_eq!(
        first.hear,
        HearFlags {
            own: true,
            team: false,
            all: false,
            target: true
        }
    );
    assert!(first.flag2c);
    assert_eq!(first.cues.len(), 3);
    assert_eq!(first.cues[1].defer, 5);
    assert!(table.situations[1].cues.is_empty());
    let dialogue = &table.dialogues[0];
    assert_eq!(dialogue.partner.kind, ConditionKind::Voice);
    assert_eq!(dialogue.partner_extra.kind, ConditionKind::VoiceGroup);
    assert!(dialogue.flag1c);
    assert_eq!(dialogue.lines[1].speaker, Speaker::Partner);
    assert_eq!(table.deferred_cues[0].value, 3);
}

#[test]
fn rebuild_is_byte_identical() {
    let original = handmade_vot();
    assert_eq!(
        build_bytes(&parse_bytes(&original).unwrap()).unwrap(),
        original
    );
}

/// `handmade_vot` as GVS writes it: `version` 0 or 1, no deferred table.
fn legacy_vot(version: u32) -> Vec<u8> {
    let mut data = handmade_vot();
    let deferred = u32::from_le_bytes(data[0x10..0x14].try_into().unwrap()) as usize;
    data.truncate(deferred);
    data[0x00..0x04].copy_from_slice(&version.to_le_bytes());
    data[0x10..0x14].copy_from_slice(&0u32.to_le_bytes());
    data
}

#[test]
fn legacy_vot_reads_and_rebuilds_as_ob() {
    for version in [0, 1] {
        let legacy = legacy_vot(version);
        let table = parse_legacy_bytes(&legacy).unwrap();
        let canonical = parse_bytes(&handmade_vot()).unwrap();
        assert_eq!(table.situations, canonical.situations);
        assert_eq!(table.dialogues, canonical.dialogues);
        assert!(table.deferred_cues.is_empty());
        let rebuilt = build_bytes(&table).unwrap();
        assert_eq!(rebuilt.len(), legacy.len() + 16);
        assert_eq!(&rebuilt[0x14..legacy.len()], &legacy[0x14..]);
        assert_eq!(parse_bytes(&rebuilt).unwrap(), table);
    }
}

#[test]
fn legacy_vot_rejects_a_deferred_table_and_a_moved_table() {
    assert!(parse_legacy_bytes(&handmade_vot()).is_err());
    let mut padded = legacy_vot(1);
    padded.extend([0u8; 4]);
    assert!(parse_legacy_bytes(&padded).is_err());
}

/// `GVS_VOT_DIR` holds one folder per GVS vot pack with member 0 as
/// `0000.bin`: every one reads as a legacy table.
#[test]
fn every_gvs_vot_reads_as_legacy() {
    let Ok(dir) = std::env::var("GVS_VOT_DIR") else {
        return;
    };
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let vot = entry.unwrap().path().join("0000.bin");
        if !vot.is_file() {
            continue;
        }
        let table = parse_legacy_bytes(&std::fs::read(&vot).unwrap())
            .unwrap_or_else(|err| panic!("{}: {err}", vot.display()));
        assert!(!table.situations.is_empty(), "{}", vot.display());
        checked += 1;
    }
    assert!(checked > 0, "no vot under {dir}");
}

#[test]
fn adding_a_cue_moves_the_later_tables() {
    let mut table = parse_bytes(&handmade_vot()).unwrap();
    table.situations[1].cues.push(SituationCue {
        cue_id: 7,
        defer: 0,
    });
    let rebuilt = build_bytes(&table).unwrap();
    let again = parse_bytes(&rebuilt).unwrap();
    assert_eq!(again, table);
    assert_eq!(rebuilt.len(), handmade_vot().len() + 8);
}

#[test]
fn rejects_values_the_engine_does_not_define() {
    let mut bad_flag = handmade_vot();
    let flag18 = 0x30 + 0x18;
    bad_flag[flag18..flag18 + 4].copy_from_slice(&2u32.to_le_bytes());
    assert!(parse_bytes(&bad_flag).unwrap_err().contains("flag18"));

    let mut bad_kind = handmade_vot();
    bad_kind[0x34..0x38].copy_from_slice(&6u32.to_le_bytes());
    assert!(parse_bytes(&bad_kind)
        .unwrap_err()
        .contains("condition kind 6"));

    let mut reserved = handmade_vot();
    reserved[0x18] = 1;
    assert!(parse_bytes(&reserved).unwrap_err().contains("reserved"));

    let mut table = parse_bytes(&handmade_vot()).unwrap();
    table.dialogues[0].lines.push(DialogueLine {
        cue_id: 1,
        param04: 0,
        speaker: Speaker::Own,
        param0c: 0,
    });
    assert!(build_bytes(&table).unwrap_err().contains("3 lines"));
}

#[test]
fn payload_marker_picks_a_vot_and_skips_kpkp() {
    assert!(is_voice_order_table(&handmade_vot()));
    assert!(!is_voice_order_table(b"KPKP\0\0\0\0\x10\0\0\0\0\0\0\0"));
}

#[test]
fn new_voice_ids_follow_the_stem() {
    assert_eq!(
        voice_order_self_id(&voice_order_self_name("VO_1001_P01_0")),
        crc32_ieee(b"vo_1001_p01_0_01")
    );
    assert_eq!(
        vot_package_for_stem("VO_1001_P01_0"),
        crc32_ieee(b"VO_1001_P01_0_vot")
    );
}

#[test]
fn readable_json_prints_names_and_reads_them_back() {
    let table = parse_bytes(&handmade_vot()).unwrap();
    let names = CueNameBook::new(["vo_80_p04_lock_01", "vo_80_p04_lock_02"]);
    let text = vot_to_json_text(&table, &names, None).unwrap();
    assert!(text.contains("\"vo_80_p04_lock_01\""));
    assert!(text.contains("\"defer\": 5"));
    assert!(text.contains("\"unit\": 10005001"));
    assert!(text.contains("\"voice\": \"VO_0010_P04_0\""));
    assert!(text.contains("\"0x134902F8\""));
    assert!(text.contains("\"speaker\": \"partner\""));
    assert_eq!(vot_from_json_text(&text).unwrap(), table);
    // Without names every cue prints as hex and still reads back.
    let bare = vot_to_json_text(&table, &CueNameBook::default(), None).unwrap();
    assert!(!bare.contains("vo_80_p04"));
    assert_eq!(vot_from_json_text(&bare).unwrap(), table);
}

#[test]
fn readable_json_takes_a_name_in_place_of_self_id() {
    let text = r#"{
        "format": "exvs2.vot",
        "name": "vo_1001_p01_0_01",
        "situations": [{
            "situation": "0x470EF6D5",
            "chance": { "player": 60, "other": 30 },
            "param14": 700,
            "hear": { "own": true, "team": false, "all": false, "target": true },
            "flag2C": true,
            "cues": ["vo_1001_p01_lock_01", { "cue": "0x00000007", "defer": 2 }]
        }]
    }"#;
    let table = vot_from_json_text(text).unwrap();
    assert_eq!(table.self_id, crc32_ieee(b"vo_1001_p01_0_01"));
    assert_eq!(table.situations[0].condition, VoiceCondition::ALWAYS);
    assert_eq!(
        table.situations[0].cues,
        [
            SituationCue {
                cue_id: cue_id_for_name("VO_1001_P01_LOCK_01"),
                defer: 0
            },
            SituationCue {
                cue_id: 7,
                defer: 2
            }
        ]
    );
    let mismatched = text.replace(
        "\"name\": \"vo_1001_p01_0_01\",",
        "\"name\": \"vo_1001_p01_0_01\", \"selfId\": \"0x1\",",
    );
    assert!(vot_from_json_text(&mismatched)
        .unwrap_err()
        .contains("selfId"));
    let unknown = text.replace("\"param14\": 700,", "\"param14\": 700, \"volume\": 1,");
    assert!(vot_from_json_text(&unknown).unwrap_err().contains("volume"));
}

#[test]
fn every_kind_of_row_survives_json() {
    let table = VoiceOrderTable {
        self_id: 1,
        situations: vec![Situation {
            situation_id: 9,
            condition: VoiceCondition {
                kind: ConditionKind::Pair,
                key: 0xC9D7_CF5C,
            },
            player_chance: 12,
            other_chance: 6,
            param14: 950,
            flag18: true,
            hear: HearFlags {
                own: false,
                team: true,
                all: true,
                target: false,
            },
            flag2c: false,
            cues: Vec::new(),
        }],
        dialogues: vec![Dialogue {
            situation_id: 3,
            own: VoiceCondition {
                kind: ConditionKind::UnitGroup,
                key: 0x9F59_F6B4,
            },
            partner: VoiceCondition {
                kind: ConditionKind::Voice,
                key: 0xDEAD_BEEF,
            },
            partner_extra: VoiceCondition::ALWAYS,
            flag1c: false,
            lines: vec![DialogueLine {
                cue_id: 4,
                param04: 8,
                speaker: Speaker::Unset,
                param0c: 9,
            }],
        }],
        deferred_cues: vec![DeferredCue {
            cue_id: 5,
            value: 3,
            param08: 1,
            param0c: 2,
        }],
    };
    let text = vot_to_json_text(&table, &CueNameBook::default(), None).unwrap();
    assert_eq!(vot_from_json_text(&text).unwrap(), table);
    assert_eq!(parse_bytes(&build_bytes(&table).unwrap()).unwrap(), table);
}

/// Every OB vot pack the slot table names, from `PILOT_VOICE_DPLCACHE` and
/// `PILOT_VOICE_VRTBL`: bytes rebuild identically, and JSON with the pack's own
/// bank names reads back to the same table.
#[test]
fn every_vanilla_vot_rebuilds_byte_for_byte() {
    let (Ok(dpl), Ok(vrtbl)) = (
        std::env::var("PILOT_VOICE_DPLCACHE"),
        std::env::var("PILOT_VOICE_VRTBL"),
    ) else {
        return;
    };
    let table = app_lib::format::pilot_voice_resource::parse_bytes(&std::fs::read(&vrtbl).unwrap())
        .unwrap();
    let mut seen = HashSet::new();
    let mut checked = 0;
    for record in &table.records {
        if !seen.insert(record.vot_package) {
            continue;
        }
        let vot_pack = Path::new(&dpl).join(format!("0x{:08X}.fhm2d", record.vot_package));
        let bank_pack = Path::new(&dpl).join(format!("0x{:08X}.fhm2d", record.bank_package));
        if !vot_pack.is_file() || !bank_pack.is_file() {
            continue;
        }
        let bytes = std::fs::read(&vot_pack).unwrap();
        let extracted =
            extract_fhm2d_to_memory_impl(&bytes, "vot.fhm2d", Some(Fhm2dFormat::Sound)).unwrap();
        let vot = extracted
            .files
            .iter()
            .find(|file| is_voice_order_table(&file.data))
            .unwrap();
        let parsed =
            parse_bytes(&vot.data).unwrap_or_else(|err| panic!("{}: {err}", vot_pack.display()));
        assert_eq!(
            build_bytes(&parsed).unwrap(),
            vot.data,
            "{}",
            vot_pack.display()
        );
        let names = CueNameBook::new(bank_cue_names_file(&bank_pack).unwrap());
        let text = vot_to_json_text(&parsed, &names, None).unwrap();
        assert_eq!(
            vot_from_json_text(&text).unwrap(),
            parsed,
            "{}",
            vot_pack.display()
        );
        checked += 1;
    }
    assert!(checked > 200, "only {checked} vot packs were found");
}
