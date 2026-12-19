//! Cutscenes, story media and the R22 director actions (`docs/story-mode/story-pack-format.md` section 4.7).
//!
//! A cutscene is one authored scene on its own clock: a lead-in (fade on the top layer, the battle frozen, the HUD
//! hidden at full black), a timeline of tracks (shots, cast units, performs, lines, sounds, effects, pictures,
//! movies) and a lead-out (restore, fade in, HUD back, clock on). Pictures and movies are not in the pack: the media
//! member names files the game reads from `data/x64/800etcetera/movie/story/` (EXVS2-POC `game/media`, Media
//! Foundation + XAudio2 + WIC, no USM).

use super::model::{Action, FadeColor, Language, MemberKind};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// The longest cutscene: ten minutes of its own clock (60 frames a second).
pub const CUTSCENE_MAX_FRAMES: u32 = 36_000;
/// The longest lead-in fade and the longest fade back to the battle.
pub const CUTSCENE_FADE_MAX_FRAMES: u16 = 600;
/// The fade back to the battle when a cutscene resumes it and says nothing else.
pub const CUTSCENE_OUT_FRAMES_DEFAULT: u16 = 30;
/// `stage.loseDelayFrames`: a lost battle waits this long before the result, as `stage.winDelayFrames` for a win.
pub const LOSE_DELAY_MIN_FRAMES: u32 = 180;
pub const LOSE_DELAY_MAX_FRAMES: u32 = 900;
/// `time.scale`: the slowest rate (per mille of normal speed) and the longest span in real frames.
pub const TIME_SCALE_MIN_PERMILLE: u16 = 100;
pub const TIME_SCALE_MAX_PERMILLE: u16 = 999;
pub const TIME_SCALE_MAX_FRAMES: u32 = 600;
/// `effect.play` scale (per mille of the authored size).
pub const EFFECT_SCALE_MIN_PERMILLE: u16 = 100;
pub const EFFECT_SCALE_MAX_PERMILLE: u16 = 10_000;
/// `camera.path`: keys and the longest path.
pub const CAMERA_PATH_MIN_KEYS: usize = 2;
pub const CAMERA_PATH_MAX_KEYS: usize = 16;
pub const CAMERA_PATH_MAX_FRAMES: u32 = 1800;
/// `media.image` / `media.clear` fades.
pub const MEDIA_FADE_MAX_FRAMES: u16 = 120;
/// `media.image` pan: the offset (per mille of the screen) and zoom (per mille) bounds.
pub const IMAGE_PAN_OFFSET_MAX: i16 = 500;
pub const IMAGE_ZOOM_MIN_PERMILLE: u16 = 1000;
pub const IMAGE_ZOOM_MAX_PERMILLE: u16 = 3000;
/// The movie spec the game's loader plays (H.264 + AAC in MP4, Media Foundation on every Windows but N editions).
pub const MOVIE_MAX_WIDTH: u32 = 1920;
pub const MOVIE_MAX_HEIGHT: u32 = 1080;
pub const MOVIE_MAX_FPS: u32 = 60;
pub const MOVIE_MAX_FRAMES: u32 = 36_000;
pub const MOVIE_AUDIO_RATE: u32 = 48_000;
pub const MOVIE_AUDIO_CHANNELS: u16 = 2;
/// Pictures: PNG or JPEG up to this many pixels a side.
pub const IMAGE_MAX_SIDE: u32 = 4096;
/// The one media member's key.
pub const MEDIA_BANK_KEY: &str = "media";
/// Where the game reads the media files, relative to `data/x64/`.
pub const MEDIA_GAME_DIR: &str = "800etcetera/movie/story";

/// The battle clock while a cutscene runs: `freeze` keeps the time limit, the clear time and the par where they stood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutsceneClock {
    #[default]
    Freeze,
    Run,
}

/// The battle HUD while a cutscene runs (hidden at full black of the lead-in, or at once without one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutsceneHud {
    #[default]
    Hidden,
    Shown,
}

/// Holding START skips: `never`, `seen` (once the cutscene was watched to its end before), `always`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutsceneSkip {
    Never,
    #[default]
    Seen,
    Always,
}

/// The 2.35:1 bars on the top layer: `none`, one of them, or `both` (user 2026-12-16: configurable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Letterbox {
    #[default]
    None,
    Top,
    Bottom,
    Both,
}

/// What follows the cutscene: the battle `resume`s where it stood, the decided battle `conclude`s (its result
/// pages), or the cutscene ends the battle as a `win` / `lose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutsceneEnd {
    Resume,
    Conclude,
    Win,
    Lose,
}

/// The layer a screen fade draws on: `native` (the battle's own scene fader) or `top` (the media layer, over the
/// whole frame and the HUD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FadeLayer {
    #[default]
    Native,
    Top,
}

/// How a picture or movie fills the screen: `contain` (whole, bars beside it) or `cover` (fills, edges cut).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaFit {
    #[default]
    Contain,
    Cover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaKind {
    Movie,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BattleResult {
    Win,
    Lose,
}

/// `cutscene.play` lead-in: the top layer fades to `color` (per mille `alpha`, default full) over `fade_frames`
/// while the battle holds; the HUD hides at full colour and the cutscene's frame 0 follows.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadIn {
    pub color: FadeColor,
    pub fade_frames: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alpha: Option<u16>,
}

/// One authored scene (chapter `cutscenes`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cutscene {
    pub key: String,
    #[serde(default)]
    pub clock: CutsceneClock,
    #[serde(default)]
    pub hud: CutsceneHud,
    /// Black bars of a 2.35:1 picture on the top layer: none, the top one, the bottom one or both.
    #[serde(default)]
    pub letterbox: Letterbox,
    #[serde(default)]
    pub skip: CutsceneSkip,
    /// The `deploy: cast` actors this cutscene stands on the field at frame 0 (or with an `actor.spawn` track) and
    /// removes at its end.
    #[serde(default)]
    pub cast: Vec<String>,
    pub end: CutsceneEnd,
    /// With `end: resume`: every battle unit goes back to where it stood when the cutscene began (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<bool>,
    /// With `end: resume`: the top layer fades back to the battle over this many frames (default 30).
    #[serde(default, rename = "outFrames", skip_serializing_if = "Option::is_none")]
    pub out_frames: Option<u16>,
    /// The cutscene's own clock length; a movie track stops it until the movie ends.
    pub frames: u32,
    pub tracks: Vec<Track>,
}

impl Cutscene {
    pub fn restores(&self) -> bool {
        self.end == CutsceneEnd::Resume && self.restore.unwrap_or(true)
    }
}

/// One timed action of a cutscene: `{ "frame": n, "op": ..., ...the action's own fields }`.
#[derive(Debug, Clone)]
pub struct Track {
    pub frame: u32,
    pub action: Action,
}

impl Serialize for Track {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let action = serde_json::to_value(&self.action).map_err(serde::ser::Error::custom)?;
        let serde_json::Value::Object(fields) = action else {
            return Err(serde::ser::Error::custom("a track's action must serialize as an object"));
        };
        let mut object = serde_json::Map::new();
        object.insert("frame".to_string(), serde_json::Value::from(self.frame));
        object.extend(fields);
        object.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Track {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut object = serde_json::Map::<String, serde_json::Value>::deserialize(deserializer)?;
        let frame = object.remove("frame").ok_or_else(|| D::Error::missing_field("frame"))?;
        let frame = frame
            .as_u64()
            .and_then(|frame| u32::try_from(frame).ok())
            .ok_or_else(|| D::Error::custom("a track's frame must be a whole number of frames"))?;
        let action = Action::deserialize(serde_json::Value::Object(object)).map_err(D::Error::custom)?;
        Ok(Track { frame, action })
    }
}

/// One key of a `camera.path`: the place filmed and the framing around it (as a `camera.shot` at a place, the
/// azimuth from the map's +Z axis); the eye moves smoothly through the keys.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CameraPathKey {
    pub frame: u32,
    pub pos: [i32; 3],
    pub azimuth: i16,
    pub distance: u16,
    pub height: i16,
    pub elevation: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fov: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll: Option<i16>,
}

/// One end of a picture's slow pan: the centre offset (per mille of the screen, +x right, +y down) and the zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PanPose {
    pub x: i16,
    pub y: i16,
    pub zoom: u16,
}

/// A picture's slow pan and zoom over its frames (smoothstep from `from` to `to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImagePan {
    pub from: PanPose,
    pub to: PanPose,
}

// ── Media member (pack folder 7) ───────────────────────────────────────────

/// The pack's one media member: the pictures and movies its cutscenes show.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaBank {
    pub format: String,
    pub kind: MemberKind,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub items: Vec<MediaItem>,
}

/// One picture or movie. `width` / `height` / `frames` / `audio` are the file's own facts (`fhm2d_tool story media`
/// writes them from the files; `validate --media-dir` checks them).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaItem {
    pub key: String,
    pub kind: MediaKind,
    pub file: MediaFile,
    pub width: u32,
    pub height: u32,
    /// A movie's length in battle frames (60 a second, rounded up); 0 for a picture.
    #[serde(default)]
    pub frames: u32,
    /// A movie with an AAC sound track.
    #[serde(default)]
    pub audio: bool,
}

/// The file under the game's story media folder: one for every language, or one per pack language (no fallback).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MediaFile {
    All(String),
    PerLanguage(BTreeMap<Language, String>),
}

impl MediaFile {
    /// Every file this item names (one, or one per language).
    pub fn files(&self) -> Vec<&str> {
        match self {
            MediaFile::All(file) => vec![file.as_str()],
            MediaFile::PerLanguage(map) => map.values().map(String::as_str).collect(),
        }
    }
}
