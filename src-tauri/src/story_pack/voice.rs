//! Build the one story `.nus3audio` from per-line WAV files.
//!
//! Every line of the pack's voice member needs `<wav dir>/<line key>.wav`. The
//! WAV files become the tracks of a temporary `.nus3audio` (track name = line
//! key, track order = line order), the EXVS2-Audio-Editor `--convert-bnsf-dir`
//! encodes them to BNSF / IS14 (the Over Boost pilot voice codec), and the
//! result is checked again: same names, same order, every payload BNSF.
//!
//! Two more tracks follow the lines: the voice order table pack (one
//! situation per line, the shape of the official sys_0(0x355) situation
//! 0x2655484B) and the bank pack (a pilot-voice bank whose TONE list is the
//! line tracks), complete FHM2D files the game side serves to the resource
//! manager, so the `.nus3audio` stays the only voice file.

use super::validate::{check_audio_tracks, BANK_PACK_TRACK, VOT_PACK_TRACK};
use super::{content_id, validate_source};
use crate::format::fhm2d_pack::repack_fhm2d_from_structure;
use crate::format::kpkp::empty_lip_sync;
use crate::format::pilot_voice_bank::AudioTrack;
use crate::format::pilot_voice_build::{
    build_pilot_voice_bank, load_bank_base, write_voice_packs, NewVoiceTargets, VoicePackFiles, VoiceRowRef,
};
use crate::format::voice_order_binary::{
    build_bytes, voice_order_self_id, voice_order_self_name, HearFlags, Situation, SituationCue, VoiceCondition,
    VoiceOrderTable,
};
use crate::format::nus3audio_json::write_verified;
use crate::format::pilot_voice_bank::read_native_audio_tracks;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;

const RIFF: &[u8; 4] = b"RIFF";
const WAVE: &[u8; 4] = b"WAVE";
const BNSF: &[u8; 4] = b"BNSF";
const WORK_DIR: &str = "_voice_build";
/// The reserved DPLIDs the game side asks for (architecture-v2.md section 3).
const VOT_PACK_ID: u32 = 0x81B2_5E0E;
const BANK_PACK_ID: u32 = 0x3F15_9AFC;
/// The official situation a mission plays through sys_0(0x355): chance 100 / 100, param14 900, heard by everyone.
const SITUATION_CHANCE: u32 = 100;
const SITUATION_PARAM14: u32 = 900;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceLineReport {
    pub key: String,
    pub wav_bytes: usize,
    pub bnsf_bytes: usize,
    /// Length from the WAV header, in 60 fps frames (rounded up).
    pub frames: u32,
    /// The `frames` the voice member gives this line.
    pub member_frames: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceBuildReport {
    pub bank: String,
    pub nus3audio: String,
    pub size: usize,
    pub lines: Vec<VoiceLineReport>,
}

/// Frames of a PCM WAV (`fmt ` byte rate, `data` size), rounded up.
fn wav_frames(bytes: &[u8], path: &Path) -> Result<u32, String> {
    if bytes.len() < 12 || &bytes[0..4] != RIFF || &bytes[8..12] != WAVE {
        return Err(format!("{} is not a RIFF WAVE file", path.display()));
    }
    let mut cursor = 12;
    let mut byte_rate = 0u32;
    let mut data_size = None;
    while cursor + 8 <= bytes.len() {
        let id = &bytes[cursor..cursor + 4];
        let size = u32::from_le_bytes([bytes[cursor + 4], bytes[cursor + 5], bytes[cursor + 6], bytes[cursor + 7]]);
        let body = cursor + 8;
        if id == b"fmt " && size >= 16 && body + 16 <= bytes.len() {
            byte_rate = u32::from_le_bytes([bytes[body + 8], bytes[body + 9], bytes[body + 10], bytes[body + 11]]);
        } else if id == b"data" {
            data_size = Some(size);
        }
        cursor = body + size as usize + (size as usize & 1);
    }
    let data_size = data_size.ok_or_else(|| format!("{} has no data chunk", path.display()))?;
    if byte_rate == 0 {
        return Err(format!("{} has no fmt chunk with a byte rate", path.display()));
    }
    let frames = (u64::from(data_size) * 60).div_ceil(u64::from(byte_rate));
    u32::try_from(frames).map_err(|_| format!("{} is too long", path.display()))
}

/// Validate `source`, encode its voice lines from `wav_dir` with `encoder`, write `<output>/<BANK>.nus3audio`.
pub fn build_story_voice(
    source: &Path,
    wav_dir: &Path,
    encoder: &Path,
    dpl_cache_dir: &Path,
    bank_base_package: u32,
    output: &Path,
) -> Result<VoiceBuildReport, String> {
    let pack = validate_source(source, None)?;
    let voice = pack
        .voices
        .first()
        .ok_or("the pack has no voice member: nothing to build")?;
    let mut files = Vec::with_capacity(voice.lines.len());
    let mut lines = Vec::with_capacity(voice.lines.len());
    for (index, line) in voice.lines.iter().enumerate() {
        let path = wav_dir.join(format!("{}.wav", line.key));
        let data = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let frames = wav_frames(&data, &path)?;
        lines.push(VoiceLineReport {
            key: line.key.clone(),
            wav_bytes: data.len(),
            bnsf_bytes: 0,
            frames,
            member_frames: line.frames,
        });
        files.push(nus3audio::AudioFile {
            id: u32::try_from(index).map_err(|e| e.to_string())?,
            name: line.key.clone(),
            data,
        });
    }
    let unencoded = write_verified(&nus3audio::Nus3audioFile { files })?;

    let work = output.join(WORK_DIR);
    if work.exists() {
        return Err(format!("{} exists (a previous build stopped half way); remove it first", work.display()));
    }
    let encode_in = work.join("in");
    let encode_out = work.join("out");
    fs::create_dir_all(&encode_in).map_err(|e| format!("{}: {e}", encode_in.display()))?;
    let file_name = format!("{}.nus3audio", voice.key);
    fs::write(encode_in.join(&file_name), &unencoded).map_err(|e| e.to_string())?;
    let status = Command::new(encoder)
        .arg("--convert-bnsf-dir")
        .arg(&encode_in)
        .arg(&encode_out)
        .arg("--overwrite")
        .status()
        .map_err(|e| format!("{}: {e}", encoder.display()))?;
    if !status.success() {
        return Err(format!("{} failed ({status}); {} kept for inspection", encoder.display(), work.display()));
    }
    let encoded = fs::read(encode_out.join(&file_name)).map_err(|e| format!("encoded {file_name}: {e}"))?;
    let tracks = read_native_audio_tracks(&encoded)?;
    let names: Vec<String> = tracks.iter().map(|track| track.name.to_string()).collect();
    check_audio_tracks(voice, &names)?;
    for (report, track) in lines.iter_mut().zip(&tracks) {
        if track.payload.len() < 4 || &track.payload[0..4] != BNSF {
            return Err(format!("track {} is not BNSF after encoding", track.name));
        }
        report.bnsf_bytes = track.payload.len();
    }
    let line_tracks: Vec<AudioTrack> = tracks
        .iter()
        .map(|track| AudioTrack { name: track.name.to_string(), payload: track.payload.to_vec() })
        .collect();
    let (vot_pack, bank_pack) =
        build_voice_packs(&voice.key, &line_tracks, dpl_cache_dir, bank_base_package, &work)?;
    let mut files: Vec<nus3audio::AudioFile> = line_tracks
        .into_iter()
        .enumerate()
        .map(|(index, track)| nus3audio::AudioFile { id: index as u32, name: track.name, data: track.payload })
        .collect();
    let next = files.len() as u32;
    files.push(nus3audio::AudioFile { id: next, name: VOT_PACK_TRACK.to_string(), data: vot_pack });
    files.push(nus3audio::AudioFile { id: next + 1, name: BANK_PACK_TRACK.to_string(), data: bank_pack });
    let encoded = write_verified(&nus3audio::Nus3audioFile { files })?;
    fs::create_dir_all(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let target = output.join(&file_name);
    fs::write(&target, &encoded).map_err(|e| format!("{}: {e}", target.display()))?;
    fs::remove_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    Ok(VoiceBuildReport {
        bank: voice.key.clone(),
        nus3audio: target.display().to_string(),
        size: encoded.len(),
        lines,
    })
}

/// The voice order table: one situation per line, situation id and cue id both `crc32(UPPER(line key))`.
fn story_voice_order(bank_key: &str, tracks: &[AudioTrack]) -> VoiceOrderTable {
    let all = HearFlags { own: true, team: true, all: true, target: true };
    VoiceOrderTable {
        self_id: voice_order_self_id(&voice_order_self_name(bank_key)),
        situations: tracks
            .iter()
            .map(|track| Situation {
                situation_id: content_id(&track.name),
                condition: VoiceCondition::ALWAYS,
                player_chance: SITUATION_CHANCE,
                other_chance: SITUATION_CHANCE,
                param14: SITUATION_PARAM14,
                flag18: false,
                hear: all,
                flag2c: true,
                cues: vec![SituationCue { cue_id: content_id(&track.name), defer: 0 }],
            })
            .collect(),
        dialogues: Vec::new(),
        deferred_cues: Vec::new(),
    }
}

/// The vot pack and the bank pack as complete FHM2D files, built in `work`.
fn build_voice_packs(
    bank_key: &str,
    tracks: &[AudioTrack],
    dpl_cache_dir: &Path,
    bank_base_package: u32,
    work: &Path,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let base = load_bank_base(dpl_cache_dir, &[VoiceRowRef { stem: None, bank_package: bank_base_package }])?;
    // The bank is named after its stream file, as every vanilla pilot bank is.
    let bank = build_pilot_voice_bank(base.bank_bytes(), tracks, &bank_key.to_uppercase())?;
    let vot = build_bytes(&story_voice_order(bank_key, tracks))?;
    let packs = work.join("packs");
    let path = |name: &str| packs.join(name).display().to_string();
    let targets = NewVoiceTargets {
        vot_path: path("vot/0.vot"),
        kpkp_path: path("vot/1.bin"),
        vot_structure_path: path("vot_structure.json"),
        vot_hash_name: format!("0x{VOT_PACK_ID:08X}"),
        bank_path: path("bank/0.nus3bank"),
        bank_structure_path: path("bank_structure.json"),
        bank_hash_name: format!("0x{BANK_PACK_ID:08X}"),
    };
    let lip_sync = empty_lip_sync();
    write_voice_packs(&base, &targets, &VoicePackFiles { vot: &vot, lip_sync: &lip_sync, bank: &bank.bytes })?;
    let pack = |structure: &str, id: u32| -> Result<Vec<u8>, String> {
        let output = packs.join(format!("0x{id:08X}.fhm2d"));
        let result = repack_fhm2d_from_structure(
            structure,
            output.to_str().ok_or("work path is not UTF-8")?,
            false,
            None,
        )?;
        fs::read(&result.output_path).map_err(|e| format!("{}: {e}", result.output_path))
    };
    Ok((pack(&targets.vot_structure_path, VOT_PACK_ID)?, pack(&targets.bank_structure_path, BANK_PACK_ID)?))
}
