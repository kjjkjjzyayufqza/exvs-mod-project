import { invoke } from "@tauri-apps/api/core";
import { applyMatlPreviewProfileToBundle } from "./meshFromSsbh";
import type { SsbhModelPreviewBundle } from "./types";

/** Container identity is independent from the shared SSBH file codecs. */
export type PreviewAssetSource =
  | { type: "exvs2" }
  | { type: "gvs"; packageDir: string };

export const EXVS2_PREVIEW_SOURCE: PreviewAssetSource = { type: "exvs2" };

export function isDirectPreviewModelPath(source: PreviewAssetSource, path: string): boolean {
  return source.type === "gvs"
    ? /\.(numdlb|numshb|numatb|nusktb)$/i.test(path)
    : /\.numdlb$/i.test(path);
}

export async function loadTypedPreviewBundle(source: PreviewAssetSource, path: string): Promise<SsbhModelPreviewBundle> {
  if (source.type === "gvs") {
    const bundle = await invoke<SsbhModelPreviewBundle>("gvs_load_model_preview", { package: source.packageDir, path });
    const catalog = bundle.matlProfileCatalog;
    const maya = catalog?.profiles.find((profile) => profile.id === "maya");
    if (!catalog || !maya) return bundle;
    const selected = applyMatlPreviewProfileToBundle(bundle, maya.id);
    if (!selected) return bundle;
    return { ...selected, matlPaths: [maya.filePath], matlProfileCatalog: { ...catalog, defaultProfileId: maya.id } };
  }
  return invoke("ssbh_load_model_preview", { rootPath: path });
}

export function listTypedPreviewModels(source: PreviewAssetSource, rootPath: string): Promise<string[]> {
  if (source.type === "gvs") {
    return invoke("gvs_list_preview_models", { package: source.packageDir, rootPath });
  }
  return invoke("ssbh_list_numdlb_under_tree", { rootPath });
}

/** Register workspace members without opening or parsing any animation file. */
export function scopedWorkspaceMotionPaths(source: PreviewAssetSource, paths: readonly string[]): string[] {
  if (source.type !== "gvs" || !source.packageDir.trim()) return [];
  const prefix = `${source.packageDir.trim().replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase()}/`;
  const registered = new Map<string, string>();
  for (const path of paths) {
    const trimmed = path.trim();
    const normalized = trimmed.replace(/\\/g, "/").toLowerCase();
    if (normalized.startsWith(prefix) && normalized.endsWith(".nuanmb") && !normalized.split("/").includes("..")) {
      if (!registered.has(normalized)) registered.set(normalized, trimmed);
    }
  }
  return [...registered.values()];
}
