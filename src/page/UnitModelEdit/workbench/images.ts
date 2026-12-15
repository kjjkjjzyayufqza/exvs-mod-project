import { invoke } from "@tauri-apps/api/core";
import { writeFile } from "@tauri-apps/plugin-fs";
import { Fhm2d_type_format } from "@/models/fhm2d";
import { resolveGuiPacks, listGuiPackMembers, exportNutexbPng } from "@/services/guiPacks/guiPackApi";
import { createFhm2dMemorySession, disposeFhm2dMemorySession, getMemoryNutexbPngBytes } from "@/components/ssbh-model-preview/fhm2dMemoryPreviewService";
import { collectVirtualFiles } from "@/page/MiscTools/components/fhm2d-image-view/fhm2dImageViewModel";
import { int32ToHashHex } from "@/page/TestEditor/components/character-id-table/assetRef";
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

export type ImageItem = { category: string; name: string; fields: string[]; file?: string; archive?: string; relative?: string };
async function inMemory<T>(sourcePath: string, run: (files: ReturnType<typeof collectVirtualFiles>, sessionId: string) => Promise<T>) {
  const session = await createFhm2dMemorySession({ sourcePath, format: Fhm2d_type_format.fhm2d_all_nutexb });
  try {
    return await run(collectVirtualFiles(session.virtualTree).filter(row => /\.nutexb$/i.test(row.name)), session.sessionId);
  } finally { await disposeFhm2dMemorySession(session.sessionId); }
}

export async function listImages(root: string | null, lib?: Library, unit?: Unit, cancelled = () => false) {
  const images: ImageItem[] = [], warnings: string[] = [];
  try {
    // Browsing GUI archives must not require loading the 3D model or extracting motions.
    const folder = root ?? (lib && unit ? (await lookupModel(lib, unit)).workspacePack.existing?.folderPath : null);
    if (folder && !cancelled()) {
      const inventory = await listUnitModelWeaponIcons(folder, inferUnitModelStructurePath(folder));
      for (const icon of inventory.icons) if (icon.exists) images.push({
        category: "Icons", name: "Icon_" + icon.hudIndex, fields: [icon.filename], file: icon.path,
      });
    } else if (!folder) warnings.push("iconsNeedModel");
  } catch (e) { warnings.push(String(e)); }
  const refs = imageReferences(unit?.record);
  if (lib && refs.size && !cancelled()) {
    const packs = await resolveGuiPacks([...refs.keys()], {
      workspaceRoot: lib.workspaceRoot, dplCachePath: lib.obDplCachePath, obModPath: lib.obModPath || null,
    }).catch(e => { warnings.push(String(e)); return []; });
    for (const pack of packs) {
      if (cancelled()) break;
      const info = refs.get(pack.dplid >>> 0);
      if (!info) continue;
      const prefix = int32ToHashHex(pack.dplid) + "_";
      try {
        if (pack.structureJsonPath) {
          const { members } = await listGuiPackMembers(pack.structureJsonPath);
          for (const row of members) if (row.kind === "nutexb") images.push({ ...info, name: prefix + row.fileIndex, file: row.filePath });
        } else if (pack.fhm2dPath) {
          await inMemory(pack.fhm2dPath, async files => {
            files.forEach((file, i) => images.push({ ...info, name: prefix + i, archive: pack.fhm2dPath!, relative: file.relativePath }));
          });
        } else warnings.push(int32ToHashHex(pack.dplid));
      } catch (e) { warnings.push(String(e)); }
    }
  }
  return { images, warnings };
}

async function png(item: ImageItem) {
  return inMemory(item.archive!, async (files, sessionId) => {
    const file = files.find(f => f.relativePath === item.relative);
    if (!file) throw new Error(item.name);
    return new Uint8Array(await getMemoryNutexbPngBytes({ sessionId, virtualPath: file.virtualPath }));
  });
}

export async function previewImage(item: ImageItem) {
  return item.file ? "data:image/png;base64," + await invoke<string>("nutexb_png_base64", { inputPath: item.file }) :
    URL.createObjectURL(new Blob([await png(item)], { type: "image/png" }));
}

export async function exportImage(item: ImageItem, output: string) {
  if (item.file) return exportNutexbPng(item.file, output);
  await writeFile(output, await png(item), { createNew: true });
}
