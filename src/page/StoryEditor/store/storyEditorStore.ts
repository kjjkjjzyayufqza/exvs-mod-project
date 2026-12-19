import { create } from "zustand";
import { produce, type Draft } from "immer";
import type { StoryDiskFile, StoryProblem, StorySavedFile, StorySource } from "@/services/storyEditor/storyEditorService";

// The Story Editor's document and workspace state. Member files are held parsed; every change goes through
// `edit` (immer, so untouched files keep their identity), one undo step per change, keystrokes on one field
// coalesced (the retired HTML editor's rule: same field within UNDO_COALESCE_MS). A file is dirty when its
// serialized data differs from the text on disk.

const UNDO_LIMIT = 200;
const UNDO_COALESCE_MS = 900;

export interface StoryDocFile {
  path: string;
  /** SHA-256 of the bytes on disk; null for a file that is not on disk yet. */
  sha: string | null;
  /** The text on disk ("" for a new file). */
  baseline: string;
  data: unknown;
}

/** The data each path had before a step (undefined: the file did not exist). */
type HistoryStep = Record<string, unknown>;

export type StoryTool = "select" | "move" | "rotate" | "scale";
export type StoryViewMode = "edit" | "preview";
export type StoryCameraView = "scene" | "director";
export type StoryRenderStyle = "standard" | "exvs2";
export type StoryBottomTab = "sequencer" | "problems" | "console" | "texts" | "voice" | "media";
export type StoryLeftTab = "hierarchy" | "story";

/** What taking files changed on disk did: `taken` replaced the page's copy (one undo step brings the page's copy
 * back), `kept` were not taken because the page holds unsaved edits of them (the next save reports the conflict),
 * `invalid` are not JSON (yet). */
export interface StoryDiskReport {
  taken: string[];
  kept: string[];
  invalid: Array<{ path: string; error: string }>;
}

export interface StoryConsoleEntry {
  id: number;
  time: number;
  kind: "info" | "success" | "error";
  title: string;
  lines: string[];
}

interface StoryEditorState {
  root: string | null;
  files: Record<string, StoryDocFile>;
  undoSteps: HistoryStep[];
  redoSteps: HistoryStep[];
  lastEdit: { key: string; at: number };
  /** Bumped on every document change (validation and the viewport follow it). */
  revision: number;
  chapterPath: string | null;
  selection: string | null;
  tool: StoryTool;
  snapOn: boolean;
  snapMove: number;
  snapRotate: number;
  mode: StoryViewMode;
  cameraView: StoryCameraView;
  renderStyle: StoryRenderStyle;
  bottomTab: StoryBottomTab;
  leftTab: StoryLeftTab;
  problems: StoryProblem[];
  validating: boolean;
  consoleEntries: StoryConsoleEntry[];
  frame: number;
  playing: boolean;
  speed: number;
  captionLanguage: string | null;
  /** The cutscene the sequencer shows on its own clock (null: the whole chapter). */
  sequencerCutscene: string | null;

  load: (source: StorySource) => void;
  edit: <T>(path: string, fieldKey: string | null, recipe: (draft: Draft<T>) => void) => void;
  editFiles: (paths: string[], recipe: (drafts: Record<string, Draft<unknown>>) => void) => void;
  addFile: (path: string, data: unknown) => void;
  undo: () => void;
  redo: () => void;
  markSaved: (saved: StorySavedFile[]) => void;
  applyDisk: (disk: StoryDiskFile[]) => StoryDiskReport;
  unload: () => void;
  openChapter: (path: string | null) => void;
  select: (selection: string | null) => void;
  setTool: (tool: StoryTool) => void;
  setSnap: (patch: Partial<Pick<StoryEditorState, "snapOn" | "snapMove" | "snapRotate">>) => void;
  setMode: (mode: StoryViewMode) => void;
  setCameraView: (view: StoryCameraView) => void;
  setRenderStyle: (style: StoryRenderStyle) => void;
  setBottomTab: (tab: StoryBottomTab) => void;
  setLeftTab: (tab: StoryLeftTab) => void;
  setProblems: (problems: StoryProblem[], validating: boolean) => void;
  setValidating: (validating: boolean) => void;
  log: (kind: StoryConsoleEntry["kind"], title: string, lines?: string[]) => void;
  seek: (frame: number) => void;
  setPlaying: (playing: boolean) => void;
  setSpeed: (speed: number) => void;
  setCaptionLanguage: (language: string) => void;
  setSequencerCutscene: (cutscene: string | null) => void;
}

// Serialized text per data object: immer keeps untouched files' identity, so only changed files are serialized again.
const serialized = new WeakMap<object, string>();

/** The text a member file is saved as: 2-space JSON and a final newline (the source tree's format). */
export function serializeData(data: unknown): string {
  if (data !== null && typeof data === "object") {
    const cached = serialized.get(data);
    if (cached !== undefined) return cached;
    const text = `${JSON.stringify(data, null, 2)}\n`;
    serialized.set(data, text);
    return text;
  }
  return `${JSON.stringify(data, null, 2)}\n`;
}

export function isDirty(file: StoryDocFile): boolean {
  return serializeData(file.data) !== file.baseline;
}

export function changedPaths(files: Record<string, StoryDocFile>): string[] {
  return Object.values(files).filter(isDirty).map((file) => file.path).sort();
}

function pushStep(steps: HistoryStep[], step: HistoryStep): HistoryStep[] {
  return [...steps.slice(-(UNDO_LIMIT - 1)), step];
}

/** Applies a step's data to the files; returns the files and the inverse step. */
function applyStep(files: Record<string, StoryDocFile>, step: HistoryStep): [Record<string, StoryDocFile>, HistoryStep] {
  const next = { ...files };
  const inverse: HistoryStep = {};
  for (const [path, data] of Object.entries(step)) {
    inverse[path] = files[path]?.data;
    if (data === undefined) {
      delete next[path];
    } else {
      const file = files[path] ?? { path, sha: null, baseline: "", data };
      next[path] = { ...file, data };
    }
  }
  return [next, inverse];
}

export const useStoryEditorStore = create<StoryEditorState>((set, get) => ({
  root: null,
  files: {},
  undoSteps: [],
  redoSteps: [],
  lastEdit: { key: "", at: 0 },
  revision: 0,
  chapterPath: null,
  selection: null,
  tool: "move",
  snapOn: true,
  snapMove: 10,
  snapRotate: 15,
  mode: "edit",
  cameraView: "scene",
  renderStyle: "standard",
  bottomTab: "sequencer",
  leftTab: "hierarchy",
  problems: [],
  validating: false,
  consoleEntries: [],
  frame: 0,
  playing: false,
  speed: 1,
  captionLanguage: null,
  sequencerCutscene: null,

  load: (source) => {
    const files: Record<string, StoryDocFile> = {};
    for (const file of source.files) {
      files[file.path] = { path: file.path, sha: file.sha, baseline: file.text, data: JSON.parse(file.text) };
    }
    const chapters = Object.keys(files).filter((path) => path.startsWith("chapters/")).sort();
    const keep = get().chapterPath;
    set({
      root: source.root, files, undoSteps: [], redoSteps: [], lastEdit: { key: "", at: 0 },
      revision: get().revision + 1, chapterPath: keep && files[keep] ? keep : chapters[0] ?? null,
      selection: null, problems: [], frame: 0, playing: false, mode: "edit", cameraView: "scene", sequencerCutscene: null,
    });
  },

  edit: <T,>(path: string, fieldKey: string | null, recipe: (draft: Draft<T>) => void) => {
    const { files, lastEdit, undoSteps } = get();
    const file = files[path];
    if (!file) throw new Error(`${path} is not open`);
    const data = produce(file.data as T, recipe);
    if (data === file.data) return;
    const now = Date.now();
    const key = fieldKey ? `${path}|${fieldKey}` : "";
    const coalesce = key !== "" && lastEdit.key === key && now - lastEdit.at < UNDO_COALESCE_MS;
    set({
      files: { ...files, [path]: { ...file, data } },
      undoSteps: coalesce ? undoSteps : pushStep(undoSteps, { [path]: file.data }),
      redoSteps: [],
      lastEdit: { key, at: now },
      revision: get().revision + 1,
    });
  },

  editFiles: (paths, recipe) => {
    const { files, undoSteps } = get();
    const before: Record<string, unknown> = {};
    for (const path of paths) {
      const file = files[path];
      if (!file) throw new Error(`${path} is not open`);
      before[path] = file.data;
    }
    const after = produce(before, recipe) as Record<string, unknown>;
    if (after === before) return;
    const next = { ...files };
    const step: HistoryStep = {};
    for (const path of paths) {
      if (after[path] === before[path]) continue;
      step[path] = before[path];
      next[path] = { ...files[path], data: after[path] };
    }
    set({ files: next, undoSteps: pushStep(undoSteps, step), redoSteps: [], lastEdit: { key: "", at: 0 }, revision: get().revision + 1 });
  },

  addFile: (path, data) => {
    const { files, undoSteps } = get();
    if (files[path]) throw new Error(`${path} already exists`);
    set({
      files: { ...files, [path]: { path, sha: null, baseline: "", data } },
      undoSteps: pushStep(undoSteps, { [path]: undefined }),
      redoSteps: [],
      lastEdit: { key: "", at: 0 },
      revision: get().revision + 1,
    });
  },

  undo: () => {
    const { undoSteps, redoSteps, files } = get();
    const step = undoSteps.at(-1);
    if (!step) return;
    const [next, inverse] = applyStep(files, step);
    set({ files: next, undoSteps: undoSteps.slice(0, -1), redoSteps: [...redoSteps, inverse], lastEdit: { key: "", at: 0 }, revision: get().revision + 1 });
  },

  redo: () => {
    const { undoSteps, redoSteps, files } = get();
    const step = redoSteps.at(-1);
    if (!step) return;
    const [next, inverse] = applyStep(files, step);
    set({ files: next, redoSteps: redoSteps.slice(0, -1), undoSteps: pushStep(undoSteps, inverse), lastEdit: { key: "", at: 0 }, revision: get().revision + 1 });
  },

  markSaved: (saved) => {
    const files = { ...get().files };
    for (const entry of saved) {
      const file = files[entry.path];
      if (!file) throw new Error(`saved ${entry.path} is not open`);
      files[entry.path] = { ...file, sha: entry.sha, baseline: serializeData(file.data) };
    }
    set({ files });
  },

  applyDisk: (disk) => {
    const { files, undoSteps, chapterPath, selection } = get();
    const next = { ...files };
    const before: HistoryStep = {};
    const report: StoryDiskReport = { taken: [], kept: [], invalid: [] };
    let synced = false;
    for (const entry of disk) {
      const local = files[entry.path];
      if (local && local.sha !== null && local.sha === entry.sha) continue;
      // The disk holds what the page holds (its own save, or the same text written again): only the sha moves.
      if (local && entry.text !== null && entry.sha !== null && entry.text === serializeData(local.data)) {
        next[entry.path] = { ...local, sha: entry.sha, baseline: entry.text };
        synced = true;
        continue;
      }
      if (local && isDirty(local)) {
        report.kept.push(entry.path);
        continue;
      }
      if (entry.text === null || entry.sha === null) {
        if (!local) continue;
        before[entry.path] = local.data;
        delete next[entry.path];
        report.taken.push(entry.path);
        continue;
      }
      let data: unknown;
      try {
        data = JSON.parse(entry.text);
      } catch (error: unknown) {
        report.invalid.push({ path: entry.path, error: error instanceof Error ? error.message : String(error) });
        continue;
      }
      before[entry.path] = local?.data;
      next[entry.path] = { path: entry.path, sha: entry.sha, baseline: entry.text, data };
      report.taken.push(entry.path);
    }
    if (report.taken.length > 0) {
      const chapters = Object.keys(next).filter((path) => path.startsWith("chapters/")).sort();
      const keepChapter = chapterPath !== null && next[chapterPath] !== undefined;
      set({
        files: next, undoSteps: pushStep(undoSteps, before), redoSteps: [], lastEdit: { key: "", at: 0 },
        revision: get().revision + 1,
        chapterPath: keepChapter ? chapterPath : chapters[0] ?? null,
        selection: keepChapter ? selection : null,
      });
    } else if (synced) {
      set({ files: next });
    }
    return report;
  },

  unload: () => set({
    root: null, files: {}, undoSteps: [], redoSteps: [], lastEdit: { key: "", at: 0 }, revision: get().revision + 1,
    chapterPath: null, selection: null, problems: [], frame: 0, playing: false, mode: "edit", cameraView: "scene",
  }),

  openChapter: (path) => set({ chapterPath: path, selection: null, frame: 0, playing: false, mode: "edit", cameraView: "scene", sequencerCutscene: null }),
  select: (selection) => set({ selection }),
  setTool: (tool) => set({ tool }),
  setSnap: (patch) => set(patch),
  // The director's camera looks through the simulated cut, which only Preview plays: picking it starts Preview, and
  // Edit gives the scene camera back (the toolbar never shows a camera the viewport is not using).
  setMode: (mode) => set(mode === "edit" ? { mode, playing: false, cameraView: "scene" } : { mode }),
  setCameraView: (cameraView) => set(cameraView === "director" ? { cameraView, mode: "preview" } : { cameraView }),
  setRenderStyle: (renderStyle) => set({ renderStyle }),
  setBottomTab: (bottomTab) => set({ bottomTab }),
  setLeftTab: (leftTab) => set({ leftTab }),
  setProblems: (problems, validating) => set({ problems, validating }),
  setValidating: (validating) => set({ validating }),
  log: (kind, title, lines = []) => {
    const entry: StoryConsoleEntry = { id: Date.now() + Math.random(), time: Date.now(), kind, title, lines };
    set({ consoleEntries: [...get().consoleEntries.slice(-199), entry] });
  },
  seek: (frame) => set({ frame: Math.max(0, Math.round(frame)) }),
  setPlaying: (playing) => set({ playing }),
  setSpeed: (speed) => set({ speed }),
  setCaptionLanguage: (captionLanguage) => set({ captionLanguage }),
  setSequencerCutscene: (sequencerCutscene) => set({ sequencerCutscene }),
}));
