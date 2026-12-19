import { Buffer } from "buffer";
import { invoke } from "@tauri-apps/api/core";
import { join } from "@tauri-apps/api/path";
import { exists, readFile, readTextFile } from "@tauri-apps/plugin-fs";
import { clearFhm2dPackResolutionCache, resolveFhm2dPackPaths } from "@/services/testEditorWorkspace/paths";
import { CharacterIdTable } from "@/models/characterIdTable";
import { CharacterCost } from "@/models/characterCost";
import { loadWorkspaceDocumentFor } from "@/services/testEditorWorkspace/resolveFromRoot";
import { resolveWorkspaceContent } from "@/services/testEditorWorkspace/contentCatalog";
import { TEST_EDITOR_FOLDER_STORE_KEY, useConfigStore } from "@/store/configStore";
import { characterLabel, matchesCharacterName, modelResourceName, resourceName } from "@/page/TestEditor/components/character-id-table/characterCatalog";
import { getAssetRefInfo, type AssetRefInfo } from "@/page/TestEditor/components/character-id-table/assetRef";
import { extractAsset } from "@/page/TestEditor/components/character-id-table/extractFhm2d";
import { extractStructureName } from "@/page/TestEditor/components/character-id-table/assetName";
import { parseMotionClipFileName } from "@/components/ssbh-model-preview/components/motionClipPathGroups";
import { parseModelIdLe } from "@/components/ssbh-model-preview/shlEditorUtils";
import { fileName, relativePath } from "./assetPaths";
import { nuanmbCategory } from "@/utils/nuanmbCategory";
import { assertNativeProjectPaths } from "@/utils/nativeProjectPaths";

export const roles = ["playable", "boss", "zako"] as const;
type Character = { entryId: number; characterName: string; seriesId: number } & Record<string, unknown>;
export type Unit = {
  id: number; name: string; pilot: string; series: string; cost?: number; role: string;
  model: number; motion: number; record?: Character;
};
export type Library = Awaited<ReturnType<typeof loadLibrary>>;
export type Motion = {
  path: string; label: string; category: string; index: number; source: string;
  modelId?: number; bundleKey?: number; ambiguousBundle?: boolean;
  tracks?: { names: string[]; end: number } | null;
};

export async function loadLibrary(workspaceRoot?: string) {
  const config = useConfigStore.getState();
  const root = workspaceRoot || await config.getSetting<string>(TEST_EDITOR_FOLDER_STORE_KEY);
  if (!root) throw new Error("workspace");
  const { document } = await loadWorkspaceDocumentFor(root);
  const content = async (id: "character-id-table" | "series-list" | "character-list" | "character-cost") => {
    const resolved = await resolveWorkspaceContent(root, document, id);
    return resolved.existing ?? resolved.configured;
  };
  async function entries<T>(id: "character-list" | "series-list"): Promise<T[]> {
    const path = (await content(id)).filePath;
    if (!path || !await exists(path)) return [];
    return (await invoke<{ entries: T[] }>("parse_typed_param_file", { path, paramType: id.replace("-", "") })).entries;
  }
  const table = (await content("character-id-table")).filePath;
  if (!table || !await exists(table)) throw new Error("table");
  const [raw, records, series, costs] = await Promise.all([
    readFile(table), entries<Character>("character-list").catch(() => []),
    entries<{entryId: number; name: string}>("series-list").catch(() => []),
    content("character-cost"),
  ]);
  const metadata = new Map(records.map(row => [row.entryId >>> 0, row] as const));
  const titles = new Map(series.map(row => [row.entryId >>> 0, row.name] as const));
  const types = new Map<number, { role: string; cost: number }>();
  for (const role of roles) {
    const path = await join(costs.folderPath, "foroutgamecharacterparam_" + role + ".bin");
    if (!await exists(path)) continue;
    for (const row of new CharacterCost(Buffer.from(await readFile(path))).CharacterData) {
      if (!types.has(row.CharacterId)) types.set(row.CharacterId, { role, cost: row.Cost });
    }
  }
  const units: Unit[] = [];
  for (const row of new CharacterIdTable(Buffer.from(raw)).CharacterData) {
    if (!row.Model || !row.CharacterId) continue;
    const id = row.CharacterId;
    const record = metadata.get(id >>> 0);
    const label = characterLabel(id);
    const type = types.get(id);
    units.push({
      id, record, model: row.Model, motion: row.Motion, pilot: label?.pilot ?? "",
      name: label?.name || record?.characterName || modelResourceName(row.Model) || String(id),
      series: record ? titles.get(record.seriesId >>> 0) ?? "" : "",
      cost: type?.cost, role: type?.role ?? "unknown",
    });
  }
  return { units, workspaceRoot: root, workspaceDocument: document,
    obDplCachePath: config.obDplCachePath ?? "", obModPath: config.obModPath ?? "" };
}

export function filterUnits(units: Unit[], search: string, series: string, role: string, cost: string) {
  const q = search.trim().toLowerCase();
  return units.filter(u => (!series || series === u.series) && (!role || role === u.role) &&
    (!cost || String(u.cost) === cost) && (!q || matchesCharacterName(u.id, q) ||
      [u.name, u.series, u.pilot, u.id, modelResourceName(u.model), resourceName(u.motion, "unit.motion")].join(" ").toLowerCase().includes(q)));
}

function assetPaths(lib: Library) {
  return { workspaceRoot: lib.workspaceRoot, workspaceDocument: lib.workspaceDocument,
    obDplCachePath: lib.obDplCachePath, obModPath: lib.obModPath };
}
export function lookupModel(lib: Library, unit: Unit) {
  return getAssetRefInfo({ ...assetPaths(lib), fieldKey: "Model", value: unit.model });
}

/** Resolves the unit's model pack, and its motion pack when `withMotion` (hosts that play motions). */
export async function lookup(lib: Library, unit: Unit, withMotion = true) {
  const [model, motion] = await Promise.all([
    lookupModel(lib, unit),
    withMotion && unit.motion ? getAssetRefInfo({ ...assetPaths(lib), fieldKey: "Motion", value: unit.motion }) : null,
  ]);
  return { model, motion, unit };
}

export type Selection = Awaited<ReturnType<typeof lookup>>;

export async function prepare(lib: Library, asset: AssetRefInfo, extract: boolean) {
  const { existing, duplicateLayout } = asset.workspacePack;
  if (duplicateLayout) throw new Error("duplicatePack");
  if (existing) {
    assertNativeProjectPaths(existing.folderPath, existing.structureJsonPath);
    if (!await exists(existing.structureJsonPath) || !await exists(existing.folderPath)) throw new Error("missingStructure");
    return existing;
  }
  if (!extract || !asset.sourceExists) return null;
  // Unpack under the plaintext name from the FHM2D name map, the same folder the Character ID Table creates.
  const target = await resolveFhm2dPackPaths(lib.workspaceRoot, lib.workspaceDocument, asset.routeId, asset.hashHex,
    extractStructureName(asset));
  assertNativeProjectPaths(target.folderPath, target.structureJsonPath);
  // Never silently replace an existing directory or an orphaned structure.
  if (await exists(target.folderPath) || await exists(target.structureJsonPath)) throw new Error("occupied");
  // Workbench projects always use the native extraction. Categories are
  // derived for display only; they must not replace fileUrl or the action tree.
  const result = await extractAsset(asset, target);
  if (!result.success || result.namingWarning) throw new Error(result.error || result.namingWarning || "extractFailed");
  clearFhm2dPackResolutionCache(target.routeRootPath);
  if (!await exists(target.structureJsonPath)) throw new Error("missingStructure");
  return target;
}

export function listClips(structure: unknown, structurePath: string): Motion[] {
  const directory = structurePath.replace(/[\\/][^\\/]+$/, "");
  const items = (structure as { SubFileData?: { fileUrl: string; fileIndex: number }[] })?.SubFileData;
  if (!Array.isArray(items)) throw new Error("missingStructure");
  // The game tree supplies bundle identity. Repeated references to a
  // file in different actions are distinct channels, even with identical paths.
  type Node = { type: string; fileIndex: number; unk1?: string; unk2?: string; endMarkCount?: number };
  const nodes = (structure as { SubFileStructure?: Node[] }).SubFileStructure;
  const slots = new Map<number, Pick<Motion, "modelId" | "bundleKey">[]>();
  const stack: (number | undefined)[] = [];
  const readId = (raw?: string) => raw && /^(?:0x)?[\da-f]{8}$/i.test(raw) ? parseModelIdLe(raw) : 0;
  if (Array.isArray(nodes)) nodes.forEach((node, index) => {
    if (node.type === "Folder") stack.push(readId(node.unk1) ? index : undefined);
    if (node.type === "EndMark") stack.length = Math.max(0, stack.length - (node.endMarkCount || 1));
    if (node.type !== "Item") return;
    const modelId = readId(node.unk2);
    const bundleKey = stack.slice().reverse().find(key => key !== undefined);
    const rows = slots.get(node.fileIndex) ?? [];
    if (!rows.some(row => row.modelId === modelId && row.bundleKey === bundleKey)) rows.push({ modelId, bundleKey });
    slots.set(node.fileIndex, rows);
  });
  return items.filter(item => /\.nuanmb$/i.test(item.fileUrl)).flatMap(item => {
    const source = relativePath(item.fileUrl);
    assertNativeProjectPaths(source);
    const name = fileName(source);
    const parts = parseMotionClipFileName(name);
    const path = directory + "/" + source;
    const clip = { path: directory.includes("\\") ? path.replaceAll("/", "\\") : path,
      source, index: item.fileIndex, label: parts.source ? parts.remainder : name.replace(/\.nuanmb$/i, ""),
      category: nuanmbCategory(name) };
    return (slots.get(item.fileIndex) ?? [{}]).map(slot => ({ ...clip, ...slot }));
  });
}

export async function readClips(path: string) {
  assertNativeProjectPaths(path);
  return listClips(JSON.parse((await readTextFile(path)).replace(/^\uFEFF/, "")), path);
}
