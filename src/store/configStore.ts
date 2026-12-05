import { create } from "zustand";
import { Store } from "@tauri-apps/plugin-store";
import { ConfigState } from "../models/conifgStoreModel";
import {
  DEFAULT_SCENE_GIZMO_SIZE,
  SCENE_GIZMO_SIZE_SETTING_KEY,
  SCENE_PREVIEW_RENDER_STYLE_SETTING_KEY,
  SCENE_TEXTURES_ENABLED_SETTING_KEY,
  normalizePreviewRenderStyle,
  normalizeSceneGizmoSize,
  normalizeSceneTexturesEnabled,
} from "@/page/SceneEdit/utils/sceneEditorSettings";
import { UNIT_MODEL_PREVIEW_RENDER_STYLE_SETTING_KEY } from "@/page/UnitModelEdit/utils/unitModelEditorSettings";
import { DEFAULT_EDITOR_PREVIEW_RENDER_STYLE, type PreviewRenderStyle } from "@/components/ssbh-model-preview/previewRenderStyle";
import {
  CAMERA_PREVIEW_VIEW_ZOOM_SETTING_KEY,
  normalizeCameraPreviewViewZoom,
  readCameraPreviewViewZoomMirror,
  writeCameraPreviewViewZoomMirror,
} from "@/page/TestEditor/components/camera-table/cameraPreviewSettings";
import {
  GUI_PACK_THUMB_SIZE_SETTING_KEY,
  normalizeGuiPackThumbSize,
  readGuiPackThumbSizeMirror,
  writeGuiPackThumbSizeMirror,
} from "@/page/TestEditor/components/gui-packs/guiPackThumbSettings";
import {
  APP_LOCALE_STORE_KEY,
  normalizeAppLocale,
  readAppLocaleMirror,
  writeAppLocaleMirror,
  type AppLocale,
} from "@/i18n/locale";

// Authoritative persistence for the sidebar collapse state lives in the Tauri
// store (settings.json). The localStorage mirror is a non-authoritative cache
// read synchronously on first paint to avoid an expanded->collapsed flicker
// while the async store loads.
const SIDEBAR_OPEN_STORE_KEY = "sidebarOpen";
const SIDEBAR_OPEN_MIRROR_KEY = "sidebar:open";
export const CHARACTER_ID_DEBUG_MSC_OUTPUT_PATH_SETTING_KEY = "characterIdDebugMscOutputPath";
/** EXVS2 Workspace open-folder root; also FHM2D Init workspace extract root. */
export const TEST_EDITOR_FOLDER_STORE_KEY = "testEditorFolder";

let initStoreInFlight: Promise<void> | null = null;

export function trimmedConfigPath(value: unknown): string {
  return typeof value === "string" ? value.trim() : "";
}

export function readSidebarOpenMirror(): boolean {
  try {
    return window.localStorage.getItem(SIDEBAR_OPEN_MIRROR_KEY) !== "false";
  } catch {
    return true;
  }
}

function writeSidebarOpenMirror(open: boolean): void {
  try {
    window.localStorage.setItem(SIDEBAR_OPEN_MIRROR_KEY, String(open));
  } catch {
    // localStorage may be unavailable; the Tauri store remains authoritative.
  }
}

export const useConfigStore = create<ConfigState>((set, get) => ({
  store: null,
  obDplCachePath: "",
  obModPath: "",
  testEditorFolder: "",
  extractOutputPath: "",
  characterIdDebugMscOutputPath: "",
  unitModelOutputPath: "",
  imgToNutexbOutputPath: "",
  repackInputPath: "",
  sceneEditGizmoSize: DEFAULT_SCENE_GIZMO_SIZE,
  sceneEditTexturesEnabled: true,
  sceneEditPreviewRenderStyle: DEFAULT_EDITOR_PREVIEW_RENDER_STYLE,
  unitModelPreviewRenderStyle: DEFAULT_EDITOR_PREVIEW_RENDER_STYLE,
  cameraPreviewViewZoom: readCameraPreviewViewZoomMirror(),
  guiPackThumbSize: readGuiPackThumbSizeMirror(),
  sidebarOpen: readSidebarOpenMirror(),
  locale: readAppLocaleMirror(),

  initStore: () => {
    if (initStoreInFlight) return initStoreInFlight;
    initStoreInFlight = (async () => {
      const store = await Store.load("settings.json");
      set({ store });

      const settings = new Map(await store.entries<unknown>());
      const cameraPreviewViewZoom = normalizeCameraPreviewViewZoom(settings.get(CAMERA_PREVIEW_VIEW_ZOOM_SETTING_KEY));
      const guiPackThumbSize = normalizeGuiPackThumbSize(settings.get(GUI_PACK_THUMB_SIZE_SETTING_KEY));
      const storedSidebarOpen = settings.get(SIDEBAR_OPEN_STORE_KEY);
      const sidebarOpen = storedSidebarOpen === undefined ? true : Boolean(storedSidebarOpen);
      const locale = normalizeAppLocale(settings.get(APP_LOCALE_STORE_KEY) ?? readAppLocaleMirror());

      writeCameraPreviewViewZoomMirror(cameraPreviewViewZoom);
      writeGuiPackThumbSizeMirror(guiPackThumbSize);
      writeSidebarOpenMirror(sidebarOpen);
      writeAppLocaleMirror(locale);
      await store.set(APP_LOCALE_STORE_KEY, locale);

      set({
        obDplCachePath: (settings.get("obDplCachePath") || "") as string,
        obModPath: (settings.get("obModPath") || "") as string,
        testEditorFolder: (settings.get(TEST_EDITOR_FOLDER_STORE_KEY) || "") as string,
        extractOutputPath: (settings.get("extractOutputPath") || "") as string,
        characterIdDebugMscOutputPath: (settings.get(CHARACTER_ID_DEBUG_MSC_OUTPUT_PATH_SETTING_KEY) || "") as string,
        unitModelOutputPath: (settings.get("unitModelOutputPath") || "") as string,
        imgToNutexbOutputPath: (settings.get("imgToNutexbOutputPath") || "") as string,
        repackInputPath: (settings.get("repackInputPath") || "") as string,
        sceneEditGizmoSize: normalizeSceneGizmoSize(settings.get(SCENE_GIZMO_SIZE_SETTING_KEY)),
        sceneEditTexturesEnabled: normalizeSceneTexturesEnabled(settings.get(SCENE_TEXTURES_ENABLED_SETTING_KEY)),
        sceneEditPreviewRenderStyle: normalizePreviewRenderStyle(settings.get(SCENE_PREVIEW_RENDER_STYLE_SETTING_KEY)),
        unitModelPreviewRenderStyle: normalizePreviewRenderStyle(settings.get(UNIT_MODEL_PREVIEW_RENDER_STYLE_SETTING_KEY)),
        cameraPreviewViewZoom,
        guiPackThumbSize,
        sidebarOpen,
        locale,
      });

      await store.save();
    })().finally(() => {
      initStoreInFlight = null;
    });
    return initStoreInFlight;
  },

  getSetting: async <T = unknown,>(key: string): Promise<T | undefined> => {
    if (!get().store) {
      await get().initStore();
    }
    const { store } = get();
    if (!store) return undefined;
    const value = await store.get(key);
    return value as T | undefined;
  },

  setSetting: async (key: string, value: unknown): Promise<void> => {
    if (!get().store) {
      await get().initStore();
    }
    const { store } = get();
    if (!store) {
      throw new Error("Config store failed to initialize");
    }

    await store.set(key, value);
    await store.save();

    // Keep known fields in sync for components that rely on Zustand state.
    if (key === "obDplCachePath") set({ obDplCachePath: String(value ?? "") });
    if (key === "obModPath") set({ obModPath: String(value ?? "") });
    if (key === TEST_EDITOR_FOLDER_STORE_KEY) set({ testEditorFolder: String(value ?? "") });
    if (key === "extractOutputPath") set({ extractOutputPath: String(value ?? "") });
    if (key === CHARACTER_ID_DEBUG_MSC_OUTPUT_PATH_SETTING_KEY) set({ characterIdDebugMscOutputPath: String(value ?? "") });
    if (key === "unitModelOutputPath") set({ unitModelOutputPath: String(value ?? "") });
    if (key === "imgToNutexbOutputPath") set({ imgToNutexbOutputPath: String(value ?? "") });
    if (key === "repackInputPath") set({ repackInputPath: String(value ?? "") });
    if (key === SCENE_GIZMO_SIZE_SETTING_KEY) set({ sceneEditGizmoSize: normalizeSceneGizmoSize(value) });
    if (key === SCENE_TEXTURES_ENABLED_SETTING_KEY) {
      set({ sceneEditTexturesEnabled: normalizeSceneTexturesEnabled(value) });
    }
    if (key === SCENE_PREVIEW_RENDER_STYLE_SETTING_KEY) {
      set({ sceneEditPreviewRenderStyle: normalizePreviewRenderStyle(value) });
    }
    if (key === UNIT_MODEL_PREVIEW_RENDER_STYLE_SETTING_KEY) {
      set({ unitModelPreviewRenderStyle: normalizePreviewRenderStyle(value) });
    }
    if (key === CAMERA_PREVIEW_VIEW_ZOOM_SETTING_KEY) {
      const cameraPreviewViewZoom = normalizeCameraPreviewViewZoom(value);
      writeCameraPreviewViewZoomMirror(cameraPreviewViewZoom);
      set({ cameraPreviewViewZoom });
    }
    if (key === GUI_PACK_THUMB_SIZE_SETTING_KEY) {
      const guiPackThumbSize = normalizeGuiPackThumbSize(value);
      writeGuiPackThumbSizeMirror(guiPackThumbSize);
      set({ guiPackThumbSize });
    }
  },

  setRepackInputPath: async (path: string) => {
    const { store } = get();
    if (store) {
      await store.set("repackInputPath", path);
      await store.save();
      set({ repackInputPath: path });
    }
  },

  setSceneEditGizmoSize: async (size: number) => {
    const normalized = normalizeSceneGizmoSize(size);
    const { store } = get();
    if (store) {
      await store.set(SCENE_GIZMO_SIZE_SETTING_KEY, normalized);
      await store.save();
    }
    set({ sceneEditGizmoSize: normalized });
  },

  setSceneEditTexturesEnabled: async (enabled: boolean) => {
    const normalized = normalizeSceneTexturesEnabled(enabled);
    const { store } = get();
    if (store) {
      await store.set(SCENE_TEXTURES_ENABLED_SETTING_KEY, normalized);
      await store.save();
    }
    set({ sceneEditTexturesEnabled: normalized });
  },

  setSceneEditPreviewRenderStyle: async (style: PreviewRenderStyle) => {
    const normalized = normalizePreviewRenderStyle(style);
    const { store } = get();
    if (store) {
      await store.set(SCENE_PREVIEW_RENDER_STYLE_SETTING_KEY, normalized);
      await store.save();
    }
    set({ sceneEditPreviewRenderStyle: normalized });
  },

  setUnitModelPreviewRenderStyle: async (style: PreviewRenderStyle) => {
    const normalized = normalizePreviewRenderStyle(style);
    const { store } = get();
    if (store) {
      await store.set(UNIT_MODEL_PREVIEW_RENDER_STYLE_SETTING_KEY, normalized);
      await store.save();
    }
    set({ unitModelPreviewRenderStyle: normalized });
  },

  setCameraPreviewViewZoom: async (zoom: number) => {
    const normalized = normalizeCameraPreviewViewZoom(zoom);
    writeCameraPreviewViewZoomMirror(normalized);
    set({ cameraPreviewViewZoom: normalized });
    const { store } = get();
    if (store) {
      await store.set(CAMERA_PREVIEW_VIEW_ZOOM_SETTING_KEY, normalized);
      await store.save();
    }
  },

  setGuiPackThumbSize: async (size: number, persist: boolean) => {
    const normalized = normalizeGuiPackThumbSize(size);
    set({ guiPackThumbSize: normalized });
    if (!persist) return;
    writeGuiPackThumbSizeMirror(normalized);
    if (!get().store) {
      await get().initStore();
    }
    const { store } = get();
    if (!store) {
      throw new Error("Config store failed to initialize");
    }
    await store.set(GUI_PACK_THUMB_SIZE_SETTING_KEY, normalized);
    await store.save();
  },

  setSidebarOpen: async (open: boolean) => {
    writeSidebarOpenMirror(open);
    set({ sidebarOpen: open });
    const { store } = get();
    if (store) {
      await store.set(SIDEBAR_OPEN_STORE_KEY, open);
      await store.save();
    }
  },

  setLocale: async (value: AppLocale) => {
    const locale = normalizeAppLocale(value);
    writeAppLocaleMirror(locale);
    set({ locale });
    const { store } = get();
    if (store) {
      await store.set(APP_LOCALE_STORE_KEY, locale);
      await store.save();
    }
  },
}));
