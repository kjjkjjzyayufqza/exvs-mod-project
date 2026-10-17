//! Build a new pilot voice from one `.nus3audio`.
//!
//! The `.nus3bank` is generated: its TONE list is the audio's track list, in
//! track order. PROP, GRP, DTON and PACK are byte-identical in all 247 OB
//! pilot-voice banks, so they are copied from one vanilla bank in dplcache.
//! PACK is one silent WAV that every TONE record points at, because the
//! waveform streams from the `.nus3audio`.
//!
//! The `.vot` comes from the built-in template (`pilot_voice_vot_template.json`):
//! each template situation lists cue name suffixes, and the audio cue with the
//! same suffix after `vo_<work>_<pilot>_` takes its place. No vanilla `.vot`
//! is read. The `KPKP` lip-sync table is written empty, as OB has vot packs with
//! an empty table, so the new lines play without mouth motion.
//! Spec: `docs/exvs2-audio-voice-bgm-indexing.md`.

use crate::format::fhm2d::{
    extract_fhm2d_to_memory_impl, Fhm2dFormat, InMemoryFhm2dExtraction, SubFileStructureEntry,
};
use crate::format::pilot_voice_bank::{
    parse_bank, read_audio_tracks, track_length, walk_bank_sections, AudioTrack,
    PilotVoiceBankDocument, CLOCK_MARKER,
};
use crate::format::raw_path_id::{backup_orig, crc32_ieee};
use crate::format::voice_order_json::{
    builtin_vot_template, instantiate_template, split_cue_name, SituationCues, TemplateVot,
};
use crate::format::voice_order_table::build_bytes as build_vot_bytes;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const SAMPLE_RATE: f64 = 48_000.0;
const BANK_SECTION_ORDER: [&[u8; 4]; 7] = [
    b"PROP", b"BINF", b"GRP ", b"DTON", b"TONE", b"JUNK", b"PACK",
];
const BANK_SECTIONS_AT: usize = 0x14 + BANK_TOC_SIZE as usize;
const BANK_TOC_SIZE: u32 = 4 + 7 * 8;
/// BINF presence mask: bit 0 is the bank name, bit 1 the bank id.
const BINF_FIELDS: u32 = 3;
/// The engine keeps every loaded bank in one list and finds a bank by the BINF
/// id (`HBank + 0x10`). All 247 OB pilot-voice ids are in `1000..=2113` and the
/// SE ids checked are lower, so a generated id must not fall below this.
const VANILLA_BANK_ID_LIMIT: u32 = 0x1_0000;
/// A TONE name is a length byte that counts the NUL, so 254 characters at most.
const MAX_CUE_NAME: usize = 254;
/// `KPKP` lip-sync table header: magic, row count, row table offset, zero.
const KPKP_TABLE_AT: u32 = 0x10;

/// `{STEM}_01_ST_01`, the vanilla bank name and the name of the copied `.nus3audio`.
pub fn pilot_voice_bank_name(stem: &str) -> String {
    format!("{}_01_ST_01", stem.trim().to_uppercase())
}

/// BINF bank id: CRC32 of the upper-case bank name, kept clear of vanilla ids.
pub fn pilot_voice_bank_id(bank_name: &str) -> Result<u32, String> {
    let id = crc32_ieee(bank_name.trim().to_uppercase().as_bytes());
    if id < VANILLA_BANK_ID_LIMIT || id == u32::MAX {
        return Err(format!(
            "bank id {id:#X} from CRC32({bank_name}) falls in the vanilla id range; use another stem"
        ));
    }
    Ok(id)
}

/// How a cue of one voice was found in another voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CueMatch {
    /// Same name, compared upper-case like the engine's CRC.
    Name,
    /// Same text after each name's `vo_<work>_<pilot>_` prefix.
    Suffix,
}

/// Cue names of one voice with the lookups used to match another voice.
struct CueNames {
    /// The upper-case prefix most names use. Shown to the user only.
    prefix: String,
    by_upper: HashMap<String, usize>,
    by_suffix: HashMap<String, usize>,
}

impl CueNames {
    /// Track names of a picked `.nus3audio`. Every name must be a valid TONE name.
    fn from_audio(names: &[String]) -> Result<Self, String> {
        if names.is_empty() {
            return Err("the .nus3audio has no tracks".to_string());
        }
        let mut seen = HashSet::new();
        for name in names {
            let valid = !name.is_empty()
                && name.len() <= MAX_CUE_NAME
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
            if !valid {
                return Err(format!(
                    "cue name {name:?} must be 1 to {MAX_CUE_NAME} ASCII letters, digits or _"
                ));
            }
            if !seen.insert(name.to_uppercase()) {
                return Err(format!(
                    "cue name {name} appears twice; the game compares names upper-case"
                ));
            }
        }
        Ok(Self::index(names))
    }

    /// TONE names of a vanilla bank. A repeated name or suffix keeps its first record.
    fn from_bank(names: &[String]) -> Self {
        Self::index(names)
    }

    fn index(names: &[String]) -> Self {
        let mut by_upper = HashMap::with_capacity(names.len());
        let mut by_suffix = HashMap::with_capacity(names.len());
        let mut prefixes: HashMap<String, usize> = HashMap::new();
        for (index, name) in names.iter().enumerate() {
            let upper = name.to_uppercase();
            if let Some((prefix, suffix)) = split_cue_name(&upper) {
                *prefixes.entry(prefix.to_string()).or_default() += 1;
                by_suffix.entry(suffix.to_string()).or_insert(index);
            }
            by_upper.entry(upper).or_insert(index);
        }
        let prefix = prefixes
            .into_iter()
            .max_by(|left, right| left.1.cmp(&right.1).then_with(|| right.0.cmp(&left.0)))
            .map(|(prefix, _)| prefix)
            .unwrap_or_default();
        Self {
            prefix,
            by_upper,
            by_suffix,
        }
    }

    /// Index of the cue that `other`, a name from another voice, maps onto.
    fn resolve(&self, other: &str) -> Option<(usize, CueMatch)> {
        let upper = other.to_uppercase();
        if let Some(&index) = self.by_upper.get(&upper) {
            return Some((index, CueMatch::Name));
        }
        let (_, suffix) = split_cue_name(&upper)?;
        self.by_suffix
            .get(suffix)
            .map(|&index| (index, CueMatch::Suffix))
    }
}

/// One TONE record: DTON template index and presence-mask words, the name, then
/// the fields the mask selects. Only the name and the clock's `n_samples` are
/// ever rewritten.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ToneRecord {
    head: Vec<u8>,
    name: String,
    tail: Vec<u8>,
}

impl ToneRecord {
    /// Offset of `n_samples` in `tail`, when this record carries a 48000 Hz mono clock.
    fn n_samples_at(&self) -> Result<Option<usize>, String> {
        let hits: Vec<usize> = self
            .tail
            .windows(CLOCK_MARKER.len())
            .enumerate()
            .filter(|(_, window)| *window == CLOCK_MARKER)
            .map(|(at, _)| at + CLOCK_MARKER.len())
            .collect();
        match hits.as_slice() {
            [] => Ok(None),
            [at] if at + 16 <= self.tail.len() => Ok(Some(*at)),
            [_] => Err(format!(
                "TONE {}: the clock runs past the record",
                self.name
            )),
            _ => Err(format!("TONE {}: more than one 48000 Hz clock", self.name)),
        }
    }

    /// Same fields with another name; the name field keeps the engine's
    /// `(length + 4) & !3` width.
    fn encode(&self, name: &str) -> Vec<u8> {
        let length = name.len() + 1;
        let field = (length + 4) & !3;
        let mut out = Vec::with_capacity(self.head.len() + field + self.tail.len());
        out.extend_from_slice(&self.head);
        out.push(length as u8);
        out.extend_from_slice(name.as_bytes());
        out.resize(self.head.len() + field, 0);
        out.extend_from_slice(&self.tail);
        out
    }
}

/// Live TONE records of a TONE payload. Removed slots are skipped.
fn read_tone_records(tone: &[u8]) -> Result<Vec<ToneRecord>, String> {
    let count = u32_at(tone, 0, "TONE count")? as usize;
    let mut records = Vec::with_capacity(count);
    for index in 0..count {
        let offset = u32_at(tone, 4 + index * 8, "TONE table")? as usize;
        let size = u32_at(tone, 8 + index * 8, "TONE table")? as usize;
        let record = offset
            .checked_add(size)
            .and_then(|end| tone.get(offset..end))
            .ok_or_else(|| format!("TONE record {index} is outside the section"))?;
        if let Some(parsed) =
            parse_tone_record(record).map_err(|err| format!("TONE record {index}: {err}"))?
        {
            records.push(parsed);
        }
    }
    Ok(records)
}

/// Walks a record the way `nus3_parse_banktoc_bank` does: skip the DTON index,
/// read signed mask words up to the first non-negative one, then the name.
/// A name length of `0xFF` is the engine's null name: a removed slot, `None`.
fn parse_tone_record(record: &[u8]) -> Result<Option<ToneRecord>, String> {
    let mut at = 4;
    loop {
        let word = u32_at(record, at, "presence mask")? as i32;
        at += 4;
        if word >= 0 {
            break;
        }
    }
    let length = match record.get(at) {
        None => return Err("record ends before its name".to_string()),
        Some(0xFF) => return Ok(None),
        Some(length) => usize::from(*length),
    };
    let field = (length + 4) & !3;
    if length < 2 || at + field > record.len() || record[at + length] != 0 {
        return Err("name field is malformed".to_string());
    }
    let name = std::str::from_utf8(&record[at + 1..at + length])
        .map_err(|_| "name is not UTF-8".to_string())?
        .to_string();
    Ok(Some(ToneRecord {
        head: record[..at].to_vec(),
        name,
        tail: record[at + field..].to_vec(),
    }))
}

/// The layout most records of a bank share. New cues the source bank does not
/// have take this one.
fn most_common_layout(records: &[ToneRecord]) -> Option<&ToneRecord> {
    let mut counts: HashMap<(&[u8], usize), usize> = HashMap::new();
    for record in records {
        *counts
            .entry((record.head.as_slice(), record.tail.len()))
            .or_default() += 1;
    }
    let mut best: Option<(&ToneRecord, usize)> = None;
    for record in records {
        let count = counts[&(record.head.as_slice(), record.tail.len())];
        if best.map_or(true, |(_, top)| count > top) {
            best = Some((record, count));
        }
    }
    best.map(|(record, _)| record)
}

fn bank_tone_records(bank: &[u8]) -> Result<Vec<ToneRecord>, String> {
    let sections = walk_bank_sections(bank)?;
    let tone = sections
        .iter()
        .find(|(magic, ..)| magic.as_slice() == b"TONE")
        .ok_or_else(|| "bank has no TONE section".to_string())?;
    read_tone_records(&tone.3)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankCuePlan {
    pub name: String,
    /// Playback length. `None` only when the record has no clock and the
    /// track length cannot be read.
    pub seconds: Option<f64>,
    /// Which source record gave the fields. `None` is the bank's common layout.
    pub copied_from: Option<CueMatch>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankPlan {
    pub name: String,
    pub id: u32,
    /// Cues whose record has a clock, so `n_samples` comes from the audio.
    pub clock_cue_count: usize,
    /// Tracks in PS4 ATRAC9, which the game decodes only through `libatrac9.dll`.
    pub at9_cue_count: usize,
    pub cues: Vec<BankCuePlan>,
}

#[derive(Debug)]
pub struct BuiltBank {
    pub bytes: Vec<u8>,
    pub plan: BankPlan,
}

/// Generate a bank whose TONE list is `tracks`, in track order. Each record
/// copies the source record with the same name or suffix, or the source
/// bank's common layout, then takes the track's name and length.
pub fn build_pilot_voice_bank(
    source_bank: &[u8],
    tracks: &[AudioTrack],
    bank_name: &str,
) -> Result<BuiltBank, String> {
    let bank_id = pilot_voice_bank_id(bank_name)?;
    let binf = build_binf(bank_name, bank_id)?;
    build_bank(source_bank, tracks, &binf, bank_name, bank_id)
}

/// Rebuild `bank` so its TONE list is `tracks`. Its own records give the
/// layouts, and BINF keeps the bank's name and id.
pub fn rebuild_pilot_voice_bank(bank: &[u8], tracks: &[AudioTrack]) -> Result<BuiltBank, String> {
    let sections = walk_bank_sections(bank)?;
    let binf = sections
        .get(1)
        .filter(|(magic, ..)| magic.as_slice() == b"BINF")
        .map(|section| section.3.as_slice())
        .ok_or_else(|| "bank has no BINF section after PROP".to_string())?;
    let (name, id) = parse_binf(binf)?;
    build_bank(bank, tracks, binf, &name, id)
}

/// The bank name and id of a BINF payload that `build_binf` would write.
fn parse_binf(binf: &[u8]) -> Result<(String, u32), String> {
    if u32_at(binf, 0, "BINF")? != 0 || u32_at(binf, 4, "BINF")? != BINF_FIELDS {
        return Err("BINF does not hold exactly a name and an id".to_string());
    }
    let length = usize::from(*binf.get(8).ok_or("BINF ends before its name")?);
    let id_at = 8 + ((length + 4) & !3);
    if length < 2 || binf.len() != id_at + 4 || binf[8 + length] != 0 {
        return Err("BINF name field is malformed".to_string());
    }
    let name = std::str::from_utf8(&binf[9..8 + length])
        .map_err(|_| "BINF name is not UTF-8".to_string())?
        .to_string();
    Ok((name, u32_at(binf, id_at, "BINF id")?))
}

fn build_bank(
    source_bank: &[u8],
    tracks: &[AudioTrack],
    binf: &[u8],
    bank_name: &str,
    bank_id: u32,
) -> Result<BuiltBank, String> {
    let sections = walk_bank_sections(source_bank)?;
    let order: Vec<&[u8]> = sections
        .iter()
        .map(|(magic, ..)| magic.as_slice())
        .collect();
    if order != BANK_SECTION_ORDER.map(|magic| magic.as_slice()) {
        return Err("source bank sections are not PROP BINF GRP DTON TONE JUNK PACK".to_string());
    }
    let payload = |index: usize| sections[index].3.as_slice();
    let source_binf = payload(1);
    if u32_at(source_binf, 0, "BINF")? != 0 || u32_at(source_binf, 4, "BINF")? != BINF_FIELDS {
        return Err("source bank BINF does not hold exactly a name and an id".to_string());
    }
    let records = read_tone_records(payload(4))?;
    let common = most_common_layout(&records)
        .ok_or_else(|| "source bank has no TONE record to copy".to_string())?;
    let source_names: Vec<String> = records.iter().map(|record| record.name.clone()).collect();
    let source = CueNames::from_bank(&source_names);
    let track_names: Vec<String> = tracks.iter().map(|track| track.name.clone()).collect();
    CueNames::from_audio(&track_names)?;

    let mut encoded = Vec::with_capacity(tracks.len());
    let mut cues = Vec::with_capacity(tracks.len());
    let mut clock_cue_count = 0;
    let mut at9_cue_count = 0;
    for track in tracks {
        let (record, copied_from) = match source.resolve(&track.name) {
            Some((index, how)) => (&records[index], Some(how)),
            None => (common, None),
        };
        let length = track_length(&track.payload);
        if matches!(&length, Ok(length) if length.codec == "AT9") {
            at9_cue_count += 1;
        }
        let mut record = record.clone();
        let seconds = match record.n_samples_at()? {
            Some(at) => {
                let samples = length
                    .as_ref()
                    .map_err(|err| format!("{}: {err}", track.name))?
                    .clock_samples()
                    .map_err(|err| format!("{}: {err}", track.name))?;
                record.tail[at..at + 4].copy_from_slice(&samples.to_le_bytes());
                clock_cue_count += 1;
                Some(f64::from(samples) / SAMPLE_RATE)
            }
            None => length
                .ok()
                .and_then(|length| length.clock_samples().ok())
                .map(|samples| f64::from(samples) / SAMPLE_RATE),
        };
        encoded.push(record.encode(&track.name));
        cues.push(BankCuePlan {
            name: track.name.clone(),
            seconds,
            copied_from,
        });
    }
    let tone = build_tone_section(&encoded)?;
    let bytes = assemble_bank([
        (b"PROP", payload(0)),
        (b"BINF", binf),
        (b"GRP ", payload(2)),
        (b"DTON", payload(3)),
        (b"TONE", tone.as_slice()),
        (b"PACK", payload(6)),
    ])?;

    let written = bank_tone_records(&bytes)?;
    if written.len() != tracks.len()
        || written
            .iter()
            .zip(tracks)
            .any(|(record, track)| record.name != track.name)
    {
        return Err("generated TONE list does not read back as the audio track list".to_string());
    }
    Ok(BuiltBank {
        bytes,
        plan: BankPlan {
            name: bank_name.to_string(),
            id: bank_id,
            clock_cue_count,
            at9_cue_count,
            cues,
        },
    })
}

fn build_binf(bank_name: &str, bank_id: u32) -> Result<Vec<u8>, String> {
    let valid = !bank_name.is_empty()
        && bank_name.len() <= MAX_CUE_NAME
        && bank_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    if !valid {
        return Err(format!(
            "bank name {bank_name:?} must be ASCII letters, digits or _"
        ));
    }
    let length = bank_name.len() + 1;
    let mut out = Vec::with_capacity(12 + length + 4);
    out.extend(0u32.to_le_bytes());
    out.extend(BINF_FIELDS.to_le_bytes());
    out.push(length as u8);
    out.extend(bank_name.as_bytes());
    out.resize(8 + ((length + 4) & !3), 0);
    out.extend(bank_id.to_le_bytes());
    Ok(out)
}

fn build_tone_section(records: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let table = 4 + records.len() * 8;
    let total = table + records.iter().map(Vec::len).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend(to_u32(records.len(), "TONE count")?.to_le_bytes());
    let mut offset = table;
    for record in records {
        out.extend(to_u32(offset, "TONE offset")?.to_le_bytes());
        out.extend(to_u32(record.len(), "TONE size")?.to_le_bytes());
        offset += record.len();
    }
    for record in records {
        out.extend(record);
    }
    Ok(out)
}

/// NUS3 + BANKTOC with JUNK sized 4..=16 so the PACK payload is 16-aligned, as
/// in every vanilla pilot-voice bank.
fn assemble_bank(sections: [(&[u8; 4], &[u8]); 6]) -> Result<Vec<u8>, String> {
    let junk_at = BANK_SECTIONS_AT
        + sections[..5]
            .iter()
            .map(|(_, payload)| 8 + payload.len())
            .sum::<usize>();
    if junk_at % 4 != 0 {
        return Err("bank sections before JUNK are not 4-byte aligned".to_string());
    }
    let junk = vec![
        0u8;
        match (16 - junk_at % 16) % 16 {
            0 => 16,
            size => size,
        }
    ];
    let ordered: [(&[u8; 4], &[u8]); 7] = [
        sections[0],
        sections[1],
        sections[2],
        sections[3],
        sections[4],
        (b"JUNK", junk.as_slice()),
        sections[5],
    ];
    let mut out = Vec::new();
    out.extend(b"NUS3");
    out.extend([0u8; 4]);
    out.extend(b"BANKTOC ");
    out.extend(BANK_TOC_SIZE.to_le_bytes());
    out.extend(7u32.to_le_bytes());
    for (magic, payload) in &ordered {
        out.extend(*magic);
        out.extend(to_u32(payload.len(), "section size")?.to_le_bytes());
    }
    for (magic, payload) in &ordered {
        out.extend(*magic);
        out.extend(to_u32(payload.len(), "section size")?.to_le_bytes());
        out.extend(*payload);
    }
    let size = to_u32(out.len() - 8, "bank size")?;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Ok(out)
}

/// File 1 of a vot pack with no rows. A cue with no row plays without mouth motion.
pub fn empty_lip_sync() -> Vec<u8> {
    let mut out = b"KPKP".to_vec();
    out.extend(0u32.to_le_bytes());
    out.extend(KPKP_TABLE_AT.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out
}

/// One saved slot row. Its bank pack in dplcache can lend the shared bank sections.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRowRef {
    pub stem: Option<String>,
    pub bank_package: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVoiceRequest {
    pub audio_path: String,
    pub dpl_cache_dir: String,
    pub stem: String,
    /// Saved slot rows, in table order.
    pub rows: Vec<VoiceRowRef>,
}

/// Loose files and structure jsons a new voice writes into the workspace.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVoiceTargets {
    pub vot_path: String,
    pub kpkp_path: String,
    pub vot_structure_path: String,
    pub vot_hash_name: String,
    pub bank_path: String,
    pub bank_structure_path: String,
    pub bank_hash_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankBasePlan {
    pub stem: Option<String>,
    pub bank_package: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VotPlan {
    /// Vanilla voices the built-in template was derived from.
    pub template_voices: usize,
    pub situations: Vec<SituationCues>,
    /// Situation cue references written into the `.vot`.
    pub cue_refs: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVoicePlan {
    pub stem: String,
    pub audio_cue_prefix: String,
    /// The vanilla bank that lends PROP, GRP, DTON, PACK and the TONE layout.
    pub bank_base: BankBasePlan,
    pub bank: BankPlan,
    pub vot: VotPlan,
    /// Audio cues no template situation plays. They are still in the bank.
    pub unused_audio_cues: Vec<String>,
}

fn pack_path(dpl_cache_dir: &Path, package: u32) -> PathBuf {
    dpl_cache_dir.join(format!("0x{package:08X}.fhm2d"))
}

fn read_bank_pack(path: &Path) -> Result<(InMemoryFhm2dExtraction, Vec<u8>), String> {
    let bytes =
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pack.fhm2d");
    let extraction = extract_fhm2d_to_memory_impl(&bytes, name, Some(Fhm2dFormat::Sound))?;
    let [bank] = extraction.files.as_slice() else {
        return Err(format!("{} does not hold one .nus3bank", path.display()));
    };
    if bank.data.len() < 12 || &bank.data[0..4] != b"NUS3" || &bank.data[8..12] != b"BANK" {
        return Err(format!("{} does not hold one .nus3bank", path.display()));
    }
    let bank = bank.data.clone();
    Ok((extraction, bank))
}

/// TONE names of a pilot-voice bank: a loose `.nus3bank`, or the `.fhm2d` that
/// holds one, read in memory.
pub fn bank_cue_names_file(path: &Path) -> Result<Vec<String>, String> {
    let is_pack = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fhm2d"));
    let bank = if is_pack {
        read_bank_pack(path)?.1
    } else {
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?
    };
    Ok(bank_tone_records(&bank)
        .map_err(|err| format!("{}: {err}", path.display()))?
        .into_iter()
        .map(|record| record.name)
        .collect())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankRebuild {
    pub document: PilotVoiceBankDocument,
    pub plan: BankPlan,
    /// Audio track names the old TONE list did not have.
    pub added: Vec<String>,
    /// Old TONE names the audio does not have.
    pub removed: Vec<String>,
}

/// Rebuild a loose `.nus3bank` so its TONE list is the `.nus3audio` track
/// list, then write it after an `.orig` backup.
pub fn rebuild_pilot_voice_bank_file(
    bank_path: &Path,
    audio_path: &Path,
) -> Result<BankRebuild, String> {
    let bank = fs::read(bank_path)
        .map_err(|err| format!("Failed to read {}: {err}", bank_path.display()))?;
    let audio = fs::read(audio_path)
        .map_err(|err| format!("Failed to read {}: {err}", audio_path.display()))?;
    let tracks = read_audio_tracks(&audio)?;
    let old_names: Vec<String> = bank_tone_records(&bank)?
        .into_iter()
        .map(|record| record.name)
        .collect();
    let built = rebuild_pilot_voice_bank(&bank, &tracks)?;
    let old_set: HashSet<String> = old_names.iter().map(|name| name.to_uppercase()).collect();
    let new_set: HashSet<String> = tracks.iter().map(|track| track.name.to_uppercase()).collect();
    let added = tracks
        .iter()
        .filter(|track| !old_set.contains(&track.name.to_uppercase()))
        .map(|track| track.name.clone())
        .collect();
    let removed = old_names
        .into_iter()
        .filter(|name| !new_set.contains(&name.to_uppercase()))
        .collect();
    write_file(bank_path, &built.bytes)?;
    Ok(BankRebuild {
        document: parse_bank(&built.bytes)?,
        plan: built.plan,
        added,
        removed,
    })
}

/// The built-in `.vot` template filled with the cues of a bank: a loose
/// `.nus3bank` or the `.fhm2d` that holds one.
pub fn voice_order_from_bank(bank_path: &Path, stem: &str) -> Result<TemplateVot, String> {
    let template = builtin_vot_template()?;
    let names = bank_cue_names_file(bank_path)?;
    instantiate_template(template, &names, stem.trim())
}

/// The vanilla bank pack that lends PROP, GRP, DTON, PACK, the TONE layouts
/// and the pack structure to generated banks.
pub struct BankBase {
    plan: BankBasePlan,
    pack: InMemoryFhm2dExtraction,
    bank: Vec<u8>,
}

impl BankBase {
    pub fn plan(&self) -> &BankBasePlan {
        &self.plan
    }

    pub fn bank(&self) -> &[u8] {
        &self.bank
    }
}

/// The first row whose bank pack is in dplcache and whose common TONE layout
/// has a clock, so every generated cue carries its length.
pub fn load_bank_base(dpl_cache_dir: &Path, rows: &[VoiceRowRef]) -> Result<BankBase, String> {
    for row in rows {
        if row.bank_package == 0 {
            continue;
        }
        let path = pack_path(dpl_cache_dir, row.bank_package);
        if !path.is_file() {
            continue;
        }
        let (pack, bank) = read_bank_pack(&path)?;
        let records =
            bank_tone_records(&bank).map_err(|err| format!("{}: {err}", path.display()))?;
        let clocked = match most_common_layout(&records) {
            Some(record) => record.n_samples_at()?.is_some(),
            None => false,
        };
        if clocked {
            return Ok(BankBase {
                plan: BankBasePlan {
                    stem: row.stem.clone(),
                    bank_package: row.bank_package,
                },
                pack,
                bank,
            });
        }
    }
    Err(format!(
        "no saved voice row has a pilot-voice bank with a 48000 Hz clock in {}",
        dpl_cache_dir.display()
    ))
}

struct BuiltVoice {
    plan: NewVoicePlan,
    bank_pack: InMemoryFhm2dExtraction,
    bank: Vec<u8>,
    vot: Vec<u8>,
}

fn build_new_voice(request: &NewVoiceRequest) -> Result<BuiltVoice, String> {
    let stem = request.stem.trim().to_uppercase();
    if stem.is_empty() {
        return Err("voice stem is empty".to_string());
    }
    let dpl_cache_dir = Path::new(request.dpl_cache_dir.trim());
    if !dpl_cache_dir.is_dir() {
        return Err(format!(
            "dplcache folder not found: {}",
            dpl_cache_dir.display()
        ));
    }
    let template = builtin_vot_template()?;
    if template.situations.is_empty() {
        return Err("the built-in .vot template has no situations".to_string());
    }
    let audio_path = Path::new(&request.audio_path);
    let audio_bytes = fs::read(audio_path)
        .map_err(|err| format!("Failed to read {}: {err}", audio_path.display()))?;
    let tracks = read_audio_tracks(&audio_bytes)?;
    let audio_names: Vec<String> = tracks.iter().map(|track| track.name.clone()).collect();
    let audio = CueNames::from_audio(&audio_names)?;

    let base = load_bank_base(dpl_cache_dir, &request.rows)?;
    let bank = build_pilot_voice_bank(&base.bank, &tracks, &pilot_voice_bank_name(&stem))?;
    let vot = instantiate_template(template, &audio_names, &stem)?;
    let played: HashSet<&str> = vot
        .situations
        .iter()
        .flat_map(|situation| situation.cues.iter().map(String::as_str))
        .collect();
    let unused_audio_cues = audio_names
        .iter()
        .filter(|name| !played.contains(name.as_str()))
        .cloned()
        .collect();
    let cue_refs = vot
        .situations
        .iter()
        .map(|situation| situation.cues.len())
        .sum();
    Ok(BuiltVoice {
        vot: build_vot_bytes(&vot.table)?,
        bank: bank.bytes,
        bank_pack: base.pack,
        plan: NewVoicePlan {
            stem,
            audio_cue_prefix: audio.prefix.to_lowercase(),
            bank_base: base.plan,
            bank: bank.plan,
            vot: VotPlan {
                template_voices: template.derived_from.voices,
                situations: vot.situations,
                cue_refs,
            },
            unused_audio_cues,
        },
    })
}

/// What Save would write for this audio. Nothing is written.
pub fn plan_new_pilot_voice(request: &NewVoiceRequest) -> Result<NewVoicePlan, String> {
    Ok(build_new_voice(request)?.plan)
}

/// Build the voice again and write the `.vot`, its empty `KPKP`, the
/// `.nus3bank` and both structure jsons. Everything is built before the first
/// file is written.
pub fn write_new_pilot_voice(
    request: &NewVoiceRequest,
    targets: &NewVoiceTargets,
) -> Result<NewVoicePlan, String> {
    let built = build_new_voice(request)?;
    let files = VoicePackFiles {
        vot: &built.vot,
        lip_sync: &empty_lip_sync(),
        bank: &built.bank,
    };
    write_pack_files(&built.bank_pack, targets, &files)?;
    Ok(built.plan)
}

/// The three files of one voice's two packs.
pub struct VoicePackFiles<'a> {
    pub vot: &'a [u8],
    /// File 1 of the vot pack, a `KPKP` lip-sync table.
    pub lip_sync: &'a [u8],
    pub bank: &'a [u8],
}

/// Write a voice's vot pack and bank pack (files and structure jsons) into
/// the workspace. The bank pack takes the structure of `base`'s pack.
pub fn write_voice_packs(
    base: &BankBase,
    targets: &NewVoiceTargets,
    files: &VoicePackFiles<'_>,
) -> Result<(), String> {
    write_pack_files(&base.pack, targets, files)
}

fn write_pack_files(
    bank_pack: &InMemoryFhm2dExtraction,
    targets: &NewVoiceTargets,
    files: &VoicePackFiles<'_>,
) -> Result<(), String> {
    let vot_path = Path::new(&targets.vot_path);
    let kpkp_path = Path::new(&targets.kpkp_path);
    let bank_path = Path::new(&targets.bank_path);
    let vot_structure = structure_json(
        &targets.vot_hash_name,
        0,
        1,
        vot_pack_tree(),
        &[(vot_path, ".vot"), (kpkp_path, ".bin")],
    )?;
    if bank_pack.files.len() != 1 {
        return Err("the base bank pack does not hold exactly one file".to_string());
    }
    let bank_structure = structure_json(
        &targets.bank_hash_name,
        bank_pack.meta_header,
        bank_pack.unk_count,
        bank_pack.sub_file_structure.clone(),
        &[(bank_path, ".nus3bank")],
    )?;
    write_file(vot_path, files.vot)?;
    write_file(kpkp_path, files.lip_sync)?;
    write_file(
        Path::new(&targets.vot_structure_path),
        vot_structure.as_bytes(),
    )?;
    write_file(bank_path, files.bank)?;
    write_file(
        Path::new(&targets.bank_structure_path),
        bank_structure.as_bytes(),
    )?;
    Ok(())
}

/// Chosen bank pack id `CRC32("{STEM}_01_ST_01_bank")`; the frontend's
/// `bankPackageForStem` uses the same formula.
pub fn bank_package_for_stem(stem: &str) -> u32 {
    crc32_ieee(format!("{}_bank", pilot_voice_bank_name(stem)).as_bytes())
}

/// Every one of the 250 OB vot packs: one folder of two items, end mark 1.
fn vot_pack_tree() -> Vec<SubFileStructureEntry> {
    let item = |index: i32| SubFileStructureEntry::Item {
        unk1: "00000000".to_string(),
        file_index: index,
        unk2: "00000000".to_string(),
        unk2_1: 0,
        unk3: 0,
        unk4: 0,
        original_file_index: index,
        display_name: None,
    };
    vec![
        SubFileStructureEntry::Folder {
            unk1: "00000000".to_string(),
            folder_count: 2,
            unk2: "00000000".to_string(),
            unk2_1: 0,
            unk3: 0,
            unk4: 0,
            unk5: 0,
            unk6: 0,
        },
        item(0),
        item(1),
        SubFileStructureEntry::EndMark { end_mark_count: 1 },
    ]
}

/// Structure json for a one-folder pack. Item display names take the new file names.
fn structure_json(
    hash_name: &str,
    magic: u32,
    unk_count: u32,
    mut tree: Vec<SubFileStructureEntry>,
    files: &[(&Path, &str)],
) -> Result<String, String> {
    let folder = |path: &Path| {
        path.parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_string)
    };
    let first = files
        .first()
        .ok_or_else(|| format!("{hash_name}: pack has no files"))?;
    let folder_name = folder(first.0).ok_or_else(|| format!("{hash_name}: file has no folder"))?;
    let mut base_names = Vec::with_capacity(files.len());
    let mut sub_file_data = Vec::with_capacity(files.len());
    for (index, (path, file_type)) in files.iter().enumerate() {
        if folder(path).as_deref() != Some(folder_name.as_str()) {
            return Err(format!("{hash_name}: pack files are not in one folder"));
        }
        let leaf = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{hash_name}: file has no name"))?;
        let base = Path::new(leaf)
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or(leaf)
            .to_string();
        sub_file_data.push(json!({
            "index": index,
            "fileType": file_type,
            "fileIndex": index,
            "fileUrl": format!(".\\{folder_name}\\{leaf}"),
            "fileBaseName": base,
        }));
        base_names.push(base);
    }
    for entry in &mut tree {
        if let SubFileStructureEntry::Item {
            file_index,
            display_name,
            ..
        } = entry
        {
            let base = usize::try_from(*file_index)
                .ok()
                .and_then(|index| base_names.get(index))
                .ok_or_else(|| format!("{hash_name}: structure item {file_index} has no file"))?;
            if let Some(name) = display_name {
                *name = base.clone();
            }
        }
    }
    let value = json!({
        "Name": folder_name,
        "HashName": hash_name,
        "Magic": magic,
        "Fhm2dTotalCount": files.len(),
        "UnkCount": unk_count,
        "SubFileData": sub_file_data,
        "SubFileStructure": tree,
    });
    serde_json::to_string_pretty(&value)
        .map(|text| format!("{text}\n"))
        .map_err(|err| format!("Failed to encode structure json: {err}"))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
        }
    }
    backup_orig(path)?;
    fs::write(path, bytes).map_err(|err| format!("Failed to write {}: {err}", path.display()))
}

fn u32_at(bytes: &[u8], at: usize, what: &str) -> Result<u32, String> {
    at.checked_add(4)
        .and_then(|end| bytes.get(at..end))
        .map(|slice| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        .ok_or_else(|| format!("{what} at {at:#x} is past the end"))
}

fn to_u32(value: usize, what: &str) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| format!("{what} {value} does not fit in u32"))
}
