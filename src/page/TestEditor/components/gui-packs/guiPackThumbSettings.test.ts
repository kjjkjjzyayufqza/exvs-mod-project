import { describe, expect, it } from "vitest";

import {
  DEFAULT_GUI_PACK_THUMB_SIZE,
  guiPackColumnMinRem,
  guiPackRowHeight,
  guiPackThumbDecodeSize,
  MAX_GUI_PACK_THUMB_SIZE,
  MIN_GUI_PACK_THUMB_SIZE,
  normalizeGuiPackThumbSize,
} from "./guiPackThumbSettings";

describe("guiPackThumbSettings", () => {
  it("defaults to a larger thumbnail than the old fixed 40px", () => {
    expect(DEFAULT_GUI_PACK_THUMB_SIZE).toBeGreaterThan(40);
    expect(normalizeGuiPackThumbSize(undefined)).toBe(DEFAULT_GUI_PACK_THUMB_SIZE);
    expect(normalizeGuiPackThumbSize("not a size")).toBe(DEFAULT_GUI_PACK_THUMB_SIZE);
    expect(normalizeGuiPackThumbSize("")).toBe(DEFAULT_GUI_PACK_THUMB_SIZE);
  });

  it("clamps to the slider range and snaps to its step", () => {
    expect(normalizeGuiPackThumbSize(4)).toBe(MIN_GUI_PACK_THUMB_SIZE);
    expect(normalizeGuiPackThumbSize(9999)).toBe(MAX_GUI_PACK_THUMB_SIZE);
    expect(normalizeGuiPackThumbSize(101)).toBe(104);
    expect(normalizeGuiPackThumbSize("120")).toBe(120);
  });

  it("derives row height, column width and decode size from the thumbnail", () => {
    expect(guiPackRowHeight(96)).toBe(112);
    expect(guiPackColumnMinRem(40)).toBe(17);
    expect(guiPackColumnMinRem(160)).toBe(22);
    expect([guiPackThumbDecodeSize(48), guiPackThumbDecodeSize(96), guiPackThumbDecodeSize(192)]).toEqual([128, 256, 384]);
  });
});
