import { create } from "zustand";
import { useConfigStore } from "@/store/configStore";

// Story Editor settings, kept in the app's settings.json under one key: the source tree, the pack output folder,
// the preview's asset folders and the stage folder chosen per map hash (a stage pack's extracted folder).

const SETTINGS_KEY = "storyEditor";

export interface StoryEditorSettings {
  sourceRoot: string;
  packOutput: string;
  /** Voice WAVs of the story bank (`<line key>.wav`). */
  wavFolder: string;
  /** UI-kit parts (the caption plate and info bar pictures of the in-battle message HUD). */
  uiPartsFolder: string;
  /** The cutscenes' pictures and movies (the source of the game's data/x64/800etcetera/movie/story/). */
  mediaFolder: string;
  /** Map hash ("0x" + 8 hex digits, upper case) -> extracted stage folder (the folder holding base/, info/, ...). */
  stageFolders: Record<string, string>;
}

const EMPTY: StoryEditorSettings = { sourceRoot: "", packOutput: "", wavFolder: "", uiPartsFolder: "", mediaFolder: "", stageFolders: {} };

interface StorySettingsState {
  settings: StoryEditorSettings;
  loaded: boolean;
  load: () => Promise<StoryEditorSettings>;
  update: (patch: Partial<StoryEditorSettings>) => Promise<void>;
}

export function mapHashKey(map: string): string {
  if (!/^0x[0-9A-Fa-f]{8}$/.test(map)) throw new Error(`not a map hash: ${map}`);
  return `0x${map.slice(2).toUpperCase()}`;
}

export const useStorySettingsStore = create<StorySettingsState>((set, get) => ({
  settings: EMPTY,
  loaded: false,
  load: async () => {
    const stored = await useConfigStore.getState().getSetting<Partial<StoryEditorSettings>>(SETTINGS_KEY);
    const settings: StoryEditorSettings = { ...EMPTY, ...stored, stageFolders: { ...(stored?.stageFolders ?? {}) } };
    set({ settings, loaded: true });
    return settings;
  },
  update: async (patch) => {
    const settings = { ...get().settings, ...patch };
    set({ settings });
    await useConfigStore.getState().setSetting(SETTINGS_KEY, settings);
  },
}));
