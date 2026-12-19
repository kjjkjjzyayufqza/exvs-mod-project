import { invoke } from "@tauri-apps/api/core";
import { resolveGuiPacks, listGuiPackMembers, exportNutexbPng } from "@/services/guiPacks/guiPackApi";
import { extractWorkspaceGuiPack } from "@/page/TestEditor/components/character-list/guiPackExtract";
import { planGuiPackExtract } from "@/page/TestEditor/components/character-list/guiPackIndex";
import { listUnitModelWeaponIcons } from "../utils/unitModelWeaponIconService";
import { inferUnitModelStructurePath } from "../utils/unitModelRepackService";
import { lookupModel, type Library, type Unit } from "./library";

const fields = {
  Unit: ["msIghR", "msVsL", "msVsR", "msTracker", "msMsL", "msMsS", "msMn", "msCrs", "rnkML"],
  Pilot: ["vsPL", "vsPR", "vsPLC02", "vsPRC02", "vsPLC03", "vsPRC03", "vsPLC04", "vsPRC04", "scP"],
};
export function imageReferences(record?: Record<string, unknown>) {
  const archives = new Map<number, { category: string; fields: string[] }>();
  for (const [category, keys] of Object.entries(fields)) for (const key of keys) {
    const raw = record?.[key];
    if (typeof raw !== "number" || !Number.isInteger(raw) || !raw || (raw >>> 0) === 0xffffffff) continue;
    const id = raw >>> 0;
    const entry = archives.get(id) ?? { category, fields: [] as string[] };
    entry.fields.push(key);
    archives.set(id, entry);
  }
  return archives;
}

/** A picture read from an unpacked workspace pack (its structure JSON member). */
export type ImageItem = { category: string; name: string; fields: string[]; file: string };
/**
 * A referenced GUI pack that is not unpacked in the workspace yet, named by the FHM2D name map.
 * `available` is false when neither the OB cache nor the mod folder holds its source archive.
 */
export type PendingPack = {
  hash: number; category: string; fields: string[]; packagePath: string; structureName: string; available: boolean;
};

function stem(fileName: string) {
  return fileName.replace(/\.[^./\\]+$/, "");
}

export async function listImages(root: string | null, lib?: Library, unit?: Unit, cancelled = () => false) {
  const images: ImageItem[] = [], pending: PendingPack[] = [], warnings: string[] = [];
  try {
    // Browsing GUI packs must not require loading the 3D model or extracting motions.
    const folder = root ?? (lib && unit ? (await lookupModel(lib, unit)).workspacePack.existing?.folderPath : null);
    if (folder && !cancelled()) {
      const inventory = await listUnitModelWeaponIcons(folder, inferUnitModelStructurePath(folder));
      for (const icon of inventory.icons) if (icon.exists) images.push({
        category: "Icons", name: stem(icon.filename), fields: [], file: icon.path,
      });
    } else if (!folder) warnings.push("iconsNeedModel");
  } catch (e) { warnings.push(String(e)); }
  const refs = imageReferences(unit?.record);
  if (lib && refs.size && !cancelled()) {
    const packs = await resolveGuiPacks([...refs.keys()], {
      workspaceRoot: lib.workspaceRoot, dplCachePath: lib.obDplCachePath, obModPath: lib.obModPath || null,
    }).catch(e => { warnings.push(String(e)); return []; });
    const names = new Set(images.map(image => image.name));
    for (const pack of packs) {
      if (cancelled()) break;
      const info = refs.get(pack.dplid >>> 0);
      if (!info) continue;
      try {
        if (pack.structureJsonPath) {
          const { members } = await listGuiPackMembers(pack.structureJsonPath);
          for (const row of members) {
            if (row.kind !== "nutexb") continue;
            const base = stem(row.fileName);
            const name = names.has(base) ? base + "_" + row.fileIndex : base;
            names.add(name);
            images.push({ ...info, name, file: row.filePath });
          }
          continue;
        }
        const plan = planGuiPackExtract(pack.dplid, info.fields[0], []);
        if (!plan) continue;
        pending.push({ ...info, hash: plan.hash, packagePath: plan.packagePath, structureName: plan.structureName,
          available: Boolean(pack.fhm2dPath) });
      } catch (e) { warnings.push(String(e)); }
    }
  }
  return { images, pending, warnings };
}

/** Unpack a referenced GUI pack into the workspace with the existing native extraction. */
export function extractPendingPack(lib: Library, pack: PendingPack) {
  return extractWorkspaceGuiPack({
    dplCachePath: lib.obDplCachePath, workspaceRoot: lib.workspaceRoot, obModPath: lib.obModPath || null,
    hash: pack.hash, packagePath: pack.packagePath, structureName: pack.structureName,
  });
}

export async function previewImage(item: ImageItem) {
  return "data:image/png;base64," + await invoke<string>("nutexb_png_base64", { inputPath: item.file });
}

export function exportImage(item: ImageItem, output: string) {
  return exportNutexbPng(item.file, output);
}
