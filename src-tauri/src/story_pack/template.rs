//! `fhm2d_tool story new`: a chapter skeleton for one tempo (story mode game design, EXVS2-POC
//! `docs/agent-sessions/story-mode/game-design.md` section 9.2). The skeleton takes the map, music and
//! unit ids of a chapter the story already has, follows the tempo's recipe (section 2.1) and passes
//! `validate`; the author then rewrites its texts in every language and moves its points.

use super::model::*;
use super::validate_source;
use serde::Serialize;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewChapterReport {
    pub chapter: String,
    pub story: String,
    pub tempo: String,
    pub file: String,
    pub texts_added: usize,
}

/// The numbers of one tempo's recipe.
struct Recipe {
    time_limit: u32,
    par: u32,
    start_enemies: usize,
    pool: usize,
    pool_alive: u32,
    goal: &'static str,
}

fn recipe(tempo: Tempo) -> Recipe {
    match tempo {
        Tempo::Blitz => Recipe { time_limit: 5400, par: 3000, start_enemies: 0, pool: 8, pool_alive: 3, goal: "destroyCount" },
        Tempo::Standard => Recipe { time_limit: 9000, par: 5400, start_enemies: 3, pool: 0, pool_alive: 0, goal: "boss" },
        Tempo::Siege => Recipe { time_limit: 14400, par: 9000, start_enemies: 2, pool: 6, pool_alive: 2, goal: "survive" },
        Tempo::Duel => Recipe { time_limit: 10800, par: 6000, start_enemies: 0, pool: 0, pool_alive: 0, goal: "boss" },
        Tempo::Escort => Recipe { time_limit: 10800, par: 6600, start_enemies: 2, pool: 4, pool_alive: 2, goal: "reach" },
        Tempo::Pursuit => Recipe { time_limit: 7200, par: 4200, start_enemies: 2, pool: 0, pool_alive: 0, goal: "pursuit" },
        Tempo::Prologue => Recipe { time_limit: 5400, par: 2700, start_enemies: 2, pool: 0, pool_alive: 0, goal: "destroyCount" },
    }
}

fn read_value(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_value(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())? + "\n";
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Spawn heights of the official mission rows on Side 7 (ground at y 0): units placed at the start stand at y 200 and
/// land during the READY intro; units sent in later fly in low, at about y 100.
const START_HEIGHT: i32 = 200;
const FLY_IN_HEIGHT: i32 = 100;
/// Alternative spawn points lie this far to either side, kept inside the field's wall (about 491 on Side 7).
const ALTERNATIVE_SHIFT: i32 = 240;
const FIELD_HALF: i32 = 440;

/// An enemy as the official rows place one: standing at the start, flying in when a trigger sends it.
fn enemy(key: &str, unit: u32, [x, z]: [i32; 2], deploy: &str, role: &str) -> Value {
    let (y, entry) = if deploy == "start" {
        (START_HEIGHT, json!({ "style": "stand", "frames": 1 }))
    } else {
        (FLY_IN_HEIGHT, json!({ "style": "flyIn", "frames": 60 }))
    };
    json!({
        "key": key, "unit": unit, "team": "enemy", "role": role, "deploy": deploy, "aiLevel": 4,
        "spawn": { "pos": [x, y, z], "facing": 180, "entry": entry,
                   "alternatives": [[(x + ALTERNATIVE_SHIFT).clamp(-FIELD_HALF, FIELD_HALF), y, z],
                                    [(x - ALTERNATIVE_SHIFT).clamp(-FIELD_HALF, FIELD_HALF), y, z]] }
    })
}

/// The skeleton's loading briefing: its bosses in the boss frames, the first other enemies in the enemy frames.
fn loading_screen(actors: &[Value]) -> Value {
    let frame = |actor: &&Value| json!({ "actor": actor["key"], "pilotName": false });
    let enemies: Vec<&Value> = actors.iter().filter(|actor| actor["team"] == "enemy").collect();
    let bosses: Vec<Value> =
        enemies.iter().filter(|actor| actor["role"] == "boss").take(BRIEFING_BOSS_FRAMES).map(frame).collect();
    let others: Vec<Value> =
        enemies.iter().filter(|actor| actor["role"] != "boss").take(BRIEFING_ENEMY_FRAMES).map(frame).collect();
    let class = if bosses.is_empty() { "standard" } else { "boss" };
    json!({ "code": "A-1", "class": class, "bosses": bosses, "enemies": others })
}

/// The chapter JSON and its texts (key, English text) for a tempo.
fn skeleton(key: &str, tempo: Tempo, reference: &Chapter, unit: u32) -> (Value, Vec<(String, String)>) {
    let r = recipe(tempo);
    let t = |name: &str| format!("chapter.{key}.{name}");
    let mut texts = vec![
        (t("title"), format!("New {} chapter", tempo.name())),
        (t("briefing"), "Describe the situation, the enemy and what the player must do.".to_string()),
        (t("scene"), "Name the original scene this chapter recreates.".to_string()),
        (t("epilogue"), "Tell what happened after the battle.".to_string()),
        (t("goal"), "Win the battle.".to_string()),
        (t("star"), "Clear within the par time.".to_string()),
        (t("fail"), "Watch the objective marker and keep the pressure off it.".to_string()),
    ];
    let mut actors = vec![json!({
        "key": "player", "unit": "player", "team": "player", "role": "normal", "deploy": "start", "aiLevel": 5,
        "spawn": { "pos": [0, START_HEIGHT, -300], "facing": 0, "entry": { "style": "stand", "frames": 1 } }
    })];
    for i in 0..r.start_enemies {
        actors.push(enemy(&format!("guard_{i}"), unit, [-120 + 120 * i as i32, 300], "start", "normal"));
    }
    let pool: Vec<String> = (0..r.pool).map(|i| format!("wave_{i}")).collect();
    for (i, name) in pool.iter().enumerate() {
        actors.push(enemy(name, unit, [-300 + 150 * (i as i32 % 5), 460], "trigger", "normal"));
    }
    let mut triggers = vec![json!({ "key": "intro", "when": { "event": "battle.go" },
        "do": [ { "op": "objective.show", "objective": "goal" }, { "op": "objective.show", "objective": "star" } ] })];
    if !pool.is_empty() {
        triggers.push(json!({ "key": "pressure", "when": { "event": "time.at", "frames": 120 },
            "do": [ { "op": "pool.start", "pool": "waves", "actors": pool, "alive": r.pool_alive } ] }));
    }
    let mut areas = Vec::new();
    let goal = match r.goal {
        "destroyCount" => json!({ "type": "destroyCount", "team": "enemy", "count": (r.start_enemies + r.pool) as u32 }),
        "survive" => json!({ "type": "survive", "frames": r.par }),
        "reach" => {
            areas.push(json!({ "key": "goal_area", "shape": "cylinder", "center": [0, 0, 380], "radius": 100, "height": 400, "marker": "goal" }));
            json!({ "type": "reach", "area": "goal_area", "who": { "actor": "player" } })
        }
        "pursuit" => {
            actors.push(enemy("target", unit, [0, 400], "start", "normal"));
            triggers.push(json!({ "key": "flee", "when": { "event": "battle.go" },
                "do": [ { "op": "actor.retreat", "actor": "target", "path": "escape_route", "invincible": false, "despawnAs": "escaped" } ] }));
            json!({ "type": "pursuit", "actor": "target" })
        }
        _ => {
            let mut ace = enemy("ace", unit, [0, 420], "start", "boss");
            ace["card"] = json!({ "title": t("ace_card_title"), "text": t("ace_card_text") });
            actors.push(ace);
            texts.push((t("ace_card_title"), "Name the ace pilot.".to_string()));
            texts.push((t("ace_card_text"), "One line about the ace.".to_string()));
            json!({ "type": "boss", "actor": "ace", "escapeCounts": false })
        }
    };
    let paths = if r.goal == "pursuit" { vec![json!({ "key": "escape_route", "points": [[0, 200, 900], [0, 300, 1600]] })] } else { Vec::new() };
    let loading_screen = loading_screen(&actors);
    let chapter = json!({
        "format": FORMAT, "kind": "chapter", "key": key,
        "title": t("title"), "briefing": t("briefing"), "scene": t("scene"),
        "hook": format!("{} chapter: rewrite this note with the one idea that makes it different", tempo.name()),
        "tempo": tempo.name(), "epilogue": t("epilogue"),
        "stage": {
            "map": format!("0x{:08X}", reference.stage.map.0), "bgm": format!("0x{:08X}", reference.stage.bgm.0),
            "timeLimitFrames": r.time_limit, "parFrames": r.par, "seed": crate::story_pack::content_id(key),
            "partner": "none", "machine": { "rule": "free" },
            "teams": { "player": { "cost": 3000 }, "enemy": { "cost": 0 } }
        },
        "loadingScreen": loading_screen,
        "actors": actors, "areas": areas, "paths": paths,
        "objectives": [
            { "key": "goal", "caption": t("goal"), "primary": true, "goal": goal, "failHint": t("fail") },
            { "key": "star", "caption": t("star"), "primary": false, "goal": { "type": "timeUnder", "frames": r.par } }
        ],
        "triggers": triggers
    });
    (chapter, texts)
}

/// Writes `chapters/<chapter>.json`, adds its texts to every language table and lists it at the end of `story`.
pub fn new_chapter(root: &Path, chapter_key: &str, story_key: &str, tempo: Tempo) -> Result<NewChapterReport, String> {
    let pack = validate_source(root, None)?;
    let story = pack.stories.iter().find(|s| s.key == story_key).ok_or_else(|| format!("unknown story {story_key}"))?;
    if pack.chapters.iter().any(|c| c.key == chapter_key) {
        return Err(format!("chapter {chapter_key} exists"));
    }
    let reference = story
        .chapters
        .iter()
        .find_map(|key| pack.chapters.iter().find(|c| &c.key == key))
        .ok_or_else(|| format!("story {story_key} has no chapter to take the map and units from"))?;
    let unit = reference
        .actors
        .iter()
        .find_map(|a| match (a.team, a.unit) {
            (Team::Enemy, UnitRef::Id(id)) => Some(id),
            _ => None,
        })
        .ok_or_else(|| format!("chapter {} has no enemy unit id to reuse", reference.key))?;
    let (chapter, texts) = skeleton(chapter_key, tempo, reference, unit);
    let chapter_path = root.join(MemberKind::Chapter.source_dir()).join(format!("{chapter_key}.json"));
    let story_path = root.join(MemberKind::Story.source_dir()).join(format!("{story_key}.json"));
    let text_paths: Vec<PathBuf> =
        pack.texts.iter().map(|t| root.join(MemberKind::Text.source_dir()).join(format!("{}.json", t.key))).collect();
    // Keep the files the command changes, so a refused result is put back as it was.
    let originals: Vec<(PathBuf, Vec<u8>)> = std::iter::once(story_path.clone())
        .chain(text_paths.iter().cloned())
        .map(|path| fs::read(&path).map(|bytes| (path.clone(), bytes)).map_err(|e| format!("{}: {e}", path.display())))
        .collect::<Result<_, _>>()?;
    let apply = || -> Result<(), String> {
        write_value(&chapter_path, &chapter)?;
        let mut story_value = read_value(&story_path)?;
        story_value["chapters"].as_array_mut().ok_or("story chapters is not a list")?.push(json!(chapter_key));
        write_value(&story_path, &story_value)?;
        for path in &text_paths {
            let mut table = read_value(path)?;
            let strings = table["strings"].as_object_mut().ok_or("text strings is not an object")?;
            for (key, text) in &texts {
                strings.insert(key.clone(), json!(text));
            }
            write_value(path, &table)?;
        }
        validate_source(root, None).map(|_| ())
    };
    if let Err(error) = apply() {
        for (path, bytes) in &originals {
            fs::write(path, bytes).map_err(|e| format!("{error}; restoring {}: {e}", path.display()))?;
        }
        if chapter_path.exists() {
            fs::remove_file(&chapter_path).map_err(|e| format!("{error}; removing {}: {e}", chapter_path.display()))?;
        }
        return Err(format!("the skeleton was refused and the source tree restored: {error}"));
    }
    Ok(NewChapterReport {
        chapter: chapter_key.to_string(),
        story: story_key.to_string(),
        tempo: tempo.name().to_string(),
        file: chapter_path.display().to_string(),
        texts_added: texts.len(),
    })
}
