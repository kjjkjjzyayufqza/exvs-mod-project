import { invoke } from "@tauri-apps/api/core";
import { exists, mkdir, readDir, readTextFile, remove, rename, stat, writeTextFile, type DirEntry } from "@tauri-apps/plugin-fs";
import { ConversionError, fileName, planConversion, readManifest, relativePath, type LegacyFbx } from "./plan";

export type Inputs = { pack: string; folder: string; manifest: string };

const clean = (s: string) => s.replaceAll("\\", "/").replace(/\/+$/, "");
const parent = (s: string) => clean(s).slice(0, clean(s).lastIndexOf("/"));
const parse = (text: string) => JSON.parse(text.replace(/^\uFEFF/, ""));
const key = (s: string) => clean(s).toLowerCase();
const join = (root: string, path: string) => clean(root) + "/" + relativePath(path);
const checkedFile = async (path: string) => {
  const info = await stat(path);
  if (info.isSymlink || !info.isFile || info.size <= 0) throw new ConversionError("missing", path);
  return [info.size, info.mtime?.getTime() ?? 0] as const;
};

async function listFbx(root: string, sub = ""): Promise<LegacyFbx[]> {
  const items: LegacyFbx[] = [];
  for (const child of await readDir(sub ? join(root, sub) : root)) {
    const path = relativePath(sub ? sub + "/" + child.name : child.name);
    if (child.isSymlink) throw new ConversionError("unsafe", path);
    if (child.isDirectory) items.push(...await listFbx(root, path));
    else if (child.isFile && /\.fbx$/i.test(child.name)) {
      items.push({ path, action: child.name.slice(0, -4) });
    }
  }
  return items.sort((a, b) => a.path.localeCompare(b.path));
}

// Use only the selected local batch. Never follow absolute sourceRoot paths in reports.
export async function scan(inputs: Inputs) {
  const packRoot = parent(inputs.pack);
  const original = inputs.pack ? parse(await readTextFile(inputs.pack)) : undefined;
  let fbxRoot = clean(inputs.folder);
  let batch;
  let fbx: LegacyFbx[] = [];
  if (inputs.manifest) {
    const reports = parent(parent(inputs.manifest));
    if (fbxRoot || fileName(reports).toLowerCase() !== "_reports") {
      throw new ConversionError("invalidManifest");
    }
    fbxRoot = parent(reports);
    const data = parse(await readTextFile(inputs.manifest));
    fbx = readManifest(data);
    batch = { unitId: data.unitId, exportName: data.exportName, sceneUnits: data.sceneUnits };
  } else if (fbxRoot) {
    fbx = await listFbx(fbxRoot);
  }
  if (fbxRoot && !fbx.length) throw new ConversionError("empty");
  const plan = planConversion(original, fbx);
  const dirs = new Map<string, Map<string, DirEntry>>();
  const files = [];
  for (const row of plan.rows) {
    let dir = row.kind === "nuanmb" ? packRoot : fbxRoot;
    // A path can be lexically safe but lead through a junction outside the selected source.
    const segments = row.from.split("/");
    for (const [i, segment] of segments.entries()) {
      if (!dirs.has(dir)) {
        dirs.set(dir, new Map((await readDir(dir + "/")).map(e => [e.name, e])));
      }
      const entry = dirs.get(dir)!.get(segment);
      if (!entry || !(i === segments.length - 1 ? entry.isFile : entry.isDirectory)) {
        throw new ConversionError("missing", row.from);
      }
      if (entry.isSymlink) throw new ConversionError("unsafe", row.from);
      dir = join(dir, segment);
    }
    const source = dir;
    files.push({ source, stamp: await checkedFile(source) });
  }
  return { ...plan, inputs: { ...inputs }, original, files, fbxRoot, batch };
}

export type Preview = Awaited<ReturnType<typeof scan>>;

async function digest(path: string) {
  const data = await invoke<ArrayBuffer>("read_file", { path });
  if (!data.byteLength) throw new ConversionError("missing", path);
  const bytes = new Uint8Array(await crypto.subtle.digest("SHA-256", data));
  return Array.from(bytes, byte => byte.toString(16).padStart(2, "0")).join("");
}

export async function convert(preview: Preview, destination: string, name: string, progress: (n: number) => void) {
  if (!destination || relativePath(name).includes("/") || name !== name.trim()) throw new ConversionError("unsafe", name);
  const target = join(destination, name);
  if (preview.fbxRoot && (key(target) === key(preview.fbxRoot) || key(target).startsWith(key(preview.fbxRoot) + "/"))) {
    throw new ConversionError("nested", target);
  }
  if (await exists(target)) throw new ConversionError("exists", target);
  const plan = await scan(preview.inputs);
  if (JSON.stringify(plan) !== JSON.stringify(preview)) throw new ConversionError("changed");
  const stage = join(destination, ".ob-convert-" + crypto.randomUUID());
  await mkdir(stage, { recursive: false });
  try {
    const entries = [];
    for (const [i, row] of plan.rows.entries()) {
      const { source, stamp } = plan.files[i];
      const targetPath = join(stage, row.to);
      const sha256 = row.kind === "nuanmb" ? await digest(source) : undefined;
      await invoke("copy_file_to_path", { sourcePath: source, targetPath, overwrite: false });
      if ((await checkedFile(targetPath))[0] !== stamp[0] ||
          (await checkedFile(source)).join() !== stamp.join() ||
          (sha256 && sha256 !== await digest(targetPath))) {
        throw new ConversionError("changed", row.from);
      }
      entries.push({ ...row, sha256 });
      progress(i + 1);
    }
    const json = (path: string, value: unknown) =>
      writeTextFile(join(stage, path), JSON.stringify(value, null, 2), { createNew: true });
    await mkdir(join(stage, "_Metadata"));
    if (plan.structure) {
      await json("_Metadata/OriginalStructure.json", plan.original);
      await json("motion_structure.json", plan.structure);
    }
    await json("_Metadata/Workspace.json", {
      schema: "exvs-ob-motion-workspace-v1", rulesVersion: 1,
      hashName: plan.structure?.HashName, batch: plan.batch, entries,
    });
    if (await exists(target)) throw new ConversionError("exists", target);
    await rename(stage, target);
    return target;
  } catch (error) {
    // Only this invocation's newly-created temporary folder is owned by the converter.
    await remove(stage, { recursive: true }).catch(() => {});
    throw error;
  }
}
