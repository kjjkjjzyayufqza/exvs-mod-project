//! `fhm2d_tool story ...`: validate, pack, unpack and id helpers for the story pack.

use super::media_probe::check_media_files;
use super::{
    build_story_voice, check_units, content_id, lint_source, new_chapter, pack_id, pack_source, refresh_media,
    timeline_report, unpack_pack, validate_source,
};
use super::model::{parse_hex_u32, Tempo};
use serde_json::json;
use std::path::Path;

pub const USAGE: &str = "Usage:
  fhm2d_tool story validate <source_dir> [--audio <story.nus3audio>]
      [--units <character_id_table.bin> --pack-dir <dir> [--pack-dir <dir> ...]]   (every unit's six packs exist)
      [--media-dir <800etcetera/movie/story>]   (every picture / movie plays and matches media/media.json)
  fhm2d_tool story media <source_dir> --media-dir <dir> [--write]   (probe the media files; --write records their facts)
  fhm2d_tool story lint <source_dir>     (design warnings: tempo, spawns, captions, budgets)
  fhm2d_tool story new <source_dir> --chapter <key> --story <story key> --tempo <blitz|standard|siege|duel|escort|pursuit|prologue>
  fhm2d_tool story timeline <game log> --output <page.html>   (tempo of the last story battle in the log)
  fhm2d_tool story pack <source_dir> --output <dir> [--audio <story.nus3audio>] [--replace]
  fhm2d_tool story unpack <pack.fhm2d> --output <empty_dir>
  fhm2d_tool story voice-build <source_dir> --wav <dir of <line>.wav> --encoder <exvs2_audio_editor.exe>
      --dplcache <data/x64/dplcache_release> --bank-base <0x pilot voice bank pack id> --output <dir>
  fhm2d_tool story ids <key>...          (content ids: crc32 of the upper-case key)
  fhm2d_tool story pack-id <pack_key>    (DPLID of the packed file)";

fn flag_value<'a>(args: &'a [String], flag: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|arg| arg == flag) {
        Some(index) => args
            .get(index + 1)
            .map(|value| Some(value.as_str()))
            .ok_or_else(|| format!("{flag} needs a value")),
        None => Ok(None),
    }
}

/// Every value of a flag that may repeat.
fn flag_values<'a>(args: &'a [String], flag: &str) -> Result<Vec<&'a str>, String> {
    let mut values = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        if arg == flag {
            values.push(args.get(index + 1).map(String::as_str).ok_or_else(|| format!("{flag} needs a value"))?);
        }
    }
    Ok(values)
}

/// Positional arguments: everything that is neither a flag nor a flag value.
fn positionals<'a>(args: &'a [String], valued: &[&str], switches: &[&str]) -> Result<Vec<&'a str>, String> {
    let mut out = Vec::new();
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
        } else if valued.contains(&arg.as_str()) {
            skip = true;
        } else if arg.starts_with("--") {
            if !switches.contains(&arg.as_str()) {
                return Err(format!("unknown option {arg}\n{USAGE}"));
            }
        } else {
            out.push(arg.as_str());
        }
    }
    Ok(out)
}

fn one_positional<'a>(args: &'a [String], valued: &[&str], switches: &[&str]) -> Result<&'a str, String> {
    match positionals(args, valued, switches)?.as_slice() {
        [single] => Ok(single),
        _ => Err(USAGE.to_string()),
    }
}

fn print(value: serde_json::Value) -> Result<(), String> {
    println!("{}", serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?);
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    match command.as_str() {
        "validate" => {
            let source = one_positional(rest, &["--audio", "--units", "--pack-dir", "--media-dir"], &[])?;
            let audio = flag_value(rest, "--audio")?.map(Path::new);
            let pack = validate_source(Path::new(source), audio)?;
            let media = match flag_value(rest, "--media-dir")? {
                Some(dir) => Some(check_media_files(&pack, Path::new(dir))?),
                None => None,
            };
            let pack_dirs: Vec<&Path> = flag_values(rest, "--pack-dir")?.into_iter().map(Path::new).collect();
            let units = match flag_value(rest, "--units")? {
                Some(table) => Some(check_units(&pack, Path::new(table), &pack_dirs)?),
                None if !pack_dirs.is_empty() => return Err(format!("--pack-dir needs --units
{USAGE}")),
                None => None,
            };
            print(json!({
                "tool": "story",
                "valid": true,
                "packKey": pack.header.key,
                "packId": format!("0x{:08X}", pack_id(&pack.header.key)?),
                "series": pack.series.len(),
                "stories": pack.stories.len(),
                "chapters": pack.chapters.len(),
                "languages": pack.header.languages.iter().map(|l| l.code()).collect::<Vec<_>>(),
                "voiceLines": pack.voices.iter().map(|v| v.lines.len()).sum::<usize>(),
                "audioChecked": audio.is_some(),
                "cutscenes": pack.chapters.iter().map(|c| c.cutscenes.len()).sum::<usize>(),
                "mediaItems": pack.media.iter().map(|m| m.items.len()).sum::<usize>(),
                "mediaFiles": media,
                "units": units
            }))
        }
        "media" => {
            let source = one_positional(rest, &["--media-dir"], &["--write"])?;
            let dir = flag_value(rest, "--media-dir")?.ok_or(USAGE)?;
            let write = rest.iter().any(|arg| arg == "--write");
            print(serde_json::to_value(refresh_media(Path::new(source), Path::new(dir), write)?).map_err(|e| e.to_string())?)
        }
        "lint" => {
            let source = one_positional(rest, &[], &[])?;
            print(serde_json::to_value(lint_source(Path::new(source))?).map_err(|e| e.to_string())?)
        }
        "new" => {
            let source = one_positional(rest, &["--chapter", "--story", "--tempo"], &[])?;
            let chapter = flag_value(rest, "--chapter")?.ok_or(USAGE)?;
            let story = flag_value(rest, "--story")?.ok_or(USAGE)?;
            let tempo_name = flag_value(rest, "--tempo")?.ok_or(USAGE)?;
            let tempo = Tempo::ALL
                .into_iter()
                .find(|tempo| tempo.name() == tempo_name)
                .ok_or_else(|| format!("unknown tempo {tempo_name:?}
{USAGE}"))?;
            print(serde_json::to_value(new_chapter(Path::new(source), chapter, story, tempo)?).map_err(|e| e.to_string())?)
        }
        "timeline" => {
            let log = one_positional(rest, &["--output"], &[])?;
            let output = flag_value(rest, "--output")?.ok_or(USAGE)?;
            print(serde_json::to_value(timeline_report(Path::new(log), Path::new(output))?).map_err(|e| e.to_string())?)
        }
        "pack" => {
            let source = one_positional(rest, &["--output", "--audio"], &["--replace"])?;
            let output = flag_value(rest, "--output")?.ok_or(USAGE)?;
            let audio = flag_value(rest, "--audio")?.map(Path::new);
            let replace = rest.iter().any(|arg| arg == "--replace");
            let report = pack_source(Path::new(source), Path::new(output), audio, replace)?;
            print(serde_json::to_value(report).map_err(|e| e.to_string())?)
        }
        "unpack" => {
            let fhm2d = one_positional(rest, &["--output"], &[])?;
            let output = flag_value(rest, "--output")?.ok_or(USAGE)?;
            let report = unpack_pack(Path::new(fhm2d), Path::new(output))?;
            print(serde_json::to_value(report).map_err(|e| e.to_string())?)
        }
        "voice-build" => {
            let source = one_positional(rest, &["--wav", "--encoder", "--dplcache", "--bank-base", "--output"], &[])?;
            let wav = flag_value(rest, "--wav")?.ok_or(USAGE)?;
            let encoder = flag_value(rest, "--encoder")?.ok_or(USAGE)?;
            let dplcache = flag_value(rest, "--dplcache")?.ok_or(USAGE)?;
            let bank_base = parse_hex_u32(flag_value(rest, "--bank-base")?.ok_or(USAGE)?)?;
            let output = flag_value(rest, "--output")?.ok_or(USAGE)?;
            let report = build_story_voice(
                Path::new(source),
                Path::new(wav),
                Path::new(encoder),
                Path::new(dplcache),
                bank_base,
                Path::new(output),
            )?;
            print(serde_json::to_value(report).map_err(|e| e.to_string())?)
        }
        "ids" => {
            let keys = positionals(rest, &[], &[])?;
            if keys.is_empty() {
                return Err(USAGE.to_string());
            }
            print(json!(keys
                .iter()
                .map(|key| json!({ "key": key, "id": content_id(key), "hex": format!("0x{:08X}", content_id(key)) }))
                .collect::<Vec<_>>()))
        }
        "pack-id" => {
            let key = one_positional(rest, &[], &[])?;
            print(json!({ "packKey": key, "packId": format!("0x{:08X}", pack_id(key)?) }))
        }
        _ => Err(USAGE.to_string()),
    }
}
