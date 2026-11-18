import { formatHash } from "@/models/commandTable";
import { readObfLabelAtOffset } from "../../utils/mscParamLabelResolver";
import type { TypedFieldValue, TypedParamEntry, TypedParamFile } from "./typedParamTypes";

export interface TypedParamEntryRow {
  entry: TypedParamEntry;
  index: number;
  entryId: number;
}

export type TypedParamEntryOrigin = "loaded" | "copied" | "blank";

export interface TypedParamEntryEditorMeta {
  origin: TypedParamEntryOrigin;
  sourceEntryId?: number;
  sourceIndex?: number;
  isDirty: boolean;
}

export function createInitialEntryEditorMeta(entryCount: number): TypedParamEntryEditorMeta[] {
  return Array.from({ length: entryCount }, () => ({
    origin: "loaded",
    isDirty: false,
  }));
}

export function removeEntryEditorMetaAt(
  meta: TypedParamEntryEditorMeta[],
  index: number,
): TypedParamEntryEditorMeta[] {
  return meta.filter((_, rowIndex) => rowIndex !== index);
}

export function appendEntryEditorMeta(
  meta: TypedParamEntryEditorMeta[],
  next: TypedParamEntryEditorMeta,
): TypedParamEntryEditorMeta[] {
  return [...meta, next];
}

export function markEntryEditorMetaDirty(
  meta: TypedParamEntryEditorMeta[],
  index: number,
): TypedParamEntryEditorMeta[] {
  if (index < 0 || index >= meta.length) return meta;
  return meta.map((item, rowIndex) =>
    rowIndex === index ? { ...item, isDirty: true } : item,
  );
}

export function shiftHighlightedEntryIndices(indices: Set<number>, deletedIndex: number): Set<number> {
  const next = new Set<number>();
  indices.forEach((entryIndex) => {
    if (entryIndex === deletedIndex) return;
    next.add(entryIndex > deletedIndex ? entryIndex - 1 : entryIndex);
  });
  return next;
}

export interface HexPreviewRow {
  offset: string;
  hex: string;
  ascii: string;
}

export interface TypedEntryHexPreview {
  entryId: number;
  bytes: number[];
  rows: HexPreviewRow[];
}

export interface TypedEntryFieldLayout {
  key: string;
  offset: number;
  kind: number;
}

export type ParseHexPreviewResult =
  | { ok: true; bytes: number[] }
  | { ok: false; error: string };

function normalizeSearchText(value: string): string {
  return value.toLowerCase().replace(/^0x/, "").replace(/[^a-z0-9.-]/g, "");
}

const TYPED_ENTRY_META_KEYS = new Set(["entryId", "extraCommands", "entrySize", "_gvsSourceRow"]);

export function isTypedEntryFieldKey(key: string): boolean {
  return !TYPED_ENTRY_META_KEYS.has(key);
}

function readableKey(key: string): string {
  return key.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[_-]+/g, " ").toLowerCase();
}

function cloneEntry(entry: TypedParamEntry): TypedParamEntry {
  return { ...entry };
}

export function readTypedEntryId(entry: TypedParamEntry, index: number): number {
  const raw = entry.entryId;
  if (typeof raw === "number" && Number.isFinite(raw)) {
    return raw >>> 0;
  }
  return index >>> 0;
}

export function sortTypedParamFileByUnsignedEntryId(data: TypedParamFile): TypedParamFile {
  const indexed = data.entries.map((entry, index) => ({
    entry,
    index,
    id: readTypedEntryId(entry, index),
  }))
  indexed.sort((left, right) => {
    if (left.id !== right.id) return left.id < right.id ? -1 : 1
    return left.index - right.index
  })
  const entries = indexed.map((row) => row.entry)
  const entryIds = indexed.map((row) => row.id)
  return { ...data, entries, entryIds }
}

function readNonEmptyStringField(entry: TypedParamEntry, key: string): string | null {
  const raw = entry[key];
  if (typeof raw !== "string") return null;
  const trimmed = raw.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function readNumericField(entry: TypedParamEntry, key: string): number | null {
  const raw = entry[key];
  return typeof raw === "number" && Number.isFinite(raw) ? raw >>> 0 : null;
}

function decodeLabelFromEntry(
  entry: TypedParamEntry,
  stringKeys: string[],
  offsetKeys: string[],
  fileBytes?: Uint8Array | null,
): string | null {
  for (const key of stringKeys) {
    const fromString = readNonEmptyStringField(entry, key);
    if (fromString) return fromString;
  }
  if (!fileBytes) return null;
  for (const key of offsetKeys) {
    const offset = readNumericField(entry, key);
    if (offset == null || offset === 0) continue;
    const decoded = readObfLabelAtOffset(fileBytes, offset);
    if (decoded) return decoded;
  }
  return null;
}

/**
 * List-row subtitles: actionLabel then resourceLabel.
 * Prefers already-decoded strings (speedparam); falls back to kind-7 absolute
 * offsets via trailing-pool file bytes (characterparam actionLabelOffset / resourceLabelOffset).
 */
export function readTypedEntryLabels(
  entry: TypedParamEntry,
  fileBytes?: Uint8Array | null,
): {
  actionLabel: string | null;
  resourceLabel: string | null;
} {
  return {
    actionLabel: decodeLabelFromEntry(
      entry,
      ["actionLabel", "actionLabelOffset"],
      ["actionLabelOffset", "actionLabel"],
      fileBytes,
    ),
    resourceLabel: decodeLabelFromEntry(
      entry,
      ["resourceLabel", "resourceLabelOffset"],
      ["resourceLabelOffset", "resourceLabel"],
      fileBytes,
    ),
  };
}

export function nextTypedEntryId(entries: TypedParamEntry[]): number {
  return (entries.reduce((acc, entry, index) => Math.max(acc, readTypedEntryId(entry, index)), 0) + 1) >>> 0;
}

export function createCopyAsNewTypedParamEntry(entries: TypedParamEntry[], sourceIndex: number): TypedParamEntry | null {
  const source = entries[sourceIndex] ?? entries[0];
  if (!source) return null;
  const created = cloneEntry(source);
  created.entryId = nextTypedEntryId(entries);
  return created;
}

export function createBlankTypedParamEntry(entries: TypedParamEntry[], sourceIndex: number, emptyTemplate?: TypedParamEntry): TypedParamEntry | null {
  const source = entries[sourceIndex] ?? entries[0] ?? (entries.length === 0 ? emptyTemplate : undefined);
  if (!source) return null;
  const nextId = nextTypedEntryId(entries);
  const created: TypedParamEntry = {};
  Object.entries(source).forEach(([key, value]) => {
    if (key === "_gvsSourceRow") {
      created[key] = null;
      return;
    }
    if (key === "entryId") {
      created[key] = nextId;
      return;
    }
    if (typeof value === "number") {
      created[key] = 0;
      return;
    }
    if (typeof value === "boolean") {
      created[key] = false;
      return;
    }
    if (typeof value === "string") {
      created[key] = "";
      return;
    }
    created[key] = null;
  });
  if (created.entryId === undefined) {
    created.entryId = nextId;
  }
  return created;
}

function valueSearchCandidates(value: TypedFieldValue): string[] {
  if (typeof value === "number") {
    const candidates = [String(value), formatHash(value >>> 0)];
    const bytes = new Uint8Array(4);
    const view = new DataView(bytes.buffer);
    view.setUint32(0, value >>> 0, false);
    candidates.push(Array.from(bytes).map((byte) => byte.toString(16).padStart(2, "0")).join(" "));
    return candidates;
  }
  if (typeof value === "boolean") return [value ? "true" : "false"];
  if (value === null) return ["null"];
  return [value];
}

const EMPTY_HIGHLIGHTED_ENTRY_IDS: ReadonlySet<number> = new Set();

function typedParamRowMatchesQuery(row: TypedParamEntryRow, trimmed: string): boolean {
  if (!trimmed) return true;
  if (trimmed.startsWith("#")) {
    const indexQuery = trimmed.slice(1).trim();
    return String(row.index).includes(indexQuery);
  }
  const normalizedQuery = normalizeSearchText(trimmed);
  const baseCandidates = [
    `#${row.index}`,
    String(row.index),
    String(row.entryId),
    formatHash(row.entryId),
  ];
  if (baseCandidates.some((candidate) => normalizeSearchText(candidate).includes(normalizedQuery))) {
    return true;
  }
  return Object.entries(row.entry).some(([key, value]) => {
    const candidates = [key, readableKey(key), ...valueSearchCandidates(value)];
    return candidates.some((candidate) => normalizeSearchText(candidate).includes(normalizedQuery));
  });
}

/**
 * Highlighted rows stay visible and form a prefix, including when the query
 * does not match them. Non-highlighted rows keep their relative order.
 */
export function filterTypedParamEntryRows(
  entries: TypedParamEntry[],
  query: string,
  highlightedEntryIds?: ReadonlySet<number>,
): TypedParamEntryRow[] {
  const rows = entries.map((entry, index) => ({
    entry,
    index,
    entryId: readTypedEntryId(entry, index),
  }));
  const highlighted = highlightedEntryIds ?? EMPTY_HIGHLIGHTED_ENTRY_IDS;
  const trimmed = query.trim();
  const visible =
    highlighted.size === 0
      ? trimmed
        ? rows.filter((row) => typedParamRowMatchesQuery(row, trimmed))
        : rows
      : rows.filter((row) => highlighted.has(row.entryId) || typedParamRowMatchesQuery(row, trimmed));

  if (highlighted.size === 0) return visible;

  const starred: TypedParamEntryRow[] = [];
  const rest: TypedParamEntryRow[] = [];
  for (const row of visible) {
    if (highlighted.has(row.entryId)) starred.push(row);
    else rest.push(row);
  }
  return starred.length === 0 ? visible : [...starred, ...rest];
}

function fieldSpecOffset(spec: Record<string, number> | undefined, fallback: number): number {
  if (!spec) return fallback;
  return spec.entryOffset ?? spec.offset ?? fallback;
}

function fieldSpecKind(spec: Record<string, number> | undefined): number {
  return spec?.kind ?? 1;
}

function numericValue(value: TypedFieldValue): number {
  if (typeof value === "number" && Number.isFinite(value)) return value;
  if (typeof value === "boolean") return value ? 1 : 0;
  if (typeof value === "string") {
    const parsed = Number(value);
    return Number.isFinite(parsed) ? parsed : 0;
  }
  return 0;
}

function readFieldBytes(bytes: number[], offset: number, kind: number): number {
  const view = new DataView(Uint8Array.from(bytes).buffer);
  if (kind === 5) {
    return view.getFloat32(offset, true);
  }
  if (kind === 2) {
    return view.getInt32(offset, true);
  }
  return view.getUint32(offset, true);
}

function writeFieldBytes(bytes: number[], offset: number, kind: number, value: TypedFieldValue): void {
  const buffer = new ArrayBuffer(4);
  const view = new DataView(buffer);
  const n = numericValue(value);
  if (kind === 5) {
    view.setFloat32(0, n, true);
  } else if (kind === 2) {
    view.setInt32(0, n | 0, true);
  } else {
    view.setUint32(0, n >>> 0, true);
  }
  const raw = Array.from(new Uint8Array(buffer));
  for (let i = 0; i < raw.length; i += 1) {
    bytes[offset + i] = raw[i] ?? 0;
  }
}

function formatHexPreviewRows(bytes: number[]): HexPreviewRow[] {
  const rows: HexPreviewRow[] = [];
  for (let offset = 0; offset < bytes.length; offset += 16) {
    const chunk = bytes.slice(offset, offset + 16);
    const hexBytes = chunk.map((byte) => byte.toString(16).toUpperCase().padStart(2, "0"));
    const asciiChars = chunk.map((byte) => (byte >= 32 && byte <= 126 ? String.fromCharCode(byte) : "."));
    rows.push({
      offset: offset.toString(16).toUpperCase().padStart(8, "0"),
      hex: hexBytes.join(" "),
      ascii: asciiChars.join(""),
    });
  }
  return rows;
}

const LABEL_FIELD_HASH: Record<string, number> = {
  actionLabel: 0xe6213731,
  resourceLabel: 0xf3c4cae9,
  actionLabelOffset: 0xe6213731,
  resourceLabelOffset: 0xf3c4cae9,
};

export function buildTypedEntryFieldLayout(
  data: TypedParamFile,
  entryIndex: number,
): TypedEntryFieldLayout[] | null {
  const entry = data.entries[entryIndex];
  if (!entry) return null;
  const keys = Object.keys(entry).filter(isTypedEntryFieldKey);
  return keys.map((key, index) => {
    const labelHash = LABEL_FIELD_HASH[key];
    const byHash =
      labelHash != null
        ? data.fieldSpecs?.find((spec) => (spec.hash ?? 0) === labelHash)
        : undefined;
    const spec = byHash ?? data.fieldSpecs?.[index];
    const value = entry[key];
    const kind =
      typeof value === "string" ? 7 : fieldSpecKind(spec);
    return {
      key,
      offset: fieldSpecOffset(spec, index * 4),
      kind,
    };
  });
}

export function formatHexPreviewEditText(bytes: number[]): string {
  const rows: string[] = [];
  for (let offset = 0; offset < bytes.length; offset += 16) {
    const chunk = bytes.slice(offset, offset + 16);
    const hexBytes = chunk.map((byte) => byte.toString(16).toUpperCase().padStart(2, "0"));
    rows.push(hexBytes.join(" "));
  }
  return rows.join("\n");
}

export function parseHexPreviewEditText(text: string, expectedLength: number): ParseHexPreviewResult {
  const tokens = text.match(/[0-9A-Fa-f]{2}/g);
  if (!tokens || tokens.length === 0) {
    return { ok: false, error: "No hex bytes found in editor text." };
  }
  const bytes = tokens.map((token) => Number.parseInt(token, 16));
  if (bytes.length !== expectedLength) {
    return {
      ok: false,
      error: `Expected ${expectedLength} bytes, found ${bytes.length}.`,
    };
  }
  return { ok: true, bytes };
}

export function applyHexBytesToTypedEntry(
  entry: TypedParamEntry,
  fieldLayout: TypedEntryFieldLayout[],
  bytes: number[],
): TypedParamEntry {
  const next: TypedParamEntry = { ...entry };
  fieldLayout.forEach((field) => {
    next[field.key] = readFieldBytes(bytes, field.offset, field.kind);
  });
  return next;
}

export function buildTypedEntryHexPreview(data: TypedParamFile, entryIndex: number): TypedEntryHexPreview | null {
  const fieldLayout = buildTypedEntryFieldLayout(data, entryIndex);
  const entry = data.entries[entryIndex];
  if (!entry || !fieldLayout) return null;
  const size = fieldLayout.reduce((acc, field) => Math.max(acc, field.offset + 4), 0);
  const bytes = Array.from({ length: size }, () => 0);
  fieldLayout.forEach((field) => {
    writeFieldBytes(bytes, field.offset, field.kind, entry[field.key]);
  });
  return {
    entryId: readTypedEntryId(entry, entryIndex),
    bytes,
    rows: formatHexPreviewRows(bytes),
  };
}
