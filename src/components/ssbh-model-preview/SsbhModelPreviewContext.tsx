import { invoke } from "@tauri-apps/api/core";
import { EXVS2_PREVIEW_SOURCE, isDirectPreviewModelPath, loadTypedPreviewBundle, listTypedPreviewModels, scopedWorkspaceMotionPaths, type PreviewAssetSource } from "./previewAssetSource";
import { createLocalPreviewCollection } from "./localPreviewCollection";
import { open, save } from "@tauri-apps/plugin-dialog";
import { readTextFile, writeTextFile } from "@tauri-apps/plugin-fs";
import { registerMotionNuanmbPath } from "./motionNuanmbRegistry";
import {
  DialogLastPathKey,
  getDialogDefaultPath,
  rememberDialogSelection,
} from "@/utils/dialogLastPath";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useTransition,
  type Dispatch,
  type MutableRefObject,
  type ReactNode,
  type SetStateAction,
} from "react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import type { BufferGeometry } from "three";
import {
  buildDrawListFromBundle,
  applyMatlPreviewProfileToBundle,
  buildMatlLookup,
  buildTextureRefToPathMap,
  cloneBuiltMeshDrawsForInstance,
  createDefaultTextureSlotLoadEnabled,
  resolveMaterialBinding,
  resolveMaterialTexturePaths,
  TEXTURE_PREVIEW_SLOT_META,
  TEXTURE_SLOT_TO_PATH_FIELD,
  type ResolvedMaterialBinding,
  type TexturePreviewSlotKey,
} from "./meshFromSsbh";

import { hydrateBundleGeometry } from "./meshGeometryHydrate";
import { shouldStartMotionClipLoad } from "./motionClipLoadPolicy";
import { inspectMotionFbx, previewMotionFbx } from "./motionFbxImportService";
import {
  PREVIEW_LIGHTING_PRESETS,
  type PreviewLightingPreset,
  type PreviewLightingValues,
} from "./previewLightingPresets";
import type { NutexbTextureData, NutexbTextureDataMap } from "./ssbhTextureUpload";
import { decodeSceneNutexbRgba } from "@/page/SceneEdit/utils/sceneTextureDecode";
import {
  buildNextRecentPaths,
  readAutoLoadAfterConvertFromStorage,
  readRecentModelPathsFromStorage,
  writeAutoLoadAfterConvertToStorage,
  writeRecentModelPathsToStorage,
} from "./ssbhPreviewRecentPaths";
import { buildSkeletonLineGeometry } from "./skeletonLines";
import { normalizeScenePathStrict } from "./testEditorSceneConfig";
import {
  appendPreviewCollectionItems as appendPreviewCollectionItemsService,
  removeMissingPreviewCollectionIds as removeMissingPreviewCollectionIdsService,
  replacePreviewCollectionItems as replacePreviewCollectionItemsService,
  setPreviewCollectionControlRange as setPreviewCollectionControlRangeService,
  setPreviewCollectionQuery as setPreviewCollectionQueryService,
  clearPreviewCollectionActive as clearPreviewCollectionActiveService,
  setPreviewCollectionActive as setPreviewCollectionActiveService,
  setPreviewCollectionViewRange as setPreviewCollectionViewRangeService,
  toggleAllPreviewCollectionVisibility as toggleAllPreviewCollectionVisibilityService,
  togglePreviewCollectionItemVisibility as togglePreviewCollectionItemVisibilityService,
} from "./fhm2dMemoryPreviewService";
import type {
  BuiltMeshDraw,
  MatlDataJson,
  MeshDataJson,
  ModlDataJson,
  SkelDataJson,
  SsbhModelPreviewBundle,
  SsbhModelPreviewBundleSourceKind,
  SsbhModelPreviewInstance,
} from "./types";
import type {
  Fhm2dMemorySessionSummary,
  PreviewCollectionItem,
  PreviewCollectionSnapshot,
  PreviewCollectionSourceItem,
} from "./fhm2dMemoryPreviewTypes";
import type { MotionClip, MotionSample, NuanmbManifest } from "./motionPreviewTypes";
import { pinPreviewRoot, sampleMotionClipFrame } from "./motionPlaybackMath";
import {
  buildSceneConfigInstanceEntries,
  ensureSceneConfigSchema,
  normalizeScenePath,
  TEST_EDITOR_SCENE_CONFIG_VERSION,
  type TestEditorSceneConfig,
} from "./testEditorSceneConfig";

function disposeDrawGeometries(draws: readonly BuiltMeshDraw[]): void {
  const disposed = new Set<BufferGeometry>();
  for (const draw of draws) {
    if (disposed.has(draw.geometry)) continue;
    disposed.add(draw.geometry);
    draw.geometry.dispose();
  }
}

export type BoneTransformMode = "translate" | "rotate" | "scale";
export type PreviewInstanceViewMode = "all" | "single";
export type PreviewControlScope = "all" | "single";

/** Physical PBR preview vs stylized look inspired by cortiz2894/stylized-components (bloom + warm lights). */
/**
 * "anime" is the hand-tuned cel shading that predates the renderer port.
 * "exvs2" is the reconstructed Over Boost deferred pipeline.
 */
export type PreviewRenderStyle = "standard" | "anime" | "exvs2";

/** Deferred EXVS2 pipeline — default for Unit Model Editor and Scene Editor viewports. */
export const DEFAULT_EDITOR_PREVIEW_RENDER_STYLE: PreviewRenderStyle = "exvs2";

/** Blender Dark theme 3D Viewport grid background high (0.22, 0.22, 0.22). */
export const DEFAULT_PREVIEW_3D_BACKGROUND = "#383838";

/** Matches initial `ambientIntensity` / directional defaults in preview context. */
export const DEFAULT_PREVIEW_AMBIENT_INTENSITY = 0.4;
export const DEFAULT_PREVIEW_DIRECTIONAL_INTENSITY = 1.05;
export const DEFAULT_PREVIEW_DIRECTIONAL_X = 8;
export const DEFAULT_PREVIEW_DIRECTIONAL_Y = 14;
export const DEFAULT_PREVIEW_DIRECTIONAL_Z = 6;

const MOTION_RESOURCE_CACHE_LIMIT = 32;
// Keep only in-flight work: motion files may be rewritten in place between loads.
const motionManifestPromiseCache = new Map<string, Promise<NuanmbManifest>>();
const motionClipPromiseCache = new Map<string, Promise<MotionClip>>();

function cachedMotionResource<T>(
  cache: Map<string, Promise<T>>,
  key: string,
  load: () => Promise<T>,
): Promise<T> {
  const cached = cache.get(key);
  if (cached) {
    cache.delete(key);
    cache.set(key, cached);
    return cached;
  }
  const task = load();
  cache.set(key, task);
  const removeSettledTask = () => {
    if (cache.get(key) === task) cache.delete(key);
  };
  void task.then(removeSettledTask, removeSettledTask);
  while (cache.size > MOTION_RESOURCE_CACHE_LIMIT) {
    const oldest = cache.keys().next().value as string | undefined;
    if (oldest === undefined) break;
    cache.delete(oldest);
  }
  return task;
}

export type {
  PreviewLightingPreset,
  PreviewLightingValues,
} from "./previewLightingPresets";
export {
  PREVIEW_LIGHTING_PRESET_META,
  PREVIEW_LIGHTING_PRESETS,
  matchPreviewLightingPreset,
} from "./previewLightingPresets";

export type MaterialDebugViewMode =
  | "full"
  | "baseColor"
  | "normals"
  | "roughnessMetalness"
  | "emissive"
  | "reflection";

/** Progress while decoding .nutexb → PNG for the WebGL preview (one step per unique disk path). */
export type SsbhModelPreviewTextureDecodeProgress = {
  done: number;
  total: number;
  currentLabel: string | null;
};

export type PreviewInstanceMotionState = {
  nuanmbPaths: readonly string[];
  selectedNuanmbPath: string | null;
  manifest: NuanmbManifest | null;
  poseEnabled: boolean;
  playing: boolean;
  loop: boolean;
  speed: number;
  frame: number;
  clip: MotionClip | null;
  sample: MotionSample | null;
  sampling: boolean;
  sampleError: string | null;
};

export type PreviewModelAttachment = {
  id: string;
  parentInstanceId: string;
  parentBoneName: string;
  childInstanceId: string;
  childBoneName: string;
};

function fileBasename(path: string): string {
  const p = path.replace(/\\/g, "/");
  const seg = p.split("/").filter((x) => x.length > 0).pop();
  return seg ?? path;
}

type PreviewInstanceMaterialContext = {
  lookup: Map<string, MatlDataJson["entries"][number]>;
  refMap: Map<string, string>;
};

type PreviewTextureSource = {
  sourceKind: SsbhModelPreviewBundleSourceKind;
  sourceSessionId: string | null | undefined;
};

/** Parallel nutexb→RGBA IPC for cache misses; LRU avoids re-decoding across model switches. */
const NUTEXB_DECODE_CONCURRENCY = 12;

const INSTANCE_LOAD_CONCURRENCY = 4;

function previewInstanceIdFromModlPath(modlPath: string, slotIndex: number): string {
  const s = modlPath.trim().replace(/\\/g, "/");
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  if (!Number.isInteger(slotIndex) || slotIndex < 0) {
    throw new Error("Instance slot index must be a non-negative integer.");
  }
  return `pi${(h >>> 0).toString(16)}_${slotIndex}`;
}

function collectMemorySessionIdsFromBundles(bundles: readonly SsbhModelPreviewBundle[]): string[] {
  return [...new Set(
    bundles
      .map((bundle) => (bundle.sourceKind === "memory" ? bundle.sourceSessionId ?? null : null))
      .filter((value): value is string => Boolean(value)),
  )];
}

/** Multi-select is disabled in the UI; exported for context API compatibility. */
const EMPTY_PREVIEW_INSTANCE_SELECTION: ReadonlySet<string> = new Set();

function createEmptyPreviewCollectionSnapshot(): PreviewCollectionSnapshot {
  return {
    query: "",
    viewRange: "all",
    controlRange: "single",
    allVisible: true,
    activeItemId: null,
    selectedItemIds: [],
    hiddenItemIds: [],
    totalCount: 0,
    filteredCount: 0,
    items: [],
  };
}

function buildPreviewCollectionSourceItems(
  instances: readonly SsbhModelPreviewInstance[],
): PreviewCollectionSourceItem[] {
  return instances.map((instance) => ({
    id: instance.id,
    displayLabel: instance.displayLabel,
    modlPath: instance.modlPath,
  }));
}

export type SsbhModelPreviewContextValue = {
  assetType: PreviewAssetSource["type"];
  workspaceRoot: string | null;
  bundle: SsbhModelPreviewBundle | null;
  /** All loaded `.numdlb` instances (folder open may load many). */
  previewInstances: readonly SsbhModelPreviewInstance[];
  previewCollectionItems: readonly PreviewCollectionItem[];
  previewCollectionQuery: string;
  setPreviewCollectionQuery: (query: string) => void;
  previewCollectionAllVisible: boolean;
  selectedPreviewInstanceIds: ReadonlySet<string>;
  togglePreviewInstanceSelected: (id: string) => void;
  activePreviewInstanceId: string | null;
  setActivePreviewInstanceId: (id: string | null) => void;
  /**
   * Yellow mesh selection glow. Only Inspect collection-list picks set this true.
   * Motion target / open folder leave it false so preview stays un-tinted.
   */
  selectionOutlineEnabled: boolean;
  setSelectionOutlineEnabled: (enabled: boolean) => void;
  previewViewMode: PreviewInstanceViewMode;
  setPreviewViewMode: (mode: PreviewInstanceViewMode) => void;
  previewControlScope: PreviewControlScope;
  setPreviewControlScope: (scope: PreviewControlScope) => void;
  hiddenPreviewInstanceIds: ReadonlySet<string>;
  setPreviewInstanceVisible: (id: string, visible: boolean) => void;
  showAllPreviewInstances: () => void;
  draws: BuiltMeshDraw[];
  drawError: string | null;
  loading: boolean;
  /** True while reading bundle from disk (Rust). */
  loadError: string | null;
  /** True while .nutexb textures are being decoded for preview. */
  textureDecoding: boolean;
  /** Null when idle or finished; set while decoding with step counts and last file label. */
  textureDecodeProgress: SsbhModelPreviewTextureDecodeProgress | null;
  /** True while the initial bundle is read from disk (Rust). Texture decode does not set this. */
  previewBusy: boolean;
  previewRenderStyle: PreviewRenderStyle;
  setPreviewRenderStyle: (v: PreviewRenderStyle) => void;
  materialProfileIdByInstanceId: Readonly<Record<string, string>>;
  setPreviewMaterialProfile: (instanceId: string, profileId: string) => void;
  visibleKeys: ReadonlySet<string>;
  wireframe: boolean;
  setWireframe: (v: boolean) => void;
  showSkeleton: boolean;
  setShowSkeleton: (v: boolean) => void;
  showGrid: boolean;
  setShowGrid: (v: boolean) => void;
  showAxesGizmo: boolean;
  setShowAxesGizmo: (v: boolean) => void;
  showStats: boolean;
  setShowStats: (v: boolean) => void;
  background: string;
  setBackground: (v: string) => void;
  ambientIntensity: number;
  setAmbientIntensity: (v: number) => void;
  directionalIntensity: number;
  setDirectionalIntensity: (v: number) => void;
  directionalX: number;
  setDirectionalX: (v: number) => void;
  directionalY: number;
  setDirectionalY: (v: number) => void;
  directionalZ: number;
  setDirectionalZ: (v: number) => void;
  /** Apply a named lighting preset (studio / softCharacter / harsh). */
  applyLightingPreset: (preset: PreviewLightingPreset) => void;
  normalMapEnabled: boolean;
  setNormalMapEnabled: (v: boolean) => void;
  selectedDebugDrawKey: string | null;
  setSelectedDebugDrawKey: (v: string | null) => void;
  /**
   * Decoded nutexb pixels keyed by texture path (scene-editor core path).
   * Consumed by `SsbhModelCanvas` via `SceneTexturePool` + `createDataTexture`,
   * replacing the legacy per-draw PNG data-URL pipeline.
   */
  textureDataMap: ReadonlyMap<string, NutexbTextureData>;
  drawMaterialBindingsByDrawKey: ReadonlyMap<string, ResolvedMaterialBinding>;
  materialDebugViewMode: MaterialDebugViewMode;
  setMaterialDebugViewMode: (v: MaterialDebugViewMode) => void;
  textureFlipY: boolean;
  setTextureFlipY: (v: boolean) => void;
  /** Mirror mesh UVs horizontally (U -> 1-U) for preview. */
  uvFlipU: boolean;
  setUvFlipU: (v: boolean) => void;
  /** Mirror mesh UVs vertically (V -> 1-V) for preview. */
  uvFlipV: boolean;
  setUvFlipV: (v: boolean) => void;
  /** When false for a slot, that texture is not decoded from disk (saves CPU/GPU memory). */
  textureSlotLoadEnabled: Readonly<Record<TexturePreviewSlotKey, boolean>>;
  setTextureSlotLoadEnabled: (key: TexturePreviewSlotKey, enabled: boolean) => void;
  setAllTextureSlotsLoadEnabled: (enabled: boolean) => void;
  fitRequestId: number;
  requestCameraFit: () => void;
  skeletonGeometry: BufferGeometry | null;
  pickFolder: () => Promise<void>;
  pickNumdlb: () => Promise<void>;
  pickAddNumdlb: () => Promise<void>;
  memoryPreviewModalOpen: boolean;
  setMemoryPreviewModalOpen: (open: boolean) => void;
  /** In-memory FHM2D workspace session (survives closing the Memory Preview dialog). */
  memoryWorkspaceSession: Fhm2dMemorySessionSummary | null;
  setMemoryWorkspaceSession: Dispatch<SetStateAction<Fhm2dMemorySessionSummary | null>>;
  memoryWorkspaceSourcePath: string | null;
  setMemoryWorkspaceSourcePath: Dispatch<SetStateAction<string | null>>;
  /** When true, a successful DAE/FBX → SSBH export loads the generated `.numdlb` here. Persisted in localStorage. */
  autoLoadAfterConvertToSsbh: boolean;
  setAutoLoadAfterConvertToSsbh: (v: boolean) => void;
  /** Load preview from a folder path or a `.numdlb` file path (same as Open model). */
  loadModelAt: (path: string) => Promise<void>;
  /** GVS package orchestration; selection and inspector remounts reuse the loaded collection. */
  loadWorkspaceAt: (path: string, revision: number) => Promise<void>;
  registerWorkspaceMotionPaths: (paths: readonly string[]) => void;
  setWorkspaceSelectionGuard: (guard: (() => Promise<boolean>) | null, busy?: boolean) => void;
  selectWorkspaceModelPath: (path: string, requestId?: number) => void;
  /** A host-approved explicit file pick, consumed once per request token. */
  loadWorkspaceMotionPath: (path: string, requestId?: number) => void;
  /** Replace the scene with an ordered set of disk-backed `.numdlb` instances. */
  loadModelSetAt: (paths: readonly string[]) => Promise<readonly SsbhModelPreviewInstance[]>;
  /** Append a `.numdlb` preview instance without replacing current scene models. */
  addModelAt: (path: string) => Promise<void>;
  /** Replace the current preview scene with bundles that were resolved from an in-memory FHM2D session. */
  loadMemoryPreviewBundles: (bundles: SsbhModelPreviewBundle[]) => void;
  /** Append bundles resolved from an in-memory FHM2D session to the current scene. */
  appendMemoryPreviewBundles: (bundles: SsbhModelPreviewBundle[]) => void;
  /** Unloads the model from GPU/memory. Throws if a load or texture decode is in progress. */
  clearScene: () => void;
  /** Reloads the same `.numdlb` path from disk. Throws when no model is loaded. */
  reloadCurrentModel: () => Promise<void>;
  /** Resets viewport toggles and lighting to installation defaults (does not unload the model). */
  resetDisplaySettingsToDefaults: () => void;
  recentModelPaths: readonly string[];
  clearRecentModelPaths: () => void;
  removeRecentModelPath: (path: string) => void;
  toggleVisible: (key: string, checked: boolean) => void;
  showAllMeshes: () => void;
  hideAllMeshes: () => void;
  vertexTriangleStats: { verts: number; tris: number };
  selectedBoneIndex: number | null;
  setSelectedBoneIndex: (v: number | null) => void;
  bonePointSize: number;
  setBonePointSize: (v: number) => void;
  boneTransformMode: BoneTransformMode;
  setBoneTransformMode: (v: BoneTransformMode) => void;
  bonePoseResetNonce: number;
  resetBonePose: () => void;
  /** Set by BonePreviewRig; used for undo/redo to read the current pose. */
  bonePoseGetterRef: MutableRefObject<(() => Float32Array) | null>;
  bonePoseApplyNonce: number;
  bonePoseToApply: Float32Array | null;
  consumeBonePoseApply: () => void;
  commitBonePoseUndo: (beforeTransformSnapshot: Float32Array) => void;
  undoBonePose: () => void;
  redoBonePose: () => void;
  canUndoBonePose: boolean;
  canRedoBonePose: boolean;
  /** When true, the 3D canvas stops its render loop (kept-alive background route). */
  previewSuspended: boolean;
  /** Motion state for each preview instance. */
  motionStatesByInstanceId: ReadonlyMap<string, PreviewInstanceMotionState>;
  setMotionFrameForInstance: (instanceId: string, frame: number) => void;
  setMotionPlayingForInstance: (instanceId: string, playing: boolean) => void;
  /** NUANMB controls for the active model instance. */
  motionNuanmbPaths: readonly string[];
  motionSelectedNuanmbPath: string | null;
  setMotionSelectedNuanmbPath: (path: string | null) => void;
  registerMotionNuanmbPath: (path: string) => void;
  motionManifest: NuanmbManifest | null;
  motionPlaying: boolean;
  setMotionPlaying: (v: boolean) => void;
  motionRootLocked: boolean;
  setMotionRootLocked: (locked: boolean) => void;
  motionLoop: boolean;
  setMotionLoop: (v: boolean) => void;
  motionSpeed: number;
  setMotionSpeed: (v: number) => void;
  motionFrame: number;
  setMotionFrame: (v: number) => void;
  motionClip: MotionClip | null;
  motionSample: MotionSample | null;
  motionSampling: boolean;
  motionSampleError: string | null;
  motionApplyCamera: boolean;
  setMotionApplyCamera: (v: boolean) => void;
  motionApplyLighting: boolean;
  setMotionApplyLighting: (v: boolean) => void;
  motionForceVisibleDuringPlayback: boolean;
  setMotionForceVisibleDuringPlayback: (v: boolean) => void;
  pickMotionNuanmbFile: () => Promise<void>;
  /**
   * Open a pure animation FBX, sample it onto the active instance skeleton into a
   * temp NUANMB, and load that clip for preview (no save dialog).
   * When the FBX has multiple stacks, pass `animationStackName` or the backend errors.
   */
  pickMotionFbxPreview: (options?: {
    fbxPath?: string;
    animationStackName?: string | null;
  }) => Promise<void>;
  loadMotionNuanmbPath: (path: string) => void;
  pickMotionFolder: () => Promise<void>;
  reloadMotionClip: () => void;
  resetMotionPose: () => void;
  clearMotion: () => void;
  modelAttachments: readonly PreviewModelAttachment[];
  setModelAttachments: (next: PreviewModelAttachment[]) => void;
  /** Stable game modelId (8-hex) tags on preview instances for attachment + motion bundles. */
  modelIdByInstanceId: ReadonlyMap<string, string>;
  setInstanceModelId: (instanceId: string, modelId: string | null) => void;
  /**
   * Load a nuanmb onto a specific instance (used by multi-model motion bundles).
   * Does not change the active preview instance.
   */
  loadMotionNuanmbPathForInstance: (instanceId: string, path: string) => void;
  /**
   * Play a single or multi-clip motion plan. Bundle mode requires every clip.modelId
   * to be bound to a loaded instance via setInstanceModelId / attachment templates.
   */
  playMotionBundle: (plan: import("./attachmentTemplateTypes").MotionPlayPlan) => Promise<void>;
  exportSceneConfig: () => Promise<void>;
  importSceneConfig: () => Promise<void>;
};

const SsbhModelPreviewContext = createContext<SsbhModelPreviewContextValue | null>(null);

export function useSsbhModelPreview(): SsbhModelPreviewContextValue {
  const ctx = useContext(SsbhModelPreviewContext);
  if (!ctx) {
    throw new Error("useSsbhModelPreview must be used within SsbhModelPreviewProvider");
  }
  return ctx;
}

type ProviderProps = {
  assetSource?: PreviewAssetSource;
  workspaceRoot: string | null | undefined;
  /** When true, pause the Three.js render loop while the EXVS2 Workspace route stays mounted in the background. */
  previewSuspended?: boolean;
  /**
   * Initial lighting preset. Unit Model Editor uses `softCharacter` so low-poly
   * mecha facets are less exaggerated than the default studio key light.
   */
  defaultLightingPreset?: PreviewLightingPreset;
  /** Initial shading pipeline (`exvs2` mounts the deferred EXVS2 renderer in the canvas). */
  defaultPreviewRenderStyle?: PreviewRenderStyle;
  children: ReactNode;
};

type InternalPreviewInstanceMotionState = {
  nuanmbPaths: string[];
  selectedNuanmbPath: string | null;
  manifest: NuanmbManifest | null;
  poseEnabled: boolean;
  playing: boolean;
  loop: boolean;
  speed: number;
  frame: number;
  clip: MotionClip | null;
  sample: MotionSample | null;
  sampling: boolean;
  sampleError: string | null;
  reloadNonce: number;
  attemptedManifestPath: string | null;
  attemptedClipKey: string | null;
};

function createDefaultMotionState(): InternalPreviewInstanceMotionState {
  return {
    nuanmbPaths: [],
    selectedNuanmbPath: null,
    manifest: null,
    poseEnabled: false,
    playing: false,
    loop: true,
    speed: 1,
    frame: 0,
    clip: null,
    sample: null,
    sampling: false,
    sampleError: null,
    reloadNonce: 0,
    attemptedManifestPath: null,
    attemptedClipKey: null,
  };
}

export function SsbhModelPreviewProvider({
  assetSource = EXVS2_PREVIEW_SOURCE,
  workspaceRoot,
  previewSuspended = false,
  defaultLightingPreset = "studio",
  defaultPreviewRenderStyle = "standard",
  children,
}: ProviderProps) {
  const { t } = useTranslation("ssbh-root-c");
  const root = workspaceRoot?.trim() ? workspaceRoot : null;
  const collectionPackage = assetSource.type === "gvs" ? assetSource.packageDir : null;
  const localCollection = useMemo(() => collectionPackage === null ? null : createLocalPreviewCollection(), [collectionPackage]);
  const collectionService = useMemo(() => localCollection ?? {
    replace: replacePreviewCollectionItemsService, append: appendPreviewCollectionItemsService,
    query: setPreviewCollectionQueryService, view: setPreviewCollectionViewRangeService,
    control: setPreviewCollectionControlRangeService, active: setPreviewCollectionActiveService,
    clearActive: clearPreviewCollectionActiveService, visibility: togglePreviewCollectionItemVisibilityService,
    allVisibility: toggleAllPreviewCollectionVisibilityService, removeMissing: removeMissingPreviewCollectionIdsService,
  }, [localCollection]);
  const initialLighting: PreviewLightingValues =
    PREVIEW_LIGHTING_PRESETS[defaultLightingPreset] ?? PREVIEW_LIGHTING_PRESETS.studio;

  const [previewInstances, setPreviewInstances] = useState<SsbhModelPreviewInstance[]>([]);
  const [materialProfileIdByInstanceId, setMaterialProfileIdByInstanceId] = useState<
    Record<string, string>
  >({});
  useEffect(() => {
    setMaterialProfileIdByInstanceId((prev) => {
      const next: Record<string, string> = {};
      for (const inst of previewInstances) {
        const catalog = inst.bundle.matlProfileCatalog;
        if (!catalog || catalog.profiles.length === 0) {
          continue;
        }
        const existing = prev[inst.id];
        if (existing && catalog.profiles.some((profile) => profile.id === existing)) {
          next[inst.id] = existing;
        } else {
          next[inst.id] = catalog.defaultProfileId;
        }
      }
      return next;
    });
  }, [previewInstances]);
  const [previewCollectionSnapshot, setPreviewCollectionSnapshot] = useState<PreviewCollectionSnapshot>(
    createEmptyPreviewCollectionSnapshot(),
  );
  const [activePreviewInstanceId, setActivePreviewInstanceId] = useState<string | null>(null);
  const activePreviewInstanceIdRef = useRef(activePreviewInstanceId);
  activePreviewInstanceIdRef.current = activePreviewInstanceId;
  const workspaceSelectionGuardRef = useRef<(() => Promise<boolean>) | null>(null);
  const workspaceSelectionPendingRef = useRef(false);
  const workspaceLoadRef = useRef<{ key: string; task: Promise<void> } | null>(null);
  const workspaceMotionRequestRef = useRef<string | null>(null);
  const workspaceInspectionRequestRef = useRef<string | null>(null);
  const workspaceAutoplayByInstanceRef = useRef(new Map<string, string>());
  const [workspaceMotionPaths, setWorkspaceMotionPaths] = useState<string[]>([]);
  const [workspaceControlsBusy, setWorkspaceControlsBusy] = useState(false);
  const [selectionOutlineEnabled, setSelectionOutlineEnabled] = useState(false);
  const [previewViewMode, setPreviewViewMode] = useState<PreviewInstanceViewMode>("all");
  const [previewControlScope, setPreviewControlScope] = useState<PreviewControlScope>("single");
  const [hiddenPreviewInstanceIds, setHiddenPreviewInstanceIds] = useState<Set<string>>(new Set());
  const [draws, setDraws] = useState<BuiltMeshDraw[]>([]);
  const [drawError, setDrawError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [, startTransition] = useTransition();

  const [visibleKeys, setVisibleKeys] = useState<Set<string>>(new Set());
  const [wireframe, setWireframe] = useState(false);
  const [showSkeleton, setShowSkeleton] = useState(false);
  const [showGrid, setShowGrid] = useState(true);
  const [showAxesGizmo, setShowAxesGizmo] = useState(true);
  const [showStats, setShowStats] = useState(false);
  const [background, setBackground] = useState(DEFAULT_PREVIEW_3D_BACKGROUND);
  const [ambientIntensity, setAmbientIntensity] = useState(initialLighting.ambientIntensity);
  const [directionalIntensity, setDirectionalIntensity] = useState(
    initialLighting.directionalIntensity,
  );
  const [directionalX, setDirectionalX] = useState(initialLighting.directionalX);
  const [directionalY, setDirectionalY] = useState(initialLighting.directionalY);
  const [directionalZ, setDirectionalZ] = useState(initialLighting.directionalZ);
  const applyLightingPreset = useCallback((preset: PreviewLightingPreset) => {
    const values = PREVIEW_LIGHTING_PRESETS[preset];
    setAmbientIntensity(values.ambientIntensity);
    setDirectionalIntensity(values.directionalIntensity);
    setDirectionalX(values.directionalX);
    setDirectionalY(values.directionalY);
    setDirectionalZ(values.directionalZ);
  }, []);
  const [normalMapEnabled, setNormalMapEnabled] = useState(true);
  const [selectedDebugDrawKey, setSelectedDebugDrawKey] = useState<string | null>(null);
  const [textureDataMap, setTextureDataMap] = useState<NutexbTextureDataMap>(() => new Map());
  const [drawMaterialBindingsByDrawKey, setDrawMaterialBindingsByDrawKey] = useState<
    Map<string, ResolvedMaterialBinding>
  >(() => new Map());
  const [materialDebugViewMode, setMaterialDebugViewMode] = useState<MaterialDebugViewMode>("full");
  const [textureFlipY, setTextureFlipY] = useState(false);
  const [uvFlipU, setUvFlipU] = useState(false);
  const [uvFlipV, setUvFlipV] = useState(false);
  const [textureSlotLoadEnabled, setTextureSlotLoadEnabledState] = useState(createDefaultTextureSlotLoadEnabled);
  const [textureDecodeProgress, setTextureDecodeProgress] = useState<SsbhModelPreviewTextureDecodeProgress | null>(null);
  const textureDecodeProgressDraftRef = useRef<SsbhModelPreviewTextureDecodeProgress | null>(null);
  const textureDecodeProgressFrameRef = useRef<number | null>(null);
  const flushTextureDecodeProgress = useCallback(() => {
    textureDecodeProgressFrameRef.current = null;
    setTextureDecodeProgress(textureDecodeProgressDraftRef.current);
  }, []);
  const setTextureDecodeProgressBatched = useCallback(
    (
      next:
        | SsbhModelPreviewTextureDecodeProgress
        | null
        | ((prev: SsbhModelPreviewTextureDecodeProgress | null) => SsbhModelPreviewTextureDecodeProgress | null),
    ) => {
      const prev = textureDecodeProgressDraftRef.current;
      textureDecodeProgressDraftRef.current = typeof next === "function" ? next(prev) : next;
      if (textureDecodeProgressFrameRef.current !== null) {
        return;
      }
      textureDecodeProgressFrameRef.current = requestAnimationFrame(flushTextureDecodeProgress);
    },
    [flushTextureDecodeProgress],
  );
  useEffect(() => {
    return () => {
      if (textureDecodeProgressFrameRef.current !== null) {
        cancelAnimationFrame(textureDecodeProgressFrameRef.current);
        textureDecodeProgressFrameRef.current = null;
      }
    };
  }, []);
  const textureDecoding = useMemo(
    () =>
      textureDecodeProgress !== null &&
      textureDecodeProgress.done < textureDecodeProgress.total,
    [textureDecodeProgress],
  );
  const previewBusy = loading || (assetSource.type === "gvs" && workspaceControlsBusy);
  const [fitRequestId, setFitRequestId] = useState(0);
  const [modelLoadNonce, setModelLoadNonce] = useState(0);
  const [selectedBoneIndex, setSelectedBoneIndex] = useState<number | null>(null);
  const [bonePointSize, setBonePointSize] = useState(1.4);
  const [boneTransformMode, setBoneTransformMode] = useState<BoneTransformMode>("translate");
  const [bonePoseResetNonce, setBonePoseResetNonce] = useState(0);
  const bonePoseGetterRef = useRef<(() => Float32Array) | null>(null);
  const [bonePoseHistory, setBonePoseHistory] = useState<{
    undoStack: Float32Array[];
    redoStack: Float32Array[];
    applyNonce: number;
    applyData: Float32Array | null;
  }>({ undoStack: [], redoStack: [], applyNonce: 0, applyData: null });
  const [previewRenderStyle, setPreviewRenderStyle] =
    useState<PreviewRenderStyle>(defaultPreviewRenderStyle);
  // The prop is the editor preset (settings.json for Unit Model Editor). useState
  // ignores it after the first mount, so a kept-alive viewport would keep drawing
  // the "standard" pipeline while the dropdown already shows the preset.
  useEffect(() => {
    setPreviewRenderStyle((current) =>
      current === defaultPreviewRenderStyle ? current : defaultPreviewRenderStyle,
    );
  }, [defaultPreviewRenderStyle]);
  const [recentModelPaths, setRecentModelPaths] = useState<string[]>(() =>
    assetSource.type === "exvs2" ? readRecentModelPathsFromStorage() : [],
  );
  const [memoryPreviewModalOpen, setMemoryPreviewModalOpen] = useState(false);
  const [memoryWorkspaceSession, setMemoryWorkspaceSession] = useState<Fhm2dMemorySessionSummary | null>(null);
  const [memoryWorkspaceSourcePath, setMemoryWorkspaceSourcePath] = useState<string | null>(null);
  const memoryWorkspaceSessionRef = useRef<Fhm2dMemorySessionSummary | null>(null);
  memoryWorkspaceSessionRef.current = memoryWorkspaceSession;
  const [autoLoadAfterConvertToSsbh, setAutoLoadAfterConvertToSsbhState] = useState(() =>
    readAutoLoadAfterConvertFromStorage(),
  );

  const [motionRootLocked, setMotionRootLocked] = useState(false);
  const [motionByInstanceId, setMotionByInstanceId] = useState<Record<string, InternalPreviewInstanceMotionState>>({});
  const motionByInstanceIdRef = useRef(motionByInstanceId);
  motionByInstanceIdRef.current = motionByInstanceId;
  const [motionApplyCamera, setMotionApplyCamera] = useState(false);
  const [motionApplyLighting, setMotionApplyLighting] = useState(false);
  const [motionForceVisibleDuringPlayback, setMotionForceVisibleDuringPlayback] = useState(true);
  const [modelAttachments, setModelAttachments] = useState<PreviewModelAttachment[]>([]);
  /** instanceId → modelId (8-hex lowercase) */
  const [modelIdByInstanceIdState, setModelIdByInstanceIdState] = useState<Record<string, string>>(
    {},
  );
  /** Instances that share transport when a folder motion bundle is active. */
  const motionBundleInstanceIdsRef = useRef<string[] | null>(null);

  const modelIdByInstanceId = useMemo(() => {
    return new Map(Object.entries(modelIdByInstanceIdState));
  }, [modelIdByInstanceIdState]);

  const setInstanceModelId = useCallback((instanceId: string, modelId: string | null) => {
    const id = instanceId.trim();
    if (!id) {
      throw new Error("instanceId is required");
    }
    setModelIdByInstanceIdState((prev) => {
      if (!modelId || !modelId.trim()) {
        if (!(id in prev)) return prev;
        const next = { ...prev };
        delete next[id];
        return next;
      }
      const normalized = modelId.trim().replace(/^0x/i, "").toLowerCase();
      if (!/^[0-9a-f]{8}$/.test(normalized)) {
        throw new Error("modelId must be an 8-digit hex value");
      }
      // One modelId → one instance: drop other owners of the same id.
      const next: Record<string, string> = {};
      for (const [key, value] of Object.entries(prev)) {
        if (key === id || value !== normalized) {
          next[key] = value;
        }
      }
      next[id] = normalized;
      return next;
    });
  }, []);

  const setAutoLoadAfterConvertToSsbh = useCallback((v: boolean) => {
    setAutoLoadAfterConvertToSsbhState(v);
    if (assetSource.type === "exvs2") writeAutoLoadAfterConvertToStorage(v);
  }, []);

  const applyPreviewCollectionSnapshot = useCallback((snapshot: PreviewCollectionSnapshot) => {
    setPreviewCollectionSnapshot(snapshot);
    setPreviewViewMode(snapshot.viewRange);
    setPreviewControlScope(snapshot.controlRange);
    setActivePreviewInstanceId(snapshot.activeItemId);
    setHiddenPreviewInstanceIds(new Set(snapshot.hiddenItemIds));
    // Multi-select disabled: ignore snapshot.selectedItemIds (was setSelectedPreviewInstanceIds).
    // Clearing active always drops Inspect selection glow.
    if (!snapshot.activeItemId) {
      setSelectionOutlineEnabled(false);
    }
  }, []);

  const syncPreviewCollectionReplace = useCallback(
    async (instances: readonly SsbhModelPreviewInstance[]) => {
      const snapshot = await collectionService.replace(buildPreviewCollectionSourceItems(instances));
      // Fresh folder open: no stuck solo view, no leftover yellow selection.
      setSelectionOutlineEnabled(false);
      applyPreviewCollectionSnapshot(snapshot);
      return snapshot;
    },
    [collectionService, applyPreviewCollectionSnapshot],
  );

  const syncPreviewCollectionAppend = useCallback(
    async (instances: readonly SsbhModelPreviewInstance[]) => {
      const snapshot = await collectionService.append(buildPreviewCollectionSourceItems(instances));
      applyPreviewCollectionSnapshot(snapshot);
      return snapshot;
    },
    [collectionService, applyPreviewCollectionSnapshot],
  );

  const setPreviewCollectionQuery = useCallback(
    (query: string) => {
      void collectionService.query(query)
        .then(applyPreviewCollectionSnapshot)
        .catch((error) => {
          toast.error(String(error));
        });
    },
    [collectionService, applyPreviewCollectionSnapshot],
  );

  const setPreviewViewModeRemote = useCallback(
    (mode: PreviewInstanceViewMode) => {
      void collectionService.view(mode)
        .then(applyPreviewCollectionSnapshot)
        .catch((error) => {
          toast.error(String(error));
        });
    },
    [collectionService, applyPreviewCollectionSnapshot],
  );

  const setPreviewControlScopeRemote = useCallback(
    (scope: PreviewControlScope) => {
      void collectionService.control(scope)
        .then(applyPreviewCollectionSnapshot)
        .catch((error) => {
          toast.error(String(error));
        });
    },
    [collectionService, applyPreviewCollectionSnapshot],
  );

  const setWorkspaceSelectionGuard = useCallback((guard: (() => Promise<boolean>) | null, busy = false) => {
    if (assetSource.type !== "gvs") return;
    workspaceSelectionGuardRef.current = guard;
    setWorkspaceControlsBusy(busy);
  }, [assetSource.type]);

  const registerWorkspaceMotionPaths = useCallback((paths: readonly string[]) => {
    if (assetSource.type !== "gvs") return;
    const next = scopedWorkspaceMotionPaths(assetSource, paths);
    setWorkspaceMotionPaths((previous) => previous.length === next.length && previous.every((path, index) => path === next[index]) ? previous : next);
  }, [assetSource]);

  const runWorkspaceSelection = useCallback((action: () => void) => {
    const guard = assetSource.type === "gvs" ? workspaceSelectionGuardRef.current : null;
    if (!guard) { action(); return; }
    if (workspaceSelectionPendingRef.current) return;
    workspaceSelectionPendingRef.current = true;
    void guard().then((allowed) => { if (allowed) action(); }).catch((error) => toast.error(String(error))).finally(() => {
      workspaceSelectionPendingRef.current = false;
    });
  }, [assetSource.type]);

  const setActivePreviewInstanceIdRemote = useCallback(
    (id: string | null) => {
      runWorkspaceSelection(() => {
      if (id === null) {
        void collectionService.clearActive()
          .then(applyPreviewCollectionSnapshot)
          .catch((error) => {
            toast.error(String(error));
          });
        return;
      }
      void collectionService.active(id)
        .then(applyPreviewCollectionSnapshot)
        .catch((error) => {
          toast.error(String(error));
        });
      });
    },
    [collectionService, applyPreviewCollectionSnapshot, runWorkspaceSelection],
  );

  const selectWorkspaceModelPath = useCallback((path: string, requestId?: number) => {
    if (assetSource.type !== "gvs") return;
    const normalized = path.replace(/\\/g, "/").toLowerCase();
    const key = requestId === undefined ? `path:${normalized}` : `request:${requestId}`;
    if (workspaceInspectionRequestRef.current === key) return;
    const matches = previewInstances.filter(({ bundle }) => [bundle.modlPath, bundle.meshPath, bundle.skelPath, ...bundle.matlPaths,
      ...(bundle.matlProfileCatalog?.profiles.map((profile) => profile.filePath) ?? [])]
      .some((candidate) => candidate?.replace(/\\/g, "/").toLowerCase() === normalized));
    const owner = matches.find((instance) => instance.id === activePreviewInstanceIdRef.current) ?? matches[0];
    if (!owner) return;
    if (owner.id === activePreviewInstanceIdRef.current) { workspaceInspectionRequestRef.current = key; return; }
    runWorkspaceSelection(() => {
      workspaceInspectionRequestRef.current = key;
      void collectionService.active(owner.id).then(applyPreviewCollectionSnapshot).catch((error) => toast.error(String(error)));
    });
  }, [assetSource.type, previewInstances, collectionService, applyPreviewCollectionSnapshot, runWorkspaceSelection]);

  const setPreviewInstanceVisible = useCallback(
    (id: string, visible: boolean) => {
      const currentlyVisible = !hiddenPreviewInstanceIds.has(id);
      if (currentlyVisible === visible) {
        return;
      }
      void collectionService.visibility(id)
        .then(applyPreviewCollectionSnapshot)
        .catch((error) => {
          toast.error(String(error));
        });
    },
    [collectionService, applyPreviewCollectionSnapshot, hiddenPreviewInstanceIds],
  );

  const showAllPreviewInstances = useCallback(() => {
    if (previewCollectionSnapshot.allVisible) {
      void collectionService.allVisibility()
        .then(applyPreviewCollectionSnapshot)
        .catch((error) => {
          toast.error(String(error));
        });
      return;
    }
    void collectionService.allVisibility()
      .then(applyPreviewCollectionSnapshot)
      .catch((error) => {
        toast.error(String(error));
      });
  }, [collectionService, applyPreviewCollectionSnapshot, previewCollectionSnapshot.allVisible]);

  const togglePreviewInstanceSelected = useCallback((_id: string) => {
    /* Multi-select disabled; no backend toggle. */
  }, []);

  const disposeMemorySessions = useCallback(async (sessionIds: readonly string[]) => {
    const unique = [...new Set(sessionIds.filter((id) => id.trim().length > 0))];
    if (unique.length === 0) {
      return;
    }
    await Promise.all(
      unique.map((sessionId) =>
        invoke("dispose_fhm2d_memory_session", { sessionId }).catch(() => undefined),
      ),
    );
  }, []);

  const clearMemoryWorkspaceIfDisposed = useCallback((disposedSessionIds: readonly string[]) => {
    const uniq = new Set(disposedSessionIds.filter((id) => id.trim().length > 0));
    if (uniq.size === 0) {
      return;
    }
    const ws = memoryWorkspaceSessionRef.current;
    if (ws && uniq.has(ws.sessionId)) {
      setMemoryWorkspaceSession(null);
      setMemoryWorkspaceSourcePath(null);
    }
  }, []);

  const clearAllMotion = useCallback(() => {
    workspaceAutoplayByInstanceRef.current.clear();
    setMotionByInstanceId((prev) => {
      const next: Record<string, InternalPreviewInstanceMotionState> = {};
      for (const key of Object.keys(prev)) {
        next[key] = createDefaultMotionState();
      }
      return next;
    });
    setBonePoseResetNonce((n) => n + 1);
  }, []);

  const clearMotionForInstance = useCallback((instanceId: string) => {
    setMotionByInstanceId((prev) => {
      if (!prev[instanceId]) {
        return prev;
      }
      return {
        ...prev,
        [instanceId]: createDefaultMotionState(),
      };
    });
  }, []);

  const resetMotionPoseForInstance = useCallback((instanceId: string) => {
    setMotionByInstanceId((prev) => {
      const current = prev[instanceId] ?? createDefaultMotionState();
      if (!current.poseEnabled && !current.playing && current.frame === 0) {
        return prev;
      }
      return {
        ...prev,
        [instanceId]: {
          ...current,
          poseEnabled: false,
          playing: false,
          frame: 0,
        },
      };
    });
  }, []);

  const loadGenerationRef = useRef(0);
  const textureDecodeGenerationRef = useRef(0);

  const releasePreviewResourcesSync = useCallback(() => {
    setDraws((prev) => {
      disposeDrawGeometries(prev);
      return [];
    });
    setTextureDataMap(new Map());
    setDrawMaterialBindingsByDrawKey(new Map());
    setTextureDecodeProgressBatched(null);
    clearAllMotion();
  }, [clearAllMotion, setTextureDecodeProgressBatched]);

  const bumpLoadGeneration = useCallback(() => {
    const gen = loadGenerationRef.current + 1;
    loadGenerationRef.current = gen;
    textureDecodeGenerationRef.current = gen;
    releasePreviewResourcesSync();
    return gen;
  }, [releasePreviewResourcesSync]);

  const disposeLoadedDraws = useCallback((loadedDraws: readonly BuiltMeshDraw[]) => {
    disposeDrawGeometries(loadedDraws);
  }, []);

  const bundle = useMemo((): SsbhModelPreviewBundle | null => {
    if (previewInstances.length === 0) return null;
    if (!activePreviewInstanceId) {
      return null;
    }
    return previewInstances.find((i) => i.id === activePreviewInstanceId)?.bundle ?? null;
  }, [previewInstances, activePreviewInstanceId]);

  const resolvedActivePreviewInstanceId = useMemo(
    () => activePreviewInstanceId,
    [activePreviewInstanceId],
  );

  useEffect(() => {
    setMotionByInstanceId((prev) => {
      const next: Record<string, InternalPreviewInstanceMotionState> = {};
      for (const inst of previewInstances) {
        next[inst.id] = prev[inst.id] ?? createDefaultMotionState();
      }
      return next;
    });
    const existingIds = new Set(previewInstances.map((inst) => inst.id));
    setModelAttachments((prev) =>
      prev.filter(
        (attachment) =>
          existingIds.has(attachment.parentInstanceId) &&
          existingIds.has(attachment.childInstanceId),
      ),
    );
    setModelIdByInstanceIdState((prev) => {
      let changed = false;
      const next: Record<string, string> = {};
      for (const [instanceId, modelId] of Object.entries(prev)) {
        if (existingIds.has(instanceId)) {
          next[instanceId] = modelId;
        } else {
          changed = true;
        }
      }
      return changed ? next : prev;
    });
    const peers = motionBundleInstanceIdsRef.current;
    if (peers) {
      const remaining = peers.filter((id) => existingIds.has(id));
      motionBundleInstanceIdsRef.current = remaining.length > 0 ? remaining : null;
    }
  }, [previewInstances]);

  const reloadMotionClipForInstance = useCallback((instanceId: string) => {
    setMotionByInstanceId((prev) => {
      const current = prev[instanceId] ?? createDefaultMotionState();
      return {
        ...prev,
        [instanceId]: {
          ...current,
          clip: null,
          sample: null,
          frame: 0,
          playing: false,
          sampleError: null,
          attemptedManifestPath: null,
          attemptedClipKey: null,
          reloadNonce: current.reloadNonce + 1,
        },
      };
    });
  }, []);

  const setMotionFrameForInstance = useCallback((instanceId: string, frame: number) => {
    if (!Number.isFinite(frame)) {
      throw new Error("Motion frame must be finite.");
    }
    setMotionByInstanceId((prev) => {
      const current = prev[instanceId] ?? createDefaultMotionState();
      if (
        Math.abs(current.frame - frame) < 1e-6 &&
        (current.poseEnabled || current.clip === null)
      ) {
        return prev;
      }
      return {
        ...prev,
        [instanceId]: {
          ...current,
          frame,
          poseEnabled: current.clip !== null,
          sample: current.clip
            ? {
                frame,
                finalFrameIndex: current.clip.finalFrameIndex,
                ...sampleMotionClipFrame(current.clip, frame, current.loop),
                elapsedMs: 0,
              }
            : null,
        },
      };
    });
  }, []);

  const setMotionPlayingForInstance = useCallback((instanceId: string, playing: boolean) => {
    setMotionByInstanceId((prev) => {
      const current = prev[instanceId] ?? createDefaultMotionState();
      if (playing && (!current.clip || current.sampling || current.sampleError !== null)) {
        return prev;
      }
      if (current.playing === playing) {
        return prev;
      }
      const peers = motionBundleInstanceIdsRef.current;
      const targets =
        peers && peers.includes(instanceId) ? peers : [instanceId];
      const next = { ...prev };
      for (const id of targets) {
        const state = next[id] ?? createDefaultMotionState();
        if (playing && (!state.clip || state.sampling || state.sampleError !== null)) {
          continue;
        }
        next[id] = {
          ...state,
          playing,
          poseEnabled: playing ? true : state.poseEnabled,
        };
      }
      return next;
    });
  }, []);

  const pickMotionNuanmbFile = useCallback(async () => {
    const activeId = resolvedActivePreviewInstanceId;
    if (!activeId) {
      throw new Error("No active preview instance.");
    }
    const selected = await open({
      directory: false,
      multiple: false,
      defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenNuanmb, root),
      filters: [{ name: "NUANMB", extensions: ["nuanmb"] }],
    });
    if (typeof selected !== "string") return;
    rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenNuanmb, selected, "file");
    setSelectionOutlineEnabled(false);
    setMotionByInstanceId((prev) => ({
      ...prev,
      [activeId]: {
        ...(prev[activeId] ?? createDefaultMotionState()),
        nuanmbPaths: [selected],
        selectedNuanmbPath: selected,
        poseEnabled: false,
        frame: 0,
        playing: false,
        clip: null,
        sample: null,
        sampleError: null,
        attemptedManifestPath: null,
        attemptedClipKey: null,
      },
    }));
  }, [resolvedActivePreviewInstanceId, root]);

  const loadMotionNuanmbPathForInstance = useCallback((instanceId: string, path: string) => {
    const id = instanceId.trim();
    const nuanmbPath = path.trim();
    if (!id) {
      throw new Error("instanceId is required");
    }
    if (!nuanmbPath) {
      throw new Error("nuanmb path is required");
    }
    setSelectionOutlineEnabled(false);
    setMotionByInstanceId((prev) => {
      const current = prev[id] ?? createDefaultMotionState();
      const nuanmbPaths = current.nuanmbPaths.includes(nuanmbPath)
        ? current.nuanmbPaths
        : [...current.nuanmbPaths, nuanmbPath];
      return {
        ...prev,
        [id]: {
          ...current,
          nuanmbPaths,
          selectedNuanmbPath: nuanmbPath,
          poseEnabled: false,
          frame: 0,
          playing: false,
          clip: null,
          sample: null,
          sampleError: null,
          attemptedManifestPath: null,
          attemptedClipKey: null,
        },
      };
    });
  }, []);

  const loadMotionNuanmbPath = useCallback(
    (path: string) => {
      const activeId = resolvedActivePreviewInstanceId;
      if (!activeId) {
        throw new Error("No active preview instance.");
      }
      motionBundleInstanceIdsRef.current = null;
      loadMotionNuanmbPathForInstance(activeId, path);
    },
    [loadMotionNuanmbPathForInstance, resolvedActivePreviewInstanceId],
  );

  const loadWorkspaceMotionPath = useCallback((path: string, requestId?: number) => {
    if (!resolvedActivePreviewInstanceId) return;
    const key = requestId === undefined ? `path:${path.replace(/\\/g, "/").toLowerCase()}` : `request:${requestId}`;
    if (assetSource.type === "gvs" && workspaceMotionRequestRef.current === key) return;
    workspaceMotionRequestRef.current = key;
    workspaceAutoplayByInstanceRef.current.set(resolvedActivePreviewInstanceId, path);
    loadMotionNuanmbPath(path);
  }, [assetSource.type, resolvedActivePreviewInstanceId, loadMotionNuanmbPath]);

  const playMotionBundle = useCallback(
    async (plan: import("./attachmentTemplateTypes").MotionPlayPlan) => {
      if (plan.kind === "single") {
        motionBundleInstanceIdsRef.current = null;
        const activeId = resolvedActivePreviewInstanceId;
        if (!activeId) {
          throw new Error("No active preview instance for single-clip motion.");
        }
        loadMotionNuanmbPathForInstance(activeId, plan.nuanmbPath);
        return;
      }

      const idToInstance = new Map<string, string>();
      for (const [instanceId, modelId] of Object.entries(modelIdByInstanceIdState)) {
        idToInstance.set(modelId, instanceId);
      }
      const missing: string[] = [];
      const assignments: Array<{ instanceId: string; path: string; modelId: string }> = [];
      for (const clip of plan.clips) {
        const instanceId = idToInstance.get(clip.modelId);
        if (!instanceId) {
          missing.push(clip.modelId);
          continue;
        }
        assignments.push({ instanceId, path: clip.nuanmbPath, modelId: clip.modelId });
      }
      if (missing.length > 0) {
        throw new Error(
          `Motion bundle requires unbound modelId(s): ${missing.join(", ")}. Bind them in Attachments first.`,
        );
      }
      if (assignments.length === 0) {
        throw new Error("Motion bundle has no clips to play.");
      }

      for (const assignment of assignments) {
        loadMotionNuanmbPathForInstance(assignment.instanceId, assignment.path);
      }

      const instanceIds = assignments.map((item) => item.instanceId);
      motionBundleInstanceIdsRef.current = instanceIds;

      const primaryId =
        resolvedActivePreviewInstanceId && instanceIds.includes(resolvedActivePreviewInstanceId)
          ? resolvedActivePreviewInstanceId
          : instanceIds[0]!;
      if (primaryId !== resolvedActivePreviewInstanceId) {
        setActivePreviewInstanceId(primaryId);
      }

      // Shared transport: start all clips together; sampling fills clip asynchronously.
      setMotionByInstanceId((prev) => {
        const next = { ...prev };
        for (const instanceId of instanceIds) {
          const current = next[instanceId] ?? createDefaultMotionState();
          next[instanceId] = {
            ...current,
            frame: 0,
            playing: true,
            loop: true,
            poseEnabled: current.clip !== null,
          };
        }
        return next;
      });
    },
    [
      loadMotionNuanmbPathForInstance,
      modelIdByInstanceIdState,
      resolvedActivePreviewInstanceId,
      setActivePreviewInstanceId,
    ],
  );


  const pickMotionFbxPreview = useCallback(
    async (options?: { fbxPath?: string; animationStackName?: string | null }) => {
      const activeId = resolvedActivePreviewInstanceId;
      if (!activeId) {
        throw new Error("No active preview instance.");
      }
      const activeInstance = previewInstances.find((instance) => instance.id === activeId) ?? null;
      const skelPath = activeInstance?.bundle.skelPath?.trim() ?? "";
      if (!skelPath) {
        throw new Error("Active model needs a NUSKTB to preview motion FBX.");
      }

      let fbxPath = options?.fbxPath?.trim() ?? "";
      if (!fbxPath) {
        const selected = await open({
          directory: false,
          multiple: false,
          defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenMotionFbx, root),
          filters: [{ name: "FBX animation", extensions: ["fbx"] }],
        });
        if (typeof selected !== "string" || !selected.trim()) return;
        rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenMotionFbx, selected, "file");
        fbxPath = selected.trim();
      }

      const currentMotion = motionByInstanceIdRef.current[activeId] ?? createDefaultMotionState();
      const templateNuanmbPath = currentMotion.selectedNuanmbPath;
      let stackName = options?.animationStackName?.trim() || null;

      try {
        if (!stackName) {
          const inspect = await inspectMotionFbx(fbxPath);
          if (inspect.stacks.length > 1) {
            const names = inspect.stacks.map((s) => s.name).join(", ");
            const message = `This FBX has multiple animation stacks. Choose one in the Motion panel: ${names}`;
            toast.message(t("toast.pickAnimStack"), { description: names });
            throw new Error(message);
          }
          stackName = inspect.stacks[0]?.name ?? null;
        }

        const report = await previewMotionFbx({
          fbxPath,
          nusktbPath: skelPath,
          templateNuanmbPath,
          animationStackName: stackName,
          rigBindingPolicy: "exactHierarchy",
        });
        loadMotionNuanmbPath(report.outputPath);
        toast.success(t("toast.fbxPreviewLoaded"), {
          description: t("toast.fbxPreviewSummary", {
            action: report.actionName,
            frames: report.frameCount,
            bones: report.matchedBones.length,
          }),
        });
        if (report.warnings.length > 0) {
          toast.message(t("toast.fbxPreviewWarnings"), {
            description: report.warnings.slice(0, 3).join("\n"),
          });
        }
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        if (!message.includes("multiple animation stacks")) {
          toast.error(t("toast.fbxPreviewFailed"), { description: message });
        }
        throw error instanceof Error ? error : new Error(message);
      }
    },
    [loadMotionNuanmbPath, previewInstances, resolvedActivePreviewInstanceId, root],
  );

  const pickMotionFolder = useCallback(async () => {
    const activeId = resolvedActivePreviewInstanceId;
    if (!activeId) {
      throw new Error("No active preview instance.");
    }
    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenMotionFolder, root),
    });
    if (typeof selected !== "string") return;
    rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenMotionFolder, selected, "directory");

    // GVS has its own container manifest; only EXVS2 uses the FHM2D motion inventory.
    try {
      if (assetSource.type !== "exvs2") throw new Error("Use GVS member motion listing");
      const {
        inspectMotionFolder,
        inferMotionFolderStructurePath,
      } = await import("@/services/motionFolder/motionFolderService");
      const { buildMotionPlayPlanFromNode } = await import("./attachmentTemplateService");
      const structurePath = inferMotionFolderStructurePath(selected);
      const inventory = await inspectMotionFolder(selected, structurePath);
      const multiFolders = inventory.folders.filter(
        (folder) =>
          folder.children.filter((child) => child.kind === "item").length >= 2 &&
          folder.children.some(
            (child) => child.kind === "item" && child.unk2 && child.unk2 !== "00000000",
          ),
      );
      if (multiFolders.length > 0) {
        const folder = multiFolders[0]!;
        const plan = buildMotionPlayPlanFromNode({
          kind: "folder",
          unk1: folder.unk1,
          children: folder.children
            .filter((child): child is typeof child & { kind: "item" } => child.kind === "item")
            .map((child) => ({
              kind: "item" as const,
              unk1: child.unk1,
              unk2: child.unk2,
              name: child.name,
              filePath: child.filePath,
            })),
        });
        const required =
          plan.kind === "bundle" ? plan.clips.map((clip) => clip.modelId) : [];
        const bound = new Set(Object.values(modelIdByInstanceIdState));
        const missing = required.filter((id) => !bound.has(id));
        if (missing.length === 0 && plan.kind === "bundle") {
          await playMotionBundle(plan);
          toast.success(t("toast.motionBundlePlaying"), {
            description: t("toast.motionBundleSummary", {
              actionId: plan.actionId,
              count: plan.clips.length,
            }),
          });
          return;
        }
        if (missing.length > 0) {
          toast.message(t("toast.motionMultiModel"), {
            description: t("toast.motionMultiModelHelp", { ids: missing.join(", ") }),
          });
        }
      }
      const listedFromStructure = inventory.items.map((item) => item.filePath).filter(Boolean);
      if (listedFromStructure.length > 0) {
        setSelectionOutlineEnabled(false);
        motionBundleInstanceIdsRef.current = null;
        setMotionByInstanceId((prev) => ({
          ...prev,
          [activeId]: {
            ...(prev[activeId] ?? createDefaultMotionState()),
            nuanmbPaths: listedFromStructure,
            selectedNuanmbPath: listedFromStructure[0] ?? null,
            poseEnabled: false,
            frame: 0,
            playing: false,
            clip: null,
            sample: null,
            sampleError: null,
            attemptedManifestPath: null,
            attemptedClipKey: null,
          },
        }));
        return;
      }
    } catch {
      // Fall through to flat nuanmb listing when structure is absent or unreadable.
    }

    const listed = await invoke<string[]>("ssbh_list_nuanmb_under_tree", { rootPath: selected });
    if (listed.length === 0) {
      const msg = "No .nuanmb files under the selected folder.";
      toast.error(msg);
      throw new Error(msg);
    }
    setSelectionOutlineEnabled(false);
    motionBundleInstanceIdsRef.current = null;
    setMotionByInstanceId((prev) => ({
      ...prev,
      [activeId]: {
        ...(prev[activeId] ?? createDefaultMotionState()),
        nuanmbPaths: listed,
        selectedNuanmbPath: listed[0] ?? null,
        poseEnabled: false,
        frame: 0,
        playing: false,
        clip: null,
        sample: null,
        sampleError: null,
        attemptedManifestPath: null,
        attemptedClipKey: null,
      },
    }));
  }, [modelIdByInstanceIdState, playMotionBundle, resolvedActivePreviewInstanceId, root]);

  const buildInstancesFromBundles = useCallback(async (bundles: SsbhModelPreviewBundle[], startSlotIndex: number) => {
    const instances: SsbhModelPreviewInstance[] = [];
    const allDraws: BuiltMeshDraw[] = [];
    const collectedWarnings: string[] = [];
    const templateDrawsByBundle = new Map<SsbhModelPreviewBundle, BuiltMeshDraw[]>();
    for (let index = 0; index < bundles.length; index++) {
      const b = bundles[index]!;
      const id = previewInstanceIdFromModlPath(b.modlPath, startSlotIndex + index);
      const label = fileBasename(b.modlPath).replace(/\.numdlb$/i, "") || "model";
      let created = templateDrawsByBundle.get(b);
      if (created) {
        created = cloneBuiltMeshDrawsForInstance(created, id, label);
      } else {
        const skelJson = b.skel ? (b.skel as SkelDataJson) : null;
        // Attach binary geometry (typed-array views) before building draws.
        await hydrateBundleGeometry(b);
        try {
          created = buildDrawListFromBundle(
            b.modl as ModlDataJson,
            b.mesh as MeshDataJson,
            skelJson,
            { drawKeyPrefix: id, instanceLabel: label },
          );
        } catch (e) {
          throw new Error(`Failed to build mesh draws for ${b.modlPath}: ${String(e)}`);
        }
        templateDrawsByBundle.set(b, created);
        if (b.warnings.length) collectedWarnings.push(...b.warnings);
      }
      instances.push({ id, modlPath: b.modlPath, displayLabel: label, bundle: b });
      allDraws.push(...created);
    }
    if (collectedWarnings.length > 0) {
      const preview = collectedWarnings.slice(0, 4).join("\n");
      const more =
        collectedWarnings.length > 4 ? t("toast.noticesMore", { count: collectedWarnings.length - 4 }) : "";
      toast.message(t("toast.modelNotices"), {
        description: preview + more,
      });
    }
    return { instances, draws: allDraws };
  }, [t]);

  const buildInstancesFromPaths = useCallback(async (paths: string[], startSlotIndex: number) => {
    const uniquePaths = [...new Map(paths.map((path) => [path.toLowerCase(), path])).values()];
    const bundleByPath = new Map<string, SsbhModelPreviewBundle>();
    for (let offset = 0; offset < uniquePaths.length; offset += INSTANCE_LOAD_CONCURRENCY) {
      const chunk = uniquePaths.slice(offset, offset + INSTANCE_LOAD_CONCURRENCY);
      const loaded = await Promise.all(
        chunk.map((p) =>
          loadTypedPreviewBundle(assetSource, normalizeScenePathStrict(p.trim())),
        ),
      );
      loaded.forEach((bundle, index) => {
        bundleByPath.set(chunk[index]!.toLowerCase(), bundle);
      });
    }
    const bundles = paths.map((path) => bundleByPath.get(path.toLowerCase())!);
    return buildInstancesFromBundles(bundles, startSlotIndex);
  }, [assetSource, buildInstancesFromBundles]);

  const loadInstancesFromPaths = useCallback(
    async (paths: string[], options?: { generation?: number }) => {
      const gen = options?.generation ?? bumpLoadGeneration();
      const oldMemorySessionIds = collectMemorySessionIdsFromBundles(
        previewInstances.map((instance) => instance.bundle),
      );
      const loaded = await buildInstancesFromPaths(paths, 0);
      if (gen !== loadGenerationRef.current) {
        disposeLoadedDraws(loaded.draws);
        return [];
      }
      await syncPreviewCollectionReplace(loaded.instances);
      if (gen !== loadGenerationRef.current) {
        disposeLoadedDraws(loaded.draws);
        return [];
      }
      startTransition(() => {
        setDraws(loaded.draws);
        setPreviewInstances(loaded.instances);
        setVisibleKeys(new Set(loaded.draws.map((draw) => draw.key)));
        setDrawError(null);
      });
      const nextMemorySessionIds = collectMemorySessionIdsFromBundles(
        loaded.instances.map((instance) => instance.bundle),
      );
      const disposeIds = oldMemorySessionIds.filter(
        (sessionId) => !nextMemorySessionIds.includes(sessionId),
      );
      clearMemoryWorkspaceIfDisposed(disposeIds);
      void disposeMemorySessions(disposeIds);
      return loaded.instances;
    },
    [
      buildInstancesFromPaths,
      bumpLoadGeneration,
      clearMemoryWorkspaceIfDisposed,
      disposeLoadedDraws,
      disposeMemorySessions,
      previewInstances,
      startTransition,
      syncPreviewCollectionReplace,
    ],
  );

  const loadMemoryPreviewBundles = useCallback(
    (bundles: SsbhModelPreviewBundle[]) => {
      const oldMemorySessionIds = collectMemorySessionIdsFromBundles(
        previewInstances.map((instance) => instance.bundle),
      );
      const nextMemorySessionIds = collectMemorySessionIdsFromBundles(bundles);
      setLoading(true);
      void buildInstancesFromBundles(bundles, 0)
        .then(async (loaded) => {
          await syncPreviewCollectionReplace(loaded.instances);
          startTransition(() => {
            setDraws((prev) => {
              disposeDrawGeometries(prev);
              return loaded.draws;
            });
            setPreviewInstances(loaded.instances);
            setDrawError(null);
            setLoadError(null);
          });
          setModelLoadNonce((n) => n + 1);
          const disposeIds = oldMemorySessionIds.filter(
            (sessionId) => !nextMemorySessionIds.includes(sessionId),
          );
          clearMemoryWorkspaceIfDisposed(disposeIds);
          void disposeMemorySessions(disposeIds);
        })
        .catch((e) => {
          const msg = String(e);
          setLoadError(msg);
          toast.error(msg);
        })
        .finally(() => {
          setLoading(false);
        });
    },
    [
      buildInstancesFromBundles,
      clearMemoryWorkspaceIfDisposed,
      disposeMemorySessions,
      previewInstances,
      startTransition,
      syncPreviewCollectionReplace,
    ],
  );

  const appendMemoryPreviewBundles = useCallback(
    (bundles: SsbhModelPreviewBundle[]) => {
      setLoading(true);
      void buildInstancesFromBundles(bundles, previewInstances.length)
        .then(async (loaded) => {
          await syncPreviewCollectionAppend(loaded.instances);
          startTransition(() => {
            setDraws((prev) => [...prev, ...loaded.draws]);
            setPreviewInstances((prev) => [...prev, ...loaded.instances]);
            setVisibleKeys((prev) => {
              const next = new Set(prev);
              for (const draw of loaded.draws) {
                next.add(draw.key);
              }
              return next;
            });
            setDrawError(null);
            setLoadError(null);
          });
          setModelLoadNonce((n) => n + 1);
        })
        .catch((e) => {
          const msg = String(e);
          setLoadError(msg);
          toast.error(msg);
        })
        .finally(() => {
          setLoading(false);
        });
    },
    [buildInstancesFromBundles, previewInstances.length, startTransition, syncPreviewCollectionAppend],
  );

  const skeletonGeometry = useMemo(() => {
    if (!bundle?.skel) return null;
    try {
      return buildSkeletonLineGeometry(bundle.skel as SkelDataJson);
    } catch (e) {
      toast.error(t("toast.skeletonParseFailed", { message: String(e) }));
      return null;
    }
  }, [bundle?.skel]);

  useEffect(() => {
    return () => {
      skeletonGeometry?.dispose();
    };
  }, [skeletonGeometry]);

  useEffect(() => {
    setSelectedBoneIndex(null);
    setBonePoseResetNonce((n) => n + 1);
    setBonePoseHistory({ undoStack: [], redoStack: [], applyNonce: 0, applyData: null });
  }, [activePreviewInstanceId]);

  useEffect(() => {
    const validIds = previewInstances.map((instance) => instance.id);
    if (validIds.length === 0) {
      return;
    }
    void collectionService.removeMissing(validIds)
      .then(applyPreviewCollectionSnapshot)
      .catch(() => undefined);
  }, [collectionService, previewInstances, applyPreviewCollectionSnapshot]);

  useEffect(() => {
    if (previewBusy) {
      return;
    }
    for (const inst of previewInstances) {
      const current = motionByInstanceId[inst.id] ?? createDefaultMotionState();
      const selectedPath = current.selectedNuanmbPath;
      if (!selectedPath) {
        if (
          current.manifest !== null ||
          current.clip !== null ||
          current.sample !== null ||
          current.sampleError !== null ||
          current.attemptedManifestPath !== null ||
          current.attemptedClipKey !== null ||
          current.sampling
        ) {
          setMotionByInstanceId((prev) => ({
            ...prev,
            [inst.id]: {
              ...createDefaultMotionState(),
              loop: prev[inst.id]?.loop ?? true,
              speed: prev[inst.id]?.speed ?? 1,
            },
          }));
        }
        continue;
      }

      if (
        (!current.manifest || current.manifest.filePath !== selectedPath) &&
        current.attemptedManifestPath !== selectedPath
      ) {
        setMotionByInstanceId((prev) => {
          const p = prev[inst.id];
          if (!p || p.selectedNuanmbPath !== selectedPath) return prev;
          return {
            ...prev,
            [inst.id]: {
              ...p,
              attemptedManifestPath: selectedPath,
            },
          };
        });
        void (async () => {
          try {
            const manifest = await cachedMotionResource(
              motionManifestPromiseCache,
              selectedPath,
              () => invoke<NuanmbManifest>("ssbh_nuanmb_manifest", { path: selectedPath }),
            );
            setMotionByInstanceId((prev) => {
              const p = prev[inst.id];
              if (
                !p ||
                p.selectedNuanmbPath !== selectedPath ||
                p.attemptedManifestPath !== selectedPath
              ) {
                return prev;
              }
              return {
                ...prev,
                [inst.id]: { ...p, manifest },
              };
            });
          } catch (e) {
            setMotionByInstanceId((prev) => {
              const p = prev[inst.id];
              if (
                !p ||
                p.selectedNuanmbPath !== selectedPath ||
                p.attemptedManifestPath !== selectedPath
              ) {
                return prev;
              }
              return {
                ...prev,
                [inst.id]: {
                  ...p,
                  manifest: null,
                },
              };
            });
            toast.error(t("toast.motionMetadataUnavailable"), { description: String(e) });
          }
        })();
      }

      const matlPath = inst.bundle.matlPaths[0] ?? null;
      const skelPath = inst.bundle.skelPath;
      if (!skelPath) {
        setMotionByInstanceId((prev) => {
          const p = prev[inst.id];
          if (!p || p.selectedNuanmbPath !== selectedPath) return prev;
          const message = "Active instance has no skeleton path for motion sampling.";
          if (
            !p.poseEnabled &&
            !p.playing &&
            p.clip === null &&
            p.sample === null &&
            p.attemptedClipKey === null &&
            p.sampleError === message
          ) {
            return prev;
          }
          return {
            ...prev,
            [inst.id]: {
              ...p,
              poseEnabled: false,
              playing: false,
              clip: null,
              sample: null,
              attemptedClipKey: null,
              sampleError: message,
            },
          };
        });
        continue;
      }

      const loadKey = `${skelPath}\n${selectedPath}\n${matlPath ?? ""}\n${current.reloadNonce}`;
      if (
        !shouldStartMotionClipLoad({
          loadKey,
          attemptedLoadKey: current.attemptedClipKey,
          hasClip: current.clip !== null,
          sampling: current.sampling,
          sampleError: current.sampleError,
        })
      ) {
        continue;
      }
      setMotionByInstanceId((prev) => {
        const p = prev[inst.id];
        if (!p || p.selectedNuanmbPath !== selectedPath) return prev;
        return {
          ...prev,
          [inst.id]: {
            ...p,
            sampling: true,
            sampleError: null,
            attemptedClipKey: loadKey,
          },
        };
      });
      void (async () => {
        try {
          const clip = await cachedMotionResource(
            motionClipPromiseCache,
            loadKey,
            () => invoke<MotionClip>("ssbh_load_motion_clip", {
              request: {
                skelPath,
                nuanmbPath: selectedPath,
                matlPath,
              },
            }),
          );
          const autoplay = workspaceAutoplayByInstanceRef.current.get(inst.id) === selectedPath;
          if (autoplay) workspaceAutoplayByInstanceRef.current.delete(inst.id);
          setMotionByInstanceId((prev) => {
            const p = prev[inst.id];
            if (
              !p ||
              p.selectedNuanmbPath !== selectedPath ||
              p.attemptedClipKey !== loadKey
            ) {
              return prev;
            }
            return {
              ...prev,
              [inst.id]: {
                ...p,
                poseEnabled: true,
                playing: autoplay ? true : p.playing,
                clip,
                sample:
                  clip.frames.length > 0
                    ? {
                        frame: p.frame,
                        finalFrameIndex: clip.finalFrameIndex,
                        ...sampleMotionClipFrame(clip, p.frame, p.loop),
                        elapsedMs: 0,
                      }
                    : null,
                sampling: false,
              },
            };
          });
        } catch (e) {
          const message = String(e);
          if (workspaceAutoplayByInstanceRef.current.get(inst.id) === selectedPath) workspaceAutoplayByInstanceRef.current.delete(inst.id);
          setMotionByInstanceId((prev) => {
            const p = prev[inst.id];
            if (
              !p ||
              p.selectedNuanmbPath !== selectedPath ||
              p.attemptedClipKey !== loadKey
            ) {
              return prev;
            }
            return {
              ...prev,
              [inst.id]: {
                ...p,
                poseEnabled: false,
                playing: false,
                clip: null,
                sample: null,
                sampling: false,
                sampleError: message,
              },
            };
          });
          toast.error(t("toast.motionCannotPlay"), { description: message });
        }
      })();
    }
  }, [previewInstances, motionByInstanceId, previewBusy]);

  const activeMotionState = useMemo(() => {
    if (!resolvedActivePreviewInstanceId) {
      return createDefaultMotionState();
    }
    return motionByInstanceId[resolvedActivePreviewInstanceId] ?? createDefaultMotionState();
  }, [motionByInstanceId, resolvedActivePreviewInstanceId]);

  const motionNuanmbPaths = useMemo(() => assetSource.type === "gvs"
    ? [...new Map([...workspaceMotionPaths, ...activeMotionState.nuanmbPaths].map((path) => [path.replace(/\\/g, "/").toLowerCase(), path])).values()]
    : activeMotionState.nuanmbPaths, [assetSource.type, workspaceMotionPaths, activeMotionState.nuanmbPaths]);
  const motionSelectedNuanmbPath = activeMotionState.selectedNuanmbPath;
  const motionManifest = activeMotionState.manifest;
  const motionPlaying = activeMotionState.playing;
  const motionLoop = activeMotionState.loop;
  const motionSpeed = activeMotionState.speed;
  const motionFrame = activeMotionState.frame;
  const motionClip = activeMotionState.clip;
  const motionSample = useMemo<MotionSample | null>(() => {
    if (!motionClip) {
      return null;
    }
    const frameSample = sampleMotionClipFrame(motionClip, motionFrame, motionLoop);
    return {
      frame: motionFrame,
      finalFrameIndex: motionClip.finalFrameIndex,
      boneLocals: frameSample.boneLocals,
      visibility: frameSample.visibility,
      materialTracks: frameSample.materialTracks,
      camera: frameSample.camera,
      lighting: frameSample.lighting,
      elapsedMs: 0,
    };
  }, [motionClip, motionFrame, motionLoop]);
  const motionSampling = activeMotionState.sampling;
  const motionSampleError = activeMotionState.sampleError;

  const setMotionSelectedNuanmbPath = useCallback((path: string | null) => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    runWorkspaceSelection(() => {
    if (activePreviewInstanceIdRef.current !== instanceId) return;
    workspaceAutoplayByInstanceRef.current.delete(instanceId);
    setMotionByInstanceId((prev) => {
      const current = prev[instanceId] ?? createDefaultMotionState();
      return {
        ...prev,
        [instanceId]: {
          ...current,
          selectedNuanmbPath: path,
          poseEnabled: false,
          frame: 0,
          playing: false,
          clip: null,
          sample: null,
          manifest: null,
          sampleError: null,
          attemptedManifestPath: null,
          attemptedClipKey: null,
        },
      };
    });
    });
  }, [resolvedActivePreviewInstanceId, runWorkspaceSelection]);

  const registerMotionNuanmbPathForActiveInstance = useCallback((path: string) => {
    const selectedPath = path.trim();
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId || !selectedPath) return;
    setMotionByInstanceId((prev) => {
      const current = prev[instanceId] ?? createDefaultMotionState();
      return {
        ...prev,
        [instanceId]: {
          ...current,
          nuanmbPaths: registerMotionNuanmbPath(current.nuanmbPaths, selectedPath),
          selectedNuanmbPath: selectedPath,
          poseEnabled: false,
          frame: 0,
          playing: false,
          clip: null,
          sample: null,
          manifest: null,
          sampleError: null,
          attemptedManifestPath: null,
          attemptedClipKey: null,
        },
      };
    });
  }, [resolvedActivePreviewInstanceId]);

  const setMotionPlaying = useCallback((v: boolean) => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    setMotionPlayingForInstance(instanceId, v);
  }, [resolvedActivePreviewInstanceId, setMotionPlayingForInstance]);

  const setMotionLoop = useCallback((v: boolean) => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    setMotionByInstanceId((prev) => {
      const peers = motionBundleInstanceIdsRef.current;
      const targets =
        peers && peers.includes(instanceId) ? peers : [instanceId];
      const next = { ...prev };
      for (const id of targets) {
        const current = next[id] ?? createDefaultMotionState();
        next[id] = { ...current, loop: v };
      }
      return next;
    });
  }, [resolvedActivePreviewInstanceId]);

  const setMotionSpeed = useCallback((v: number) => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    setMotionByInstanceId((prev) => {
      const peers = motionBundleInstanceIdsRef.current;
      const targets =
        peers && peers.includes(instanceId) ? peers : [instanceId];
      const next = { ...prev };
      for (const id of targets) {
        const current = next[id] ?? createDefaultMotionState();
        next[id] = { ...current, speed: v };
      }
      return next;
    });
  }, [resolvedActivePreviewInstanceId]);

  const setMotionFrame = useCallback(
    (v: number) => {
      const instanceId = resolvedActivePreviewInstanceId;
      if (!instanceId) return;
      setMotionFrameForInstance(instanceId, v);
      const peers = motionBundleInstanceIdsRef.current;
      if (peers && peers.includes(instanceId)) {
        for (const peerId of peers) {
          if (peerId !== instanceId) {
            setMotionFrameForInstance(peerId, v);
          }
        }
      }
    },
    [resolvedActivePreviewInstanceId, setMotionFrameForInstance],
  );

  const reloadMotionClip = useCallback(() => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    reloadMotionClipForInstance(instanceId);
  }, [resolvedActivePreviewInstanceId, reloadMotionClipForInstance]);

  const resetMotionPose = useCallback(() => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    resetMotionPoseForInstance(instanceId);
  }, [resolvedActivePreviewInstanceId, resetMotionPoseForInstance]);

  const clearMotion = useCallback(() => {
    const instanceId = resolvedActivePreviewInstanceId;
    if (!instanceId) return;
    runWorkspaceSelection(() => {
      if (activePreviewInstanceIdRef.current !== instanceId) return;
      workspaceAutoplayByInstanceRef.current.delete(instanceId);
      clearMotionForInstance(instanceId);
    });
  }, [clearMotionForInstance, resolvedActivePreviewInstanceId, runWorkspaceSelection]);

  const motionStatesByInstanceId = useMemo<ReadonlyMap<string, PreviewInstanceMotionState>>(() => {
    const map = new Map<string, PreviewInstanceMotionState>();
    for (const inst of previewInstances) {
      const current = motionByInstanceId[inst.id] ?? createDefaultMotionState();
      map.set(inst.id, {
        nuanmbPaths: assetSource.type === "gvs"
          ? [...new Map([...workspaceMotionPaths, ...current.nuanmbPaths].map((path) => [path.replace(/\\/g, "/").toLowerCase(), path])).values()]
          : current.nuanmbPaths,
        selectedNuanmbPath: current.selectedNuanmbPath,
        manifest: current.manifest,
        poseEnabled: current.poseEnabled,
        playing: current.playing,
        loop: current.loop,
        speed: current.speed,
        frame: current.frame,
        clip: current.clip,
        sample:
          current.clip && current.clip.frames.length > 0
            ? {
                frame: current.frame,
                finalFrameIndex: current.clip.finalFrameIndex,
                ...(motionRootLocked && inst.id === resolvedActivePreviewInstanceId
                  ? pinPreviewRoot(sampleMotionClipFrame(current.clip, current.frame, current.loop), current.clip, inst.bundle.skel)
                  : sampleMotionClipFrame(current.clip, current.frame, current.loop)),
                elapsedMs: 0,
              }
            : null,
        sampling: current.sampling,
        sampleError: current.sampleError,
      });
    }
    return map;
  }, [motionByInstanceId, previewInstances, assetSource.type, workspaceMotionPaths, motionRootLocked, resolvedActivePreviewInstanceId]);

  useEffect(() => {
    setVisibleKeys((prev) => {
      if (prev.size === 0) {
        return new Set(draws.map((d) => d.key));
      }
      const next = new Set<string>();
      const drawKeySet = new Set(draws.map((d) => d.key));
      for (const key of prev) {
        if (drawKeySet.has(key)) next.add(key);
      }
      return next.size > 0 ? next : new Set(draws.map((d) => d.key));
    });
    setSelectedDebugDrawKey((prev) => {
      const activeId = previewControlScope === "single" ? activePreviewInstanceId : null;
      const scoped = draws.filter(
        (d) =>
          !activeId ||
          d.previewInstanceId === activeId ||
          (!d.previewInstanceId && previewInstances.length <= 1),
      );
      if (!scoped.length) return null;
      if (prev && scoped.some((d) => d.key === prev)) return prev;
      return scoped[0]?.key ?? null;
    });
  }, [draws, activePreviewInstanceId, previewControlScope, previewInstances.length]);

  useEffect(() => {
    if (previewInstances.length === 0 || draws.length === 0) {
      setTextureDataMap(new Map());
      setDrawMaterialBindingsByDrawKey(new Map());
      setTextureDecodeProgressBatched(null);
      return;
    }
    const decodeGen = ++textureDecodeGenerationRef.current;
    let cancelled = false;

    const isDecodeStale = () =>
      cancelled || decodeGen !== textureDecodeGenerationRef.current;

    const instanceById = new Map(previewInstances.map((inst) => [inst.id, inst] as const));
    const materialCtxByInstanceId = new Map<string, PreviewInstanceMaterialContext>();
    for (const inst of previewInstances) {
      materialCtxByInstanceId.set(inst.id, {
        lookup: buildMatlLookup(inst.bundle.matl as MatlDataJson | null),
        refMap: buildTextureRefToPathMap(inst.bundle),
      });
    }
    const fallbackCtx: PreviewInstanceMaterialContext | null =
      previewInstances.length > 0
        ? {
            lookup: buildMatlLookup(previewInstances[0]!.bundle.matl as MatlDataJson | null),
            refMap: buildTextureRefToPathMap(previewInstances[0]!.bundle),
          }
        : null;
    const pathSlotCounts = new Map<string, number>();
    const pathSourceByPath = new Map<string, PreviewTextureSource>();
    // Bindings carry the resolved texture paths + sampling; the canvas uploads the
    // decoded pixels (textureDataMap, keyed by path) through SceneTexturePool.
    const nextBindings = new Map<string, ResolvedMaterialBinding>();
    for (const d of draws) {
      const inst =
        (d.previewInstanceId ? instanceById.get(d.previewInstanceId) : null) ??
        (previewInstances[0] ?? null);
      const ctx =
        (inst ? materialCtxByInstanceId.get(inst.id) : null) ??
        fallbackCtx;
      if (!ctx) {
        continue;
      }
      nextBindings.set(d.key, resolveMaterialBinding(d.materialLabel, ctx.lookup, ctx.refMap));
      const paths = resolveMaterialTexturePaths(d.materialLabel, ctx.lookup, ctx.refMap);
      for (const { key } of TEXTURE_PREVIEW_SLOT_META) {
        if (!textureSlotLoadEnabled[key]) continue;
        const field = TEXTURE_SLOT_TO_PATH_FIELD[key];
        const pathVal = paths[field];
        if (!pathVal) continue;
        pathSlotCounts.set(pathVal, (pathSlotCounts.get(pathVal) ?? 0) + 1);
        if (!pathSourceByPath.has(pathVal)) {
          pathSourceByPath.set(pathVal, {
            sourceKind: inst?.bundle.sourceKind ?? "disk",
            sourceSessionId: inst?.bundle.sourceSessionId,
          });
        }
      }
    }
    setDrawMaterialBindingsByDrawKey(nextBindings);

    const totalUniquePaths = pathSlotCounts.size;
    if (totalUniquePaths === 0) {
      setTextureDataMap(new Map());
      setTextureDecodeProgressBatched(null);
      return;
    }

    setTextureDecodeProgressBatched({ done: 0, total: totalUniquePaths, currentLabel: null });

    let dataFlushRafId: number | null = null;

    (async () => {
      const failedTextures: string[] = [];
      const pathToData = new Map<string, NutexbTextureData>();
      const uniquePaths = [...pathSlotCounts.keys()];

      const flushTextureDataToReact = () => {
        if (isDecodeStale()) return;
        setTextureDataMap(new Map(pathToData));
      };

      const scheduleTextureDataFlush = () => {
        if (isDecodeStale() || dataFlushRafId !== null) return;
        dataFlushRafId = requestAnimationFrame(() => {
          dataFlushRafId = null;
          flushTextureDataToReact();
        });
      };

      await new Promise<void>((resolve) => {
        requestAnimationFrame(() => resolve());
      });
      if (isDecodeStale()) {
        return;
      }

      const bumpDoneBy = (n: number) => {
        if (isDecodeStale() || n <= 0) return;
        setTextureDecodeProgressBatched((prev) =>
          prev ? { ...prev, done: prev.done + n } : null,
        );
      };

      const decodeOnePath = async (path: string): Promise<void> => {
        if (isDecodeStale()) return;
        if (!isDecodeStale()) {
          setTextureDecodeProgressBatched((prev) =>
            prev ? { ...prev, currentLabel: `${fileBasename(path)} · decode` } : null,
          );
        }
        try {
          const source = pathSourceByPath.get(path);
          const sourceKind = source?.sourceKind === "memory" ? "memory" : "disk";
          if (sourceKind === "memory" && !source?.sourceSessionId) {
            throw new Error("Memory texture source is missing a session id.");
          }
          const rgba = await decodeSceneNutexbRgba(path, {
            sessionId: source?.sourceSessionId ?? null,
            sourceKind,
            maxDimension: null,
          });
          if (isDecodeStale()) return;
          pathToData.set(path, { kind: "rgba", width: rgba.width, height: rgba.height, rgba: rgba.rgba });
          scheduleTextureDataFlush();
        } catch (e) {
          if (!isDecodeStale()) {
            failedTextures.push(`${path}: ${String(e)}`);
          }
        } finally {
          bumpDoneBy(1);
        }
      };

      if (uniquePaths.length > 0) {
        const queue = [...uniquePaths];
        const workerCount = Math.min(NUTEXB_DECODE_CONCURRENCY, uniquePaths.length);
        const worker = async () => {
          while (!isDecodeStale()) {
            const path = queue.shift();
            if (path === undefined) return;
            await decodeOnePath(path);
          }
        };
        await Promise.all(Array.from({ length: workerCount }, () => worker()));
      }

      if (isDecodeStale()) {
        return;
      }
      if (dataFlushRafId !== null) {
        cancelAnimationFrame(dataFlushRafId);
        dataFlushRafId = null;
      }
      flushTextureDataToReact();
      setTextureDecodeProgressBatched(null);
      if (failedTextures.length > 0) {
        const preview = failedTextures.slice(0, 4).join("\n");
        const more =
          failedTextures.length > 4 ? t("toast.noticesMore", { count: failedTextures.length - 4 }) : "";
        toast.error(t("toast.texturesFailed"), {
          description: preview + more,
        });
      }
    })();

    return () => {
      cancelled = true;
      if (dataFlushRafId !== null) {
        cancelAnimationFrame(dataFlushRafId);
        dataFlushRafId = null;
      }
    };
  }, [previewInstances, draws, textureSlotLoadEnabled]);

  useEffect(() => {
    if (modelLoadNonce === 0 || draws.length === 0) return;
    let inner = 0;
    const outer = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() => setFitRequestId((n) => n + 1));
    });
    return () => {
      cancelAnimationFrame(outer);
      cancelAnimationFrame(inner);
    };
  }, [modelLoadNonce, draws.length]);

  const loadAt = useCallback(
    async (path: string, workspaceCollection = false) => {
      const t = path.trim();
      if (!t) {
        const msg = "Path is empty";
        setLoadError(msg);
        toast.error(msg);
        return;
      }
      const gen = bumpLoadGeneration();
      setLoading(true);
      setLoadError(null);
      try {
        const normalized = normalizeScenePathStrict(t);
        if (!workspaceCollection && isDirectPreviewModelPath(assetSource, normalized)) {
          await loadInstancesFromPaths([normalized], { generation: gen });
        } else {
          const listed = await listTypedPreviewModels(assetSource, normalized);
          if (gen !== loadGenerationRef.current) {
            return;
          }
          if (listed.length === 0) {
            throw new Error("No .numdlb files found under the selected folder.");
          }
          await loadInstancesFromPaths(listed, { generation: gen });
        }
        if (gen !== loadGenerationRef.current) {
          return;
        }
        setRecentModelPaths((prev) => {
          const next = buildNextRecentPaths(prev, normalized);
          if (assetSource.type === "exvs2") writeRecentModelPathsToStorage(next);
          return next;
        });
        setModelLoadNonce((n) => n + 1);
        return true;
      } catch (e) {
        if (gen !== loadGenerationRef.current) {
          return;
        }
        const msg = String(e);
        setLoadError(msg);
        toast.error(msg);
        return false;
      } finally {
        if (gen === loadGenerationRef.current) {
          setLoading(false);
        }
      }
    },
    [assetSource, bumpLoadGeneration, loadInstancesFromPaths],
  );

  const pickFolder = useCallback(async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenModelFolder, root),
    });
    if (typeof selected === "string") {
      rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenModelFolder, selected, "directory");
      await loadAt(selected);
    }
  }, [loadAt, root]);

  const pickNumdlb = useCallback(async () => {
    const selected = await open({
      directory: false,
      multiple: false,
      defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenNumdlb, root),
      filters: [{ name: "NUMDLB", extensions: ["numdlb"] }],
    });
    if (typeof selected === "string") {
      rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenNumdlb, selected, "file");
      await loadAt(selected);
    }
  }, [loadAt, root]);

  const addModelAt = useCallback(
    async (path: string) => {
      const t = path.trim();
      if (!t) {
        throw new Error("Path is empty");
      }
      setLoading(true);
      setLoadError(null);
      try {
        const loaded = await buildInstancesFromPaths([t], previewInstances.length);
        if (loaded.instances.length !== 1) {
          throw new Error("Append model operation returned unexpected instance count.");
        }
        const appendedInstance = loaded.instances[0]!;
        await syncPreviewCollectionAppend(loaded.instances);
        setDraws((prev) => [...prev, ...loaded.draws]);
        setPreviewInstances((prev) => [...prev, appendedInstance]);
        setVisibleKeys((prev) => {
          const next = new Set(prev);
          for (const d of loaded.draws) {
            next.add(d.key);
          }
          return next;
        });
        setRecentModelPaths((prev) => {
          const next = buildNextRecentPaths(prev, t);
          if (assetSource.type === "exvs2") writeRecentModelPathsToStorage(next);
          return next;
        });
        setModelLoadNonce((n) => n + 1);
      } catch (e) {
        const msg = String(e);
        setLoadError(msg);
        toast.error(msg);
      } finally {
        setLoading(false);
      }
    },
    [buildInstancesFromPaths, previewInstances.length, syncPreviewCollectionAppend],
  );

  const pickAddNumdlb = useCallback(async () => {
    const selected = await open({
      directory: false,
      multiple: false,
      defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenNumdlb, root),
      filters: [{ name: "NUMDLB", extensions: ["numdlb"] }],
    });
    if (typeof selected === "string") {
      rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenNumdlb, selected, "file");
      await addModelAt(selected);
    }
  }, [addModelAt, root]);

  const loadModelAt = useCallback(
    async (path: string) => {
      const t = path.trim();
      if (!t) {
        throw new Error("Path is empty");
      }
      await loadAt(t);
    },
    [loadAt],
  );

  const loadWorkspaceAt = useCallback(async (path: string, revision: number) => {
    if (assetSource.type !== "gvs") throw new Error("Workspace collection loading requires a GVS asset source.");
    const normalized = normalizeScenePathStrict(path.trim());
    if (normalized.toLowerCase() !== normalizeScenePathStrict(assetSource.packageDir).toLowerCase()) {
      throw new Error("GVS workspace collection must use its package root.");
    }
    const key = `${normalized.toLowerCase()}\n${revision}`;
    const existing = workspaceLoadRef.current;
    if (existing?.key === key) return existing.task;
    workspaceInspectionRequestRef.current = null;
    const task = loadAt(normalized, true).then((loaded) => {
      if (!loaded && workspaceLoadRef.current?.key === key) workspaceLoadRef.current = null;
    });
    workspaceLoadRef.current = { key, task };
    await task;
  }, [assetSource, loadAt]);

  const loadModelSetAt = useCallback(
    async (paths: readonly string[]): Promise<readonly SsbhModelPreviewInstance[]> => {
      const normalized = paths.map((path) => normalizeScenePathStrict(path.trim()));
      if (normalized.length === 0) {
        throw new Error("At least one .numdlb path is required.");
      }
      if (normalized.some((path) => !/\.numdlb$/i.test(path))) {
        throw new Error("Model set preview accepts only .numdlb paths.");
      }

      const gen = bumpLoadGeneration();
      setLoading(true);
      setLoadError(null);
      try {
        const instances = await loadInstancesFromPaths(normalized, { generation: gen });
        if (gen !== loadGenerationRef.current) {
          return [];
        }
        setRecentModelPaths((prev) => {
          let next = prev;
          for (const path of normalized) {
            next = buildNextRecentPaths(next, path);
          }
          if (assetSource.type === "exvs2") writeRecentModelPathsToStorage(next);
          return next;
        });
        setModelLoadNonce((nonce) => nonce + 1);
        return instances;
      } catch (error) {
        if (gen === loadGenerationRef.current) {
          const message = error instanceof Error ? error.message : String(error);
          setLoadError(message);
          toast.error(message);
        }
        throw error;
      } finally {
        if (gen === loadGenerationRef.current) {
          setLoading(false);
        }
      }
    },
    [bumpLoadGeneration, loadInstancesFromPaths],
  );

  const requestCameraFit = useCallback(() => {
    setFitRequestId((r) => r + 1);
  }, []);

  const setPreviewMaterialProfile = useCallback((instanceId: string, profileId: string) => {
    setMaterialProfileIdByInstanceId((prev) => ({ ...prev, [instanceId]: profileId }));
    setPreviewInstances((prev) =>
      prev.map((inst) => {
        if (inst.id !== instanceId) {
          return inst;
        }
        const nextBundle = applyMatlPreviewProfileToBundle(inst.bundle, profileId);
        if (!nextBundle) {
          return inst;
        }
        return { ...inst, bundle: nextBundle };
      }),
    );
  }, []);

  const clearScene = useCallback(() => {
    if (loading) {
      throw new Error("Cannot clear the scene while loading or decoding textures.");
    }
    const decoding =
      textureDecodeProgress !== null &&
      textureDecodeProgress.done < textureDecodeProgress.total;
    if (decoding) {
      throw new Error("Cannot clear the scene while loading or decoding textures.");
    }
    const memorySessionIds = collectMemorySessionIdsFromBundles(
      previewInstances.map((instance) => instance.bundle),
    );
    setDraws((prev) => {
      disposeDrawGeometries(prev);
      return [];
    });
    setPreviewInstances([]);
    setMaterialProfileIdByInstanceId({});
    applyPreviewCollectionSnapshot(createEmptyPreviewCollectionSnapshot());
    setActivePreviewInstanceId(null);
    setSelectionOutlineEnabled(false);
    setHiddenPreviewInstanceIds(new Set());
    setLoadError(null);
    setDrawError(null);
    clearAllMotion();
    clearMemoryWorkspaceIfDisposed(memorySessionIds);
    void disposeMemorySessions(memorySessionIds);
  }, [
    loading,
    textureDecodeProgress,
    clearAllMotion,
    clearMemoryWorkspaceIfDisposed,
    disposeMemorySessions,
    previewInstances,
    applyPreviewCollectionSnapshot,
  ]);

  const reloadCurrentModel = useCallback(async () => {
    if (previewInstances.length === 0) {
      throw new Error("No model loaded to reload.");
    }
    if (previewInstances.some((inst) => inst.bundle.sourceKind !== "disk")) {
      throw new Error("Reload is available only for disk-backed preview models.");
    }
    const paths = previewInstances.map((i) => i.modlPath);
    const gen = bumpLoadGeneration();
    setLoading(true);
    setLoadError(null);
    try {
      await loadInstancesFromPaths(paths, { generation: gen });
      if (gen !== loadGenerationRef.current) {
        return;
      }
      setModelLoadNonce((n) => n + 1);
    } catch (e) {
      if (gen !== loadGenerationRef.current) {
        return;
      }
      const msg = String(e);
      setLoadError(msg);
      toast.error(msg);
    } finally {
      if (gen === loadGenerationRef.current) {
        setLoading(false);
      }
    }
  }, [previewInstances, bumpLoadGeneration, loadInstancesFromPaths]);

  const resetDisplaySettingsToDefaults = useCallback(() => {
    setWireframe(false);
    setShowSkeleton(false);
    setShowGrid(true);
    setShowAxesGizmo(true);
    setShowStats(false);
    setBackground(DEFAULT_PREVIEW_3D_BACKGROUND);
    applyLightingPreset(defaultLightingPreset);
    setNormalMapEnabled(true);
    setMaterialDebugViewMode("full");
    setTextureFlipY(false);
    setUvFlipU(false);
    setUvFlipV(false);
    setPreviewRenderStyle(defaultPreviewRenderStyle);
    setTextureSlotLoadEnabledState(createDefaultTextureSlotLoadEnabled());
    setSelectedBoneIndex(null);
    setBoneTransformMode("translate");
    setBonePoseHistory({ undoStack: [], redoStack: [], applyNonce: 0, applyData: null });
    setFitRequestId((r) => r + 1);
    clearAllMotion();
  }, [applyLightingPreset, clearAllMotion, defaultLightingPreset, defaultPreviewRenderStyle]);

  const clearRecentModelPaths = useCallback(() => {
    if (assetSource.type === "exvs2") writeRecentModelPathsToStorage([]);
    setRecentModelPaths([]);
  }, []);

  const removeRecentModelPath = useCallback((path: string) => {
    setRecentModelPaths((prev) => {
      const next = prev.filter((p) => p !== path);
      if (assetSource.type === "exvs2") writeRecentModelPathsToStorage(next);
      return next;
    });
  }, []);

  const exportSceneConfig = useCallback(async () => {
    if (previewInstances.some((inst) => inst.bundle.sourceKind !== "disk")) {
      throw new Error("Scene export does not support in-memory preview models.");
    }
    const defaultDir = getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenModelFolder, root);
    const defaultPath = defaultDir ? `${defaultDir.replace(/[/\\]+$/, "")}\\scene-config.json` : "scene-config.json";
    const outputPath = await save({
      title: t("dialogs.exportSceneConfig"),
      defaultPath,
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (typeof outputPath !== "string" || !outputPath.trim()) {
      return;
    }
    const config: TestEditorSceneConfig = {
      schemaVersion: TEST_EDITOR_SCENE_CONFIG_VERSION,
      workspaceRoot: normalizeScenePath(root),
      instances: buildSceneConfigInstanceEntries(previewInstances, hiddenPreviewInstanceIds),
      activePreviewInstanceId: resolvedActivePreviewInstanceId,
      previewViewMode,
      previewControlScope,
      visibleKeys: Array.from(visibleKeys),
      renderSettings: {
        wireframe,
        showSkeleton,
        showGrid,
        showAxesGizmo,
        showStats,
        background,
        ambientIntensity,
        directionalIntensity,
        directionalX,
        directionalY,
        directionalZ,
        normalMapEnabled,
        materialDebugViewMode,
        textureFlipY,
        uvFlipU,
        uvFlipV,
        textureSlotLoadEnabled: { ...textureSlotLoadEnabled },
        previewRenderStyle,
      },
      motion: {
        applyCamera: motionApplyCamera,
        applyLighting: motionApplyLighting,
        forceVisibleDuringPlayback: motionForceVisibleDuringPlayback,
        byInstanceId: Object.fromEntries(
          previewInstances.map((inst) => {
            const state = motionByInstanceId[inst.id] ?? createDefaultMotionState();
            return [
              inst.id,
              {
                nuanmbPaths: state.nuanmbPaths
                  .map((p) => normalizeScenePath(p))
                  .filter((p): p is string => Boolean(p)),
                selectedNuanmbPath: normalizeScenePath(state.selectedNuanmbPath),
                playing: state.playing,
                loop: state.loop,
                speed: state.speed,
                frame: state.frame,
              },
            ] as const;
          }),
        ),
      },
      attachments: [...modelAttachments],
      autoLoadAfterConvertToSsbh,
    };
    await writeTextFile(outputPath, JSON.stringify(config, null, 2));
    rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenModelFolder, outputPath, "file");
    toast.success(t("toast.sceneExported"), { description: outputPath });
  }, [
    root,
    previewInstances,
    hiddenPreviewInstanceIds,
    resolvedActivePreviewInstanceId,
    previewViewMode,
    previewControlScope,
    visibleKeys,
    wireframe,
    showSkeleton,
    showGrid,
    showAxesGizmo,
    showStats,
    background,
    ambientIntensity,
    directionalIntensity,
    directionalX,
    directionalY,
    directionalZ,
    normalMapEnabled,
    materialDebugViewMode,
    textureFlipY,
    uvFlipU,
    uvFlipV,
    textureSlotLoadEnabled,
    previewRenderStyle,
    motionApplyCamera,
    motionApplyLighting,
    motionForceVisibleDuringPlayback,
    motionByInstanceId,
    modelAttachments,
    autoLoadAfterConvertToSsbh,
  ]);

  const importSceneConfig = useCallback(async () => {
    const selected = await open({
      directory: false,
      multiple: false,
      defaultPath: getDialogDefaultPath(DialogLastPathKey.ssbhPreviewOpenModelFolder, root),
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    if (typeof selected !== "string" || !selected.trim()) {
      return;
    }
    const selectedPath = selected.trim();
    rememberDialogSelection(DialogLastPathKey.ssbhPreviewOpenModelFolder, selectedPath, "file");
    const rawText = await readTextFile(selectedPath);
    const parsed: unknown = JSON.parse(rawText);
    ensureSceneConfigSchema(parsed);
    const config = parsed as TestEditorSceneConfig;
    const modelPaths = config.instances
      .map((inst) => normalizeScenePath(inst.modlPath))
      .filter((p): p is string => Boolean(p));
    if (modelPaths.length !== config.instances.length) {
      throw new Error("Scene config includes an empty model path.");
    }
    const loadedInstances = await loadInstancesFromPaths(modelPaths);
    const idMap = new Map<string, string>();
    for (let i = 0; i < config.instances.length; i++) {
      const source = config.instances[i];
      const loaded = loadedInstances[i];
      if (!source || !loaded) {
        throw new Error("Instance count mismatch while loading scene config.");
      }
      idMap.set(source.instanceId, loaded.id);
    }
    const mappedHidden = new Set<string>();
    for (const entry of config.instances) {
      const nextId = idMap.get(entry.instanceId);
      if (!nextId) {
        throw new Error(`Missing mapped instance id for ${entry.instanceId}`);
      }
      if (entry.hidden) {
        mappedHidden.add(nextId);
      }
    }
    await collectionService.view(config.previewViewMode).then(applyPreviewCollectionSnapshot);
    await collectionService.control(config.previewControlScope).then(applyPreviewCollectionSnapshot);
    const mappedActiveId = config.activePreviewInstanceId
      ? (idMap.get(config.activePreviewInstanceId) ?? loadedInstances[0]?.id ?? null)
      : null;
    if (mappedActiveId) {
      await collectionService.active(mappedActiveId).then(applyPreviewCollectionSnapshot);
    } else {
      await collectionService.clearActive().then(applyPreviewCollectionSnapshot);
    }
    for (const hiddenId of mappedHidden) {
      await collectionService.visibility(hiddenId).then(applyPreviewCollectionSnapshot);
    }
    setVisibleKeys(new Set(config.visibleKeys));
    setWireframe(config.renderSettings.wireframe);
    setShowSkeleton(config.renderSettings.showSkeleton);
    setShowGrid(config.renderSettings.showGrid);
    setShowAxesGizmo(config.renderSettings.showAxesGizmo);
    setShowStats(config.renderSettings.showStats);
    setBackground(config.renderSettings.background);
    setAmbientIntensity(config.renderSettings.ambientIntensity);
    setDirectionalIntensity(config.renderSettings.directionalIntensity);
    setDirectionalX(config.renderSettings.directionalX);
    setDirectionalY(config.renderSettings.directionalY);
    setDirectionalZ(config.renderSettings.directionalZ);
    setNormalMapEnabled(config.renderSettings.normalMapEnabled);
    setMaterialDebugViewMode(config.renderSettings.materialDebugViewMode);
    setTextureFlipY(config.renderSettings.textureFlipY);
    setUvFlipU(config.renderSettings.uvFlipU);
    setUvFlipV(config.renderSettings.uvFlipV);
    setTextureSlotLoadEnabledState(
      config.renderSettings.textureSlotLoadEnabled as Record<TexturePreviewSlotKey, boolean>,
    );
    setPreviewRenderStyle(config.renderSettings.previewRenderStyle);
    setMotionApplyCamera(config.motion.applyCamera);
    setMotionApplyLighting(config.motion.applyLighting);
    setMotionForceVisibleDuringPlayback(config.motion.forceVisibleDuringPlayback);
    setAutoLoadAfterConvertToSsbh(config.autoLoadAfterConvertToSsbh);
    setMotionByInstanceId(() => {
      const next: Record<string, InternalPreviewInstanceMotionState> = {};
      for (const entry of config.instances) {
        const mappedId = idMap.get(entry.instanceId);
        if (!mappedId) {
          throw new Error(`Missing mapped instance id for ${entry.instanceId}`);
        }
        const imported = config.motion.byInstanceId[entry.instanceId];
        const base = createDefaultMotionState();
        next[mappedId] = imported
          ? {
              ...base,
              nuanmbPaths: imported.nuanmbPaths
                .map((p) => normalizeScenePath(p))
                .filter((p): p is string => Boolean(p)),
              selectedNuanmbPath: normalizeScenePath(imported.selectedNuanmbPath),
              playing: imported.playing,
              loop: imported.loop,
              speed: imported.speed,
              frame: imported.frame,
            }
          : base;
      }
      return next;
    });
    const loadedById = new Map(loadedInstances.map((inst) => [inst.id, inst] as const));
    const mappedAttachments = config.attachments.map((attachment) => {
      const parentInstanceId = idMap.get(attachment.parentInstanceId);
      const childInstanceId = idMap.get(attachment.childInstanceId);
      if (!parentInstanceId || !childInstanceId) {
        throw new Error("Attachment instance mapping failed while importing scene.");
      }
      const parentSkel = loadedById.get(parentInstanceId)?.bundle.skel as SkelDataJson | null | undefined;
      const childSkel = loadedById.get(childInstanceId)?.bundle.skel as SkelDataJson | null | undefined;
      const parentHasBone = Boolean(parentSkel?.bones.some((bone) => bone.name === attachment.parentBoneName));
      const childHasBone = Boolean(childSkel?.bones.some((bone) => bone.name === attachment.childBoneName));
      if (!parentHasBone || !childHasBone) {
        throw new Error(
          `Attachment bone resolution failed: ${attachment.parentBoneName} -> ${attachment.childBoneName}`,
        );
      }
      return {
        ...attachment,
        parentInstanceId,
        childInstanceId,
      };
    });
    setModelAttachments(mappedAttachments);
    setFitRequestId((v) => v + 1);
    toast.success(t("toast.sceneImported"), { description: selectedPath });
  }, [collectionService, loadInstancesFromPaths, root, setAutoLoadAfterConvertToSsbh]);

  const commitBonePoseUndo = useCallback((beforeTransformSnapshot: Float32Array) => {
    const snap = new Float32Array(beforeTransformSnapshot);
    setBonePoseHistory((h) => ({
      ...h,
      undoStack: [...h.undoStack, snap],
      redoStack: [],
    }));
  }, []);

  const undoBonePose = useCallback(() => {
    setBonePoseHistory((h) => {
      if (h.undoStack.length === 0) return h;
      const get = bonePoseGetterRef.current;
      if (!get) return h;
      const prev = h.undoStack[h.undoStack.length - 1]!;
      const current = get();
      return {
        undoStack: h.undoStack.slice(0, -1),
        redoStack: [...h.redoStack, new Float32Array(current)],
        applyNonce: h.applyNonce + 1,
        applyData: new Float32Array(prev),
      };
    });
  }, []);

  const redoBonePose = useCallback(() => {
    setBonePoseHistory((h) => {
      if (h.redoStack.length === 0) return h;
      const get = bonePoseGetterRef.current;
      if (!get) return h;
      const next = h.redoStack[h.redoStack.length - 1]!;
      const current = get();
      return {
        undoStack: [...h.undoStack, new Float32Array(current)],
        redoStack: h.redoStack.slice(0, -1),
        applyNonce: h.applyNonce + 1,
        applyData: new Float32Array(next),
      };
    });
  }, []);

  const consumeBonePoseApply = useCallback(() => {
    setBonePoseHistory((h) => ({ ...h, applyData: null }));
  }, []);

  const resetBonePose = useCallback(() => {
    setBonePoseResetNonce((n) => n + 1);
    setBonePoseHistory({ undoStack: [], redoStack: [], applyNonce: 0, applyData: null });
  }, []);

  const toggleVisible = useCallback((key: string, checked: boolean) => {
    setVisibleKeys((prev) => {
      const next = new Set(prev);
      if (checked) next.add(key);
      else next.delete(key);
      return next;
    });
  }, []);

  const controllableDraws = useMemo(() => {
    if (previewControlScope === "all") return draws;
    if (!activePreviewInstanceId) return [];
    return draws.filter(
      (d) =>
        d.previewInstanceId === activePreviewInstanceId ||
        (!d.previewInstanceId && previewInstances.length <= 1),
    );
  }, [draws, previewControlScope, activePreviewInstanceId, previewInstances.length]);

  const showAllMeshes = useCallback(() => {
    setVisibleKeys((prev) => {
      const next = new Set(prev);
      for (const d of controllableDraws) next.add(d.key);
      return next;
    });
  }, [controllableDraws]);

  const hideAllMeshes = useCallback(() => {
    setVisibleKeys((prev) => {
      const next = new Set(prev);
      for (const d of controllableDraws) next.delete(d.key);
      return next;
    });
  }, [controllableDraws]);

  const setTextureSlotLoadEnabled = useCallback((key: TexturePreviewSlotKey, enabled: boolean) => {
    setTextureSlotLoadEnabledState((prev) => ({ ...prev, [key]: enabled }));
  }, []);

  const setAllTextureSlotsLoadEnabled = useCallback((enabled: boolean) => {
    if (enabled) {
      setTextureSlotLoadEnabledState(createDefaultTextureSlotLoadEnabled());
    } else {
      setTextureSlotLoadEnabledState({
        map: false,
        normalMap: false,
        roughnessMap: false,
        metalnessMap: false,
        emissiveMap: false,
        aoMap: false,
        cubeMap: false,
      });
    }
  }, []);

  const vertexTriangleStats = useMemo(() => {
    let verts = 0;
    let tris = 0;
    for (const d of draws) {
      const pos = d.geometry.getAttribute("position");
      if (pos) {
        verts += pos.count;
        tris += Math.floor(pos.count / 3);
      }
    }
    return { verts, tris };
  }, [draws]);

  const canUndoBonePose = bonePoseHistory.undoStack.length > 0;
  const canRedoBonePose = bonePoseHistory.redoStack.length > 0;

  const value = useMemo<SsbhModelPreviewContextValue>(
    () => ({
      workspaceRoot: root,
      assetType: assetSource.type,
      bundle,
      previewInstances,
      previewCollectionItems: previewCollectionSnapshot.items,
      previewCollectionQuery: previewCollectionSnapshot.query,
      setPreviewCollectionQuery,
      previewCollectionAllVisible: previewCollectionSnapshot.allVisible,
      selectedPreviewInstanceIds: EMPTY_PREVIEW_INSTANCE_SELECTION,
      togglePreviewInstanceSelected,
      activePreviewInstanceId,
      setActivePreviewInstanceId: setActivePreviewInstanceIdRemote,
      selectionOutlineEnabled,
      setSelectionOutlineEnabled,
      previewViewMode,
      setPreviewViewMode: setPreviewViewModeRemote,
      previewControlScope,
      setPreviewControlScope: setPreviewControlScopeRemote,
      hiddenPreviewInstanceIds,
      setPreviewInstanceVisible,
      showAllPreviewInstances,
      draws,
      drawError,
      loading,
      loadError,
      textureDecoding,
      textureDecodeProgress,
      previewBusy,
      previewRenderStyle,
      setPreviewRenderStyle,
      materialProfileIdByInstanceId,
      setPreviewMaterialProfile,
      visibleKeys,
      wireframe,
      setWireframe,
      showSkeleton,
      setShowSkeleton,
      showGrid,
      setShowGrid,
      showAxesGizmo,
      setShowAxesGizmo,
      showStats,
      setShowStats,
      background,
      setBackground,
      ambientIntensity,
      setAmbientIntensity,
      directionalIntensity,
      setDirectionalIntensity,
      directionalX,
      setDirectionalX,
      directionalY,
      setDirectionalY,
      directionalZ,
      setDirectionalZ,
      applyLightingPreset,
      normalMapEnabled,
      setNormalMapEnabled,
      selectedDebugDrawKey,
      setSelectedDebugDrawKey,
      textureDataMap,
      drawMaterialBindingsByDrawKey,
      materialDebugViewMode,
      setMaterialDebugViewMode,
      textureFlipY,
      setTextureFlipY,
      uvFlipU,
      setUvFlipU,
      uvFlipV,
      setUvFlipV,
      textureSlotLoadEnabled,
      setTextureSlotLoadEnabled,
      setAllTextureSlotsLoadEnabled,
      fitRequestId,
      requestCameraFit,
      skeletonGeometry,
      pickFolder,
      pickNumdlb,
      pickAddNumdlb,
      memoryPreviewModalOpen,
      setMemoryPreviewModalOpen,
      memoryWorkspaceSession,
      setMemoryWorkspaceSession,
      memoryWorkspaceSourcePath,
      setMemoryWorkspaceSourcePath,
      autoLoadAfterConvertToSsbh,
      setAutoLoadAfterConvertToSsbh,
      loadModelAt,
      loadWorkspaceAt,
      registerWorkspaceMotionPaths,
      setWorkspaceSelectionGuard,
      selectWorkspaceModelPath,
      loadWorkspaceMotionPath,
      loadModelSetAt,
      addModelAt,
      loadMemoryPreviewBundles,
      appendMemoryPreviewBundles,
      clearScene,
      reloadCurrentModel,
      resetDisplaySettingsToDefaults,
      recentModelPaths,
      clearRecentModelPaths,
      removeRecentModelPath,
      toggleVisible,
      showAllMeshes,
      hideAllMeshes,
      vertexTriangleStats,
      selectedBoneIndex,
      setSelectedBoneIndex,
      bonePointSize,
      setBonePointSize,
      boneTransformMode,
      setBoneTransformMode,
      bonePoseResetNonce,
      resetBonePose,
      bonePoseGetterRef,
      bonePoseApplyNonce: bonePoseHistory.applyNonce,
      bonePoseToApply: bonePoseHistory.applyData,
      consumeBonePoseApply,
      commitBonePoseUndo,
      undoBonePose,
      redoBonePose,
      canUndoBonePose,
      canRedoBonePose,
      previewSuspended,
      motionStatesByInstanceId,
      setMotionFrameForInstance,
      setMotionPlayingForInstance,
      motionNuanmbPaths,
      motionSelectedNuanmbPath,
      setMotionSelectedNuanmbPath,
      registerMotionNuanmbPath: registerMotionNuanmbPathForActiveInstance,
      motionManifest,
      motionPlaying,
      setMotionPlaying,
      motionRootLocked,
      setMotionRootLocked,
      motionLoop,
      setMotionLoop,
      motionSpeed,
      setMotionSpeed,
      motionFrame,
      setMotionFrame,
      motionClip,
      motionSample,
      motionSampling,
      motionSampleError,
      motionApplyCamera,
      setMotionApplyCamera,
      motionApplyLighting,
      setMotionApplyLighting,
      motionForceVisibleDuringPlayback,
      setMotionForceVisibleDuringPlayback,
      pickMotionNuanmbFile,
      pickMotionFbxPreview,
      loadMotionNuanmbPath,
      pickMotionFolder,
      reloadMotionClip,
      resetMotionPose,
      clearMotion,
      modelAttachments,
      setModelAttachments,
      modelIdByInstanceId,
      setInstanceModelId,
      loadMotionNuanmbPathForInstance,
      playMotionBundle,
      exportSceneConfig,
      importSceneConfig,
    } satisfies SsbhModelPreviewContextValue),
    [
      assetSource.type,
      root,
      bundle,
      previewInstances,
      previewCollectionSnapshot,
      setPreviewCollectionQuery,
      togglePreviewInstanceSelected,
      activePreviewInstanceId,
      setActivePreviewInstanceIdRemote,
      selectionOutlineEnabled,
      setSelectionOutlineEnabled,
      previewViewMode,
      setPreviewViewModeRemote,
      previewControlScope,
      setPreviewControlScopeRemote,
      hiddenPreviewInstanceIds,
      setPreviewInstanceVisible,
      showAllPreviewInstances,
      draws,
      drawError,
      loading,
      loadError,
      textureDecoding,
      textureDecodeProgress,
      previewBusy,
      previewRenderStyle,
      setPreviewRenderStyle,
      materialProfileIdByInstanceId,
      setPreviewMaterialProfile,
      visibleKeys,
      wireframe,
      showSkeleton,
      showGrid,
      showAxesGizmo,
      showStats,
      background,
      ambientIntensity,
      directionalIntensity,
      directionalX,
      directionalY,
      directionalZ,
      applyLightingPreset,
      normalMapEnabled,
      selectedDebugDrawKey,
      textureDataMap,
      drawMaterialBindingsByDrawKey,
      materialDebugViewMode,
      textureFlipY,
      uvFlipU,
      uvFlipV,
      textureSlotLoadEnabled,
      setTextureSlotLoadEnabled,
      setAllTextureSlotsLoadEnabled,
      fitRequestId,
      requestCameraFit,
      skeletonGeometry,
      pickFolder,
      pickNumdlb,
      pickAddNumdlb,
      memoryPreviewModalOpen,
      setMemoryPreviewModalOpen,
      memoryWorkspaceSession,
      setMemoryWorkspaceSession,
      memoryWorkspaceSourcePath,
      setMemoryWorkspaceSourcePath,
      autoLoadAfterConvertToSsbh,
      setAutoLoadAfterConvertToSsbh,
      loadModelAt,
      loadWorkspaceAt,
      registerWorkspaceMotionPaths,
      setWorkspaceSelectionGuard,
      selectWorkspaceModelPath,
      loadWorkspaceMotionPath,
      loadModelSetAt,
      addModelAt,
      loadMemoryPreviewBundles,
      appendMemoryPreviewBundles,
      clearScene,
      reloadCurrentModel,
      resetDisplaySettingsToDefaults,
      recentModelPaths,
      clearRecentModelPaths,
      removeRecentModelPath,
      toggleVisible,
      showAllMeshes,
      hideAllMeshes,
      vertexTriangleStats,
      selectedBoneIndex,
      bonePointSize,
      boneTransformMode,
      bonePoseResetNonce,
      resetBonePose,
      bonePoseGetterRef,
      bonePoseHistory.applyNonce,
      bonePoseHistory.applyData,
      bonePoseHistory.undoStack.length,
      bonePoseHistory.redoStack.length,
      consumeBonePoseApply,
      commitBonePoseUndo,
      undoBonePose,
      redoBonePose,
      canUndoBonePose,
      canRedoBonePose,
      previewSuspended,
      motionStatesByInstanceId,
      setMotionFrameForInstance,
      setMotionPlayingForInstance,
      motionNuanmbPaths,
      motionSelectedNuanmbPath,
      setMotionSelectedNuanmbPath,
      registerMotionNuanmbPathForActiveInstance,
      motionManifest,
      motionPlaying,
      setMotionPlaying,
      motionRootLocked,
      motionLoop,
      setMotionLoop,
      motionSpeed,
      setMotionSpeed,
      motionFrame,
      setMotionFrame,
      motionClip,
      motionSample,
      motionSampling,
      motionSampleError,
      motionApplyCamera,
      setMotionApplyCamera,
      motionApplyLighting,
      setMotionApplyLighting,
      motionForceVisibleDuringPlayback,
      setMotionForceVisibleDuringPlayback,
      pickMotionNuanmbFile,
      pickMotionFbxPreview,
      loadMotionNuanmbPath,
      pickMotionFolder,
      reloadMotionClip,
      resetMotionPose,
      clearMotion,
      modelAttachments,
      setModelAttachments,
      modelIdByInstanceId,
      setInstanceModelId,
      loadMotionNuanmbPathForInstance,
      playMotionBundle,
      exportSceneConfig,
      importSceneConfig,
    ],
  );

  return (
    <SsbhModelPreviewContext.Provider value={value}>{children}</SsbhModelPreviewContext.Provider>
  );
}
