import { columnIndex, draftKey, formatDplid, formatHudTypeId, parseDplidInput } from "@/services/guiPacks/guiPackModel";
import type {
  GuiPackContext,
  GuiPackFieldSpec,
  GuiPackStatus,
  GuiTableDocument,
  HudIdTableDocument,
} from "@/services/guiPacks/guiPackTypes";
import type { WorkspaceContentId } from "@/services/testEditorWorkspace/contentCatalog";
import type { WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import type { Fhm2dNameMappingEntry } from "@/utils/fhm2dNameMapping";

/** `hud_list` row of skin number 0 (`hud_000`); it must stay enabled. */
export const HUD_LIST_DEFAULT_ROW = 0x437d0fbf;

/** Workspace content that holds each field table the GUI editors open. */
export const GUI_TABLE_CONTENT_IDS = {
  "hud-list": "hud-list",
  "shougou-titles": "shougou-list",
  "shougou-list-1": "shougou-list",
  "shougou-list-2": "shougou-list",
  "shougou-list-3": "shougou-list",
  "tag-list-0": "tag-list",
  "tag-list-1": "tag-list",
  "tag-list-2": "tag-list",
  "stamp-list": "stamp-list",
  "skill-list": "skill-list",
  "reward-images-0": "reward-image-list",
  "reward-images-1": "reward-image-list",
  "number-images": "number-image-list",
} as const satisfies Record<string, WorkspaceContentId>;

export type GuiTableId = keyof typeof GUI_TABLE_CONTENT_IDS;

export const HUD_SKIN_TABLE_IDS: readonly GuiTableId[] = ["hud-list"];

/**
 * Thumbnail file indexes per table, in order of preference. Battle HUD skin
 * packs (`hud_NNN`) show fileIndex 49, or fileIndex 0 when a pack has no 49.
 * Tables not listed use the workspace listing's default preview.
 */
export const GUI_TABLE_PREVIEW_FILE_INDEXES: Partial<Record<GuiTableId, readonly number[]>> = {
  "hud-list": [49, 0],
};

export const COLLECTION_TABLE_IDS: readonly GuiTableId[] = [
  "shougou-titles",
  "shougou-list-1",
  "shougou-list-2",
  "shougou-list-3",
  "tag-list-0",
  "tag-list-1",
  "tag-list-2",
  "stamp-list",
  "skill-list",
  "reward-images-0",
  "reward-images-1",
  "number-images",
];

export type GuiPackContextResult =
  | { ok: true; context: GuiPackContext }
  | { ok: false; missing: "workspace" | "dplcache" };

export function buildGuiPackContext(
  workspaceRoot: string | null | undefined,
  dplCachePath: string | null | undefined,
  obModPath: string | null | undefined,
): GuiPackContextResult {
  const workspace = (workspaceRoot ?? "").trim();
  if (!workspace) return { ok: false, missing: "workspace" };
  const dplcache = (dplCachePath ?? "").trim();
  if (!dplcache) return { ok: false, missing: "dplcache" };
  const obMod = (obModPath ?? "").trim();
  return { ok: true, context: { workspaceRoot: workspace, dplCachePath: dplcache, obModPath: obMod || null } };
}

export type GuiPackCellView = {
  field: GuiPackFieldSpec;
  dplid: number;
  changed: boolean;
};

export type GuiTableRowView = {
  rowId: number;
  number: number;
  label: string | null;
  /** `null` when the table has no enabled column. */
  enabled: boolean | null;
  enabledChanged: boolean;
  /** The enabled flag of this row may not be turned off. */
  enabledLocked: boolean;
  packs: GuiPackCellView[];
};

function draftValue(draft: Readonly<Record<string, number>>, rowId: number, hash: number, original: number): number {
  return (draft[draftKey(rowId, hash)] ?? original) >>> 0;
}

/** Rows of a field table with draft values applied, sorted by item number then row id. */
export function guiTableRowViews(
  document: GuiTableDocument,
  draft: Readonly<Record<string, number>>,
): GuiTableRowView[] {
  const { spec, table } = document;
  const numberIndex = columnIndex(document, spec.numberField);
  const labelIndex = spec.labelField === null ? null : columnIndex(document, spec.labelField);
  const enabledIndex = spec.enabledField === null ? null : columnIndex(document, spec.enabledField);
  const packIndexes = spec.packFields.map((field) => ({ field, index: columnIndex(document, field.hash) }));

  return table.rows
    .map((row) => {
      const enabledOriginal = enabledIndex === null ? null : row.cells[enabledIndex] >>> 0;
      const enabledValue =
        enabledIndex === null || spec.enabledField === null
          ? null
          : draftValue(draft, row.rowId, spec.enabledField, enabledOriginal ?? 0);
      return {
        rowId: row.rowId >>> 0,
        number: row.cells[numberIndex] >>> 0,
        label: labelIndex === null ? null : row.texts[labelIndex] ?? null,
        enabled: enabledValue === null ? null : enabledValue !== 0,
        enabledChanged: enabledValue !== null && enabledValue !== enabledOriginal,
        enabledLocked: spec.id === "hud-list" && row.rowId >>> 0 === HUD_LIST_DEFAULT_ROW,
        packs: packIndexes.map(({ field, index }) => {
          const original = row.cells[index] >>> 0;
          const dplid = draftValue(draft, row.rowId, field.hash, original);
          return { field, dplid, changed: dplid !== original };
        }),
      };
    })
    .sort((a, b) => a.number - b.number || a.rowId - b.rowId);
}

export type HudIdRowView = {
  key: number;
  signed: number;
  hex: string;
  dplid: number;
  originalDplid: number;
  changed: boolean;
  /** The current pack does not exist, so the row is read-only. */
  readOnly: boolean;
};

export function hudIdRowViews(
  document: HudIdTableDocument,
  draft: Readonly<Record<number, number>>,
  statuses: ReadonlyMap<number, GuiPackStatus>,
): HudIdRowView[] {
  return document.table.rows.map((row) => {
    const originalDplid = (row.words[0] ?? 0) >>> 0;
    const dplid = (draft[row.key] ?? originalDplid) >>> 0;
    const { signed, hex } = formatHudTypeId(row.key);
    return {
      key: row.key >>> 0,
      signed,
      hex,
      dplid,
      originalDplid,
      changed: dplid !== originalDplid,
      readOnly: statuses.get(originalDplid)?.source === "missing",
    };
  });
}

export type GuiPackCandidate = {
  dplid: number;
  name: string;
  packagePath: string | null;
  inWorkspace: boolean;
  previewNutexbPath: string | null;
};

export type WorkspaceGuiPackListing = {
  hash: number;
  name: string;
  workspaceRelative: string;
  previewNutexbPath?: string | null;
};

/** Workspace `009gui` packs first, then name-map packs that are not extracted. */
export function mergeGuiPackCandidates(
  workspacePacks: readonly WorkspaceGuiPackListing[],
  nameMappings: readonly Fhm2dNameMappingEntry[],
): GuiPackCandidate[] {
  const byId = new Map<number, GuiPackCandidate>();
  for (const pack of workspacePacks) {
    const dplid = pack.hash >>> 0;
    byId.set(dplid, {
      dplid,
      name: pack.name,
      packagePath: pack.workspaceRelative,
      inWorkspace: true,
      previewNutexbPath: pack.previewNutexbPath ?? null,
    });
  }
  for (const entry of nameMappings) {
    if (entry.routePrefix !== "009gui") continue;
    const dplid = parseDplidInput(entry.hashName);
    if (dplid === null || byId.has(dplid)) continue;
    byId.set(dplid, {
      dplid,
      name: entry.name,
      packagePath: entry.packagePath,
      inWorkspace: false,
      previewNutexbPath: null,
    });
  }
  return [...byId.values()].sort(
    (a, b) => Number(b.inWorkspace) - Number(a.inWorkspace) || a.name.localeCompare(b.name) || a.dplid - b.dplid,
  );
}

export function filterGuiPackCandidates(
  candidates: readonly GuiPackCandidate[],
  query: string,
  workspaceOnly: boolean,
): GuiPackCandidate[] {
  const needle = query.trim().toLowerCase();
  return candidates.filter((candidate) => {
    if (workspaceOnly && !candidate.inWorkspace) return false;
    if (!needle) return true;
    return (
      candidate.name.toLowerCase().includes(needle) ||
      formatDplid(candidate.dplid).toLowerCase().includes(needle) ||
      (candidate.packagePath ?? "").toLowerCase().includes(needle)
    );
  });
}

/**
 * Search results plus the pack id typed into the search box, so any pack can be
 * opened by id even when no name is known for it.
 */
export function withTypedPackId(
  matches: readonly GuiPackCandidate[],
  query: string,
  nameOf: (dplid: number) => string,
): GuiPackCandidate[] {
  const typedId = parseDplidInput(query);
  if (typedId === null || typedId === 0 || matches.some((candidate) => candidate.dplid === typedId)) {
    return [...matches];
  }
  return [
    { dplid: typedId, name: nameOf(typedId), packagePath: null, inWorkspace: false, previewNutexbPath: null },
    ...matches,
  ];
}

/** Identity of a `009gui` pack extracted to the workspace, for the repack tracker. */
export function guiPackIdentity(pack: { structureJsonPath: string; folderPath: string }): WorkspacePackIdentity {
  const hashFolderName = pack.folderPath.replace(/\\/g, "/").split("/").filter(Boolean).at(-1);
  if (!hashFolderName) throw new Error(`${pack.folderPath} has no folder name`);
  return {
    packKey: pack.structureJsonPath,
    routeId: null,
    prefix: "009gui",
    hashFolderName,
    folderPath: pack.folderPath,
    structureJsonPath: pack.structureJsonPath,
    sourceLayout: "configured",
  };
}

/**
 * One extracted `009gui` pack (a HUD screen, skin, or image), ready for the
 * single-pack repack dialog. Absent until the pack is in the workspace with
 * both a folder and a structure JSON.
 */
export function guiContentPackIdentity(
  status: Pick<GuiPackStatus, "source" | "folderPath" | "structureJsonPath"> | null | undefined,
): WorkspacePackIdentity | null {
  if (!status || status.source !== "workspace") return null;
  const folderPath = status.folderPath?.trim() ?? "";
  const structureJsonPath = status.structureJsonPath?.trim() ?? "";
  if (!folderPath || !structureJsonPath) return null;
  const hashFolderName = folderPath.replace(/\\/g, "/").split("/").filter(Boolean).at(-1);
  if (!hashFolderName) return null;
  return guiPackIdentity({ folderPath, structureJsonPath });
}

/** Click handler for packing one extracted `009gui` pack, or nothing when it is not extracted. */
export function requestExtractedPackRepack(
  status: Pick<GuiPackStatus, "source" | "folderPath" | "structureJsonPath"> | null | undefined,
  onRequest: ((pack: WorkspacePackIdentity) => void) | undefined,
): (() => void) | undefined {
  if (!onRequest) return undefined;
  const identity = guiContentPackIdentity(status);
  if (!identity) return undefined;
  return () => onRequest(identity);
}

/** `<pack folder>/__convert`, where texture conversions keep their files. */
export function guiPackConvertDir(folderPath: string): string {
  const separator = folderPath.includes("\\") ? "\\" : "/";
  return `${folderPath.replace(/[/\\]+$/, "")}${separator}__convert`;
}

export function pngFileNameFor(fileName: string): string {
  return `${fileName.replace(/\.nutexb$/i, "")}.png`;
}

/**
 * PNG names for exporting several members into one folder: the member names,
 * or `<fileIndex>_<name>` for all of them when two members share a name.
 */
export function exportPngNames(members: ReadonlyArray<{ fileIndex: number; fileName: string }>): string[] {
  const names = members.map((member) => pngFileNameFor(member.fileName));
  const unique = new Set(names.map((name) => name.toLowerCase())).size === names.length;
  if (unique) return names;
  return members.map((member, index) => `${String(member.fileIndex).padStart(3, "0")}_${names[index]}`);
}
