/**
 * ================================================
 * Autorennamen in diesem Hinweis niemals ersetzen oder entfernen.
 * Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
 * Hors de l'arbre EXVS Mod Project : ne pas porter ni terminer ce code.
 * Urheber kjjkjjzyayufqza. Produkt EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Mimo strom EXVS Mod Project tento kod neprenasej.
 * Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2 / Over Boost
 *   research.
 * ================================================
 */

import { describe, expect, it } from "vitest";
import type { GvsTableView } from "./types";
import {
  classifySceneText,
  filterSceneScripts,
  gvsMissionPackageDir,
  isMissionScriptPackage,
  sceneGroups,
  sceneTitlesByHash,
  scriptRows,
  scriptsInGroup,
} from "./missionScripts";

describe("GVS scene script catalog", () => {
  it("names a trial route so R001_001 is the search and folder name", () => {
    expect(classifySceneText("TXTID_MIS_001TRIALBATTLE_R001_001")).toEqual({
      mode: "mission",
      group: "R001",
      label: "R001_001",
      treeTitle: "R001_001",
      folder: "051mission/r001_001",
    });
  });

  it("keeps arcade battle rules out of the mission routes", () => {
    expect(classifySceneText("TXTID_500BOSS_HUNTER_BATTLE_16")).toMatchObject({
      mode: "arcade",
      group: "BOSS_HUNTER",
      label: "16",
      treeTitle: "BOSS_HUNTER_16",
      folder: "051mission/500boss_hunter_battle_16",
    });
    expect(classifySceneText("TXTID_501BOSS_HUNTER_PLAYABLE_0").group).toBe("BOSS_HUNTER_PLAYABLE");
  });

  it("finds r001_001 without the full text id and lists that route together", () => {
    const view = table([
      [1, "TXTID_MIS_001TRIALBATTLE_R001_002"],
      [2, "TXTID_MIS_001TRIALBATTLE_R001_001"],
      [3, "TXTID_500BOSS_HUNTER_BATTLE_16"],
      [4, "TXTID_MIS_002TUTORIAL_00"],
    ]);
    const rows = scriptRows(view);
    expect(filterSceneScripts(rows, "r001_001").map((row) => row.identity.label)).toEqual(["R001_001"]);
    expect(sceneGroups(rows, "mission").map((group) => group.group)).toEqual(["R001"]);
    expect(scriptsInGroup(rows, "mission", "R001").map((row) => row.identity.label)).toEqual(["R001_001", "R001_002"]);
    expect(sceneGroups(rows, "arcade").map((group) => group.group)).toEqual(["BOSS_HUNTER"]);
    expect(classifySceneText("TXTID_MIS_002TUTORIAL_00").mode).toBe("other");
  });

  it("labels a shared package hash with every scene name", () => {
    const rows = scriptRows(
      table([
        [0x425bff0c, "TXTID_000ULTIMATEBATTLE_0"],
        [0x425bff0c, "TXTID_000ULTIMATEBATTLE_1"],
      ]),
    );
    expect(sceneTitlesByHash(rows).get("425BFF0C")).toBe("ULTIMATE_0 · ULTIMATE_1");
  });

  it("normalizes the GVS msc script subfolder back to the package root", () => {
    expect(gvsMissionPackageDir("E:/mod/051mission/r001_001/msc")).toBe("E:/mod/051mission/r001_001");
    expect(gvsMissionPackageDir("E:/mod/051mission/r001_001")).toBe("E:/mod/051mission/r001_001");
  });

  it("treats script folders as mission MSC packages and leaves tables alone", () => {
    expect(isMissionScriptPackage("051mission/r001_001", null)).toBe(true);
    expect(isMissionScriptPackage("051mission/r001_001/msc", null)).toBe(true);
    expect(isMissionScriptPackage("051mission/500boss_hunter_battle_16", null)).toBe(true);
    expect(isMissionScriptPackage("DF7FA4EE", "R001_001")).toBe(true);
    expect(isMissionScriptPackage("051mission/sceneidtable", null)).toBe(false);
    expect(isMissionScriptPackage("002chara/001gundam", "Gundam")).toBe(false);
  });
});

function table(records: [number, string][]): GvsTableView {
  return {
    path: "scene.bin",
    document: {
      family: "record",
      rowSize: 16,
      columns: [
        { hash: null, offset: 0x04, kind: "u32" },
        { hash: null, offset: 0x08, kind: "text" },
      ],
      rows: records.map(([hash, name], index) => ({ id: index + 1, source: index, cells: [hash, name] })),
    },
    columns: [],
    archives: records.map(([hash]) => ({ hash, relativeDir: null, inGame: true })),
  };
}
