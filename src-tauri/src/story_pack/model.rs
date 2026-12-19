//! Typed schema of the story pack members (`docs/story-mode/story-pack-format.md`).
//!
//! Every member is one UTF-8 JSON document. Unknown fields are rejected, so a
//! typo in a source file is an error instead of a silently ignored value.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

pub use super::model_cutscene::*;
pub use super::model_play::*;

/// The only format string this version reads and writes.
pub const FORMAT: &str = "exvs2.story/1";

/// A native 32-bit hash written as `"0x"` plus eight hexadecimal digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HexU32(pub u32);

impl Serialize for HexU32 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("0x{:08X}", self.0))
    }
}

impl<'de> Deserialize<'de> for HexU32 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        parse_hex_u32(&text).map(HexU32).map_err(serde::de::Error::custom)
    }
}

pub fn parse_hex_u32(text: &str) -> Result<u32, String> {
    let digits = text
        .strip_prefix("0x")
        .ok_or_else(|| format!("{text:?} must be written as 0x followed by 8 hex digits"))?;
    if digits.len() != 8 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("{text:?} must be written as 0x followed by 8 hex digits"));
    }
    u32::from_str_radix(digits, 16).map_err(|e| format!("{text:?}: {e}"))
}

/// Member kinds, one pack folder each (the manifest is folder 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemberKind {
    Manifest,
    Series,
    Story,
    Chapter,
    Text,
    Voice,
    /// A field marker or scene EFXBN (raw bytes, not JSON; its id is the effect id of its stem).
    Effect,
    /// The pictures and movies of the cutscenes (the files themselves stay outside the pack).
    Media,
}

impl MemberKind {
    pub const CONTENT: [MemberKind; 7] = [
        MemberKind::Series,
        MemberKind::Story,
        MemberKind::Chapter,
        MemberKind::Text,
        MemberKind::Voice,
        MemberKind::Effect,
        MemberKind::Media,
    ];

    /// Folder of this kind inside the pack.
    pub fn folder(self) -> u32 {
        match self {
            MemberKind::Manifest => 0,
            MemberKind::Series => 1,
            MemberKind::Story => 2,
            MemberKind::Chapter => 3,
            MemberKind::Text => 4,
            MemberKind::Voice => 5,
            MemberKind::Effect => 6,
            MemberKind::Media => 7,
        }
    }

    /// Folder of this kind inside the named source tree.
    pub fn source_dir(self) -> &'static str {
        match self {
            MemberKind::Manifest => "",
            MemberKind::Series => "series",
            MemberKind::Story => "stories",
            MemberKind::Chapter => "chapters",
            MemberKind::Text => "texts",
            MemberKind::Voice => "voice",
            MemberKind::Effect => "effects",
            MemberKind::Media => "media",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MemberKind::Manifest => "manifest",
            MemberKind::Series => "series",
            MemberKind::Story => "story",
            MemberKind::Chapter => "chapter",
            MemberKind::Text => "text",
            MemberKind::Voice => "voice",
            MemberKind::Effect => "effect",
            MemberKind::Media => "media",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "ja")]
    Japanese,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-Hans")]
    ChineseSimplified,
    #[serde(rename = "zh-Hant")]
    ChineseTraditional,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::Japanese => "ja",
            Language::English => "en",
            Language::ChineseSimplified => "zh-Hans",
            Language::ChineseTraditional => "zh-Hant",
        }
    }
}

// ── Source-only header ─────────────────────────────────────────────────────

/// `story.json` at the root of a source tree. The pack carries it inside the manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackHeader {
    pub format: String,
    pub kind: String,
    pub key: String,
    pub languages: Vec<Language>,
}

// ── Manifest (pack folder 0) ───────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub kind: MemberKind,
    pub key: String,
    pub id: u32,
    pub path: String,
    pub pack_id: HexU32,
    pub languages: Vec<Language>,
    pub members: Vec<ManifestMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManifestMember {
    /// Flat member index in the packed file (the native member accessor index).
    pub index: u32,
    pub path: String,
    pub kind: MemberKind,
    pub key: String,
    pub id: u32,
}

// ── Series / story ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Series {
    pub format: String,
    pub kind: MemberKind,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub order: u32,
    pub title: String,
    /// The OB series (series_list entry id) whose machine select logo the STORY series card shows (its
    /// `iconFileIndex` names the logo in pack 0xA0253AA0); none: the card shows no logo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ob_series: Option<u32>,
    pub stories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Story {
    pub format: String,
    pub kind: MemberKind,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub title: String,
    pub synopsis: String,
    pub chapters: Vec<String>,
}

// ── Chapter ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chapter {
    pub format: String,
    pub kind: MemberKind,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub title: String,
    pub briefing: String,
    /// Text key: the original scene the chapter recreates (or an IF scene), shown on the chapter page.
    pub scene: String,
    /// The one idea that makes this chapter different (an authoring note; the lint compares it inside a story).
    pub hook: String,
    pub tempo: Tempo,
    /// Text key shown on the result page after a clear, and as "previously" on the next chapter.
    pub epilogue: String,
    pub stage: Stage,
    pub loading_screen: LoadingScreen,
    pub actors: Vec<Actor>,
    #[serde(default)]
    pub areas: Vec<Area>,
    #[serde(default)]
    pub paths: Vec<PathDef>,
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    #[serde(default)]
    pub stage_edits: Vec<StageEdit>,
    #[serde(default)]
    pub phases: Vec<Phase>,
    #[serde(default)]
    pub variants: Vec<Variant>,
    /// Authored scenes started by `cutscene.play` (section 4.7).
    #[serde(default)]
    pub cutscenes: Vec<Cutscene>,
}

/// The standard result delay; longer delays opt in to victory-scene cues.
pub(crate) const DEFAULT_WIN_DELAY_FRAMES: u32 = 180;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stage {
    /// Native map hash (`sys_0(0x40e)` value).
    pub map: HexU32,
    /// BGM cue hash (`sys_0(0x33f)` value).
    pub bgm: HexU32,
    pub time_limit_frames: u32,
    /// The time a good clear takes; the rank compares the clear time with it.
    pub par_frames: u32,
    /// Enemy CPUs hold this long after GO so the player gets their bearings.
    #[serde(default = "default_opening_hold_frames")]
    pub opening_hold_frames: u32,
    /// Frames between the clear and the results; omit for the normal 180-frame delay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_delay_frames: Option<u32>,
    /// Frames between a loss and the results (180..900); a `battle.decided` lose trigger defers a loss as well.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lose_delay_frames: Option<u32>,
    pub seed: u32,
    pub partner: PartnerRule,
    pub machine: MachineRule,
    pub teams: Teams,
    #[serde(default)]
    pub partner_loss: PartnerLoss,
    /// The partner CPU pulls back behind the player below this HP (per mille), then fights on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner_pull_back: Option<u16>,
    /// Enemy CPUs that may target the player at once; the others go for the partner or a protected unit.
    #[serde(default = "default_max_attackers")]
    pub max_attackers: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Story mode is single-player: the partner seat, when there is one, is a CPU.
pub enum PartnerRule {
    None,
    Cpu,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "rule", deny_unknown_fields)]
pub enum MachineRule {
    Free,
    Fixed { unit: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Teams {
    pub player: TeamDef,
    pub enemy: TeamDef,
}

/// The chapter's loading briefing (the course's BF_Briefing screen): the director builds its BSFO from this section
/// (POC `StoryBriefing.cpp`, `docs/agent-sessions/story-mode/briefing-bsfo-research.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoadingScreen {
    /// Scene code: a letter A..D or F, a hyphen and a number 1..99 (E would show "2on2" instead of the class).
    pub code: String,
    pub class: BriefingClass,
    /// Up to two boss / target frames (BF_Boss01 / 02).
    pub bosses: Vec<BriefingFrame>,
    /// Up to three enemy frames (BF_Enemy01..03).
    pub enemies: Vec<BriefingFrame>,
}

/// The class the briefing shows; the BSFO sec4[0] raw value is the variant's index (the game maps raw 0 / 1 / 2 to
/// Standard / Target / Boss).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BriefingClass {
    Standard,
    Target,
    Boss,
}

/// One enemy frame of the briefing: an enemy actor and whether its pilot name shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BriefingFrame {
    pub actor: String,
    pub pilot_name: bool,
}

/// The briefing's frame records are a five-element array: two boss and three enemy frames.
pub const BRIEFING_BOSS_FRAMES: usize = 2;
pub const BRIEFING_ENEMY_FRAMES: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamDef {
    pub cost: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Team {
    Player,
    Enemy,
    Ally,
}

/// `"player"` / `"partner"` (the selected machines) or a native `mst_mobile_suit_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum UnitRef {
    Seat(Seat),
    Id(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Seat {
    Player,
    Partner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Normal,
    Boss,
    Protect,
    Escort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Deploy {
    Start,
    Trigger,
    /// Only inside the cutscenes that cast it: never counted (objectives, team counts, cost, score, cards), no
    /// call-out, invincible unless a track kills it, removed when the cutscene ends.
    Cast,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Actor {
    pub key: String,
    pub unit: UnitRef,
    pub team: Team,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pilot: Option<PilotName>,
    pub role: Role,
    pub deploy: Deploy,
    pub ai_level: u8,
    pub spawn: Spawn,
    #[serde(default)]
    pub start: StartState,
    #[serde(default)]
    pub revive: u32,
    /// Text key of the pilot / unit profile shown on the briefing and result pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The card the player collects by shooting this actor down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PilotName {
    /// `pilot_name_list` row id.
    pub name: HexU32,
    pub show: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spawn {
    pub pos: [i32; 3],
    pub facing: u16,
    pub entry: Entry,
    /// More authored spawn points: a unit spawned after GO takes the one farthest from the player, out of view.
    #[serde(default)]
    pub alternatives: Vec<[i32; 3]>,
    /// The unit's CPU holds this long after it stands on the field.
    #[serde(default = "default_grace_frames")]
    pub grace_frames: u32,
    /// An enemy spawned after GO is announced (marker, call-out, sound) before it appears.
    #[serde(default = "default_true")]
    pub telegraph: bool,
}

/// Initial action of `sys_0(0x400)` P37 and its frame count P39.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryStyle {
    Stand,
    Run,
    FlyIn,
    Hop,
    Flip,
}

impl EntryStyle {
    /// The native P37 value.
    pub fn native_value(self) -> u32 {
        match self {
            EntryStyle::Stand => 0,
            EntryStyle::Run => 1,
            EntryStyle::FlyIn => 2,
            EntryStyle::Hop => 3,
            EntryStyle::Flip => 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub style: EntryStyle,
    pub frames: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<Amount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ex_permille: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaken: Option<AwakenMode>,
}

/// Where `effect.spawn` puts the effect: exactly one of a position, an area's centre or where an actor is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EffectAt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<[i32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
}

/// An HP amount: per mille of the maximum, or an exact value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Amount {
    Permille(u16),
    Value(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AreaShape {
    Sphere,
    Cylinder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Area {
    pub key: String,
    pub shape: AreaShape,
    pub center: [i32; 3],
    pub radius: u32,
    /// Cylinder height; must be 0 for a sphere.
    #[serde(default)]
    pub height: u32,
    /// The field marker; without one the area shows the marker of the objective that uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<MarkerKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathDef {
    pub key: String,
    pub points: Vec<[i32; 3]>,
}

// ── Objectives ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Objective {
    pub key: String,
    pub caption: String,
    pub primary: bool,
    pub goal: Goal,
    /// Text key of the hint the result page shows when this objective made the chapter fail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_hint: Option<String>,
    /// A secondary objective shown as ??? until it is met.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type", deny_unknown_fields)]
pub enum Goal {
    /// Every listed actor destroyed.
    Destroy { actors: Vec<String> },
    /// A number of units of a team destroyed.
    DestroyCount { team: Team, count: u32 },
    Survive { frames: u32 },
    /// Fails when a listed actor is destroyed; complete at the end of the battle.
    Protect { actors: Vec<String> },
    Escort {
        actor: String,
        area: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pause: Option<EscortPause>,
    },
    Capture { area: String, team: Team, frames: u32 },
    /// The boss destroyed (or escaped when `escape_counts`).
    Boss { actor: String, escape_counts: bool },
    /// An actor (or any unit of a team) inside the area.
    Reach { area: String, who: Occupant },
    /// A fleeing actor shot down before it escapes (its escape fails the objective).
    Pursuit { actor: String },
    /// Met when the flag is set (a scene goal written with triggers).
    Flag { flag: String },
    /// Met when the battle is won within the frames (secondary only).
    TimeUnder { frames: u32 },
    /// Fails as soon as the actor loses HP (secondary only).
    NoDamage { actor: String },
}

// ── Triggers ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trigger {
    pub key: String,
    #[serde(default = "default_true")]
    pub once: bool,
    pub when: Event,
    #[serde(default, rename = "if")]
    pub conditions: Vec<Condition>,
    #[serde(rename = "do")]
    pub actions: Vec<Action>,
}

fn default_true() -> bool {
    true
}

/// Who is meant inside an area: one actor or any unit of a team.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Occupant {
    Actor(String),
    Team(Team),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", deny_unknown_fields)]
pub enum Event {
    #[serde(rename = "stage.start")]
    StageStart,
    /// The battle's start sync: the READY intro begins (before GO). Only intro actions may follow it.
    #[serde(rename = "battle.intro")]
    BattleIntro,
    #[serde(rename = "battle.go")]
    BattleGo,
    #[serde(rename = "time.at")]
    TimeAt { frames: u32 },
    #[serde(rename = "time.every")]
    TimeEvery { frames: u32 },
    #[serde(rename = "timer.done")]
    TimerDone { timer: String },
    #[serde(rename = "actor.spawned")]
    ActorSpawned { actor: String },
    /// The CPU submitted the last scripted input, not an actor leaving the field.
    #[serde(rename = "actor.perform.finished")]
    ActorPerformFinished { actor: String },
    #[serde(rename = "actor.hpBelow")]
    ActorHpBelow { actor: String, permille: u16 },
    /// `by` (R22, gate G-CS7): only a down whose last attacker was that actor (an assist or a sub-unit counts as its
    /// owner); a down nobody is known to have dealt (`actor.kill`) never matches it.
    #[serde(rename = "actor.destroyed")]
    ActorDestroyed {
        actor: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    #[serde(rename = "actor.escaped")]
    ActorEscaped { actor: String },
    #[serde(rename = "area.entered")]
    AreaEntered { area: String, who: Occupant },
    #[serde(rename = "area.left")]
    AreaLeft { area: String, who: Occupant },
    #[serde(rename = "area.held")]
    AreaHeld { area: String, team: Team, frames: u32 },
    #[serde(rename = "team.countBelow")]
    TeamCountBelow { team: Team, count: u32 },
    #[serde(rename = "flag.set")]
    FlagSet { flag: String },
    #[serde(rename = "objective.completed")]
    ObjectiveCompleted { objective: String },
    #[serde(rename = "objective.failed")]
    ObjectiveFailed { objective: String },
    #[serde(rename = "voice.finished")]
    VoiceFinished { line: String },
    #[serde(rename = "phase.begun")]
    PhaseBegun { phase: String },
    /// The actor lost at least `permille` of its HP within `withinFrames` frames.
    #[serde(rename = "actor.damaged")]
    ActorDamaged {
        actor: String,
        permille: u16,
        #[serde(rename = "withinFrames")]
        within_frames: u32,
    },
    /// Every actor of the pool was spawned and is gone.
    #[serde(rename = "pool.empty")]
    PoolEmpty { pool: String },
    /// The actor was shot down: every down, the player's and the partner's seats included.
    #[serde(rename = "actor.down")]
    ActorDown {
        actor: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// The battle's result is decided (the deciding down, the time limit, `battle.win` / `battle.lose`); the result
    /// pages wait for the trigger's actions (a `cutscene.play` with `end: conclude` holds them until it ends).
    #[serde(rename = "battle.decided")]
    BattleDecided { result: BattleResult },
    #[serde(rename = "cutscene.finished")]
    CutsceneFinished { cutscene: String },
    /// A picture's frames ran out or a movie played to its end (or was skipped with its cutscene).
    #[serde(rename = "media.finished")]
    MediaFinished { media: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Compare {
    Lt,
    Le,
    Eq,
    Ge,
    Gt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectiveState {
    Hidden,
    Active,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "is", deny_unknown_fields)]
pub enum Condition {
    #[serde(rename = "all")]
    All { of: Vec<Condition> },
    #[serde(rename = "any")]
    Any { of: Vec<Condition> },
    #[serde(rename = "not")]
    Not { of: Box<Condition> },
    #[serde(rename = "flag")]
    Flag { flag: String, set: bool },
    #[serde(rename = "actor.alive")]
    ActorAlive { actor: String, alive: bool },
    #[serde(rename = "actor.hp")]
    ActorHp { actor: String, cmp: Compare, permille: u16 },
    #[serde(rename = "team.alive")]
    TeamAlive { team: Team, cmp: Compare, count: u32 },
    #[serde(rename = "time")]
    Time { cmp: Compare, frames: u32 },
    #[serde(rename = "area.contains")]
    AreaContains { area: String, who: Occupant },
    #[serde(rename = "objective.state")]
    ObjectiveIs { objective: String, state: ObjectiveState },
    /// The player flies this unit (`mst_mobile_suit_id`).
    #[serde(rename = "player.unit")]
    PlayerUnit { unit: u32 },
    /// The play is this variant of the chapter.
    #[serde(rename = "variant")]
    Variant { variant: VariantName },
}

/// A forced awakening: `burst` is a full burst that drains like one the player starts, `endless` keeps the unit awake
/// with a full gauge until `actor.endAwaken`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AwakenMode {
    Burst,
    Endless,
}

/// The colour of the battle info bar `message.show` uses (the native InfoBar_Blue_mc / InfoBar_Red_mc /
/// InfoBar_Green_mc of the in-battle message HUD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageBar {
    Blue,
    Red,
    Green,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// `hold`: the unit's CPU presses nothing (it stands where it is). `normal`: the CPU plays by itself.
pub enum AiMode {
    Hold,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DespawnAs {
    Escaped,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StagePartOp {
    Hide,
    Show,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", deny_unknown_fields)]
pub enum Action {
    #[serde(rename = "actor.spawn")]
    ActorSpawn { actor: String },
    #[serde(rename = "actor.despawn")]
    ActorDespawn { actor: String },
    #[serde(rename = "actor.setHp")]
    ActorSetHp { actor: String, hp: Amount },
    #[serde(rename = "actor.setEx")]
    ActorSetEx { actor: String, permille: u16 },
    #[serde(rename = "actor.awaken")]
    ActorAwaken { actor: String, mode: AwakenMode },
    #[serde(rename = "actor.endAwaken")]
    ActorEndAwaken { actor: String },
    #[serde(rename = "actor.setInvincible")]
    ActorSetInvincible { actor: String, on: bool },
    #[serde(rename = "actor.retreat")]
    ActorRetreat {
        actor: String,
        path: String,
        invincible: bool,
        #[serde(rename = "despawnAs")]
        despawn_as: DespawnAs,
        /// Units per second along the path (`MOVE_SPEED_*`); omitted = `MOVE_SPEED_DEFAULT`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        speed: Option<u16>,
    },
    #[serde(rename = "actor.moveTo")]
    ActorMoveTo {
        actor: String,
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        speed: Option<u16>,
    },
    #[serde(rename = "actor.setAi")]
    ActorSetAi {
        actor: String,
        mode: AiMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
    #[serde(rename = "wave.spawn")]
    WaveSpawn { actors: Vec<String> },
    #[serde(rename = "objective.show")]
    ObjectiveShow { objective: String },
    #[serde(rename = "objective.complete")]
    ObjectiveComplete { objective: String },
    #[serde(rename = "objective.fail")]
    ObjectiveFail { objective: String },
    #[serde(rename = "flag.set")]
    FlagSet { flag: String },
    #[serde(rename = "flag.clear")]
    FlagClear { flag: String },
    #[serde(rename = "timer.start")]
    TimerStart { timer: String, frames: u32 },
    #[serde(rename = "timer.stop")]
    TimerStop { timer: String },
    #[serde(rename = "wait")]
    Wait { frames: u32 },
    #[serde(rename = "bgm.play")]
    BgmPlay {
        bgm: HexU32,
        #[serde(rename = "fadeMs")]
        fade_ms: u32,
    },
    #[serde(rename = "voice.play")]
    VoicePlay {
        line: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<String>,
        #[serde(default)]
        priority: VoicePriority,
        /// Skipped on a retry of the chapter in the same session.
        #[serde(default, rename = "skipOnRetry")]
        skip_on_retry: bool,
    },
    /// One line of the list, picked with the chapter seed.
    #[serde(rename = "voice.pool")]
    VoicePool {
        lines: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<String>,
        #[serde(default)]
        priority: VoicePriority,
    },
    /// A sound cue (a voice member entry of kind sfx).
    #[serde(rename = "sfx.play")]
    SfxPlay { sfx: String },
    /// The arrival ritual: the music stops, the warning sound plays, the red bar shows the text, then the music.
    #[serde(rename = "warning")]
    Warning {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bgm: Option<HexU32>,
    },
    /// A text on one of the battle's info bars (the in-battle message HUD's InfoBar clips; the bar plays its own
    /// in / hold / out, 180 frames).
    #[serde(rename = "message.show")]
    MessageShow { text: String, bar: MessageBar },
    #[serde(rename = "stage.part")]
    StagePart { tag: HexU32, change: StagePartOp },
    /// A bullet row of `actor`'s own bullet table (an explosion, smoke, a beam) spawned by that unit at a point.
    #[serde(rename = "effect.spawn")]
    EffectSpawn { actor: String, row: HexU32, at: EffectAt },
    #[serde(rename = "team.setCost")]
    TeamSetCost { team: Team, cost: u32 },
    #[serde(rename = "phase.begin")]
    PhaseBegin { phase: String },
    /// Keeps `alive` actors of the list on the field until the list runs out.
    #[serde(rename = "pool.start")]
    PoolStart { pool: String, actors: Vec<String>, alive: u32 },
    #[serde(rename = "pool.stop")]
    PoolStop { pool: String },
    /// HP change by per mille of the maximum (negative is damage; never below 1 HP).
    #[serde(rename = "actor.addHp")]
    ActorAddHp { actor: String, permille: i16 },
    #[serde(rename = "actor.addEx")]
    ActorAddEx { actor: String, permille: i16 },
    /// A red warning ring shrinks over `warnFrames`, then `actor` fires its bullet row at the area.
    #[serde(rename = "hazard.strike")]
    HazardStrike {
        area: String,
        actor: String,
        row: HexU32,
        #[serde(rename = "warnFrames")]
        warn_frames: u32,
    },
    /// Shows or hides an area's marker regardless of its objective.
    #[serde(rename = "area.mark")]
    AreaMark { area: String, on: bool },
    #[serde(rename = "battle.win")]
    BattleWin,
    #[serde(rename = "battle.lose")]
    BattleLose,
    /// The battle-start countdown (READY, 3-2-1, GO) starts now. Only in a `battle.intro` trigger; without one
    /// the countdown starts with the intro.
    #[serde(rename = "battle.countdown")]
    BattleCountdown,
    /// The battle starts behind the opening: from here every unit may act (an `actor.perform` fires) while the stage
    /// holds as in `stage.hold` until GO, the end of the countdown. Only in a `battle.intro` trigger without
    /// conditions, before its `battle.countdown`; the battle clock runs from here, so the time limit grows by the
    /// waits up to the countdown and the countdown itself.
    #[serde(rename = "battle.start")]
    BattleStart,
    /// A staging beat: the battle holds for at most `frames` (the player's input, every CPU but the featured actors,
    /// the battle clock; every unit but the featured ones invincible; the battle HUD hidden) until `stage.release`.
    #[serde(rename = "stage.hold")]
    StageHold { frames: u32, featured: Vec<String> },
    #[serde(rename = "stage.release")]
    StageRelease,
    /// A camera shot on a unit for `frames` (or until `camera.release`): the eye orbits `azimuth` degrees from the
    /// unit's facing (0 = in front of it), `distance` away, `elevation` degrees up, looking at `height` over the unit.
    /// `orbit` turns the azimuth over time, `to` eases the framing toward its values, `look_at` points the view at
    /// another place, `blend_frames` blends into the shot and back out to the battle camera. `fixed`: the eye takes
    /// the unit's position and facing on the shot's first frame and keeps them (the unit turns or moves in a still
    /// frame). Exactly one of `actor` and `at`: `at` (a position or an area's centre) films a place of the map, the
    /// azimuth counting from the map's +Z axis. `roll` tilts the view (degrees, positive turns it clockwise).
    #[serde(rename = "camera.shot")]
    CameraShot {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        actor: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<ShotTarget>,
        azimuth: i16,
        distance: u16,
        height: i16,
        elevation: i16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fov: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roll: Option<i16>,
        frames: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        orbit: Option<i16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<ShotFraming>,
        #[serde(default, rename = "lookAt", skip_serializing_if = "Option::is_none")]
        look_at: Option<ShotTarget>,
        #[serde(default, rename = "blendFrames", skip_serializing_if = "Option::is_none")]
        blend_frames: Option<u16>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fixed: bool,
    },
    #[serde(rename = "camera.release")]
    CameraRelease,
    /// A CPU unit plays an input sequence (its own moves), facing and locking `target` when given; its earlier CPU
    /// control comes back after the last step.
    /// With `aim_at` (not with `target`) the unit turns toward that point with no lock, so its shots fly into it.
    /// `turn_frames`: the turn toward `aim_at` (else at once) or toward `target` (else none) takes that many frames.
    #[serde(rename = "actor.perform")]
    ActorPerform {
        actor: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default, rename = "aimAt", skip_serializing_if = "Option::is_none")]
        aim_at: Option<ShotTarget>,
        #[serde(default, rename = "turnFrames", skip_serializing_if = "Option::is_none")]
        turn_frames: Option<u16>,
        inputs: Vec<PerformStep>,
    },
    /// Shot down now: HP 0 and the battle's own destruction (explosion, cost, the destroyed event).
    #[serde(rename = "actor.kill")]
    ActorKill { actor: String },
    /// From now on the unit takes hits but cannot fall (the director tops its HP up every frame) until its hits pause
    /// (a combo's finishing blow follows its rapid hits after a pause) or a hit knocks it into the air or down; then its
    /// HP is 1 and the next hit destroys it the game's own way, whatever damage came before.
    #[serde(rename = "actor.finish")]
    ActorFinish { actor: String },
    /// The director's sound mix: `bus` goes to `db` (relative to its normal level, 0) over `fade_frames`; with
    /// `frames` > 0 it comes back to 0 dB after that many frames (with the same fade), with 0 it stays until the next
    /// `sound.mix` / `sound.reset` of the bus or the battle's end.
    #[serde(rename = "sound.mix")]
    SoundMix {
        bus: SoundBus,
        db: i16,
        #[serde(default, rename = "fadeFrames")]
        fade_frames: u16,
        #[serde(default)]
        frames: u32,
    },
    /// Back to 0 dB over `fade_frames`: one bus, or every bus without one.
    #[serde(rename = "sound.reset")]
    SoundReset {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bus: Option<SoundBus>,
        #[serde(default, rename = "fadeFrames")]
        fade_frames: u16,
    },
    /// The view shakes by up to `amplitude` units, `frequency` times a second, fading out over `frames`; on a story
    /// shot or on the battle camera.
    #[serde(rename = "camera.shake")]
    CameraShake {
        amplitude: u16,
        frames: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frequency: Option<u8>,
    },
    /// The screen fades to `color` (per mille `alpha`, default full) over `frames`; it stays until `screen.fadeIn`
    /// or the battle's end.
    /// `layer: top` fades the media layer over the whole frame and the HUD instead of the battle's scene fader.
    #[serde(rename = "screen.fade")]
    ScreenFade {
        color: FadeColor,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alpha: Option<u16>,
        frames: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layer: Option<FadeLayer>,
    },
    #[serde(rename = "screen.fadeIn")]
    ScreenFadeIn {
        frames: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layer: Option<FadeLayer>,
    },
    /// A caption on the line caption plate without a voice: `speaker` (a text key) and `text` for `frames`.
    #[serde(rename = "caption.show")]
    CaptionShow {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        speaker: Option<String>,
        frames: u32,
    },
    /// Puts a unit at `pos` facing `facing` degrees at once (a cut between two beats).
    #[serde(rename = "actor.place")]
    ActorPlace { actor: String, pos: [i32; 3], facing: u16 },
    // ── R22: cutscenes and media (section 4.7) ──
    /// Plays a chapter cutscene; the trigger's later actions run once it has ended.
    #[serde(rename = "cutscene.play")]
    CutscenePlay {
        cutscene: String,
        #[serde(default, rename = "leadIn", skip_serializing_if = "Option::is_none")]
        lead_in: Option<LeadIn>,
    },
    /// The battle HUD hides until `hud.show` or the battle's end (outside cutscenes, which own the HUD).
    #[serde(rename = "hud.hide")]
    HudHide,
    #[serde(rename = "hud.show")]
    HudShow,
    /// The unit's model is drawn (`on`) or not; it keeps its hit box, its AI and its place.
    #[serde(rename = "actor.visible")]
    ActorVisible { actor: String, on: bool },
    /// The battle runs at `rate` per mille of its speed for `frames` real frames (slow motion).
    #[serde(rename = "time.scale")]
    TimeScale { rate: u16, frames: u32 },
    /// A scene effect of the pack (`effects/eff_story_fx_<name>.efxbn`) played once at a place.
    #[serde(rename = "effect.play")]
    EffectPlay {
        effect: String,
        at: EffectAt,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scale: Option<u16>,
    },
    /// A camera that moves through keys (each a place and a framing around it), for the last key's frame count.
    #[serde(rename = "camera.path")]
    CameraPath {
        keys: Vec<CameraPathKey>,
        #[serde(default, rename = "lookAt", skip_serializing_if = "Option::is_none")]
        look_at: Option<ShotTarget>,
        #[serde(default, rename = "blendFrames", skip_serializing_if = "Option::is_none")]
        blend_frames: Option<u16>,
    },
    /// A full-screen picture of the media member for `frames` (cutscene tracks only).
    #[serde(rename = "media.image")]
    MediaImage {
        media: String,
        frames: u32,
        #[serde(default)]
        fit: MediaFit,
        #[serde(default, rename = "fadeFrames")]
        fade_frames: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pan: Option<ImagePan>,
    },
    /// A movie of the media member (cutscene tracks only); the cutscene's clock waits until it has played.
    #[serde(rename = "media.movie")]
    MediaMovie {
        media: String,
        #[serde(default)]
        fit: MediaFit,
        /// Per mille of the player's music volume (default 1000).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        volume: Option<u16>,
    },
    /// Takes the picture off the screen (cutscene tracks only).
    #[serde(rename = "media.clear")]
    MediaClear {
        #[serde(default, rename = "fadeFrames")]
        fade_frames: u16,
    },
}

/// A sound bus of the director's mix: a mix group of the game's sound config that no game code sets (so 0 dB is its
/// normal level). `muzzle` / `hit` / `hitMark` cover every unit's firing, impact and hit-mark sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundBus {
    Bgm,
    Se,
    BattleSe,
    MoveSe,
    Voice,
    Muzzle,
    Hit,
    HitMark,
}

impl SoundBus {
    pub const ALL: [SoundBus; 8] = [
        SoundBus::Bgm,
        SoundBus::Se,
        SoundBus::BattleSe,
        SoundBus::MoveSe,
        SoundBus::Voice,
        SoundBus::Muzzle,
        SoundBus::Hit,
        SoundBus::HitMark,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FadeColor {
    Black,
    White,
}

/// The framing a `camera.shot` eases toward by its last frame (`to`); `fov` needs the shot's own `fov`, `roll` eases
/// from the shot's `roll` (0 without one).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShotFraming {
    pub azimuth: i16,
    pub distance: u16,
    pub height: i16,
    pub elevation: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fov: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll: Option<i16>,
}

/// A place a shot looks at or a performing unit aims at: exactly one of an actor, a position or an area's centre.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShotTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<[i32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
}

/// One step of `actor.perform`: the buttons held for `frames` (none = released).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerformStep {
    pub keys: Vec<PerformKey>,
    pub frames: u16,
}

/// A CPU button of `actor.perform` (the CPU output word: directions relative to the unit, A shoot, B melee, C jump /
/// boost, D search).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PerformKey {
    Forward,
    Back,
    Left,
    Right,
    Shoot,
    Melee,
    Jump,
    Search,
}

/// A stage part changed when the battle starts (stage manager driver model tag).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StageEdit {
    pub tag: HexU32,
    pub change: StagePartOp,
}

// ── Text / voice ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextTable {
    pub format: String,
    pub kind: MemberKind,
    /// The language code.
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub strings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceBank {
    pub format: String,
    pub kind: MemberKind,
    /// Bank stem, e.g. `STORY_VOICE_0000`.
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Path of the `.nus3audio` relative to `data/x64/`.
    pub audio: String,
    pub speakers: Vec<Speaker>,
    /// In `.nus3audio` track order.
    pub lines: Vec<VoiceLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Speaker {
    pub key: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pilot: Option<HexU32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceLine {
    /// Cue name inside the `.nus3audio` (lower case).
    pub key: String,
    #[serde(default)]
    pub kind: LineKind,
    /// A line's speaker; a sound cue has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// A line's caption text key; a sound cue has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub frames: u32,
    /// Still played when its speaker was shot down while it waited.
    #[serde(default, rename = "lastWords")]
    pub last_words: bool,
}
