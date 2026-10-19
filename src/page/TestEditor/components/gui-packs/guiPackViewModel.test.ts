import { describe, expect, it, vi } from "vitest";

import { draftKey } from "@/services/guiPacks/guiPackModel";
import type { GuiPackStatus, GuiTableDocument, HudIdTableDocument } from "@/services/guiPacks/guiPackTypes";
import type { Fhm2dNameMappingEntry } from "@/utils/fhm2dNameMapping";

import {
  buildGuiPackContext,
  COLLECTION_TABLE_IDS,
  exportPngNames,
  filterGuiPackCandidates,
  GUI_TABLE_CONTENT_IDS,
  guiPackConvertDir,
  guiContentPackIdentity,
  guiPackIdentity,
  guiTableRowViews,
  HUD_LIST_DEFAULT_ROW,
  HUD_SKIN_TABLE_IDS,
  hudIdRowViews,
  mergeGuiPackCandidates,
  pngFileNameFor,
  requestExtractedPackRepack,
  withTypedPackId,
} from "./guiPackViewModel";

const NUMBER_FIELD = 0x1111d441;
const PACK_FIELD = 0x338558b9;
const ENABLED_FIELD = 0xfe2e83d0;

function hudList(): GuiTableDocument {
  return {
    spec: {
      id: "hud-list",
      packHash: 0x54440854,
      fileIndex: 0,
      numberField: NUMBER_FIELD,
      enabledField: ENABLED_FIELD,
      labelField: null,
      packFields: [{ hash: PACK_FIELD, label: "dpl_id", requiredType: 1000, allowZero: false }],
    },
    filePath: "hud_list.bin",
    table: {
      fileSize: 0,
      rowSize: 12,
      columns: [
        { hash: NUMBER_FIELD, offset: 0, flags: 0, kind: 1 },
        { hash: PACK_FIELD, offset: 4, flags: 0, kind: 1 },
        { hash: ENABLED_FIELD, offset: 8, flags: 0, kind: 1 },
      ],
      rows: [
        { rowId: 0x20, cells: [7, 0xaaaa0001, 1], texts: [null, null, null] },
        { rowId: HUD_LIST_DEFAULT_ROW, cells: [0, 0x61bf1fd2, 1], texts: [null, null, null] },
        { rowId: 0x10, cells: [3, 0x61bf1fd2, 0], texts: [null, null, null] },
      ],
    },
  };
}

function nameEntry(hashName: string, name: string, routePrefix: string | null): Fhm2dNameMappingEntry {
  return {
    hashName,
    name,
    routeId: null,
    routePrefix,
    source: "test",
    confidence: "manual-override",
    packagePath: routePrefix ? `${routePrefix}/flash/${name}` : null,
    gameRelativePath: null,
    categoryPath: null,
    aliases: [],
    sourcePathCount: 0,
    matchedPathCount: 0,
  };
}

describe("table ids", () => {
  it("maps every editable table to a workspace content pack", () => {
    for (const id of [...HUD_SKIN_TABLE_IDS, ...COLLECTION_TABLE_IDS]) {
      expect(GUI_TABLE_CONTENT_IDS[id]).toBeTruthy();
    }
    expect(new Set([...HUD_SKIN_TABLE_IDS, ...COLLECTION_TABLE_IDS]).size).toBe(
      Object.keys(GUI_TABLE_CONTENT_IDS).length,
    );
  });
});

describe("buildGuiPackContext", () => {
  it("names the first missing folder", () => {
    expect(buildGuiPackContext("", "D:/dpl", null)).toEqual({ ok: false, missing: "workspace" });
    expect(buildGuiPackContext("D:/ws", "  ", null)).toEqual({ ok: false, missing: "dplcache" });
  });

  it("trims folders and drops an empty OB mod folder", () => {
    expect(buildGuiPackContext(" D:/ws ", "D:/dpl", " ")).toEqual({
      ok: true,
      context: { workspaceRoot: "D:/ws", dplCachePath: "D:/dpl", obModPath: null },
    });
  });
});

describe("guiTableRowViews", () => {
  it("sorts by number and applies the draft", () => {
    const draft = {
      [draftKey(0x10, PACK_FIELD)]: 0xbbbb0002,
      [draftKey(0x10, ENABLED_FIELD)]: 1,
    };
    const rows = guiTableRowViews(hudList(), draft);
    expect(rows.map((row) => row.number)).toEqual([0, 3, 7]);
    expect(rows[1]).toMatchObject({
      rowId: 0x10,
      enabled: true,
      enabledChanged: true,
      packs: [{ dplid: 0xbbbb0002, changed: true }],
    });
    expect(rows[2].packs[0]).toMatchObject({ dplid: 0xaaaa0001, changed: false });
  });

  it("locks the enabled flag of the default HUD skin row only", () => {
    const rows = guiTableRowViews(hudList(), {});
    expect(rows.find((row) => row.rowId === HUD_LIST_DEFAULT_ROW)?.enabledLocked).toBe(true);
    expect(rows.filter((row) => row.enabledLocked)).toHaveLength(1);
  });
});

describe("hudIdRowViews", () => {
  const document: HudIdTableDocument = {
    filePath: "0.bin",
    table: {
      fileSize: 0,
      recordSize: 4,
      rows: [
        { key: 0x6e50ae75, words: [0xb13a12ef] },
        { key: 0xa6ecd037, words: [0x12345678] },
      ],
    },
  };

  it("formats ids, applies the draft and marks rows of absent packs read-only", () => {
    const missing: GuiPackStatus = {
      dplid: 0x12345678,
      source: "missing",
      typeField: null,
      fileCount: null,
      name: null,
      folderPath: null,
      structureJsonPath: null,
      fhm2dPath: null,
      previewNutexbPath: null,
    };
    const rows = hudIdRowViews(document, { [0x6e50ae75]: 0xc0ffee00 }, new Map([[0x12345678, missing]]));
    expect(rows[0]).toMatchObject({ signed: 1850781301, dplid: 0xc0ffee00, changed: true, readOnly: false });
    expect(rows[1]).toMatchObject({ signed: -1494429641, hex: "0xA6ECD037", readOnly: true });
  });
});

describe("GUI pack candidates", () => {
  const candidates = mergeGuiPackCandidates(
    [{ hash: 0x61bf1fd2, name: "hud_000", workspaceRelative: "009gui/flash/hud_000", previewNutexbPath: null }],
    [
      nameEntry("0x61BF1FD2", "hud_000_mapped", "009gui"),
      nameEntry("0x0000BEEF", "ms_ms_l_gundam", "009gui"),
      nameEntry("0x00000ABC", "stage_x", "001stage"),
    ],
  );

  it("keeps workspace packs first and skips other routes", () => {
    expect(candidates.map((candidate) => candidate.name)).toEqual(["hud_000", "ms_ms_l_gundam"]);
    expect(candidates[0].inWorkspace).toBe(true);
  });

  it("adds a typed pack id that the search did not find", () => {
    const nameOf = (dplid: number) => `pack ${dplid}`;
    expect(withTypedPackId(candidates, "0x12345678", nameOf).map((c) => c.dplid)).toEqual([
      0x12345678,
      0x61bf1fd2,
      0xbeef,
    ]);
    expect(withTypedPackId(candidates, "61BF1FD2", nameOf)).toHaveLength(2);
    expect(withTypedPackId(candidates, "00000000", nameOf)).toHaveLength(2);
  });

  it("filters by name, hex id and workspace", () => {
    expect(filterGuiPackCandidates(candidates, "0000beef", false).map((c) => c.dplid)).toEqual([0xbeef]);
    expect(filterGuiPackCandidates(candidates, "", true).map((c) => c.dplid)).toEqual([0x61bf1fd2]);
    expect(filterGuiPackCandidates(candidates, "gundam", true)).toEqual([]);
  });
});

describe("paths", () => {
  it("builds the repack identity of an extracted pack", () => {
    expect(
      guiPackIdentity({ structureJsonPath: "D:\\ws\\009gui\\x\\hud_mod_structure.json", folderPath: "D:\\ws\\009gui\\x\\hud_mod" }),
    ).toMatchObject({ prefix: "009gui", hashFolderName: "hud_mod", packKey: "D:\\ws\\009gui\\x\\hud_mod_structure.json" });
  });

  it("offers a single-pack identity only after the pack is extracted", () => {
    const extracted = {
      source: "workspace" as const,
      folderPath: "D:\\ws\\009gui\\x\\hud_mod",
      structureJsonPath: "D:\\ws\\009gui\\x\\hud_mod_structure.json",
    };
    expect(guiContentPackIdentity(extracted)).toMatchObject({ hashFolderName: "hud_mod", prefix: "009gui" });
    expect(guiContentPackIdentity({ ...extracted, source: "dplcache" })).toBeNull();
    expect(guiContentPackIdentity({ ...extracted, folderPath: null })).toBeNull();
    expect(guiContentPackIdentity({ ...extracted, structureJsonPath: "  " })).toBeNull();

    const onRequest = vi.fn();
    expect(requestExtractedPackRepack({ ...extracted, source: "obMod" }, onRequest)).toBeUndefined();
    requestExtractedPackRepack(extracted, onRequest)?.();
    expect(onRequest).toHaveBeenCalledWith(expect.objectContaining({ hashFolderName: "hud_mod" }));
  });

  it("joins the convert folder and PNG names", () => {
    expect(guiPackConvertDir("D:\\ws\\pack\\")).toBe("D:\\ws\\pack\\__convert");
    expect(guiPackConvertDir("/ws/pack")).toBe("/ws/pack/__convert");
    expect(pngFileNameFor("tex_01.nutexb")).toBe("tex_01.png");
  });

  it("prefixes export names with the file index only when names collide", () => {
    expect(exportPngNames([{ fileIndex: 0, fileName: "a.nutexb" }, { fileIndex: 3, fileName: "b.nutexb" }])).toEqual([
      "a.png",
      "b.png",
    ]);
    expect(exportPngNames([{ fileIndex: 0, fileName: "a.nutexb" }, { fileIndex: 12, fileName: "A.nutexb" }])).toEqual([
      "000_a.png",
      "012_A.png",
    ]);
  });
});
