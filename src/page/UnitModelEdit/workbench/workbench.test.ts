import { describe, expect, it, vi } from "vitest";
import { pinPreviewRoot } from "@/components/ssbh-model-preview/motionPlaybackMath";
import type { MotionClip, MotionFrameSample } from "@/components/ssbh-model-preview/motionPreviewTypes";
import { prepare, filterUnits, listClips, type Unit } from "./library";
import { imageReferences } from "./images";
import { describeParts, groupClips, suggestMounts } from "./parts";
import { clipKey, outputRoot, planTasks, sceneUnits, validName, runExport, type Plan } from "./exporter";
import type { SsbhModelPreviewInstance } from "@/components/ssbh-model-preview/types";
import { readManifest } from "./assetPaths";
import { buildMaterialBindings } from "./material-bindings.mjs";

const io = vi.hoisted(() => {
  const files = new Set<string>();
  const exportFile = async (cmd: string, args: { outputDir: string; entries: { outputName: string }[]; request: { outputFbxPath: string } }) => {
    if (cmd === "unit_model_batch_export_fbx") {
      files.add(args.outputDir + "/" + args.entries[0].outputName + ".fbx");
      return { totalExported: 1, errors: [] };
    }
    files.add(args.request.outputFbxPath);
    return { frameCount: 60, warnings: [] };
  };
  const extract = vi.fn(async (_asset: unknown, target: { folderPath: string; structureJsonPath: string }) => {
    files.add(target.folderPath);
    files.add(target.structureJsonPath);
    return { success: true };
  });
  const resolve = vi.fn(async (root: string, _document: unknown, _routeId: string, _hash: string, name: string) => ({
    routeRootPath: root + "/003motion", folderPath: root + "/003motion/" + name,
    structureJsonPath: root + "/003motion/" + name + "_structure.json",
  }));
  return { files, exportFile, extract, resolve, exists: vi.fn(async (path: string) => files.has(path)),
    invoke: vi.fn(exportFile), write: vi.fn(async (_file: string, _body: string) => {}) };
});
vi.mock("@/page/TestEditor/components/character-id-table/extractFhm2d", () => ({ extractAsset: io.extract }));
vi.mock("@/services/testEditorWorkspace/paths", () => ({
  resolveFhm2dPackPaths: io.resolve, clearFhm2dPackResolutionCache: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-fs", () => ({ exists: io.exists, mkdir: vi.fn(), writeTextFile: io.write }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: io.invoke }));

const path = "D:/WS/003motion/unit_structure.json";
function list(...names: string[]) {
  return listClips({ SubFileData: names.map((name, fileIndex) => ({ fileUrl: ".\\unit\\0\\" + name + ".nuanmb", fileIndex })) }, path);
}
const clips = list("001hito_001aaa_001bbb_001_kamae_sht_gnd_fr", "400stick_001aaa_001bbb_001_pack00_jump_sht_gnd_fr",
  "400stick_001aaa_001bbb_001_other_jump_sht_gnd_fr");
const instance = (id: string, bones: string[]) => ({
  id, displayLabel: "001aaa_001bbb_001_" + id, modlPath: id + ".numdlb",
  bundle: { sourceKind: "disk", skelPath: id + ".nusktb", skel: { bones: bones.map(name => ({ name })) } },
} as SsbhModelPreviewInstance);
const parts = describeParts([instance("body_normal", ["ATH_PACK"]), instance("wep_pack00", ["GRIP"])]);
const plan: Plan = { name: "Unit1", cm: 10, preset: "ue", groups: groupClips(parts, clips), parts,
  models: true, textures: "off", scope: "all", profiles: {}, images: [] };

describe("OB unit browser", () => {
  it("keeps the ID for shared models and combines role, series and cost with text search", () => {
    const unit: Unit = { id: 123, name: "A", series: "First", pilot: "Fox", role: "boss", cost: 3000, model: -1, motion: 3 };
    const rows = [unit, { ...unit, id: 321, cost: 2000 }];
    expect(filterUnits(rows, "fox", "First", "boss", "2000")).toEqual([rows[1]]);
  });
  it("searches model and motion packs by their name-map names, not by hash", () => {
    // 0x0C76B23B / 0x22B09AB8 are the V2 Gundam model and motion packs in fhm2d-name-map.generated.json.
    const unit: Unit = { id: 5001001, name: "V2", series: "", pilot: "", role: "playable", model: 0x0C76B23B, motion: 0x22B09AB8 };
    expect(filterUnits([unit], "005vgundm_001v2gndm", "", "", "")).toEqual([unit]);
    expect(filterUnits([unit], "0C76B23B", "", "", "")).toEqual([]);
  });
  it("follows structure paths, retains indices and separates unassigned motions", () => {
    expect(clips[0]).toMatchObject({ label: "kamae_sht_gnd_fr", index: 0, category: "Movement/Idle" });
    expect(clips[0].path).toContain("D:/WS/003motion/unit/0/");
    expect(plan.groups.get(parts[1].id)).toEqual([clips[1]]);
    expect(plan.groups.get("")).toEqual([clips[2]]);
    expect(suggestMounts(parts[0], parts)[0]).toMatchObject({ parentBoneName: "ATH_PACK", childBoneName: "GRIP" });
    expect(() => list("..\\..\\..\\outside")).toThrow("unsafe");
  });
  it("pins the preview root without changing sampled motion data", () => {
    const frame = (x: number) => ({ boneLocals: [{ translation: [x, 1, 2], rotation: [0, 0, 0, 1], scale: [1, 1, 1] }] } as MotionFrameSample);
    const sample = frame(7);
    const result = pinPreviewRoot(sample, { frames: [frame(0)] } as MotionClip, { bones: [{ name: "GBL_RT", parent_index: null }] });
    expect(result.boneLocals[0].translation[0]).toBe(0);
    expect(sample.boneLocals[0].translation[0]).toBe(7);
  });
  it("extracts into the name-map folder and reuses an existing project without rewriting it", async () => {
    // 0x5283CDCF is the RX-78-2 motion pack, "001hito_001gundam_001gundam_001" in fhm2d-name-map.generated.json.
    const lib = { workspaceRoot: "D:/WS", workspaceDocument: {} } as Parameters<typeof prepare>[0];
    const configured = { folderPath: "D:/WS/003motion/0x5283CDCF", routeRootPath: "D:/WS/003motion", structureJsonPath: path };
    const asset = { fieldKey: "Motion", routeId: "unit.motion", hashHex: "0x5283CDCF", sourceExists: true,
      isMotionAsset: true, workspacePack: { configured } } as unknown as Parameters<typeof prepare>[1];
    const named = "D:/WS/003motion/001hito_001gundam_001gundam_001";
    io.write.mockClear();
    expect(await prepare(lib, asset, false)).toBeNull();
    const target = await prepare(lib, asset, true);
    if (!target) throw new Error("prepare returned no target");
    expect(target.folderPath).toBe(named);
    expect(io.extract).toHaveBeenCalledWith(asset, expect.objectContaining({ folderPath: named }));
    await expect(prepare(lib, asset, true)).rejects.toThrow("occupied");
    const existing = { ...asset, workspacePack: { ...asset.workspacePack, existing: target } };
    expect(await prepare(lib, existing, true)).toBe(target);
    expect(io.extract).toHaveBeenCalledTimes(1);
    expect(io.write).not.toHaveBeenCalled();
  });
  it("keeps display categories separate from fileUrl and preserves shared references to body and part slots", () => {
    const pack = {
      SubFileData: [{ fileIndex: 7, fileUrl: ".\\unit\\0\\11\\kamae_sht_gnd_fr.nuanmb" }],
      SubFileStructure: [{ type: "Folder", unk1: "01000000" },
        { type: "Item", fileIndex: 7, unk2: "01000000" }, { type: "Item", fileIndex: 7, unk2: "02000000" }],
    };
    const before = JSON.stringify(pack);
    const views = listClips(pack, path);
    expect(views.map(clip => [clip.category, clip.index, clip.bundleKey, clip.modelId])).toEqual([
      ["Movement/Idle", 7, 0, 1], ["Movement/Idle", 7, 0, 2],
    ]);
    expect(views.every(clip => clip.path === "D:/WS/003motion/unit/0/11/kamae_sht_gnd_fr.nuanmb")).toBe(true);
    expect(JSON.stringify(pack)).toBe(before);
  });
  it("does not open or write loose exports as projects", async () => {
    const root = "D:/Out/unit [FOLDER LAYOUT]";
    const configured = { folderPath: root + "/motion", structureJsonPath: root + "/motion_structure.json" };
    const asset = { fieldKey: "Motion", routeId: "unit.motion", hashHex: "0x5283CDCF", sourceExists: true,
      isMotionAsset: true, workspacePack: { configured } } as unknown as Parameters<typeof prepare>[1];
    await expect(prepare({ workspaceRoot: root, workspaceDocument: {} } as Parameters<typeof prepare>[0], asset, true))
      .rejects.toThrow("FOLDER LAYOUT");
    await expect(outputRoot(root, "MyFBX")).rejects.toThrow("FOLDER LAYOUT");
    const loose = { ...clips[0], path: root + "/motion/Animations/Movement/Idle/file.nuanmb" };
    const marked = { ...plan, groups: new Map([[parts[0].id, [loose]]]) };
    expect(() => planTasks(marked)).not.toThrow();
    io.invoke.mockClear();
    io.write.mockClear();
    await expect(runExport("D:/Safe", marked, new AbortController().signal, vi.fn())).rejects.toThrow("FOLDER LAYOUT");
    expect(io.invoke).not.toHaveBeenCalled();
    expect(io.write).not.toHaveBeenCalled();
  });
  it("deduplicates picture references and preserves signed hashes", () => {
    const refs = imageReferences({ msVsL: -10, msVsR: -10, vsPL: 1, vsPR: 0 });
    expect(refs.size).toBe(2);
    expect(refs.get((-10) >>> 0)?.fields).toEqual(["msVsL", "msVsR"]);
  });
  it("records material semantics using the selected runtime profile", () => {
    const entry = { material_label: "Body", shader_label: "vsngCharaBasic", textures: [{ param_id: "BaseColorMap", data: "tex" }] };
    const binding = buildMaterialBindings({ profiles: { defaultProfileId: "nust", profiles: [
      { id: "nust", fileName: "model.numatb", filePath: "", matl: { entries: [entry] }, textureRefs: [], resolvedNutexbPaths: [], textureResolve: [] },
    ] }, fbxMaterialNames: { Body: "Body" }, warnings: [] });
    expect(binding.materials[0].maps.map.reference).toBe("tex");
  });
});
describe("unit export", () => {
  it("exports only checked parts and owner-specific motions, retaining whole-unit names", () => {
    const groups = new Map([[parts[0].id, [clips[0]]], [parts[1].id, [clips[0], clips[1]]]]);
    const selection = new Set([parts[0].id, clipKey(parts[1].id, clips[0].path)]);
    const tasks = planTasks({ ...plan, groups, selection, scope: "selected" });
    expect(tasks.map(task => [task.part?.id, task.clip?.path])).toEqual([
      [parts[0].id, undefined], [parts[1].id, clips[0].path],
    ]);
    expect(tasks[0].path).toBe(planTasks(plan)[0].path);
    expect(planTasks({ ...plan, selection: new Set(), scope: "selected" })).toEqual([]);
  });
  it("does not add an FBX model or materials to a motion-only selection", async () => {
    io.write.mockClear();
    const selection = new Set([clipKey(parts[0].id, clips[0].path)]);
    const report = await runExport("D:/Out", { ...plan, name: "Action", scope: "selected", selection,
      textures: "png" }, new AbortController().signal, vi.fn());
    expect(report).toMatchObject({ count: 1, status: "completed" });
    expect(io.write.mock.calls.some(([file]) => file.endsWith("MaterialBindings.json"))).toBe(false);
    const manifest = JSON.parse(io.write.mock.calls.find(([file]) => file.endsWith("ImportManifest.json"))![1]);
    expect(readManifest(manifest)).toHaveLength(1);
    expect(manifest.entries[0].sourceFileIndex).toBe(0);
  });
  it("keeps numeric scaling and FBX physical units consistent", () => {
    for (const preset of ["exvs", "ue", "unity"] as const) {
      const units = sceneUnits(preset, 10);
      expect(units.sourceToScene * units.fbxUnitScaleFactor).toBe(10);
    }
    expect(() => sceneUnits("ue", NaN)).toThrow("calibration");
  });
  it("uses one classified structure for static models and animated parts", () => {
    const tasks = planTasks(plan);
    expect(tasks).toHaveLength(4);
    expect(tasks[1].path).toContain("FBX/Body/Animations/Movement/Idle/");
    expect(tasks[2].path).toContain("FBX/Equipment/Part_pack00/Models/");
    expect(tasks.map(task => task.clip)).not.toContain(clips[2]);
  });
  it("rejects invalid names and never overwrites an export folder", async () => {
    for (const name of ["CON", "C:/a", "../data", "A/B", "a.", ""]) expect(validName(name)).toBe(false);
    io.exists.mockResolvedValueOnce(true);
    await expect(outputRoot("D:/Output", "Unit1")).rejects.toThrow("occupied");
  });
  it("exports to the selected scale, writes an importable report and preserves the source clip index", async () => {
    io.write.mockClear();
    const result = await runExport("D:/Output", plan, new AbortController().signal, vi.fn());
    expect(result).toMatchObject({ count: 4, status: "completed" });
    expect(io.invoke).toHaveBeenCalledWith("unit_model_batch_export_fbx", expect.objectContaining({ scaleFactor: 10, sceneUnitCm: 1 }));
    expect(io.invoke).toHaveBeenCalledWith("ssbh_export_complete_motion_fbx", expect.objectContaining({ sceneUnits: [10, 1] }));
    const manifest = JSON.parse(io.write.mock.calls.find(([file]) => file.endsWith("ImportManifest.json"))![1]);
    expect(readManifest(manifest)).toHaveLength(4);
    expect(manifest.entries[1].sourceFileIndex).toBe(0);
  });
  it.each([true, false])("reports the optional preview separately from the selected FBX files (success = %s)", async ok => {
    io.write.mockClear();
    const assembly = { form: "normal", body: planTasks(plan)[1].path, mounts: [] };
    io.invoke.mockClear();
    io.invoke.mockImplementation(async (cmd, args) => {
      if (cmd !== "ssbh_export_blender_preview") return io.exportFile(cmd, args);
      if (!ok) throw new Error("preview unavailable");
      return { frameCount: 60, warnings: [] };
    });
    try {
      const result = await runExport("D:/Output", { ...plan, name: "Assemble" + ok, assembly, buildPreview: true },
        new AbortController().signal, vi.fn());
      expect(io.invoke).toHaveBeenLastCalledWith("ssbh_export_blender_preview",
        expect.objectContaining({ root: result.root, layout: assembly }));
      expect(result).toMatchObject({ count: 4, status: ok ? "completed" : "failed" });
      expect(result.preview).toBe(ok ? "Preview.blend" : undefined);
      if (!ok) expect(result.error).toContain("preview unavailable");
      const manifest = JSON.parse(io.write.mock.calls.find(([file]) => file.endsWith("ImportManifest.json"))![1]);
      expect(manifest.assembly).toEqual(assembly);
      expect(readManifest(manifest)).toHaveLength(4);
    } finally {
      io.invoke.mockImplementation(io.exportFile);
    }
  });
  it("stops the queue at the next boundary and reports only completed files", async () => {
    const job = new AbortController();
    io.files.clear();
    io.invoke.mockImplementationOnce(async (cmd, args) => { job.abort(); return io.exportFile(cmd, args); });
    const report = await runExport("D:/Output", plan, job.signal, vi.fn());
    expect(report).toMatchObject({ status: "stopped", count: 1 });
  });
});
