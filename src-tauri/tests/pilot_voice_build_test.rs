use app_lib::format::pilot_voice_bank::{
    parse_bank, read_audio_tracks, section_directory, AudioTrack,
};
use app_lib::format::pilot_voice_build::{
    build_pilot_voice_bank, empty_lip_sync, pilot_voice_bank_id, pilot_voice_bank_name,
    plan_new_pilot_voice, rebuild_pilot_voice_bank, write_new_pilot_voice, CueMatch, NewVoiceRequest, NewVoiceTargets,
    VoiceRowRef,
};
use app_lib::format::raw_path_id::crc32_ieee;
use app_lib::format::voice_order_json::builtin_vot_template;
use app_lib::format::voice_order_table::{load_path, voice_order_self_id};
use std::path::Path;

const CLOCK: [u8; 8] = [0x80, 0xBB, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
const FULL_MASK: [u32; 3] = [1, 0x8427_FFFF, 0x000C_981F];
const PLAIN_MASK: [u32; 3] = [2, 0x8427_FFFF, 0x000C_9800];

fn le(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A TONE record shaped like OB: DTON index, mask words, length-prefixed name
/// padded to `(length + 4) & !3`, then the fields. `volume` marks which record
/// a generated cue copied.
fn tone_record(mask: [u32; 3], name: &str, volume: u32, clock: Option<i32>) -> Vec<u8> {
    let mut record = le(&mask);
    let length = name.len() + 1;
    record.push(length as u8);
    record.extend(name.as_bytes());
    record.resize(12 + ((length + 4) & !3), 0);
    record.extend(le(&[0, 8, 0, 0x22E8, volume]));
    if let Some(samples) = clock {
        record.extend(CLOCK);
        record.extend(samples.to_le_bytes());
        record.extend([0u8; 12]);
    }
    record.extend(le(&[4, 0xFFFF_FFFF]));
    record
}

fn tone_section(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = le(&[records.len() as u32]);
    let mut offset = 4 + records.len() * 8;
    for record in records {
        out.extend(le(&[offset as u32, record.len() as u32]));
        offset += record.len();
    }
    for record in records {
        out.extend(record);
    }
    out
}

fn binf(name: &str, id: u32) -> Vec<u8> {
    let mut out = le(&[0, 3]);
    let length = name.len() + 1;
    out.push(length as u8);
    out.extend(name.as_bytes());
    out.resize(8 + ((length + 4) & !3), 0);
    out.extend(id.to_le_bytes());
    out
}

fn bank(tone: &[u8]) -> Vec<u8> {
    let sections: [(&[u8; 4], Vec<u8>); 7] = [
        (b"PROP", le(&[0, 0x11, 0x0003_0001])),
        (b"BINF", binf("VO_0001_P49_6_01_ST_01", 1014)),
        (b"GRP ", le(&[1, 2, 3])),
        (b"DTON", le(&[4, 5])),
        (b"TONE", tone.to_vec()),
        (b"JUNK", vec![0; 4]),
        (b"PACK", b"RIFF-silent-wave".to_vec()),
    ];
    let mut file = Vec::new();
    file.extend(b"NUS3");
    file.extend([0u8; 4]);
    file.extend(b"BANKTOC ");
    file.extend(le(&[4 + 7 * 8, 7]));
    for (magic, payload) in &sections {
        file.extend(*magic);
        file.extend(le(&[payload.len() as u32]));
    }
    for (magic, payload) in &sections {
        file.extend(*magic);
        file.extend(le(&[payload.len() as u32]));
        file.extend(payload);
    }
    let size = (file.len() - 8) as u32;
    file[4..8].copy_from_slice(&size.to_le_bytes());
    file
}

fn pcm_wav(rate: u32, frames: u32) -> Vec<u8> {
    let data_size = frames * 2;
    let mut body = Vec::new();
    body.extend(b"fmt ");
    body.extend(16u32.to_le_bytes());
    body.extend(1u16.to_le_bytes());
    body.extend(1u16.to_le_bytes());
    body.extend(rate.to_le_bytes());
    body.extend((rate * 2).to_le_bytes());
    body.extend(2u16.to_le_bytes());
    body.extend(16u16.to_le_bytes());
    body.extend(b"data");
    body.extend(data_size.to_le_bytes());
    body.extend(vec![0u8; data_size as usize]);
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend(((body.len() + 4) as u32).to_le_bytes());
    file.extend(b"WAVE");
    file.extend(body);
    file
}

/// A PS4 ATRAC9 track: extensible fmt with the AT9 GUID, `fact` sample count, data.
fn at9_wav(samples: u32) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(b"fmt ");
    body.extend(52u32.to_le_bytes());
    body.extend(0xFFFEu16.to_le_bytes());
    body.extend(1u16.to_le_bytes());
    body.extend(48000u32.to_le_bytes());
    body.extend(12000u32.to_le_bytes());
    body.extend(256u16.to_le_bytes());
    body.extend(0u16.to_le_bytes());
    body.extend(34u16.to_le_bytes());
    body.extend(1024u16.to_le_bytes());
    body.extend(4u32.to_le_bytes());
    body.extend([
        0xD2, 0x42, 0xE1, 0x47, 0xBA, 0x36, 0x8D, 0x4D, 0x88, 0xFC, 0x61, 0x65, 0x4F, 0x8C, 0x83,
        0x6C,
    ]);
    body.extend(le(&[1, 0x0400_C80F, 0]));
    body.extend(b"fact");
    body.extend(le(&[12, samples, 256, 0]));
    body.extend(b"data");
    body.extend(512u32.to_le_bytes());
    body.extend([0u8; 512]);
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend(((body.len() + 4) as u32).to_le_bytes());
    file.extend(b"WAVE");
    file.extend(body);
    file
}

fn track(name: &str, payload: Vec<u8>) -> AudioTrack {
    AudioTrack {
        name: name.to_string(),
        payload,
    }
}

/// Sections of a bank as `(magic, payload)`, read straight from the TOC.
fn sections(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let directory = section_directory(bytes).unwrap();
    let mut at = 0x14 + u32::from_le_bytes(bytes[0x10..0x14].try_into().unwrap()) as usize;
    directory
        .into_iter()
        .map(|section| {
            let payload = bytes[at + 8..at + 8 + section.size as usize].to_vec();
            at += 8 + section.size as usize;
            (section.magic, payload)
        })
        .collect()
}

fn tone_names_and_volumes(tone: &[u8]) -> Vec<(String, u32)> {
    let count = u32::from_le_bytes(tone[0..4].try_into().unwrap()) as usize;
    (0..count)
        .map(|index| {
            let offset = u32::from_le_bytes(tone[4 + index * 8..8 + index * 8].try_into().unwrap());
            let record = &tone[offset as usize..];
            let length = record[12] as usize;
            let name = String::from_utf8(record[13..12 + length].to_vec()).unwrap();
            let tail = 12 + ((length + 4) & !3);
            let volume = u32::from_le_bytes(record[tail + 16..tail + 20].try_into().unwrap());
            (name, volume)
        })
        .collect()
}

fn source_bank() -> Vec<u8> {
    bank(&tone_section(&[
        tone_record(FULL_MASK, "vo_80_p04_title_01", 0x4080_0000, Some(1000)),
        tone_record(FULL_MASK, "vo_80_p04_win_01", 0x4086_6666, Some(2000)),
        le(&[0, 1, 0xFF]),
    ]))
}

#[test]
fn rebuilt_bank_keeps_its_binf_and_reads_ps4_atrac9_lengths() {
    let source = source_bank();
    let tracks = [
        track("vo_80_p42_win_01", at9_wav(34_560)),
        track("vo_80_p42_lock_01", pcm_wav(48000, 480)),
    ];
    let built = rebuild_pilot_voice_bank(&source, &tracks).unwrap();

    let parsed = parse_bank(&built.bytes).unwrap();
    let names: Vec<&str> = parsed.cues.iter().map(|cue| cue.name.as_str()).collect();
    assert_eq!(names, ["vo_80_p42_win_01", "vo_80_p42_lock_01"]);
    assert_eq!(parsed.cues[0].n_samples, 34_560);
    assert_eq!(parsed.cues[1].n_samples, 480);
    assert_eq!(built.plan.cues[0].copied_from, Some(CueMatch::Suffix));
    assert_eq!(built.plan.at9_cue_count, 1);
    let new = sections(&built.bytes);
    let old = sections(&source);
    for index in [0, 1, 2, 3, 6] {
        assert_eq!(new[index], old[index], "{} must be kept", new[index].0);
    }
    assert_eq!(built.plan.name, "VO_0001_P49_6_01_ST_01");
    assert_eq!(built.plan.id, 1014);
}

#[test]
fn generated_bank_lists_the_audio_tracks_in_order_with_their_lengths() {
    let source = source_bank();
    let tracks = [
        track("vo_80_p04_win_01", pcm_wav(48000, 300)),
        track("vo_80_p04_new_01", pcm_wav(44100, 44100)),
    ];
    let built = build_pilot_voice_bank(&source, &tracks, "VO_1001_P01_0_01_ST_01").unwrap();

    let parsed = parse_bank(&built.bytes).unwrap();
    let names: Vec<&str> = parsed.cues.iter().map(|cue| cue.name.as_str()).collect();
    assert_eq!(names, ["vo_80_p04_win_01", "vo_80_p04_new_01"]);
    assert_eq!(parsed.cues[0].n_samples, 300);
    assert_eq!(parsed.cues[1].n_samples, 48000);
    assert_eq!(built.plan.clock_cue_count, 2);
    assert_eq!(built.plan.cues[0].copied_from, Some(CueMatch::Name));
    assert_eq!(built.plan.cues[1].copied_from, None);
    assert_eq!(built.plan.cues[1].seconds, Some(1.0));

    let new = sections(&built.bytes);
    let old = sections(&source);
    let magics: Vec<&str> = new.iter().map(|(magic, _)| magic.as_str()).collect();
    assert_eq!(
        magics,
        ["PROP", "BINF", "GRP ", "DTON", "TONE", "JUNK", "PACK"]
    );
    for index in [0, 2, 3, 6] {
        assert_eq!(new[index], old[index], "{} must be copied", new[index].0);
    }
    let id = crc32_ieee(b"VO_1001_P01_0_01_ST_01");
    assert_eq!(new[1].1, binf("VO_1001_P01_0_01_ST_01", id));
    assert_eq!(built.plan.id, id);
    // The win cue copies the source win record; the new cue takes the common layout.
    let volumes = tone_names_and_volumes(&new[4].1);
    assert_eq!(volumes[0].1, 0x4086_6666);
    assert_eq!(volumes[1].1, 0x4080_0000);

    let size = u32::from_le_bytes(built.bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(size + 8, built.bytes.len());
    let pack_payload = built.bytes.len() - new[6].1.len();
    assert_eq!(pack_payload % 16, 0);
    assert!((4..=16).contains(&new[5].1.len()));
    assert!(new[5].1.iter().all(|byte| *byte == 0));
}

#[test]
fn renamed_cues_copy_the_record_with_the_same_suffix() {
    let tracks = [
        track("vo_1001_p01_win_01", pcm_wav(48000, 10)),
        track("vo_1001_p01_title_01", pcm_wav(48000, 20)),
    ];
    let built = build_pilot_voice_bank(&source_bank(), &tracks, "VO_1001_P01_0_01_ST_01").unwrap();
    assert!(built
        .plan
        .cues
        .iter()
        .all(|cue| cue.copied_from == Some(CueMatch::Suffix)));
    let volumes = tone_names_and_volumes(&sections(&built.bytes)[4].1);
    assert_eq!(volumes[0], ("vo_1001_p01_win_01".to_string(), 0x4086_6666));
    assert_eq!(
        volumes[1],
        ("vo_1001_p01_title_01".to_string(), 0x4080_0000)
    );
}

#[test]
fn a_record_without_a_clock_needs_no_track_length() {
    let source = bank(&tone_section(&[tone_record(
        PLAIN_MASK,
        "vo_80_p04_o_01",
        0x4080_0000,
        None,
    )]));
    let tracks = [track("vo_80_p04_o_01", b"not a waveform".to_vec())];
    let built = build_pilot_voice_bank(&source, &tracks, "VO_1001_P01_0_01_ST_01").unwrap();
    assert_eq!(built.plan.clock_cue_count, 0);
    assert_eq!(built.plan.cues[0].seconds, None);
    assert_eq!(
        sections(&built.bytes)[4].1,
        tone_section(&[tone_record(PLAIN_MASK, "vo_80_p04_o_01", 0x4080_0000, None)])
    );
}

#[test]
fn a_clock_record_with_an_unreadable_track_is_refused() {
    let tracks = [track("vo_80_p04_win_01", b"not a waveform".to_vec())];
    let err =
        build_pilot_voice_bank(&source_bank(), &tracks, "VO_1001_P01_0_01_ST_01").unwrap_err();
    assert!(err.contains("vo_80_p04_win_01"), "{err}");
}

#[test]
fn audio_cue_names_must_be_unique_tone_names() {
    let wav = pcm_wav(48000, 10);
    let twice = [
        track("vo_80_p04_a_01", wav.clone()),
        track("VO_80_P04_A_01", wav.clone()),
    ];
    let err = build_pilot_voice_bank(&source_bank(), &twice, "VO_1001_P01_0_01_ST_01").unwrap_err();
    assert!(err.contains("appears twice"), "{err}");
    let spaced = [track("vo 80", wav)];
    let err =
        build_pilot_voice_bank(&source_bank(), &spaced, "VO_1001_P01_0_01_ST_01").unwrap_err();
    assert!(err.contains("ASCII"), "{err}");
}

#[test]
fn bank_name_and_id_follow_the_stem() {
    assert_eq!(
        pilot_voice_bank_name("vo_1001_p01_0"),
        "VO_1001_P01_0_01_ST_01"
    );
    let id = pilot_voice_bank_id("VO_1001_P01_0_01_ST_01").unwrap();
    assert_eq!(id, crc32_ieee(b"VO_1001_P01_0_01_ST_01"));
    assert!(id >= 0x1_0000);
}

#[test]
fn empty_lip_sync_is_a_kpkp_header_with_no_rows() {
    assert_eq!(empty_lip_sync(), le(&[0x504B_504B, 0, 0x10, 0]));
}

/// Real OB data. `PILOT_VOICE_DPLCACHE` is `dplcache_release`,
/// `PILOT_VOICE_VRTBL` an unpacked `pilotvoiceresourcetable.vrtbl`, and
/// `PILOT_VOICE_NEW_AUDIO` a `.nus3audio` whose cues are named
/// `vo_<work>_<pilot>_<suffix>`. The bank keeps the base bank's shared sections
/// and lists every audio cue with its length; the `.vot` is the built-in
/// template with the audio's cues, and the lip sync is empty.
#[test]
fn real_audio_builds_a_voice_from_the_template() {
    let (Ok(dpl), Ok(vrtbl), Ok(audio)) = (
        std::env::var("PILOT_VOICE_DPLCACHE"),
        std::env::var("PILOT_VOICE_VRTBL"),
        std::env::var("PILOT_VOICE_NEW_AUDIO"),
    ) else {
        return;
    };
    let table = app_lib::format::pilot_voice_resource::parse_bytes(&std::fs::read(&vrtbl).unwrap())
        .unwrap();
    let rows: Vec<VoiceRowRef> = table
        .records
        .iter()
        .map(|record| VoiceRowRef {
            stem: record.voice_stem.clone(),
            bank_package: record.bank_package,
        })
        .collect();
    let tracks = read_audio_tracks(&std::fs::read(&audio).unwrap()).unwrap();
    let request = NewVoiceRequest {
        audio_path: audio,
        dpl_cache_dir: dpl.clone(),
        stem: "VO_1001_P01_0".to_string(),
        rows,
    };
    let plan = plan_new_pilot_voice(&request).unwrap();
    let template = builtin_vot_template().unwrap();
    assert_eq!(plan.bank.cues.len(), tracks.len());
    assert_eq!(plan.bank.clock_cue_count, tracks.len());
    assert_eq!(plan.vot.situations.len(), template.situations.len());
    assert!(plan.vot.cue_refs > 0);

    let dir = std::env::temp_dir().join(format!("pilot-voice-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = |leaf: &str| dir.join(leaf).display().to_string();
    let targets = NewVoiceTargets {
        vot_path: path("vot/0xAAAAAAAA/0.vot"),
        kpkp_path: path("vot/0xAAAAAAAA/1.bin"),
        vot_structure_path: path("vot/0xAAAAAAAA_structure.json"),
        vot_hash_name: "0xAAAAAAAA".to_string(),
        bank_path: path("pilot/VO_1001_P01_0/VO_1001_P01_0_01_ST_01.nus3bank"),
        bank_structure_path: path("pilot/VO_1001_P01_0_structure.json"),
        bank_hash_name: "0xBBBBBBBB".to_string(),
    };
    write_new_pilot_voice(&request, &targets).unwrap();
    let generated = std::fs::read(&targets.bank_path).unwrap();
    let names: Vec<String> = parse_bank(&generated)
        .unwrap()
        .cues
        .into_iter()
        .map(|cue| cue.name)
        .collect();
    let audio_names: Vec<String> = tracks.iter().map(|track| track.name.clone()).collect();
    assert_eq!(names, audio_names);
    let vot = load_path(Path::new(&targets.vot_path)).unwrap().table;
    assert_eq!(vot.self_id, voice_order_self_id("vo_1001_p01_0_01"));
    assert_eq!(vot.situations.len(), template.situations.len());
    assert_eq!(std::fs::read(&targets.kpkp_path).unwrap(), empty_lip_sync());
    let pack = std::fs::read(format!("{dpl}/0x{:08X}.fhm2d", plan.bank_base.bank_package)).unwrap();
    let vanilla = app_lib::format::fhm2d::extract_fhm2d_to_memory_impl(
        &pack,
        "source.fhm2d",
        Some(app_lib::format::fhm2d::Fhm2dFormat::Sound),
    )
    .unwrap()
    .files
    .remove(0)
    .data;
    let new = sections(&generated);
    let old = sections(&vanilla);
    for index in [0, 2, 3, 6] {
        assert_eq!(
            new[index], old[index],
            "{} differs from vanilla",
            new[index].0
        );
    }
    let structure: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&targets.vot_structure_path).unwrap())
            .unwrap();
    assert_eq!(structure["Fhm2dTotalCount"], 2);
    assert_eq!(
        structure["SubFileData"][0]["fileUrl"],
        ".\\0xAAAAAAAA\\0.vot"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
