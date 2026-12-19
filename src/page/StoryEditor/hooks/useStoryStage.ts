import { useEffect, useMemo, useState } from "react";
import { hydrateBundleGeometry } from "@/components/ssbh-model-preview/meshGeometryHydrate";
import type { SsbhModelPreviewBundle } from "@/components/ssbh-model-preview/types";
import { loadStageSkeleton, streamStageModels, type StagePlacementEntry } from "@/services/storyEditor/storyStageService";
import { StageGround } from "../components/viewport/stageGround";
import { mapHashKey, useStorySettingsStore } from "../store/storySettingsStore";
import type { StoryChapter } from "../types/storyModel";

// The real stage of the open chapter: its extracted stage pack folder (base/, info/, sky/, the object folders)
// streamed model by model. The base model sits at the origin; an object folder is drawn once per OBJECT placement row
// that names its object number (the Scene Editor's rule), or at the origin when no row names it. Once every model is
// in, the stage is also the ground the units land on (the simulation and the viewport share it).

export interface StageModelInstance {
  key: string;
  folder: string;
  bundle: SsbhModelPreviewBundle;
  position: [number, number, number];
  /** Placement degrees X / Y / Z, applied X first, then Y, then Z (three.js order ZYX). */
  rotationDeg: [number, number, number];
  scale: [number, number, number];
  sky: boolean;
}

export interface StoryStageState {
  status: "idle" | "loading" | "ready" | "error";
  instances: StageModelInstance[];
  loaded: number;
  total: number;
  /** Models or files the stream could not read (the stage still shows the rest). */
  problems: string[];
}

const IDLE: StoryStageState = { status: "idle", instances: [], loaded: 0, total: 0, problems: [] };

/** The stage root the loader reads: the pack folder's `0\0` (the Scene Editor's rule), or the folder itself when it
 * already is one. */
export function stageRootOf(packFolder: string): string {
  const trimmed = packFolder.replace(/[\\/]+$/, "");
  return /[\\/]0[\\/]0$/.test(trimmed) ? trimmed : `${trimmed}\\0\\0`;
}

export interface ChapterStage {
  /** The stage pack folder chosen for the chapter's map hash (Settings), or null. */
  packFolder: string | null;
  stage: StoryStageState;
  /** The loaded stage as ground; null without a stage folder and until every model is in. */
  ground: StageGround | null;
}

function instancesOf(folder: string, objectIndex: number | null, bundle: SsbhModelPreviewBundle, placements: StagePlacementEntry[]): StageModelInstance[] {
  const sky = folder.toLowerCase() === "sky";
  const rows = objectIndex === null ? [] : placements.filter((entry) => entry.vdkType.toUpperCase() === "OBJECT" && entry.objectNumber === objectIndex);
  if (!rows.length) {
    return [{ key: folder, folder, bundle, position: [0, 0, 0], rotationDeg: [0, 0, 0], scale: [1, 1, 1], sky }];
  }
  return rows.map((row, index) => ({
    key: `${folder}#${index}`, folder, bundle, sky,
    position: [row.posX, row.posY, row.posZ],
    rotationDeg: [row.rotX, row.rotY, row.rotZ],
    scale: [row.scaleX, row.scaleY, row.scaleZ],
  }));
}

export function useStoryStage(stageRoot: string | null): StoryStageState {
  const [state, setState] = useState<StoryStageState>(IDLE);
  useEffect(() => {
    if (!stageRoot) {
      setState(IDLE);
      return;
    }
    let cancelled = false;
    setState({ ...IDLE, status: "loading" });
    const add = (instances: StageModelInstance[]) => {
      if (!cancelled) setState((current) => ({ ...current, instances: [...current.instances, ...instances] }));
    };
    const problem = (message: string) => {
      if (!cancelled) setState((current) => ({ ...current, problems: [...current.problems, message] }));
    };
    (async () => {
      const skeleton = await loadStageSkeleton(stageRoot);
      if (cancelled) return;
      for (const warning of skeleton.warnings) problem(warning);
      const hydrations: Promise<void>[] = [];
      await streamStageModels(stageRoot, (chunk) => {
        if (cancelled) return;
        switch (chunk.kind) {
          case "baseModel":
            hydrations.push(hydrateBundleGeometry(chunk.bundle).then(() => add(instancesOf("base", null, chunk.bundle, []))));
            break;
          case "subModel":
            hydrations.push(hydrateBundleGeometry(chunk.bundle).then(() => add(instancesOf(chunk.folder_name, chunk.object_index, chunk.bundle, skeleton.placementEntries))));
            break;
          case "progress":
            setState((current) => ({ ...current, loaded: chunk.loaded, total: chunk.total }));
            break;
          case "error":
            problem(chunk.folder_name ? `${chunk.folder_name}: ${chunk.message}` : chunk.message);
            break;
          case "complete":
            break;
        }
      });
      await Promise.all(hydrations);
      if (!cancelled) setState((current) => ({ ...current, status: "ready" }));
    })().catch((error: unknown) => {
      if (cancelled) return;
      const message = error instanceof Error ? error.message : String(error);
      setState((current) => ({ ...current, status: "error", problems: [...current.problems, message] }));
    });
    return () => {
      cancelled = true;
    };
  }, [stageRoot]);
  return state;
}

export function useChapterStage(chapter: StoryChapter | null): ChapterStage {
  const stageFolders = useStorySettingsStore((s) => s.settings.stageFolders);
  const map = chapter?.stage.map ?? null;
  const packFolder = map && /^0x[0-9A-Fa-f]{8}$/.test(map) ? stageFolders[mapHashKey(map)] ?? null : null;
  const stage = useStoryStage(packFolder ? stageRootOf(packFolder) : null);
  const ground = useMemo(
    () => (stage.status === "ready" && stage.instances.length > 0 ? new StageGround(stage.instances) : null),
    [stage.status, stage.instances],
  );
  return { packFolder, stage, ground };
}
