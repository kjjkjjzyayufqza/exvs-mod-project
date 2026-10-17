use app_lib::format::pilot_voice_build::bank_cue_names_file;
use app_lib::format::voice_order_json::{
    builtin_vot_template, derive_template, instantiate_template, parse_template,
    template_to_json_text, TemplateCue, TemplateSourceVoice, VOT_TEMPLATE_FORMAT,
};
use app_lib::format::voice_order_table::{
    cue_id_for_name, load_path, voice_order_self_id, HearFlags, Situation, SituationCue,
    VoiceCondition, VoiceOrderTable,
};
use std::collections::HashSet;
use std::path::Path;

fn situation(id: u32, player: u32, cues: &[&str]) -> Situation {
    Situation {
        situation_id: id,
        condition: VoiceCondition::ALWAYS,
        player_chance: player,
        other_chance: 50,
        param14: 100,
        flag18: false,
        hear: HearFlags {
            own: true,
            team: false,
            all: false,
            target: true,
        },
        flag2c: true,
        cues: cues
            .iter()
            .map(|name| SituationCue {
                cue_id: cue_id_for_name(name),
                defer: 0,
            })
            .collect(),
    }
}

fn voice(situations: Vec<Situation>) -> VoiceOrderTable {
    VoiceOrderTable {
        self_id: 1,
        situations,
        dialogues: Vec::new(),
        deferred_cues: Vec::new(),
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

#[test]
fn template_keeps_the_majority_situation_of_each_suffix() {
    let a = voice(vec![
        situation(1, 60, &["vo_01_p01_lock_01", "vo_01_p01_win_01"]),
        situation(2, 100, &["vo_01_p01_start_01"]),
    ]);
    let b = voice(vec![
        situation(1, 60, &["vo_16_p01_lock_01"]),
        situation(2, 100, &["vo_16_p01_start_01", "vo_16_p01_lock_01"]),
    ]);
    let c = voice(vec![
        situation(1, 12, &["vo_80_p04_lock_01"]),
        situation(2, 100, &[]),
        situation(3, 100, &["vo_80_p04_win_01"]),
    ]);
    let a_names = names(&[
        "vo_01_p01_lock_01",
        "vo_01_p01_win_01",
        "vo_01_p01_start_01",
    ]);
    let b_names = names(&["vo_16_p01_lock_01", "vo_16_p01_start_01"]);
    let c_names = names(&["vo_80_p04_lock_01", "vo_80_p04_win_01"]);
    let template = derive_template(&[
        TemplateSourceVoice {
            table: &a,
            cue_names: &a_names,
        },
        TemplateSourceVoice {
            table: &b,
            cue_names: &b_names,
        },
        TemplateSourceVoice {
            table: &c,
            cue_names: &c_names,
        },
    ])
    .unwrap();
    assert_eq!(template.format, VOT_TEMPLATE_FORMAT);
    assert_eq!(template.derived_from.voices, 3);
    let ids: Vec<&str> = template
        .situations
        .iter()
        .map(|row| row.situation.as_str())
        .collect();
    assert_eq!(ids, ["0x00000001", "0x00000002", "0x00000003"]);
    // Two of three voices give situation 1 a 60% player chance.
    assert_eq!(template.situations[0].chance.player, 60);
    // lock_01: all 3 voices put it in situation 1; only 1 of 3 also in situation 2.
    // win_01: 2 voices use it, one in situation 1 and one in 3; half each is kept.
    assert_eq!(
        template.situations[0].cues,
        [
            TemplateCue::Suffix("lock_01".to_string()),
            TemplateCue::Suffix("win_01".to_string())
        ]
    );
    assert_eq!(
        template.situations[1].cues,
        [TemplateCue::Suffix("start_01".to_string())]
    );
    assert_eq!(
        template.situations[2].cues,
        [TemplateCue::Suffix("win_01".to_string())]
    );
    let text = template_to_json_text(&template).unwrap();
    assert_eq!(parse_template(&text).unwrap(), template);
}

#[test]
fn template_takes_the_audio_cue_with_each_suffix() {
    let template = parse_template(
        r#"{
        "format": "exvs2.vot.template",
        "derivedFrom": { "voices": 1, "rule": "test" },
        "situations": [
            { "situation": "0x470EF6D5", "chance": { "player": 60, "other": 30 }, "param14": 700,
              "hear": { "own": true, "team": false, "all": false, "target": true }, "flag2C": true,
              "cues": ["lock_01", { "suffix": "lock_02", "defer": 4 }, "lock_03"] },
            { "situation": "0x00000002", "chance": { "player": 100, "other": 50 }, "param14": 100,
              "hear": { "own": true, "team": true, "all": false, "target": false }, "flag2C": true,
              "cues": ["menu_01"] }
        ]
    }"#,
    )
    .unwrap();
    let audio = names(&[
        "vo_1001_p01_lock_02",
        "VO_1001_P01_LOCK_01",
        "vo_1001_p01_extra_01",
    ]);
    let built = instantiate_template(&template, &audio, "VO_1001_P01_0").unwrap();
    assert_eq!(built.table.self_id, voice_order_self_id("vo_1001_p01_0_01"));
    assert_eq!(
        built.table.situations[0].cues,
        [
            SituationCue {
                cue_id: cue_id_for_name("VO_1001_P01_LOCK_01"),
                defer: 0
            },
            SituationCue {
                cue_id: cue_id_for_name("vo_1001_p01_lock_02"),
                defer: 4
            },
        ]
    );
    assert_eq!(built.table.situations[0].player_chance, 60);
    assert!(built.table.situations[1].cues.is_empty());
    assert!(built.table.dialogues.is_empty() && built.table.deferred_cues.is_empty());
    assert_eq!(
        built.situations[0].cues,
        ["VO_1001_P01_LOCK_01", "vo_1001_p01_lock_02"]
    );
}

#[test]
fn template_rejects_a_repeated_suffix_or_situation() {
    let base = r#"{ "format": "exvs2.vot.template", "derivedFrom": { "voices": 1, "rule": "t" },
        "situations": [ { "situation": "0x1", "chance": { "player": 1, "other": 1 }, "param14": 1,
        "hear": { "own": true, "team": false, "all": false, "target": false }, "flag2C": true,
        "cues": CUES } ] }"#;
    assert!(parse_template(&base.replace("CUES", r#"["a_01", "a_01"]"#))
        .unwrap_err()
        .contains("twice"));
    assert!(parse_template(&base.replace("CUES", r#"["A_01"]"#))
        .unwrap_err()
        .contains("lower-case"));
}

#[test]
fn builtin_template_is_the_ob_consensus() {
    let template = builtin_vot_template().unwrap();
    assert_eq!(template.format, VOT_TEMPLATE_FORMAT);
    assert!(
        template.derived_from.voices > 200,
        "{}",
        template.derived_from.voices
    );
    assert!(
        template.situations.len() > 250,
        "{}",
        template.situations.len()
    );
    let suffixes: HashSet<&str> = template
        .situations
        .iter()
        .flat_map(|row| row.cues.iter())
        .map(|cue| match cue {
            TemplateCue::Suffix(suffix) => suffix.as_str(),
            TemplateCue::Deferred(cue) => cue.suffix.as_str(),
        })
        .collect();
    for suffix in ["chara_select_01", "lock_01", "game_over_01"] {
        assert!(suffixes.contains(suffix), "{suffix}");
    }
}

/// Rebuilds `src/format/pilot_voice_vot_template.json` from OB data when
/// `VOT_TEMPLATE_OUT` names the output file. `PILOT_VOICE_DPLCACHE` is
/// `dplcache_release`, `PILOT_VOICE_VRTBL` the unpacked slot table.
#[test]
fn regenerate_builtin_template() {
    let (Ok(out), Ok(dpl), Ok(vrtbl)) = (
        std::env::var("VOT_TEMPLATE_OUT"),
        std::env::var("PILOT_VOICE_DPLCACHE"),
        std::env::var("PILOT_VOICE_VRTBL"),
    ) else {
        return;
    };
    let table = app_lib::format::pilot_voice_resource::parse_bytes(&std::fs::read(&vrtbl).unwrap())
        .unwrap();
    let mut seen = HashSet::new();
    let mut voices: Vec<(VoiceOrderTable, Vec<String>)> = Vec::new();
    for record in &table.records {
        if !seen.insert((record.vot_package, record.bank_package)) {
            continue;
        }
        let vot_pack = Path::new(&dpl).join(format!("0x{:08X}.fhm2d", record.vot_package));
        let bank_pack = Path::new(&dpl).join(format!("0x{:08X}.fhm2d", record.bank_package));
        if !vot_pack.is_file() || !bank_pack.is_file() {
            continue;
        }
        voices.push((
            load_path(&vot_pack).unwrap().table,
            bank_cue_names_file(&bank_pack).unwrap(),
        ));
    }
    let sources: Vec<TemplateSourceVoice> = voices
        .iter()
        .map(|(table, names)| TemplateSourceVoice {
            table,
            cue_names: names,
        })
        .collect();
    let template = derive_template(&sources).unwrap();
    std::fs::write(&out, template_to_json_text(&template).unwrap()).unwrap();
}
