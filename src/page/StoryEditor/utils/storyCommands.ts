import {
  lintStorySource, openStorySource, packStorySource, saveStoryFiles,
  type StoryLintReport, type StoryPackReport, type StorySaveChange,
} from "@/services/storyEditor/storyEditorService";
import { changedPaths, serializeData, useStoryEditorStore } from "../store/storyEditorStore";
import { useStorySettingsStore } from "../store/storySettingsStore";
import { memberTexts, type StoryFiles } from "./storyDocument";

// The page's file commands. Each throws on failure (the caller reports it); a save that finds a file changed on
// disk since it was opened throws SaveConflictError naming the files, and nothing is written.

const CONFLICT_PREFIX = "conflict: changed on disk since it was opened: ";

export class SaveConflictError extends Error {
  readonly paths: string[];

  constructor(paths: string[]) {
    super(`${CONFLICT_PREFIX}${paths.join(", ")}`);
    this.name = "SaveConflictError";
    this.paths = paths;
  }
}

export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function openRoot(): string {
  const root = useStoryEditorStore.getState().root;
  if (!root) throw new Error("no story source is open");
  return root;
}

export async function openSource(root: string): Promise<number> {
  const source = await openStorySource(root);
  useStoryEditorStore.getState().load(source);
  await useStorySettingsStore.getState().update({ sourceRoot: source.root });
  useStoryEditorStore.getState().log("success", source.root, [`${source.files.length} member files`]);
  return source.files.length;
}

export async function reloadSource(): Promise<number> {
  return openSource(openRoot());
}

async function writeChanges(changes: StorySaveChange[]): Promise<number> {
  const root = openRoot();
  try {
    const saved = await saveStoryFiles(root, changes);
    useStoryEditorStore.getState().markSaved(saved);
    useStoryEditorStore.getState().log("success", `saved ${saved.length}`, saved.map((file) => file.path));
    return saved.length;
  } catch (error: unknown) {
    const text = errorText(error);
    if (text.startsWith(CONFLICT_PREFIX)) throw new SaveConflictError(text.slice(CONFLICT_PREFIX.length).split(", "));
    throw error;
  }
}

/** Writes every changed member; returns how many were written (0: nothing changed). */
export async function saveAll(): Promise<number> {
  const files = useStoryEditorStore.getState().files as StoryFiles;
  const changes = changedPaths(files).map((path) => ({ path, expectedSha: files[path].sha, text: serializeData(files[path].data) }));
  if (changes.length === 0) return 0;
  return writeChanges(changes);
}

/** Writes every changed member over what is on disk now (the answer to a save conflict). */
export async function overwriteAll(): Promise<number> {
  const disk = await openStorySource(openRoot());
  const onDisk = new Map(disk.files.map((file) => [file.path, file.sha]));
  const files = useStoryEditorStore.getState().files as StoryFiles;
  const changes = changedPaths(files).map((path) => ({ path, expectedSha: onDisk.get(path) ?? null, text: serializeData(files[path].data) }));
  if (changes.length === 0) return 0;
  return writeChanges(changes);
}

export async function lintSource(): Promise<StoryLintReport> {
  const files = useStoryEditorStore.getState().files as StoryFiles;
  const report = await lintStorySource(openRoot(), memberTexts(files));
  useStoryEditorStore.getState().log(
    report.warnings.length === 0 ? "success" : "info",
    `lint ${report.packKey}: ${report.chapters} chapters, ${report.warnings.length} warnings`,
    report.warnings.map((warning) => `${warning.at}: ${warning.message}`),
  );
  return report;
}

/** Saves what changed, then packs the tree on disk to the pack output (the pack command validates first). */
export async function packSource(): Promise<StoryPackReport> {
  const output = useStorySettingsStore.getState().settings.packOutput;
  if (!output) throw new Error("no pack output is set (Settings)");
  await saveAll();
  const report = await packStorySource(openRoot(), output, true);
  useStoryEditorStore.getState().log("success", `packed ${report.packKey} (${report.packId})`, [
    `${report.members} members, ${report.chapters} chapters, ${report.voiceLines} voice lines`,
    report.fhm2d,
    `${report.fhm2dSize} bytes`,
  ]);
  return report;
}
