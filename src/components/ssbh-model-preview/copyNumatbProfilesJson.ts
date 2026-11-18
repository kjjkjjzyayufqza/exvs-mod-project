import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { toast } from "sonner";
import type { MatlDataJson, NumdlbMappingRow } from "./daeSsbhTypes";
import { normalizeMatlDataJson } from "./store/numatbProfileMigration";

export interface NumatbClipboardExportPayload {
  modelName?: string;
  numatbPaths?: { maya: string | null; nust: string | null };
  mirrorTexturePathsAcrossProfiles?: boolean;
  mayaProfile: MatlDataJson;
  nustProfile: MatlDataJson;
  /** Mesh bindings from one `.numdlb`. Absent when the file only carries material profiles. */
  numdlbMaterialMappings?: NumdlbMappingRow[];
  exportOptions?: {
    writeMayaProfile?: boolean;
    writeNumatb?: boolean;
  };
}

export function buildNumatbClipboardExportPayload(
  input: Omit<NumatbClipboardExportPayload, "mayaProfile" | "nustProfile"> & {
    mayaProfile: MatlDataJson;
    nustProfile: MatlDataJson;
  },
): NumatbClipboardExportPayload {
  const { mayaProfile, nustProfile, ...rest } = input;
  return {
    ...rest,
    mayaProfile: normalizeMatlDataJson(mayaProfile),
    nustProfile: normalizeMatlDataJson(nustProfile),
  };
}

function readProfileField(raw: Record<string, unknown>, keys: string[]): unknown {
  for (const key of keys) {
    if (raw[key] !== undefined) {
      return raw[key];
    }
  }
  return undefined;
}

function readRequiredString(row: Record<string, unknown>, keys: string[], label: string): string {
  const value = readProfileField(row, keys);
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new Error(`${label} must be a non-empty string`);
  }
  return value.trim();
}

function parseNumdlbMappingRow(value: unknown, index: number): NumdlbMappingRow {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`numdlb entry ${index} must be an object`);
  }
  const row = value as Record<string, unknown>;
  const subindex = row.meshObjectSubindex ?? row.mesh_object_subindex;
  if (typeof subindex !== "number" || !Number.isInteger(subindex) || subindex < 0) {
    throw new Error(`numdlb entry ${index} mesh subindex must be a non-negative integer`);
  }
  return {
    meshObjectName: readRequiredString(row, ["meshObjectName", "mesh_object_name"], `numdlb entry ${index} mesh name`),
    meshObjectSubindex: subindex,
    materialLabel: readRequiredString(row, ["materialLabel", "material_label"], `numdlb entry ${index} material label`),
  };
}

function parseNumdlbMappingList(value: unknown, label: string): NumdlbMappingRow[] {
  const entries = Array.isArray(value)
    ? value
    : value && typeof value === "object" && Array.isArray((value as { entries?: unknown }).entries)
      ? (value as { entries: unknown[] }).entries
      : null;
  if (!entries) {
    throw new Error(`${label} must be an array of mappings or an object with an entries array`);
  }
  return entries.map((entry, index) => parseNumdlbMappingRow(entry, index));
}

/**
 * Reads the single numdlb document from a template JSON.
 * `numdlb` is the file object (`{ entries }`) or a mapping array.
 * `numdlbMaterialMappings` is the same list in the clipboard export shape.
 */
export function parseNumdlbMaterialMappings(record: Record<string, unknown>): NumdlbMappingRow[] | undefined {
  const hasNumdlb = record.numdlb !== undefined;
  const hasMappings = record.numdlbMaterialMappings !== undefined;
  if (hasNumdlb && hasMappings) {
    throw new Error("JSON must include only one of numdlb or numdlbMaterialMappings");
  }
  if (hasNumdlb) {
    return parseNumdlbMappingList(record.numdlb, "numdlb");
  }
  if (hasMappings) {
    return parseNumdlbMappingList(record.numdlbMaterialMappings, "numdlbMaterialMappings");
  }
  return undefined;
}

export function readStoredNumdlbEntries(value: unknown): NumdlbMappingRow[] | undefined {
  if (value === undefined || value === null) {
    return undefined;
  }
  return parseNumdlbMappingList(value, "numdlbEntries");
}

/** `model__nust__.numatb` and `model__maya__.numatb` share `model.numdlb`. */
export function siblingNumdlbPath(numatbFilePath: string): string {
  const slash = Math.max(numatbFilePath.lastIndexOf("/"), numatbFilePath.lastIndexOf("\\"));
  const dir = slash >= 0 ? numatbFilePath.slice(0, slash) : "";
  const baseName = slash >= 0 ? numatbFilePath.slice(slash + 1) : numatbFilePath;
  const stem = baseName
    .replace(/\.numatb$/i, "")
    .replace(/_m\d+(?=__(?:maya|nust)__$)/i, "")
    .replace(/__(?:maya|nust)__$/i, "");
  const sep = numatbFilePath.includes("\\") ? "\\" : "/";
  return dir ? `${dir}${sep}${stem}.numdlb` : `${stem}.numdlb`;
}

function numdlbRowKey(row: NumdlbMappingRow): string {
  return `${row.meshObjectName}\u0000${row.meshObjectSubindex}`;
}

/**
 * Applies one imported numdlb onto the rows already created from the source mesh.
 * An empty import leaves the current rows. An empty current list takes the import.
 * A matching mesh name and subindex keeps that binding. When the import uses one
 * material label, every unmatched current row takes that label.
 */
export function mergeImportedNumdlbRows(
  current: readonly NumdlbMappingRow[],
  imported: readonly NumdlbMappingRow[],
): NumdlbMappingRow[] {
  if (imported.length === 0) {
    return current.map((row) => ({ ...row }));
  }
  if (current.length === 0) {
    return imported.map((row) => ({ ...row }));
  }
  const byKey = new Map(imported.map((row) => [numdlbRowKey(row), row.materialLabel]));
  const labels = new Set(imported.map((row) => row.materialLabel));
  const onlyLabel = labels.size === 1 ? imported[0].materialLabel : null;
  return current.map((row) => {
    const matched = byKey.get(numdlbRowKey(row));
    return {
      ...row,
      materialLabel: matched ?? onlyLabel ?? row.materialLabel,
    };
  });
}

/**
 * Parses JSON exported by Copy JSON or hand-authored bundle files such as assets/textures/file.json.
 */
export function parseNumatbProfilesJsonText(text: string): NumatbClipboardExportPayload {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new Error("Invalid JSON file");
  }
  if (!raw || typeof raw !== "object") {
    throw new Error("JSON root must be an object");
  }
  const record = raw as Record<string, unknown>;
  const mayaProfile = readProfileField(record, ["mayaProfile", "mayaFile"]);
  const nustProfile = readProfileField(record, ["nustProfile", "nustFile"]);
  if (!mayaProfile || !nustProfile) {
    throw new Error("JSON must include mayaProfile and nustProfile (or mayaFile / nustFile)");
  }
  const numatbPathsRaw = record.numatbPaths;
  const numatbPaths =
    numatbPathsRaw && typeof numatbPathsRaw === "object"
      ? {
          maya: typeof (numatbPathsRaw as { maya?: unknown }).maya === "string"
            ? (numatbPathsRaw as { maya: string }).maya
            : null,
          nust: typeof (numatbPathsRaw as { nust?: unknown }).nust === "string"
            ? (numatbPathsRaw as { nust: string }).nust
            : null,
        }
      : undefined;
  return buildNumatbClipboardExportPayload({
    modelName: typeof record.modelName === "string" ? record.modelName : undefined,
    numatbPaths,
    mirrorTexturePathsAcrossProfiles:
      typeof record.mirrorTexturePathsAcrossProfiles === "boolean"
        ? record.mirrorTexturePathsAcrossProfiles
        : undefined,
    mayaProfile: mayaProfile as MatlDataJson,
    nustProfile: nustProfile as MatlDataJson,
    numdlbMaterialMappings: parseNumdlbMaterialMappings(record),
    exportOptions:
      record.exportOptions && typeof record.exportOptions === "object"
        ? (record.exportOptions as NumatbClipboardExportPayload["exportOptions"])
        : undefined,
  });
}

/**
 * Serializes in-memory Maya/Nust numatb profile JSON for clipboard export.
 * Intended for pasting into an AI assistant for material/texture troubleshooting.
 */
export async function copyNumatbProfilesJsonToClipboard(
  payload: NumatbClipboardExportPayload,
): Promise<boolean> {
  try {
    await writeText(JSON.stringify(payload, null, 2));
    toast.success("Copied NUMATB profiles JSON to clipboard");
    return true;
  } catch {
    toast.error("Failed to copy NUMATB profiles to clipboard");
    return false;
  }
}
