//! Story media files (section 4.7): what the game's own loader can play, read from the files' headers.
//!
//! Movies: MP4 with `moov` before `mdat` (faststart), one H.264 video track (`avc1` / `avc3`, Baseline / Main / High,
//! so 8-bit 4:2:0) of at most 1920x1080 and 60 fps, and no sound or one AAC-LC 48 kHz stereo track; at most ten
//! minutes. Pictures: PNG or JPEG (baseline or progressive) of at most 4096 pixels a side. Media Foundation (movies)
//! and WIC (pictures) decode exactly this on every Windows 10 / 11 but the N editions, so the tools refuse anything
//! else instead of the game failing late.

use super::layout::{read_source, write_media_bank};
use super::model::*;
use super::StoryPack;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// A file's own facts, as the media member records them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MediaProbe {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub audio: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFileReport {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub file: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub audio: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaReport {
    pub media_dir: String,
    pub files: Vec<MediaFileReport>,
    /// `media/media.json` was rewritten with the files' facts.
    pub written: bool,
}

const H264_PROFILES: [(u8, &str); 3] = [(66, "Baseline"), (77, "Main"), (100, "High")];
const AAC_OBJECT_TYPE: u8 = 0x40;
const AAC_LC: u8 = 2;
const AAC_RATES: [u32; 13] = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];
const GAME_FPS: u64 = 60;

fn be16(bytes: &[u8], at: usize) -> Result<u16, String> {
    bytes.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]])).ok_or_else(|| "file ends inside a header".to_string())
}

fn be32(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| "file ends inside a header".to_string())
}

fn be64(bytes: &[u8], at: usize) -> Result<u64, String> {
    let high = u64::from(be32(bytes, at)?);
    let low = u64::from(be32(bytes, at + 4)?);
    Ok(high << 32 | low)
}

/// One ISO BMFF box: its type and the byte range of its body.
struct Mp4Box {
    kind: [u8; 4],
    body: std::ops::Range<usize>,
}

/// The boxes inside `range` of `bytes`, in file order.
fn boxes(bytes: &[u8], range: std::ops::Range<usize>) -> Result<Vec<Mp4Box>, String> {
    let mut out = Vec::new();
    let mut at = range.start;
    while at < range.end {
        let size = be32(bytes, at)? as u64;
        let kind: [u8; 4] = bytes.get(at + 4..at + 8).ok_or("file ends inside a box header")?.try_into().map_err(|_| "box type")?;
        let (header, size) = match size {
            0 => (8u64, (range.end - at) as u64),
            1 => (16u64, be64(bytes, at + 8)?),
            size => (8u64, size),
        };
        let end = at as u64 + size;
        if size < header || end > range.end as u64 {
            return Err(format!("box {:?} at byte {at} runs past its parent", String::from_utf8_lossy(&kind)));
        }
        out.push(Mp4Box { kind, body: at + header as usize..end as usize });
        at = end as usize;
    }
    Ok(out)
}

fn child<'a>(list: &'a [Mp4Box], kind: &[u8; 4]) -> Option<&'a Mp4Box> {
    list.iter().find(|b| &b.kind == kind)
}

fn need_child<'a>(list: &'a [Mp4Box], kind: &[u8; 4], parent: &str) -> Result<&'a Mp4Box, String> {
    child(list, kind).ok_or_else(|| format!("{parent} has no {} box", String::from_utf8_lossy(kind)))
}

/// `(timescale, duration)` of an `mvhd` / `mdhd` full box.
fn header_time(bytes: &[u8], body: &std::ops::Range<usize>) -> Result<(u32, u64), String> {
    let version = *bytes.get(body.start).ok_or("empty time header")?;
    match version {
        0 => Ok((be32(bytes, body.start + 12)?, u64::from(be32(bytes, body.start + 16)?))),
        1 => Ok((be32(bytes, body.start + 20)?, be64(bytes, body.start + 24)?)),
        other => Err(format!("time header version {other} is unknown")),
    }
}

struct Video {
    width: u32,
    height: u32,
    samples: u64,
    seconds: f64,
}

/// Reads the AAC config of an `mp4a` sample entry's `esds` box.
fn check_aac(bytes: &[u8], esds: &std::ops::Range<usize>) -> Result<(), String> {
    // Descriptors after the full box header: tag, a 1..4 byte length (high bit = more), then the body.
    let mut at = esds.start + 4;
    let read_descriptor = |at: &mut usize| -> Result<(u8, usize), String> {
        let tag = *bytes.get(*at).ok_or("esds ends early")?;
        *at += 1;
        let mut length = 0usize;
        for _ in 0..4 {
            let byte = *bytes.get(*at).ok_or("esds ends early")?;
            *at += 1;
            length = length << 7 | usize::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                break;
            }
        }
        Ok((tag, length))
    };
    let (tag, _) = read_descriptor(&mut at)?;
    if tag != 0x03 {
        return Err("the sound track's esds has no ES descriptor".to_string());
    }
    let flags = *bytes.get(at + 2).ok_or("esds ends early")?;
    at += 3;
    if flags & 0x80 != 0 {
        at += 2;
    }
    if flags & 0x40 != 0 {
        let url = usize::from(*bytes.get(at).ok_or("esds ends early")?);
        at += 1 + url;
    }
    if flags & 0x20 != 0 {
        at += 2;
    }
    let (tag, _) = read_descriptor(&mut at)?;
    if tag != 0x04 {
        return Err("the sound track's esds has no decoder config".to_string());
    }
    let object_type = *bytes.get(at).ok_or("esds ends early")?;
    if object_type != AAC_OBJECT_TYPE {
        return Err(format!("the sound track is object type 0x{object_type:02X}, not AAC (0x40)"));
    }
    at += 13;
    let (tag, _) = read_descriptor(&mut at)?;
    if tag != 0x05 {
        return Err("the sound track's esds has no AAC config".to_string());
    }
    let config = be16(bytes, at)?;
    let object = (config >> 11) as u8;
    let rate_index = ((config >> 7) & 0x0F) as usize;
    let channels = (config >> 3) & 0x0F;
    if object != AAC_LC {
        return Err(format!("the sound track is AAC object {object}, not AAC-LC (2)"));
    }
    let rate = if rate_index == 15 {
        let high = u32::from(config & 0x7F);
        let rest = u32::from(be16(bytes, at + 2)?);
        (high << 17 | rest << 1) & 0x00FF_FFFF
    } else {
        *AAC_RATES.get(rate_index).ok_or_else(|| format!("AAC rate index {rate_index} is unknown"))?
    };
    if rate != MOVIE_AUDIO_RATE {
        return Err(format!("the sound track runs at {rate} Hz, not {MOVIE_AUDIO_RATE}"));
    }
    if channels != MOVIE_AUDIO_CHANNELS {
        return Err(format!("the sound track has {channels} channels, not {MOVIE_AUDIO_CHANNELS} (stereo)"));
    }
    Ok(())
}

fn sample_count(bytes: &[u8], stts: &std::ops::Range<usize>) -> Result<u64, String> {
    let entries = be32(bytes, stts.start + 4)? as usize;
    (0..entries).try_fold(0u64, |total, index| Ok(total + u64::from(be32(bytes, stts.start + 8 + index * 8)?)))
}

fn read_track(bytes: &[u8], trak: &Mp4Box, video: &mut Option<Video>, audio: &mut bool) -> Result<(), String> {
    let parts = boxes(bytes, trak.body.clone())?;
    let mdia = boxes(bytes, need_child(&parts, b"mdia", "trak")?.body.clone())?;
    let hdlr = need_child(&mdia, b"hdlr", "mdia")?;
    let handler: [u8; 4] = bytes.get(hdlr.body.start + 8..hdlr.body.start + 12).ok_or("hdlr ends early")?.try_into().map_err(|_| "hdlr")?;
    let (timescale, duration) = header_time(bytes, &need_child(&mdia, b"mdhd", "mdia")?.body)?;
    let minf = boxes(bytes, need_child(&mdia, b"minf", "mdia")?.body.clone())?;
    let stbl = boxes(bytes, need_child(&minf, b"stbl", "minf")?.body.clone())?;
    let stsd = need_child(&stbl, b"stsd", "stbl")?;
    let entries = boxes(bytes, stsd.body.start + 8..stsd.body.end)?;
    let entry = entries.first().ok_or("stsd holds no sample entry")?;
    let codec = String::from_utf8_lossy(&entry.kind).into_owned();
    match &handler {
        b"vide" => {
            if video.is_some() {
                return Err("more than one video track".to_string());
            }
            if &entry.kind != b"avc1" && &entry.kind != b"avc3" {
                return Err(format!("the video codec is {codec}; only H.264 (avc1) plays (re-encode with libx264)"));
            }
            let width = u32::from(be16(bytes, entry.body.start + 24)?);
            let height = u32::from(be16(bytes, entry.body.start + 26)?);
            let inner = boxes(bytes, entry.body.start + 78..entry.body.end)?;
            let avcc = need_child(&inner, b"avcC", "the avc1 entry")?;
            let profile = *bytes.get(avcc.body.start + 1).ok_or("avcC ends early")?;
            if !H264_PROFILES.iter().any(|(idc, _)| *idc == profile) {
                return Err(format!(
                    "H.264 profile {profile} is not Baseline / Main / High (8-bit 4:2:0); use -profile:v high -pix_fmt yuv420p"
                ));
            }
            if timescale == 0 || duration == 0 {
                return Err("the video track has no duration".to_string());
            }
            let stts = need_child(&stbl, b"stts", "stbl")?;
            *video = Some(Video {
                width,
                height,
                samples: sample_count(bytes, &stts.body)?,
                seconds: duration as f64 / f64::from(timescale),
            });
        }
        b"soun" => {
            if *audio {
                return Err("more than one sound track".to_string());
            }
            if &entry.kind != b"mp4a" {
                return Err(format!("the sound codec is {codec}; only AAC (mp4a) plays"));
            }
            let inner = boxes(bytes, entry.body.start + 28..entry.body.end)?;
            check_aac(bytes, &need_child(&inner, b"esds", "the mp4a entry")?.body)?;
            *audio = true;
        }
        _ => {}
    }
    Ok(())
}

fn probe_mp4(bytes: &[u8]) -> Result<MediaProbe, String> {
    let top = boxes(bytes, 0..bytes.len())?;
    if top.first().map(|b| &b.kind) != Some(b"ftyp") {
        return Err("not an MP4 (no ftyp box first)".to_string());
    }
    let moov_at = top.iter().position(|b| &b.kind == b"moov").ok_or("no moov box")?;
    let mdat_at = top.iter().position(|b| &b.kind == b"mdat").ok_or("no mdat box")?;
    if moov_at > mdat_at {
        return Err("moov comes after mdat: write it with -movflags +faststart".to_string());
    }
    let moov = boxes(bytes, top[moov_at].body.clone())?;
    let (timescale, duration) = header_time(bytes, &need_child(&moov, b"mvhd", "moov")?.body)?;
    if timescale == 0 {
        return Err("mvhd timescale is 0".to_string());
    }
    let mut video = None;
    let mut audio = false;
    for trak in moov.iter().filter(|b| &b.kind == b"trak") {
        read_track(bytes, trak, &mut video, &mut audio)?;
    }
    let video = video.ok_or("no video track")?;
    if video.width == 0 || video.height == 0 || video.width > MOVIE_MAX_WIDTH || video.height > MOVIE_MAX_HEIGHT {
        return Err(format!("{}x{} is outside 1..={MOVIE_MAX_WIDTH} x 1..={MOVIE_MAX_HEIGHT}", video.width, video.height));
    }
    let fps = video.samples as f64 / video.seconds;
    if fps > f64::from(MOVIE_MAX_FPS) + 0.5 {
        return Err(format!("{fps:.2} fps is above {MOVIE_MAX_FPS}"));
    }
    let frames = (u128::from(duration) * u128::from(GAME_FPS)).div_ceil(u128::from(timescale));
    let frames = u32::try_from(frames).ok().filter(|frames| (1..=MOVIE_MAX_FRAMES).contains(frames)).ok_or_else(|| {
        format!("the movie lasts {frames} battle frames; 1..={MOVIE_MAX_FRAMES} (ten minutes) play")
    })?;
    Ok(MediaProbe { width: video.width, height: video.height, frames, audio })
}

fn probe_png(bytes: &[u8]) -> Result<(u32, u32), String> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.get(..8) != Some(&SIGNATURE) || bytes.get(12..16) != Some(b"IHDR") {
        return Err("not a PNG".to_string());
    }
    Ok((be32(bytes, 16)?, be32(bytes, 20)?))
}

fn probe_jpeg(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.get(..2) != Some(&[0xFF, 0xD8]) {
        return Err("not a JPEG".to_string());
    }
    let mut at = 2;
    loop {
        if *bytes.get(at).ok_or("JPEG ends before its frame header")? != 0xFF {
            return Err(format!("JPEG marker expected at byte {at}"));
        }
        let marker = *bytes.get(at + 1).ok_or("JPEG ends before its frame header")?;
        if marker == 0xFF {
            at += 1;
            continue;
        }
        let length = usize::from(be16(bytes, at + 2)?);
        match marker {
            0xC0..=0xC2 => return Ok((u32::from(be16(bytes, at + 7)?), u32::from(be16(bytes, at + 5)?))),
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err("lossless / hierarchical / arithmetic JPEG: save it as a baseline JPEG or a PNG".to_string())
            }
            _ => at += 2 + length,
        }
    }
}

/// Reads a media file's facts; any file the game cannot play is an error with the reason.
pub fn probe_media_file(path: &Path, kind: MediaKind) -> Result<MediaProbe, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let at = path.display();
    match (kind, extension.as_str()) {
        (MediaKind::Movie, "mp4") => probe_mp4(&bytes).map_err(|e| format!("{at}: {e}")),
        (MediaKind::Image, "png" | "jpg" | "jpeg") => {
            let (width, height) = if extension == "png" { probe_png(&bytes) } else { probe_jpeg(&bytes) }
                .map_err(|e| format!("{at}: {e}"))?;
            if width == 0 || height == 0 || width > IMAGE_MAX_SIDE || height > IMAGE_MAX_SIDE {
                return Err(format!("{at}: {width}x{height} is outside 1..={IMAGE_MAX_SIDE} a side"));
            }
            Ok(MediaProbe { width, height, frames: 0, audio: false })
        }
        (MediaKind::Movie, _) => Err(format!("{at}: a movie is an .mp4 file")),
        (MediaKind::Image, _) => Err(format!("{at}: a picture is a .png or .jpg file")),
    }
}

/// The files of one item with their language (none for one file for every language).
fn item_files(item: &MediaItem) -> Vec<(Option<Language>, &str)> {
    match &item.file {
        MediaFile::All(file) => vec![(None, file.as_str())],
        MediaFile::PerLanguage(map) => map.iter().map(|(language, file)| (Some(*language), file.as_str())).collect(),
    }
}

/// The facts the item should record: the files agree on size and sound; a movie lasts as long as its longest file.
fn item_facts(item: &MediaItem, media_dir: &Path, reports: &mut Vec<MediaFileReport>) -> Result<MediaProbe, String> {
    let mut facts: Option<MediaProbe> = None;
    for (language, file) in item_files(item) {
        let path: PathBuf = media_dir.join(file);
        let probe = probe_media_file(&path, item.kind).map_err(|e| format!("media {}: {e}", item.key))?;
        reports.push(MediaFileReport {
            key: item.key.clone(),
            language: language.map(|l| l.code().to_string()),
            file: file.to_string(),
            bytes: fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?.len(),
            width: probe.width,
            height: probe.height,
            frames: probe.frames,
            audio: probe.audio,
        });
        facts = Some(match facts {
            None => probe,
            Some(seen) if (seen.width, seen.height, seen.audio) != (probe.width, probe.height, probe.audio) => {
                return Err(format!(
                    "media {}: the language files differ in size or sound ({}x{} {} vs {}x{} {})",
                    item.key, seen.width, seen.height, seen.audio, probe.width, probe.height, probe.audio
                ))
            }
            Some(seen) => MediaProbe { frames: seen.frames.max(probe.frames), ..seen },
        });
    }
    facts.ok_or_else(|| format!("media {}: names no file", item.key))
}

/// Checks every media file of a parsed pack against its item's recorded facts (`validate --media-dir`).
pub(crate) fn check_media_files(pack: &StoryPack, media_dir: &Path) -> Result<Vec<MediaFileReport>, String> {
    let mut reports = Vec::new();
    let mut problems = Vec::new();
    for bank in &pack.media {
        for item in &bank.items {
            match item_facts(item, media_dir, &mut reports) {
                Ok(probe) => {
                    let recorded = MediaProbe { width: item.width, height: item.height, frames: item.frames, audio: item.audio };
                    if probe != recorded {
                        problems.push(format!(
                            "media {}: the files are {}x{}, {} frames, audio {}; media.json records {}x{}, {} frames, audio {} (run story media --write)",
                            item.key, probe.width, probe.height, probe.frames, probe.audio, item.width, item.height,
                            item.frames, item.audio
                        ));
                    }
                }
                Err(problem) => problems.push(problem),
            }
        }
    }
    if problems.is_empty() {
        Ok(reports)
    } else {
        Err(format!("story media refused, {} problem(s):\n  {}", problems.len(), problems.join("\n  ")))
    }
}

/// `fhm2d_tool story media`: probes every file of the source's media member; with `write`, records the files'
/// facts in `media/media.json`.
pub fn refresh_media(source: &Path, media_dir: &Path, write: bool) -> Result<MediaReport, String> {
    let mut pack = read_source(source)?;
    let bank = pack.media.first_mut().ok_or("the source has no media member (media/media.json)")?;
    let mut files = Vec::new();
    let mut problems = Vec::new();
    for item in &mut bank.items {
        match item_facts(item, media_dir, &mut files) {
            Ok(probe) => {
                item.width = probe.width;
                item.height = probe.height;
                item.frames = probe.frames;
                item.audio = probe.audio;
            }
            Err(problem) => problems.push(problem),
        }
    }
    if !problems.is_empty() {
        return Err(format!("story media refused, {} problem(s):\n  {}", problems.len(), problems.join("\n  ")));
    }
    if write {
        write_media_bank(source, bank)?;
    }
    Ok(MediaReport { media_dir: media_dir.display().to_string(), files, written: write })
}

/// `fhm2d_tool story media` without `--write`.
pub fn probe_media(source: &Path, media_dir: &Path) -> Result<MediaReport, String> {
    refresh_media(source, media_dir, false)
}
