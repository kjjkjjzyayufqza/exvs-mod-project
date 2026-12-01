// AI notice: read AGENTS.md before editing. Author kjjkjjzyayufqza.
// Product EXVS Mod Project. PolyForm Shield 1.0.0.
// This example only adds the AGE-2 Phoenix win lines to Asemu's pilot voice.

//! Give Asemu (`VO_0033_P02_0`) a Phoenix-only win line.
//!
//! Four new cues hold copies of the lines his win situation `0xD81AC5A0` plays, under their own
//! names so each can be replaced on its own, and the new situation `0x80404553`
//! (CRC32 of "PHOENIX_WIN") lists them with the win row's chance, priority and hearing flags.
//! The AGE-2 Phoenix win tick plays it (`sys_58(0x9, 0x80404553)`).
//!
//! Unlike `add_age2_phoenix_voice` (built from the vanilla copies), this one extends the current
//! files in E:\XB\mod, which already hold the Phoenix change lines: each writer must first rebuild
//! its file byte for byte, a file that already has the new cues or situation is refused, and only
//! the new rows change. The author replaced the change lines' audio with the audio editor on
//! 2026-11-22 without rebuilding the bank, so the bank still matches the audio it was built from
//! (kept in `BANK_AUDIO`, the 2026-11-28 backup): the bank builder is checked against that one,
//! and the new bank, built from the current audio, also takes the replaced lines' lengths.
//! Plan: `docs/msc-research/units/33002001-age-2/phoenix-weapons/result-win.md`.
//!
//! Debug only, with the three files backed up first:
//!   cargo run --manifest-path src-tauri/Cargo.toml --example add_age2_phoenix_win_voice

use std::fs;
use std::path::Path;

use app_lib::format::pilot_voice_bank::read_audio_tracks;
use app_lib::format::pilot_voice_build::rebuild_pilot_voice_bank;
use app_lib::format::voice_order_table::{
    build_bytes, cue_id_for_name, parse_bytes, SituationCue, VoiceOrderTable,
};
use nus3audio::{AudioFile, Nus3audioFile};

const AUDIO: &str = r"E:\XB\mod\091waveform\voice\pilot\vo_0033\VO_0033_P02_0_01_ST_01.nus3audio";
const BANK: &str = r"E:\XB\mod\090sound\vo_0033_p02_0_bank\0\0\VO_0033_P02_0_01_ST_01.nus3bank";
const VOT: &str = r"E:\XB\mod\090sound\vo_0033_p02_0_vot\0\0.bin";
/// The audio the current bank was built from (before the author's replaced change lines).
const BANK_AUDIO: &str = r"E:\XB\mod\_backup_20261128_age2_phoenix_win_r11\091waveform\voice\pilot\vo_0033\VO_0033_P02_0_01_ST_01.nus3audio";

/// The pilot's win line (the engine's result win voice).
const WIN_SITUATION: u32 = 0xD81A_C5A0;
/// CRC32 of "PHOENIX_WIN"; no OB pilot voice uses it.
const PHOENIX_WIN_SITUATION: u32 = 0x8040_4553;
const NEW_CUE_PREFIX: &str = "vo_33_p02_phoenix_win_";

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let audio_bytes = read(Path::new(AUDIO))?;
    let bank_bytes = read(Path::new(BANK))?;
    let vot_bytes = read(Path::new(VOT))?;

    let table = parse_bytes(&vot_bytes)?;
    if build_bytes(&table)? != vot_bytes {
        return Err("the vot writer does not reproduce the current file".to_string());
    }
    let source_cues = win_cue_ids(&table)?;

    let mut audio = Nus3audioFile::try_from_bytes(&audio_bytes)
        .ok_or_else(|| "cannot read the current nus3audio".to_string())?;
    if written(&audio) != audio_bytes {
        return Err("the nus3audio writer does not reproduce the current file".to_string());
    }
    let bank_tracks = read_audio_tracks(&read(Path::new(BANK_AUDIO))?)?;
    if rebuild_pilot_voice_bank(&bank_bytes, &bank_tracks)?.bytes != bank_bytes {
        return Err(
            "the bank builder does not reproduce the current bank from its audio".to_string(),
        );
    }
    let current_tracks = read_audio_tracks(&audio_bytes)?;
    if !bank_tracks
        .iter()
        .map(|track| &track.name)
        .eq(current_tracks.iter().map(|track| &track.name))
    {
        return Err("the current audio lists other cues than the bank's audio".to_string());
    }

    let added = added_tracks(&audio, &source_cues)?;
    let names: Vec<String> = added.iter().map(|track| track.name.clone()).collect();
    audio.files.extend(added);
    let audio_out = written(&audio);
    let tracks = read_audio_tracks(&audio_out)?;
    let bank_out = rebuild_pilot_voice_bank(&bank_bytes, &tracks)?.bytes;
    let vot_out = build_bytes(&with_win_situation(&table, &names)?)?;
    check_vot(&vot_out, &table, &names)?;

    write(Path::new(AUDIO), &audio_out)?;
    write(Path::new(BANK), &bank_out)?;
    write(Path::new(VOT), &vot_out)?;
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

fn win_cue_ids(table: &VoiceOrderTable) -> Result<Vec<u32>, String> {
    if table
        .situations
        .iter()
        .any(|row| row.situation_id == PHOENIX_WIN_SITUATION)
    {
        return Err(format!(
            "situation 0x{PHOENIX_WIN_SITUATION:08X} already exists"
        ));
    }
    let rows: Vec<_> = table
        .situations
        .iter()
        .filter(|row| row.situation_id == WIN_SITUATION)
        .collect();
    let [row] = rows.as_slice() else {
        return Err(format!("{} rows of 0x{WIN_SITUATION:08X}", rows.len()));
    };
    if row.cues.is_empty() || row.cues.iter().any(|cue| cue.defer != 0) {
        return Err("the win situation has no cue or a deferred one".to_string());
    }
    Ok(row.cues.iter().map(|cue| cue.cue_id).collect())
}

fn added_tracks(audio: &Nus3audioFile, source_cues: &[u32]) -> Result<Vec<AudioFile>, String> {
    let first_id = audio
        .files
        .iter()
        .map(|track| track.id)
        .max()
        .ok_or_else(|| "the nus3audio has no track".to_string())?
        + 1;
    let mut added = Vec::with_capacity(source_cues.len());
    for (index, cue_id) in source_cues.iter().enumerate() {
        let source = audio
            .files
            .iter()
            .find(|track| cue_id_for_name(&track.name) == *cue_id)
            .ok_or_else(|| format!("no track for cue 0x{cue_id:08X}"))?;
        let name = format!("{NEW_CUE_PREFIX}{:02}", index + 1);
        if audio
            .files
            .iter()
            .any(|track| track.name.eq_ignore_ascii_case(&name))
        {
            return Err(format!("the nus3audio already has {name}"));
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

fn with_win_situation(
    table: &VoiceOrderTable,
    names: &[String],
) -> Result<VoiceOrderTable, String> {
    let at = table
        .situations
        .iter()
        .position(|row| row.situation_id == WIN_SITUATION)
        .ok_or_else(|| "no win situation".to_string())?;
    let mut row = table.situations[at].clone();
    row.situation_id = PHOENIX_WIN_SITUATION;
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

fn check_vot(bytes: &[u8], current: &VoiceOrderTable, names: &[String]) -> Result<(), String> {
    let mut built = parse_bytes(bytes)?;
    let at = built
        .situations
        .iter()
        .position(|row| row.situation_id == PHOENIX_WIN_SITUATION)
        .ok_or_else(|| "the built vot lost the Phoenix win situation".to_string())?;
    let row = built.situations.remove(at);
    if row.cues.len() != names.len() || built != *current {
        return Err("the built vot changed another row".to_string());
    }
    Ok(())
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
    fs::write(path, bytes).map_err(|err| format!("{}: {err}", path.display()))
}
