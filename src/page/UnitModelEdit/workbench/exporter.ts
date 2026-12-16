import { assertNotNuanmbExport } from "@/utils/nuanmbExportPaths";
import { invoke } from "@tauri-apps/api/core";
import { exists, mkdir, readFile, writeTextFile } from "@tauri-apps/plugin-fs";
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

export type Plan = {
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
  for (const image of plan.images) tasks.push({ image, path: "Images/" + image.category + "/" + image.name + ".png" });
  return tasks;
}

export async function outputRoot(parent: string, name: string) {
  if (!parent || !validName(name)) throw new Error("invalidName");
  assertNotNuanmbExport(parent);
  const root = parent.replace(/[\\/]+$/, "") + "/" + name;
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

// Each export owns a new directory. A stopped batch retains completed files and an accurate report.
export async function runExport(parent: string, plan: Plan, signal: AbortSignal, progress: Progress) {
  const units = sceneUnits(plan.preset, plan.cm);
  const root = await outputRoot(parent, plan.name);
  const tasks = planTasks(plan);
  // planTasks also renders the dialog. Reject invalid selections only on
  // Start, before creating a directory, report, model or FBX.
  for (const { clip } of tasks) {
    if (clip) assertNotNuanmbExport(clip.path, clip.source);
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
      else if (part && clip) {
        const result = await exportCompleteMotionFbx({
          nuanmbPath: clip.path, nusktbPath: part.instance.bundle.skelPath!, numdlbPath: part.instance.modlPath,
          outputFbxPath: dest, actionName: info.action, blenderPath: getBlender51PathOverride(),
        }, [plan.cm, units.centimetersPerSceneUnit], baseColors);
        frameCount = result.frameCount;
        warnings.push(...result.warnings);
      } else if (part) {
        const report = await exportUnitModelsAsFbx([{ rootPath: part.instance.modlPath, outputName: fileName(dest).slice(0, -4), baseColors }],
          dir, { scaleFactor: units.sourceToScene, sceneUnitCm: units.centimetersPerSceneUnit, upAxis: "y_up", exportTextures: false });
        if (!report.totalExported) throw new Error(report.errors.join("\n") || "FBX export failed");
      }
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
