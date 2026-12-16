import * as fs from "node:fs/promises";
import { basename, dirname, join, relative } from "node:path";
import { tmpdir } from "node:os";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { inspectMotionFbx, importMotionFbx } from "@/components/ssbh-model-preview/motionFbxImportService";
import { discoverStructureJsonBesideFolder } from "@/page/Extract/findStructureJson";
import {
  copyMotionSourceToItem, inspectMotionFolder, listNuanmbFilesInDirectory,
} from "@/services/motionFolder/motionFolderService";
import { repackFolderUsingStructure } from "@/utils/repackRunner";
import type { SsbhModelPreviewInstance } from "@/components/ssbh-model-preview/types";
import type { Motion } from "./library";
import type { Part } from "./parts";
import { clipKey, planTasks, runExport, type Plan } from "./exporter";

const io = vi.hoisted(() => ({ invoke: vi.fn(), writeTextFile: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: io.invoke }));
vi.mock("@tauri-apps/plugin-fs", async () => {
  const fs = await import("node:fs/promises");
  return {
    exists: (p: string) => fs.access(p).then(() => true, () => false),
    mkdir: fs.mkdir, readFile: fs.readFile, remove: fs.rm, rename: fs.rename,
    readDir: async (p: string) => (await fs.readdir(p, { withFileTypes: true })).map((entry) => ({
      name: entry.name, isDirectory: entry.isDirectory(), isFile: entry.isFile(), isSymlink: entry.isSymbolicLink(),
    })),
    readTextFile: (p: string) => fs.readFile(p, "utf8"),
    writeTextFile: io.writeTextFile,
  };
});
const body = { id: "b", name: "body_normal", body: true,
  instance: { modlPath: "body.numdlb", bundle: { sourceKind: "disk", skelPath: "body.nusktb" } } as SsbhModelPreviewInstance } as Part;
const shield = { id: "s", name: "shield", body: false,
  instance: { modlPath: "shield.numdlb", bundle: { sourceKind: "disk", skelPath: "shield.nusktb" } } as SsbhModelPreviewInstance } as Part;
const motion: Motion = { path: "native/0/0/11/strike.nuanmb", source: "native/0/0/11/strike.nuanmb",
  label: "strike", index: 119, category: "Skill/FullBody" };
const shieldMotion = { ...motion, index: 120, label: "shield_strike", path: "native/0/0/11/shield_strike.nuanmb", source: "native/0/0/11/shield_strike.nuanmb" };

function plan(overrides: Partial<Plan> = {}): Plan {
  return {
    exportType: "folder-layout",
    name: "RX78", preset: "ue", cm: 10, scope: "all", models: true,
    parts: [body, shield], textures: "png", profiles: {},
    groups: new Map([[body.id, [motion]], [shield.id, [shieldMotion]]]),
    // Stale sidecar/preview options cannot affect the final mode.
    buildPreview: true, assembly: { form: "normal", body: "model.fbx", mounts: [] },
    structure: "native_structure.json",
    images: [{ name: "model", file: "model.nutexb", category: "Unit", fields: ["sprite"] }],
    ...overrides,
  };
}

describe("final FBX FOLDER LAYOUT", () => {
  let parent: string;
  let target: string;
  let afterWrite: ((dest: string) => Promise<void> | void) | undefined;
  const realFbxBody = "example FBX fixture";
  beforeEach(async () => {
    vi.clearAllMocks();
    afterWrite = undefined;
    parent = (await fs.mkdtemp(join(tmpdir(), "exvs-fbx-test-"))).replaceAll("\\", "/");
    target = parent + "/RX78 [FBX Export]";
    // No backend mock for reports or images: a forbidden dispatch fails the test.
    io.invoke.mockImplementation(async (command, args) => {
      if (command === "unit_model_batch_export_fbx" || command === "ssbh_export_complete_motion_fbx") {
        const dest = command === "unit_model_batch_export_fbx"
          ? join(args.outputDir, args.entries[0].outputName + ".fbx")
          : args.request.outputFbxPath;
        await fs.writeFile(dest, realFbxBody, { flag: "wx" });
        await afterWrite?.(dest);
        return command === "unit_model_batch_export_fbx" ? { totalExported: 1, errors: [] } :
          { frameCount: 60, warnings: ["diagnostic"] };
      }
      if (command === "ssbh_inspect_motion_fbx") return { stacks: [{ name: "strike" }] };
      if (command === "ssbh_import_motion_fbx") return { outputPath: args.request.outputNuanmbPath };
      throw new Error("Unexpected command: " + command);
    });
  });
  afterEach(async () => { await fs.rm(parent, { recursive: true }); });

  it("exports the author's exact body/part paths and existing scene scale, with only FBX files", async () => {
    const p = plan();
    const tasks = planTasks(p);
    expect(tasks.map(t => t.path)).toEqual([
      "FBX/Body/Models/RX78_Body.fbx",
      "FBX/Body/Animations/Skill/FullBody/RX78_Body_strike.fbx",
      "FBX/Equipment/Part_shield/Models/RX78_Part_shield.fbx",
      "FBX/Equipment/Part_shield/Animations/Skill/FullBody/RX78_Part_shield_shield_strike.fbx",
    ]);
    const result = await runExport(parent, p, new AbortController().signal, vi.fn());
    expect(result).toMatchObject({ status: "completed", root: target, count: 4, reports: undefined, preview: undefined });
    expect(await fs.readdir(parent)).toEqual([basename(target)]);
    const files = (await fs.readdir(target, { recursive: true, withFileTypes: true })).filter(entry => entry.isFile());
    expect(files.map(entry => relative(target, join(entry.parentPath, entry.name)).replaceAll("\\","/")).sort()).toEqual(tasks.map(t => t.path).sort());
    for (const task of tasks) expect(await fs.readFile(join(target, task.path), "utf8")).toBe(realFbxBody);
    expect(io.invoke).toHaveBeenCalledWith("unit_model_batch_export_fbx", expect.objectContaining({
      scaleFactor: 10, sceneUnitCm: 1, exportTextures: false,
    }));
    expect(io.invoke).toHaveBeenCalledWith("ssbh_export_complete_motion_fbx", expect.objectContaining({
      request: expect.objectContaining({ nuanmbPath: motion.path, nusktbPath: "body.nusktb", actionName: "strike" }),
      sceneUnits: [10, 1], baseColors: {},
    }));
    expect(io.invoke).toHaveBeenCalledTimes(4);
    expect(io.writeTextFile).not.toHaveBeenCalled();
  });

  it("can export just one selected motion, never the body model or image", async () => {
    const selection = new Set([clipKey(body.id, motion.path)]);
    await expect(runExport(parent, plan({ scope: "selected", selection }), new AbortController().signal, vi.fn()))
      .resolves.toMatchObject({ status: "completed", count: 1 });
    expect(io.invoke).toHaveBeenCalledTimes(1);
    expect(io.invoke.mock.calls[0][0]).toBe("ssbh_export_complete_motion_fbx");
  });

  it("does not run an image-only or empty export as FOLDER LAYOUT", async () => {
    await expect(runExport(parent, plan({ parts: [] }), new AbortController().signal, vi.fn()))
      .rejects.toThrow("empty");
    expect(await fs.readdir(parent)).toEqual([]);
    expect(io.invoke).not.toHaveBeenCalled();
  });

  it.each(["stop", "native failure", "extra sidecar", "missing file"] as const)(
    "publishes nothing on %s and cleans its own temporary files", async (way) => {
      const job = new AbortController();
      await fs.writeFile(parent + "/untouched", "keep");
      afterWrite = async (dest) => {
        if (way === "stop") job.abort();
        else if (way === "extra sidecar") await fs.writeFile(dirname(dest) + "/dummy.json", "{}");
        else if (way === "missing file") await fs.rm(dest);
        else throw new Error("native failed");
      };
      const result = await runExport(parent, plan(), job.signal, vi.fn());
      expect(result).toMatchObject({ status: way === "stop" ? "stopped" : "failed", count: 0 });
      expect(await fs.readdir(parent)).toEqual(["untouched"]);
      expect(await fs.readFile(parent + "/untouched", "utf8")).toBe("keep");
      expect(io.writeTextFile).not.toHaveBeenCalled();
    },
  );

  it("protects an existing output even if it arrives during the export", async () => {
    afterWrite = async () => {
      await fs.mkdir(target, { recursive: true });
      await fs.writeFile(target + "/keep", "unchanged");
    };
    await expect(runExport(parent, plan(), new AbortController().signal, vi.fn()))
      .resolves.toMatchObject({ status: "failed", count: 0 });
    expect(await fs.readdir(parent)).toEqual([basename(target)]);
    expect(await fs.readdir(target)).toEqual(["keep"]);
    expect(await fs.readFile(target + "/keep", "utf8")).toBe("unchanged");
    io.invoke.mockClear();
    await expect(runExport(parent, plan(), new AbortController().signal, vi.fn())).rejects.toThrow("occupied");
    expect(io.invoke).not.toHaveBeenCalled();
  });

  it("keeps both marked trees out of native repack and editing, but allows deliberate FBX conversion", async () => {
    const normal = parent + "/FOLDER LAYOUT practice";
    const structure = normal + "_structure.json";
    await fs.mkdir(normal);
    await fs.writeFile(structure, JSON.stringify({ HashName: "0xAABBCCDD", SubFileStructure: [] }));
    await expect(discoverStructureJsonBesideFolder(normal)).resolves.toMatchObject({ ok: true, structureJsonPath: structure });
    for (const root of [target, parent + "/Original [FOLDER LAYOUT]"]) {
      const subdir = root + "/FBX/Body";
      await fs.mkdir(subdir, { recursive: true });
      for (const path of [root, subdir, subdir.replaceAll("/", "\\").toLowerCase()]) {
        await expect(discoverStructureJsonBesideFolder(path)).resolves.toMatchObject({ ok: false, error: expect.stringMatching(/FBX-only|FOLDER LAYOUT/) });
      }
      await expect(repackFolderUsingStructure({ inputFolderPath: root, structurePath: structure })).rejects.toThrow(/FBX-only|FOLDER LAYOUT/);
      await expect(inspectMotionFolder(root, structure)).rejects.toThrow(/FBX-only|FOLDER LAYOUT/);
      await expect(listNuanmbFilesInDirectory(subdir)).rejects.toThrow(/FBX-only|FOLDER LAYOUT/);
      await expect(copyMotionSourceToItem(subdir + "/accidental.nuanmb", normal + "/keep.nuanmb")).rejects.toThrow(/FBX-only|FOLDER LAYOUT/);
    }
    expect(io.invoke).not.toHaveBeenCalled();
    const fbxPath = target + "/FBX/Body/strike.fbx";
    const request = { fbxPath, outputNuanmbPath: normal + "/converted.nuanmb", nusktbPath: "body.nusktb",
      templateNuanmbPath: null, animationStackName: "strike", rigBindingPolicy: "exactHierarchy" as const, omitAthHelperBones: true };
    await expect(inspectMotionFbx(fbxPath)).resolves.toMatchObject({ stacks: [{ name: "strike" }] });
    await expect(importMotionFbx(request)).resolves.toMatchObject({ outputPath: request.outputNuanmbPath });
    expect(io.invoke).toHaveBeenCalledWith("ssbh_import_motion_fbx", { request });
  });
});
