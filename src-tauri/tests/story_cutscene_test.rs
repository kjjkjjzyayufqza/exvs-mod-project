//! R22 cutscenes and media: the validator on the real story source (E:\XB\mod is the source of every pack) with one
//! lab chapter rewritten per case. Each refusal is checked by its message, as the game side ports the same text.

use app_lib::story_pack::{read_source_texts, validate_texts, Problem, SourceText};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const SOURCE: &str = r"E:\XB\mod\051mission\story\source";
const CHAPTER: &str = "chapters/test.lab.ch06.json";
const MEDIA: &str = "media/media.json";

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create");
    for entry in fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

/// A copy of the source tree (the effects are read from disk) and its member texts.
struct Tree {
    _temp: tempfile::TempDir,
    root: PathBuf,
    files: Vec<SourceText>,
}

impl Tree {
    fn new() -> Tree {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path().join("source");
        copy_tree(Path::new(SOURCE), &root);
        let files = read_source_texts(&root).expect("source texts");
        Tree { _temp: temp, root, files }
    }

    fn chapter(&self) -> Value {
        let text = &self.files.iter().find(|f| f.path == CHAPTER).expect("lab chapter").text;
        serde_json::from_str(text).expect("chapter json")
    }

    fn set(&mut self, path: &str, value: &Value) {
        let text = serde_json::to_string_pretty(value).expect("json");
        match self.files.iter_mut().find(|f| f.path == path) {
            Some(file) => file.text = text,
            None => self.files.push(SourceText { path: path.to_string(), text }),
        }
    }

    fn problems(&self) -> Vec<Problem> {
        validate_texts(&self.root, &self.files)
    }
}

fn media_bank() -> Value {
    json!({
        "format": "exvs2.story/1", "kind": "media", "key": "media",
        "items": [
            { "key": "lab_still", "kind": "image", "file": "lab/still.png", "width": 1920, "height": 1080 },
            { "key": "lab_movie", "kind": "movie", "file": "lab/movie.mp4", "width": 1920, "height": 1080,
              "frames": 600, "audio": true },
            { "key": "lab_silent", "kind": "movie", "file": "lab/movie_noaudio.mp4", "width": 1280, "height": 720,
              "frames": 240 }
        ]
    })
}

/// The lab chapter with a cast actor, a mid-battle cutscene after the target's down and a defeat cutscene.
fn scene_chapter(tree: &Tree) -> Value {
    let mut chapter = tree.chapter();
    let title = chapter["title"].clone();
    chapter["stage"]["loseDelayFrames"] = json!(300);
    chapter["actors"].as_array_mut().unwrap().push(json!({
        "key": "cs_ally", "unit": 1008001, "team": "player", "role": "normal", "deploy": "cast", "aiLevel": 0,
        "spawn": { "pos": [0, 0, -300], "facing": 0, "entry": { "style": "stand", "frames": 1 } }
    }));
    chapter["cutscenes"] = json!([
        { "key": "target_falls", "letterbox": "both", "skip": "seen", "cast": ["cs_ally"], "end": "resume",
          "frames": 900,
          "tracks": [
            { "frame": 0, "op": "screen.fadeIn", "layer": "top", "frames": 40 },
            { "frame": 0, "op": "camera.shot", "at": { "pos": [0, 40, -200] }, "azimuth": 30, "distance": 180,
              "height": 20, "elevation": 8, "frames": 150 },
            { "frame": 60, "op": "caption.show", "text": title, "frames": 120 },
            { "frame": 150, "op": "actor.perform", "actor": "cs_ally", "aimAt": { "pos": [0, 0, 0] },
              "inputs": [ { "keys": ["shoot"], "frames": 30 } ] },
            { "frame": 150, "op": "actor.perform", "actor": "player",
              "inputs": [ { "keys": ["melee"], "frames": 40 } ] },
            { "frame": 200, "op": "camera.path", "keys": [
                { "frame": 0, "pos": [0, 0, 0], "azimuth": 0, "distance": 200, "height": 20, "elevation": 5 },
                { "frame": 120, "pos": [0, 0, 100], "azimuth": 90, "distance": 120, "height": 20, "elevation": 10 } ] },
            { "frame": 300, "op": "media.image", "media": "lab_still", "frames": 240, "fadeFrames": 20,
              "pan": { "from": { "x": 0, "y": 0, "zoom": 1000 }, "to": { "x": 50, "y": 0, "zoom": 1200 } } },
            { "frame": 540, "op": "media.movie", "media": "lab_movie" },
            { "frame": 540, "op": "time.scale", "rate": 250, "frames": 60 },
            { "frame": 860, "op": "screen.fade", "layer": "top", "color": "black", "frames": 40 }
          ] },
        { "key": "defeat", "cast": [], "end": "conclude", "frames": 300,
          "tracks": [ { "frame": 0, "op": "media.image", "media": "lab_still", "frames": 300 } ] }
    ]);
    let triggers = chapter["triggers"].as_array_mut().unwrap();
    triggers.push(json!({
        "key": "target_down", "when": { "event": "actor.down", "actor": "target" },
        "do": [ { "op": "wait", "frames": 120 },
                { "op": "cutscene.play", "cutscene": "target_falls",
                  "leadIn": { "color": "black", "fadeFrames": 180 } },
                { "op": "hud.hide" }, { "op": "hud.show" } ]
    }));
    triggers.push(json!({
        "key": "lost", "when": { "event": "battle.decided", "result": "lose" },
        "do": [ { "op": "cutscene.play", "cutscene": "defeat" } ]
    }));
    chapter
}

fn valid_tree() -> Tree {
    let mut tree = Tree::new();
    let chapter = scene_chapter(&tree);
    tree.set(CHAPTER, &chapter);
    tree.set(MEDIA, &media_bank());
    tree
}

/// A fresh source tree with the media member and the scene chapter (not yet written into the tree), for a case to edit.
fn scene_tree() -> (Tree, Value) {
    let mut tree = Tree::new();
    tree.set(MEDIA, &media_bank());
    let chapter = scene_chapter(&tree);
    (tree, chapter)
}

fn messages(problems: &[Problem]) -> Vec<String> {
    problems.iter().map(|p| format!("{}: {}", p.at, p.message)).collect()
}

fn assert_refused(tree: &Tree, needle: &str) {
    let found = messages(&tree.problems());
    assert!(found.iter().any(|m| m.contains(needle)), "expected {needle:?} among {found:#?}");
}

#[test]
fn accepts_a_cutscene_chapter_with_media() {
    let tree = valid_tree();
    let problems = tree.problems();
    assert!(problems.is_empty(), "{:#?}", messages(&problems));
}

#[test]
fn track_round_trips_with_frame_first() {
    let tree = valid_tree();
    let chapter: app_lib::story_pack::model::Chapter =
        serde_json::from_value(scene_chapter(&tree)).expect("typed chapter");
    let text = serde_json::to_string(&chapter.cutscenes[0].tracks[1]).expect("track json");
    assert!(text.starts_with("{\"frame\":0,\"op\":\"camera.shot\""), "{text}");
    let again: app_lib::story_pack::model::Track = serde_json::from_str(&text).expect("track back");
    assert_eq!(again.frame, 0);
}

#[test]
fn refuses_media_outside_tracks() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["triggers"].as_array_mut().unwrap().last_mut().unwrap()["do"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "op": "media.image", "media": "lab_still", "frames": 60 }));
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "media.image runs only in a cutscene track");
}

#[test]
fn refuses_a_cast_actor_in_a_trigger() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["triggers"].as_array_mut().unwrap().push(json!({
        "key": "bad", "when": { "event": "actor.destroyed", "actor": "cs_ally" }, "do": [ { "op": "battle.win" } ]
    }));
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "actor cs_ally deploys cast: only the tracks of a cutscene that casts it may name it");
}

#[test]
fn refuses_a_hold_in_a_track_and_a_track_past_the_end() {
    let (mut tree, mut chapter) = scene_tree();
    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks.push(json!({ "frame": 880, "op": "stage.hold", "frames": 30, "featured": ["player"] }));
    tracks.push(json!({ "frame": 901, "op": "sfx.play", "sfx": "sys_warning" }));
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "stage.hold cannot run inside a cutscene (triggers own it)");
    assert_refused(&tree, "frame is past the cutscene's 900 frames");
}

#[test]
fn refuses_conclude_outside_battle_decided() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["triggers"].as_array_mut().unwrap().push(json!({
        "key": "early_end", "when": { "event": "battle.go" }, "do": [ { "op": "cutscene.play", "cutscene": "defeat" } ]
    }));
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "a battle.decided trigger plays cutscenes with end conclude, and only it");
}

#[test]
fn refuses_wrong_media_kind_and_missing_language_files() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["cutscenes"][1]["tracks"][0]["media"] = json!("lab_movie");
    tree.set(CHAPTER, &chapter);
    let mut media = media_bank();
    media["items"][1]["file"] = json!({ "ja": "lab/movie_ja.mp4", "en": "lab/movie_en.mp4" });
    tree.set(MEDIA, &media);
    assert_refused(&tree, "media.image: media \"lab_movie\" is a movie");
    assert_refused(&tree, "a per-language file names a file for every pack language, and only those");
}

#[test]
fn refuses_an_unplayed_cutscene_and_bad_numbers() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["stage"]["loseDelayFrames"] = json!(100);
    chapter["cutscenes"].as_array_mut().unwrap().push(json!({ "key": "spare", "end": "resume", "frames": 60, "tracks": [] }));
    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks[8]["rate"] = json!(50);
    tracks[5]["keys"][0]["frame"] = json!(10);
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "cutscene spare is never played (no cutscene.play names it)");
    assert_refused(&tree, "stage.loseDelayFrames must be 180..=900");
    assert_refused(&tree, "time.scale rate must be 100..=999 per mille");
    assert_refused(&tree, "camera.path: the first key is at frame 0");
}

#[test]
fn refuses_the_player_perform_outside_a_cutscene() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["triggers"].as_array_mut().unwrap().push(json!({
        "key": "drive", "when": { "event": "battle.go" },
        "do": [ { "op": "actor.perform", "actor": "player", "inputs": [ { "keys": ["shoot"], "frames": 10 } ] } ]
    }));
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "actor.perform: player is driven by a player, not a CPU");
}

#[test]
fn refuses_a_cast_cutscene_played_twice() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["triggers"].as_array_mut().unwrap().push(json!({
        "key": "again", "once": false, "when": { "event": "time.every", "frames": 600 },
        "do": [ { "op": "cutscene.play", "cutscene": "target_falls" } ]
    }));
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "cutscene target_falls casts units: one cutscene.play in a once trigger plays it");
}

#[test]
fn checks_who_shot_a_unit_down() {
    let (mut tree, mut chapter) = scene_tree();
    let triggers = chapter["triggers"].as_array_mut().unwrap();
    triggers.push(json!({ "key": "by_player", "when": { "event": "actor.destroyed", "actor": "target", "by": "player" },
        "do": [ { "op": "wait", "frames": 1 } ] }));
    tree.set(CHAPTER, &chapter);
    let problems = tree.problems();
    assert!(problems.is_empty(), "{:#?}", messages(&problems));

    let triggers = chapter["triggers"].as_array_mut().unwrap();
    triggers.push(json!({ "key": "by_ghost", "when": { "event": "actor.down", "actor": "target", "by": "ghost" },
        "do": [ { "op": "wait", "frames": 1 } ] }));
    triggers.push(json!({ "key": "by_itself", "when": { "event": "actor.down", "actor": "target", "by": "target" },
        "do": [ { "op": "wait", "frames": 1 } ] }));
    tree.set(CHAPTER, &chapter);
    let found = messages(&tree.problems());
    assert!(found.iter().any(|m| m.contains("by_ghost") && m.contains("unknown actor \"ghost\"")), "{found:#?}");
    assert!(found.iter().any(|m| m.contains("by_itself") && m.contains("actor.down: by names the actor itself")), "{found:#?}");
}

#[test]
fn lint_warns_of_a_picture_under_the_lead_in() {
    let (mut tree, mut chapter) = scene_tree();
    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks.remove(0);
    tracks.insert(0, json!({ "frame": 0, "op": "media.image", "media": "lab_still", "frames": 60 }));
    tree.set(CHAPTER, &chapter);
    let problems = tree.problems();
    assert!(problems.is_empty(), "{:#?}", messages(&problems));
    let report = app_lib::story_pack::lint_texts(&tree.root, &tree.files).expect("lint");
    assert!(
        report.warnings.iter().any(|w| w.message.contains("lab_still starts under the top fade (100 %)")),
        "{:#?}",
        report.warnings
    );
}

#[test]
fn lint_takes_a_cutscene_spawn_as_announced() {
    let (mut tree, mut chapter) = scene_tree();
    chapter["actors"].as_array_mut().unwrap().push(json!({
        "key": "drop_in", "unit": 1008001, "team": "enemy", "role": "normal", "deploy": "trigger", "aiLevel": 1,
        "spawn": { "pos": [0, 200, 200], "facing": 180, "entry": { "style": "stand", "frames": 1 }, "telegraph": false }
    }));
    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks.insert(1, json!({ "frame": 0, "op": "actor.spawn", "actor": "drop_in" }));
    tree.set(CHAPTER, &chapter);
    let problems = tree.problems();
    assert!(problems.is_empty(), "{:#?}", messages(&problems));
    let report = app_lib::story_pack::lint_texts(&tree.root, &tree.files).expect("lint");
    assert!(!report.warnings.iter().any(|w| w.at.ends_with("actor drop_in")), "{:#?}", report.warnings);

    // The same unit spawned by a trigger is an ambush the player cannot see coming.
    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks.remove(1);
    chapter["triggers"].as_array_mut().unwrap().push(json!({
        "key": "drop", "when": { "event": "battle.go" }, "do": [ { "op": "actor.spawn", "actor": "drop_in" } ]
    }));
    tree.set(CHAPTER, &chapter);
    let report = app_lib::story_pack::lint_texts(&tree.root, &tree.files).expect("lint");
    assert!(report.warnings.iter().any(|w| w.at.ends_with("actor drop_in") && w.message.contains("telegraph false")), "{:#?}", report.warnings);
}

#[test]
fn finishes_a_unit_but_never_a_seat() {
    let (mut tree, mut chapter) = scene_tree();
    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks.insert(1, json!({ "frame": 0, "op": "actor.finish", "actor": "cs_ally" }));
    tree.set(CHAPTER, &chapter);
    let problems = tree.problems();
    assert!(problems.is_empty(), "{:#?}", messages(&problems));

    let tracks = chapter["cutscenes"][0]["tracks"].as_array_mut().unwrap();
    tracks[1]["actor"] = json!("player");
    tree.set(CHAPTER, &chapter);
    assert_refused(&tree, "actor.finish: player is a seat (player / partner); end the battle instead");
}

#[test]
fn refuses_a_bad_media_path() {
    let mut tree = valid_tree();
    let mut media = media_bank();
    media["items"][0]["file"] = json!("../Still.PNG");
    tree.set(MEDIA, &media);
    assert_refused(&tree, "must be a path under 800etcetera/movie/story");
}
