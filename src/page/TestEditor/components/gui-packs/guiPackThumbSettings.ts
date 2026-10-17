/** Thumbnail edge (px) of every GUI pack list row; persisted in settings.json. */
export const GUI_PACK_THUMB_SIZE_SETTING_KEY = "guiPackThumbSize";
const GUI_PACK_THUMB_SIZE_MIRROR_KEY = "guiPacks:thumbSize";

export const MIN_GUI_PACK_THUMB_SIZE = 40;
export const MAX_GUI_PACK_THUMB_SIZE = 192;
export const GUI_PACK_THUMB_SIZE_STEP = 8;
export const DEFAULT_GUI_PACK_THUMB_SIZE = 96;

/** Vertical padding around the thumbnail inside a row. */
const ROW_PADDING_PX = 16;
/** Name, id, source badge and the three row actions next to the thumbnail. */
const PACK_COLUMN_TEXT_REM = 12;
const MIN_PACK_COLUMN_REM = 17;

export function normalizeGuiPackThumbSize(value: unknown): number {
  const numeric = typeof value === "string" && value.trim() !== "" ? Number(value) : value;
  if (typeof numeric !== "number" || !Number.isFinite(numeric)) return DEFAULT_GUI_PACK_THUMB_SIZE;
  const stepped = Math.round(numeric / GUI_PACK_THUMB_SIZE_STEP) * GUI_PACK_THUMB_SIZE_STEP;
  return Math.min(MAX_GUI_PACK_THUMB_SIZE, Math.max(MIN_GUI_PACK_THUMB_SIZE, stepped));
}

export function readGuiPackThumbSizeMirror(): number {
  try {
    return normalizeGuiPackThumbSize(window.localStorage.getItem(GUI_PACK_THUMB_SIZE_MIRROR_KEY));
  } catch {
    return DEFAULT_GUI_PACK_THUMB_SIZE;
  }
}

export function writeGuiPackThumbSizeMirror(size: number): void {
  try {
    window.localStorage.setItem(GUI_PACK_THUMB_SIZE_MIRROR_KEY, String(normalizeGuiPackThumbSize(size)));
  } catch {
    // localStorage may be unavailable; the Tauri store remains authoritative.
  }
}

export function guiPackRowHeight(thumbSize: number): number {
  return thumbSize + ROW_PADDING_PX;
}

/** Minimum width (rem) of a pack column so a large thumbnail leaves room for its text and actions. */
export function guiPackColumnMinRem(thumbSize: number): number {
  return Math.max(MIN_PACK_COLUMN_REM, thumbSize / 16 + PACK_COLUMN_TEXT_REM);
}

/**
 * Decode size of a thumbnail texture: a few fixed steps, so dragging the size
 * slider re-decodes only when a step is crossed, and the image stays sharp on
 * 2x displays.
 */
export function guiPackThumbDecodeSize(thumbSize: number): number {
  if (thumbSize <= 64) return 128;
  if (thumbSize <= 128) return 256;
  return 384;
}
