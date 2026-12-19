//! Checks of the play-design fields (`docs/story-mode/story-pack-format.md` section 4.5): the system
//! cues every pack carries, the chapter's tempo / par / phases / variants, the comfort rules of its
//! actors and the new goals, events and actions. Called from `validate.rs`; the same rules are
//! ported to the game side (EXVS2-POC `game/story/StoryValidatePlay.cpp`).

use super::model::*;
use super::validate::{frames_ok, need, need_actor, need_text, Problems, Scope, Uses, MAX_FRAMES};
use super::validate_cutscene::SCENE_EFFECT_PREFIX;
use super::StoryPack;
use crate::format::effect_binary::parse_efxbn_bytes;
use std::collections::{BTreeMap, BTreeSet};

/// The longest hold the director applies (opening hold, spawn grace): ten seconds.
const MAX_HOLD_FRAMES: u32 = 600;
/// Authored spawn points beside the main one.
const MAX_ALTERNATIVES: usize = 8;
/// `stage.maxAttackers` bounds.
const MAX_ATTACKERS: u8 = 8;
/// A hazard is announced at least one second before it strikes.
const MIN_HAZARD_WARN_FRAMES: u32 = 60;
/// Pool sizes the director keeps on the field.
const MAX_POOL_ALIVE: u32 = 6;
/// An AI level delta of a variant (levels are 0..9).
const MAX_AI_LEVEL_DELTA: u8 = 9;

/// The voice member entries by key, with their kind.
pub(crate) type Lines<'a> = BTreeMap<&'a str, LineKind>;

/// Pack-wide: the system texts, the system sound cues and the field marker effects.
pub(crate) fn check_system(pack: &StoryPack, text_keys: &BTreeSet<String>, lines: &Lines, problems: &mut Problems) {
    for key in SYSTEM_TEXTS {
        need_text(problems, "texts (system)", key, text_keys);
    }
    if pack.voices.is_empty() {
        problems.push("voice", "a pack needs a voice member: it carries the system sound cues");
    }
    for key in SYSTEM_SFX {
        match lines.get(key) {
            Some(LineKind::Sfx) => {}
            Some(LineKind::Line) => problems.push("voice", format!("{key} must be a sound cue (kind sfx)")),
            None => problems.push("voice", format!("missing the system sound cue {key}")),
        }
    }
    let stems: BTreeSet<&str> = pack.effects.iter().map(|e| e.stem.as_str()).collect();
    let wanted: BTreeSet<&str> = MARKER_EFFECTS.into_iter().collect();
    for missing in wanted.difference(&stems) {
        problems.push("effects", format!("missing the marker effect {missing}.efxbn"));
    }
    for extra in stems.difference(&wanted).filter(|stem| !stem.starts_with(SCENE_EFFECT_PREFIX)) {
        problems.push(
            "effects",
            format!("{extra}.efxbn is not a marker effect (the set is closed) nor a scene effect ({SCENE_EFFECT_PREFIX}<name>)"),
        );
    }
    for effect in &pack.effects {
        if let Err(error) = parse_efxbn_bytes(&effect.bytes, &effect.stem) {
            problems.push("effects", format!("{}.efxbn is not a valid EFXBN: {error}", effect.stem));
        }
    }
}

/// Voice member entries: lines need a speaker and a caption, sound cues have neither.
pub(crate) fn check_line_kind(line: &VoiceLine, speakers: &BTreeSet<&str>, text_keys: &BTreeSet<String>, problems: &mut Problems, at: &str) {
    match line.kind {
        LineKind::Line => {
            match &line.speaker {
                Some(speaker) if speakers.contains(speaker.as_str()) => {}
                Some(speaker) => problems.push(at, format!("line {:?}: unknown speaker {speaker:?}", line.key)),
                None => problems.push(at, format!("line {:?}: a spoken line needs a speaker", line.key)),
            }
            match &line.text {
                Some(text) => need_text(problems, at, text, text_keys),
                None => problems.push(at, format!("line {:?}: a spoken line needs a caption text", line.key)),
            }
        }
        LineKind::Sfx => {
            if line.speaker.is_some() || line.text.is_some() {
                problems.push(at, format!("sound cue {:?} has no speaker and no caption", line.key));
            }
            if line.last_words {
                problems.push(at, format!("sound cue {:?}: lastWords is for spoken lines", line.key));
            }
        }
    }
}

/// The chapter-level play fields.
pub(crate) fn check_chapter_play(chapter: &Chapter, scope: &Scope, text_keys: &BTreeSet<String>, problems: &mut Problems, at: &str) {
    need_text(problems, at, &chapter.scene, text_keys);
    need_text(problems, at, &chapter.epilogue, text_keys);
    if chapter.hook.trim().is_empty() {
        problems.push(at, "hook must say what makes this chapter different");
    }
    let stage = &chapter.stage;
    frames_ok(problems, at, "stage.parFrames", stage.par_frames);
    if stage.par_frames > stage.time_limit_frames {
        problems.push(at, "stage.parFrames must not exceed stage.timeLimitFrames");
    }
    if stage.opening_hold_frames > MAX_HOLD_FRAMES {
        problems.push(at, format!("stage.openingHoldFrames must be 0..={MAX_HOLD_FRAMES}"));
    }
    if stage.win_delay_frames.is_some_and(|frames| !(DEFAULT_WIN_DELAY_FRAMES..=900).contains(&frames)) {
        problems.push(at, "stage.winDelayFrames must be 180..=900");
    }
    if stage.max_attackers == 0 || stage.max_attackers > MAX_ATTACKERS {
        problems.push(at, format!("stage.maxAttackers must be 1..={MAX_ATTACKERS}"));
    }
    check_countdown(chapter, problems, at);
    let partner = stage.partner == PartnerRule::Cpu;
    if let Some(permille) = stage.partner_pull_back {
        if !partner {
            problems.push(at, "stage.partnerPullBack needs a partner (stage.partner cpu)");
        }
        if permille == 0 || permille >= 1000 {
            problems.push(at, "stage.partnerPullBack must be 1..=999 per mille");
        }
    }
    if !partner && stage.partner_loss == PartnerLoss::Costs {
        problems.push(at, "stage.partnerLoss costs needs a partner (stage.partner cpu)");
    }
    check_phases(chapter, scope, problems, at);
    check_variants(chapter, problems, at);
    for actor in &chapter.actors {
        check_actor_play(actor, text_keys, problems, &format!("{at} actor {}", actor.key));
    }
    for objective in &chapter.objectives {
        check_objective_play(objective, scope, text_keys, problems, &format!("{at} objective {}", objective.key));
    }
}

fn check_phases(chapter: &Chapter, scope: &Scope, problems: &mut Problems, at: &str) {
    let mut keys = BTreeSet::new();
    let mut owner: BTreeMap<&str, &str> = BTreeMap::new();
    for phase in &chapter.phases {
        let pat = format!("{at} phase {}", phase.key);
        if !super::validate::local_key_ok(&phase.key) || !keys.insert(phase.key.as_str()) {
            problems.push(&pat, "phase key must be lower case letters, digits and _, and unique");
        }
        if phase.objectives.is_empty() {
            problems.push(&pat, "a phase shows at least one objective");
        }
        for objective in &phase.objectives {
            need(problems, &pat, "objective", &scope.objectives, objective);
            if let Some(previous) = owner.insert(objective.as_str(), phase.key.as_str()) {
                problems.push(&pat, format!("objective {objective} is already in phase {previous}"));
            }
        }
        if phase.bgm.is_some_and(|bgm| bgm.0 == 0) {
            problems.push(&pat, "bgm must be a BGM hash");
        }
    }
}

fn check_variants(chapter: &Chapter, problems: &mut Problems, at: &str) {
    let mut keys = BTreeSet::new();
    for variant in &chapter.variants {
        let vat = format!("{at} variant {:?}", variant.key);
        if !keys.insert(variant.key) {
            problems.push(&vat, "a variant is listed twice");
        }
        if variant.ai_level_delta > MAX_AI_LEVEL_DELTA {
            problems.push(&vat, format!("aiLevelDelta must be 0..={MAX_AI_LEVEL_DELTA}"));
        }
        if let Some(frames) = variant.time_limit_frames {
            frames_ok(problems, &vat, "timeLimitFrames", frames);
            if frames < chapter.stage.par_frames {
                problems.push(&vat, "timeLimitFrames must not be below stage.parFrames");
            }
        }
        for flag in &variant.flags {
            if !super::validate::local_key_ok(flag) {
                problems.push(&vat, format!("flag {flag:?} must be lower case letters, digits and _"));
            }
        }
    }
    if keys.contains(&VariantKey::Ex) && !keys.contains(&VariantKey::Hard) {
        problems.push(at, "an ex variant needs a hard variant before it");
    }
}

fn check_actor_play(actor: &Actor, text_keys: &BTreeSet<String>, problems: &mut Problems, at: &str) {
    if actor.spawn.alternatives.len() > MAX_ALTERNATIVES {
        problems.push(at, format!("spawn.alternatives holds at most {MAX_ALTERNATIVES} points"));
    }
    if actor.spawn.grace_frames > MAX_HOLD_FRAMES {
        problems.push(at, format!("spawn.graceFrames must be 0..={MAX_HOLD_FRAMES}"));
    }
    let seat = matches!(actor.unit, UnitRef::Seat(_));
    if seat && !actor.spawn.alternatives.is_empty() {
        problems.push(at, "the player / partner seat spawns where the battle puts it: no alternatives");
    }
    if let Some(profile) = &actor.profile {
        need_text(problems, at, profile, text_keys);
    }
    if let Some(card) = &actor.card {
        need_text(problems, at, &card.title, text_keys);
        need_text(problems, at, &card.text, text_keys);
        if actor.team != Team::Enemy {
            problems.push(at, "a card is collected by shooting an enemy down");
        }
    }
}

fn check_objective_play(objective: &Objective, scope: &Scope, text_keys: &BTreeSet<String>, problems: &mut Problems, at: &str) {
    if let Some(hint) = &objective.fail_hint {
        need_text(problems, at, hint, text_keys);
    }
    if objective.hidden && objective.primary {
        problems.push(at, "a primary objective cannot be hidden");
    }
    match &objective.goal {
        Goal::TimeUnder { frames } => {
            frames_ok(problems, at, "timeUnder", *frames);
            if objective.primary {
                problems.push(at, "timeUnder is a star, never the clear (secondary only)");
            }
        }
        Goal::NoDamage { actor } => {
            need_actor(problems, at, scope, actor);
            if objective.primary {
                problems.push(at, "noDamage is a star, never the clear (secondary only)");
            }
        }
        Goal::Reach { area, who } => {
            need(problems, at, "area", &scope.areas, area);
            if let Occupant::Actor(actor) = who {
                need_actor(problems, at, scope, actor);
            }
        }
        Goal::Pursuit { actor } => {
            need_actor(problems, at, scope, actor);
            if scope.actors.get(actor.as_str()).is_some_and(|a| a.team != Team::Enemy) {
                problems.push(at, "the pursued actor is team enemy");
            }
        }
        Goal::Escort { pause: Some(pause), .. } if pause.radius == 0 => {
            problems.push(at, "escort pause.radius must be above 0")
        }
        _ => {}
    }
}

/// The new events.
pub(crate) fn check_play_event<'a>(event: &'a Event, scope: &Scope, problems: &mut Problems, at: &str, uses: &mut Uses<'a>) {
    match event {
        Event::PhaseBegun { phase } => {
            need(problems, at, "phase", &scope.phases, phase);
        }
        Event::ActorPerformFinished { actor } => {
            need_actor(problems, at, scope, actor);
            need_cpu(problems, at, scope, "actor.perform.finished", actor);
            if scope.actors.get(actor.as_str()).is_some_and(|unit| unit.unit == UnitRef::Seat(Seat::Partner)) {
                problems.push(at, "actor.perform.finished requires a non-seat CPU actor, not the partner");
            }
            if scope.win_delay_frames <= DEFAULT_WIN_DELAY_FRAMES {
                problems.push(at, "actor.perform.finished requires stage.winDelayFrames > 180");
            }
        }
        Event::ActorDamaged { actor, permille, within_frames } => {
            need_actor(problems, at, scope, actor);
            if *permille == 0 || *permille > 1000 {
                problems.push(at, "actor.damaged per mille must be 1..=1000");
            }
            frames_ok(problems, at, "actor.damaged withinFrames", *within_frames);
        }
        Event::PoolEmpty { pool } => {
            uses.pools_used.insert(pool.as_str());
        }
        _ => {}
    }
}

/// The new conditions.
pub(crate) fn check_play_condition(condition: &Condition, problems: &mut Problems, at: &str) {
    if let Condition::PlayerUnit { unit: 0 } = condition {
        problems.push(at, "player.unit needs a unit id");
    }
}

/// The new actions; `voice` is the voice entries by key.
pub(crate) fn check_play_action<'a>(
    action: &'a Action,
    scope: &Scope,
    text_keys: &BTreeSet<String>,
    lines: &Lines,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    match action {
        Action::PhaseBegin { phase } => {
            need(problems, at, "phase", &scope.phases, phase);
            if scope.first_phase == Some(phase.as_str()) {
                problems.push(at, "the first phase begins by itself at GO");
            }
        }
        Action::PoolStart { pool, actors, alive } => {
            if !super::validate::local_key_ok(pool) {
                problems.push(at, format!("pool key {pool:?} must be lower case letters, digits and _"));
            }
            if !uses.pools_started.insert(pool.as_str()) {
                problems.push(at, format!("pool {pool} is started twice"));
            }
            if actors.is_empty() {
                problems.push(at, "pool.start needs actors");
            }
            if *alive == 0 || *alive > MAX_POOL_ALIVE {
                problems.push(at, format!("pool.start alive must be 1..={MAX_POOL_ALIVE}"));
            }
            for actor in actors {
                need_actor(problems, at, scope, actor);
                if let Some(unit) = scope.actors.get(actor.as_str()) {
                    if unit.deploy != Deploy::Trigger || matches!(unit.unit, UnitRef::Seat(_)) {
                        problems.push(at, format!("pool actor {actor} must deploy by trigger"));
                    }
                }
                uses.spawned.insert(actor.as_str());
            }
        }
        Action::PoolStop { pool } => {
            uses.pools_used.insert(pool.as_str());
        }
        Action::ActorAddHp { actor, permille } | Action::ActorAddEx { actor, permille } => {
            need_actor(problems, at, scope, actor);
            if *permille == 0 || permille.unsigned_abs() > 1000 {
                problems.push(at, "per mille change must be -1000..=1000 and not 0");
            }
        }
        Action::HazardStrike { area, actor, row, warn_frames } => {
            need(problems, at, "area", &scope.areas, area);
            need_actor(problems, at, scope, actor);
            if row.0 == 0 {
                problems.push(at, "hazard.strike needs a bullet row");
            }
            if *warn_frames < MIN_HAZARD_WARN_FRAMES || *warn_frames > MAX_FRAMES {
                problems.push(at, format!("hazard.strike warnFrames must be {MIN_HAZARD_WARN_FRAMES}..={MAX_FRAMES}"));
            }
        }
        Action::AreaMark { area, .. } => {
            need(problems, at, "area", &scope.areas, area);
            if !scope.marked_areas.contains(area.as_str()) {
                problems.push(at, format!("area.mark: area {area} has no marker kind"));
            }
        }
        Action::VoicePool { lines: pool, actor, .. } => {
            if pool.len() < 2 {
                problems.push(at, "voice.pool picks from two lines or more");
            }
            for line in pool {
                need_line(problems, at, lines, line, LineKind::Line);
            }
            if let Some(actor) = actor {
                need_actor(problems, at, scope, actor);
            }
        }
        Action::SfxPlay { sfx } => need_line(problems, at, lines, sfx, LineKind::Sfx),
        Action::Warning { text, bgm } => {
            need_text(problems, at, text, text_keys);
            if bgm.is_some_and(|bgm| bgm.0 == 0) {
                problems.push(at, "warning bgm must be a BGM hash");
            }
        }
        Action::StageHold { frames, featured } => {
            if *frames == 0 || *frames > STAGE_HOLD_MAX_FRAMES {
                problems.push(at, format!("stage.hold frames must be 1..={STAGE_HOLD_MAX_FRAMES}"));
            }
            if featured.is_empty() {
                problems.push(at, "stage.hold needs the featured actors (the units that go on)");
            }
            for actor in featured {
                need_actor(problems, at, scope, actor);
            }
        }
        Action::CameraShot {
            actor,
            at: place,
            azimuth,
            distance,
            height,
            elevation,
            fov,
            roll,
            frames,
            orbit,
            to,
            look_at,
            blend_frames,
            fixed,
        } => {
            match (actor, place) {
                (Some(actor), None) => need_actor(problems, at, scope, actor),
                (None, Some(place)) => {
                    check_shot_target(problems, at, scope, "camera.shot at", place, false);
                    if *fixed {
                        problems.push(at, "camera.shot: fixed needs an actor (a place never moves)");
                    }
                }
                _ => problems.push(at, "camera.shot films exactly one of actor, at"),
            }
            let framing = ShotFraming {
                azimuth: *azimuth,
                distance: *distance,
                height: *height,
                elevation: *elevation,
                fov: *fov,
                roll: *roll,
            };
            check_shot_framing(problems, at, "camera.shot", &framing);
            if *frames == 0 || *frames > CAMERA_SHOT_MAX_FRAMES {
                problems.push(at, format!("camera.shot frames must be 1..={CAMERA_SHOT_MAX_FRAMES}"));
            }
            if let Some(orbit) = orbit {
                if *orbit == 0 || orbit.unsigned_abs() > CAMERA_ORBIT_MAX_DEGREES_PER_SECOND.unsigned_abs() {
                    problems.push(
                        at,
                        format!(
                            "camera.shot orbit must be -{CAMERA_ORBIT_MAX_DEGREES_PER_SECOND}..={CAMERA_ORBIT_MAX_DEGREES_PER_SECOND} degrees per second and not 0"
                        ),
                    );
                }
            }
            if let Some(to) = to {
                if orbit.is_some() {
                    problems.push(at, "camera.shot: to and orbit cannot both move the eye");
                }
                if to.fov.is_some() && fov.is_none() {
                    problems.push(at, "camera.shot to.fov needs the shot's own fov to start from");
                }
                check_shot_framing(problems, at, "camera.shot to", to);
            }
            if let Some(look_at) = look_at {
                check_shot_target(problems, at, scope, "camera.shot lookAt", look_at, true);
            }
            if blend_frames.is_some_and(|blend| blend > CAMERA_BLEND_MAX_FRAMES) {
                problems.push(at, format!("camera.shot blendFrames must be 0..={CAMERA_BLEND_MAX_FRAMES}"));
            }
            if blend_frames.is_some_and(|blend| 2 * u32::from(blend) > *frames) {
                problems.push(at, "camera.shot blendFrames in and out must fit in its frames");
            }
        }
        Action::ActorPerform { actor, target, aim_at, turn_frames, inputs } => {
            need_actor(problems, at, scope, actor);
            need_cpu(problems, at, scope, "actor.perform", actor);
            if turn_frames.is_some_and(|turn| turn > PERFORM_TURN_MAX_FRAMES) {
                problems.push(at, format!("actor.perform turnFrames must be 0..={PERFORM_TURN_MAX_FRAMES}"));
            }
            if turn_frames.is_some_and(|turn| turn > 0) && aim_at.is_none() && target.is_none() {
                problems.push(at, "actor.perform turnFrames needs aimAt or target to turn toward");
            }
            if let Some(aim_at) = aim_at {
                if target.is_some() {
                    problems.push(at, "actor.perform: aimAt and target cannot both aim the unit");
                }
                check_shot_target(problems, at, scope, "actor.perform aimAt", aim_at, false);
            }
            if let Some(target) = target {
                need_actor(problems, at, scope, target);
                if let (Some(unit), Some(aim)) = (scope.actors.get(actor.as_str()), scope.actors.get(target.as_str())) {
                    if (unit.team == Team::Enemy) == (aim.team == Team::Enemy) {
                        problems.push(at, format!("actor.perform: target {target} is on the side of {actor}"));
                    }
                }
            }
            check_perform_steps(problems, at, inputs);
        }
        Action::ActorKill { actor } | Action::ActorFinish { actor } => {
            need_actor(problems, at, scope, actor);
            let name = if matches!(action, Action::ActorKill { .. }) { "actor.kill" } else { "actor.finish" };
            if let Some(unit) = scope.actors.get(actor.as_str()) {
                if matches!(unit.unit, UnitRef::Seat(_)) {
                    problems.push(at, format!("{name}: {actor} is a seat (player / partner); end the battle instead"));
                }
            }
        }
        _ => check_director_action(action, scope, text_keys, problems, at),
    }
}

/// Director mode (R18): sound mix, shake, fades, captions without a voice, placing a unit.
fn check_director_action(action: &Action, scope: &Scope, text_keys: &BTreeSet<String>, problems: &mut Problems, at: &str) {
    let fade_ok = |problems: &mut Problems, what: &str, fade: u16| {
        if fade > SOUND_FADE_MAX_FRAMES {
            problems.push(at, format!("{what} fadeFrames must be 0..={SOUND_FADE_MAX_FRAMES}"));
        }
    };
    match action {
        Action::SoundMix { db, fade_frames, frames, .. } => {
            if !(SOUND_MIX_DB_MIN..=SOUND_MIX_DB_MAX).contains(db) {
                problems.push(at, format!("sound.mix db must be {SOUND_MIX_DB_MIN}..={SOUND_MIX_DB_MAX}"));
            }
            fade_ok(problems, "sound.mix", *fade_frames);
            if *frames > 0 && *frames < u32::from(*fade_frames) {
                problems.push(at, "sound.mix: frames (0 = until reset) must not be shorter than its fadeFrames");
            }
            if *frames > MAX_FRAMES {
                problems.push(at, format!("sound.mix frames must be 0..={MAX_FRAMES}"));
            }
        }
        Action::SoundReset { fade_frames, .. } => fade_ok(problems, "sound.reset", *fade_frames),
        Action::CameraShake { amplitude, frames, frequency } => {
            if *amplitude == 0 || *amplitude > CAMERA_SHAKE_AMPLITUDE_MAX {
                problems.push(at, format!("camera.shake amplitude must be 1..={CAMERA_SHAKE_AMPLITUDE_MAX}"));
            }
            if *frames == 0 || *frames > CAMERA_SHAKE_MAX_FRAMES {
                problems.push(at, format!("camera.shake frames must be 1..={CAMERA_SHAKE_MAX_FRAMES}"));
            }
            if frequency.is_some_and(|hz| !(CAMERA_SHAKE_FREQUENCY_MIN..=CAMERA_SHAKE_FREQUENCY_MAX).contains(&hz)) {
                problems.push(
                    at,
                    format!("camera.shake frequency must be {CAMERA_SHAKE_FREQUENCY_MIN}..={CAMERA_SHAKE_FREQUENCY_MAX} Hz"),
                );
            }
        }
        Action::ScreenFade { alpha, frames, .. } => {
            if alpha.is_some_and(|alpha| alpha == 0 || alpha > 1000) {
                problems.push(at, "screen.fade alpha must be 1..=1000 per mille");
            }
            if *frames == 0 || *frames > SCREEN_FADE_MAX_FRAMES {
                problems.push(at, format!("screen.fade frames must be 1..={SCREEN_FADE_MAX_FRAMES}"));
            }
        }
        Action::ScreenFadeIn { frames, .. } => {
            if *frames == 0 || *frames > SCREEN_FADE_MAX_FRAMES {
                problems.push(at, format!("screen.fadeIn frames must be 1..={SCREEN_FADE_MAX_FRAMES}"));
            }
        }
        Action::CaptionShow { text, speaker, frames } => {
            need_text(problems, at, text, text_keys);
            if let Some(speaker) = speaker {
                need_text(problems, at, speaker, text_keys);
            }
            if *frames == 0 || *frames > CAPTION_MAX_FRAMES {
                problems.push(at, format!("caption.show frames must be 1..={CAPTION_MAX_FRAMES}"));
            }
        }
        Action::ActorPlace { actor, facing, .. } => {
            need_actor(problems, at, scope, actor);
            if *facing > 359 {
                problems.push(at, "actor.place facing must be 0..=359 degrees");
            }
        }
        _ => {}
    }
}

/// A CPU unit (never the player's seat outside a cutscene track, where the director presses the player's pad):
/// `actor.perform` drives its output words.
fn need_cpu(problems: &mut Problems, at: &str, scope: &Scope, what: &str, actor: &str) {
    let Some(unit) = scope.actors.get(actor) else {
        return;
    };
    if unit.unit == UnitRef::Seat(Seat::Player) && !scope.in_track {
        problems.push(at, format!("{what}: {actor} is driven by a player, not a CPU"));
    }
    if is_assist_unit(&unit.unit) {
        problems.push(at, format!("{what}: {actor} is an assist-only unit (no control scripts)"));
    }
}

/// Azimuth / distance / height / elevation of a shot (its start, or its `to`).
pub(crate) fn check_shot_framing(problems: &mut Problems, at: &str, what: &str, framing: &ShotFraming) {
    if !(-180..=180).contains(&framing.azimuth) {
        problems.push(at, format!("{what} azimuth must be -180..=180 degrees"));
    }
    if !(CAMERA_DISTANCE_MIN..=CAMERA_DISTANCE_MAX).contains(&framing.distance) {
        problems.push(at, format!("{what} distance must be {CAMERA_DISTANCE_MIN}..={CAMERA_DISTANCE_MAX}"));
    }
    if framing.height.unsigned_abs() > CAMERA_HEIGHT_MAX.unsigned_abs() {
        problems.push(at, format!("{what} height must be -{CAMERA_HEIGHT_MAX}..={CAMERA_HEIGHT_MAX}"));
    }
    if framing.elevation.unsigned_abs() > CAMERA_ELEVATION_MAX.unsigned_abs() {
        problems.push(at, format!("{what} elevation must be -{CAMERA_ELEVATION_MAX}..={CAMERA_ELEVATION_MAX} degrees"));
    }
    if framing.fov.is_some_and(|fov| !(CAMERA_FOV_MIN..=CAMERA_FOV_MAX).contains(&fov)) {
        problems.push(at, format!("{what} fov must be {CAMERA_FOV_MIN}..={CAMERA_FOV_MAX} degrees"));
    }
    if framing.roll.is_some_and(|roll| roll.unsigned_abs() > CAMERA_ROLL_MAX.unsigned_abs()) {
        problems.push(at, format!("{what} roll must be -{CAMERA_ROLL_MAX}..={CAMERA_ROLL_MAX} degrees"));
    }
}

/// A `lookAt` / `aimAt` place: exactly one of an actor (`lookAt` only), a position, an area.
pub(crate) fn check_shot_target(problems: &mut Problems, at: &str, scope: &Scope, what: &str, place: &ShotTarget, actor_allowed: bool) {
    let given = [place.actor.is_some(), place.pos.is_some(), place.area.is_some()].into_iter().filter(|given| *given).count();
    if given != 1 {
        let kinds = if actor_allowed { "actor, pos, area" } else { "pos, area" };
        problems.push(at, format!("{what} is exactly one of {kinds}"));
    }
    if let Some(actor) = &place.actor {
        if actor_allowed {
            need_actor(problems, at, scope, actor);
        } else {
            problems.push(at, format!("{what} takes a pos or an area (use target for a unit)"));
        }
    }
    if let Some(area) = &place.area {
        need(problems, at, "area", &scope.areas, area);
    }
}

/// `battle.start`: in an unconditional `battle.intro` trigger, before that trigger's `battle.countdown` (GO waits for
/// the countdown).
fn check_battle_start(trigger: &Trigger, index: usize, problems: &mut Problems, tat: &str) {
    if !matches!(trigger.when, Event::BattleIntro) {
        problems.push(tat, "battle.start is only allowed in a battle.intro trigger");
        return;
    }
    if !trigger.conditions.is_empty() {
        problems.push(tat, "the battle.intro trigger holding battle.start must have no conditions");
    }
    if !trigger.actions[index + 1..].iter().any(|action| matches!(action, Action::BattleCountdown)) {
        problems.push(tat, "battle.start needs a battle.countdown after it in the same trigger (GO waits for the countdown)");
    }
}

/// `battle.countdown`: at most one, in an unconditional `battle.intro` trigger, at most
/// `INTRO_COUNTDOWN_MAX_FRAMES` of waits after the intro begins (the countdown waits for it). `battle.start`: at
/// most one, see `check_battle_start`.
fn check_countdown(chapter: &Chapter, problems: &mut Problems, at: &str) {
    let mut count = 0;
    let mut starts = 0;
    for trigger in &chapter.triggers {
        let mut waited: u32 = 0;
        for (index, action) in trigger.actions.iter().enumerate() {
            match action {
                Action::Wait { frames } => waited = waited.saturating_add(*frames),
                Action::BattleStart => {
                    starts += 1;
                    check_battle_start(trigger, index, problems, &format!("{at} trigger {}", trigger.key));
                }
                Action::BattleCountdown => {
                    count += 1;
                    let tat = format!("{at} trigger {}", trigger.key);
                    if !matches!(trigger.when, Event::BattleIntro) {
                        problems.push(&tat, "battle.countdown is only allowed in a battle.intro trigger");
                    }
                    if !trigger.conditions.is_empty() {
                        problems.push(&tat, "the battle.intro trigger holding battle.countdown must have no conditions");
                    }
                    if waited > INTRO_COUNTDOWN_MAX_FRAMES {
                        problems.push(
                            &tat,
                            format!(
                                "battle.countdown comes {waited} frames after the intro begins, more than {INTRO_COUNTDOWN_MAX_FRAMES}"
                            ),
                        );
                    }
                }
                _ => {}
            }
        }
    }
    if count > 1 {
        problems.push(at, "more than one battle.countdown");
    }
    if starts > 1 {
        problems.push(at, "more than one battle.start");
    }
}

/// `battle.intro` runs before GO: only the actions and conditions the READY intro can carry.
pub(crate) fn check_intro_trigger(trigger: &Trigger, scope: &Scope, problems: &mut Problems, at: &str) {
    for condition in &trigger.conditions {
        check_intro_condition(condition, problems, at);
    }
    let off_field = |problems: &mut Problems, what: &str, subject: &str| {
        if scope.actors.get(subject).is_some_and(|unit| unit.deploy != Deploy::Start) {
            problems.push(at, format!("battle.intro: {what} on {subject}, which is not on the field before GO"));
        }
    };
    // After battle.start the battle runs behind the opening (the stage held until GO): a CPU may perform.
    let mut started = false;
    for action in &trigger.actions {
        match action {
            Action::CameraShot { actor, look_at, .. } => {
                let looked_at = look_at.as_ref().and_then(|place| place.actor.as_deref());
                for subject in actor.as_deref().into_iter().chain(looked_at) {
                    off_field(problems, "camera.shot", subject);
                }
            }
            Action::ActorPlace { actor, .. } => off_field(problems, "actor.place", actor),
            Action::BattleStart => started = true,
            Action::ActorPerform { actor, target, .. } => {
                if !started {
                    // No unit attacks before the battle starts (StartBattle starts the battle manager): an intro volley
                    // never fired in game (user runs 2026-12-07) until battle.start started the battle behind the opening.
                    problems.push(at, "battle.intro: actor.perform cannot run before the battle starts (put battle.start before it)");
                }
                for subject in std::iter::once(actor.as_str()).chain(target.as_deref()) {
                    off_field(problems, "actor.perform", subject);
                }
            }
            Action::CameraRelease
            | Action::VoicePlay { .. }
            | Action::VoicePool { .. }
            | Action::SfxPlay { .. }
            | Action::Wait { .. }
            | Action::FlagSet { .. }
            | Action::FlagClear { .. }
            | Action::SoundMix { .. }
            | Action::SoundReset { .. }
            | Action::CameraShake { .. }
            | Action::ScreenFade { .. }
            | Action::ScreenFadeIn { .. }
            | Action::CaptionShow { .. }
            | Action::CutscenePlay { .. }
            | Action::BattleCountdown => {}
            other => problems.push(at, format!("battle.intro: {} cannot run before GO", action_name(other))),
        }
    }
}

fn check_intro_condition(condition: &Condition, problems: &mut Problems, at: &str) {
    match condition {
        Condition::All { of } | Condition::Any { of } => {
            for inner in of {
                check_intro_condition(inner, problems, at);
            }
        }
        Condition::Not { of } => check_intro_condition(of, problems, at),
        Condition::Flag { .. } | Condition::Variant { .. } | Condition::PlayerUnit { .. } => {}
        _ => problems.push(at, "battle.intro: only flag / variant / player.unit conditions (and all / any / not) before GO"),
    }
}

/// The variant name of an action, for messages.
fn action_name(action: &Action) -> String {
    let debug = format!("{action:?}");
    // A unit variant (`StageRelease`) has no fields after its name.
    let end = debug.find([' ', '{', '(']).unwrap_or(debug.len());
    debug[..end].to_owned()
}

fn check_perform_steps(problems: &mut Problems, at: &str, inputs: &[PerformStep]) {
    if inputs.is_empty() || inputs.len() > PERFORM_MAX_STEPS {
        problems.push(at, format!("actor.perform needs 1..={PERFORM_MAX_STEPS} input steps"));
    }
    for (index, step) in inputs.iter().enumerate() {
        if step.frames == 0 || step.frames > PERFORM_STEP_MAX_FRAMES {
            problems.push(at, format!("actor.perform step {index}: frames must be 1..={PERFORM_STEP_MAX_FRAMES}"));
        }
        let mut seen = BTreeSet::new();
        if step.keys.iter().any(|key| !seen.insert(*key as u8)) {
            problems.push(at, format!("actor.perform step {index}: a key is listed twice"));
        }
        let has = |key: PerformKey| step.keys.contains(&key);
        if (has(PerformKey::Forward) && has(PerformKey::Back)) || (has(PerformKey::Left) && has(PerformKey::Right)) {
            problems.push(at, format!("actor.perform step {index}: opposite directions at once"));
        }
    }
}

/// A voice entry of the right kind.
pub(crate) fn need_line(problems: &mut Problems, at: &str, lines: &Lines, key: &str, kind: LineKind) {
    match lines.get(key) {
        None => problems.push(at, format!("unknown voice entry {key:?}")),
        Some(found) if *found != kind => problems.push(
            at,
            match kind {
                LineKind::Line => format!("{key:?} is a sound cue, not a spoken line"),
                LineKind::Sfx => format!("{key:?} is a spoken line, not a sound cue"),
            },
        ),
        Some(_) => {}
    }
}

/// An enemy a destroy / boss / pursuit goal needs shot down: invincibility turned on for it must be turned off by
/// another action of the chapter (the player never fights an invincible target without an end).
pub(crate) fn check_invincible_targets(chapter: &Chapter, uses: &Uses, problems: &mut Problems, at: &str) {
    let mut targets: BTreeSet<&str> = BTreeSet::new();
    for objective in &chapter.objectives {
        match &objective.goal {
            Goal::Destroy { actors } => targets.extend(actors.iter().map(String::as_str)),
            Goal::Boss { actor, .. } | Goal::Pursuit { actor } => {
                targets.insert(actor.as_str());
            }
            _ => {}
        }
    }
    for target in targets {
        if uses.invincible_on.contains(target) && !uses.invincible_off.contains(target) {
            problems.push(
                at,
                format!("actor {target} must be shot down but is made invincible with no action that ends it"),
            );
        }
    }
}

/// Pools used by pool.stop / pool.empty must be started.
pub(crate) fn check_pools(uses: &Uses, problems: &mut Problems, at: &str) {
    for pool in uses.pools_used.difference(&uses.pools_started) {
        problems.push(at, format!("pool {pool:?} is used but never started"));
    }
}
