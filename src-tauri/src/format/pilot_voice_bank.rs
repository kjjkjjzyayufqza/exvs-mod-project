//! In-place clock editor for a pilot-voice `.nus3bank` TONE cue.
//!
//! The waveform bytes stay in the sibling `.nus3audio`. This module never
//! reserializes the bank: it patches the sixteen little-endian bytes that
//! belong to one cue's own `48000, channels = 1` clock (`n_samples` and the
//! loop triple). A track in another rate or channel count still updates
//! `n_samples`: its duration is converted to 48000 Hz samples and the report
//! says so.

use crate::format::raw_path_id::backup_orig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// `48000, channels = 1`: the start of a cue's clock. `n_samples` follows it.
pub(crate) const CLOCK_MARKER: &[u8] = &[0x80, 0xBB, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
const SAMPLE_RATE: i32 = 48_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PilotVoiceCue {
    pub name: String,
    pub n_samples: i32,
    pub loop_start: i32,
    pub loop_end: i32,
    pub loop_flag: i32,
    pub has_clock: bool,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PilotVoiceBankDocument {
    pub cues: Vec<PilotVoiceCue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleEdit {
    pub name: String,
    pub n_samples: i32,
    /// `None` leaves the on-disk loop field untouched.
    #[serde(default)]
    pub loop_start: Option<i32>,
    #[serde(default)]
    pub loop_end: Option<i32>,
    #[serde(default)]
    pub loop_flag: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncUpdate {
    pub name: String,
    pub old_n_samples: i32,
    pub new_n_samples: i32,
    /// Set when the track is not the bank clock's 48000 Hz mono, so the
    /// length was converted to 48000 Hz samples.
    pub note: Option<String>,
}

/// Playable length of one `.nus3audio` track payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackLength {
    pub codec: &'static str,
    pub frames: u64,
    pub sample_rate: u32,
    pub channels: u32,
}

impl TrackLength {
    /// Length in the bank clock's 48000 Hz samples, rounded down so the game
    /// never reads past the end of the waveform.
    pub fn clock_samples(&self) -> Result<i32, String> {
        if self.sample_rate == 0 {
            return Err(format!("{} sample rate is 0", self.codec));
        }
        let samples = self.frames * SAMPLE_RATE as u64 / u64::from(self.sample_rate);
        if samples == 0 {
            return Err(format!("{} track has no samples", self.codec));
        }
        i32::try_from(samples).map_err(|_| format!("length {samples} does not fit in i32"))
    }

    fn conversion_note(&self) -> Option<String> {
        if self.sample_rate == SAMPLE_RATE as u32 && self.channels == 1 {
            return None;
        }
        Some(format!(
            "{} {} Hz {} ch, {:.3} s as 48000 Hz samples",
            self.codec,
            self.sample_rate,
            self.channels,
            self.frames as f64 / f64::from(self.sample_rate)
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSkip {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub updated: Vec<SyncUpdate>,
    pub unchanged: Vec<String>,
    pub bank_only: Vec<String>,
    pub audio_only: Vec<String>,
    pub skipped: Vec<SyncSkip>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutcome {
    pub document: PilotVoiceBankDocument,
    pub report: SyncReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NusSection {
    pub magic: String,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CueSite {
    name: String,
    /// Absolute file offset of the `n_samples` i32. `None` when this cue's
    /// TONE span has no `48000 / 1` clock.
    samples_at: Option<usize>,
    n_samples: i32,
    loop_start: i32,
    loop_end: i32,
    loop_flag: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrack {
    pub name: String,
    pub payload: Vec<u8>,
}

pub fn section_directory(bytes: &[u8]) -> Result<Vec<NusSection>, String> {
    Ok(walk_bank_sections(bytes)?
        .into_iter()
        .map(|(magic, size, _, _)| NusSection {
            magic: String::from_utf8_lossy(&magic).into_owned(),
            size,
        })
        .collect())
}

pub fn parse_bank(bytes: &[u8]) -> Result<PilotVoiceBankDocument, String> {
    let sites = cue_sites(bytes)?;
    Ok(PilotVoiceBankDocument {
        cues: sites.into_iter().map(site_to_cue).collect(),
    })
}

pub fn set_n_samples(bytes: &mut [u8], name: &str, n_samples: i32) -> Result<(), String> {
    if n_samples <= 0 {
        return Err(format!(
            "n_samples {n_samples} is outside 1..={}",
            i32::MAX
        ));
    }
    let sites = cue_sites(bytes)?;
    let matches: Vec<&CueSite> = sites.iter().filter(|site| site.name == name).collect();
    let site = match matches.as_slice() {
        [site] => *site,
        [] => return Err(format!("cue not found: {name}")),
        _ => return Err(format!("duplicate cue name: {name}")),
    };
    let Some(at) = site.samples_at else {
        return Err(format!("no_clock: {name}"));
    };
    if at + 4 > bytes.len() {
        return Err(format!("no_clock: {name}"));
    }
    write_i32(bytes, at, n_samples)
}

/// Patches `n_samples` and the three loop i32s that follow it in this cue's clock.
pub fn set_clock(bytes: &mut [u8], edit: &SampleEdit) -> Result<(), String> {
    set_n_samples(bytes, &edit.name, edit.n_samples)?;
    let sites = cue_sites(bytes)?;
    let matches: Vec<&CueSite> = sites.iter().filter(|site| site.name == edit.name).collect();
    let site = match matches.as_slice() {
        [site] => *site,
        [] => return Err(format!("cue not found: {}", edit.name)),
        _ => return Err(format!("duplicate cue name: {}", edit.name)),
    };
    let Some(at) = site.samples_at else {
        return Err(format!("no_clock: {}", edit.name));
    };
    if let Some(value) = edit.loop_start {
        write_i32(bytes, at + 4, value)?;
    }
    if let Some(value) = edit.loop_end {
        write_i32(bytes, at + 8, value)?;
    }
    if let Some(value) = edit.loop_flag {
        write_i32(bytes, at + 12, value)?;
    }
    Ok(())
}

fn write_i32(bytes: &mut [u8], at: usize, value: i32) -> Result<(), String> {
    let end = at
        .checked_add(4)
        .ok_or_else(|| "clock field is outside the bank".to_string())?;
    if end > bytes.len() {
        return Err("clock field is outside the bank".to_string());
    }
    bytes[at..end].copy_from_slice(&value.to_le_bytes());
    Ok(())
}

/// Length of a WAV (PCM, float or PS4 ATRAC9) or BNSF track payload. The
/// engine decodes ATRAC9 only through `libatrac9.dll` next to the exe.
pub fn track_length(payload: &[u8]) -> Result<TrackLength, String> {
    if payload.starts_with(b"BNSF") {
        return bnsf_length(payload);
    }
    if payload.len() >= 12 && &payload[0..4] == b"RIFF" && &payload[8..12] == b"WAVE" {
        return wav_length(payload);
    }
    Err("payload is neither WAV nor BNSF".to_string())
}

/// WAVE tags whose frame count is `data size / blockAlign`: PCM, IEEE float.
const WAV_FRAME_TAGS: [u16; 2] = [0x0001, 0x0003];
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
/// `WAVE_FORMAT_EXTENSIBLE` sub-formats the engine's codec sniffer accepts
/// (`'WAV '` and `'AT9 '`), as GUID bytes.
const SUBFORMAT_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
const SUBFORMAT_FLOAT: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
/// ATRAC9, the PS4 codec. Its length is the `fact` chunk's sample count.
const SUBFORMAT_AT9: [u8; 16] = [
    0xD2, 0x42, 0xE1, 0x47, 0xBA, 0x36, 0x8D, 0x4D, 0x88, 0xFC, 0x61, 0x65, 0x4F, 0x8C, 0x83, 0x6C,
];

struct WavFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    block_align: u16,
    sub_format: Option<[u8; 16]>,
}

fn wav_length(payload: &[u8]) -> Result<TrackLength, String> {
    let mut fmt: Option<WavFormat> = None;
    let mut data_size: Option<u32> = None;
    let mut fact_samples: Option<u32> = None;
    let mut pos = 12usize;
    while pos + 8 <= payload.len() {
        let id = &payload[pos..pos + 4];
        let size = u32::from_le_bytes(payload[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if body + size > payload.len() {
            return Err(format!(
                "WAV chunk {} exceeds the track",
                String::from_utf8_lossy(id)
            ));
        }
        let u16_at = |at: usize| u16::from_le_bytes([payload[at], payload[at + 1]]);
        let u32_at = |at: usize| u32::from_le_bytes(payload[at..at + 4].try_into().unwrap());
        if id == b"fmt " && size >= 16 {
            let tag = u16_at(body);
            let sub_format = if tag == WAVE_FORMAT_EXTENSIBLE {
                if size < 40 {
                    return Err("WAV extensible fmt chunk is shorter than 40 bytes".to_string());
                }
                Some(payload[body + 24..body + 40].try_into().unwrap())
            } else {
                None
            };
            fmt = Some(WavFormat {
                tag,
                channels: u16_at(body + 2),
                rate: u32_at(body + 4),
                block_align: u16_at(body + 12),
                sub_format,
            });
        } else if id == b"data" {
            data_size = Some(size as u32);
        } else if id == b"fact" && size >= 4 {
            fact_samples = Some(u32_at(body));
        }
        pos = body + size + (size & 1);
    }
    let fmt = fmt.ok_or_else(|| "WAV has no fmt chunk".to_string())?;
    let length = |codec: &'static str, frames: u32| TrackLength {
        codec,
        frames: u64::from(frames),
        sample_rate: fmt.rate,
        channels: u32::from(fmt.channels),
    };
    let is_frame_format = match fmt.sub_format {
        Some(guid) if guid == SUBFORMAT_AT9 => {
            let samples =
                fact_samples.ok_or_else(|| "ATRAC9 WAV has no fact chunk".to_string())?;
            return Ok(length("AT9", samples));
        }
        Some(guid) => guid == SUBFORMAT_PCM || guid == SUBFORMAT_FLOAT,
        None => WAV_FRAME_TAGS.contains(&fmt.tag),
    };
    if !is_frame_format {
        return Err(format!(
            "WAV format tag 0x{:04X} is not PCM, float or ATRAC9; its length cannot be read",
            fmt.tag
        ));
    }
    let data_size = data_size.ok_or_else(|| "WAV has no data chunk".to_string())?;
    if fmt.block_align == 0 {
        return Err("WAV blockAlign is 0".to_string());
    }
    Ok(length("WAV", data_size / u32::from(fmt.block_align)))
}

/// BNSF: `BNSF`, u32 BE size, codec tag, then big-endian chunks; `sfmt` holds
/// channels, sample rate and total samples. Vanilla pilot voice: IS14, mono,
/// 48000 Hz, total samples equal to the bank's `n_samples`.
fn bnsf_length(payload: &[u8]) -> Result<TrackLength, String> {
    let mut pos = 12usize;
    while pos + 8 <= payload.len() {
        let id = &payload[pos..pos + 4];
        let size = u32::from_be_bytes(payload[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if id == b"sfmt" {
            if size < 12 || body + 12 > payload.len() {
                return Err("BNSF sfmt chunk is truncated".to_string());
            }
            let read = |at: usize| u32::from_be_bytes(payload[at..at + 4].try_into().unwrap());
            return Ok(TrackLength {
                codec: "BNSF",
                channels: read(body),
                sample_rate: read(body + 4),
                frames: u64::from(read(body + 8)),
            });
        }
        pos = body + size;
    }
    Err("BNSF has no sfmt chunk".to_string())
}

/// OB `.nus3audio` (`AUDIINDX`) track reader.
///
/// Layout, matching a game file and an Audio Editor save that keeps it:
/// `NUS3`, u32 size, `AUDIINDX`, u32 version, u32 track count, then sections
/// `TNID`, `NMOF`, `ADOF`, `TNNM`, `JUNK`, `PACK`. `NMOF` entries are absolute
/// file offsets of NUL-terminated track names. `ADOF` entries are
/// `(absolute file offset, byte size)` pairs, in the same order as the names.
/// The bytes those pairs point at live in `PACK`.
pub fn read_audio_tracks(bytes: &[u8]) -> Result<Vec<AudioTrack>, String> {
    Ok(read_audio_track_spans(bytes, false)?
        .into_iter()
        .map(|track| AudioTrack {
            name: String::from_utf8_lossy(track.name).trim().to_string(),
            payload: track.payload.to_vec(),
        })
        .collect())
}

pub(crate) const MAX_NATIVE_AUDIO_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_NATIVE_AUDIO_TRACKS: usize = 65_536;
pub(crate) const MAX_NATIVE_AUDIO_NAMES: usize = 1024 * 1024;

/// Borrowed native fields for strict serialization. Names are not trimmed and
/// TNID values are not regenerated. Duplicate IDs remain representable.
pub struct NativeAudioTrack<'a> {
    pub id: u32,
    pub name: &'a str,
    pub payload: &'a [u8],
}

/// Validate the ordinary AUDIINDX layout before invoking an allocating external
/// codec. Full file size, table cardinalities, names, payload spans and expanded
/// alias bytes are bounded. This does not assert a gameplay meaning for an ID.
pub fn read_native_audio_tracks(bytes: &[u8]) -> Result<Vec<NativeAudioTrack<'_>>, String> {
    read_audio_track_spans(bytes, true)?
        .into_iter()
        .map(|track| {
            Ok(NativeAudioTrack {
                id: track.id.ok_or("Strict audio track lacks TNID")?,
                name: std::str::from_utf8(track.name)
                    .map_err(|_| "Native audio name is not UTF-8")?,
                payload: track.payload,
            })
        })
        .collect()
}

struct AudioTrackSpan<'a> {
    id: Option<u32>,
    name: &'a [u8],
    payload: &'a [u8],
}

// One shared native track/section walk. The existing presentation reader keeps
// its permissive name handling; native JSON opts into the stronger checks.
fn read_audio_track_spans(bytes: &[u8], strict: bool) -> Result<Vec<AudioTrackSpan<'_>>, String> {
    if bytes.len() < 24 || &bytes[0..4] != b"NUS3" || &bytes[8..16] != b"AUDIINDX" {
        return Err("not an AUDIINDX nus3audio".to_string());
    }
    let count = u32::from_le_bytes(bytes[0x14..0x18].try_into().unwrap()) as usize;
    if strict {
        let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let index_size = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        if bytes.len() > MAX_NATIVE_AUDIO_BYTES || count > MAX_NATIVE_AUDIO_TRACKS {
            return Err("Native audio byte/track bound exceeded".into());
        }
        if declared.checked_add(8) != Some(bytes.len()) || index_size != 4 {
            return Err("Native audio declared size or INDX width differs".into());
        }
    }
    let mut sections = Vec::new();
    let mut pos = 0x18usize;
    while pos.checked_add(8).is_some_and(|end| end <= bytes.len()) {
        if strict && sections.len() >= 16 {
            return Err("Native audio section bound exceeded".into());
        }
        let magic = bytes[pos..pos + 4].to_vec();
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        let end = body.checked_add(size).ok_or("nus3audio section size overflow")?;
        if end > bytes.len() {
            return Err("nus3audio section exceeds the file".to_string());
        }
        sections.push((magic, body, size));
        pos = end;
        if !strict && magic_is(&sections.last().unwrap().0, b"PACK") {
            break;
        }
    }
    if strict {
        if pos != bytes.len() {
            return Err("Native audio has incomplete trailing section bytes".into());
        }
        for required in [b"TNID", b"NMOF", b"ADOF", b"TNNM", b"PACK"] {
            if sections.iter().filter(|(tag, _, _)| magic_is(tag, required)).count() != 1 {
                return Err(format!("Native audio requires one {} section", String::from_utf8_lossy(required)));
            }
        }
        if sections.iter().any(|(tag, _, _)| ![b"TNID", b"NMOF", b"ADOF", b"TNNM", b"JUNK", b"PACK"].iter().any(|known| magic_is(tag, known))) {
            return Err("Unsupported native audio section".into());
        }
    }
    let nmof = audio_section(bytes, &sections, b"NMOF")?;
    let adof = audio_section(bytes, &sections, b"ADOF")?;
    let name_bytes = count.checked_mul(4).ok_or("Audio name table size overflow")?;
    let offset_bytes = count.checked_mul(8).ok_or("Audio offset table size overflow")?;
    if nmof.len() != name_bytes {
        return Err(format!(
            "NMOF size {} does not match track count {count}",
            nmof.len()
        ));
    }
    if adof.len() != offset_bytes {
        return Err(format!(
            "ADOF size {} does not match track count {count}",
            adof.len()
        ));
    }
    let tnid = if strict {
        let table = audio_section(bytes, &sections, b"TNID")?;
        if table.len() != name_bytes { return Err("TNID track cardinality differs".into()); }
        Some(table)
    } else { None };
    let name_span = sections.iter().find(|(tag, _, _)| magic_is(tag, b"TNNM"));
    let pack_span = sections.iter().find(|(tag, _, _)| magic_is(tag, b"PACK"));
    let mut expanded_payload_bytes = 0usize;
    let mut expanded_name_bytes = 0usize;
    let mut tracks = Vec::with_capacity(count);
    for index in 0..count {
        let name_at = u32::from_le_bytes(nmof[index * 4..index * 4 + 4].try_into().unwrap()) as usize;
        if name_at >= bytes.len() {
            return Err(format!("track {index} name offset is outside the file"));
        }
        let name_limit = if strict {
            let (_, body, size) = name_span.ok_or("Native audio lacks TNNM")?;
            let end = body + size;
            if name_at < *body || name_at >= end { return Err("Native audio name is outside TNNM".into()); }
            end
        } else { bytes.len() };
        let terminator = bytes[name_at..name_limit]
            .iter()
            .position(|byte| *byte == 0)
            .map(|rel| name_at + rel);
        if strict && terminator.is_none() { return Err("Native audio name is not terminated inside TNNM".into()); }
        let name_end = terminator.unwrap_or(name_limit);
        let name = &bytes[name_at..name_end];
        let audio_at =
            u32::from_le_bytes(adof[index * 8..index * 8 + 4].try_into().unwrap()) as usize;
        let audio_size =
            u32::from_le_bytes(adof[index * 8 + 4..index * 8 + 8].try_into().unwrap()) as usize;
        let audio_end = audio_at.checked_add(audio_size).ok_or("Audio payload size overflow")?;
        if audio_end > bytes.len() {
            return Err(format!("track {index} audio span is outside the file"));
        }
        if strict {
            let (_, body, size) = pack_span.ok_or("Native audio lacks PACK")?;
            if audio_at < *body || audio_end > body + size { return Err("Native audio payload is outside PACK".into()); }
            expanded_payload_bytes = expanded_payload_bytes.checked_add(audio_size).ok_or("Expanded audio size overflow")?;
            expanded_name_bytes = expanded_name_bytes.checked_add(name.len() + 1).ok_or("Expanded audio names overflow")?;
            if expanded_payload_bytes > MAX_NATIVE_AUDIO_BYTES || expanded_name_bytes > MAX_NATIVE_AUDIO_NAMES || name.len() > 4096 {
                return Err("Expanded native audio payload/name bound exceeded".into());
            }
        }
        tracks.push(AudioTrackSpan {
            id: tnid.map(|ids| u32::from_le_bytes(ids[index*4..index*4+4].try_into().unwrap())),
            name, payload: &bytes[audio_at..audio_end],
        });
    }
    Ok(tracks)
}

pub fn sync_bank(bank: &[u8], audio: &[u8]) -> Result<(Vec<u8>, SyncReport), String> {
    let sites = cue_sites(bank)?;
    let tracks = read_audio_tracks(audio)?;
    let mut used = vec![false; tracks.len()];
    let mut out = bank.to_vec();
    let mut report = SyncReport {
        updated: Vec::new(),
        unchanged: Vec::new(),
        bank_only: Vec::new(),
        audio_only: Vec::new(),
        skipped: Vec::new(),
    };
    for site in &sites {
        let track_index = tracks.iter().enumerate().position(|(index, track)| {
            !used[index] && names_match(&site.name, &track.name)
        });
        let Some(track_index) = track_index else {
            report.bank_only.push(site.name.clone());
            continue;
        };
        used[track_index] = true;
        if site.samples_at.is_none() {
            report.skipped.push(SyncSkip {
                name: site.name.clone(),
                reason: format!("no_clock: {}", site.name),
            });
            continue;
        }
        let measured = track_length(&tracks[track_index].payload)
            .and_then(|length| Ok((length.clock_samples()?, length.conversion_note())));
        let (samples, note) = match measured {
            Ok(measured) => measured,
            Err(reason) => {
                report.skipped.push(SyncSkip {
                    name: site.name.clone(),
                    reason,
                });
                continue;
            }
        };
        if samples == site.n_samples {
            report.unchanged.push(site.name.clone());
            continue;
        }
        set_n_samples(&mut out, &site.name, samples)?;
        report.updated.push(SyncUpdate {
            name: site.name.clone(),
            old_n_samples: site.n_samples,
            new_n_samples: samples,
            note,
        });
    }
    for (index, track) in tracks.iter().enumerate() {
        if !used[index] {
            report.audio_only.push(track.name.clone());
        }
    }
    let after = cue_sites(&out)?;
    if after.len() != sites.len()
        || after
            .iter()
            .zip(&sites)
            .any(|(next, prev)| next.name != prev.name)
    {
        return Err("sync changed the cue list".to_string());
    }
    Ok((out, report))
}

pub fn parse_bank_file(path: &Path) -> Result<PilotVoiceBankDocument, String> {
    let bytes = fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    parse_bank(&bytes)
}

pub fn apply_bank_file(path: &Path, edits: &[SampleEdit]) -> Result<PilotVoiceBankDocument, String> {
    let original =
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    let mut bytes = original.clone();
    for edit in edits {
        set_clock(&mut bytes, edit)?;
    }
    if bytes != original {
        backup_orig(path)?;
        fs::write(path, &bytes)
            .map_err(|err| format!("Failed to write {}: {err}", path.display()))?;
    }
    parse_bank(&bytes)
}

pub fn sync_bank_files(bank_path: &Path, audio_path: &Path) -> Result<SyncOutcome, String> {
    let bank = fs::read(bank_path)
        .map_err(|err| format!("Failed to read {}: {err}", bank_path.display()))?;
    let audio = fs::read(audio_path)
        .map_err(|err| format!("Failed to read {}: {err}", audio_path.display()))?;
    let before = fs::read(bank_path)
        .map_err(|err| format!("Failed to read {}: {err}", bank_path.display()))?;
    let (bytes, report) = sync_bank(&bank, &audio)?;
    let after = fs::read(bank_path)
        .map_err(|err| format!("Failed to read {}: {err}", bank_path.display()))?;
    if before != after {
        return Err("sync wrote the bank file".to_string());
    }
    Ok(SyncOutcome {
        document: parse_bank(&bytes)?,
        report,
    })
}

fn site_to_cue(site: CueSite) -> PilotVoiceCue {
    PilotVoiceCue {
        seconds: if site.samples_at.is_some() {
            f64::from(site.n_samples) / f64::from(SAMPLE_RATE)
        } else {
            0.0
        },
        name: site.name,
        n_samples: site.n_samples,
        loop_start: site.loop_start,
        loop_end: site.loop_end,
        loop_flag: site.loop_flag,
        has_clock: site.samples_at.is_some(),
    }
}

fn names_match(bank_name: &str, audio_name: &str) -> bool {
    bank_name.trim().eq_ignore_ascii_case(audio_name.trim())
}

fn cue_sites(bytes: &[u8]) -> Result<Vec<CueSite>, String> {
    let sections = walk_bank_sections(bytes)?;
    let (payload_at, tone) = sections
        .iter()
        .find(|(magic, _, _, _)| magic_is(magic, b"TONE"))
        .map(|(_, _, at, tone)| (*at, tone.as_slice()))
        .ok_or_else(|| "nus3bank has no TONE section".to_string())?;
    let names = cue_names(tone);
    let mut sites = Vec::with_capacity(names.len());
    for (index, (name_at, name)) in names.iter().enumerate() {
        let span_end = names
            .get(index + 1)
            .map(|(next, _)| *next)
            .unwrap_or(tone.len());
        let search_from = *name_at + name.len();
        let clock_rel = find_subslice(&tone[search_from..span_end], CLOCK_MARKER)
            .map(|rel| search_from + rel);
        let (samples_at, n_samples, loop_start, loop_end, loop_flag) = match clock_rel {
            Some(rel) if rel + 24 <= span_end => {
                let base = rel + CLOCK_MARKER.len();
                (
                    Some(payload_at + base),
                    read_i32(&tone[base..base + 4]),
                    read_i32(&tone[base + 4..base + 8]),
                    read_i32(&tone[base + 8..base + 12]),
                    read_i32(&tone[base + 12..base + 16]),
                )
            }
            _ => (None, 0, 0, 0, 0),
        };
        sites.push(CueSite {
            name: name.clone(),
            samples_at,
            n_samples,
            loop_start,
            loop_end,
            loop_flag,
        });
    }
    Ok(sites)
}

fn cue_names(tone: &[u8]) -> Vec<(usize, String)> {
    let mut names = Vec::new();
    let mut index = 0usize;
    while index < tone.len() {
        if tone[index].is_ascii_alphabetic() {
            let mut end = index + 1;
            while end < tone.len()
                && (tone[end].is_ascii_alphanumeric() || tone[end] == b'_')
            {
                end += 1;
            }
            if end < tone.len() && tone[end] == 0 && end - index >= 4 {
                let name = String::from_utf8_lossy(&tone[index..end]).into_owned();
                names.push((index, name));
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    names
}

/// `(magic, size, payload offset, payload)` for every BANKTOC section, in TOC order.
pub(crate) fn walk_bank_sections(bytes: &[u8]) -> Result<Vec<(Vec<u8>, u32, usize, Vec<u8>)>, String> {
    Ok(read_bank_layout(bytes, false)?.sections.into_iter().map(|section| {
        (section.magic.to_vec(), section.payload.len() as u32, section.payload_offset, section.payload.to_vec())
    }).collect())
}

pub(crate) const MAX_NATIVE_BANK_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_NATIVE_TONE_SLOTS: usize = 65_536;

pub(crate) struct NativeBankSection<'a> {
    pub magic: [u8; 4],
    pub payload_offset: usize,
    pub payload: &'a [u8],
}

pub(crate) struct NativeBankLayout<'a> {
    pub sections: Vec<NativeBankSection<'a>>,
    pub trailing: &'a [u8],
}

pub(crate) fn read_native_bank_layout(bytes: &[u8]) -> Result<NativeBankLayout<'_>, String> {
    read_bank_layout(bytes, true)
}

fn bank_u32(bytes: &[u8], at: usize, what: &str) -> Result<u32, String> {
    let end = at.checked_add(4).ok_or_else(|| format!("{what} offset overflows"))?;
    let word = bytes.get(at..end).ok_or_else(|| format!("{what} is outside the payload"))?;
    Ok(u32::from_le_bytes(word.try_into().unwrap()))
}

fn read_bank_layout(bytes: &[u8], strict: bool) -> Result<NativeBankLayout<'_>, String> {
    if bytes.len() < 0x18 || &bytes[0..4] != b"NUS3" || &bytes[8..12] != b"BANK" {
        return Err("not a NUS3 BANK".to_string());
    }
    let toc_size = u32::from_le_bytes(bytes[0x10..0x14].try_into().unwrap()) as usize;
    let count = u32::from_le_bytes(bytes[0x14..0x18].try_into().unwrap()) as usize;
    if strict && (bytes.len() > MAX_NATIVE_BANK_BYTES || count > 256) {
        return Err("Native BANK byte/section bound exceeded".into());
    }
    if strict && (&bytes[12..16] != b"TOC " || (bank_u32(bytes, 4, "BANK size")? as usize).checked_add(8) != Some(bytes.len())) {
        return Err("Native BANK TOC tag or declared size differs".into());
    }
    let toc_bytes = toc_size.checked_sub(4).ok_or_else(|| "BANK TOC is too small".to_string())?;
    if Some(toc_bytes) != count.checked_mul(8) {
        return Err(format!(
            "BANK TOC size {toc_size} does not match {count} sections"
        ));
    }
    let sections_at = 0x14usize.checked_add(toc_size).ok_or("BANK TOC size overflow")?;
    if 0x18usize.checked_add(toc_bytes).is_none_or(|end| end > bytes.len()) || sections_at > bytes.len() {
        return Err("BANK TOC exceeds the file".to_string());
    }
    let mut described = Vec::with_capacity(count);
    for index in 0..count {
        let at = 0x18 + index * 8;
        let magic = bytes[at..at + 4].to_vec();
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap());
        described.push((magic, size));
    }
    let mut cursor = sections_at;
    let mut sections = Vec::with_capacity(count);
    for (magic, size) in described {
        let end = cursor.checked_add(8).and_then(|value| value.checked_add(size as usize)).ok_or("BANK section size overflow")?;
        if end > bytes.len() {
            return Err(format!(
                "section {} exceeds the file",
                String::from_utf8_lossy(&magic)
            ));
        }
        let on_disk_magic = bytes[cursor..cursor + 4].to_vec();
        if on_disk_magic != magic {
            return Err(format!(
                "section magic {} does not match the TOC entry {}",
                String::from_utf8_lossy(&on_disk_magic),
                String::from_utf8_lossy(&magic)
            ));
        }
        if strict && bank_u32(bytes, cursor + 4, "BANK physical section size")? != size {
            return Err("Native BANK physical section size differs from TOC".into());
        }
        let payload_at = cursor + 8;
        sections.push(NativeBankSection {
            magic: magic.as_slice().try_into().unwrap(), payload_offset: payload_at,
            payload: &bytes[payload_at..end],
        });
        cursor = end;
    }
    Ok(NativeBankLayout { sections, trailing: &bytes[cursor..] })
}

/// The full TONE slot table, retaining removed slots and repeated spans.
pub(crate) fn native_tone_spans(tone: &[u8]) -> Result<Vec<(usize, usize)>, String> {
    let count = bank_u32(tone, 0, "TONE count")? as usize;
    if tone.len() > MAX_NATIVE_BANK_BYTES || count > MAX_NATIVE_TONE_SLOTS {
        return Err("TONE size/slot bound exceeded".into());
    }
    let table_end = count.checked_mul(8).and_then(|size| size.checked_add(4)).ok_or("TONE table overflow")?;
    if table_end > tone.len() { return Err("TONE table is outside the section".into()); }
    let mut spans = Vec::with_capacity(count);
    for index in 0..count {
        let offset = bank_u32(tone, 4 + index * 8, "TONE offset")? as usize;
        let size = bank_u32(tone, 8 + index * 8, "TONE size")? as usize;
        let end = offset.checked_add(size).ok_or("TONE record span overflows")?;
        if offset < table_end || end > tone.len() { return Err(format!("TONE record {index} is outside its data region")); }
        spans.push((offset, size));
    }
    Ok(spans)
}

pub(crate) struct NativeToneRecord<'a> {
    pub template_index: u32,
    pub presence_masks: Vec<u32>,
    pub name: Option<&'a str>,
    pub name_field_offset: usize,
    pub name_padding: &'a [u8],
    pub tail: &'a [u8],
}

/// Shared with pilot-bank generation: DTON index, signed continuation masks,
/// length-prefixed aligned name, and complete remaining fields. A0xFF name is
/// a removed slot; its remaining bytes stay available to lossless authoring.
pub(crate) fn read_native_tone_record(record: &[u8]) -> Result<NativeToneRecord<'_>, String> {
    let template_index = bank_u32(record, 0, "TONE DTON index")?;
    let mut at = 4usize;
    let mut presence_masks = Vec::new();
    loop {
        if presence_masks.len() >= 64 { return Err("TONE presence-mask bound exceeded".into()); }
        let word = bank_u32(record, at, "presence mask")?;
        presence_masks.push(word); at += 4;
        if word as i32 >= 0 { break; }
    }
    let length = *record.get(at).ok_or("record ends before its name")?;
    if length == 0xFF {
        return Ok(NativeToneRecord { template_index, presence_masks, name: None,
            name_field_offset: at, name_padding: &[], tail: &record[at + 1..] });
    }
    let length = usize::from(length);
    let field = (length + 4) & !3;
    if length < 2 || at + field > record.len() || record[at + length] != 0 {
        return Err("name field is malformed".into());
    }
    let name = std::str::from_utf8(&record[at + 1..at + length]).map_err(|_| "name is not UTF-8")?;
    Ok(NativeToneRecord { template_index, presence_masks, name: Some(name), name_field_offset: at,
        name_padding: &record[at + length + 1..at + field], tail: &record[at + field..] })
}

pub(crate) fn native_tone_clock_offset(tail: &[u8], name: &str) -> Result<Option<usize>, String> {
    let hits: Vec<usize> = tail.windows(CLOCK_MARKER.len()).enumerate()
        .filter(|(_, window)| *window == CLOCK_MARKER).map(|(at, _)| at + CLOCK_MARKER.len()).take(2).collect();
    match hits.as_slice() {
        [] => Ok(None),
        [at] if at + 16 <= tail.len() => Ok(Some(*at)),
        [_] => Err(format!("TONE {name}: the clock runs past the record")),
        _ => Err(format!("TONE {name}: more than one 48000 Hz clock")),
    }
}

pub(crate) struct NativeBankIdentity<'a> {
    pub reserved: u32,
    pub name: &'a str,
    pub name_padding: &'a [u8],
    pub id: u32,
}

pub(crate) fn read_native_bank_identity(binf: &[u8]) -> Result<NativeBankIdentity<'_>, String> {
    let reserved = bank_u32(binf, 0, "BINF")?;
    if bank_u32(binf, 4, "BINF mask")? != 3 { return Err("BINF does not hold exactly a name and an id".into()); }
    let length = usize::from(*binf.get(8).ok_or("BINF ends before its name")?);
    let id_at = 8 + ((length + 4) & !3);
    if length < 2 || binf.len() != id_at + 4 || binf[8 + length] != 0 {
        return Err("BINF name field is malformed".into());
    }
    let name = std::str::from_utf8(&binf[9..8 + length]).map_err(|_| "BINF name is not UTF-8")?;
    Ok(NativeBankIdentity { reserved, name, name_padding: &binf[9 + length..id_at], id: bank_u32(binf, id_at, "BINF id")? })
}

fn audio_section<'a>(
    bytes: &'a [u8],
    sections: &[(Vec<u8>, usize, usize)],
    magic: &[u8; 4],
) -> Result<&'a [u8], String> {
    let (_, body, size) = sections
        .iter()
        .find(|(found, _, _)| magic_is(found, magic))
        .ok_or_else(|| format!("nus3audio is missing {}", String::from_utf8_lossy(magic)))?;
    Ok(&bytes[*body..*body + *size])
}

fn magic_is(magic: &[u8], expected: &[u8; 4]) -> bool {
    magic == expected
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn read_i32(bytes: &[u8]) -> i32 {
    i32::from_le_bytes(bytes.try_into().unwrap())
}
