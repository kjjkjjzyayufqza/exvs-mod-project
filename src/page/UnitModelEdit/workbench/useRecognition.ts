import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { NuanmbManifest } from "@/components/ssbh-model-preview/motionPreviewTypes";
import type { SsbhModelPreviewInstance } from "@/components/ssbh-model-preview/types";
import { shlReadFile, type ShlRecord } from "@/components/ssbh-model-preview/shlIoService";
import { jnttblReadFile, type JnttblEntryRow } from "@/components/ssbh-model-preview/jnttblIoService";
import { relativePath, fileName } from "@/page/MiscTools/components/motion-workspace/plan";
import { resolveUnitModelNodeAbsPath } from "../utils/unitModelNodePaths";
import type { Motion } from "./library";
import { describeParts, groupClips, unique } from "./parts";
import { previewForms } from "./forms";

export type ModelSource = { structureJson: unknown; structurePath: string | null; structureModelNames: string[] };

async function readSlots({ structurePath, structureJson, structureModelNames }: ModelSource, unitId?: number) {
  const data = (structureJson as { SubFileData?: { fileUrl?: string }[] } | null)?.SubFileData;
  if (!structurePath || !Array.isArray(data)) return {};
  const paths = data.flatMap(item => {
    if (!item.fileUrl || !/\.(shl|jnttbl)$/i.test(item.fileUrl)) return [];
    return [resolveUnitModelNodeAbsPath(structurePath, relativePath(item.fileUrl))];
  });
  const shell = unique(paths.filter(p => /\.shl$/i.test(p)));
  if (!shell) return {};
  const { records } = await shlReadFile(shell);
  const body = unitId === 5001001 && records.find(r => r.modelId === 886733001);
  if (!body) return { records };
  const name = structureModelNames[body.folderIndex]?.toLowerCase();
  const table = unique(paths.filter(p => fileName(p).toLowerCase() === name + ".jnttbl"));
  const joints = table ? await jnttblReadFile(table).then(t => t.entries, () => undefined) : undefined;
  return { records, joints };
}

// Read headers once per path, including files shared by several motion bundles.
// Stop dequeuing immediately when the library changes units.
export async function scanTracks(clips: Motion[], cancelled: () => boolean) {
  const pending = new Set(clips.map(c => c.path)).values();
  const tracks = new Map<string, Motion["tracks"]>();
  async function worker() {
    while (!cancelled()) {
      const next = pending.next();
      if (next.done) return;
      const path = next.value;
      try {
        const data = await invoke<NuanmbManifest>("ssbh_nuanmb_manifest", { path });
        tracks.set(path, { end: data.finalFrameIndex, names: data.groupSummaries
          .filter(g => g.groupType === "Transform").flatMap(g => g.nodes.map(n => n.name)) });
      } catch {
        tracks.set(path, null);
      }
    }
  }
  await Promise.all(Array.from({ length: 4 }, worker));
  return clips.map(c => ({ ...c, tracks: tracks.get(c.path) ?? null }));
}

type Scan = { source: ModelSource; input?: Motion[]; records?: ShlRecord[]; joints?: JnttblEntryRow[]; clips: Motion[] };

export function useRecognition(instances: readonly SsbhModelPreviewInstance[], source: ModelSource, unitId?: number, input?: Motion[]) {
  const [scan, setScan] = useState<Scan>();
  useEffect(() => {
    let cancelled = false;
    void Promise.all([readSlots(source, unitId).catch(() => ({})), scanTracks(input ?? [], () => cancelled)])
      .then(([slots, clips]) => {
        if (!cancelled) setScan({ source, input, ...slots, clips });
      });
    return () => { cancelled = true; };
  }, [source, input, unitId]);
  const current = scan?.source === source && scan.input === input ? scan : undefined;
  const parts = useMemo(() => describeParts(instances, source.structureModelNames, current?.records),
    [instances, source.structureModelNames, current?.records]);
  const forms = useMemo(() => previewForms(parts, unitId, current?.joints), [parts, unitId, current?.joints]);
  const groups = useMemo(() => groupClips(parts, current?.clips ?? []), [parts, current]);
  return { parts, forms, groups, scanning: !!input?.length && !current };
}
