// EXVS Mod Project by kjjkjjzyayufqza. In-repository use follows AGENTS.md,
// ACCEPTABLE_USE.md and the PolyForm Shield license. Preserve this identity.

//! Byte codec and native data model for OB pilot voice order tables.
//! Extracted mechanically from voice_order_table; wire behavior is unchanged.

use crate::format::raw_path_id::crc32_ieee;
use serde::{Deserialize, Serialize};

pub const VOT_VERSION: u32 = 1;
const HEADER_SIZE: usize = 0x20;
const TABLE_HEADER_SIZE: usize = 0x10;
const SITUATION_ROW_SIZE: usize = 0x38;
const SITUATION_CUE_SIZE: usize = 8;
const DIALOGUE_ROW_SIZE: usize = 0x28;
const DIALOGUE_LINE_SIZE: usize = 0x10;
const DEFERRED_ROW_SIZE: usize = 0x10;

/// Condition on a row, checked by OB `0x1405DE080` against the speaking unit
/// (situations, dialogue `own`) or the partner unit (dialogue `partner*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConditionKind {
    /// 0: always passes.
    Always,
    /// 1: the unit id is in the group named by `key`.
    UnitGroup,
    /// 2: the voice key is in the group named by `key`.
    VoiceGroup,
    /// 3: the unit id and voice key pair is in the group named by `key`.
    Pair,
    /// 4: the unit id equals `key` (for example 10005001).
    Unit,
    /// 5: the voice key equals `key`, `CRC32("VO_0010_P04_0")`.
    Voice,
}

impl ConditionKind {
    pub fn from_raw(raw: u32) -> Result<Self, String> {
        Ok(match raw {
            0 => Self::Always,
            1 => Self::UnitGroup,
            2 => Self::VoiceGroup,
            3 => Self::Pair,
            4 => Self::Unit,
            5 => Self::Voice,
            other => return Err(format!("condition kind {other} is not 0..=5")),
        })
    }

    pub fn raw(self) -> u32 {
        match self {
            Self::Always => 0,
            Self::UnitGroup => 1,
            Self::VoiceGroup => 2,
            Self::Pair => 3,
            Self::Unit => 4,
            Self::Voice => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceCondition {
    pub kind: ConditionKind,
    pub key: u32,
}

impl VoiceCondition {
    pub const ALWAYS: Self = Self {
        kind: ConditionKind::Always,
        key: 0,
    };
}

/// Who hears a situation line, read by OB `0x1405FF080`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HearFlags {
    /// `+0x1C`: the local player when the speaking unit is theirs.
    pub own: bool,
    /// `+0x20`: the local player when the speaking unit is on their team.
    pub team: bool,
    /// `+0x24`: every player.
    pub all: bool,
    /// `+0x28`: the local player when their unit is the one the line is about.
    pub target: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SituationCue {
    /// `CRC32(uppercase cue name)` of a cue in this pilot's bank.
    pub cue_id: u32,
    /// Non-zero: the engine queues this cue and reads its deferred-cue value.
    pub defer: u32,
}

/// One `0x38` situation row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Situation {
    pub situation_id: u32,
    /// `+0x04` kind, `+0x08` key, checked against the speaking unit.
    pub condition: VoiceCondition,
    /// `+0x0C`: percent chance when the speaking unit is the local player's.
    pub player_chance: u32,
    /// `+0x10`: percent chance for every other unit.
    pub other_chance: u32,
    /// `+0x14`: 100..=950 in OB; the reader was not traced.
    pub param14: u32,
    /// `+0x18`: 0 or 1; the reader was not traced.
    pub flag18: bool,
    pub hear: HearFlags,
    /// `+0x2C`: 0 or 1, set on 93% of OB rows. Read with the battle-state check
    /// in OB `0x1405FF080`.
    pub flag2c: bool,
    pub cues: Vec<SituationCue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Speaker {
    /// 0: one OB line has no speaker.
    Unset,
    /// 1: the pilot whose `.vot` this is.
    Own,
    /// 2: the partner pilot; the cue id names a cue in the partner's bank.
    Partner,
}

impl Speaker {
    pub fn from_raw(raw: u32) -> Result<Self, String> {
        Ok(match raw {
            0 => Self::Unset,
            1 => Self::Own,
            2 => Self::Partner,
            other => return Err(format!("speaker {other} is not 0..=2")),
        })
    }

    pub fn raw(self) -> u32 {
        match self {
            Self::Unset => 0,
            Self::Own => 1,
            Self::Partner => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DialogueLine {
    pub cue_id: u32,
    /// `+0x04`: 0 in every OB line.
    pub param04: u32,
    pub speaker: Speaker,
    /// `+0x0C`: 0 in every OB line.
    pub param0c: u32,
}

/// One `0x28` dialogue row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dialogue {
    pub situation_id: u32,
    /// `+0x04` / `+0x08`, checked against the speaking unit.
    pub own: VoiceCondition,
    /// `+0x0C` / `+0x10`, checked against the partner unit.
    pub partner: VoiceCondition,
    /// `+0x14` / `+0x18`, also checked against the partner unit.
    pub partner_extra: VoiceCondition,
    /// `+0x1C`: 0 or 1, copied into the two-line request; the reader was not traced.
    pub flag1c: bool,
    /// One line, or a two-line exchange.
    pub lines: Vec<DialogueLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeferredCue {
    pub cue_id: u32,
    /// 3 in every OB row.
    pub value: u32,
    /// `+0x08`: 0 in every OB row.
    pub param08: u32,
    /// `+0x0C`: 0 in every OB row.
    pub param0c: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOrderTable {
    pub self_id: u32,
    pub situations: Vec<Situation>,
    pub dialogues: Vec<Dialogue>,
    pub deferred_cues: Vec<DeferredCue>,
}

pub fn cue_id_for_name(name: &str) -> u32 {
    crc32_ieee(name.trim().to_uppercase().as_bytes())
}

/// `CRC32("{STEM}_vot")`. This is a chosen pack id, not a restored vanilla id.
pub fn vot_package_for_stem(stem: &str) -> u32 {
    crc32_ieee(format!("{}_vot", stem.trim().to_uppercase()).as_bytes())
}

/// File name without the extension: `{lowercase stem}_01`.
pub fn voice_order_self_name(stem: &str) -> String {
    format!("{}_01", stem.trim().to_lowercase())
}

/// `selfId`: CRC32 of the lowercase file stem, `vo_0001_p01_0_01`.
pub fn voice_order_self_id(self_name: &str) -> u32 {
    crc32_ieee(self_name.trim().to_lowercase().as_bytes())
}

pub fn parse_bytes(data: &[u8]) -> Result<VoiceOrderTable, String> {
    let version = u32_at(data, 0x00)?;
    if version != VOT_VERSION {
        return Err(format!(
            "voice order table version {version} != {VOT_VERSION}"
        ));
    }
    expect_zero(data, 0x14, 12, "header")?;
    Ok(VoiceOrderTable {
        self_id: u32_at(data, 0x04)?,
        situations: parse_situations(data, u32_at(data, 0x08)? as usize)?,
        dialogues: parse_dialogues(data, u32_at(data, 0x0C)? as usize)?,
        deferred_cues: parse_deferred(data, u32_at(data, 0x10)? as usize)?,
    })
}

/// A `.vot` from PS4 Gundam Versus: the same canonical layout, but `version`
/// is 0 or 1 and there is no deferred-cue table (`+0x10 == 0`). The table is
/// returned with no deferred cues; [`build_bytes`] then writes an OB file.
///
/// The file must be exactly what the canonical writer lays out for it, so no
/// byte of it is lost: the rebuilt OB file equals the input except the
/// version word, the deferred-table offset and the empty deferred table at
/// the end.
pub fn parse_legacy_bytes(data: &[u8]) -> Result<VoiceOrderTable, String> {
    let version = u32_at(data, 0x00)?;
    if version > VOT_VERSION {
        return Err(format!("legacy voice order table version {version} is not 0 or 1"));
    }
    if u32_at(data, 0x10)? != 0 {
        return Err("legacy voice order table has a deferred-cue table".to_string());
    }
    expect_zero(data, 0x14, 12, "header")?;
    let table = VoiceOrderTable {
        self_id: u32_at(data, 0x04)?,
        situations: parse_situations(data, u32_at(data, 0x08)? as usize)?,
        dialogues: parse_dialogues(data, u32_at(data, 0x0C)? as usize)?,
        deferred_cues: Vec::new(),
    };
    let rebuilt = build_bytes(&table)?;
    let same_layout = rebuilt.len() == data.len() + TABLE_HEADER_SIZE
        && rebuilt[0x04..0x10] == data[0x04..0x10]
        && rebuilt[0x14..data.len()] == data[0x14..];
    if !same_layout {
        return Err("legacy voice order table is not in the canonical layout".to_string());
    }
    Ok(table)
}

fn table_count(data: &[u8], at: usize, table: &str) -> Result<usize, String> {
    let count = u32_at(data, at)? as usize;
    expect_zero(data, at + 4, 12, table)?;
    Ok(count)
}

fn list_at(data: &[u8], at: usize, count: usize, size: usize, what: &str) -> Result<usize, String> {
    let end = count
        .checked_mul(size)
        .and_then(|bytes| at.checked_add(bytes))
        .ok_or_else(|| format!("{what} overflows"))?;
    if end > data.len() {
        return Err(format!("{what} at {at:#x} runs past the file"));
    }
    Ok(at)
}

fn condition_at(data: &[u8], at: usize) -> Result<VoiceCondition, String> {
    Ok(VoiceCondition {
        kind: ConditionKind::from_raw(u32_at(data, at)?)?,
        key: u32_at(data, at + 4)?,
    })
}

fn parse_situations(data: &[u8], table: usize) -> Result<Vec<Situation>, String> {
    let count = table_count(data, table, "situation table")?;
    let rows = list_at(
        data,
        table + TABLE_HEADER_SIZE,
        count,
        SITUATION_ROW_SIZE,
        "situation rows",
    )?;
    let mut situations = Vec::with_capacity(count);
    for index in 0..count {
        let row = rows + index * SITUATION_ROW_SIZE;
        let what = |field: &str| format!("situation {index} {field}");
        let cue_count = u32_at(data, row + 0x30)? as usize;
        let cues_at = list_at(
            data,
            u32_at(data, row + 0x34)? as usize,
            cue_count,
            SITUATION_CUE_SIZE,
            &what("cue list"),
        )?;
        let mut cues = Vec::with_capacity(cue_count);
        for cue in 0..cue_count {
            let at = cues_at + cue * SITUATION_CUE_SIZE;
            cues.push(SituationCue {
                cue_id: u32_at(data, at)?,
                defer: u32_at(data, at + 4)?,
            });
        }
        situations.push(Situation {
            situation_id: u32_at(data, row)?,
            condition: condition_at(data, row + 0x04)
                .map_err(|err| format!("{}: {err}", what("condition")))?,
            player_chance: u32_at(data, row + 0x0C)?,
            other_chance: u32_at(data, row + 0x10)?,
            param14: u32_at(data, row + 0x14)?,
            flag18: flag_at(data, row + 0x18, &what("flag18"))?,
            hear: HearFlags {
                own: flag_at(data, row + 0x1C, &what("hear own"))?,
                team: flag_at(data, row + 0x20, &what("hear team"))?,
                all: flag_at(data, row + 0x24, &what("hear all"))?,
                target: flag_at(data, row + 0x28, &what("hear target"))?,
            },
            flag2c: flag_at(data, row + 0x2C, &what("flag2c"))?,
            cues,
        });
    }
    Ok(situations)
}

fn parse_dialogues(data: &[u8], table: usize) -> Result<Vec<Dialogue>, String> {
    let count = table_count(data, table, "dialogue table")?;
    let rows = list_at(
        data,
        table + TABLE_HEADER_SIZE,
        count,
        DIALOGUE_ROW_SIZE,
        "dialogue rows",
    )?;
    let mut dialogues = Vec::with_capacity(count);
    for index in 0..count {
        let row = rows + index * DIALOGUE_ROW_SIZE;
        let what = |field: &str| format!("dialogue {index} {field}");
        let line_count = u32_at(data, row + 0x20)? as usize;
        let lines_at = list_at(
            data,
            u32_at(data, row + 0x24)? as usize,
            line_count,
            DIALOGUE_LINE_SIZE,
            &what("line list"),
        )?;
        let mut lines = Vec::with_capacity(line_count);
        for line in 0..line_count {
            let at = lines_at + line * DIALOGUE_LINE_SIZE;
            lines.push(DialogueLine {
                cue_id: u32_at(data, at)?,
                param04: u32_at(data, at + 4)?,
                speaker: Speaker::from_raw(u32_at(data, at + 8)?)
                    .map_err(|err| format!("{}: {err}", what("line")))?,
                param0c: u32_at(data, at + 12)?,
            });
        }
        let dialogue = Dialogue {
            situation_id: u32_at(data, row)?,
            own: condition_at(data, row + 0x04)
                .map_err(|err| format!("{}: {err}", what("own condition")))?,
            partner: condition_at(data, row + 0x0C)
                .map_err(|err| format!("{}: {err}", what("partner condition")))?,
            partner_extra: condition_at(data, row + 0x14)
                .map_err(|err| format!("{}: {err}", what("partner extra condition")))?,
            flag1c: flag_at(data, row + 0x1C, &what("flag1c"))?,
            lines,
        };
        check_dialogue(&dialogue, index)?;
        dialogues.push(dialogue);
    }
    Ok(dialogues)
}

fn parse_deferred(data: &[u8], table: usize) -> Result<Vec<DeferredCue>, String> {
    let count = table_count(data, table, "deferred-cue table")?;
    let rows = list_at(
        data,
        table + TABLE_HEADER_SIZE,
        count,
        DEFERRED_ROW_SIZE,
        "deferred-cue rows",
    )?;
    (0..count)
        .map(|index| {
            let at = rows + index * DEFERRED_ROW_SIZE;
            Ok(DeferredCue {
                cue_id: u32_at(data, at)?,
                value: u32_at(data, at + 4)?,
                param08: u32_at(data, at + 8)?,
                param0c: u32_at(data, at + 12)?,
            })
        })
        .collect()
}

/// The engine reads the first line, or the first two as an exchange.
fn check_dialogue(dialogue: &Dialogue, index: usize) -> Result<(), String> {
    if dialogue.lines.is_empty() || dialogue.lines.len() > 2 {
        return Err(format!(
            "dialogue {index} has {} lines; the engine plays one line or a two-line exchange",
            dialogue.lines.len()
        ));
    }
    Ok(())
}

/// Canonical layout: header, then each table followed by its lists.
pub fn build_bytes(table: &VoiceOrderTable) -> Result<Vec<u8>, String> {
    for (index, dialogue) in table.dialogues.iter().enumerate() {
        check_dialogue(dialogue, index)?;
    }
    let mut out = vec![0u8; HEADER_SIZE];
    put_u32(&mut out, 0x00, VOT_VERSION);
    put_u32(&mut out, 0x04, table.self_id);

    let situations_at = out.len();
    push_table_header(&mut out, table.situations.len())?;
    let rows = out.len();
    out.resize(rows + table.situations.len() * SITUATION_ROW_SIZE, 0);
    for (index, situation) in table.situations.iter().enumerate() {
        let row = rows + index * SITUATION_ROW_SIZE;
        let cues_at = to_u32(out.len())?;
        for cue in &situation.cues {
            push_u32(&mut out, cue.cue_id);
            push_u32(&mut out, cue.defer);
        }
        let words = [
            situation.situation_id,
            situation.condition.kind.raw(),
            situation.condition.key,
            situation.player_chance,
            situation.other_chance,
            situation.param14,
            u32::from(situation.flag18),
            u32::from(situation.hear.own),
            u32::from(situation.hear.team),
            u32::from(situation.hear.all),
            u32::from(situation.hear.target),
            u32::from(situation.flag2c),
            to_u32(situation.cues.len())?,
            cues_at,
        ];
        put_words(&mut out, row, &words);
    }

    let dialogues_at = out.len();
    push_table_header(&mut out, table.dialogues.len())?;
    let rows = out.len();
    out.resize(rows + table.dialogues.len() * DIALOGUE_ROW_SIZE, 0);
    for (index, dialogue) in table.dialogues.iter().enumerate() {
        let row = rows + index * DIALOGUE_ROW_SIZE;
        let lines_at = to_u32(out.len())?;
        for line in &dialogue.lines {
            push_u32(&mut out, line.cue_id);
            push_u32(&mut out, line.param04);
            push_u32(&mut out, line.speaker.raw());
            push_u32(&mut out, line.param0c);
        }
        let words = [
            dialogue.situation_id,
            dialogue.own.kind.raw(),
            dialogue.own.key,
            dialogue.partner.kind.raw(),
            dialogue.partner.key,
            dialogue.partner_extra.kind.raw(),
            dialogue.partner_extra.key,
            u32::from(dialogue.flag1c),
            to_u32(dialogue.lines.len())?,
            lines_at,
        ];
        put_words(&mut out, row, &words);
    }

    let deferred_at = out.len();
    push_table_header(&mut out, table.deferred_cues.len())?;
    for row in &table.deferred_cues {
        push_u32(&mut out, row.cue_id);
        push_u32(&mut out, row.value);
        push_u32(&mut out, row.param08);
        push_u32(&mut out, row.param0c);
    }

    put_u32(&mut out, 0x08, to_u32(situations_at)?);
    put_u32(&mut out, 0x0C, to_u32(dialogues_at)?);
    put_u32(&mut out, 0x10, to_u32(deferred_at)?);
    Ok(out)
}

/// Version 1 with the situation table at 0x20. A `KPKP` file never matches.
pub fn is_voice_order_table(data: &[u8]) -> bool {
    matches!(
        (u32_at(data, 0), u32_at(data, 8)),
        (Ok(VOT_VERSION), Ok(0x20))
    )
}

fn push_table_header(out: &mut Vec<u8>, count: usize) -> Result<(), String> {
    push_u32(out, to_u32(count)?);
    out.extend([0u8; TABLE_HEADER_SIZE - 4]);
    Ok(())
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn put_words(out: &mut [u8], at: usize, words: &[u32]) {
    for (index, word) in words.iter().enumerate() {
        put_u32(out, at + index * 4, *word);
    }
}

fn put_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn to_u32(value: usize) -> Result<u32, String> {
    u32::try_from(value)
        .map_err(|_| format!("voice order table offset {value} does not fit in u32"))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    offset
        .checked_add(4)
        .and_then(|end| data.get(offset..end))
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| format!("voice order table read past the end at {offset:#x}"))
}

fn flag_at(data: &[u8], offset: usize, what: &str) -> Result<bool, String> {
    match u32_at(data, offset)? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(format!("{what} is {other}, not 0 or 1")),
    }
}

fn expect_zero(data: &[u8], offset: usize, len: usize, what: &str) -> Result<(), String> {
    let bytes = offset
        .checked_add(len)
        .and_then(|end| data.get(offset..end))
        .ok_or_else(|| format!("{what} runs past the file"))?;
    if bytes.iter().any(|byte| *byte != 0) {
        return Err(format!("{what} reserved bytes at {offset:#x} are not zero"));
    }
    Ok(())
}
