//! Checks of the cutscenes, the media member and the R22 events and actions (`docs/story-mode/story-pack-format.md`
//! section 4.7). Called from `validate.rs`; the same rules and messages are ported to the game side (EXVS2-POC
//! `game/story/StoryValidateCutscene.cpp`).

use super::model::*;
use super::validate::{check_action, local_key_ok, need, need_actor, Problems, Scope, Uses};
use super::validate_play::Lines;
use super::StoryPack;
use std::collections::{BTreeMap, BTreeSet};

/// The media member's items by key.
pub(crate) type Media<'a> = BTreeMap<&'a str, &'a MediaItem>;

/// Scene effect stems (`effect.play`); the field marker set stays closed.
pub(crate) const SCENE_EFFECT_PREFIX: &str = "eff_story_fx_";

/// What a cutscene track may run: the scene's camera, units, lines, sounds, effects and media. Everything that
/// changes the battle's rules (objectives, phases, pools, timers, holds, waits, the result) stays in triggers.
fn track_allowed(action: &Action) -> bool {
    matches!(
        action,
        Action::CameraShot { .. }
            | Action::CameraRelease
            | Action::CameraPath { .. }
            | Action::CameraShake { .. }
            | Action::ActorSpawn { .. }
            | Action::ActorDespawn { .. }
            | Action::ActorPlace { .. }
            | Action::ActorPerform { .. }
            | Action::ActorKill { .. }
            | Action::ActorFinish { .. }
            | Action::ActorVisible { .. }
            | Action::ActorSetInvincible { .. }
            | Action::ActorSetHp { .. }
            | Action::ActorSetAi { .. }
            | Action::EffectSpawn { .. }
            | Action::EffectPlay { .. }
            | Action::VoicePlay { .. }
            | Action::SfxPlay { .. }
            | Action::CaptionShow { .. }
            | Action::SoundMix { .. }
            | Action::SoundReset { .. }
            | Action::ScreenFade { .. }
            | Action::ScreenFadeIn { .. }
            | Action::TimeScale { .. }
            | Action::MediaImage { .. }
            | Action::MediaMovie { .. }
            | Action::MediaClear { .. }
            | Action::FlagSet { .. }
            | Action::FlagClear { .. }
            | Action::BgmPlay { .. }
    )
}

/// The `op` of an action, for messages.
pub(crate) fn op_name(action: &Action) -> String {
    serde_json::to_value(action)
        .ok()
        .and_then(|value| value.get("op").and_then(|op| op.as_str()).map(str::to_string))
        .unwrap_or_else(|| "?".to_string())
}

/// A media file path under the story media folder: lower case segments, forward slashes, the kind's extension.
fn media_path_ok(file: &str, kind: MediaKind) -> bool {
    let segments_ok = !file.is_empty()
        && file.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-' || b == b'.')
        });
    let extension_ok = match kind {
        MediaKind::Movie => file.ends_with(".mp4"),
        MediaKind::Image => file.ends_with(".png") || file.ends_with(".jpg") || file.ends_with(".jpeg"),
    };
    segments_ok && extension_ok
}

/// Pack-wide: the one media member and its items.
pub(crate) fn check_media<'a>(pack: &'a StoryPack, problems: &mut Problems) -> Media<'a> {
    let mut media = Media::new();
    if pack.media.len() > 1 {
        problems.push("media", "a pack holds at most one media member");
    }
    let languages: BTreeSet<Language> = pack.header.languages.iter().copied().collect();
    for bank in &pack.media {
        let at = format!("media {}", bank.key);
        if bank.key != MEDIA_BANK_KEY {
            problems.push(&at, format!("key must be {MEDIA_BANK_KEY:?}"));
        }
        for item in &bank.items {
            let iat = format!("{at} item {}", item.key);
            if !local_key_ok(&item.key) || media.insert(item.key.as_str(), item).is_some() {
                problems.push(&iat, "key must be lower case letters, digits and _, and unique");
            }
            match &item.file {
                MediaFile::All(file) if !media_path_ok(file, item.kind) => problems.push(&iat, bad_file(file, item.kind)),
                MediaFile::All(_) => {}
                MediaFile::PerLanguage(map) => {
                    let named: BTreeSet<Language> = map.keys().copied().collect();
                    if named != languages {
                        problems.push(&iat, "a per-language file names a file for every pack language, and only those");
                    }
                    for file in map.values().filter(|file| !media_path_ok(file, item.kind)) {
                        problems.push(&iat, bad_file(file, item.kind));
                    }
                }
            }
            check_item_facts(item, problems, &iat);
        }
    }
    media
}

fn bad_file(file: &str, kind: MediaKind) -> String {
    let extensions = match kind {
        MediaKind::Movie => ".mp4",
        MediaKind::Image => ".png / .jpg",
    };
    format!(
        "file {file:?} must be a path under {MEDIA_GAME_DIR} (lower case letters, digits, _ - . and /) ending in {extensions}"
    )
}

fn check_item_facts(item: &MediaItem, problems: &mut Problems, at: &str) {
    let (max_width, max_height) = match item.kind {
        MediaKind::Movie => (MOVIE_MAX_WIDTH, MOVIE_MAX_HEIGHT),
        MediaKind::Image => (IMAGE_MAX_SIDE, IMAGE_MAX_SIDE),
    };
    if item.width == 0 || item.height == 0 || item.width > max_width || item.height > max_height {
        problems.push(at, format!("width x height must be 1..={max_width} x 1..={max_height}"));
    }
    match item.kind {
        MediaKind::Movie if item.frames == 0 || item.frames > MOVIE_MAX_FRAMES => {
            problems.push(at, format!("a movie lasts 1..={MOVIE_MAX_FRAMES} frames"))
        }
        MediaKind::Image if item.frames != 0 || item.audio => problems.push(at, "a picture has no frames and no audio"),
        _ => {}
    }
}

/// The new events.
pub(crate) fn check_cutscene_event(event: &Event, scope: &Scope, problems: &mut Problems, at: &str) {
    match event {
        Event::ActorDown { actor, by } | Event::ActorDestroyed { actor, by } => {
            need_actor(problems, at, scope, actor);
            if let Some(by) = by {
                need_actor(problems, at, scope, by);
                if by == actor {
                    let name = if matches!(event, Event::ActorDown { .. }) { "actor.down" } else { "actor.destroyed" };
                    problems.push(at, format!("{name}: by names the actor itself"));
                }
            }
        }
        Event::CutsceneFinished { cutscene } => need_cutscene(problems, at, scope, cutscene),
        Event::MediaFinished { media } => {
            if !scope.media.contains_key(media.as_str()) {
                problems.push(at, format!("unknown media {media:?}"));
            }
        }
        _ => {}
    }
}

fn need_cutscene(problems: &mut Problems, at: &str, scope: &Scope, cutscene: &str) {
    if !scope.cutscenes.contains_key(cutscene) {
        problems.push(at, format!("unknown cutscene {cutscene:?}"));
    }
}

fn need_media(problems: &mut Problems, at: &str, scope: &Scope, what: &str, media: &str, kind: MediaKind) {
    match scope.media.get(media) {
        None => problems.push(at, format!("{what}: unknown media {media:?}")),
        Some(item) if item.kind != kind => {
            problems.push(at, format!("{what}: media {media:?} is a {:?}", item.kind).to_lowercase())
        }
        Some(_) => {}
    }
}

fn fade_layer_frames_ok(problems: &mut Problems, at: &str, what: &str, frames: u16) {
    if frames > MEDIA_FADE_MAX_FRAMES {
        problems.push(at, format!("{what} fadeFrames must be 0..={MEDIA_FADE_MAX_FRAMES}"));
    }
}

fn pan_ok(problems: &mut Problems, at: &str, pose: &PanPose) {
    if pose.x.unsigned_abs() > IMAGE_PAN_OFFSET_MAX.unsigned_abs() || pose.y.unsigned_abs() > IMAGE_PAN_OFFSET_MAX.unsigned_abs() {
        problems.push(at, format!("media.image pan x / y must be -{IMAGE_PAN_OFFSET_MAX}..={IMAGE_PAN_OFFSET_MAX} per mille"));
    }
    if !(IMAGE_ZOOM_MIN_PERMILLE..=IMAGE_ZOOM_MAX_PERMILLE).contains(&pose.zoom) {
        problems.push(at, format!("media.image pan zoom must be {IMAGE_ZOOM_MIN_PERMILLE}..={IMAGE_ZOOM_MAX_PERMILLE} per mille"));
    }
}

fn check_camera_path(problems: &mut Problems, at: &str, scope: &Scope, keys: &[CameraPathKey], look_at: Option<&ShotTarget>, blend: Option<u16>) {
    if !(CAMERA_PATH_MIN_KEYS..=CAMERA_PATH_MAX_KEYS).contains(&keys.len()) {
        problems.push(at, format!("camera.path needs {CAMERA_PATH_MIN_KEYS}..={CAMERA_PATH_MAX_KEYS} keys"));
        return;
    }
    if keys[0].frame != 0 {
        problems.push(at, "camera.path: the first key is at frame 0");
    }
    if keys.windows(2).any(|pair| pair[1].frame <= pair[0].frame) {
        problems.push(at, "camera.path: key frames must rise");
    }
    let length = keys[keys.len() - 1].frame;
    if length > CAMERA_PATH_MAX_FRAMES {
        problems.push(at, format!("camera.path lasts at most {CAMERA_PATH_MAX_FRAMES} frames"));
    }
    if keys.iter().any(|key| key.fov.is_some()) && !keys.iter().all(|key| key.fov.is_some()) {
        problems.push(at, "camera.path: give fov on every key or on none");
    }
    for key in keys {
        let framing = ShotFraming {
            azimuth: key.azimuth,
            distance: key.distance,
            height: key.height,
            elevation: key.elevation,
            fov: key.fov,
            roll: key.roll,
        };
        super::validate_play::check_shot_framing(problems, at, "camera.path key", &framing);
    }
    if let Some(look_at) = look_at {
        super::validate_play::check_shot_target(problems, at, scope, "camera.path lookAt", look_at, true);
    }
    if blend.is_some_and(|blend| blend > CAMERA_BLEND_MAX_FRAMES || 2 * u32::from(blend) > length) {
        problems.push(at, format!("camera.path blendFrames must be 0..={CAMERA_BLEND_MAX_FRAMES} and fit twice in the path"));
    }
}

/// The new actions' own fields; where an action may stand is checked with its trigger or cutscene.
pub(crate) fn check_cutscene_action(action: &Action, scope: &Scope, problems: &mut Problems, at: &str) {
    match action {
        Action::CutscenePlay { cutscene, lead_in } => {
            need_cutscene(problems, at, scope, cutscene);
            if let Some(lead_in) = lead_in {
                if lead_in.fade_frames > CUTSCENE_FADE_MAX_FRAMES {
                    problems.push(at, format!("cutscene.play leadIn fadeFrames must be 0..={CUTSCENE_FADE_MAX_FRAMES}"));
                }
                if lead_in.alpha.is_some_and(|alpha| alpha == 0 || alpha > 1000) {
                    problems.push(at, "cutscene.play leadIn alpha must be 1..=1000 per mille");
                }
            }
        }
        Action::HudHide | Action::HudShow => {
            if scope.in_track {
                problems.push(at, "hud.hide / hud.show: a cutscene's hud field owns the HUD inside it");
            }
        }
        Action::ActorVisible { actor, .. } => need_actor(problems, at, scope, actor),
        Action::TimeScale { rate, frames } => {
            if !(TIME_SCALE_MIN_PERMILLE..=TIME_SCALE_MAX_PERMILLE).contains(rate) {
                problems.push(at, format!("time.scale rate must be {TIME_SCALE_MIN_PERMILLE}..={TIME_SCALE_MAX_PERMILLE} per mille"));
            }
            if *frames == 0 || *frames > TIME_SCALE_MAX_FRAMES {
                problems.push(at, format!("time.scale frames must be 1..={TIME_SCALE_MAX_FRAMES}"));
            }
        }
        Action::EffectPlay { effect, at: place, scale } => {
            if !effect.starts_with(SCENE_EFFECT_PREFIX) || !scope.effects.contains(effect.as_str()) {
                problems.push(at, format!("effect.play: {effect:?} is not a scene effect of the pack ({SCENE_EFFECT_PREFIX}<name>)"));
            }
            let given = [place.pos.is_some(), place.area.is_some(), place.actor.is_some()].into_iter().filter(|given| *given).count();
            if given != 1 {
                problems.push(at, "effect.play: at is exactly one of pos, area, actor");
            }
            if let Some(area) = &place.area {
                need(problems, at, "area", &scope.areas, area);
            }
            if let Some(actor) = &place.actor {
                need_actor(problems, at, scope, actor);
            }
            if scale.is_some_and(|scale| !(EFFECT_SCALE_MIN_PERMILLE..=EFFECT_SCALE_MAX_PERMILLE).contains(&scale)) {
                problems.push(at, format!("effect.play scale must be {EFFECT_SCALE_MIN_PERMILLE}..={EFFECT_SCALE_MAX_PERMILLE} per mille"));
            }
        }
        Action::CameraPath { keys, look_at, blend_frames } => {
            check_camera_path(problems, at, scope, keys, look_at.as_ref(), *blend_frames)
        }
        Action::MediaImage { media, frames, fade_frames, pan, .. } => {
            need_media(problems, at, scope, "media.image", media, MediaKind::Image);
            if *frames == 0 || *frames > CUTSCENE_MAX_FRAMES {
                problems.push(at, format!("media.image frames must be 1..={CUTSCENE_MAX_FRAMES}"));
            }
            fade_layer_frames_ok(problems, at, "media.image", *fade_frames);
            if 2 * u32::from(*fade_frames) > *frames {
                problems.push(at, "media.image: its fade in and out must fit in its frames");
            }
            if let Some(pan) = pan {
                pan_ok(problems, at, &pan.from);
                pan_ok(problems, at, &pan.to);
            }
        }
        Action::MediaMovie { media, volume, .. } => {
            need_media(problems, at, scope, "media.movie", media, MediaKind::Movie);
            if volume.is_some_and(|volume| volume > 1000) {
                problems.push(at, "media.movie volume must be 0..=1000 per mille");
            }
        }
        Action::MediaClear { fade_frames } => fade_layer_frames_ok(problems, at, "media.clear", *fade_frames),
        _ => {}
    }
    if matches!(action, Action::MediaImage { .. } | Action::MediaMovie { .. } | Action::MediaClear { .. }) && !scope.in_track {
        problems.push(at, format!("{} runs only in a cutscene track", op_name(action)));
    }
}

/// Stage, cast actors, cutscenes and the triggers that play them.
pub(crate) fn check_chapter_cutscenes<'a>(
    chapter: &'a Chapter,
    scope: &Scope<'a>,
    text_keys: &BTreeSet<String>,
    lines: &Lines,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    if chapter
        .stage
        .lose_delay_frames
        .is_some_and(|frames| !(LOSE_DELAY_MIN_FRAMES..=LOSE_DELAY_MAX_FRAMES).contains(&frames))
    {
        problems.push(at, format!("stage.loseDelayFrames must be {LOSE_DELAY_MIN_FRAMES}..={LOSE_DELAY_MAX_FRAMES}"));
    }
    let mut keys = BTreeSet::new();
    for cutscene in &chapter.cutscenes {
        if !local_key_ok(&cutscene.key) || !keys.insert(cutscene.key.as_str()) {
            problems.push(at, format!("cutscene key {:?} must be lower case letters, digits and _, and unique", cutscene.key));
        }
        check_cutscene(cutscene, scope, text_keys, lines, problems, &format!("{at} cutscene {}", cutscene.key), uses);
    }
    check_cast_actors(chapter, problems, at);
    check_plays(chapter, scope, problems, at);
}

fn check_cutscene<'a>(
    cutscene: &'a Cutscene,
    scope: &Scope<'a>,
    text_keys: &BTreeSet<String>,
    lines: &Lines,
    problems: &mut Problems,
    at: &str,
    uses: &mut Uses<'a>,
) {
    if cutscene.frames == 0 || cutscene.frames > CUTSCENE_MAX_FRAMES {
        problems.push(at, format!("frames must be 1..={CUTSCENE_MAX_FRAMES}"));
    }
    if cutscene.end != CutsceneEnd::Resume && (cutscene.restore.is_some() || cutscene.out_frames.is_some()) {
        problems.push(at, "restore and outFrames are for end resume (the battle goes on)");
    }
    if cutscene.out_frames.is_some_and(|frames| frames > CUTSCENE_FADE_MAX_FRAMES) {
        problems.push(at, format!("outFrames must be 0..={CUTSCENE_FADE_MAX_FRAMES}"));
    }
    let mut cast = BTreeSet::new();
    for actor in &cutscene.cast {
        match scope.actors.get(actor.as_str()) {
            None => problems.push(at, format!("cast: unknown actor {actor:?}")),
            Some(unit) if unit.deploy != Deploy::Cast => {
                problems.push(at, format!("cast: actor {actor} must deploy cast (it exists only inside cutscenes)"))
            }
            Some(_) => {}
        }
        if !cast.insert(actor.as_str()) {
            problems.push(at, format!("cast: actor {actor} is listed twice"));
        }
    }
    let track_scope = scope.for_cutscene(cast);
    let mut previous = 0;
    for (index, track) in cutscene.tracks.iter().enumerate() {
        let tat = format!("{at} track {index} (frame {})", track.frame);
        if track.frame < previous {
            problems.push(&tat, "tracks are listed in frame order");
        }
        previous = track.frame;
        if track.frame > cutscene.frames {
            problems.push(&tat, format!("frame is past the cutscene's {} frames", cutscene.frames));
        }
        if !track_allowed(&track.action) {
            problems.push(&tat, format!("{} cannot run inside a cutscene (triggers own it)", op_name(&track.action)));
            continue;
        }
        check_action(&track.action, &track_scope, text_keys, lines, problems, &tat, uses);
        if let Action::MediaImage { frames, .. } = &track.action {
            if track.frame.saturating_add(*frames) > cutscene.frames {
                problems.push(&tat, "media.image: the picture must end inside the cutscene's frames");
            }
        }
        if let Action::ActorPerform { actor, .. } = &track.action {
            if track_scope.actors.get(actor.as_str()).is_some_and(|unit| is_assist_unit(&unit.unit)) {
                problems.push(&tat, format!("actor.perform: {actor} is an assist-only unit (no control scripts)"));
            }
        }
    }
}

/// `deploy: cast` actors: cast by a cutscene, never a seat, a boss, a protected or escorted unit, a card or a profile.
fn check_cast_actors(chapter: &Chapter, problems: &mut Problems, at: &str) {
    let cast: BTreeSet<&str> = chapter.cutscenes.iter().flat_map(|c| c.cast.iter().map(String::as_str)).collect();
    for actor in chapter.actors.iter().filter(|actor| actor.deploy == Deploy::Cast) {
        let aat = format!("{at} actor {}", actor.key);
        if !cast.contains(actor.key.as_str()) {
            problems.push(&aat, "deploys cast but no cutscene casts it");
        }
        if actor.role != Role::Normal {
            problems.push(&aat, "a cast actor has role normal (it is never counted)");
        }
        if actor.card.is_some() || actor.profile.is_some() || actor.revive != 0 {
            problems.push(&aat, "a cast actor has no card, profile or revive (it is never counted)");
        }
        if !actor.spawn.alternatives.is_empty() {
            problems.push(&aat, "a cast actor stands where its spawn says: no alternatives");
        }
    }
}

/// Where `cutscene.play` stands: `end: conclude` only from `battle.decided` (and nothing else from there), the opening
/// only before its countdown with `end: resume`; every cutscene is played somewhere. `battle.decided` triggers never
/// decide the battle again.
fn check_plays(chapter: &Chapter, scope: &Scope, problems: &mut Problems, at: &str) {
    let mut played = BTreeSet::new();
    let mut plays: BTreeMap<&str, usize> = BTreeMap::new();
    for trigger in &chapter.triggers {
        let tat = format!("{at} trigger {}", trigger.key);
        let decided = matches!(trigger.when, Event::BattleDecided { .. });
        let intro = matches!(trigger.when, Event::BattleIntro);
        let mut counted_down = false;
        for action in &trigger.actions {
            match action {
                Action::BattleCountdown => counted_down = true,
                Action::CutscenePlay { cutscene, .. } => {
                    played.insert(cutscene.as_str());
                    *plays.entry(cutscene.as_str()).or_default() += if trigger.once { 1 } else { 2 };
                    let Some(scene) = scope.cutscenes.get(cutscene.as_str()) else {
                        continue;
                    };
                    if decided != (scene.end == CutsceneEnd::Conclude) {
                        problems.push(&tat, format!(
                            "cutscene {cutscene}: a battle.decided trigger plays cutscenes with end conclude, and only it"
                        ));
                    }
                    if intro && (counted_down || scene.end != CutsceneEnd::Resume) {
                        problems.push(&tat, format!(
                            "cutscene {cutscene}: an opening cutscene comes before battle.countdown and ends with resume"
                        ));
                    }
                }
                Action::BattleWin
                | Action::BattleLose
                | Action::ObjectiveShow { .. }
                | Action::ObjectiveComplete { .. }
                | Action::ObjectiveFail { .. }
                    if decided =>
                {
                    problems.push(&tat, format!("battle.decided: {} cannot change a decided battle", op_name(action)));
                }
                _ => {}
            }
        }
    }
    for cutscene in &chapter.cutscenes {
        if !played.contains(cutscene.key.as_str()) {
            problems.push(at, format!("cutscene {} is never played (no cutscene.play names it)", cutscene.key));
        }
        // A cast actor leaves the field with its cutscene and never stands again in the same battle.
        if !cutscene.cast.is_empty() && plays.get(cutscene.key.as_str()).copied().unwrap_or(0) > 1 {
            problems.push(at, format!(
                "cutscene {} casts units: one cutscene.play in a once trigger plays it (a cast stands once per battle)",
                cutscene.key
            ));
        }
    }
}
