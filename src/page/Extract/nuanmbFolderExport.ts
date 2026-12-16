import { invoke } from "@tauri-apps/api/core";
import { tempDir } from "@tauri-apps/api/path";
import { exists, mkdir, readTextFile, remove, rename } from "@tauri-apps/plugin-fs";
import { joinPreviewPath as join, parentFromPath } from "@/components/fhm2d-metadata/pathPreview";
import { nuanmbCategory } from "@/utils/nuanmbCategory";
import { IOReadFile } from "@/IO/fileSystem";
import { ExtractFHMData, ExtractType, Fhm2d_type_format } from "@/models/fhm2d";
import type { MotionStructureProject } from "@/services/motionFolder/motionFolderService";
import { assertNotNuanmbExport, nuanmbExportRoot } from "@/utils/nuanmbExportPaths";

const invalidPack = "FOLDER LAYOUT requires a motion archive containing only .nuanmb files.";

// Rust normalizes internal .nuanmx.scaled names to .nuanmb. In real OB
// archives fileType can still be ".bin"; it is not a reliable discriminator.
export function planNuanmbExport(pack: MotionStructureProject) {
  if (!Array.isArray(pack?.SubFileData) || !pack.SubFileData.length ||
      pack.Fhm2dTotalCount !== pack.SubFileData.length || !Array.isArray(pack.SubFileStructure)) {
    throw new Error(invalidPack);
  }
  const indexes = new Set<number>();
  const paths = new Set<string>();
  const counts = new Map<string, number>();
  const clips = pack.SubFileData.map(({ fileUrl, fileIndex }) => {
    const from = fileUrl.replaceAll("\\", "/").replace(/^\.\//, "");
    const match = /^motion\/(?:\d+\/)*([^/<>:"|?*\u0000-\u001f]+\.nuanmb)$/i.exec(from);
    if (!match || /^(?:con|prn|aux|nul|com\d|lpt\d)(?:\.|$)/i.test(match[1]) ||
        !Number.isSafeInteger(fileIndex) || fileIndex < 0 || indexes.has(fileIndex) ||
        paths.has(from.toLowerCase())) {
      throw new Error(invalidPack);
    }
    const name = match[1];
    indexes.add(fileIndex);
    paths.add(from.toLowerCase());
    counts.set(name.toLowerCase(), (counts.get(name.toLowerCase()) ?? 0) + 1);
    return { from, fileIndex, name };
  });
  // Multiple Items can point to one physical file. Never duplicate, rename
  // or reinterpret that file as a new action / part binding.
  const seen = new Set<number>();
  for (const entry of pack.SubFileStructure) {
    if (entry.type === "Folder" || entry.type === "EndMark") continue;
    if (entry.type !== "Item" || !indexes.has(entry.fileIndex)) throw new Error(invalidPack);
    seen.add(entry.fileIndex);
  }
  if (seen.size !== indexes.size) throw new Error(invalidPack);
  return clips.map(({ from, fileIndex, name }) => {
    const duplicate = counts.get(name.toLowerCase())! > 1 ? "/" + fileIndex : "";
    return { from, to: "motion/Animations/" + nuanmbCategory(name) + duplicate + "/" + name };
  });
}

async function checkFreshDestination(target: string) {
  if (await exists(target) || await exists(target + "_structure.json") || await exists(target + ".json")) {
    throw new Error("Choose a new export name. Destination already exists: " + target);
  }
}

async function stageClips(sourcePath: string, stage: string): Promise<number> {
  // Reuse the native naming pipeline in a private scratch directory. Neither
  // its numeric tree nor its temporary structure ever enters the output path.
  const scratch = join(await tempDir(), "exvs-unpack-" + crypto.randomUUID());
  await mkdir(scratch, { recursive: false });
  try {
    const motion = join(scratch, "motion");
    const result = await ExtractFHMData(
      sourcePath, motion, ExtractType.SingleFolder, Fhm2d_type_format.fhm2d_motion, undefined, false,
    );
    if (result.namingError) throw new Error(result.namingError);
    const rows = planNuanmbExport(JSON.parse(await readTextFile(motion + "_structure.json")));
    for (const row of rows) {
      const source = join(scratch, row.from);
      const bytes = new DataView(await IOReadFile(source));
      // Do not publish renamed non-animation payloads in mixed archives.
      if (bytes.byteLength < 0x14 || bytes.getUint32(0) !== 0x48425353 ||
          bytes.getUint32(0x10) !== 0x4d494e41) { // HBSS / MINA
        throw new Error(invalidPack);
      }
      await invoke("copy_file_to_path", {
        sourcePath: source, targetPath: join(stage, row.to), overwrite: false,
      });
    }
    return rows.length;
  } finally {
    await remove(scratch, { recursive: true });
  }
}

async function hasLegacyStructure(path: string): Promise<boolean> {
  if (!(await exists(path))) return false;
  const text = await readTextFile(path);
  try {
    return Array.isArray(JSON.parse(text.replace(/^\uFEFF/, ""))?.SubFileStructure);
  } catch {
    return false;
  }
}

export async function exportNuanmbFolder(sourcePath: string, outputFolder: string, name: string) {
  assertNotNuanmbExport(sourcePath, outputFolder);
  if (!sourcePath.trim() || !outputFolder.trim() || !/^[a-z0-9_-]+$/i.test(name) ||
      outputFolder.split(/[\\/]/).some((part) => part === "." || part === "..")) {
    throw new Error("Choose a valid source, destination and export name.");
  }
  const folder = nuanmbExportRoot(outputFolder, name);
  await checkFreshDestination(folder);
  // Do not place loose copies inside modern or legacy extracted projects.
  // Stop before a drive root / UNC share; do not probe another share.
  for (let dir = parentFromPath(folder); dir; dir = parentFromPath(dir)) {
    if (/^[A-Za-z]:$|^\/\/[^/]+(?:\/[^/]+)?$/.test(dir)) break;
    if (await exists(dir + "_structure.json") || await hasLegacyStructure(dir + ".json")) {
      throw new Error("Choose a destination outside the extracted project: " + dir);
    }
  }
  const stage = join(outputFolder, "exvs-export-" + crypto.randomUUID());
  await mkdir(stage, { recursive: false });
  try {
    const count = await stageClips(sourcePath, stage);
    await checkFreshDestination(folder);
    await rename(stage, folder);
    return { folder, count };
  } catch (error) {
    // Only remove the unique directory this invocation created.
    await remove(stage, { recursive: true });
    throw error;
  }
}
