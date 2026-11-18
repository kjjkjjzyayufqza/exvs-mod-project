//! Readable JSON for a pilot `.vot`, and the built-in situation template a new
//! voice is generated from.
//!
//! The readable form keeps every field of [`VoiceOrderTable`], so `.vot` ->
//! JSON -> `.vot` rebuilds the same bytes. Ids print as `0x%08X`. A cue id
//! prints as its cue name when a bank name list knows it, a voice key as its
//! `VO_` stem, and a unit id as a decimal number. On the way back, a name is
//! hashed the way the engine hashes it.
//!
//! The template is a `.vot` without cue names: each situation lists cue name
//! suffixes, the part after `vo_<work>_<pilot>_`. It was derived from every OB
//! pilot voice (see [`derive_template`]) and ships as
//! `pilot_voice_vot_template.json`, so a new voice's `.vot` needs no game file.

use crate::format::pilot_voice_resource::stem_for_voice_key;
use crate::format::voice_order_binary::{
    cue_id_for_name, voice_order_self_id, voice_order_self_name, ConditionKind, DeferredCue,
    Dialogue, DialogueLine, HearFlags, Situation, SituationCue, Speaker, VoiceCondition,
    VoiceOrderTable,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const VOT_JSON_FORMAT: &str = "exvs2.vot";
pub const VOT_TEMPLATE_FORMAT: &str = "exvs2.vot.template";
const BUILTIN_TEMPLATE: &str = include_str!("pilot_voice_vot_template.json");

/// Splits `VO_<digits>_<letter><digits>_<suffix>` (upper-case) into its work and
/// pilot prefix and the suffix. Every live OB pilot-voice cue name has this
/// shape; 31 banks mix two to four prefixes, so the prefix is read per name.
pub fn split_cue_name(upper: &str) -> Option<(&str, &str)> {
    let bytes = upper.as_bytes();
    let digits_from = |at: usize| {
        bytes[at.min(bytes.len())..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    if !upper.starts_with("VO_") {
        return None;
    }
    let mut at = 3;
    let work = digits_from(at);
    at += work;
    if work == 0
        || bytes.get(at) != Some(&b'_')
        || !bytes.get(at + 1).is_some_and(u8::is_ascii_alphabetic)
    {
        return None;
    }
    at += 2;
    let pilot = digits_from(at);
    at += pilot;
    if pilot == 0 || bytes.get(at) != Some(&b'_') || at + 1 >= bytes.len() {
        return None;
    }
    Some((&upper[..=at], &upper[at + 1..]))
}

pub fn format_id(value: u32) -> String {
    format!("0x{value:08X}")
}

fn parse_id(text: &str, what: &str) -> Result<u32, String> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .filter(|digits| !digits.is_empty() && digits.len() <= 8)
        .ok_or_else(|| format!("{what} {text:?} is not 0x followed by 1 to 8 hex digits"))?;
    u32::from_str_radix(digits, 16).map_err(|_| format!("{what} {text:?} is not hex"))
}

fn is_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// A cue reference: a cue name, hashed like the engine, or a raw `0x` id.
fn parse_cue(text: &str, what: &str) -> Result<u32, String> {
    if text.starts_with("0x") || text.starts_with("0X") {
        return parse_id(text, what);
    }
    if !is_name(text) {
        return Err(format!("{what} {text:?} is neither a cue name nor a 0x id"));
    }
    Ok(cue_id_for_name(text))
}

/// Cue names that a readable `.vot` prints in place of their ids.
#[derive(Debug, Clone, Default)]
pub struct CueNameBook {
    by_id: HashMap<u32, String>,
}

impl CueNameBook {
    /// The first name of a repeated id wins.
    pub fn new<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut by_id = HashMap::new();
        for name in names {
            let name = name.as_ref().trim();
            if is_name(name) {
                by_id
                    .entry(cue_id_for_name(name))
                    .or_insert_with(|| name.to_string());
            }
        }
        Self { by_id }
    }

    fn cue(&self, id: u32) -> String {
        self.by_id
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format_id(id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ReadableCondition {
    Always,
    UnitGroup {
        group: String,
    },
    VoiceGroup {
        group: String,
    },
    Pair {
        group: String,
    },
    /// Decimal unit id, as `character_list` writes it.
    Unit {
        unit: u32,
    },
    /// `VO_0010_P04_0`, or `0x` when the key is not a known stem.
    Voice {
        voice: String,
    },
}

fn always() -> ReadableCondition {
    ReadableCondition::Always
}

fn is_always(condition: &ReadableCondition) -> bool {
    *condition == ReadableCondition::Always
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

impl ReadableCondition {
    fn from_condition(
        condition: VoiceCondition,
        voice_names: &dyn Fn(u32) -> Option<String>,
    ) -> Self {
        let group = format_id(condition.key);
        match condition.kind {
            ConditionKind::Always => Self::Always,
            ConditionKind::UnitGroup => Self::UnitGroup { group },
            ConditionKind::VoiceGroup => Self::VoiceGroup { group },
            ConditionKind::Pair => Self::Pair { group },
            ConditionKind::Unit => Self::Unit {
                unit: condition.key,
            },
            ConditionKind::Voice => Self::Voice {
                voice: voice_names(condition.key)
                    .filter(|name| {
                        parse_voice(name, "voice").is_ok_and(|key| key == condition.key)
                    })
                    .unwrap_or(group),
            },
        }
    }

    fn to_condition(&self, what: &str) -> Result<VoiceCondition, String> {
        let (kind, key) = match self {
            Self::Always => (ConditionKind::Always, 0),
            Self::UnitGroup { group } => (ConditionKind::UnitGroup, parse_id(group, what)?),
            Self::VoiceGroup { group } => (ConditionKind::VoiceGroup, parse_id(group, what)?),
            Self::Pair { group } => (ConditionKind::Pair, parse_id(group, what)?),
            Self::Unit { unit } => (ConditionKind::Unit, *unit),
            Self::Voice { voice } => (ConditionKind::Voice, parse_voice(voice, what)?),
        };
        Ok(VoiceCondition { kind, key })
    }
}

/// A voice key is `CRC32` of the upper-case stem, like `vrtbl` `voiceKey`.
fn parse_voice(text: &str, what: &str) -> Result<u32, String> {
    if text.starts_with("0x") || text.starts_with("0X") {
        return parse_id(text, what);
    }
    if !is_name(text) {
        return Err(format!(
            "{what} {text:?} is neither a voice stem nor a 0x key"
        ));
    }
    Ok(crate::format::raw_path_id::crc32_ieee(
        text.to_uppercase().as_bytes(),
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableChance {
    /// Percent, when the speaking unit is the local player's.
    pub player: u32,
    /// Percent, for every other unit.
    pub other: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeferredCueRef {
    pub cue: String,
    pub defer: u32,
}

/// A situation cue: a cue name or `0x` id, or that with a non-zero `defer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ReadableCue {
    Plain(String),
    Deferred(DeferredCueRef),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableSituation {
    pub situation: String,
    #[serde(default = "always", skip_serializing_if = "is_always")]
    pub condition: ReadableCondition,
    pub chance: ReadableChance,
    pub param14: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flag18: bool,
    pub hear: HearFlags,
    #[serde(rename = "flag2C")]
    pub flag2c: bool,
    pub cues: Vec<ReadableCue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableLine {
    pub cue: String,
    pub speaker: Speaker,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub param04: u32,
    #[serde(rename = "param0C", default, skip_serializing_if = "is_zero")]
    pub param0c: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableDialogue {
    pub situation: String,
    #[serde(default = "always", skip_serializing_if = "is_always")]
    pub own: ReadableCondition,
    pub partner: ReadableCondition,
    #[serde(default = "always", skip_serializing_if = "is_always")]
    pub partner_extra: ReadableCondition,
    #[serde(rename = "flag1C", default, skip_serializing_if = "is_false")]
    pub flag1c: bool,
    pub lines: Vec<ReadableLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableDeferredCue {
    pub cue: String,
    pub value: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub param08: u32,
    #[serde(rename = "param0C", default, skip_serializing_if = "is_zero")]
    pub param0c: u32,
}

/// The readable `.vot`. `name` is the file stem; `selfId` is its CRC32. Either
/// one is enough on import, and both must agree when both are given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableVot {
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_id: Option<String>,
    pub situations: Vec<ReadableSituation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dialogues: Vec<ReadableDialogue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deferred_cues: Vec<ReadableDeferredCue>,
}

/// `self_name` is printed only when its CRC32 is the table's `selfId`.
pub fn to_readable(
    table: &VoiceOrderTable,
    names: &CueNameBook,
    self_name: Option<&str>,
) -> Result<ReadableVot, String> {
    to_readable_with_voice_name_resolver(table, names, self_name, &|key| {
        stem_for_voice_key(key).map(str::to_string)
    })
}

/// Use only supplied voice names without initializing the global stem catalog.
/// Missing or mismatched names retain the exact hexadecimal voice key.
/// The default [`to_readable`] keeps its existing global-name behavior.
pub fn to_readable_with_voice_name_resolver(
    table: &VoiceOrderTable,
    names: &CueNameBook,
    self_name: Option<&str>,
    voice_names: &dyn Fn(u32) -> Option<String>,
) -> Result<ReadableVot, String> {
    if let Some(name) = self_name {
        if voice_order_self_id(name) != table.self_id {
            return Err(format!(
                "name {name} does not hash to selfId {}",
                format_id(table.self_id)
            ));
        }
    }
    Ok(ReadableVot {
        format: VOT_JSON_FORMAT.to_string(),
        name: self_name.map(|name| name.trim().to_lowercase()),
        self_id: Some(format_id(table.self_id)),
        situations: table
            .situations
            .iter()
            .map(|situation| ReadableSituation {
                situation: format_id(situation.situation_id),
                condition: ReadableCondition::from_condition(situation.condition, voice_names),
                chance: ReadableChance {
                    player: situation.player_chance,
                    other: situation.other_chance,
                },
                param14: situation.param14,
                flag18: situation.flag18,
                hear: situation.hear,
                flag2c: situation.flag2c,
                cues: situation
                    .cues
                    .iter()
                    .map(|cue| {
                        let name = names.cue(cue.cue_id);
                        if cue.defer == 0 {
                            ReadableCue::Plain(name)
                        } else {
                            ReadableCue::Deferred(DeferredCueRef {
                                cue: name,
                                defer: cue.defer,
                            })
                        }
                    })
                    .collect(),
            })
            .collect(),
        dialogues: table
            .dialogues
            .iter()
            .map(|dialogue| ReadableDialogue {
                situation: format_id(dialogue.situation_id),
                own: ReadableCondition::from_condition(dialogue.own, voice_names),
                partner: ReadableCondition::from_condition(dialogue.partner, voice_names),
                partner_extra: ReadableCondition::from_condition(dialogue.partner_extra, voice_names),
                flag1c: dialogue.flag1c,
                lines: dialogue
                    .lines
                    .iter()
                    .map(|line| ReadableLine {
                        cue: names.cue(line.cue_id),
                        speaker: line.speaker,
                        param04: line.param04,
                        param0c: line.param0c,
                    })
                    .collect(),
            })
            .collect(),
        deferred_cues: table
            .deferred_cues
            .iter()
            .map(|row| ReadableDeferredCue {
                cue: names.cue(row.cue_id),
                value: row.value,
                param08: row.param08,
                param0c: row.param0c,
            })
            .collect(),
    })
}

pub fn from_readable(readable: &ReadableVot) -> Result<VoiceOrderTable, String> {
    if readable.format != VOT_JSON_FORMAT {
        return Err(format!(
            "format is {:?}, not {VOT_JSON_FORMAT:?}",
            readable.format
        ));
    }
    let from_name = readable
        .name
        .as_deref()
        .map(|name| {
            if is_name(name) {
                Ok(voice_order_self_id(name))
            } else {
                Err(format!("name {name:?} is not a file stem"))
            }
        })
        .transpose()?;
    let from_id = readable
        .self_id
        .as_deref()
        .map(|id| parse_id(id, "selfId"))
        .transpose()?;
    let self_id = match (from_name, from_id) {
        (Some(name), Some(id)) if name != id => {
            return Err(format!(
                "name hashes to {} but selfId is {}",
                format_id(name),
                format_id(id)
            ))
        }
        (Some(id), _) | (None, Some(id)) => id,
        (None, None) => return Err("give name or selfId".to_string()),
    };
    let situations = readable
        .situations
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let what = |field: &str| format!("situation {index} {field}");
            Ok(Situation {
                situation_id: parse_id(&row.situation, &what("id"))?,
                condition: row.condition.to_condition(&what("condition"))?,
                player_chance: row.chance.player,
                other_chance: row.chance.other,
                param14: row.param14,
                flag18: row.flag18,
                hear: row.hear,
                flag2c: row.flag2c,
                cues: row
                    .cues
                    .iter()
                    .map(|cue| match cue {
                        ReadableCue::Plain(name) => Ok(SituationCue {
                            cue_id: parse_cue(name, &what("cue"))?,
                            defer: 0,
                        }),
                        ReadableCue::Deferred(cue) => Ok(SituationCue {
                            cue_id: parse_cue(&cue.cue, &what("cue"))?,
                            defer: cue.defer,
                        }),
                    })
                    .collect::<Result<_, String>>()?,
            })
        })
        .collect::<Result<_, String>>()?;
    let dialogues = readable
        .dialogues
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let what = |field: &str| format!("dialogue {index} {field}");
            Ok(Dialogue {
                situation_id: parse_id(&row.situation, &what("id"))?,
                own: row.own.to_condition(&what("own"))?,
                partner: row.partner.to_condition(&what("partner"))?,
                partner_extra: row.partner_extra.to_condition(&what("partnerExtra"))?,
                flag1c: row.flag1c,
                lines: row
                    .lines
                    .iter()
                    .map(|line| {
                        Ok(DialogueLine {
                            cue_id: parse_cue(&line.cue, &what("line cue"))?,
                            param04: line.param04,
                            speaker: line.speaker,
                            param0c: line.param0c,
                        })
                    })
                    .collect::<Result<_, String>>()?,
            })
        })
        .collect::<Result<_, String>>()?;
    let deferred_cues = readable
        .deferred_cues
        .iter()
        .enumerate()
        .map(|(index, row)| {
            Ok(DeferredCue {
                cue_id: parse_cue(&row.cue, &format!("deferred cue {index}"))?,
                value: row.value,
                param08: row.param08,
                param0c: row.param0c,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(VoiceOrderTable {
        self_id,
        situations,
        dialogues,
        deferred_cues,
    })
}

pub fn vot_to_json_text(
    table: &VoiceOrderTable,
    names: &CueNameBook,
    self_name: Option<&str>,
) -> Result<String, String> {
    let readable = to_readable(table, names, self_name)?;
    serde_json::to_string_pretty(&readable)
        .map(|text| format!("{text}\n"))
        .map_err(|err| format!("Failed to encode .vot JSON: {err}"))
}

pub fn vot_from_json_text(text: &str) -> Result<VoiceOrderTable, String> {
    let readable: ReadableVot =
        serde_json::from_str(text).map_err(|err| format!("Invalid .vot JSON: {err}"))?;
    from_readable(&readable)
}

/// Export the existing readable schema using only caller-supplied voice names.
pub fn vot_to_json_text_with_voice_name_resolver(
    table: &VoiceOrderTable,
    names: &CueNameBook,
    self_name: Option<&str>,
    voice_names: &dyn Fn(u32) -> Option<String>,
) -> Result<String, String> {
    let readable = to_readable_with_voice_name_resolver(table, names, self_name, voice_names)?;
    serde_json::to_string_pretty(&readable)
        .map(|text| format!("{text}\n"))
        .map_err(|err| format!("Failed to encode .vot JSON: {err}"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeferredSuffix {
    pub suffix: String,
    pub defer: u32,
}

/// A template cue: the suffix after `vo_<work>_<pilot>_`, lower-case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TemplateCue {
    Suffix(String),
    Deferred(DeferredSuffix),
}

impl TemplateCue {
    fn suffix(&self) -> &str {
        match self {
            Self::Suffix(suffix) => suffix,
            Self::Deferred(cue) => &cue.suffix,
        }
    }

    fn defer(&self) -> u32 {
        match self {
            Self::Suffix(_) => 0,
            Self::Deferred(cue) => cue.defer,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateSituation {
    pub situation: String,
    pub chance: ReadableChance,
    pub param14: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub flag18: bool,
    pub hear: HearFlags,
    #[serde(rename = "flag2C")]
    pub flag2c: bool,
    pub cues: Vec<TemplateCue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateSource {
    pub voices: usize,
    pub rule: String,
}

/// Situation rows without conditions, cues as suffixes. No dialogues and no
/// deferred cues: those name particular partner pilots and recordings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VotTemplate {
    pub format: String,
    pub derived_from: TemplateSource,
    pub situations: Vec<TemplateSituation>,
}

pub fn parse_template(text: &str) -> Result<VotTemplate, String> {
    let template: VotTemplate =
        serde_json::from_str(text).map_err(|err| format!("Invalid .vot template: {err}"))?;
    if template.format != VOT_TEMPLATE_FORMAT {
        return Err(format!(
            "template format is {:?}, not {VOT_TEMPLATE_FORMAT:?}",
            template.format
        ));
    }
    let mut ids = HashSet::new();
    for (index, situation) in template.situations.iter().enumerate() {
        let id = parse_id(&situation.situation, &format!("template situation {index}"))?;
        if !ids.insert(id) {
            return Err(format!(
                "template situation {} appears twice",
                situation.situation
            ));
        }
        let mut suffixes = HashSet::new();
        for cue in &situation.cues {
            let suffix = cue.suffix();
            if !is_name(suffix) || suffix != suffix.to_lowercase() {
                return Err(format!(
                    "template situation {} suffix {suffix:?} is not a lower-case cue suffix",
                    situation.situation
                ));
            }
            if !suffixes.insert(suffix) {
                return Err(format!(
                    "template situation {} lists {suffix} twice",
                    situation.situation
                ));
            }
        }
    }
    Ok(template)
}

/// `pilot_voice_vot_template.json`, parsed once.
pub fn builtin_vot_template() -> Result<&'static VotTemplate, String> {
    static TEMPLATE: OnceLock<Result<VotTemplate, String>> = OnceLock::new();
    TEMPLATE
        .get_or_init(|| parse_template(BUILTIN_TEMPLATE))
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituationCues {
    pub situation_id: u32,
    /// Audio cue names this situation plays.
    pub cues: Vec<String>,
}

pub struct TemplateVot {
    pub table: VoiceOrderTable,
    pub situations: Vec<SituationCues>,
}

/// The template's situations with each suffix replaced by the audio cue that
/// has it. A situation whose suffixes the audio lacks stays with no cue, as
/// vanilla tables keep them.
pub fn instantiate_template(
    template: &VotTemplate,
    audio_cue_names: &[String],
    stem: &str,
) -> Result<TemplateVot, String> {
    let mut by_suffix: HashMap<String, &str> = HashMap::new();
    for name in audio_cue_names {
        let upper = name.to_uppercase();
        if let Some((_, suffix)) = split_cue_name(&upper) {
            by_suffix.entry(suffix.to_string()).or_insert(name.as_str());
        }
    }
    let mut table = VoiceOrderTable {
        self_id: voice_order_self_id(&voice_order_self_name(stem)),
        situations: Vec::with_capacity(template.situations.len()),
        dialogues: Vec::new(),
        deferred_cues: Vec::new(),
    };
    let mut situations = Vec::with_capacity(template.situations.len());
    for row in &template.situations {
        let situation_id = parse_id(&row.situation, "template situation")?;
        let mut cues = Vec::new();
        let mut names = Vec::new();
        for cue in &row.cues {
            if let Some(name) = by_suffix.get(&cue.suffix().to_uppercase()) {
                cues.push(SituationCue {
                    cue_id: cue_id_for_name(name),
                    defer: cue.defer(),
                });
                names.push((*name).to_string());
            }
        }
        table.situations.push(Situation {
            situation_id,
            condition: VoiceCondition::ALWAYS,
            player_chance: row.chance.player,
            other_chance: row.chance.other,
            param14: row.param14,
            flag18: row.flag18,
            hear: row.hear,
            flag2c: row.flag2c,
            cues,
        });
        situations.push(SituationCues {
            situation_id,
            cues: names,
        });
    }
    Ok(TemplateVot { table, situations })
}

/// One vanilla voice for [`derive_template`]: its `.vot` and its bank's cue names.
pub struct TemplateSourceVoice<'a> {
    pub table: &'a VoiceOrderTable,
    pub cue_names: &'a [String],
}

type SituationParams = (u32, u32, u32, bool, HearFlags, bool);

fn situation_params(situation: &Situation) -> SituationParams {
    (
        situation.player_chance,
        situation.other_chance,
        situation.param14,
        situation.flag18,
        situation.hear,
        situation.flag2c,
    )
}

/// Most frequent value; a tie keeps the one seen first.
fn mode<T: Clone + Eq + std::hash::Hash>(values: &[T]) -> Option<T> {
    let mut counts: HashMap<&T, usize> = HashMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    let mut best: Option<(&T, usize)> = None;
    for value in values {
        let count = counts[value];
        if best.map_or(true, |(_, top)| count > top) {
            best = Some((value, count));
        }
    }
    best.map(|(value, _)| value.clone())
}

pub const TEMPLATE_RULE: &str = "Situation rows without a condition. Order: the order most voices share, then the ids those voices lack in the order they first appear. Chances, param14 and flags: the values most voices give the situation. A cue suffix is listed under a situation when at least half of the voices that use the suffix put it there; most voices first, then by suffix. defer: the value most of those voices give it.";

/// Consensus template over vanilla voices, in input order.
pub fn derive_template(voices: &[TemplateSourceVoice]) -> Result<VotTemplate, String> {
    let mut orders: Vec<Vec<u32>> = Vec::with_capacity(voices.len());
    let mut params: HashMap<u32, Vec<SituationParams>> = HashMap::new();
    let mut pair_voices: HashMap<(u32, String), usize> = HashMap::new();
    let mut pair_defers: HashMap<(u32, String), Vec<u32>> = HashMap::new();
    let mut suffix_voices: HashMap<String, usize> = HashMap::new();
    for voice in voices {
        let names = CueNameBook::new(voice.cue_names);
        let mut order = Vec::new();
        let mut seen_ids = HashSet::new();
        let mut voice_pairs: HashMap<(u32, String), u32> = HashMap::new();
        let mut voice_suffixes = HashSet::new();
        for situation in &voice.table.situations {
            if situation.condition != VoiceCondition::ALWAYS
                || !seen_ids.insert(situation.situation_id)
            {
                continue;
            }
            order.push(situation.situation_id);
            params
                .entry(situation.situation_id)
                .or_default()
                .push(situation_params(situation));
            for cue in &situation.cues {
                let Some(name) = names.by_id.get(&cue.cue_id) else {
                    continue;
                };
                let upper = name.to_uppercase();
                let Some((_, suffix)) = split_cue_name(&upper) else {
                    continue;
                };
                let suffix = suffix.to_lowercase();
                voice_suffixes.insert(suffix.clone());
                voice_pairs
                    .entry((situation.situation_id, suffix))
                    .or_insert(cue.defer);
            }
        }
        for suffix in voice_suffixes {
            *suffix_voices.entry(suffix).or_default() += 1;
        }
        for (pair, defer) in voice_pairs {
            *pair_voices.entry(pair.clone()).or_default() += 1;
            pair_defers.entry(pair).or_default().push(defer);
        }
        orders.push(order);
    }

    let mut situation_ids = mode(&orders).unwrap_or_default();
    let mut listed: HashSet<u32> = situation_ids.iter().copied().collect();
    for order in &orders {
        for id in order {
            if listed.insert(*id) {
                situation_ids.push(*id);
            }
        }
    }

    let mut cues_by_situation: HashMap<u32, Vec<(usize, String, u32)>> = HashMap::new();
    for ((id, suffix), count) in &pair_voices {
        if count * 2 < suffix_voices[suffix] {
            continue;
        }
        let mut defers = pair_defers[&(*id, suffix.clone())].clone();
        defers.sort_unstable();
        let defer = mode(&defers).unwrap_or(0);
        cues_by_situation
            .entry(*id)
            .or_default()
            .push((*count, suffix.clone(), defer));
    }

    let situations = situation_ids
        .into_iter()
        .map(|id| {
            let (player, other, param14, flag18, hear, flag2c) = params
                .get(&id)
                .and_then(|values| mode(values))
                .ok_or_else(|| {
                    format!("situation {} has no row to read params from", format_id(id))
                })?;
            let mut cues = cues_by_situation.remove(&id).unwrap_or_default();
            cues.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
            Ok(TemplateSituation {
                situation: format_id(id),
                chance: ReadableChance { player, other },
                param14,
                flag18,
                hear,
                flag2c,
                cues: cues
                    .into_iter()
                    .map(|(_, suffix, defer)| {
                        if defer == 0 {
                            TemplateCue::Suffix(suffix)
                        } else {
                            TemplateCue::Deferred(DeferredSuffix { suffix, defer })
                        }
                    })
                    .collect(),
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(VotTemplate {
        format: VOT_TEMPLATE_FORMAT.to_string(),
        derived_from: TemplateSource {
            voices: voices.len(),
            rule: TEMPLATE_RULE.to_string(),
        },
        situations,
    })
}

pub fn template_to_json_text(template: &VotTemplate) -> Result<String, String> {
    serde_json::to_string_pretty(template)
        .map(|text| format!("{text}\n"))
        .map_err(|err| format!("Failed to encode .vot template: {err}"))
}
