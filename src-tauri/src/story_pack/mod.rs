//! Story pack: the one `.fhm2d` that carries the story mode content as JSON
//! members (`docs/story-mode/story-pack-format.md`).
//!
//! Source tree (named, edited by hand or by the editor):
//!
//! ```text
//! story.json  series/<key>.json  stories/<key>.json  chapters/<key>.json
//! texts/<lang>.json  voice/<BANK>.json  effects/<stem>.efxbn  media/media.json
//! ```
//!
//! Pack (numbered, what the game reads): one top folder holding folder 0
//! (manifest) to folder 7 (media); every JSON member is `<folder>/<flat index>.bin`,
//! its FHM2D item id is the member id, and the member repeats its own kind, key,
//! id and path, so nothing is lost when the file names are dropped. Effect members
//! are raw EFXBN files (`6/<flat index>.efxbn`); the manifest names them and their
//! item id is the effect id of the stem.

pub mod cli;
mod layout;
mod lint;
mod media_probe;
pub mod model;
mod model_cutscene;
mod model_play;
mod template;
mod timeline;
mod units;
mod validate;
mod validate_cutscene;
mod validate_play;
mod voice;

pub use layout::{
    pack_source, read_source, read_source_texts, unpack_pack, validate_source, validate_texts, PackReport, SourceText,
    UnpackReport,
};
pub use lint::{lint_source, lint_texts, LintReport, LintWarning};
pub use media_probe::{probe_media, probe_media_file, refresh_media, MediaFileReport, MediaProbe, MediaReport};
pub use validate::Problem;
pub use template::{new_chapter, NewChapterReport};
pub use timeline::{timeline_report, TimelineReport};
pub use units::{check_units, UnitReport, UnitsReport};
pub use voice::{build_story_voice, VoiceBuildReport, VoiceLineReport};

use crate::format::mission_hash::{family_hash, SCRIPT_PACKAGE_STATE};
use model::{Chapter, MediaBank, MemberKind, PackHeader, Series, Story, TextTable, VoiceBank};

/// The source tree once parsed, before any id or path is assigned.
#[derive(Debug, Clone)]
pub struct StoryPack {
    pub header: PackHeader,
    pub series: Vec<Series>,
    pub stories: Vec<Story>,
    pub chapters: Vec<Chapter>,
    pub texts: Vec<TextTable>,
    pub voices: Vec<VoiceBank>,
    /// Field marker and scene EFXBN files, sorted by stem.
    pub effects: Vec<EffectFile>,
    /// The pictures and movies the cutscenes show (at most one member).
    pub media: Vec<MediaBank>,
}

/// One EFXBN of the pack's `effects` folder.
#[derive(Debug, Clone)]
pub struct EffectFile {
    /// File stem, `eff_story_<name>`.
    pub stem: String,
    pub bytes: Vec<u8>,
}

impl StoryPack {
    /// Keys of one kind in pack order (sorted, the order members are written in).
    pub fn keys(&self, kind: MemberKind) -> Vec<String> {
        let mut keys: Vec<String> = match kind {
            MemberKind::Manifest => vec![self.header.key.clone()],
            MemberKind::Series => self.series.iter().map(|m| m.key.clone()).collect(),
            MemberKind::Story => self.stories.iter().map(|m| m.key.clone()).collect(),
            MemberKind::Chapter => self.chapters.iter().map(|m| m.key.clone()).collect(),
            MemberKind::Text => self.texts.iter().map(|m| m.key.clone()).collect(),
            MemberKind::Voice => self.voices.iter().map(|m| m.key.clone()).collect(),
            MemberKind::Effect => self.effects.iter().map(|m| m.stem.clone()).collect(),
            MemberKind::Media => self.media.iter().map(|m| m.key.clone()).collect(),
        };
        keys.sort();
        keys
    }
}

/// Numeric id of a content key: CRC-32 (zlib) of the upper-case key.
pub fn content_id(key: &str) -> u32 {
    crc32fast::hash(key.to_ascii_uppercase().as_bytes())
}

/// Member id of a key of one kind: effects use the effect registry id, everything else the content id.
pub fn member_id(kind: MemberKind, key: &str) -> u32 {
    match kind {
        MemberKind::Effect => model::effect_id(key),
        _ => content_id(key),
    }
}

/// DPLID of the packed file: the mission script package family hash of the pack key.
pub fn pack_id(pack_key: &str) -> Result<u32, String> {
    family_hash(SCRIPT_PACKAGE_STATE, pack_key)
}
