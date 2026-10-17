import { findFhm2dNameMapping } from "@/utils/fhm2dNameMapping";

import {
  GUI_TYPE_IMAGE,
  GUI_TYPE_LMB,
  type GuiCellEdit,
  type GuiPackStatus,
  type GuiTableDocument,
  type HudIdTableDocument,
  type HudIdTableEdit,
} from "./guiPackTypes";

export function formatDplid(value: number): string {
  return `0x${(value >>> 0).toString(16).toUpperCase().padStart(8, "0")}`;
}

export function formatHudTypeId(key: number): { signed: number; hex: string } {
  return { signed: key | 0, hex: formatDplid(key) };
}

/** Parse an 8-digit hex pack id, with or without `0x`. */
export function parseDplidInput(text: string): number | null {
  const trimmed = text.trim();
  const hex = trimmed.startsWith("0x") || trimmed.startsWith("0X") ? trimmed.slice(2) : trimmed;
  if (!/^[0-9a-fA-F]{8}$/.test(hex)) return null;
  return Number.parseInt(hex, 16) >>> 0;
}

export function columnIndex(document: GuiTableDocument, hash: number): number {
  const index = document.table.columns.findIndex((column) => column.hash === hash);
  if (index < 0) {
    throw new Error(`${document.spec.id} has no column ${formatDplid(hash)}`);
  }
  return index;
}

export function draftKey(rowId: number, fieldHash: number): string {
  return `${rowId >>> 0}:${fieldHash >>> 0}`;
}

/** Edits for every draft cell whose value differs from the loaded table. */
export function cellEditsFromDraft(
  document: GuiTableDocument,
  draft: Readonly<Record<string, number>>,
): GuiCellEdit[] {
  const edits: GuiCellEdit[] = [];
  for (const row of document.table.rows) {
    document.table.columns.forEach((column, index) => {
      const value = draft[draftKey(row.rowId, column.hash)];
      if (value === undefined || value >>> 0 === row.cells[index] >>> 0) return;
      edits.push({ rowId: row.rowId >>> 0, fieldHash: column.hash >>> 0, value: value >>> 0 });
    });
  }
  return edits;
}

export function hudEditsFromDraft(
  document: HudIdTableDocument,
  draft: Readonly<Record<number, number>>,
): HudIdTableEdit[] {
  return document.table.rows
    .filter((row) => draft[row.key] !== undefined && draft[row.key] >>> 0 !== (row.words[0] ?? 0) >>> 0)
    .map((row) => ({ key: row.key >>> 0, dplid: draft[row.key] >>> 0 }));
}

export function guiPackDisplayName(dplid: number, status?: GuiPackStatus | null): string {
  if (status?.name) return status.name;
  return findFhm2dNameMapping(formatDplid(dplid), { routePrefix: "009gui" })?.name ?? formatDplid(dplid);
}

/** `009gui/...` package path of a pack, from the workspace name map. */
export function guiPackPackagePath(dplid: number): string | null {
  return findFhm2dNameMapping(formatDplid(dplid), { routePrefix: "009gui" })?.packagePath ?? null;
}

export function consumerKey(tableId: string, rowId: number): string {
  return `${tableId}|${formatDplid(rowId)}`;
}

/** `<donor>_mod`, then `<donor>_mod2`, … — the first name not already used. */
export function defaultCloneStructureName(donorName: string, occupied: ReadonlySet<string>): string {
  const base = donorName.trim() || "gui_pack";
  const used = new Set([...occupied].map((name) => name.toLowerCase()));
  for (let n = 1; ; n += 1) {
    const candidate = n === 1 ? `${base}_mod` : `${base}_mod${n}`;
    if (!used.has(candidate.toLowerCase())) return candidate;
  }
}

export type GuiPackTypeLabel = "image" | "lmb" | "other";

export function guiPackTypeLabel(typeField: number | null): GuiPackTypeLabel {
  if (typeField === GUI_TYPE_IMAGE) return "image";
  if (typeField === GUI_TYPE_LMB) return "lmb";
  return "other";
}

/** Why a pack cannot go into a column, or `null` when it fits. */
export function guiPackMismatch(
  status: GuiPackStatus,
  requiredType: number,
  allowZero: boolean,
): "empty" | "missing" | "type" | null {
  if (status.source === "empty") return allowZero ? null : "empty";
  if (status.source === "missing") return "missing";
  return status.typeField === requiredType ? null : "type";
}

export function matchesRowQuery(
  query: string,
  values: ReadonlyArray<string | number | null | undefined>,
): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return values.some((value) => value !== null && value !== undefined && String(value).toLowerCase().includes(needle));
}
