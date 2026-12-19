import { useDeferredValue, useMemo, useSyncExternalStore } from "react";
import { useStoryEditorStore } from "../store/storyEditorStore";
import { simulate } from "../sim/simulate";
import type { ScenarioItem, SimTimeline, StageSurface } from "../sim/simTimeline";
import { mediaItems, voiceEntries } from "../utils/storyDocument";
import type { StoryChapter } from "../types/storyModel";

// The simulated timeline of the open chapter (sim/simulate.ts), recomputed from a deferred copy of the chapter so
// gizmo drags and typing stay responsive. The combat scenario (events fired at the play head) is kept per chapter in
// this webview's localStorage.

const SCENARIO_KEY = "story-editor.scenario.v1";
const listeners = new Set<() => void>();

function readAllScenarios(): Record<string, ScenarioItem[]> {
  const text = localStorage.getItem(SCENARIO_KEY);
  return text ? (JSON.parse(text) as Record<string, ScenarioItem[]>) : {};
}

let scenarios = readAllScenarios();

export function scenarioFor(chapterKey: string): ScenarioItem[] {
  return scenarios[chapterKey] ?? [];
}

export function saveScenario(chapterKey: string, list: ScenarioItem[]): void {
  scenarios = { ...scenarios, [chapterKey]: list };
  localStorage.setItem(SCENARIO_KEY, JSON.stringify(scenarios));
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useScenario(chapterKey: string | undefined): ScenarioItem[] {
  return useSyncExternalStore(subscribe, () => (chapterKey ? scenarios[chapterKey] ?? EMPTY : EMPTY));
}

const EMPTY: ScenarioItem[] = [];

export function useOpenChapter(): StoryChapter | null {
  return useStoryEditorStore((s) => (s.chapterPath ? (s.files[s.chapterPath]?.data as StoryChapter | undefined) ?? null : null));
}

export interface StoryTimelineState {
  timeline: SimTimeline | null;
  /** The simulation stopped on chapter data it cannot play (shown in the sequencer; the validator says why). */
  error: string | null;
}

/** `surface`: the loaded stage the units land on (null: none yet). */
export function useStoryTimeline(surface: StageSurface | null): StoryTimelineState {
  const chapter = useDeferredValue(useOpenChapter());
  const files = useStoryEditorStore((s) => s.files);
  const scenario = useScenario(chapter?.key);
  const voice = useMemo(() => voiceEntries(files), [files]);
  const media = useMemo(() => mediaItems(files), [files]);
  return useMemo(() => {
    if (!chapter) return { timeline: null, error: null };
    try {
      return { timeline: simulate(chapter, voice, { scenario, surface, media }), error: null };
    } catch (error: unknown) {
      return { timeline: null, error: error instanceof Error ? error.message : String(error) };
    }
  }, [chapter, voice, media, scenario, surface]);
}
