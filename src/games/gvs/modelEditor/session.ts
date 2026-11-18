/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import type { GvsPackageView, GvsUnitEntry } from "../types";

export interface GvsArchiveRef {
  hash: number;
  hashName: string;
  packages: string[];
  /** Game file for this hash. Null when the game folder was not set. */
  source: string | null;
}

export interface GvsUnitModelSession {
  type: "gvs";
  mode: "gvs";
  unitId: number;
  /** Archive label for direct folder sessions; no character ID table is required. */
  displayName?: string;
  chara: GvsArchiveRef;
  effect: GvsArchiveRef;
  sound: GvsArchiveRef;
  workspacePackage: string;
  /** Parent of the opened package; not a required workspace setting. */
  workspaceRoot: string;
  /** Inferred game root only; arbitrary archive parent folders are not game folders. */
  sourceRoot: string;
}

function archiveRef(archive: GvsUnitEntry["chara"]): GvsArchiveRef {
  return {
    hash: archive.hash,
    hashName: archive.hashName,
    packages: [...archive.packages],
    source: archive.source,
  };
}

/** Windows path equality for session routing; the backend also resolves filesystem aliases. */
function packageKey(path: string): string {
  const segments: string[] = [];
  for (const segment of path.replace(/\\/g, "/").split("/")) {
    if (!segment || segment === ".") continue;
    if (segment === "..") segments.pop();
    else segments.push(segment.toLowerCase());
  }
  return segments.join("/");
}

/** A character-id row is exactly three archives. The workspace is the first. */
export function gvsSessionFromUnit(
  unit: GvsUnitEntry,
  workspaceRoot: string,
  sourceRoot: string,
): GvsUnitModelSession {
  const archives = [unit.chara, unit.effect, unit.sound];
  if (archives.length !== 3 || archives.some((archive) => archive.hash === 0 || !archive.hashName)) {
    throw new Error("A GVS character id row must contain exactly three archives");
  }
  const workspacePackage = unit.chara.packages[0];
  if (!workspacePackage) {
    throw new Error("The GVS workspace is the extracted first archive");
  }
  const effectPackage = unit.effect.packages[0];
  const soundPackage = unit.sound.packages[0];
  if ([effectPackage, soundPackage].some((path) => path && packageKey(path) === packageKey(workspacePackage))) {
    throw new Error("Effect and sound archives are not the GVS model workspace");
  }
  return {
    type: "gvs",
    mode: "gvs",
    unitId: unit.unitId,
    chara: archiveRef(unit.chara),
    effect: archiveRef(unit.effect),
    sound: archiveRef(unit.sound),
    workspacePackage,
    workspaceRoot,
    sourceRoot,
  };
}

/** Model, param, and motion saves name only the first archive. */
export function gvsWritePackage(session: GvsUnitModelSession): string {
  if (session.type !== "gvs" || session.mode !== "gvs") {
    throw new Error("A GVS package write requires a GVS session type");
  }
  const chara = session.chara.packages[0];
  if (!chara || packageKey(session.workspacePackage) !== packageKey(chara)) {
    throw new Error("GVS model, param, and motion saves write only the first archive");
  }
  if (
    [...session.effect.packages, ...session.sound.packages].some((path) => packageKey(path) === packageKey(session.workspacePackage))
  ) {
    throw new Error("GVS effect and sound archives are not saved");
  }
  return session.workspacePackage;
}

function parentPath(path: string): string {
  const slash = path.replace(/\\/g, "/").replace(/\/+$/, "");
  const index = slash.lastIndexOf("/");
  if (index < 0) return "";
  if (index === 0) return "/";
  return index === 2 && slash[1] === ":" ? slash.slice(0, 3) : slash.slice(0, index);
}

/** A direct model package is enough to open the editor; global tables are unrelated. */
export function gvsSessionFromPackage(view: GvsPackageView): GvsUnitModelSession {
  if (view.manifest?.format !== "exvs-gvs-package") {
    throw new Error("Select an extracted GVS model package, not an EXVS2 or MBON folder");
  }
  const packageDir = view.dir?.trim();
  if (!packageDir || !Array.isArray(view.manifest.files)) throw new Error("GVS package manifest is incomplete");
  const files = view.manifest.files;
  if (!files.some((file) => /\.numdlb$/i.test(file.path)) || !files.some((file) => /\.numshb$/i.test(file.path))) {
    throw new Error("Select a GVS model package containing both NUMDLB and NUMSHB members");
  }
  const source = view.manifest.sourcePath?.trim() || null;
  const normalizedSource = source?.replace(/\\/g, "/") ?? "";
  const archives = /^(.*)\/archives\/[0-9a-f]{2}\/[^/]+\.bin$/i.exec(normalizedSource);
  const sourceRoot = archives?.[1] || "";
  const rootKey = sourceRoot ? packageKey(sourceRoot) : "";
  const dirKey = packageKey(packageDir);
  if (rootKey && (dirKey === rootKey || dirKey.startsWith(`${rootKey}/`))) {
    throw new Error("Open the extracted GVS package outside the source game folder");
  }
  const sourceName = view.manifest.sourceName?.trim() || packageDir.replace(/\\/g, "/").split("/").pop() || "GVS";
  const hashText = sourceName.replace(/^0x/i, "");
  const emptyArchive = (): GvsArchiveRef => ({ hash: 0, hashName: "", source: null, packages: [] });
  return {
    type: "gvs", mode: "gvs", unitId: 0, displayName: sourceName,
    chara: { hash: /^[0-9a-f]{8}$/i.test(hashText) ? Number.parseInt(hashText, 16) : 0, hashName: sourceName, source, packages: [packageDir] },
    effect: emptyArchive(), sound: emptyArchive(), workspacePackage: packageDir,
    workspaceRoot: parentPath(packageDir), sourceRoot,
  };
}
