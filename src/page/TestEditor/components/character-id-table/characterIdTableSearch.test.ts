import { describe, expect, it } from "vitest";

import type { CharacterIdTableData } from "@/models/characterIdTable";

import {
  characterIdTableRowMatchesSearch,
  filterCharacterIdTableRows,
} from "./characterIdTableSearch";

function createRow(overrides: Partial<CharacterIdTableData> = {}): CharacterIdTableData {
  return {
    CharacterId: 100,
    Model: 0x036b9e67,
    Effect: 123,
    Sound: 0,
    Param: 0,
    Msc: 0,
    Motion: 0,
    ...overrides,
  };
}

describe("characterIdTableSearch", () => {
  it("searches names, aliases and pilots without returning every row for Chinese text", () => {
    const rows = [createRow(), createRow({ CharacterId: 5001001 })];
    for (const term of ["Ｖ２高达", "V2 Gundam", "胜利二号高达", "V2ガンダム", "ウッソ"]) {
      expect(filterCharacterIdTableRows(rows, term).map(item => item.idx)).toEqual([1]);
    }
    expect(filterCharacterIdTableRows(rows, "没有这个机体")).toEqual([]);
  });

  it("combines filters and search while retaining original edit indexes", () => {
    const rows = [createRow({ Motion: 1 }), createRow({ CharacterId: 5001001, Model: 0 })];
    expect(filterCharacterIdTableRows(rows, "", "unnamed").map(item => item.idx)).toEqual([0]);
    for (const filter of ["named", "noModel", "noMotion"] as const) {
      expect(filterCharacterIdTableRows(rows, "v2", filter).map(item => item.idx)).toEqual([1]);
    }
  });

  it("can find a shared model file without filling in a character name", () => {
    const rows = [createRow({ CharacterId: 1014001, Model: 0xdbf5fb3f | 0 })];
    expect(filterCharacterIdTableRows(rows, "014GOUFRN", "unnamed")).toHaveLength(1);
    expect(filterCharacterIdTableRows(rows, "014GOUFRN", "named")).toHaveLength(0);
  });

  it("matches character id by decimal", () => {
    const row = createRow();
    expect(characterIdTableRowMatchesSearch(row, "100")).toBe(true);
    expect(characterIdTableRowMatchesSearch(row, "10")).toBe(true);
    expect(characterIdTableRowMatchesSearch(row, "999")).toBe(false);
  });

  it("matches asset fields by hash hex", () => {
    const row = createRow();
    expect(characterIdTableRowMatchesSearch(row, "0x036B9E67")).toBe(true);
    expect(characterIdTableRowMatchesSearch(row, "036b9e67")).toBe(true);
    expect(characterIdTableRowMatchesSearch(row, "9e67")).toBe(true);
  });

  it("matches asset fields by int32 and spaced hex display", () => {
    const decimalRow = createRow({ Effect: 123 });
    expect(characterIdTableRowMatchesSearch(decimalRow, "123")).toBe(true);
    expect(characterIdTableRowMatchesSearch(decimalRow, "7b")).toBe(true);

    const hexRow = createRow({ Effect: 0x89abcdef });
    expect(characterIdTableRowMatchesSearch(hexRow, "89 ab cd ef")).toBe(true);
    expect(characterIdTableRowMatchesSearch(hexRow, "0x89ABCDEF")).toBe(true);
  });

  it("filters rows across all columns", () => {
    const rows = [
      createRow({ CharacterId: 1, Model: 10 }),
      createRow({ CharacterId: 2, Model: 0xdeadbeef }),
      createRow({ CharacterId: 3, Motion: 42 }),
    ];

    expect(filterCharacterIdTableRows(rows, "deadbeef").map((item) => item.idx)).toEqual([1]);
    expect(filterCharacterIdTableRows(rows, "42").map((item) => item.idx)).toEqual([2]);
    expect(filterCharacterIdTableRows(rows, "").map((item) => item.idx)).toEqual([0, 1, 2]);
  });
});
