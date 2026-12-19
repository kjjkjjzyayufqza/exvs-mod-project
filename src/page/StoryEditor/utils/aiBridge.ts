import type { CopyInfoToAiPayload } from "@/components/CopyInfoToAiButton";
import { changedPaths, useStoryEditorStore, type StoryCameraView, type StoryViewMode } from "../store/storyEditorStore";
import type { CameraView } from "../sim/directorCamera";
import { battleClock, cutsceneAt, hudHiddenAt, mediaAt, type SimTimeline, type StageSurface } from "../sim/simTimeline";
import type { StoryAction, StoryChapter } from "../types/storyModel";
import { actionLabel } from "./actionLabel";
import { chapterPathByKey, cutsceneTracks, mediaBank, problemsOf, triggerActions, type StoryFiles } from "./storyDocument";
import { getIn, selectionAnchor, selectionExists, selectionLocation, selectionScenePoint } from "./storyEditing";
import { itemOf, parseSelection, actionId, trackId } from "./storySelection";
import { reloadSource, saveAll } from "./storyCommands";
import { storyViewport, storyViewportMounted } from "./viewportBridge";

// The page as an agent sees it. `buildStoryAiPayload` is what "Copy info to AI" puts on the clipboard; the same
// context and a few commands are on `window.__storyEditor` while the page is open, which an agent reaches through the
// app's MCP bridge (debug builds: `webview_execute_js`). Edits go through the files on disk (the page takes them by
// itself); the bridge only reads the page and moves its view.

export const STORY_AI_KIND = "story-editor-context";
const FPS = 60;

/** The newest simulated timeline (the page sets it; the bridge has no React access). */
let latestTimeline: SimTimeline | null = null;

export function setAiTimeline(timeline: SimTimeline | null): void {
  latestTimeline = timeline;
}

/** The loaded stage the units land on (null until it is in). */
let latestSurface: StageSurface | null = null;

export function setAiSurface(surface: StageSurface | null): void {
  latestSurface = surface;
}

function pointerOf(location: Array<string | number>): string {
  return location.map((part) => `/${String(part).replaceAll("~", "~0").replaceAll("/", "~1")}`).join("");
}

function openChapter(): { path: string; chapter: StoryChapter } | null {
  const { chapterPath, files } = useStoryEditorStore.getState();
  if (!chapterPath || !files[chapterPath]) return null;
  return { path: chapterPath, chapter: files[chapterPath].data as StoryChapter };
}

function playHeadOf(chapter: StoryChapter, timeline: SimTimeline, frame: number) {
  const ids = new Map<StoryAction, string>();
  for (const { trigger, action, index } of triggerActions(chapter)) ids.set(action, actionId(trigger.key, index));
  for (const { cutscene, action, index } of cutsceneTracks(chapter)) ids.set(action, trackId(cutscene.key, index));
  const scene = cutsceneAt(timeline, frame);
  const shown = mediaAt(timeline, frame);
  const at = <T extends { start: number; end: number }>(list: T[]) => list.filter((entry) => entry.start <= frame && frame < entry.end);
  const shot = at(timeline.cameras).at(-1);
  return {
    frame,
    seconds: Number((frame / FPS).toFixed(2)),
    readyFrame: timeline.readyFrame,
    goFrame: timeline.goFrame,
    battleStartFrame: timeline.battleStartFrame,
    endFrame: timeline.endFrame,
    result: timeline.result,
    battleClock: battleClock(timeline, frame),
    hudHidden: hudHiddenAt(timeline, frame),
    cutscene: scene ? { key: scene.key, start: scene.start, zero: scene.zero, exit: scene.exit, done: scene.done, sceneFrame: scene.zero === null ? null : frame - scene.zero } : null,
    media: shown ? { key: shown.key, kind: shown.kind, start: shown.start, end: shown.end } : null,
    shot: shot ? { id: ids.get(shot.action) ?? null, label: actionLabel(shot.action), start: shot.start, end: shot.end } : null,
    holding: at(timeline.holds).length > 0,
    captions: at(timeline.captions).map((caption) => ({ line: caption.line ?? null, speaker: caption.speaker ?? caption.speakerText ?? null, text: caption.text ?? null })),
    messages: at(timeline.messages).map((message) => ({ text: message.text, bar: message.bar })),
    log: timeline.log.filter((entry) => entry.frame <= frame).slice(-12),
  };
}

/** The editor's state for an agent: where the files are, what is open and selected, the view and the play head. */
/** The cutscene the user works on: the one the sequencer shows, else the selected cutscene (or track's). */
function openCutscene(chapter: StoryChapter, selection: string | null) {
  const state = useStoryEditorStore.getState();
  const sel = selection ? parseSelection(itemOf(selection)) : null;
  const key = state.sequencerCutscene ?? (sel && (sel.kind === "cutscene" || sel.kind === "track") ? sel.key : null);
  const index = (chapter.cutscenes ?? []).findIndex((cutscene) => cutscene.key === key);
  if (key === null || index < 0) return null;
  const run = latestTimeline?.cutscenes.find((entry) => entry.key === key) ?? null;
  return {
    key,
    pointer: pointerOf(["cutscenes", index]),
    value: (chapter.cutscenes ?? [])[index],
    // Where the preview played it (null: no trigger played it in this preview; fire scenario events).
    played: run ? { start: run.start, zero: run.zero, exit: run.exit, done: run.done, movies: run.movies } : null,
  };
}

export function storyAiContext() {
  const state = useStoryEditorStore.getState();
  const files = state.files as StoryFiles;
  const open = openChapter();
  const selection = open && state.selection && selectionExists(open.chapter, itemOf(state.selection)) ? state.selection : null;
  const item = selection ? itemOf(selection) : null;
  return {
    sourceRoot: state.root,
    files: {
      chapter: open?.path ?? null,
      chapters: [...chapterPathByKey(files).values()].sort(),
      other: Object.keys(files).filter((path) => !path.startsWith("chapters/")).sort(),
      unsaved: changedPaths(state.files),
    },
    chapter: open
      ? {
          key: open.chapter.key,
          stage: open.chapter.stage,
          counts: {
            actors: open.chapter.actors.length,
            areas: (open.chapter.areas ?? []).length,
            paths: (open.chapter.paths ?? []).length,
            objectives: open.chapter.objectives.length,
            triggers: open.chapter.triggers.length,
            cutscenes: (open.chapter.cutscenes ?? []).length,
          },
        }
      : null,
    cutscene: open ? openCutscene(open.chapter, selection) : null,
    media: mediaBank(files)?.items ?? [],
    selection: open && selection && item
      ? {
          id: selection,
          kind: parseSelection(selection).kind,
          file: open.path,
          pointer: pointerOf(selectionLocation(open.chapter, item)),
          anchor: selectionAnchor(open.chapter, selection),
          // A unit is let go at its spawn point and stands where it lands; null before the stage is in.
          landsAt: parseSelection(selection).kind === "actor" && latestSurface
            ? selectionScenePoint(open.chapter, selection, latestSurface)
            : null,
          value: getIn(open.chapter, selectionLocation(open.chapter, item)),
        }
      : null,
    view: {
      mode: state.mode,
      cameraView: state.cameraView,
      tool: state.tool,
      sceneCamera: storyViewportMounted() ? storyViewport().view() : null,
    },
    playHead: open && latestTimeline ? playHeadOf(open.chapter, latestTimeline, state.frame) : null,
    problems: open ? problemsOf(state.problems, open.chapter) : state.problems,
    howToEdit: [
      "Edit the JSON member files under sourceRoot (2-space JSON, final newline); the open page takes changed files by itself.",
      "A file listed in files.unsaved has edits in the page: do not write it until the user saves or discards them.",
      "Format and limits: docs/story-mode/story-pack-format.md in the TAURI repo; check with `fhm2d_tool story validate <sourceRoot>`.",
      "Coordinates: x / y / z as in the files, facing in degrees about y, facing 0 looks along +Z.",
      "A unit's spawn.pos is where it is let go (official rows: about 200 over the ground); it lands on the stage below before the intro's first frame (selection.landsAt).",
      "Cutscenes (format section 4.7): chapter cutscenes[] with tracks { frame, op, ... } on the cutscene's own clock; a media.movie stops that clock for its length; cast actors (deploy cast) stand only inside the cutscenes that cast them.",
    ],
  };
}

export function buildStoryAiPayload(): CopyInfoToAiPayload {
  const state = useStoryEditorStore.getState();
  return {
    kind: STORY_AI_KIND,
    scope: state.selection ? `selection:${state.selection}` : state.chapterPath ? `chapter:${state.chapterPath}` : "source",
    note: "Story Editor (TAURI). Edit the files on disk; the page reloads them. Live page: window.__storyEditor via the MCP bridge.",
    data: storyAiContext(),
  };
}

/** What `window.__storyEditor` offers an agent. Every call throws on input it cannot use. */
export interface StoryEditorAiBridge {
  version: 1;
  context: typeof storyAiContext;
  openChapter: (key: string) => void;
  select: (id: string | null) => void;
  focus: (id: string) => void;
  seek: (frame: number) => void;
  play: (on: boolean) => void;
  setMode: (mode: StoryViewMode) => void;
  setCameraView: (view: StoryCameraView) => void;
  view: () => CameraView;
  setView: (view: CameraView) => void;
  save: () => Promise<number>;
  reload: () => Promise<number>;
}

const MODES: StoryViewMode[] = ["edit", "preview"];
const CAMERA_VIEWS: StoryCameraView[] = ["scene", "director"];

function requireChapter(): { path: string; chapter: StoryChapter } {
  const open = openChapter();
  if (!open) throw new Error("no chapter is open");
  return open;
}

const bridge: StoryEditorAiBridge = {
  version: 1,
  context: storyAiContext,
  openChapter: (key) => {
    const path = chapterPathByKey(useStoryEditorStore.getState().files as StoryFiles).get(key);
    if (!path) throw new Error(`no chapter ${key}`);
    useStoryEditorStore.getState().openChapter(path);
  },
  select: (id) => {
    if (id !== null && !selectionExists(requireChapter().chapter, itemOf(id))) throw new Error(`nothing to select: ${id}`);
    useStoryEditorStore.getState().select(id);
  },
  focus: (id) => {
    if (!selectionAnchor(requireChapter().chapter, id)) throw new Error(`${id} has no place in the scene`);
    useStoryEditorStore.getState().select(id);
    storyViewport().focus(id);
  },
  seek: (frame) => {
    if (!Number.isFinite(frame) || frame < 0) throw new Error(`not a frame: ${frame}`);
    useStoryEditorStore.getState().seek(frame);
  },
  play: (on) => useStoryEditorStore.getState().setPlaying(on),
  setMode: (mode) => {
    if (!MODES.includes(mode)) throw new Error(`mode is one of ${MODES.join(", ")}`);
    useStoryEditorStore.getState().setMode(mode);
  },
  setCameraView: (view) => {
    if (!CAMERA_VIEWS.includes(view)) throw new Error(`camera view is one of ${CAMERA_VIEWS.join(", ")}`);
    useStoryEditorStore.getState().setCameraView(view);
  },
  view: () => storyViewport().view(),
  setView: (view) => storyViewport().pilot(view),
  save: () => saveAll(),
  reload: () => {
    const unsaved = changedPaths(useStoryEditorStore.getState().files);
    if (unsaved.length > 0) throw new Error(`unsaved edits in the page: ${unsaved.join(", ")} (the user saves or discards them first)`);
    return reloadSource();
  },
};

declare global {
  interface Window {
    __storyEditor?: StoryEditorAiBridge;
  }
}

/** Puts the bridge on `window` while the page is mounted; returns the removal. */
export function installStoryAiBridge(): () => void {
  window.__storyEditor = bridge;
  return () => {
    if (window.__storyEditor === bridge) delete window.__storyEditor;
  };
}
