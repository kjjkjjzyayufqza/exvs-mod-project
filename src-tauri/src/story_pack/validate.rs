//! Semantic checks of a story pack: ids, references across members and the
//! rules inside each chapter. Every problem is collected; one is enough to refuse
//! the pack (there is no partial build).

use super::model::*;
use super::validate_cutscene::{
    check_chapter_cutscenes, check_cutscene_action, check_cutscene_event, check_media, Media, SCENE_EFFECT_PREFIX,
};
use super::validate_play::{
    check_chapter_play, check_intro_trigger, check_invincible_targets, check_line_kind, check_play_action,
    check_play_condition, check_play_event, check_pools, check_system, need_line, Lines,
};
use super::{content_id, member_id, StoryPack};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The longest chapter a frame value may describe (60 fps x 60 min).
pub(crate) const MAX_FRAMES: u32 = 60 * 60 * 60;
/// Native AI level fields of `sys_0(0x400)` hold 0..9.
const MAX_AI_LEVEL: u8 = 9;
/// Per mille upper bound.
const PERMILLE_MAX: u16 = 1000;
/// The mission board's MISSION 1..5 tags (the director shows one board mission at a time, EXVS2-POC StoryBoard.cpp).
const MAX_BOARD_MISSIONS: usize = 5;
/// The mission board's count digits (Num0..Num10).
const MAX_BOARD_COUNT: usize = 10;

/// One refusal: where it is (`chapter x trigger y`, a file path) and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub at: String,
    pub message: String,
}

pub(crate) struct Problems(Vec<Problem>);

impl Problems {
    pub(crate) fn push(&mut self, at: &str, message: impl AsRef<str>) {
        self.0.push(Problem { at: at.to_string(), message: message.as_ref().to_string() });
    }

    pub(crate) fn into_list(self) -> Vec<Problem> {
        self.0
    }

    pub(crate) fn into_result(self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            let lines: Vec<String> = self.0.iter().map(|p| format!("{}: {}", p.at, p.message)).collect();
            Err(format!(
                "story pack refused, {} problem(s):\n  {}",
                lines.len(),
                lines.join("\n  ")
            ))
        }
    }
}

fn content_key_ok(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
}

pub(crate) fn local_key_ok(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// The one voice bank key: the reserved voice key, stream and pack ids are derived from it (format doc section 3).
const STORY_VOICE_KEY: &str = "STORY_VOICE_0000";

fn check_envelope(
    problems: &mut Problems,
    at: &str,
    format: &str,
    kind: MemberKind,
    expected: MemberKind,
    key: &str,
    id: Option<u32>,
    path: Option<&str>,
    expected_path: &str,
) {
    if format != FORMAT {
        problems.push(at, format!("format {format:?}, expected {FORMAT:?}"));
    }
    if kind != expected {
        problems.push(at, format!("kind {:?} in the {} folder", kind.name(), expected.name()));
    }
    if let Some(id) = id {
        let computed = content_id(key);
        if id != computed {
            problems.push(at, format!("id {id} does not match crc32 of the key ({computed})"));
        }
    }
    if let Some(path) = path {
        if path != expected_path {
            problems.push(at, format!("path {path:?}, expected {expected_path:?}"));
        }
    }
}

/// Checks the whole pack. `expected_paths` maps (kind, key) to the member path it gets.
pub(crate) fn validate_pack(
    pack: &StoryPack,
    expected_paths: &HashMap<(MemberKind, String), String>,
) -> Problems {
    let mut problems = Problems(Vec::new());
    let path_of = |kind: MemberKind, key: &str| {
        expected_paths
            .get(&(kind, key.to_string()))
            .cloned()
            .unwrap_or_default()
    };

    if pack.header.format != FORMAT {
        problems.push("story.json", format!("format must be {FORMAT:?}"));
    }
    if pack.header.kind != "pack" {
        problems.push("story.json", "kind must be \"pack\"");
    }
    if !local_key_ok(&pack.header.key) {
        problems.push("story.json", "key must be lower case letters, digits and _");
    }
    if pack.header.languages.is_empty() {
        problems.push("story.json", "languages must not be empty");
    }
    let languages: BTreeSet<Language> = pack.header.languages.iter().copied().collect();
    if languages.len() != pack.header.languages.len() {
        problems.push("story.json", "a language is listed twice");
    }

    // ids are unique across every member of the pack
    let mut ids: HashMap<u32, String> = HashMap::new();
    let mut claim = |problems: &mut Problems, kind: MemberKind, key: &str| {
        let id = member_id(kind, key);
        let label = format!("{} {key}", kind.name());
        if let Some(previous) = ids.insert(id, label.clone()) {
            problems.push(&label, format!("id {id} collides with {previous}"));
        }
    };

    for series in &pack.series {
        let at = format!("series {}", series.key);
        check_envelope(
            &mut problems,
            &at,
            &series.format,
            series.kind,
            MemberKind::Series,
            &series.key,
            series.id,
            series.path.as_deref(),
            &path_of(MemberKind::Series, &series.key),
        );
        if !content_key_ok(&series.key) {
            problems.push(&at, "key must be lower case letters, digits, . and _");
        }
        claim(&mut problems, MemberKind::Series, &series.key);
        if series.stories.is_empty() {
            problems.push(&at, "stories must not be empty");
        }
    }
    for story in &pack.stories {
        let at = format!("story {}", story.key);
        check_envelope(
            &mut problems,
            &at,
            &story.format,
            story.kind,
            MemberKind::Story,
            &story.key,
            story.id,
            story.path.as_deref(),
            &path_of(MemberKind::Story, &story.key),
        );
        if !content_key_ok(&story.key) {
            problems.push(&at, "key must be lower case letters, digits, . and _");
        }
        claim(&mut problems, MemberKind::Story, &story.key);
        if story.chapters.is_empty() {
            problems.push(&at, "chapters must not be empty");
        }
    }
    for chapter in &pack.chapters {
        let at = format!("chapter {}", chapter.key);
        check_envelope(
            &mut problems,
            &at,
            &chapter.format,
            chapter.kind,
            MemberKind::Chapter,
            &chapter.key,
            chapter.id,
            chapter.path.as_deref(),
            &path_of(MemberKind::Chapter, &chapter.key),
        );
        if !content_key_ok(&chapter.key) {
            problems.push(&at, "key must be lower case letters, digits, . and _");
        }
        claim(&mut problems, MemberKind::Chapter, &chapter.key);
    }
    for text in &pack.texts {
        let at = format!("text {}", text.key);
        check_envelope(
            &mut problems,
            &at,
            &text.format,
            text.kind,
            MemberKind::Text,
            &text.key,
            text.id,
            text.path.as_deref(),
            &path_of(MemberKind::Text, &text.key),
        );
        claim(&mut problems, MemberKind::Text, &text.key);
        if !languages.iter().any(|lang| lang.code() == text.key) {
            problems.push(&at, "is not one of the pack languages");
        }
        for (key, value) in &text.strings {
            if !content_key_ok(key) {
                problems.push(&at, format!("text key {key:?} must be lower case letters, digits, . and _"));
            }
            if value.trim().is_empty() {
                problems.push(&at, format!("text {key:?} is empty"));
            }
        }
    }
    for lang in &languages {
        if !pack.texts.iter().any(|text| text.key == lang.code()) {
            problems.push("texts", format!("no text table for language {}", lang.code()));
        }
    }
    if pack.voices.len() > 1 {
        problems.push("voice", "a pack holds at most one voice bank (one .nus3audio)");
    }
    for voice in &pack.voices {
        let at = format!("voice {}", voice.key);
        check_envelope(
            &mut problems,
            &at,
            &voice.format,
            voice.kind,
            MemberKind::Voice,
            &voice.key,
            voice.id,
            voice.path.as_deref(),
            &path_of(MemberKind::Voice, &voice.key),
        );
        if voice.key != STORY_VOICE_KEY {
            problems.push(&at, format!("key must be {STORY_VOICE_KEY} (the reserved voice ids)"));
        }
        claim(&mut problems, MemberKind::Voice, &voice.key);
        let expected_audio = format!("091waveform/voice/story/{}.nus3audio", voice.key);
        if voice.audio != expected_audio {
            problems.push(&at, format!("audio must be {expected_audio:?}"));
        }
    }

    for bank in &pack.media {
        let at = format!("media {}", bank.key);
        check_envelope(
            &mut problems,
            &at,
            &bank.format,
            bank.kind,
            MemberKind::Media,
            &bank.key,
            bank.id,
            bank.path.as_deref(),
            &path_of(MemberKind::Media, &bank.key),
        );
        claim(&mut problems, MemberKind::Media, &bank.key);
    }
    for effect in &pack.effects {
        if !content_key_ok(&effect.stem) || !effect.stem.starts_with("eff_story_") {
            problems.push("effects", format!("{}: effect stems are eff_story_<lower case name>", effect.stem));
        }
        claim(&mut problems, MemberKind::Effect, &effect.stem);
    }

    let text_keys = all_text_keys(pack, &languages, &mut problems);
    check_tree(pack, &mut problems);
    let lines = check_voice(pack, &text_keys, &mut problems);
    check_system(pack, &text_keys, &lines, &mut problems);
    let media = check_media(pack, &mut problems);
    let effects: BTreeSet<&str> = pack
        .effects
        .iter()
        .map(|effect| effect.stem.as_str())
        .filter(|stem| stem.starts_with(SCENE_EFFECT_PREFIX))
        .collect();
    for chapter in &pack.chapters {
        check_chapter(chapter, &text_keys, &lines, &media, &effects, &mut problems);
    }
    for series in &pack.series {
        let at = format!("series {}", series.key);
        need_text(&mut problems, &at, &series.title, &text_keys);
        if series.ob_series == Some(0) {
            problems.push(&at, "obSeries 0 names no series_list entry (leave it out for no logo)".to_string());
        }
    }
    for story in &pack.stories {
        let at = format!("story {}", story.key);
        need_text(&mut problems, &at, &story.title, &text_keys);
        need_text(&mut problems, &at, &story.synopsis, &text_keys);
    }
    problems
}

/// Text keys present in every language; keys missing from one language are reported.
fn all_text_keys(
    pack: &StoryPack,
    languages: &BTreeSet<Language>,
    problems: &mut Problems,
) -> BTreeSet<String> {
    let mut union: BTreeSet<String> = BTreeSet::new();
    for text in &pack.texts {
        union.extend(text.strings.keys().cloned());
    }
    let mut complete = union.clone();
    for lang in languages {
        if let Some(table) = pack.texts.iter().find(|text| text.key == lang.code()) {
            for key in &union {
                if !table.strings.contains_key(key) {
                    problems.push(&format!("text {}", lang.code()), format!("missing {key:?}"));
                    complete.remove(key);
                }
            }
        }
    }
    complete
}

pub(crate) fn need_text(problems: &mut Problems, at: &str, key: &str, text_keys: &BTreeSet<String>) {
    if !text_keys.contains(key) {
        problems.push(at, format!("text {key:?} is not defined in every language"));
    }
}

/// Every story belongs to exactly one series, every chapter to exactly one story.
fn check_tree(pack: &StoryPack, problems: &mut Problems) {
    let mut series_orders: HashMap<u32, &str> = HashMap::new();
    for series in &pack.series {
        if let Some(previous) = series_orders.insert(series.order, &series.key) {
            problems.push(
                &format!("series {}", series.key),
                format!("order {} is also used by {previous}", series.order),
            );
        }
    }
    let story_keys: BTreeSet<&str> = pack.stories.iter().map(|s| s.key.as_str()).collect();
    let chapter_keys: BTreeSet<&str> = pack.chapters.iter().map(|c| c.key.as_str()).collect();
    let mut story_owner: BTreeMap<&str, &str> = BTreeMap::new();
    for series in &pack.series {
        for story in &series.stories {
            if !story_keys.contains(story.as_str()) {
                problems.push(&format!("series {}", series.key), format!("unknown story {story:?}"));
            } else if let Some(owner) = story_owner.insert(story, &series.key) {
                problems.push(
                    &format!("series {}", series.key),
                    format!("story {story:?} is already listed by series {owner}"),
                );
            }
        }
    }
    for story in &story_keys {
        if !story_owner.contains_key(story) {
            problems.push(&format!("story {story}"), "no series lists it");
        }
    }
    let mut chapter_owner: BTreeMap<&str, &str> = BTreeMap::new();
    for story in &pack.stories {
        for chapter in &story.chapters {
            if !chapter_keys.contains(chapter.as_str()) {
                problems.push(&format!("story {}", story.key), format!("unknown chapter {chapter:?}"));
            } else if let Some(owner) = chapter_owner.insert(chapter, &story.key) {
                problems.push(
                    &format!("story {}", story.key),
                    format!("chapter {chapter:?} is already listed by story {owner}"),
                );
            }
        }
    }
    for chapter in &chapter_keys {
        if !chapter_owner.contains_key(chapter) {
            problems.push(&format!("chapter {chapter}"), "no story lists it");
        }
    }
}

/// Voice entries by key (spoken lines and sound cues); checks speakers and texts.
fn check_voice<'a>(
    pack: &'a StoryPack,
    text_keys: &BTreeSet<String>,
    problems: &mut Problems,
) -> Lines<'a> {
    let mut lines = Lines::new();
    for voice in &pack.voices {
        let at = format!("voice {}", voice.key);
        let mut speakers = BTreeSet::new();
        for speaker in &voice.speakers {
            if !local_key_ok(&speaker.key) || !speakers.insert(speaker.key.as_str()) {
                problems.push(&at, format!("speaker key {:?} is invalid or repeated", speaker.key));
            }
            need_text(problems, &at, &speaker.name, text_keys);
        }
        let mut hashes: HashMap<u32, &str> = HashMap::new();
        for line in &voice.lines {
            if !local_key_ok(&line.key) || lines.insert(line.key.as_str(), line.kind).is_some() {
                problems.push(&at, format!("line key {:?} is invalid or repeated", line.key));
            }
            if let Some(previous) = hashes.insert(content_id(&line.key), &line.key) {
                problems.push(&at, format!("cue hash of {:?} collides with {previous:?}", line.key));
            }
            check_line_kind(line, &speakers, text_keys, problems, &at);
            if line.frames == 0 || line.frames > MAX_FRAMES {
                problems.push(&at, format!("line {:?}: frames must be 1..={MAX_FRAMES}", line.key));
            }
        }
    }
    lines
}

pub(crate) fn frames_ok(problems: &mut Problems, at: &str, what: &str, frames: u32) {
    if frames == 0 || frames > MAX_FRAMES {
        problems.push(at, format!("{what}: frames must be 1..={MAX_FRAMES}"));
    }
}

pub(crate) fn permille_ok(problems: &mut Problems, at: &str, what: &str, value: u16) {
    if value > PERMILLE_MAX {
        problems.push(at, format!("{what}: per mille must be 0..={PERMILLE_MAX}"));
    }
}

fn amount_ok(problems: &mut Problems, at: &str, what: &str, amount: Amount) {
    match amount {
        Amount::Permille(value) if value == 0 || value > PERMILLE_MAX => {
            problems.push(at, format!("{what}: HP per mille must be 1..={PERMILLE_MAX}"))
        }
        Amount::Value(0) => problems.push(at, format!("{what}: HP value must be above 0")),
        _ => {}
    }
}

/// Names declared inside one chapter.
#[derive(Clone)]
pub(crate) struct Scope<'a> {
    pub(crate) win_delay_frames: u32,
    pub(crate) actors: HashMap<&'a str, &'a Actor>,
    pub(crate) areas: BTreeSet<&'a str>,
    pub(crate) paths: BTreeSet<&'a str>,
    pub(crate) objectives: BTreeSet<&'a str>,
    pub(crate) phases: BTreeSet<&'a str>,
    /// The phase the director begins at GO.
    pub(crate) first_phase: Option<&'a str>,
    /// Areas with an explicit marker kind.
    pub(crate) marked_areas: BTreeSet<&'a str>,
    pub(crate) cutscenes: BTreeMap<&'a str, &'a Cutscene>,
    pub(crate) media: Media<'a>,
    /// The pack's scene effect stems (`effect.play`).
    pub(crate) effects: BTreeSet<&'a str>,
    /// The `deploy: cast` actors this place may name (the cast of the cutscene whose tracks are checked).
    pub(crate) cast_ok: BTreeSet<&'a str>,
    /// Checking a cutscene's track (the player's seat may perform, media may show).
    pub(crate) in_track: bool,
}

impl<'a> Scope<'a> {
    /// The scope of one cutscene's tracks: its cast may be named.
    pub(crate) fn for_cutscene(&self, cast: BTreeSet<&'a str>) -> Scope<'a> {
        Scope { cast_ok: cast, in_track: true, ..self.clone() }
    }
}

/// What the triggers of one chapter set, read, start, use and spawn.
#[derive(Default)]
pub(crate) struct Uses<'a> {
    pub(crate) flags_set: BTreeSet<&'a str>,
    pub(crate) flags_read: BTreeSet<&'a str>,
    pub(crate) timers_started: BTreeSet<&'a str>,
    pub(crate) timers_used: BTreeSet<&'a str>,
    pub(crate) spawned: BTreeSet<&'a str>,
    pub(crate) pools_started: BTreeSet<&'a str>,
    pub(crate) pools_used: BTreeSet<&'a str>,
    pub(crate) invincible_on: BTreeSet<&'a str>,
    pub(crate) invincible_off: BTreeSet<&'a str>,
}

fn unique<'a>(
    problems: &mut Problems,
    at: &str,
    what: &str,
    keys: impl Iterator<Item = &'a str>,
) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    for key in keys {
        if !local_key_ok(key) {
            problems.push(at, format!("{what} key {key:?} must be lower case letters, digits and _"));
        }
        if !seen.insert(key) {
            problems.push(at, format!("{what} key {key:?} is repeated"));
        }
    }
    seen
}

/// Scene code of the loading briefing: a letter A..D or F, a hyphen and a number 1..99.
fn scene_code_ok(code: &str) -> bool {
    let bytes = code.as_bytes();
    let number_ok = match bytes.get(2..) {
        Some([first]) => (b'1'..=b'9').contains(first),
        Some([first, second]) => (b'1'..=b'9').contains(first) && second.is_ascii_digit(),
        _ => false,
    };
    matches!(bytes.first(), Some(b'A'..=b'D' | b'F')) && bytes.get(1) == Some(&b'-') && number_ok
}

/// The loading briefing: up to two boss and three enemy frames, at least one, each an enemy actor listed once.
fn check_loading_screen(screen: &LoadingScreen, scope: &Scope, problems: &mut Problems, at: &str) {
    let at = format!("{at} loadingScreen");
    if !scene_code_ok(&screen.code) {
        problems.push(&at, format!("code {:?} must be a letter A..D or F, a hyphen and a number 1..99", screen.code));
    }
    if screen.bosses.len() > BRIEFING_BOSS_FRAMES
        || screen.enemies.len() > BRIEFING_ENEMY_FRAMES
        || (screen.bosses.is_empty() && screen.enemies.is_empty())
    {
        problems.push(&at, "holds up to 2 bosses and 3 enemies, at least one frame");
    }
    let mut listed = BTreeSet::new();
    for frame in screen.bosses.iter().chain(&screen.enemies) {
        let enemy = scope.actors.get(frame.actor.as_str()).is_some_and(|actor| {
            actor.team == Team::Enemy && matches!(actor.unit, UnitRef::Id(_)) && actor.deploy != Deploy::Cast
        });
        if !enemy {
            problems.push(&at, format!("actor {:?} must be an enemy actor of the chapter", frame.actor));
        }
        if !listed.insert(frame.actor.as_str()) {
            problems.push(&at, format!("actor {:?} is listed twice", frame.actor));
        }
    }
}

fn check_chapter<'a>(
    chapter: &'a Chapter,
    text_keys: &BTreeSet<String>,
    lines: &Lines,
    media: &Media<'a>,
    effects: &BTreeSet<&'a str>,
    problems: &mut Problems,
) {
    let at = format!("chapter {}", chapter.key);
    need_text(problems, &at, &chapter.title, text_keys);
    need_text(problems, &at, &chapter.briefing, text_keys);

    let stage = &chapter.stage;
    frames_ok(problems, &at, "stage.timeLimitFrames", stage.time_limit_frames);
    if stage.teams.player.cost == 0 {
        problems.push(&at, "stage.teams.player.cost must be above 0");
    }
    if let MachineRule::Fixed { unit: 0 } = stage.machine {
        problems.push(&at, "stage.machine.unit must be a unit id");
    }

    unique(problems, &at, "actor", chapter.actors.iter().map(|a| a.key.as_str()));
    let scope = Scope {
        win_delay_frames: stage.win_delay_frames.unwrap_or(DEFAULT_WIN_DELAY_FRAMES),
        actors: chapter.actors.iter().map(|a| (a.key.as_str(), a)).collect(),
        areas: unique(problems, &at, "area", chapter.areas.iter().map(|a| a.key.as_str())),
        paths: unique(problems, &at, "path", chapter.paths.iter().map(|p| p.key.as_str())),
        objectives: unique(problems, &at, "objective", chapter.objectives.iter().map(|o| o.key.as_str())),
        phases: chapter.phases.iter().map(|p| p.key.as_str()).collect(),
        first_phase: chapter.phases.first().map(|p| p.key.as_str()),
        marked_areas: chapter.areas.iter().filter(|a| a.marker.is_some()).map(|a| a.key.as_str()).collect(),
        cutscenes: chapter.cutscenes.iter().map(|c| (c.key.as_str(), c)).collect(),
        media: media.clone(),
        effects: effects.clone(),
        cast_ok: BTreeSet::new(),
        in_track: false,
    };
    unique(problems, &at, "trigger", chapter.triggers.iter().map(|t| t.key.as_str()));

    check_actors(chapter, problems, &at);
    check_loading_screen(&chapter.loading_screen, &scope, problems, &at);
    for area in &chapter.areas {
        if area.radius == 0 {
            problems.push(&at, format!("area {}: radius must be above 0", area.key));
        }
        match area.shape {
            AreaShape::Sphere if area.height != 0 => {
                problems.push(&at, format!("area {}: a sphere has no height", area.key))
            }
            AreaShape::Cylinder if area.height == 0 => {
                problems.push(&at, format!("area {}: a cylinder needs a height", area.key))
            }
            _ => {}
        }
    }
    for path in &chapter.paths {
        if path.points.is_empty() {
            problems.push(&at, format!("path {}: needs at least one point", path.key));
        }
    }
    let mut uses = Uses::default();
    check_objectives(chapter, &scope, text_keys, problems, &at, &mut uses);
    check_chapter_play(chapter, &scope, text_keys, problems, &at);
    for variant in &chapter.variants {
        uses.flags_set.extend(variant.flags.iter().map(String::as_str));
    }

    for trigger in &chapter.triggers {
        let tat = format!("{at} trigger {}", trigger.key);
        check_event(&trigger.when, &scope, lines, problems, &tat, &mut uses);
        for condition in &trigger.conditions {
            check_condition(condition, &scope, problems, &tat, &mut uses);
        }
        if trigger.actions.is_empty() {
            problems.push(&tat, "do must not be empty");
        }
        for action in &trigger.actions {
            check_action(action, &scope, text_keys, lines, problems, &tat, &mut uses);
        }
        if matches!(trigger.when, Event::BattleIntro) {
            check_intro_trigger(trigger, &scope, problems, &tat);
        }
    }
    for flag in uses.flags_read.difference(&uses.flags_set) {
        problems.push(&at, format!("flag {flag:?} is read but never set"));
    }
    for timer in uses.timers_used.difference(&uses.timers_started) {
        problems.push(&at, format!("timer {timer:?} is used but never started"));
    }
    check_chapter_cutscenes(chapter, &scope, text_keys, lines, problems, &at, &mut uses);
    check_pools(&uses, problems, &at);
    check_invincible_targets(chapter, &uses, problems, &at);
    for actor in &chapter.actors {
        let by_action = uses.spawned.contains(actor.key.as_str());
        match actor.deploy {
            Deploy::Trigger if !by_action => problems.push(
                &at,
                format!("actor {} deploys by trigger but no action spawns it", actor.key),
            ),
            Deploy::Start if by_action => problems.push(
                &at,
                format!("actor {} deploys at the start and is spawned again by an action", actor.key),
            ),
            _ => {}
        }
    }
    for edit in &chapter.stage_edits {
        if edit.tag.0 == 0 {
            problems.push(&at, "stageEdits: tag must be a stage part model tag");
        }
    }
}

fn check_actors(chapter: &Chapter, problems: &mut Problems, at: &str) {
    let seats = |seat: Seat| {
        chapter
            .actors
            .iter()
            .filter(|a| a.unit == UnitRef::Seat(seat))
            .collect::<Vec<_>>()
    };
    let players = seats(Seat::Player);
    let partners = seats(Seat::Partner);
    if players.len() != 1 {
        problems.push(at, "exactly one actor must have unit \"player\"");
    }
    let partner_wanted = chapter.stage.partner != PartnerRule::None;
    if partner_wanted != (partners.len() == 1) || partners.len() > 1 {
        problems.push(at, "one actor with unit \"partner\" exactly when stage.partner is cpu");
    }
    for seat_actor in players.iter().chain(partners.iter()) {
        if seat_actor.team != Team::Player || seat_actor.deploy != Deploy::Start {
            problems.push(
                at,
                format!("actor {}: the player / partner seat is team player and deploys at the start", seat_actor.key),
            );
        }
        // Every official seat row stands (initial action 0, 1 frame; 398 / 398 in the mission scripts): another
        // initial action keeps moving the seat through the READY intro, and GO puts it back on its spawn.
        let entry = &seat_actor.spawn.entry;
        if entry.style != EntryStyle::Stand || entry.frames != 1 {
            problems.push(
                at,
                format!("actor {}: the player / partner seat enters with style stand and frames 1", seat_actor.key),
            );
        }
    }
    for actor in &chapter.actors {
        let aat = format!("{at} actor {}", actor.key);
        if let UnitRef::Id(0) = actor.unit {
            problems.push(&aat, "unit must be a unit id, \"player\" or \"partner\"");
        }
        if actor.ai_level > MAX_AI_LEVEL {
            problems.push(&aat, format!("aiLevel must be 0..={MAX_AI_LEVEL}"));
        }
        if actor.spawn.facing >= 360 {
            problems.push(&aat, "spawn.facing must be 0..=359 degrees");
        }
        frames_ok(problems, &aat, "spawn.entry", actor.spawn.entry.frames);
        if let Some(hp) = actor.start.hp {
            amount_ok(problems, &aat, "start.hp", hp);
        }
        if let Some(ex) = actor.start.ex_permille {
            permille_ok(problems, &aat, "start.exPermille", ex);
        }
        if actor.start.awaken.is_some() && actor.start.ex_permille.is_some() {
            problems.push(&aat, "start.awaken fills the gauge itself: give start.exPermille or start.awaken");
        }
        match actor.role {
            Role::Boss if actor.team != Team::Enemy => problems.push(&aat, "a boss is team enemy"),
            Role::Protect | Role::Escort if actor.team == Team::Enemy => {
                problems.push(&aat, "a protected or escorted actor is team player or ally")
            }
            Role::Escort if is_assist_unit(&actor.unit) => {
                problems.push(&aat, "an escorted actor moves: an assist-only unit cannot")
            }
            _ => {}
        }
    }
}

/// Whether the in-battle mission board shows the objective: primary, not hidden, and a goal that can be met (protect,
/// timeUnder and noDamage can only fail and stay on the info bars).
fn on_board(objective: &Objective) -> bool {
    objective.primary
        && !objective.hidden
        && !matches!(objective.goal, Goal::Protect { .. } | Goal::TimeUnder { .. } | Goal::NoDamage { .. })
}

fn check_objectives<'a>(
    chapter: &'a Chapter,
    scope: &Scope,
    text_keys: &BTreeSet<String>,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    if !chapter.objectives.iter().any(|o| o.primary) {
        problems.push(at, "at least one objective must be primary");
    }
    for objective in chapter.objectives.iter().filter(|o| on_board(o)) {
        let total = match &objective.goal {
            Goal::Destroy { actors } => actors.len(),
            Goal::DestroyCount { count, .. } => *count as usize,
            _ => 0,
        };
        if total > MAX_BOARD_COUNT {
            problems.push(
                &format!("{at} objective {}", objective.key),
                format!("a mission board objective counts {total}; the board counts up to {MAX_BOARD_COUNT}"),
            );
        }
    }
    let board_missions = chapter.objectives.iter().filter(|o| on_board(o)).count();
    if board_missions > MAX_BOARD_MISSIONS {
        problems.push(
            at,
            &format!(
                "{board_missions} mission board objectives (primary, not hidden, can be met); the board holds {MAX_BOARD_MISSIONS}"
            ),
        );
    }
    for objective in &chapter.objectives {
        let oat = format!("{at} objective {}", objective.key);
        need_text(problems, &oat, &objective.caption, text_keys);
        match &objective.goal {
            Goal::Destroy { actors } | Goal::Protect { actors } => {
                if actors.is_empty() {
                    problems.push(&oat, "actors must not be empty");
                }
                for actor in actors {
                    need_actor(problems, &oat, scope, actor);
                }
            }
            Goal::DestroyCount { count, .. } if *count == 0 => {
                problems.push(&oat, "count must be above 0")
            }
            Goal::DestroyCount { .. } => {}
            Goal::Survive { frames } => frames_ok(problems, &oat, "survive", *frames),
            Goal::Escort { actor, area, .. } => {
                need_actor(problems, &oat, scope, actor);
                need(problems, &oat, "area", &scope.areas, area);
            }
            Goal::Capture { area, frames, .. } => {
                need(problems, &oat, "area", &scope.areas, area);
                frames_ok(problems, &oat, "capture", *frames);
            }
            Goal::Boss { actor, .. } => {
                need_actor(problems, &oat, scope, actor);
                if scope.actors.get(actor.as_str()).map(|a| a.role) != Some(Role::Boss) {
                    problems.push(&oat, format!("actor {actor:?} must have role boss"));
                }
            }
            Goal::Flag { flag } => {
                uses.flags_read.insert(flag.as_str());
            }
            // Checked with the play fields (validate_play.rs).
            Goal::Reach { .. } | Goal::Pursuit { .. } | Goal::TimeUnder { .. } | Goal::NoDamage { .. } => {}
        }
    }
}

pub(crate) fn need(problems: &mut Problems, at: &str, what: &str, names: &BTreeSet<&str>, name: &str) {
    if !names.contains(name) {
        problems.push(at, format!("unknown {what} {name:?}"));
    }
}

/// `actor.setAi` drives a CPU: the player's seat is refused, and a target is one the unit can lock, a unit of the other
/// side.
fn check_ai(problems: &mut Problems, at: &str, scope: &Scope, actor: &str, target: Option<&str>) {
    let Some(unit) = scope.actors.get(actor) else {
        return;
    };
    if unit.unit == UnitRef::Seat(Seat::Player) {
        problems.push(at, format!("actor.setAi: {actor} is driven by a player, not a CPU"));
    }
    if is_assist_unit(&unit.unit) {
        problems.push(at, format!("actor.setAi: {actor} is an assist-only unit (no CPU AI)"));
    }
    if let Some(aim) = target.and_then(|target| scope.actors.get(target)) {
        if (unit.team == Team::Enemy) == (aim.team == Team::Enemy) {
            problems.push(at, format!("actor.setAi: target {} is on the side of {actor}", aim.key));
        }
    }
}

/// A forced move (actor.retreat / actor.moveTo) drives the unit's CPU (it rises on its own jump, then is carried while
/// its CPU could act), so the player's seat cannot be moved.
fn check_cpu_move(problems: &mut Problems, at: &str, scope: &Scope, actor: &str) {
    let Some(unit) = scope.actors.get(actor) else {
        return;
    };
    if unit.unit == UnitRef::Seat(Seat::Player) {
        problems.push(
            at,
            format!("actor.retreat / actor.moveTo: {actor} is driven by a player, not a CPU"),
        );
    }
    if is_assist_unit(&unit.unit) {
        problems.push(
            at,
            format!("actor.retreat / actor.moveTo: {actor} is an assist-only unit (no controls to rise on)"),
        );
    }
}

pub(crate) fn need_actor(problems: &mut Problems, at: &str, scope: &Scope, actor: &str) {
    match scope.actors.get(actor) {
        None => problems.push(at, format!("unknown actor {actor:?}")),
        Some(unit) if unit.deploy == Deploy::Cast && !scope.cast_ok.contains(actor) => problems.push(
            at,
            format!("actor {actor} deploys cast: only the tracks of a cutscene that casts it may name it"),
        ),
        Some(_) => {}
    }
}

fn need_occupant(problems: &mut Problems, at: &str, scope: &Scope, who: &Occupant) {
    if let Occupant::Actor(actor) = who {
        need_actor(problems, at, scope, actor);
    }
}

fn need_objective(problems: &mut Problems, at: &str, scope: &Scope, objective: &str) {
    need(problems, at, "objective", &scope.objectives, objective);
}

fn check_event<'a>(
    event: &'a Event,
    scope: &Scope,
    lines: &Lines,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    match event {
        Event::StageStart | Event::BattleIntro | Event::BattleGo => {}
        Event::TimeAt { frames } | Event::TimeEvery { frames } => frames_ok(problems, at, "time", *frames),
        Event::TimerDone { timer } => {
            uses.timers_used.insert(timer.as_str());
        }
        Event::ActorSpawned { actor } | Event::ActorEscaped { actor } => need_actor(problems, at, scope, actor),
        Event::ActorDestroyed { .. } => check_cutscene_event(event, scope, problems, at),
        Event::ActorHpBelow { actor, permille } => {
            need_actor(problems, at, scope, actor);
            if *permille == 0 || *permille > PERMILLE_MAX {
                problems.push(at, format!("actor.hpBelow per mille must be 1..={PERMILLE_MAX}"));
            }
        }
        Event::AreaEntered { area, who } | Event::AreaLeft { area, who } => {
            need(problems, at, "area", &scope.areas, area);
            need_occupant(problems, at, scope, who);
        }
        Event::AreaHeld { area, frames, .. } => {
            need(problems, at, "area", &scope.areas, area);
            frames_ok(problems, at, "area.held", *frames);
        }
        Event::TeamCountBelow { count, .. } => {
            if *count == 0 {
                problems.push(at, "team.countBelow count must be above 0");
            }
        }
        Event::FlagSet { flag } => {
            uses.flags_read.insert(flag.as_str());
        }
        Event::ObjectiveCompleted { objective } | Event::ObjectiveFailed { objective } => {
            need_objective(problems, at, scope, objective)
        }
        Event::VoiceFinished { line } => {
            if !lines.contains_key(line.as_str()) {
                problems.push(at, format!("unknown voice line {line:?}"));
            }
        }
        Event::PhaseBegun { .. }
        | Event::ActorDamaged { .. }
        | Event::ActorPerformFinished { .. }
        | Event::PoolEmpty { .. } => check_play_event(event, scope, problems, at, uses),
        Event::ActorDown { .. }
        | Event::BattleDecided { .. }
        | Event::CutsceneFinished { .. }
        | Event::MediaFinished { .. } => check_cutscene_event(event, scope, problems, at),
    }
}

fn check_condition<'a>(
    condition: &'a Condition,
    scope: &Scope,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    match condition {
        Condition::All { of } | Condition::Any { of } => {
            if of.is_empty() {
                problems.push(at, "all / any needs at least one condition");
            }
            for inner in of {
                check_condition(inner, scope, problems, at, uses);
            }
        }
        Condition::Not { of } => check_condition(of, scope, problems, at, uses),
        Condition::Flag { flag, .. } => {
            uses.flags_read.insert(flag.as_str());
        }
        Condition::ActorAlive { actor, .. } => need_actor(problems, at, scope, actor),
        Condition::ActorHp { actor, permille, .. } => {
            need_actor(problems, at, scope, actor);
            permille_ok(problems, at, "actor.hp", *permille);
        }
        Condition::TeamAlive { .. } => {}
        Condition::Time { frames, .. } => {
            if *frames > MAX_FRAMES {
                problems.push(at, format!("time frames must be 0..={MAX_FRAMES}"));
            }
        }
        Condition::AreaContains { area, who } => {
            need(problems, at, "area", &scope.areas, area);
            need_occupant(problems, at, scope, who);
        }
        Condition::ObjectiveIs { objective, .. } => need_objective(problems, at, scope, objective),
        Condition::PlayerUnit { .. } | Condition::Variant { .. } => check_play_condition(condition, problems, at),
    }
}

pub(crate) fn check_action<'a>(
    action: &'a Action,
    scope: &Scope,
    text_keys: &BTreeSet<String>,
    lines: &Lines,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    match action {
        Action::ActorSpawn { actor } => {
            need_actor(problems, at, scope, actor);
            uses.spawned.insert(actor.as_str());
        }
        Action::WaveSpawn { actors } => {
            if actors.is_empty() {
                problems.push(at, "wave.spawn needs actors");
            }
            for actor in actors {
                need_actor(problems, at, scope, actor);
                uses.spawned.insert(actor.as_str());
            }
        }
        Action::ActorSetInvincible { actor, on } => {
            need_actor(problems, at, scope, actor);
            if *on {
                uses.invincible_on.insert(actor.as_str());
            } else {
                uses.invincible_off.insert(actor.as_str());
            }
        }
        Action::ActorDespawn { actor } | Action::ActorAwaken { actor, .. } | Action::ActorEndAwaken { actor } => {
            need_actor(problems, at, scope, actor)
        }
        Action::ActorSetHp { actor, hp } => {
            need_actor(problems, at, scope, actor);
            amount_ok(problems, at, "actor.setHp", *hp);
        }
        Action::ActorSetEx { actor, permille, .. } => {
            need_actor(problems, at, scope, actor);
            permille_ok(problems, at, "actor.setEx", *permille);
        }
        Action::ActorRetreat { actor, path, speed, .. } | Action::ActorMoveTo { actor, path, speed } => {
            need_actor(problems, at, scope, actor);
            need(problems, at, "path", &scope.paths, path);
            check_cpu_move(problems, at, scope, actor);
            if let Some(speed) = speed {
                if !(MOVE_SPEED_MIN..=MOVE_SPEED_MAX).contains(speed) {
                    problems.push(
                        at,
                        format!("speed {speed} is outside {MOVE_SPEED_MIN}..={MOVE_SPEED_MAX} units per second"),
                    );
                }
            }
        }
        Action::ActorSetAi { actor, target, .. } => {
            need_actor(problems, at, scope, actor);
            if let Some(target) = target {
                need_actor(problems, at, scope, target);
            }
            check_ai(problems, at, scope, actor, target.as_deref());
        }
        Action::ObjectiveShow { objective }
        | Action::ObjectiveComplete { objective }
        | Action::ObjectiveFail { objective } => need_objective(problems, at, scope, objective),
        Action::FlagSet { flag } | Action::FlagClear { flag } => {
            uses.flags_set.insert(flag.as_str());
        }
        Action::TimerStart { timer, frames } => {
            frames_ok(problems, at, "timer.start", *frames);
            uses.timers_started.insert(timer.as_str());
        }
        Action::TimerStop { timer } => {
            uses.timers_used.insert(timer.as_str());
        }
        Action::Wait { frames } => frames_ok(problems, at, "wait", *frames),
        Action::BgmPlay { bgm, .. } => {
            if bgm.0 == 0 {
                problems.push(at, "bgm.play needs a bgm hash");
            }
        }
        Action::VoicePlay { line, actor, .. } => {
            need_line(problems, at, lines, line, LineKind::Line);
            if let Some(actor) = actor {
                need_actor(problems, at, scope, actor);
            }
        }
        Action::MessageShow { text, .. } => {
            need_text(problems, at, text, text_keys);
        }
        Action::StagePart { tag, .. } => {
            if tag.0 == 0 {
                problems.push(at, "stage.part needs a model tag");
            }
        }
        Action::EffectSpawn { actor, row, at: place } => {
            need_actor(problems, at, scope, actor);
            if row.0 == 0 {
                problems.push(at, "effect.spawn needs a bullet row");
            }
            let given = [place.pos.is_some(), place.area.is_some(), place.actor.is_some()]
                .into_iter()
                .filter(|given| *given)
                .count();
            if given != 1 {
                problems.push(at, "effect.spawn: at is exactly one of pos, area, actor");
            }
            if let Some(area) = &place.area {
                need(problems, at, "area", &scope.areas, area);
            }
            if let Some(actor) = &place.actor {
                need_actor(problems, at, scope, actor);
            }
        }
        // Where battle.countdown may stand is a chapter rule (validate_play.rs check_countdown).
        Action::TeamSetCost { .. }
        | Action::BattleWin
        | Action::BattleLose
        | Action::BattleCountdown
        | Action::BattleStart => {}
        Action::PhaseBegin { .. }
        | Action::PoolStart { .. }
        | Action::PoolStop { .. }
        | Action::ActorAddHp { .. }
        | Action::ActorAddEx { .. }
        | Action::HazardStrike { .. }
        | Action::AreaMark { .. }
        | Action::VoicePool { .. }
        | Action::SfxPlay { .. }
        | Action::Warning { .. }
        | Action::StageHold { .. }
        | Action::CameraShot { .. }
        | Action::ActorPerform { .. }
        | Action::ActorKill { .. }
        | Action::ActorFinish { .. }
        | Action::SoundMix { .. }
        | Action::SoundReset { .. }
        | Action::CameraShake { .. }
        | Action::ScreenFade { .. }
        | Action::ScreenFadeIn { .. }
        | Action::CaptionShow { .. }
        | Action::ActorPlace { .. } => check_play_action(action, scope, text_keys, lines, problems, at, uses),
        Action::StageRelease | Action::CameraRelease => {}
        Action::CutscenePlay { .. }
        | Action::HudHide
        | Action::HudShow
        | Action::ActorVisible { .. }
        | Action::TimeScale { .. }
        | Action::EffectPlay { .. }
        | Action::CameraPath { .. }
        | Action::MediaImage { .. }
        | Action::MediaMovie { .. }
        | Action::MediaClear { .. } => check_cutscene_action(action, scope, problems, at),
    }
}

/// Names of the two pack tracks after the line tracks of a story `.nus3audio`: the voice order table pack and the
/// bank pack the game side hands to the resource manager.
pub(crate) const VOT_PACK_TRACK: &str = "__story_vot_pack";
pub(crate) const BANK_PACK_TRACK: &str = "__story_bank_pack";

/// A built story `.nus3audio`: the line tracks in voice member order, then the two pack tracks.
pub(crate) fn check_story_audio(voice: &VoiceBank, track_names: &[String]) -> Result<(), String> {
    let lines = voice.lines.len();
    if track_names.len() != lines + 2
        || track_names[lines] != VOT_PACK_TRACK
        || track_names[lines + 1] != BANK_PACK_TRACK
    {
        return Err(format!(
            "voice {}: the .nus3audio must hold the {lines} line tracks then {VOT_PACK_TRACK} and {BANK_PACK_TRACK}              (build it with story voice-build)",
            voice.key
        ));
    }
    check_audio_tracks(voice, &track_names[..lines])
}

/// Compares the voice member with the track list of its `.nus3audio`.
pub(crate) fn check_audio_tracks(voice: &VoiceBank, track_names: &[String]) -> Result<(), String> {
    let lines: Vec<&str> = voice.lines.iter().map(|line| line.key.as_str()).collect();
    let tracks: Vec<String> = track_names.iter().map(|name| name.to_ascii_lowercase()).collect();
    if lines.len() != tracks.len() {
        return Err(format!(
            "voice {}: {} lines but the .nus3audio has {} tracks",
            voice.key,
            lines.len(),
            tracks.len()
        ));
    }
    for (index, (line, track)) in lines.iter().zip(&tracks).enumerate() {
        if line != track {
            return Err(format!(
                "voice {}: line {index} is {line:?} but track {index} is {track:?}",
                voice.key
            ));
        }
    }
    Ok(())
}
