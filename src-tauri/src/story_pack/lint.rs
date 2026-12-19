//! `fhm2d_tool story lint`: design warnings on a valid source tree (story mode game design,
//! EXVS2-POC `docs/agent-sessions/story-mode/game-design.md` section 9.1). `validate` refuses a pack;
//! `lint` only reports what makes a chapter less readable, less fair or slower than its tempo, with the
//! place it comes from. Each warning can be accepted by the author.

use super::model::*;
use super::layout::{read_source_from, validate_texts, SourceText};
use super::{validate_source, StoryPack};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Time limit against par: below this the clock decides too many plays, above it it is no pressure.
const PAR_RATIO_MIN: f64 = 1.5;
const PAR_RATIO_MAX: f64 = 2.5;
/// Marker effects alive at once (performance and readability budget of the marker contract).
const MARKER_BUDGET: usize = 6;
/// Units on the field at once (both sides, seats included) before the battle gets crowded.
const UNIT_BUDGET: usize = 8;
/// Caption reading speed: characters per second for CJK and for other scripts.
const CJK_CHARS_PER_SECOND: f64 = 12.0;
const LATIN_CHARS_PER_SECOND: f64 = 15.0;
/// The caption plate holds two lines.
const CJK_CAPTION_CHARS: usize = 48;
const LATIN_CAPTION_CHARS: usize = 96;
/// Chapters of one tempo in a row before the story feels flat.
const TEMPO_RUN: usize = 3;
/// The field's wall (the stage's border collision) held units at about 491 from the centre on the OB stage checked
/// (EXVS2-POC `plan.md` section 6): a spawn, an area or a move point farther out may lie beyond it. A retreat may aim
/// beyond: it leaves the field at the wall.
const FIELD_EDGE: i32 = 480;
/// The stage's ceiling held carried units at about y 500 on Side 7 (EXVS2-POC `plan.md` section 6, C10): a path point
/// higher up is flown at the ceiling instead.
const STAGE_CEILING: i32 = 480;
/// The longest staging hold that does not stall the fight.
const STAGE_HOLD_COMFORT_FRAMES: u32 = 360;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintWarning {
    pub at: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintReport {
    pub pack_key: String,
    pub chapters: usize,
    pub warnings: Vec<LintWarning>,
}

struct Warnings(Vec<LintWarning>);

impl Warnings {
    fn push(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.0.push(LintWarning { at: at.into(), message: message.into() });
    }
}

/// Validates the source tree, then lints it.
pub fn lint_source(root: &Path) -> Result<LintReport, String> {
    Ok(lint_pack(&validate_source(root, None)?))
}

/// Lints a source tree given as member texts (the editor's buffers); a tree with validation problems is refused.
pub fn lint_texts(root: &Path, files: &[SourceText]) -> Result<LintReport, String> {
    let problems = validate_texts(root, files);
    if !problems.is_empty() {
        return Err(format!("{} validation problem(s): fix them before the lint", problems.len()));
    }
    Ok(lint_pack(&read_source_from(root, files)?))
}

fn lint_pack(pack: &StoryPack) -> LintReport {
    let mut warnings = Warnings(Vec::new());
    lint_stories(pack, &mut warnings);
    for chapter in &pack.chapters {
        lint_chapter(pack, chapter, &mut warnings);
    }
    LintReport { pack_key: pack.header.key.clone(), chapters: pack.chapters.len(), warnings: warnings.0 }
}

fn chapter_of<'a>(pack: &'a StoryPack, key: &str) -> Option<&'a Chapter> {
    pack.chapters.iter().find(|c| c.key == key)
}

/// Across a story: tempo runs and repeated hooks.
fn lint_stories(pack: &StoryPack, warnings: &mut Warnings) {
    for story in &pack.stories {
        let at = format!("story {}", story.key);
        let chapters: Vec<&Chapter> = story.chapters.iter().filter_map(|key| chapter_of(pack, key)).collect();
        for window in chapters.windows(TEMPO_RUN) {
            if window.iter().all(|c| c.tempo == window[0].tempo) {
                warnings.push(
                    &at,
                    format!(
                        "{TEMPO_RUN} {} chapters in a row ({} .. {}): alternate fast and slow chapters",
                        window[0].tempo.name(),
                        window[0].key,
                        window[TEMPO_RUN - 1].key
                    ),
                );
            }
        }
        let mut hooks: BTreeMap<String, &str> = BTreeMap::new();
        for chapter in &chapters {
            let hook = chapter.hook.trim().to_lowercase();
            if let Some(previous) = hooks.insert(hook, &chapter.key) {
                warnings.push(&at, format!("chapters {previous} and {} share the same hook", chapter.key));
            }
        }
    }
}

fn lint_chapter(pack: &StoryPack, chapter: &Chapter, warnings: &mut Warnings) {
    let at = format!("chapter {}", chapter.key);
    lint_clock(chapter, warnings, &at);
    lint_opening(chapter, warnings, &at);
    lint_waits(chapter, warnings, &at);
    lint_staging(chapter, warnings, &at);
    lint_assist_units(chapter, warnings, &at);
    lint_spawns(chapter, warnings, &at);
    lint_budgets(chapter, warnings, &at);
    lint_objectives(chapter, warnings, &at);
    lint_field(chapter, warnings, &at);
    lint_captions(pack, chapter, warnings, &at);
    lint_cutscenes(chapter, warnings, &at);
}

/// A cutscene the player cannot skip repeats on every retry: past CUTSCENE_UNSKIPPABLE_FRAMES it is a warning. A
/// camera shot or path that runs past the cutscene's end is cut by it. `outFrames: 0` gives the battle back in a hard
/// cut.
fn lint_cutscenes(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    const CUTSCENE_UNSKIPPABLE_FRAMES: u32 = 1800;
    for cutscene in &chapter.cutscenes {
        let cat = format!("{at} cutscene {}", cutscene.key);
        if cutscene.skip == CutsceneSkip::Never && cutscene.frames > CUTSCENE_UNSKIPPABLE_FRAMES {
            warnings.push(
                &cat,
                format!(
                    "{} s that can never be skipped: it plays again on every retry (skip seen lets a watched scene go)",
                    cutscene.frames / 60
                ),
            );
        }
        for track in &cutscene.tracks {
            let runs = match &track.action {
                Action::CameraShot { frames, .. } => *frames,
                Action::CameraPath { keys, .. } => keys.last().map_or(0, |key| key.frame),
                _ => 0,
            };
            if track.frame.saturating_add(runs) > cutscene.frames {
                warnings.push(
                    format!("{cat} track at frame {}", track.frame),
                    "the camera runs past the cutscene's end and is cut there",
                );
            }
        }
        if cutscene.end == CutsceneEnd::Resume && cutscene.out_frames == Some(0) {
            warnings.push(&cat, "outFrames 0: the battle comes back in a hard cut");
        }
        lint_media_under_fade(chapter, cutscene, warnings, &cat);
    }
}

/// The top fade draws over pictures and movies: one that starts while the lead-in's colour (or a later top fade)
/// still covers the screen is never seen.
fn lint_media_under_fade(chapter: &Chapter, cutscene: &Cutscene, warnings: &mut Warnings, at: &str) {
    const COVERED: f32 = 0.5;
    let lead_in = actions(chapter)
        .filter_map(|(_, action)| match action {
            Action::CutscenePlay { cutscene: key, lead_in: Some(lead_in) } if *key == cutscene.key => {
                Some(f32::from(lead_in.alpha.unwrap_or(1000)) / 1000.0)
            }
            _ => None,
        })
        .fold(0.0f32, f32::max);
    let mut top = lead_in;
    for track in &cutscene.tracks {
        match &track.action {
            Action::ScreenFade { layer: Some(FadeLayer::Top), alpha, .. } => {
                top = f32::from(alpha.unwrap_or(1000)) / 1000.0;
            }
            Action::ScreenFadeIn { layer: Some(FadeLayer::Top), .. } => top = 0.0,
            Action::MediaImage { media, .. } | Action::MediaMovie { media, .. } if top >= COVERED => warnings.push(
                format!("{at} track at frame {}", track.frame),
                format!("{media} starts under the top fade ({:.0} %): put a screen.fadeIn layer top before it", top * 100.0),
            ),
            _ => {}
        }
    }
}

fn beyond_field(x: i32, z: i32, reach: i32) -> bool {
    x.abs() + reach > FIELD_EDGE || z.abs() + reach > FIELD_EDGE
}

/// Spawns, areas and actor.moveTo points that may lie beyond the field's wall.
fn lint_field(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    let message = format!("lies beyond {FIELD_EDGE} from the centre: the field's wall may stand in front of it");
    for actor in &chapter.actors {
        let spawn = &actor.spawn;
        for point in std::iter::once(&spawn.pos).chain(&spawn.alternatives) {
            if beyond_field(point[0], point[2], 0) {
                warnings.push(format!("{at} actor {} spawn {point:?}", actor.key), &message);
            }
        }
    }
    for area in &chapter.areas {
        if beyond_field(area.center[0], area.center[2], area.radius as i32) {
            warnings.push(format!("{at} area {}", area.key), format!("its edge {message}"));
        }
    }
    // A carried unit flies at its path's heights: the escort's route ends inside its goal area.
    for objective in &chapter.objectives {
        let Goal::Escort { actor, area: key, .. } = &objective.goal else { continue };
        let Some(area) = chapter.areas.iter().find(|a| &a.key == key) else { continue };
        let routes = actions(chapter).filter_map(|(_, action)| match action {
            Action::ActorMoveTo { actor: moved, path, .. } if moved == actor => Some(path.as_str()),
            _ => None,
        });
        for path in routes.filter_map(|route| chapter.paths.iter().find(|p| p.key == route)) {
            let Some(last) = path.points.last() else { continue };
            if !inside(area, last) {
                warnings.push(
                    format!("{at} path {} point {last:?}", path.key),
                    format!("the escorted unit's route ends outside its goal area {}", area.key),
                );
            }
        }
    }
    let carried: BTreeSet<&str> = actions(chapter)
        .filter_map(|(_, action)| match action {
            Action::ActorMoveTo { path, .. } | Action::ActorRetreat { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    let moved: BTreeSet<&str> = actions(chapter)
        .filter_map(|(_, action)| match action {
            Action::ActorMoveTo { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    for path in chapter.paths.iter().filter(|p| carried.contains(p.key.as_str())) {
        for point in &path.points {
            if moved.contains(path.key.as_str()) && beyond_field(point[0], point[2], 0) {
                warnings.push(format!("{at} path {} point {point:?}", path.key), &message);
            }
            if point[1] > STAGE_CEILING {
                warnings.push(
                    format!("{at} path {} point {point:?}", path.key),
                    format!("flies above y {STAGE_CEILING}: the stage's ceiling may hold the unit lower"),
                );
            }
        }
    }
}

/// A point inside an area: a cylinder from `center.y` up to `center.y + height`, or a sphere.
fn inside(area: &Area, point: &[i32; 3]) -> bool {
    let d = |i: usize| f64::from(point[i] - area.center[i]);
    let radius = f64::from(area.radius);
    match area.shape {
        AreaShape::Cylinder => {
            d(0).hypot(d(2)) <= radius && point[1] >= area.center[1] && point[1] - area.center[1] <= area.height as i32
        }
        AreaShape::Sphere => (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt() <= radius,
    }
}

fn lint_clock(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    let stage = &chapter.stage;
    let ratio = f64::from(stage.time_limit_frames) / f64::from(stage.par_frames.max(1));
    if !(PAR_RATIO_MIN..=PAR_RATIO_MAX).contains(&ratio) {
        warnings.push(
            format!("{at} stage"),
            format!(
                "time limit is {ratio:.2} x par; {PAR_RATIO_MIN} .. {PAR_RATIO_MAX} keeps the clock a pressure, not the usual way to lose"
            ),
        );
    }
}

/// Every action of every trigger, with the trigger it belongs to.
fn actions(chapter: &Chapter) -> impl Iterator<Item = (&Trigger, &Action)> {
    chapter.triggers.iter().flat_map(|t| t.actions.iter().map(move |a| (t, a)))
}

fn spawned_by(action: &Action) -> Vec<&str> {
    match action {
        Action::ActorSpawn { actor } => vec![actor.as_str()],
        Action::WaveSpawn { actors } | Action::PoolStart { actors, .. } => actors.iter().map(String::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The first seconds after GO need something to fight unless the chapter is a prologue.
fn lint_opening(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    let enemies: BTreeSet<&str> =
        chapter.actors.iter().filter(|a| a.team == Team::Enemy).map(|a| a.key.as_str()).collect();
    let at_start = chapter.actors.iter().any(|a| a.team == Team::Enemy && a.deploy == Deploy::Start);
    let limit = chapter.tempo.dead_time_limit();
    let early = actions(chapter).any(|(trigger, action)| {
        let soon = match trigger.when {
            Event::StageStart | Event::BattleGo => true,
            Event::TimeAt { frames } => frames <= limit,
            _ => false,
        };
        soon && spawned_by(action).iter().any(|actor| enemies.contains(actor))
    });
    if !at_start && !early {
        warnings.push(
            at,
            format!("no enemy within the first {} s after GO ({} tempo)", limit / 60, chapter.tempo.name()),
        );
    }
}

fn lint_waits(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    let limit = chapter.tempo.dead_time_limit();
    // The READY intro runs before GO: its waits pace the opening, not the fight.
    let fight = actions(chapter).filter(|(trigger, _)| !matches!(trigger.when, Event::BattleIntro));
    for (trigger, action) in fight {
        if let Action::Wait { frames } = action {
            if *frames > limit {
                warnings.push(
                    format!("{at} trigger {}", trigger.key),
                    format!("wait of {} s: longer than the {} tempo's longest quiet span ({} s)", frames / 60, chapter.tempo.name(), limit / 60),
                );
            }
        }
    }
}

/// Assist-only units (ASSIST_UNIT_MIN) never fight: fine as targets or a scene, not as the opposition.
fn lint_assist_units(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    for actor in chapter.actors.iter().filter(|actor| is_assist_unit(&actor.unit)) {
        warnings.push(
            format!("{at} actor {}", actor.key),
            "an assist-only unit (5xx / 7xx id): no control scripts and no CPU AI, it stands and never fights",
        );
    }
}

/// A staging hold takes the controls away: longer than STAGE_HOLD_COMFORT_FRAMES it stalls the fight. A camera shot
/// outside a hold and outside the READY intro leaves the player flying blind: longer than
/// CAMERA_SHOT_FREE_LINT_FRAMES it is a warning.
fn lint_staging(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    for (trigger, action) in actions(chapter) {
        if let Action::StageHold { frames, .. } = action {
            if *frames > STAGE_HOLD_COMFORT_FRAMES {
                warnings.push(
                    format!("{at} trigger {}", trigger.key),
                    format!(
                        "stage.hold of {} s: the player has no control for longer than {} s",
                        frames / 60,
                        STAGE_HOLD_COMFORT_FRAMES / 60
                    ),
                );
            }
        }
    }
    for trigger in &chapter.triggers {
        if matches!(trigger.when, Event::BattleIntro) {
            continue;
        }
        let mut held = false;
        for action in &trigger.actions {
            match action {
                Action::StageHold { .. } => held = true,
                Action::StageRelease => held = false,
                Action::CameraShot { frames, .. } if !held && *frames > CAMERA_SHOT_FREE_LINT_FRAMES => warnings.push(
                    format!("{at} trigger {}", trigger.key),
                    format!(
                        "camera.shot of {} frames without a stage.hold: the player keeps the controls (keep it to {} frames)",
                        frames, CAMERA_SHOT_FREE_LINT_FRAMES
                    ),
                ),
                _ => {}
            }
        }
    }
    lint_director(chapter, warnings, at);
}

/// Director mode: a fade that the same trigger never lifts leaves the screen dark until the battle ends; a bus pushed
/// louder than +6 dB for good (`frames` 0) without a later reset or mix of it in the trigger stays loud to the end.
fn lint_director(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    const LOUD_DB: i16 = 6;
    for trigger in &chapter.triggers {
        let tat = format!("{at} trigger {}", trigger.key);
        for (index, action) in trigger.actions.iter().enumerate() {
            let later = &trigger.actions[index + 1..];
            match action {
                Action::ScreenFade { .. } if !later.iter().any(|next| matches!(next, Action::ScreenFadeIn { .. })) => {
                    warnings.push(&tat, "screen.fade without a screen.fadeIn after it in the trigger: the screen stays faded");
                }
                Action::SoundMix { bus, db, frames: 0, .. } if *db > LOUD_DB => {
                    let undone = later.iter().any(|next| match next {
                        Action::SoundReset { bus: reset, .. } => reset.is_none_or(|reset| reset == *bus),
                        Action::SoundMix { bus: other, .. } => other == bus,
                        _ => false,
                    });
                    if !undone {
                        warnings.push(&tat, format!("sound.mix {bus:?} at +{db} dB stays until the battle ends (give it frames or reset it)"));
                    }
                }
                _ => {}
            }
        }
    }
}

fn lint_spawns(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    // A unit a cutscene track spawns arrives on screen: the cutscene is its announcement and frames its place.
    let staged: BTreeSet<&str> = chapter
        .cutscenes
        .iter()
        .flat_map(|cutscene| &cutscene.tracks)
        .filter_map(|track| match &track.action {
            Action::ActorSpawn { actor } => Some(actor.as_str()),
            _ => None,
        })
        .collect();
    for actor in &chapter.actors {
        if actor.team != Team::Enemy || actor.deploy != Deploy::Trigger || staged.contains(actor.key.as_str()) {
            continue;
        }
        let aat = format!("{at} actor {}", actor.key);
        if actor.spawn.alternatives.is_empty() {
            warnings.push(&aat, "spawned after GO with one spawn point: give spawn.alternatives so it never appears on top of the player");
        }
        if !actor.spawn.telegraph {
            warnings.push(&aat, "telegraph false: an ambush the player cannot see coming (accept only for an authored ambush)");
        }
    }
}

/// Marker effects and units alive at once, in the worst case the data allows.
fn lint_budgets(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    let mut marked: BTreeSet<&str> =
        chapter.areas.iter().filter(|a| a.marker.is_some()).map(|a| a.key.as_str()).collect();
    for objective in &chapter.objectives {
        match &objective.goal {
            Goal::Capture { area, .. } | Goal::Escort { area, .. } | Goal::Reach { area, .. } => {
                marked.insert(area.as_str());
            }
            _ => {}
        }
    }
    let unit_markers = chapter.actors.iter().filter(|a| matches!(a.role, Role::Protect | Role::Escort)).count();
    // A marked area can show its ring and its progress / beacon at once.
    let markers = marked.len() * 2 + unit_markers;
    if markers > MARKER_BUDGET {
        warnings.push(at, format!("up to {markers} marker effects at once; the budget is {MARKER_BUDGET}"));
    }
    let at_start = chapter.actors.iter().filter(|a| a.deploy == Deploy::Start).count();
    let largest_spawn = actions(chapter)
        .map(|(_, action)| match action {
            Action::PoolStart { alive, .. } => *alive as usize,
            other => spawned_by(other).len(),
        })
        .max()
        .unwrap_or(0);
    if at_start + largest_spawn > UNIT_BUDGET {
        warnings.push(
            at,
            format!("{at_start} units at the start plus a spawn of {largest_spawn}: more than {UNIT_BUDGET} on the field"),
        );
    }
}

fn lint_objectives(chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    if !chapter.objectives.iter().any(|o| !o.primary) {
        warnings.push(at, "no secondary objective: the chapter has no star to chase");
    }
    for objective in &chapter.objectives {
        // The goals the director fails (a boss never fails: its escape only leaves it unmet).
        let can_fail = matches!(objective.goal, Goal::Protect { .. } | Goal::Escort { .. } | Goal::Pursuit { .. });
        if objective.primary && can_fail && objective.fail_hint.is_none() {
            warnings.push(
                format!("{at} objective {}", objective.key),
                "can fail the chapter but has no failHint for the result page",
            );
        }
    }
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

/// Lines a chapter plays: reading speed against the line's frames and the two-line plate.
fn lint_captions(pack: &StoryPack, chapter: &Chapter, warnings: &mut Warnings, at: &str) {
    let used: BTreeSet<&str> = actions(chapter)
        .flat_map(|(_, action)| match action {
            Action::VoicePlay { line, .. } => vec![line.as_str()],
            Action::VoicePool { lines, .. } => lines.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        })
        .collect();
    for voice in &pack.voices {
        for line in voice.lines.iter().filter(|l| used.contains(l.key.as_str())) {
            let Some(text_key) = &line.text else { continue };
            for table in &pack.texts {
                let Some(text) = table.strings.get(text_key) else { continue };
                let chars = text.chars().filter(|c| !c.is_whitespace()).count();
                let cjk = text.chars().any(is_cjk);
                let (per_second, limit) =
                    if cjk { (CJK_CHARS_PER_SECOND, CJK_CAPTION_CHARS) } else { (LATIN_CHARS_PER_SECOND, LATIN_CAPTION_CHARS) };
                let needed = (chars as f64 / per_second * 60.0).ceil() as u32;
                let lat = format!("{at} line {} ({})", line.key, table.key);
                if line.frames < needed {
                    warnings.push(
                        &lat,
                        format!("{chars} characters need {needed} frames to read; the line shows {} frames", line.frames),
                    );
                }
                if chars > limit {
                    warnings.push(&lat, format!("{chars} characters: more than two lines of the caption plate ({limit})"));
                }
            }
        }
    }
}
