import { Channel, invoke } from "@tauri-apps/api/core";
import type { SsbhModelPreviewBundle } from "@/components/ssbh-model-preview/types";

// Read-only stage loading for the Story Editor viewport: the stage's skeleton (placements and the sub-model list),
// its models streamed over a channel (src-tauri/src/stage_commands.rs), and the shared nutexb -> PNG cache
// (src-tauri/src/nutexb_lib.rs). Nothing here writes into the stage folder or touches the Scene Editor's session.

export interface StagePlacementEntry {
  vdkType: string;
  objectNumber: number | null;
  posX: number;
  posY: number;
  posZ: number;
  rotX: number;
  rotY: number;
  rotZ: number;
  scaleX: number;
  scaleY: number;
  scaleZ: number;
  rawFields: string[];
}

export interface StageSkeletonInfo {
  rootPath: string;
  placementHeader: string[];
  placementEntries: StagePlacementEntry[];
  subModelManifest: Array<{ folderName: string; objectIndex: number }>;
  hasBaseModel: boolean;
  warnings: string[];
}

// Serde's `rename_all` on the Rust enum renames the variant tags only: the fields of a variant keep their snake_case
// names on the wire (fhm2d_stage.rs StageStreamChunk).
export type StageStreamChunk =
  | { kind: "baseModel"; bundle: SsbhModelPreviewBundle }
  | { kind: "subModel"; folder_name: string; object_index: number; bundle: SsbhModelPreviewBundle }
  | { kind: "progress"; loaded: number; total: number }
  | { kind: "complete"; total_models: number; elapsed_ms: number }
  | { kind: "error"; message: string; folder_name: string | null };

export interface NutexbPngCacheEntry {
  nutexbPath: string;
  pngPath: string;
  width: number;
  height: number;
  cacheHit: boolean;
  error: string | null;
}

export function loadStageSkeleton(stageRoot: string): Promise<StageSkeletonInfo> {
  return invoke<StageSkeletonInfo>("stage_load_skeleton", { stageRoot });
}

export function streamStageModels(stageRoot: string, onChunk: (chunk: StageStreamChunk) => void): Promise<void> {
  const channel = new Channel<StageStreamChunk>();
  channel.onmessage = onChunk;
  return invoke<void>("stage_stream_bundles", { stageRoot, onChunk: channel });
}

/** PNG copies of nutexb files (decoded once, cached on disk by the backend). */
export function ensureNutexbPngCache(paths: string[]): Promise<NutexbPngCacheEntry[]> {
  return invoke<NutexbPngCacheEntry[]>("ensure_scene_nutexb_png_cache", { paths, force: false });
}
