import { invoke } from "@tauri-apps/api/core";

export interface GuiFontCharsetCoverage {
  name: string;
  total: number;
  present: number;
}

export interface GuiFontPackInfo {
  structureJsonPath: string;
  name: string;
  style: string;
  nameHash: string;
  em: number;
  lineHeight: number;
  ascent: number;
  descent: number;
  glyphCount: number;
  kernPairs: number;
  atlasWidth: number;
  atlasHeight: number;
  /** Glyph count of the kept original when the pack has been extended. */
  originalGlyphCount: number | null;
  coverage: GuiFontCharsetCoverage[];
}

export interface GuiFontSourceCount {
  font: string;
  glyphs: number;
}

export interface GuiFontExtensionResult {
  structureJsonPath: string;
  originalGlyphs: number;
  glyphs: number;
  addedBySource: GuiFontSourceCount[];
  originalAtlasHeight: number;
  atlasHeight: number;
  gradientFirstRow: number;
  gradient: number[];
}

export interface GuiFontExtensionReport {
  specPath: string;
  requestedCodePoints: number;
  fonts: GuiFontExtensionResult[];
}

export function inspectGuiFontPack(structureJsonPath: string): Promise<GuiFontPackInfo> {
  return invoke<GuiFontPackInfo>("inspect_gui_font_pack", { structureJsonPath });
}

/** Draw the glyphs a font extension spec asks for into its font packs (rebuilt from their originals). */
export function extendGuiFonts(specPath: string): Promise<GuiFontExtensionReport> {
  return invoke<GuiFontExtensionReport>("extend_gui_fonts", { specPath });
}
