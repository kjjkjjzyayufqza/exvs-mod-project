import { assertNativeProjectPaths, finalFbxOutputPath } from "@/utils/nativeProjectPaths";
import { invoke } from "@tauri-apps/api/core";
import { exists, mkdir, readDir, readFile, remove, rename, writeTextFile } from "@tauri-apps/plugin-fs";
import { exportCompleteMotionFbx, getBlender51PathOverride } from "@/components/ssbh-model-preview/motionFbxExportService";
import type { ModlDataJson } from "@/components/ssbh-model-preview/types";
import { fileName, relativePath } from "./assetPaths";
import { exportUnitModelsAsFbx, nextUniqueExportName } from "../utils/unitModelExport";
import { buildMaterialBindings } from "./material-bindings.mjs";
import { exportImage, type ImageItem } from "./images";
import type { Motion, Unit } from "./library";
import type { Part } from "./parts";
import type { Assembly } from "./assembly";

// A common clip can be bound to two forms. Its owner is part of the selection.
export const clipKey = (id: string, path: string) => JSON.stringify([id, path]);

export type Preset = "exvs" | "ue" | "unity";
export function sceneUnits(preset: Preset, cm: number) {
  if (!Number.isFinite(cm) || cm < 0.0001 || cm > 100000) throw new Error("calibration");
  const perUnit = preset === "ue" ? 1 : preset === "unity" ? 100 : cm;
  return { schema: "exvs-scene-units-v1", preset, centimetersPerSourceUnit: cm, centimetersPerSceneUnit: perUnit,
    sourceToScene: cm / perUnit, fbxUnitScaleFactor: perUnit, exportMultiplier: 1, axes: "unchanged" };
}

export type ExportType = "standard" | "folder-layout";

export type Plan = {
  exportType?: ExportType;
  assembly?: Assembly; buildPreview?: boolean;
  name: string; preset: Preset; cm: number; unit?: Unit;
  parts: Part[]; groups: Map<string, Motion[]>; scope: "all" | "current" | "none" | "selected"; current?: string | null;
  selection?: ReadonlySet<string>;
  models: boolean; textures: "png" | "dds" | "off"; profiles: Readonly<Record<string, string>>;
  images: ImageItem[]; structure?: string;
};
export type Task = { path: string; part?: Part; partName?: string; clip?: Motion; image?: ImageItem };
const clean = (s: string) => s.replace(/[^a-z0-9_-]/gi, "_").slice(0, 85);
export function validName(s: string) {
  return /^[a-z0-9][a-z0-9_]{0,80}$/i.test(s) && !/^(con|prn|aux|nul|com\d|lpt\d)$/i.test(s);
}
export function planTasks(plan: Plan) {
  const used = new Set<string>(), tasks: Task[] = [];
  const bodies = plan.parts.filter(p => p.body);
  const selected = plan.groups.get("") ?? [];
  for (const part of plan.parts) {
    if (part.instance.bundle.sourceKind !== "disk" || !part.instance.modlPath) continue;
    const partName = nextUniqueExportName(part.body ? (bodies.length === 1 ? "Body" : "Body_" + clean(part.name)) :
      "Part_" + clean(part.name), used);
    const folder = "FBX/" + (part.body ? "" : "Equipment/") + partName + "/";
    const base = plan.name + "_" + partName;
    if (plan.models && (plan.scope !== "selected" || plan.selection?.has(part.id))) {
      tasks.push({ path: folder + "Models/" + base + ".fbx", part, partName });
    }
    if (plan.scope === "none" || !part.instance.bundle.skelPath) continue;
    const names = new Set<string>();
    const clips = plan.groups.get(part.id) ?? [];
    const activeClips = plan.scope === "current" ? [...clips, ...selected].filter(clip => clip.path === plan.current) : clips;
    for (const clip of activeClips) {
      if (plan.scope === "selected" && !plan.selection?.has(clipKey(part.id, clip.path))) continue;
      const file = nextUniqueExportName(base + "_" + clean(clip.label) + ".fbx", names);
      tasks.push({ path: folder + "Animations/" + clip.category + "/" + file, clip, part, partName });
    }
  }
  if (plan.exportType !== "folder-layout") {
    for (const image of plan.images) tasks.push({ image, path: "Images/" + image.category + "/" + image.name + ".png" });
  }
  return tasks;
}

export async function outputRoot(parent: string, name: string, exportType?: ExportType) {
  if (!parent || !validName(name)) throw new Error("invalidName");
  assertNativeProjectPaths(parent);
  const root = exportType === "folder-layout"
    ? finalFbxOutputPath(parent, name)
    : parent.replace(/[\\/]+$/, "") + "/" + name;
  if (await exists(root)) throw new Error("occupied");
  return root;
}

type Progress = (done: number, total: number, file: string) => void;
const digest = async (path: string) => {
  const data = await readFile(path);
  const bytes = await crypto.subtle.digest("SHA-256", new Uint8Array(data));
  return Array.from(new Uint8Array(bytes), n => n.toString(16).padStart(2, "0")).join("");
};

async function materialExport(root: string, plan: Plan, signal: AbortSignal, progress: Progress) {
  const cache = new Map<string, { id: string; relative: string; format: string; fileName: string; sha256: string }>();
  const hashes = new Map<string, string>();
  const models = [], warnings: string[] = [];
  await mkdir(root + "/Shared/Textures", { recursive: true });
  for (const [i, part] of plan.parts.entries()) {
    if (signal.aborted) break;
    progress(i, plan.parts.length, "MaterialBindings · " + part.name);
    const { bundle, displayLabel } = part.instance;
    const profiles = bundle.matlProfileCatalog;
    if (!profiles?.profiles.length) { warnings.push(displayLabel + " · missing material profiles"); continue; }
    try {
      const labels = (bundle.modl as ModlDataJson).entries.map(row => row.material_label);
      const binding = buildMaterialBindings({ profiles, warnings: bundle.warnings,
        fbxMaterialNames: Object.fromEntries(labels.map(label => [label, label.trim().replace(/[:\u0000-\u001f]/g, "_") || "unnamed"])) },
        plan.profiles[part.id]);
      const textures = new Set<NonNullable<ReturnType<typeof cache.get>>>();
      for (const mat of binding.materials) {
        for (const ref of [...mat.references, ...Object.values(mat.maps)]) {
          if (signal.aborted) break;
          const inputPath = binding.textureResolve.find(entry => entry.reference === ref.reference)?.nutexbPath;
          if (!inputPath) { ref.textureId = null; warnings.push(displayLabel + " · " + ref.reference); continue; }
          const id = hashes.get(inputPath) ?? await digest(inputPath);
          hashes.set(inputPath, id);
          let texture = cache.get(id);
          if (!texture) {
            let format = plan.textures;
            const path = () => "Shared/Textures/" + id.slice(0, 24) + "." + format;
            const write = () => invoke("nutexb_export_" + format, { inputPath, outputPath: root + "/" + path() });
            try { await write(); } catch (e) {
              if (format !== "png") throw e;
              format = "dds";
              await write();
            }
            texture = { id, format, relative: path(), fileName: fileName(path()), sha256: await digest(root + "/" + path()) };
            cache.set(id, texture);
          }
          ref.textureId = id;
          textures.add(texture);
        }
      }
      const { textureResolve: _, ...data } = binding;
      models.push({ ...data, model: displayLabel, sourceModelKey: displayLabel, textures: [...textures] });
      warnings.push(...binding.warnings);
    } catch (e) { warnings.push(displayLabel + " · " + String(e)); }
  }
  return { models, warnings };
}

type SceneUnits = ReturnType<typeof sceneUnits>;

async function writeFbx(part: Part, clip: Motion | undefined, dest: string, units: SceneUnits,
  action: string | null, baseColors: Record<string, string>, warnings: string[]) {
  if (clip) {
    const result = await exportCompleteMotionFbx({
      nuanmbPath: clip.path, nusktbPath: part.instance.bundle.skelPath!, numdlbPath: part.instance.modlPath,
      outputFbxPath: dest, actionName: action, blenderPath: getBlender51PathOverride(),
    }, [units.centimetersPerSourceUnit, units.centimetersPerSceneUnit], baseColors);
    warnings.push(...result.warnings);
    return { frameCount: result.frameCount };
  }
  const dir = dest.slice(0, dest.lastIndexOf("/"));
  const report = await exportUnitModelsAsFbx([{ rootPath: part.instance.modlPath, outputName: fileName(dest).slice(0, -4), baseColors }],
    dir, { scaleFactor: units.sourceToScene, sceneUnitCm: units.centimetersPerSceneUnit, upAxis: "y_up", exportTextures: false });
  if (!report.totalExported) throw new Error(report.errors.join("\n") || "FBX export failed");
  return {};
}

/** Only the exact planned FBX files may leave staging. Never follow links. */
async function verifyFbxTree(stage: string, paths: readonly string[]) {
  const files = new Set(paths);
  const dirs = new Set<string>();
  for (const path of paths) {
    for (let i = path.indexOf("/"); i > 0; i = path.indexOf("/", i + 1)) dirs.add(path.slice(0, i));
  }
  async function visit(prefix: string) {
    for (const entry of await readDir(prefix ? stage + "/" + prefix : stage)) {
      const path = prefix ? prefix + "/" + entry.name : entry.name;
      if (!entry.isSymlink && entry.isDirectory && dirs.has(path)) await visit(path);
      else if (entry.isSymlink || !entry.isFile || !files.delete(path)) throw new Error("unexpectedFbxFile");
    }
  }
  await visit("");
  if (files.size) throw new Error("missingOutput");
}

async function runFinalFbx(root: string, units: SceneUnits, tasks: Task[],
  signal: AbortSignal, progress: Progress) {
  if (!tasks.length) throw new Error("empty");
  const jobs = tasks.map(({ image, part, clip, path }) => {
    if (image || !part || !path.startsWith("FBX/") || !path.endsWith(".fbx")) throw new Error("unexpectedFbxFile");
    return { part, clip, path: relativePath(path) };
  });
  const paths = jobs.map(job => job.path);
  if (new Set(paths.map(path => path.toLowerCase())).size !== paths.length) throw new Error("occupied");
  const warnings: string[] = [];
  const finish = (status: "completed" | "stopped" | "failed", count: number, error?: string) =>
    ({ status, root, reports: undefined, preview: undefined, count, error, warnings });

  if (signal.aborted) return finish("stopped", 0);
  const parent = root.slice(0, root.lastIndexOf("/"));
  const stage = parent + "/.exvs-fbx-" + crypto.randomUUID();
  await mkdir(stage, { recursive: false });
  let reservedRoot = false;
  let published = false;
  try {
    for (const [i, { part, clip, path }] of jobs.entries()) {
      if (signal.aborted) return finish("stopped", 0);
      progress(i, jobs.length, path);
      const dest = stage + "/" + path;
      await mkdir(dest.slice(0, dest.lastIndexOf("/")), { recursive: true });
      if (await exists(dest)) throw new Error("occupied");
      const action = clip ? fileName(clip.source).replace(/\.nuanmb$/i, "") : null;
      await writeFbx(part, clip, dest, units, action, {}, warnings);
    }
    if (signal.aborted) return finish("stopped", 0);
    await verifyFbxTree(stage, paths);
    if (signal.aborted) return finish("stopped", 0);
    // mkdir without recursion claims a new directory and cannot overwrite.
    // Publish its one FBX directory atomically on the same volume.
    if (await exists(root)) throw new Error("occupied");
    await mkdir(root, { recursive: false });
    reservedRoot = true;
    if (signal.aborted) return finish("stopped", 0);
    await rename(stage + "/FBX", root + "/FBX");
    published = true;
    return finish("completed", paths.length);
  } catch (error) {
    return finish("failed", 0, error instanceof Error ? error.message : String(error));
  } finally {
    // Cleanup errors must not claim an already published export failed or
    // mask the underlying exporter error. Never recursively remove the root.
    const clean = async (path: string, recursive: boolean) => {
      try { await remove(path, { recursive }); }
      catch (error) { warnings.push(String(error)); }
    };
    await clean(stage, true);
    if (reservedRoot && !published) await clean(root, false);
  }
}

// Standard export retains completed files on stop. FOLDER LAYOUT publishes only a completed FBX tree.
export async function runExport(parent: string, plan: Plan, signal: AbortSignal, progress: Progress) {
  const units = sceneUnits(plan.preset, plan.cm);
  const root = await outputRoot(parent, plan.name, plan.exportType);
  const tasks = planTasks(plan);
  // planTasks also renders the dialog. Reject invalid selections only on
  // Start, before creating a directory, report, model or FBX.
  for (const { clip } of tasks) {
    if (clip) assertNativeProjectPaths(clip.path, clip.source);
  }
  if (plan.exportType === "folder-layout") {
    return await runFinalFbx(root, units, tasks, signal, progress);
  }
  if (!tasks.length && plan.textures === "off") throw new Error("empty");
  const date = new Date().toISOString();
  const reports = root + "/_Reports/" + date.replace(/[:.]/g, "-") + "_" + crypto.randomUUID().slice(0, 8);
  await mkdir(root);
  await mkdir(reports, { recursive: true });
  const write = (name: string, body: unknown) => writeTextFile(reports + "/" + name + ".json",
    JSON.stringify(body, null, 2), { createNew: true });
  const results = [];
  const warnings: string[] = [];
  const owners = new Set(tasks.filter(task => !task.clip).map(task => task.part?.id));
  const materialPlan = plan.scope === "selected" ? { ...plan, parts: plan.parts.filter(p => owners.has(p.id)) } : plan;
  const materials = plan.textures !== "off" && materialPlan.parts.length && !signal.aborted
    ? await materialExport(root, materialPlan, signal, progress) : null;
  for (const [i, { path, part, clip, partName, image }] of tasks.entries()) {
    if (signal.aborted) break;
    progress(i, tasks.length, path);
    const info = { path, part: partName, kind: image ? "image" : "fbx", owner: image?.category ?? (part?.body ? "Body" : "Equipment"),
      fields: image?.fields, model: part?.instance.displayLabel, sourceModelKey: part?.instance.displayLabel,
      action: clip ? fileName(clip.source).replace(/\.nuanmb$/i, "") : null, displayAction: clip?.label,
      sourceFileIndex: clip?.index, sourceFile: clip?.source, category: clip?.category };
    try {
      const dest = root + "/" + relativePath(path);
      const dir = dest.slice(0, dest.lastIndexOf("/"));
      await mkdir(dir, { recursive: true });
      if (await exists(dest)) throw new Error("occupied");
      const model = materials?.models.find(m => m.sourceModelKey === part?.instance.displayLabel);
      const baseColors: Record<string, string> = {};
      if (model) {
        for (const mat of model.materials) {
          const texture = model.textures.find(t => t.id === mat.maps.map?.textureId);
          if (texture && mat.maps.map?.enabled !== false) {
            // Static FBX paths are relative to the file. Blender stages the
            // animated model elsewhere and rewrites image paths on export.
            const prefix = clip ? root + "/" : "../".repeat(path.split("/").length - 1);
            baseColors[mat.fbxName] = prefix + texture.relative;
          }
        }
      }
      let frameCount: number | undefined;
      if (image) await exportImage(image, dest);
      else if (part) ({ frameCount } = await writeFbx(part, clip, dest, units, info.action, baseColors, warnings));
      if (!await exists(dest)) throw new Error("missingOutput");
      results.push({ ...info, frameCount, status: "exported" });
    } catch (error) {
      results.push({ ...info, status: "failed", error: String(error) });
      if (clip) break; // A missing Blender or invalid rig must not start hundreds more processes.
    }
  }
  const exported = results.filter(r => r.status === "exported");
  const errors = results.filter(r => "error" in r);
  let preview: string | undefined;
  let previewError: string | undefined;
  if (plan.buildPreview && plan.assembly && !signal.aborted && !errors.length) {
    try {
      progress(0, 1, "Preview.blend");
      await invoke("ssbh_export_blender_preview", { root, layout: plan.assembly, blenderPath: getBlender51PathOverride() });
      preview = "Preview.blend";
    } catch (error) {
      previewError = String(error);
      warnings.push("Preview.blend · " + previewError);
    }
  }
  const status = signal.aborted ? "stopped" : errors.length || previewError || (materials && !materials.models.length) ? "failed" : "completed";
  const common = { unitId: plan.unit && "U" + plan.unit.id, exportName: plan.name, status,
    sourceRoot: root, sceneUnits: units, scope: plan.scope, createdAt: date, ueImport: "not-executed",
    assembly: status === "stopped" || errors.length ? undefined : plan.assembly, preview };
  if (materials) await write("MaterialBindings", { ...common, schema: "exvs-mod-project-materials-v1", ...materials });
  if (plan.images.length) await write("ImageBindings", { ...common, schema: "exvs-mod-project-images-v1", results: exported.filter(r => r.kind === "image") });
  await write("ExportReport", { ...common, unitName: plan.unit?.name, results, expected: tasks.length, warnings,
    materialWarnings: materials?.warnings, motionStructure: plan.structure, model: plan.unit?.model, motion: plan.unit?.motion });
  await write("ImportManifest", { ...common, schema: "exvs-mod-project-asset-export-v3",
    materials: materials ? "MaterialBindings.json" : null, entries: exported,
    images: plan.images.length ? "ImageBindings.json" : null });
  return { status, root, reports, count: exported.length, preview, error: errors[0]?.error ?? previewError,
    warnings: [...warnings, ...materials?.warnings ?? []] };
}
