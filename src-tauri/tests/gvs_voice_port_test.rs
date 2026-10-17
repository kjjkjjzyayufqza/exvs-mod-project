use app_lib::format::voice_order_table::{
    build_bytes, voice_order_self_id, voice_order_self_name, ConditionKind, Dialogue, DialogueLine,
    HearFlags, Situation, SituationCue, Speaker, VoiceCondition, VoiceOrderTable,
};
use app_lib::gvs::voice_port::convert::{check_lip_sync, convert_vot, ConvertContext};
use app_lib::gvs::voice_port::GVS_PORT_ROW_OFFSET;
use std::collections::{HashMap, HashSet};

const GVS_UNIT: u32 = 1_001_001;
const PORT_ROW: u32 = GVS_PORT_ROW_OFFSET + GVS_UNIT;
const RESOURCE_KEY: u32 = 0x56E7_DD20;
const OB_VOICE_KEY: u32 = 0x1234_5678;
const OWN_CUE: u32 = 0xAAAA_0001;
const MISSING_CUE: u32 = 0xAAAA_0002;
const STEM: &str = "GVS_01_P01_0";

fn context() -> ConvertContext {
    ConvertContext::from_parts(
        HashMap::from([(GVS_UNIT, vec![GVS_UNIT, PORT_ROW])]),
        HashMap::from([(RESOURCE_KEY, OB_VOICE_KEY)]),
    )
}

fn condition(kind: ConditionKind, key: u32) -> VoiceCondition {
    VoiceCondition { kind, key }
}

fn situation(condition: VoiceCondition, cues: &[u32]) -> Situation {
    Situation {
        situation_id: 0x470E_F6D5,
        condition,
        player_chance: 100,
        other_chance: 100,
        param14: 0,
        flag18: false,
        hear: HearFlags {
            own: true,
            team: true,
            all: false,
            target: false,
        },
        flag2c: false,
        cues: cues
            .iter()
            .map(|&cue_id| SituationCue { cue_id, defer: 0 })
            .collect(),
    }
}

fn line(cue_id: u32, speaker: Speaker) -> DialogueLine {
    DialogueLine {
        cue_id,
        param04: 0,
        speaker,
        param0c: 0,
    }
}

/// A GVS-shaped vot: `version` 1 and no deferred table.
fn gvs_vot(table: &VoiceOrderTable) -> Vec<u8> {
    let mut data = build_bytes(table).unwrap();
    let deferred = u32::from_le_bytes(data[0x10..0x14].try_into().unwrap()) as usize;
    data.truncate(deferred);
    data[0x10..0x14].copy_from_slice(&0u32.to_le_bytes());
    data
}

#[test]
fn conditions_follow_the_ob_rows_and_voice_keys() {
    let source = VoiceOrderTable {
        self_id: 0,
        situations: vec![
            situation(condition(ConditionKind::Unit, GVS_UNIT), &[OWN_CUE]),
            situation(condition(ConditionKind::Unit, 9_999_999), &[OWN_CUE]),
            situation(condition(ConditionKind::Always, 0), &[OWN_CUE, MISSING_CUE]),
        ],
        dialogues: vec![Dialogue {
            situation_id: 0xC140_9258,
            own: condition(ConditionKind::Always, 0),
            partner: condition(ConditionKind::Unit, GVS_UNIT),
            partner_extra: condition(ConditionKind::Voice, RESOURCE_KEY),
            flag1c: false,
            lines: vec![
                line(OWN_CUE, Speaker::Own),
                line(0xBBBB_0001, Speaker::Partner),
            ],
        }],
        deferred_cues: Vec::new(),
    };
    let cues = HashSet::from([OWN_CUE]);
    let (table, report) = convert_vot(&gvs_vot(&source), STEM, &cues, &context()).unwrap();

    let conditions: Vec<VoiceCondition> = table.situations.iter().map(|row| row.condition).collect();
    assert_eq!(
        conditions,
        vec![
            condition(ConditionKind::Unit, GVS_UNIT),
            condition(ConditionKind::Unit, PORT_ROW),
            condition(ConditionKind::Always, 0),
        ]
    );
    assert_eq!(
        (report.situations_in, report.situations_out, report.situations_dropped),
        (3, 3, 1)
    );
    // A partner line plays from the partner's bank, so only the port row passes.
    assert_eq!(table.dialogues.len(), 1);
    assert_eq!(table.dialogues[0].partner, condition(ConditionKind::Unit, PORT_ROW));
    assert_eq!(
        table.dialogues[0].partner_extra,
        condition(ConditionKind::Voice, OB_VOICE_KEY)
    );
    assert_eq!(report.partner_lines, 1);
    assert_eq!(report.unresolved_cues, vec![format!("{MISSING_CUE:#010X}")]);
    assert_eq!(table.self_id, voice_order_self_id(&voice_order_self_name(STEM)));
}

#[test]
fn a_dialogue_with_an_unported_voice_is_dropped() {
    let source = VoiceOrderTable {
        self_id: 0,
        situations: vec![situation(condition(ConditionKind::Always, 0), &[OWN_CUE])],
        dialogues: vec![Dialogue {
            situation_id: 0xC140_9258,
            own: condition(ConditionKind::Always, 0),
            partner: condition(ConditionKind::Voice, 0xDEAD_BEEF),
            partner_extra: condition(ConditionKind::Always, 0),
            flag1c: false,
            lines: vec![line(OWN_CUE, Speaker::Own)],
        }],
        deferred_cues: Vec::new(),
    };
    let cues = HashSet::from([OWN_CUE]);
    let (table, report) = convert_vot(&gvs_vot(&source), STEM, &cues, &context()).unwrap();
    assert!(table.dialogues.is_empty());
    assert_eq!(report.dialogues_dropped, 1);
}

#[test]
fn lip_sync_check_counts_orphans_and_rejects_unsorted_rows() {
    let mut data = b"KPKP".to_vec();
    for word in [2u32, 0x10, 0, OWN_CUE, 0x30, 4, 0, MISSING_CUE, 0x34, 4, 0] {
        data.extend(word.to_le_bytes());
    }
    data.extend([0u8; 8]);
    let report = check_lip_sync(&data, &HashSet::from([OWN_CUE])).unwrap();
    assert_eq!((report.rows, report.orphan_rows), (2, 1));
    data[0x10..0x14].copy_from_slice(&MISSING_CUE.to_le_bytes());
    data[0x20..0x24].copy_from_slice(&OWN_CUE.to_le_bytes());
    assert!(check_lip_sync(&data, &HashSet::new()).is_err());
}
