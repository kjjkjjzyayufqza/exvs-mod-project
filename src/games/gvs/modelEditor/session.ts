/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import type { GvsUnitEntry } from "../types";

export interface GvsArchiveRef {
  hash: number;
  hashName: string;
  packages: string[];
  /** Game file for this hash. Null when the game folder was not set. */
  source: string | null;
}

export interface GvsUnitModelSession {
  mode: "gvs";
  unitId: number;
  chara: GvsArchiveRef;
  effect: GvsArchiveRef;
  sound: GvsArchiveRef;
  workspacePackage: string;
  /** Folder passed to gvs_extract. Not a package directory. */
  workspaceRoot: string;
  /** Game folder passed to gvs_units. Empty when the picker left it blank. */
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
  if (workspacePackage === effectPackage || workspacePackage === soundPackage) {
    throw new Error("Effect and sound archives are not the GVS model workspace");
  }
  return {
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
  const chara = session.chara.packages[0];
  if (!chara || session.workspacePackage !== chara) {
    throw new Error("GVS model, param, and motion saves write only the first archive");
  }
  if (
    session.effect.packages.includes(session.workspacePackage) ||
    session.sound.packages.includes(session.workspacePackage)
  ) {
    throw new Error("GVS effect and sound archives are not saved");
  }
  return session.workspacePackage;
}
