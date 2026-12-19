import type { SchemaContext } from "../schema/storySchema";
import type { StoryDocFile } from "../store/storyEditorStore";
import { serializeData } from "../store/storyEditorStore";
import type {
  StoryAction,
  StoryChapter,
  StoryCutscene,
  StoryMediaBank,
  StoryMediaItem,
  StoryPackManifest,
  StorySeries,
  StoryStory,
  StoryTextTable,
  StoryTrigger,
  StoryVoiceBank,
  VoiceLine,
} from "../types/storyModel";
import type { StoryMemberText } from "@/services/storyEditor/storyEditorService";

// Read access to the open source tree's member files (story.json, series/, stories/, chapters/, texts/, voice/,
// media/).

export type StoryFiles = Record<string, StoryDocFile>;

export const HEADER_PATH = "story.json";
/** The pack's one media member (format section 4.7). */
export const MEDIA_PATH = "media/media.json";

export function filesIn(files: StoryFiles, folder: string): StoryDocFile[] {
  return Object.values(files).filter((file) => file.path.startsWith(`${folder}/`)).sort((a, b) => a.path.localeCompare(b.path));
}

export function chapterAt(files: StoryFiles, path: string): StoryChapter {
  const file = files[path];
  if (!file) throw new Error(`${path} is not open`);
  return file.data as StoryChapter;
}

export function manifestOf(files: StoryFiles): StoryPackManifest {
  const file = files[HEADER_PATH];
  if (!file) throw new Error(`${HEADER_PATH} is missing`);
  return file.data as StoryPackManifest;
}

export function languagesOf(files: StoryFiles): string[] {
  return manifestOf(files).languages;
}

export function textPath(language: string): string {
  return `texts/${language}.json`;
}

export function textOf(files: StoryFiles, language: string, key: string | undefined): string | undefined {
  if (!key) return undefined;
  const table = files[textPath(language)]?.data as StoryTextTable | undefined;
  return table?.strings[key];
}

export function seriesList(files: StoryFiles): StorySeries[] {
  return filesIn(files, "series").map((file) => file.data as StorySeries).sort((a, b) => a.order - b.order);
}

export function storyMap(files: StoryFiles): Map<string, StoryStory> {
  return new Map(filesIn(files, "stories").map((file) => [(file.data as StoryStory).key, file.data as StoryStory]));
}

export function chapterPathByKey(files: StoryFiles): Map<string, string> {
  return new Map(filesIn(files, "chapters").map((file) => [(file.data as StoryChapter).key, file.path]));
}

export function voiceBanks(files: StoryFiles): Array<{ path: string; bank: StoryVoiceBank }> {
  return filesIn(files, "voice").map((file) => ({ path: file.path, bank: file.data as StoryVoiceBank }));
}

export function voiceEntries(files: StoryFiles): Map<string, VoiceLine> {
  const entries = new Map<string, VoiceLine>();
  for (const { bank } of voiceBanks(files)) {
    for (const line of bank.lines) entries.set(line.key, line);
  }
  return entries;
}

/** The media member, or null when the source has none. */
export function mediaBank(files: StoryFiles): StoryMediaBank | null {
  return (files[MEDIA_PATH]?.data as StoryMediaBank | undefined) ?? null;
}

export function mediaItems(files: StoryFiles): Map<string, StoryMediaItem> {
  return new Map((mediaBank(files)?.items ?? []).map((item) => [item.key, item]));
}

/** The file of a media item in one language (a per-language item names one for every pack language). */
export function mediaFileOf(item: StoryMediaItem, language: string): string {
  if (typeof item.file === "string") return item.file;
  const file = item.file[language];
  if (!file) throw new Error(`media ${item.key} names no file for ${language}`);
  return file;
}

/** A media file under the media folder (the item's path uses `/`). */
export function mediaFilePath(folder: string, file: string): string {
  return `${folder.replace(/[\\/]+$/, "")}\\${file.replaceAll("/", "\\")}`;
}

export function speakerName(files: StoryFiles, language: string, speaker: string | undefined): string {
  if (!speaker) return "";
  for (const { bank } of voiceBanks(files)) {
    const found = bank.speakers.find((entry) => entry.key === speaker);
    if (found) return textOf(files, language, found.name) ?? speaker;
  }
  return speaker;
}

/** Every member as the text it would be saved as (what the Rust validator checks). */
export function memberTexts(files: StoryFiles): StoryMemberText[] {
  return Object.values(files).map((file) => ({ path: file.path, text: serializeData(file.data) }));
}

export function triggerActions(chapter: StoryChapter): Array<{ trigger: StoryTrigger; action: StoryAction; index: number }> {
  return (chapter.triggers ?? []).flatMap((trigger) => trigger.do.map((action, index) => ({ trigger, action, index })));
}

export function cutsceneTracks(chapter: StoryChapter): Array<{ cutscene: StoryCutscene; action: StoryAction; index: number }> {
  return (chapter.cutscenes ?? []).flatMap((cutscene) => cutscene.tracks.map((action, index) => ({ cutscene, action, index })));
}

/** The keys a chapter's reference fields pick from. */
export function chapterContext(files: StoryFiles, chapter: StoryChapter): SchemaContext {
  const flags = new Set<string>();
  const timers = new Set<string>();
  const pools = new Set<string>();
  for (const { action } of [...triggerActions(chapter), ...cutsceneTracks(chapter)]) {
    if (action.flag) flags.add(action.flag);
    if (action.timer) timers.add(action.timer);
    if (action.pool) pools.add(action.pool);
  }
  const entries = [...voiceEntries(files).values()];
  return {
    actors: (chapter.actors ?? []).map((actor) => actor.key),
    areas: (chapter.areas ?? []).map((area) => area.key),
    paths: (chapter.paths ?? []).map((path) => path.key),
    objectives: (chapter.objectives ?? []).map((objective) => objective.key),
    phases: (chapter.phases ?? []).map((phase) => phase.key),
    lines: entries.filter((entry) => (entry.kind ?? "line") === "line").map((entry) => entry.key),
    sfx: entries.filter((entry) => entry.kind === "sfx").map((entry) => entry.key),
    speakers: voiceBanks(files).flatMap(({ bank }) => bank.speakers.map((speaker) => speaker.key)),
    flags: [...flags].sort(),
    timers: [...timers].sort(),
    pools: [...pools].sort(),
    cutscenes: (chapter.cutscenes ?? []).map((cutscene) => cutscene.key),
    media: [...mediaItems(files).keys()],
  };
}

/** Problems that belong to one chapter: the validator names it as `chapter <key> ...` or by its file. */
export function problemsOf<T extends { at: string; message: string }>(problems: T[], chapter: StoryChapter): T[] {
  const prefix = `chapter ${chapter.key}`;
  return problems.filter((problem) => problem.at.startsWith(prefix) || problem.message.includes(`chapters/${chapter.key}.json`) || problem.message.includes(`chapters\\${chapter.key}.json`));
}
