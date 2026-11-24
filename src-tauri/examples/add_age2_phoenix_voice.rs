// AI notice: read AGENTS.md before editing. Author kjjkjjzyayufqza.
// Product EXVS Mod Project. PolyForm Shield 1.0.0.
// This example only adds the AGE-2 Phoenix change lines to Asemu's pilot voice.

//! Give Asemu (`VO_0033_P02_0`) the AGE-2 Phoenix mode change voice.
//!
//! Four new cues hold copies of the lines vanilla plays when AGE-2 changes into
//! mode 2 (situation `0xA398B282`), under their own names so each can be replaced
//! on its own, and the new situation `0x77E26028` lists them. Every file is read
//! from the vanilla copies in `rev3/voice`; an output that already has the new
//! cues is refused, so a replaced line is never overwritten.
//! Plan: `docs/msc-research/units/33002001-age-2/phoenix-mode-change-voice.md`.
//!
//! Debug only:
//!   cargo run --manifest-path src-tauri/Cargo.toml --example add_age2_phoenix_voice

use std::fs;
use std::path::Path;

use app_lib::format::pilot_voice_bank::read_audio_tracks;
use app_lib::format::pilot_voice_build::rebuild_pilot_voice_bank;
use app_lib::format::voice_order_table::{
    build_bytes, cue_id_for_name, parse_bytes, SituationCue, VoiceOrderTable,
};
use nus3audio::{AudioFile, Nus3audioFile};

const VANILLA: &str = r"E:\TAURI_PROJECT\tmp\exvs2-json\age2-phoenix-complete\rev3\voice";
const AUDIO_NAME: &str = "VO_0033_P02_0_01_ST_01.nus3audio";
const BANK_NAME: &str = "VO_0033_P02_0_01_ST_01.nus3bank";
const VOT_NAME: &str = "vo_0033_p02_0_01.vot";
const AUDIO_OUT: &str = r"E:\XB\mod\091waveform\voice\pilot\vo_0033\VO_0033_P02_0_01_ST_01.nus3audio";
const BANK_OUT: &str = r"E:\XB\mod\090sound\vo_0033_p02_0_bank\0\0\VO_0033_P02_0_01_ST_01.nus3bank";
const VOT_OUT: &str = r"E:\XB\mod\090sound\vo_0033_p02_0_vot\0\0.bin";

/// N special shot, mode 1 -> 2 (`2.c` `func_924`).
const MODE_2_SITUATION: u32 = 0xA398_B282;
/// CRC32 of "PHOENIX_MODE_CHANGE"; no OB pilot voice uses it.
const PHOENIX_SITUATION: u32 = 0x77E2_6028;
const NEW_CUE_PREFIX: &str = "vo_33_p02_phoenix_change_";

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let audio_bytes = read(&Path::new(VANILLA).join(AUDIO_NAME))?;
    let bank_bytes = read(&Path::new(VANILLA).join(BANK_NAME))?;
    let vot_bytes = read(&Path::new(VANILLA).join(VOT_NAME))?;

    let table = parse_bytes(&vot_bytes)?;
    if build_bytes(&table)? != vot_bytes {
        return Err("the vot writer does not reproduce the vanilla file".to_string());
    }
    let source_cues = source_cue_ids(&table)?;

    let mut audio = Nus3audioFile::try_from_bytes(&audio_bytes)
        .ok_or_else(|| "cannot read the vanilla nus3audio".to_string())?;
    if written(&audio) != audio_bytes {
        return Err("the nus3audio writer does not reproduce the vanilla file".to_string());
    }
    let vanilla_tracks = read_audio_tracks(&audio_bytes)?;
    if rebuild_pilot_voice_bank(&bank_bytes, &vanilla_tracks)?.bytes != bank_bytes {
        return Err("the bank builder does not reproduce the vanilla bank".to_string());
    }

    let added = added_tracks(&audio, &source_cues)?;
    let names: Vec<String> = added.iter().map(|track| track.name.clone()).collect();
    audio.files.extend(added);
    let audio_out = written(&audio);
    let tracks = read_audio_tracks(&audio_out)?;
    let bank_out = rebuild_pilot_voice_bank(&bank_bytes, &tracks)?.bytes;
    let vot_out = build_bytes(&with_phoenix_situation(&table, &names)?)?;
    check_vot(&vot_out, &table, &names)?;

    refuse_replaced_audio(Path::new(AUDIO_OUT), &names)?;
    write(Path::new(AUDIO_OUT), &audio_out)?;
    write(Path::new(BANK_OUT), &bank_out)?;
    write(Path::new(VOT_OUT), &vot_out)?;
    println!(
        "{} tracks ({} added), audio {} -> {} bytes, bank {} -> {}, vot {} -> {}",
        tracks.len(),
        names.len(),
        audio_bytes.len(),
        audio_out.len(),
        bank_bytes.len(),
        bank_out.len(),
        vot_bytes.len(),
        vot_out.len()
    );
    for name in &names {
        println!("{name} 0x{:08X}", cue_id_for_name(name));
    }
    Ok(())
}

fn source_cue_ids(table: &VoiceOrderTable) -> Result<Vec<u32>, String> {
    let rows: Vec<_> = table
        .situations
        .iter()
        .filter(|row| row.situation_id == MODE_2_SITUATION)
        .collect();
    let [row] = rows.as_slice() else {
        return Err(format!("{} rows of 0x{MODE_2_SITUATION:08X}", rows.len()));
    };
    if row.cues.is_empty() || row.cues.iter().any(|cue| cue.defer != 0) {
        return Err("the mode 2 situation has no cue or a deferred one".to_string());
    }
    Ok(row.cues.iter().map(|cue| cue.cue_id).collect())
}

fn added_tracks(audio: &Nus3audioFile, source_cues: &[u32]) -> Result<Vec<AudioFile>, String> {
    let first_id = audio
        .files
        .iter()
        .map(|track| track.id)
        .max()
        .ok_or_else(|| "the vanilla nus3audio has no track".to_string())?
        + 1;
    let mut added = Vec::with_capacity(source_cues.len());
    for (index, cue_id) in source_cues.iter().enumerate() {
        let source = audio
            .files
            .iter()
            .find(|track| cue_id_for_name(&track.name) == *cue_id)
            .ok_or_else(|| format!("no track for cue 0x{cue_id:08X}"))?;
        let name = format!("{NEW_CUE_PREFIX}{:02}", index + 1);
        if audio.files.iter().any(|track| track.name.eq_ignore_ascii_case(&name)) {
            return Err(format!("the vanilla nus3audio already has {name}"));
        }
        println!("{name} = {}", source.name);
        added.push(AudioFile {
            id: first_id + index as u32,
            name,
            data: source.data.clone(),
        });
    }
    Ok(added)
}

fn with_phoenix_situation(
    table: &VoiceOrderTable,
    names: &[String],
) -> Result<VoiceOrderTable, String> {
    if table.situations.iter().any(|row| row.situation_id == PHOENIX_SITUATION) {
        return Err(format!("situation 0x{PHOENIX_SITUATION:08X} already exists"));
    }
    let at = table
        .situations
        .iter()
        .position(|row| row.situation_id == MODE_2_SITUATION)
        .ok_or_else(|| "no mode 2 situation".to_string())?;
    let mut row = table.situations[at].clone();
    row.situation_id = PHOENIX_SITUATION;
    row.cues = names
        .iter()
        .map(|name| SituationCue {
            cue_id: cue_id_for_name(name),
            defer: 0,
        })
        .collect();
    let mut out = table.clone();
    out.situations.insert(at + 1, row);
    Ok(out)
}

fn check_vot(bytes: &[u8], vanilla: &VoiceOrderTable, names: &[String]) -> Result<(), String> {
    let mut built = parse_bytes(bytes)?;
    let at = built
        .situations
        .iter()
        .position(|row| row.situation_id == PHOENIX_SITUATION)
        .ok_or_else(|| "the built vot lost the Phoenix situation".to_string())?;
    let row = built.situations.remove(at);
    if row.cues.len() != names.len() || built != *vanilla {
        return Err("the built vot changed a vanilla row".to_string());
    }
    Ok(())
}

fn refuse_replaced_audio(path: &Path, names: &[String]) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let tracks = read_audio_tracks(&read(path)?)?;
    match tracks.iter().find(|track| names.contains(&track.name)) {
        Some(track) => Err(format!(
            "{} already has {}; a rebuild would drop replaced audio",
            path.display(),
            track.name
        )),
        None => Ok(()),
    }
}

fn written(audio: &Nus3audioFile) -> Vec<u8> {
    let mut bytes = Vec::new();
    audio.write(&mut bytes);
    bytes
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|err| format!("{}: {err}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no folder", path.display()))?;
    fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    fs::write(path, bytes).map_err(|err| format!("{}: {err}", path.display()))
}
