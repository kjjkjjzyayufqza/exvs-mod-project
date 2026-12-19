//! Tauri commands of the Story Editor page (`src/page/StoryEditor`): open a story source tree as member texts,
//! validate and lint unsaved buffers with the story pack rules, save changed files with a per-file conflict check,
//! pack, add a chapter, read the preview's assets (voice WAVs, UI-kit pictures) and probe the cutscenes' pictures and
//! movies (the facts the media member records). It also watches the tree, so
//! files another tool or an agent writes reach the open page. The rules live in `story_pack`; this module only moves
//! texts between the page and the disk.

use crate::story_pack::model::{MediaKind, MemberKind, Tempo};
use crate::story_pack::{
    lint_texts, new_chapter, pack_source, probe_media_file, read_source_texts, validate_texts, LintReport, MediaProbe,
    NewChapterReport, PackReport, Problem, SourceText,
};
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// The source tree's header file (`story.json`).
const HEADER_FILE: &str = "story.json";
/// Preview assets the page may read: voice WAVs and UI-kit pictures.
const ASSET_EXTENSIONS: [&str; 4] = ["wav", "png", "jpg", "jpeg"];

/// A member text as the page holds it: the text and the SHA-256 of the bytes on disk it was read from.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryEditorFile {
    pub path: String,
    pub text: String,
    pub sha: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryEditorSource {
    pub root: String,
    pub files: Vec<StoryEditorFile>,
}

/// One file to write: `expected_sha` is the SHA-256 the page read it with (`None` for a new file).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryEditorChange {
    pub path: String,
    pub expected_sha: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryEditorSaved {
    pub path: String,
    pub sha: String,
}

fn sha_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// A member path of the tree: `story.json` or `<member folder>/<name>.json` (no other folders, no `..`).
fn member_path(root: &Path, path: &str) -> Result<PathBuf, String> {
    let ok_name = |name: &str| {
        name.strip_suffix(".json").is_some_and(|stem| {
            !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
        })
    };
    let member = match path.split_once('/') {
        None => path == HEADER_FILE,
        Some((dir, name)) => {
            MemberKind::CONTENT.iter().any(|kind| *kind != MemberKind::Effect && kind.source_dir() == dir)
                && ok_name(name)
                && !name.starts_with('.')
        }
    };
    if !member {
        return Err(format!("{path}: not a member file of the story source tree"));
    }
    Ok(root.join(path))
}

fn root_path(root: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(root);
    if !path.join(HEADER_FILE).is_file() {
        return Err(format!("{root}: not a story source tree (no {HEADER_FILE})"));
    }
    Ok(path)
}

#[tauri::command]
pub async fn story_editor_open(root: String) -> Result<StoryEditorSource, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = root_path(&root)?;
        let files = read_source_texts(&path)?
            .into_iter()
            .map(|file| StoryEditorFile { sha: sha_hex(file.text.as_bytes()), path: file.path, text: file.text })
            .collect();
        Ok(StoryEditorSource { root, files })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn story_editor_validate(root: String, files: Vec<SourceText>) -> Result<Vec<Problem>, String> {
    tauri::async_runtime::spawn_blocking(move || Ok(validate_texts(&root_path(&root)?, &files)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn story_editor_lint(root: String, files: Vec<SourceText>) -> Result<LintReport, String> {
    tauri::async_runtime::spawn_blocking(move || lint_texts(&root_path(&root)?, &files))
        .await
        .map_err(|e| e.to_string())?
}

/// Writes the changed files after checking every one of them against the disk: a file changed since the page read
/// it (or a new file that exists by now) refuses the whole save, naming each conflict.
#[tauri::command]
pub async fn story_editor_save(root: String, changes: Vec<StoryEditorChange>) -> Result<Vec<StoryEditorSaved>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = root_path(&root)?;
        let mut targets = Vec::with_capacity(changes.len());
        let mut conflicts = Vec::new();
        for change in &changes {
            let target = member_path(&root, &change.path)?;
            serde_json::from_str::<serde_json::Value>(&change.text)
                .map_err(|e| format!("{}: the text to save is not JSON: {e}", change.path))?;
            let on_disk = match fs::read(&target) {
                Ok(bytes) => Some(sha_hex(&bytes)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(format!("{}: {error}", target.display())),
            };
            if on_disk != change.expected_sha {
                conflicts.push(change.path.clone());
            }
            targets.push(target);
        }
        if !conflicts.is_empty() {
            return Err(format!("conflict: changed on disk since it was opened: {}", conflicts.join(", ")));
        }
        let mut saved = Vec::with_capacity(changes.len());
        for (change, target) in changes.iter().zip(targets) {
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            fs::write(&target, change.text.as_bytes()).map_err(|e| format!("{}: {e}", target.display()))?;
            saved.push(StoryEditorSaved { path: change.path.clone(), sha: sha_hex(change.text.as_bytes()) });
        }
        Ok(saved)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Packs the saved tree (unsaved buffers are not packed: the page saves first).
#[tauri::command]
pub async fn story_editor_pack(root: String, output: String, replace: bool) -> Result<PackReport, String> {
    tauri::async_runtime::spawn_blocking(move || pack_source(&root_path(&root)?, Path::new(&output), None, replace))
        .await
        .map_err(|e| e.to_string())?
}

/// Adds a chapter of `tempo` to `story` from the saved tree (the template's texts go into every language).
#[tauri::command]
pub async fn story_editor_new_chapter(
    root: String,
    chapter: String,
    story: String,
    tempo: String,
) -> Result<NewChapterReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let tempo = Tempo::ALL
            .into_iter()
            .find(|candidate| candidate.name() == tempo)
            .ok_or_else(|| format!("unknown tempo {tempo:?}"))?;
        new_chapter(&root_path(&root)?, &chapter, &story, tempo)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The bytes of a preview asset (a voice WAV, a UI-kit picture), returned raw.
#[tauri::command]
pub async fn story_editor_read_asset(path: String) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let file = PathBuf::from(&path);
        let extension = file.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
        if !ASSET_EXTENSIONS.contains(&extension.as_str()) {
            return Err(format!("{path}: only {} files are preview assets", ASSET_EXTENSIONS.join(" / ")));
        }
        let bytes = fs::read(&file).map_err(|e| format!("{path}: {e}"))?;
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A cutscene picture's or movie's own facts (size, battle frames, sound), as `story media` records them; the error
/// says why the game's loader would refuse the file.
#[tauri::command]
pub async fn story_editor_probe_media(path: String, kind: MediaKind) -> Result<MediaProbe, String> {
    tauri::async_runtime::spawn_blocking(move || probe_media_file(Path::new(&path), kind))
        .await
        .map_err(|e| e.to_string())?
}

/// Whether a folder still holds a story source tree (the page forgets a remembered folder that does not).
#[tauri::command]
pub fn story_editor_source_exists(root: String) -> bool {
    Path::new(&root).join(HEADER_FILE).is_file()
}

/// A member file as it is on disk now: no text and no SHA-256 when it is gone.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryEditorDiskFile {
    pub path: String,
    pub text: Option<String>,
    pub sha: Option<String>,
}

/// Reads member files again (the ones the watch announced), so the page can take what another tool or an agent wrote.
#[tauri::command]
pub async fn story_editor_read_members(root: String, paths: Vec<String>) -> Result<Vec<StoryEditorDiskFile>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root_dir = root_path(&root)?;
        paths
            .into_iter()
            .map(|path| {
                let file = member_path(&root_dir, &path)?;
                if !file.is_file() {
                    return Ok(StoryEditorDiskFile { path, text: None, sha: None });
                }
                let bytes = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                let text = String::from_utf8(bytes).map_err(|e| format!("{path}: not UTF-8 ({e})"))?;
                Ok(StoryEditorDiskFile { sha: Some(sha_hex(text.as_bytes())), text: Some(text), path })
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The event the watch emits: member paths of `root` that changed on disk (written, added, removed, renamed).
const CHANGED_EVENT: &str = "story-editor://changed";
/// The event the watch emits when the file system reports an error.
const WATCH_ERROR_EVENT: &str = "story-editor://watch-error";
/// Changes are announced this long after the last one (a tool writing several files is announced once).
const WATCH_DEBOUNCE: Duration = Duration::from_millis(300);
const WATCH_POLL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoryEditorChanged {
    root: String,
    paths: Vec<String>,
}

/// The page's one watch on its source tree and the folder it watches; dropping the watcher ends its thread (the
/// channel closes).
#[derive(Default)]
pub struct StoryWatchState(Mutex<Option<(String, RecommendedWatcher)>>);

/// The member path (`story.json`, `<folder>/<name>.json`) of a path inside the tree, if it is one.
fn member_of(root_dir: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root_dir).ok()?;
    let parts: Vec<&str> = relative.components().map(|part| part.as_os_str().to_str()).collect::<Option<_>>()?;
    let member = parts.join("/");
    member_path(root_dir, &member).ok().map(|_| member)
}

fn watch_loop(app: AppHandle, events: Receiver<notify::Result<Event>>, root: String, root_dir: PathBuf) {
    let mut pending = BTreeSet::new();
    let mut last_change: Option<Instant> = None;
    loop {
        match events.recv_timeout(WATCH_POLL) {
            Ok(Ok(event)) => {
                for path in &event.paths {
                    if let Some(member) = member_of(&root_dir, path) {
                        pending.insert(member);
                        last_change = Some(Instant::now());
                    }
                }
            }
            Ok(Err(error)) => {
                if app.emit(WATCH_ERROR_EVENT, error.to_string()).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if last_change.is_some_and(|at| at.elapsed() >= WATCH_DEBOUNCE) {
            let paths = std::mem::take(&mut pending).into_iter().collect();
            last_change = None;
            if app.emit(CHANGED_EVENT, StoryEditorChanged { root: root.clone(), paths }).is_err() {
                return;
            }
        }
    }
}

/// Watches the source tree (replacing the previous watch): member files changed on disk are announced with
/// `story-editor://changed`.
#[tauri::command]
pub fn story_editor_watch(app: AppHandle, state: State<'_, StoryWatchState>, root: String) -> Result<(), String> {
    let root_dir = root_path(&root)?;
    let (sender, events) = mpsc::channel();
    let mut watcher = RecommendedWatcher::new(
        move |event| {
            // The receiver is gone only after the watch ended; nothing is left to tell.
            let _ = sender.send(event);
        },
        Config::default(),
    )
    .map_err(|e| e.to_string())?;
    watcher.watch(&root_dir, RecursiveMode::Recursive).map_err(|e| format!("{root}: {e}"))?;
    thread::spawn({
        let root = root.clone();
        move || watch_loop(app, events, root, root_dir)
    });
    *state.0.lock().map_err(|e| e.to_string())? = Some((root, watcher));
    Ok(())
}

/// Ends the watch on `root` (a watch on another folder, started since, is kept: the page may switch folders faster
/// than the calls arrive).
#[tauri::command]
pub fn story_editor_unwatch(state: State<'_, StoryWatchState>, root: String) -> Result<(), String> {
    let mut current = state.0.lock().map_err(|e| e.to_string())?;
    if current.as_ref().is_some_and(|(watched, _)| *watched == root) {
        current.take();
    }
    Ok(())
}
