import { invoke } from "@tauri-apps/api/core";

// Tauri commands of the Story Editor page (src-tauri/src/story_editor_commands.rs). The story pack rules live in
// src-tauri/src/story_pack; these calls move member texts between the page and the disk.

/** A member file as read from disk: `story.json` or `<folder>/<key>.json`, its text and the SHA-256 of its bytes. */
export interface StorySourceFile {
  path: string;
  text: string;
  sha: string;
}

export interface StorySource {
  root: string;
  files: StorySourceFile[];
}

export interface StoryMemberText {
  path: string;
  text: string;
}

export interface StoryProblem {
  at: string;
  message: string;
}

export interface StoryLintReport {
  packKey: string;
  chapters: number;
  warnings: StoryProblem[];
}

export interface StorySaveChange {
  path: string;
  /** null for a file that is new on disk. */
  expectedSha: string | null;
  text: string;
}

export interface StorySavedFile {
  path: string;
  sha: string;
}

export interface StoryPackReport {
  packKey: string;
  packId: string;
  members: number;
  chapters: number;
  voiceLines: number;
  folder: string;
  structure: string;
  fhm2d: string;
  fhm2dSize: number;
}

export interface StoryNewChapterReport {
  chapter: string;
  story: string;
  tempo: string;
  file: string;
  textsAdded: number;
}

export function openStorySource(root: string): Promise<StorySource> {
  return invoke<StorySource>("story_editor_open", { root });
}

export function validateStorySource(root: string, files: StoryMemberText[]): Promise<StoryProblem[]> {
  return invoke<StoryProblem[]>("story_editor_validate", { root, files });
}

export function lintStorySource(root: string, files: StoryMemberText[]): Promise<StoryLintReport> {
  return invoke<StoryLintReport>("story_editor_lint", { root, files });
}

export function saveStoryFiles(root: string, changes: StorySaveChange[]): Promise<StorySavedFile[]> {
  return invoke<StorySavedFile[]>("story_editor_save", { root, changes });
}

export function packStorySource(root: string, output: string, replace: boolean): Promise<StoryPackReport> {
  return invoke<StoryPackReport>("story_editor_pack", { root, output, replace });
}

export function newStoryChapter(root: string, chapter: string, story: string, tempo: string): Promise<StoryNewChapterReport> {
  return invoke<StoryNewChapterReport>("story_editor_new_chapter", { root, chapter, story, tempo });
}

/** The raw bytes of a preview asset (a voice WAV, a UI-kit picture). */
export function readStoryAsset(path: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("story_editor_read_asset", { path });
}

/** A cutscene picture's or movie's own facts: pixels, battle frames (60 a second, rounded up; 0 for a picture) and
 * whether a movie has an AAC sound track. */
export interface StoryMediaProbe {
  width: number;
  height: number;
  frames: number;
  audio: boolean;
}

/** Probes a picture or movie as the game's loader takes it; rejects with the reason it would be refused. */
export function probeStoryMedia(path: string, kind: "image" | "movie"): Promise<StoryMediaProbe> {
  return invoke<StoryMediaProbe>("story_editor_probe_media", { path, kind });
}

/** A member file as it is on disk now (`text` and `sha` null: the file is gone). */
export interface StoryDiskFile {
  path: string;
  text: string | null;
  sha: string | null;
}

/** `story-editor://changed`: member paths of `root` changed on disk since the last announcement. */
export interface StorySourceChanged {
  root: string;
  paths: string[];
}

export const STORY_SOURCE_CHANGED_EVENT = "story-editor://changed";
/** `story-editor://watch-error`: the file system reported an error (the message). */
export const STORY_WATCH_ERROR_EVENT = "story-editor://watch-error";

export function storySourceExists(root: string): Promise<boolean> {
  return invoke<boolean>("story_editor_source_exists", { root });
}

export function readStoryMembers(root: string, paths: string[]): Promise<StoryDiskFile[]> {
  return invoke<StoryDiskFile[]>("story_editor_read_members", { root, paths });
}

export function watchStorySource(root: string): Promise<void> {
  return invoke<void>("story_editor_watch", { root });
}

export function unwatchStorySource(root: string): Promise<void> {
  return invoke<void>("story_editor_unwatch", { root });
}
