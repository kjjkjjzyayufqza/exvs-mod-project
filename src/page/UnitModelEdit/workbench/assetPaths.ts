// Never resolve a path from a structure or report against the process working directory.
export function relativePath(value: string): string {
  if (typeof value !== "string") throw new Error("unsafe");
  const parts = value.replaceAll("\\", "/").replace(/^\.\//, "").split("/");
  for (const part of parts) {
    if (!part || /[. ]$|[<>:"|?*\u0000-\u001f]/.test(part) ||
      /^(?:con|prn|aux|nul|com\d|lpt\d)(?:\.|$)/i.test(part)) {
      throw new Error("unsafe " + value);
    }
  }
  return parts.join("/");
}

export function fileName(path: string) {
  return path.replaceAll("\\", "/").split("/").at(-1)!;
}

export type LegacyFbx = {
  path: string; action: string | null; part?: string; owner?: string;
  frameCount?: number; sourceMotionModelId?: number | null;
};
export function readManifest(data: unknown): LegacyFbx[] {
  const source = data as { schema?: string; entries?: (LegacyFbx & {kind: string; status: string})[] };
  if (source?.schema !== "exvs-mod-project-asset-export-v3" || !Array.isArray(source.entries)) {
    throw new Error("invalidManifest");
  }
  return source.entries.filter(e => e?.kind === "fbx" && e.status === "exported").map(e => {
    if (e.action !== null && typeof e.action !== "string") throw new Error("invalidManifest");
    return { path: relativePath(e.path), action: e.action, part: e.part, owner: e.owner,
      frameCount: e.frameCount, sourceMotionModelId: e.sourceMotionModelId };
  });
}
