//! Force ACB cue resolution and the existing VS2 NUS3AUDIO carrier bridge.
//!
//! This reads the observed CRI graph, rather than pairing cue and wave indices.
//! Codec conversion stays in the existing external audio tool. A carrier alone
//! does not install a bank, map a gameplay trigger, or prove game playback.

use crate::format::pilot_voice_bank::{read_audio_tracks, AudioTrack};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BYTES: usize = 256 * 1024 * 1024;
const MAX_ROWS: usize = 65_536;

#[derive(Debug, Clone, PartialEq)]
pub struct ForceAudioBank {
    pub name: String,
    pub source_acb_volume: f32,
    pub cues: Vec<ForceAudioCue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForceAudioCue {
    pub name: String,
    pub cue_index: u32,
    pub source_cue_id: u32,
    pub sequence_index: u32,
    pub track_index: u32,
    pub event_index: u32,
    pub event_commands: Vec<u8>,
    pub synth_index: u32,
    pub waveform_index: u32,
    pub waveform_id: u32,
    pub streaming: bool,
    /// ACB bookkeeping only. This must not be copied blindly to an OB loop.
    pub source_loop_flag: u32,
    pub riff_smpl_loop_count: u32,
    pub channels: u32,
    pub sample_rate: u32,
    pub samples: u32,
    pub payload: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Cell<'a> {
    Zero,
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    Text(&'a str),
    Blob(&'a [u8]),
}
type Row<'a> = BTreeMap<&'a str, Cell<'a>>;

fn span(data: &[u8], at: usize, size: usize) -> Result<&[u8], String> {
    at.checked_add(size)
        .and_then(|end| data.get(at..end))
        .ok_or_else(|| format!("audio span {at:#x}+{size:#x} exceeds {} bytes", data.len()))
}

fn integer(data: &[u8], at: usize, size: usize, big: bool) -> Result<u64, String> {
    let bytes = span(data, at, size)?;
    Ok(if big {
        bytes.iter().fold(0, |n, byte| n << 8 | u64::from(*byte))
    } else {
        bytes
            .iter()
            .rev()
            .fold(0, |n, byte| n << 8 | u64::from(*byte))
    })
}

fn uint(row: &Row<'_>, key: &str) -> Result<u32, String> {
    let value = match row.get(key) {
        Some(Cell::Zero) => 0,
        Some(Cell::Unsigned(value)) => *value,
        Some(Cell::Signed(value)) if *value >= 0 => *value as u64,
        _ => return Err(format!("missing or non-integer ACB field {key}")),
    };
    u32::try_from(value).map_err(|_| format!("ACB field {key} exceeds u32"))
}

fn blob<'a>(row: &Row<'a>, key: &str) -> Result<&'a [u8], String> {
    match row.get(key) {
        Some(Cell::Blob(value)) => Ok(value),
        Some(Cell::Zero) => Ok(&[]),
        _ => Err(format!("missing or non-blob ACB field {key}")),
    }
}

fn text<'a>(row: &Row<'a>, key: &str) -> Result<&'a str, String> {
    match row.get(key) {
        Some(Cell::Text(value)) => Ok(value),
        _ => Err(format!("missing or non-text ACB field {key}")),
    }
}

fn row_at<'a, 'b>(rows: &'b [Row<'a>], index: u32, name: &str) -> Result<&'b Row<'a>, String> {
    rows.get(index as usize)
        .ok_or_else(|| format!("{name} index {index} outside {} rows", rows.len()))
}

struct Utf<'a> {
    bytes: &'a [u8],
    strings_at: usize,
    data_at: usize,
}

impl<'a> Utf<'a> {
    fn string(&self, offset: usize) -> Result<&'a str, String> {
        let start = self
            .strings_at
            .checked_add(offset)
            .ok_or("UTF string offset overflow")?;
        let bytes = self
            .bytes
            .get(start..self.data_at)
            .ok_or("UTF string outside string area")?;
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .ok_or("unterminated UTF string")?;
        std::str::from_utf8(&bytes[..end]).map_err(|_| "non-UTF8 ACB string".to_string())
    }

    fn value(&self, at: usize, kind: u8) -> Result<(Cell<'a>, usize), String> {
        let width = match kind {
            0 | 1 => 1,
            2 | 3 => 2,
            4 | 5 | 8 | 10 => 4,
            6 | 7 | 9 | 11 => 8,
            _ => return Err(format!("unsupported UTF kind {kind}")),
        };
        let value = integer(self.bytes, at, width, true)?;
        let cell = match kind {
            0 | 2 | 4 | 6 => Cell::Unsigned(value),
            1 => Cell::Signed(value as i8 as i64),
            3 => Cell::Signed(value as i16 as i64),
            5 => Cell::Signed(value as i32 as i64),
            7 => Cell::Signed(value as i64),
            8 => Cell::Float(f32::from_bits(value as u32) as f64),
            9 => Cell::Float(f64::from_bits(value)),
            10 => Cell::Text(self.string(value as usize)?),
            11 => {
                let offset = (value >> 32) as usize;
                let length = (value & 0xffff_ffff) as usize;
                let start = self
                    .data_at
                    .checked_add(offset)
                    .ok_or("UTF blob offset overflow")?;
                Cell::Blob(span(self.bytes, start, length)?)
            }
            _ => unreachable!(),
        };
        Ok((cell, width))
    }
}

fn utf(data: &[u8]) -> Result<Vec<Row<'_>>, String> {
    if data.len() > MAX_BYTES || span(data, 0, 4)? != b"@UTF" {
        return Err("not a bounded @UTF table".to_string());
    }
    let size = integer(data, 4, 4, true)? as usize + 8;
    let bytes = span(data, 0, size)?;
    let rows_at = integer(bytes, 10, 2, true)? as usize + 8;
    let strings_at = integer(bytes, 12, 4, true)? as usize + 8;
    let data_at = integer(bytes, 16, 4, true)? as usize + 8;
    let columns = integer(bytes, 24, 2, true)? as usize;
    let row_width = integer(bytes, 26, 2, true)? as usize;
    let count = integer(bytes, 28, 4, true)? as usize;
    if !(32 <= rows_at && rows_at <= strings_at && strings_at <= data_at && data_at <= size)
        || count > MAX_ROWS
        || columns > 512
        || count.saturating_mul(columns) > 1_000_000
        || rows_at + count * row_width > strings_at
    {
        return Err("invalid or oversized UTF table layout".to_string());
    }
    let table = Utf {
        bytes,
        strings_at,
        data_at,
    };
    let mut schema = Vec::with_capacity(columns);
    let mut seen = BTreeSet::new();
    let mut at = 32;
    for _ in 0..columns {
        let flags = *span(bytes, at, 1)?.first().unwrap();
        let name = table.string(integer(bytes, at + 1, 4, true)? as usize)?;
        if !seen.insert(name) {
            return Err(format!("duplicate UTF column {name}"));
        }
        at += 5;
        let constant = match flags & 0xf0 {
            0x10 | 0x50 => Cell::Zero,
            0x30 => {
                let (value, used) = table.value(at, flags & 15)?;
                at += used;
                value
            }
            _ => return Err(format!("unsupported UTF storage {flags:#x}")),
        };
        if flags & 15 > 11 || at > rows_at {
            return Err("invalid UTF column descriptor".to_string());
        }
        schema.push((name, flags, constant));
    }
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        let mut at = rows_at + index * row_width;
        let mut row = Row::new();
        for &(name, flags, constant) in &schema {
            let value = if flags & 0xf0 == 0x50 {
                let (value, used) = table.value(at, flags & 15)?;
                at += used;
                value
            } else {
                constant
            };
            row.insert(name, value);
        }
        if at != rows_at + (index + 1) * row_width {
            return Err("UTF row width mismatch".to_string());
        }
        rows.push(row);
    }
    Ok(rows)
}

fn afs2(data: &[u8]) -> Result<BTreeMap<u32, &[u8]>, String> {
    if data.len() > MAX_BYTES || span(data, 0, 4)? != b"AFS2" {
        return Err("not a bounded AFS2 bank".to_string());
    }
    let offset_width = integer(data, 5, 1, false)? as usize;
    let id_width = integer(data, 6, 1, false)? as usize;
    let count = integer(data, 8, 4, false)? as usize;
    let alignment = integer(data, 12, 2, false)? as usize;
    if ![2, 4, 8].contains(&offset_width)
        || ![1, 2, 4].contains(&id_width)
        || count > MAX_ROWS
        || alignment == 0
        || integer(data, 14, 2, false)? != 0
    {
        return Err("unsupported AFS2 widths, count, alignment, or encrypted subkey".to_string());
    }
    let offsets_at = 16 + count * id_width;
    let header_end = offsets_at + (count + 1) * offset_width;
    span(data, 0, header_end)?;
    let mut waves = BTreeMap::new();
    for index in 0..count {
        let id = integer(data, 16 + index * id_width, id_width, false)? as u32;
        let raw_start = usize::try_from(integer(
            data,
            offsets_at + index * offset_width,
            offset_width,
            false,
        )?)
        .map_err(|_| "AFS2 offset exceeds usize")?;
        let end = usize::try_from(integer(
            data,
            offsets_at + (index + 1) * offset_width,
            offset_width,
            false,
        )?)
        .map_err(|_| "AFS2 offset exceeds usize")?;
        let start = raw_start
            .checked_add(alignment - 1)
            .ok_or("AFS2 alignment overflow")?
            / alignment
            * alignment;
        if start < header_end || start > end {
            return Err("AFS2 wave overlaps header or has reversed offsets".to_string());
        }
        if waves.insert(id, span(data, start, end - start)?).is_some() {
            return Err(format!("duplicate AFS2 id {id}"));
        }
    }
    Ok(waves)
}

fn riff_clock(data: &[u8]) -> Result<(u32, u32, u32, u32), String> {
    if span(data, 0, 4)? != b"RIFF"
        || span(data, 8, 4)? != b"WAVE"
        || integer(data, 4, 4, false)? as usize + 8 != data.len()
    {
        return Err("waveform is not a complete RIFF/WAVE".to_string());
    }
    let mut at = 12;
    let (mut channels, mut rate, mut samples, mut loops) = (None, None, None, 0);
    while at < data.len() {
        let tag = span(data, at, 4)?;
        let size = integer(data, at + 4, 4, false)? as usize;
        let body = span(data, at + 8, size)?;
        match tag {
            b"fmt " => {
                channels = Some(integer(body, 2, 2, false)? as u32);
                rate = Some(integer(body, 4, 4, false)? as u32);
            }
            b"fact" => samples = Some(integer(body, 0, 4, false)? as u32),
            b"smpl" => loops = integer(body, 28, 4, false)? as u32,
            _ => {}
        }
        at = at
            .checked_add(8 + size + (size & 1))
            .ok_or("RIFF chunk overflow")?;
    }
    if at != data.len() {
        return Err("RIFF padding exceeds waveform".to_string());
    }
    Ok((
        channels.ok_or("RIFF missing fmt")?,
        rate.ok_or("RIFF missing sample rate")?,
        samples.ok_or("RIFF missing fact")?,
        loops,
    ))
}

/// Resolve the observed sequence/track/event/synth graph. Unsupported layered
/// or randomized forms return errors; they are never silently flattened.
pub fn read_force_acb(acb: &[u8], stream_awb: Option<&[u8]>) -> Result<ForceAudioBank, String> {
    let root = utf(acb)?;
    if root.len() != 1 {
        return Err("ACB must have one header row".to_string());
    }
    let top = &root[0];
    let name = text(top, "Name")?.to_string();
    let source_acb_volume = match top.get("AcbVolume") {
        Some(Cell::Float(value)) if value.is_finite() && *value >= 0.0 => *value as f32,
        _ => return Err("missing or invalid ACB volume".to_string()),
    };
    let names = utf(blob(top, "CueNameTable")?)?;
    let cues = utf(blob(top, "CueTable")?)?;
    let sequences = utf(blob(top, "SequenceTable")?)?;
    let tracks = utf(blob(top, "TrackTable")?)?;
    let commands = utf(blob(top, "CommandTable")?)?;
    let synths = utf(blob(top, "SynthTable")?)?;
    let waveforms = utf(blob(top, "WaveformTable")?)?;
    let embedded_bytes = blob(top, "AwbFile")?;
    let embedded = if embedded_bytes.is_empty() {
        BTreeMap::new()
    } else {
        afs2(embedded_bytes)?
    };
    let streamed = stream_awb.map(afs2).transpose()?.unwrap_or_default();
    let mut resolved = Vec::with_capacity(names.len());
    let (mut seen_names, mut seen_indices) = (BTreeSet::new(), BTreeSet::new());
    let mut payload_bytes = 0usize;
    for named in &names {
        let cue_index = uint(named, "CueIndex")?;
        let cue_name = text(named, "CueName")?;
        if cue_name.is_empty()
            || cue_name.len() > 200
            || !cue_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !seen_names.insert(cue_name.to_ascii_uppercase())
            || !seen_indices.insert(cue_index)
        {
            return Err("invalid or duplicate ACB cue name/index".to_string());
        }
        let cue = row_at(&cues, cue_index, "CueTable")?;
        if uint(cue, "ReferenceType")? != 3 {
            return Err(format!("{cue_name}: unsupported cue reference type"));
        }
        let sequence_index = uint(cue, "ReferenceIndex")?;
        let sequence = row_at(&sequences, sequence_index, "SequenceTable")?;
        let track_ids = blob(sequence, "TrackIndex")?;
        if uint(sequence, "Type")? != 0 || uint(sequence, "NumTracks")? != 1 || track_ids.len() != 2
        {
            return Err(format!(
                "{cue_name}: unsupported layered/randomized sequence"
            ));
        }
        let track_index = integer(track_ids, 0, 2, true)? as u32;
        let event_index = uint(row_at(&tracks, track_index, "TrackTable")?, "EventIndex")?;
        let event_commands = blob(row_at(&commands, event_index, "CommandTable")?, "Command")?;
        let (mut at, mut note) = (0, None);
        while at < event_commands.len() {
            let opcode = integer(event_commands, at, 2, true)?;
            let size = integer(event_commands, at + 2, 1, true)? as usize;
            let argument = span(event_commands, at + 3, size)?;
            if opcode == 2000 {
                if size != 4 || integer(argument, 0, 2, true)? != 2 || note.is_some() {
                    return Err(format!("{cue_name}: unsupported NoteOn graph"));
                }
                note = Some(integer(argument, 2, 2, true)? as u32);
            }
            at += 3 + size;
        }
        let synth_index = note.ok_or_else(|| format!("{cue_name}: no synth NoteOn"))?;
        let synth = row_at(&synths, synth_index, "SynthTable")?;
        let references = blob(synth, "ReferenceItems")?;
        if uint(synth, "Type")? != 0
            || references.len() != 4
            || integer(references, 0, 2, true)? != 1
        {
            return Err(format!("{cue_name}: unsupported layered synth"));
        }
        let waveform_index = integer(references, 2, 2, true)? as u32;
        let waveform = row_at(&waveforms, waveform_index, "WaveformTable")?;
        let storage = uint(waveform, "Streaming")?;
        if storage > 1 || uint(waveform, "EncodeType")? != 11 {
            return Err(format!("{cue_name}: unsupported storage/codec"));
        }
        let waveform_id = uint(waveform, "Id")?;
        let bank = if storage == 0 { &embedded } else { &streamed };
        let payload = bank.get(&waveform_id).ok_or_else(|| {
            format!(
                "{cue_name}: missing {} AWB id {waveform_id}",
                if storage == 0 { "embedded" } else { "streamed" }
            )
        })?;
        let (channels, sample_rate, samples, riff_smpl_loop_count) = riff_clock(payload)?;
        if channels != uint(waveform, "NumChannels")?
            || sample_rate != uint(waveform, "SamplingRate")?
            || samples != uint(waveform, "NumSamples")?
            || channels == 0
            || samples == 0
            || sample_rate == 0
        {
            return Err(format!("{cue_name}: RIFF and WaveformTable clocks differ"));
        }
        payload_bytes = payload_bytes
            .checked_add(payload.len())
            .ok_or("ACB payload aggregate overflow")?;
        if payload_bytes > MAX_BYTES {
            return Err("resolved ACB payloads exceed memory bound".to_string());
        }
        resolved.push(ForceAudioCue {
            name: cue_name.to_string(),
            cue_index,
            source_cue_id: uint(cue, "CueId")?,
            sequence_index,
            track_index,
            event_index,
            event_commands: event_commands.to_vec(),
            synth_index,
            waveform_index,
            waveform_id,
            streaming: storage == 1,
            source_loop_flag: uint(waveform, "LoopFlag")?,
            riff_smpl_loop_count,
            channels,
            sample_rate,
            samples,
            payload: payload.to_vec(),
        });
    }
    resolved.sort_by_key(|cue| cue.cue_index);
    Ok(ForceAudioBank {
        name,
        source_acb_volume,
        cues: resolved,
    })
}

/// Write the ordinary VS2 stream carrier through the existing crate, then
/// reopen it through this project's ordinary reader. No codec is inferred.
pub fn build_target_audio(tracks: &[AudioTrack]) -> Result<Vec<u8>, String> {
    if tracks.is_empty() || tracks.len() > MAX_ROWS {
        return Err("invalid target audio track count".to_string());
    }
    let mut names = BTreeSet::new();
    let mut total = 0usize;
    let mut files = Vec::with_capacity(tracks.len());
    for (index, track) in tracks.iter().enumerate() {
        if track.name.is_empty()
            || track.name.len() > 200
            || !track
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !names.insert(track.name.to_ascii_uppercase())
            || track.payload.is_empty()
        {
            return Err("invalid or duplicate target cue name, or empty payload".to_string());
        }
        total = total
            .checked_add(track.payload.len())
            .ok_or("target audio size overflow")?;
        if total > MAX_BYTES {
            return Err("target audio payloads exceed memory bound".to_string());
        }
        files.push(nus3audio::AudioFile {
            id: index as u32,
            name: track.name.clone(),
            data: track.payload.clone(),
        });
    }
    let mut output = Vec::new();
    nus3audio::Nus3audioFile { files }.write(&mut output);
    if read_audio_tracks(&output)?.as_slice() != tracks {
        return Err("target carrier reopen differs from input cue/payload list".to_string());
    }
    Ok(output)
}
