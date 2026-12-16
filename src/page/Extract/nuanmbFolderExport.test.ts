import * as fs from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  copyMotionSourceToItem,
  inspectMotionFolder,
  listNuanmbFilesInDirectory,
  type MotionStructureProject,
} from "@/services/motionFolder/motionFolderService";
import { repackFolderUsingStructure, repackFolderUsingStructureToModFolder } from "@/utils/repackRunner";
import { discoverStructureJsonBesideFolder } from "./findStructureJson";
import { exportNuanmbFolder, planNuanmbExport } from "./nuanmbFolderExport";

const api = vi.hoisted(() => ({ invoke: vi.fn(), tempDir: vi.fn(), readDir: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: api.invoke }));
vi.mock("@tauri-apps/api/path", () => ({ tempDir: api.tempDir }));
vi.mock("@tauri-apps/plugin-fs", async () => {
  const io = await import("node:fs/promises");
  return {
    exists: (p: string) => io.access(p).then(() => true, () => false),
    mkdir: io.mkdir,
    readTextFile: (p: string) => io.readFile(p, "utf8"),
    readDir: api.readDir,
    remove: io.rm,
    rename: io.rename,
  };
});

function pack(...names: string[]): MotionStructureProject {
  return {
    Magic: 14, UnkCount: 3, Fhm2dTotalCount: names.length,
    SubFileData: names.map((name, i) => ({
      fileIndex: i + 10, index: i, fileType: ".bin", fileUrl: ".\\motion\\0\\" + i + "\\" + name,
    })),
    SubFileStructure: names.map((_, i) => ({ type: "Item", fileIndex: i + 10 })),
  };
}

describe("NUANMB-only classification", () => {
  it("keeps filenames, disambiguates duplicate names by physical index and ignores shared aliases", () => {
    const project = pack("stepbgn_stk_gnd_fr.nuanmb", "STEPBGN_stk_gnd_fr.NUANMB", "custom.nuanmb");
    project.SubFileStructure.push({ type: "Item", fileIndex: 10 });
    const before = JSON.stringify(project);
    expect(planNuanmbExport(project).map((row) => row.to)).toEqual([
      "motion/Animations/Movement/Step/10/stepbgn_stk_gnd_fr.nuanmb",
      "motion/Animations/Movement/Step/11/STEPBGN_stk_gnd_fr.NUANMB",
      "motion/Animations/Unclassified/custom.nuanmb",
    ]);
    expect(JSON.stringify(project)).toBe(before);
  });

  it.each(["wrong.fbx", "../outside.nuanmb", "D:\\other.nuanmb", "CON.nuanmb"])(
    "rejects unsafe or mixed entries: %s", (name) => {
      expect(() => planNuanmbExport(pack("normal.nuanmb", name))).toThrow();
    },
  );

  it("rejects an empty, incomplete or ambiguous file table", () => {
    expect(() => planNuanmbExport(pack())).toThrow();
    const project = pack("a.nuanmb", "b.nuanmb");
    project.SubFileStructure.pop();
    expect(() => planNuanmbExport(project)).toThrow();
    project.SubFileData[1].fileIndex = 10;
    expect(() => planNuanmbExport(project)).toThrow();
  });
});

describe("loose export and project boundaries", () => {
  const clips = ["guardhitbk_stk_air_fr.nuanmb", "test_stk_air_fr.nuanmb"];
  const payload = Buffer.alloc(96);
  payload.write("HBSS");
  payload.write("MINA", 0x10);
  let base: string;
  let output: string;
  let target: string;
  let failOn: string | undefined;

  beforeEach(async () => {
    vi.clearAllMocks();
    failOn = undefined;
    base = (await fs.mkdtemp(join(tmpdir(), "nuanmb-export-"))).replaceAll("\\", "/");
    output = base + "/output";
    target = output + "/motion [FOLDER LAYOUT]";
    await fs.mkdir(output);
    api.tempDir.mockResolvedValue(base);
    api.invoke.mockImplementation(async (command, args) => {
      if (command === "extract_fhm2d_to_folder") {
        expect(args).toMatchObject({ sourcePath: "test.fhm2d", format: "fhm2d_motion", writeMetaBin: false });
        expect(args.outDir).not.toContain(output);
        await fs.writeFile(args.outDir + "_structure.json", JSON.stringify(pack(...clips)));
        for (const [i, name] of clips.entries()) {
          const dir = args.outDir + "/0/" + i;
          await fs.mkdir(dir, { recursive: true });
          await fs.writeFile(dir + "/" + name, failOn === name ? Buffer.alloc(96) : payload);
        }
        return {};
      }
      if (command === "read_file") return new Uint8Array(await fs.readFile(args.path)).buffer;
      if (command === "copy_file_to_path") {
        expect(args.overwrite).toBe(false);
        await fs.mkdir(dirname(args.targetPath), { recursive: true });
        return fs.copyFile(args.sourcePath, args.targetPath, fs.constants.COPYFILE_EXCL);
      }
      throw new Error("Unexpected command: " + command);
    });
  });
  afterEach(async () => { await fs.rm(base, { recursive: true }); });

  it("publishes only unchanged clips and cleans scratch; cannot merge with or replace an existing export", async () => {
    await expect(exportNuanmbFolder("test.fhm2d", output, "motion")).resolves.toEqual({ folder: target, count: 2 });
    expect(await fs.readdir(base)).toEqual(["output"]);
    expect(await fs.readdir(output)).toEqual(["motion [FOLDER LAYOUT]"]);
    const files = (await fs.readdir(target, { recursive: true, withFileTypes: true })).filter((e) => e.isFile());
    expect(files).toHaveLength(2);
    for (const [i, category] of ["Guard", "FullBody"].entries()) {
      expect(await fs.readFile(target + "/motion/Animations/Skill/" + category + "/" + clips[i])).toEqual(payload);
    }
    await expect(exportNuanmbFolder("test.fhm2d", output, "motion")).rejects.toThrow(/already exists/);
  });

  it("does not publish partial exports when a later file has a false extension", async () => {
    failOn = clips[1];
    await expect(exportNuanmbFolder("test.fhm2d", output, "motion")).rejects.toThrow(/only .nuanmb/);
    expect(await fs.readdir(base)).toEqual(["output"]);
    expect(await fs.readdir(output)).toEqual([]);
  });

  it("never publishes on extractor naming failure or inside an existing project", async () => {
    api.invoke.mockResolvedValueOnce({ namingError: "bad name" });
    await expect(exportNuanmbFolder("test.fhm2d", output, "motion")).rejects.toThrow("bad name");
    expect(await fs.readdir(base)).toEqual(["output"]);
    await fs.writeFile(output + "_structure.json", "{}");
    await expect(exportNuanmbFolder("test.fhm2d", output, "motion")).rejects.toThrow(/outside/);
    expect(await fs.readdir(output)).toEqual([]);
  });

  it("guards legacy pack ancestors but not unrelated JSON files", async () => {
    const nested = output + "/nested";
    await fs.mkdir(nested);
    await fs.writeFile(output + ".json", JSON.stringify(pack(...clips)));
    await expect(exportNuanmbFolder("test.fhm2d", nested, "motion")).rejects.toThrow(/outside/);
    expect(api.invoke).not.toHaveBeenCalled();
    await fs.writeFile(output + ".json", "{}");
    await expect(exportNuanmbFolder("test.fhm2d", nested, "motion")).resolves.toMatchObject({ count: 2 });
  });

  it("refuses repack discovery, mod output, edit, bundle-add and file replacement from the marked tree", async () => {
    const sub = target + "/motion/Animations/Skill/FullBody";
    const structurePath = output + "/motion_structure.json";
    const params = { inputFolderPath: sub, structurePath };
    await fs.writeFile(structurePath, JSON.stringify(pack(...clips)));
    for (const path of [target, sub, sub.toLowerCase().replaceAll("/", "\\")]) {
      expect(await discoverStructureJsonBesideFolder(path)).toMatchObject({ ok: false, error: expect.stringContaining("FOLDER LAYOUT") });
    }
    await expect(repackFolderUsingStructure(params)).rejects.toThrow("FOLDER LAYOUT");
    await expect(repackFolderUsingStructureToModFolder({ ...params, modFolderPath: output })).rejects.toThrow("FOLDER LAYOUT");
    await expect(inspectMotionFolder(sub, structurePath)).rejects.toThrow("FOLDER LAYOUT");
    await expect(listNuanmbFilesInDirectory(sub)).rejects.toThrow("FOLDER LAYOUT");
    await expect(copyMotionSourceToItem(sub + "/test.nuanmb", output + "/target.nuanmb", { overwrite: true })).rejects.toThrow("FOLDER LAYOUT");
    expect(api.readDir).not.toHaveBeenCalled();
    expect(api.invoke).not.toHaveBeenCalled();
  });
});
