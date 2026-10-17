import { describe, expect, it } from "vitest";

import {
  cellEditsFromDraft,
  columnIndex,
  consumerKey,
  defaultCloneStructureName,
  draftKey,
  formatDplid,
  formatHudTypeId,
  guiPackMismatch,
  guiPackTypeLabel,
  hudEditsFromDraft,
  matchesRowQuery,
  parseDplidInput,
} from "./guiPackModel";
import type { GuiPackStatus, GuiTableDocument, HudIdTableDocument } from "./guiPackTypes";

const PACK_FIELD = 0x338558b9;
const ENABLED_FIELD = 0xfe2e83d0;

function hudList(): GuiTableDocument {
  return {
    spec: {
      id: "hud-list",
      packHash: 0x54440854,
      fileIndex: 0,
      numberField: 0x1111d441,
      enabledField: ENABLED_FIELD,
      labelField: null,
      packFields: [{ hash: PACK_FIELD, label: "dpl_id", requiredType: 1000, allowZero: false }],
    },
    filePath: "hud_list.bin",
    table: {
      fileSize: 0,
      rowSize: 12,
      columns: [
        { hash: 0x1111d441, offset: 0, flags: 0, kind: 1 },
        { hash: PACK_FIELD, offset: 4, flags: 0, kind: 1 },
        { hash: ENABLED_FIELD, offset: 8, flags: 0, kind: 1 },
      ],
      rows: [
        { rowId: 0x437d0fbf, cells: [0, 0x61bf1fd2, 1], texts: [null, null, null] },
        { rowId: 0x92d117d2, cells: [1, 0x16b82f44, 1], texts: [null, null, null] },
      ],
    },
  };
}

function status(overrides: Partial<GuiPackStatus>): GuiPackStatus {
  return {
    dplid: 1,
    source: "workspace",
    typeField: 1000,
    fileCount: 3,
    name: null,
    folderPath: null,
    structureJsonPath: null,
    fhm2dPath: null,
    previewNutexbPath: null,
    ...overrides,
  };
}

describe("guiPackModel", () => {
  it("formats pack ids and signed HUD type ids", () => {
    expect(formatDplid(0x61bf1fd2)).toBe("0x61BF1FD2");
    expect(formatHudTypeId(0xff85c66d)).toEqual({ signed: -8010131, hex: "0xFF85C66D" });
  });

  it("parses only 8-digit hex pack ids", () => {
    expect(parseDplidInput("0xb13a12ef")).toBe(0xb13a12ef);
    expect(parseDplidInput("B13A12EF")).toBe(0xb13a12ef);
    expect(parseDplidInput("123")).toBeNull();
    expect(parseDplidInput("0xZZZZZZZZ")).toBeNull();
  });

  it("emits edits only for changed cells", () => {
    const document = hudList();
    const draft = {
      [draftKey(0x437d0fbf, PACK_FIELD)]: 0x61bf1fd2,
      [draftKey(0x92d117d2, PACK_FIELD)]: 0x8fb17efe,
      [draftKey(0x92d117d2, ENABLED_FIELD)]: 0,
    };
    expect(cellEditsFromDraft(document, draft)).toEqual([
      { rowId: 0x92d117d2, fieldHash: PACK_FIELD, value: 0x8fb17efe },
      { rowId: 0x92d117d2, fieldHash: ENABLED_FIELD, value: 0 },
    ]);
    expect(columnIndex(document, PACK_FIELD)).toBe(1);
    expect(() => columnIndex(document, 0x1234)).toThrow("no column");
  });

  it("emits hudidtable edits only for changed rows", () => {
    const document: HudIdTableDocument = {
      filePath: "0.bin",
      table: { fileSize: 0, recordSize: 4, rows: [{ key: 1, words: [0xb13a12ef] }, { key: 2, words: [5] }] },
    };
    expect(hudEditsFromDraft(document, { 1: 0xb13a12ef, 2: 6 })).toEqual([{ key: 2, dplid: 6 }]);
  });

  it("builds consumer keys and unique clone names", () => {
    expect(consumerKey("hud-list", 0x437d0fbf)).toBe("hud-list|0x437D0FBF");
    expect(defaultCloneStructureName("hud_000", new Set(["HUD_000_mod"]))).toBe("hud_000_mod2");
    expect(defaultCloneStructureName("", new Set())).toBe("gui_pack_mod");
  });

  it("classifies pack types and column mismatches", () => {
    expect(guiPackTypeLabel(31)).toBe("image");
    expect(guiPackTypeLabel(1000)).toBe("lmb");
    expect(guiPackTypeLabel(null)).toBe("other");
    expect(guiPackMismatch(status({}), 1000, false)).toBeNull();
    expect(guiPackMismatch(status({ typeField: 31 }), 1000, false)).toBe("type");
    expect(guiPackMismatch(status({ source: "missing", typeField: null }), 1000, false)).toBe("missing");
    expect(guiPackMismatch(status({ source: "empty", typeField: null }), 1000, false)).toBe("empty");
    expect(guiPackMismatch(status({ source: "empty", typeField: null }), 1000, true)).toBeNull();
  });

  it("matches rows by any visible value", () => {
    expect(matchesRowQuery("", [1])).toBe(true);
    expect(matchesRowQuery("hud_0", ["hud_001", null])).toBe(true);
    expect(matchesRowQuery("x", [1, undefined])).toBe(false);
  });
});
