//! Play-design fields of the story pack (`docs/story-mode/story-pack-format.md` section 4.5): the
//! chapter's tempo, par time and epilogue, its phases and variants, field markers, pilot cards, voice
//! priorities and the system cues every pack carries. The rules behind them are the story mode game
//! design (EXVS2-POC `docs/agent-sessions/story-mode/game-design.md`).

use super::model::{HexU32, UnitRef};
use serde::{Deserialize, Serialize};

/// The pace a chapter is built for; it sets the lint thresholds, not the battle rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tempo {
    Blitz,
    Standard,
    Siege,
    Duel,
    Escort,
    Pursuit,
    Prologue,
}

impl Tempo {
    pub const ALL: [Tempo; 7] = [
        Tempo::Blitz,
        Tempo::Standard,
        Tempo::Siege,
        Tempo::Duel,
        Tempo::Escort,
        Tempo::Pursuit,
        Tempo::Prologue,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tempo::Blitz => "blitz",
            Tempo::Standard => "standard",
            Tempo::Siege => "siege",
            Tempo::Duel => "duel",
            Tempo::Escort => "escort",
            Tempo::Pursuit => "pursuit",
            Tempo::Prologue => "prologue",
        }
    }

    /// The longest span without an enemy, a line or a running timer the lint accepts (frames).
    pub fn dead_time_limit(self) -> u32 {
        match self {
            Tempo::Prologue => 900,
            _ => 480,
        }
    }
}

/// What the partner CPU's loss does to the player's team cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PartnerLoss {
    /// The director gives the team cost back when the partner falls: only the player's own losses count.
    #[default]
    Free,
    /// The native rule: the partner's cost is lost like the player's.
    Costs,
}

/// The field marker of an area (a closed set: the director picks the effect and its states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkerKind {
    Capture,
    Goal,
    Hazard,
    Waypoint,
}

/// A phase: the objectives the HUD shows together; `phase.begin` hides the previous phase's.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Phase {
    pub key: String,
    pub objectives: Vec<String>,
    /// Music switched to when the phase begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bgm: Option<HexU32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariantKey {
    Hard,
    Ex,
}

/// The play a chapter runs as: the authored one or one of its variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariantName {
    Normal,
    Hard,
    Ex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariantUnlock {
    /// Open once the chapter is cleared.
    Clear,
    /// Open once the chapter is cleared with rank S.
    RankS,
}

/// The same map, cast and triggers with other numbers and flags.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Variant {
    pub key: VariantKey,
    pub unlock: VariantUnlock,
    /// Added to every enemy's `aiLevel` (capped at 9).
    #[serde(default)]
    pub ai_level_delta: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_limit_frames: Option<u32>,
    /// Flags set at the battle start of this variant (triggers read them to add waves or change timings).
    #[serde(default)]
    pub flags: Vec<String>,
}

/// A pilot card the player collects by shooting the actor down (text keys).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Card {
    pub title: String,
    pub text: String,
}

/// The escorted unit stops while a hostile unit is this close and goes on when it is clear.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EscortPause {
    pub radius: u32,
}

/// Line queue priority: `story` waits its turn, `callout` waits up to 180 frames, `bark` plays only when nothing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoicePriority {
    #[default]
    Story,
    Callout,
    Bark,
}

/// A voice member entry: a spoken line (speaker and caption) or a sound cue (`sfx`, no caption).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    #[default]
    Line,
    Sfx,
}

/// Sound cues the director plays by itself; every pack's voice member carries them (kind `sfx`).
pub const SYSTEM_SFX: [&str; 9] = [
    "sys_warning",
    "sys_reinforce",
    "sys_objective_done",
    "sys_objective_failed",
    "sys_mission_update",
    "sys_time_warning",
    "sys_capture_tick",
    "sys_capture_done",
    "sys_hazard",
];

/// Texts the director and the STORY pages show by themselves; every language of a pack defines them.
pub const SYSTEM_TEXTS: [&str; 44] = [
    "story.sys.reinforcements",
    "story.sys.warning",
    "story.sys.mission_update",
    "story.sys.time_60",
    "story.sys.time_30",
    "story.sys.time_10",
    "story.sys.last_enemies",
    "story.sys.fail.time_up",
    "story.sys.fail.shot_down",
    "story.sys.fail.protect_lost",
    "story.sys.fail.escort_lost",
    "story.sys.fail.escaped",
    "story.sys.fail.objective",
    "story.sys.assist",
    // The STORY pages' sortie button (the briefing's 出撃する) and the page texts (EXVS2-POC StoryPageViews.cpp;
    // templates with {n} / {m} / {b} / {r} / {text} fields).
    "story.sys.ui.sortie",
    // The briefing's machine choice of a chapter with stage.machine fixed: its story machine / the player's own.
    "story.sys.ui.machine_story",
    "story.sys.ui.machine_own",
    "story.sys.ui.series_prompt",
    "story.sys.ui.story_count",
    "story.sys.ui.chapter_count",
    "story.sys.ui.clear_count",
    "story.sys.ui.previously",
    "story.sys.ui.seconds",
    "story.sys.ui.lock",
    "story.sys.ui.head_goal",
    "story.sys.ui.head_time",
    "story.sys.ui.head_variant",
    "story.sys.ui.head_partner",
    "story.sys.ui.head_enemy",
    "story.sys.ui.partner_none",
    "story.sys.ui.partner_cpu",
    "story.sys.ui.enemies",
    "story.sys.ui.next_chapter",
    "story.sys.ui.again",
    "story.sys.ui.to_chapters",
    "story.sys.ui.head_pilot",
    // The STORY v3 pages (EXVS2-POC docs/agent-sessions/story-mode/gui-v3-integration.md section 6): the RECORD card's
    // best time, the result's rank / clear time / sub missions, the MACHINE card's rule, the briefing's unnamed
    // enemies and the result's newly opened chapter.
    "story.sys.ui.best",
    "story.sys.ui.rank",
    "story.sys.ui.clear_time",
    "story.sys.ui.secondary",
    "story.sys.ui.machine_fixed",
    "story.sys.ui.machine_free",
    "story.sys.ui.enemy_units",
    "story.sys.ui.new_chapter",
];

/// The field marker effects every pack carries (`effects/<stem>.efxbn`), by the director's contract:
/// persistent ones are re-emitted every 36 frames and live 48, the capture flash plays once. Enemy beacons,
/// reinforcement telegraph columns, objective-done rings and exit gates were dropped (user test 2026-12-06).
pub const MARKER_EFFECTS: [&str; 13] = [
    "eff_story_capture_neutral",
    "eff_story_capture_own",
    "eff_story_capture_contested",
    "eff_story_capture_enemy",
    "eff_story_capture_progress",
    "eff_story_capture_done",
    "eff_story_beacon",
    "eff_story_goal",
    "eff_story_protect",
    "eff_story_protect_danger",
    "eff_story_hazard_warn",
    "eff_story_shield",
    "eff_story_waypoint",
];

/// Effect id of an EFXBN: CRC-32 (zlib) of the lower-case stem, the rule of OB's effect registry.
pub fn effect_id(stem: &str) -> u32 {
    crc32fast::hash(stem.to_ascii_lowercase().as_bytes())
}

/// Forced movement speed in units per second (`actor.retreat` / `actor.moveTo` `speed`): an escort or a pursuit sets
/// its pace with it (the field's wall stands about 491 from the centre, so a route alone cannot make a chapter long).
pub const MOVE_SPEED_DEFAULT: u16 = 360;
pub const MOVE_SPEED_MIN: u16 = 30;
pub const MOVE_SPEED_MAX: u16 = 600;

/// Unit ids in `ASSIST_UNIT_MIN..ASSIST_UNIT_END` are assist-only: the 5xx assist units, and the 7xx mission mob ids
/// the game creates as 5xx assist characters. Their MSC is trimmed to the summon sequence (no control scripts) and they
/// get no CPU AI, so they stand as targets and can be shot down but never fight, move on their own, perform inputs or
/// follow a forced move. Ids from `ASSIST_UNIT_END` up are GVS ports (`1_000_000_000 + GVS id`): OB's unit class
/// table (`dword_1412E3EC0`, every id below 1e9) does not list them, so the game builds them as full characters.
pub const ASSIST_UNIT_MIN: u32 = 500_000_000;
pub const ASSIST_UNIT_END: u32 = 1_000_000_000;

pub fn is_assist_unit(unit: &UnitRef) -> bool {
    matches!(unit, UnitRef::Id(id) if (ASSIST_UNIT_MIN..ASSIST_UNIT_END).contains(id))
}

/// `battle.countdown` comes at most this many frames (the waits before it in its `battle.intro` trigger) after the
/// intro begins.
pub const INTRO_COUNTDOWN_MAX_FRAMES: u32 = 1800;
/// The camera shot additions (`orbit`, `blendFrames`).
pub const CAMERA_ORBIT_MAX_DEGREES_PER_SECOND: i16 = 180;
pub const CAMERA_BLEND_MAX_FRAMES: u16 = 60;
/// A shot outside a hold or the intro leaves the player's input on: `story lint` warns past this length.
pub const CAMERA_SHOT_FREE_LINT_FRAMES: u32 = 120;

/// Staging (`stage.hold`, `camera.shot`, `actor.perform`): the longest hold, shot and input step, in battle frames.
pub const STAGE_HOLD_MAX_FRAMES: u32 = 600;
pub const CAMERA_SHOT_MAX_FRAMES: u32 = 600;
pub const PERFORM_STEP_MAX_FRAMES: u16 = 300;
pub const PERFORM_MAX_STEPS: usize = 32;
/// `actor.perform turnFrames`: the longest smooth turn.
pub const PERFORM_TURN_MAX_FRAMES: u16 = 120;
/// `camera.shot` limits: distance from the unit, height of the look-at point over it, elevation, field of view.
/// A normal unit is about 20 units tall (its body centre is 10 x its scale above its root), so 10 frames its chest.
pub const CAMERA_DISTANCE_MIN: u16 = 10;
pub const CAMERA_DISTANCE_MAX: u16 = 3000;
pub const CAMERA_HEIGHT_MAX: i16 = 600;
pub const CAMERA_ELEVATION_MAX: i16 = 80;
pub const CAMERA_FOV_MIN: u8 = 10;
pub const CAMERA_FOV_MAX: u8 = 90;
/// `camera.shot roll` (and `to.roll`): the view's tilt in degrees.
pub const CAMERA_ROLL_MAX: i16 = 45;

/// Director mode (R18). `sound.mix`: the level in dB relative to the bus's normal 0 dB (the floor mutes it, as the
/// game's own -90 dB), a fade of at most 10 s.
pub const SOUND_MIX_DB_MIN: i16 = -90;
pub const SOUND_MIX_DB_MAX: i16 = 12;
pub const SOUND_FADE_MAX_FRAMES: u16 = 600;
/// `camera.shake`: the largest offset of the view in map units (a unit is about 20 tall), its rate in Hz.
pub const CAMERA_SHAKE_AMPLITUDE_MAX: u16 = 60;
pub const CAMERA_SHAKE_MAX_FRAMES: u32 = 600;
pub const CAMERA_SHAKE_FREQUENCY_MIN: u8 = 2;
pub const CAMERA_SHAKE_FREQUENCY_MAX: u8 = 30;
pub const CAMERA_SHAKE_FREQUENCY_DEFAULT: u8 = 12;
/// `screen.fade` / `screen.fadeIn`: the fade's length (the game's own fades take 10 frames).
pub const SCREEN_FADE_MAX_FRAMES: u16 = 600;
/// `caption.show`: the longest caption.
pub const CAPTION_MAX_FRAMES: u32 = 600;

pub fn default_opening_hold_frames() -> u32 {
    90
}

pub fn default_grace_frames() -> u32 {
    45
}

pub fn default_max_attackers() -> u8 {
    2
}
