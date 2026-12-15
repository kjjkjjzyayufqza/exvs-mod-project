// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as fs from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { convert, scan } from "./convert";
import { planConversion, readManifest } from "./plan";

vi.mock("@tauri-apps/plugin-fs", async () => {
  const io = await import("node:fs/promises");
  return {
    exists: (path: string) => io.access(path).then(() => true, () => false),
    mkdir: io.mkdir, rename: io.rename, stat: io.stat, remove: io.rm,
    readTextFile: (path: string) => io.readFile(path, "utf8"),
    writeTextFile: (path: string, text: string) => io.writeFile(path, text, { flag: "wx" }),
    readDir: async (path: string) => (await io.readdir(path, { withFileTypes: true })).map(e => ({
      name: e.name, isFile: e.isFile(), isSymlink: e.isSymbolicLink(), isDirectory: e.isDirectory(),
    })),
  };
});
vi.mock("@tauri-apps/api/core", async () => {
  const io = await import("node:fs/promises");
  const path = await import("node:path");
  return { invoke: async (command: string, args: Record<string, string>) => {
    if (command === "read_file") return new Uint8Array(await io.readFile(args.path)).buffer;
    if (command !== "copy_file_to_path" || args.overwrite) throw new Error("Unexpected write");
    await io.mkdir(path.dirname(args.targetPath), { recursive: true });
    await io.copyFile(args.sourcePath, args.targetPath, io.constants.COPYFILE_EXCL);
  }};
});

const clip = "001hito_000demo_001unit_001_jumpbgn_abg_gnd_fr";
const source = {
  Magic: 14, UnkCount: 0, HashName: "0x12345678", Fhm2dTotalCount: 1,
  SubFileData: [{ index: 0, fileIndex: 7, fileType: ".bin", fileUrl: ".\\motion\\0\\" + clip + ".nuanmb" }],
  SubFileStructure: [{ type: "Item", fileIndex: 7 }, { type: "Item", fileIndex: 7 }],
};
const manifest = { schema: "exvs-mod-project-asset-export-v3", sourceRoot: "Z:/untrusted",
  entries: [{ kind: "fbx", status: "exported", action: clip, part: "Body", path: "Body\\edited.fbx" }] };

let temp: string;
beforeEach(async () => { temp = await fs.mkdtemp(join(tmpdir(), "ob-workspace-")); });
afterEach(async () => { await fs.rm(temp, { recursive: true, force: true }); });
const inputs = { pack: "", folder: "", manifest: "" };
const noop = () => {};

describe("OB motion workspace", () => {
  it("changes only payload paths and keeps multiple references to one physical clip", () => {
    const plan = planConversion(source, readManifest(manifest));
    expect(plan.structure?.SubFileStructure).toEqual(source.SubFileStructure);
    expect(plan.rows[0]).toMatchObject({ references: [0, 1], to: "motion/Animations/Movement/Jump/" + clip + ".nuanmb" });
    expect(plan.rows[1]).toMatchObject({ candidateIndex: 7, to: "FBX/Body/Animations/Movement/Jump/edited.fbx" });
    expect(source.SubFileData[0].fileUrl).toMatch(/^\.\\motion\\0/);
    const actions = ["guardbgn_stk_air_fr", "knockhit_weak_air_lw", "unknown", "kakuy11a_stk_air_fr"];
    const { rows } = planConversion(undefined, actions.map(action => ({ action, path: action + ".fbx" })));
    expect(rows.map(row => [row.category, row.fallback])).toEqual([
      ["Skill/Guard", false], ["Hit/Knockback", false], ["Unclassified", true], ["Skill/FullBody", true],
    ]);
  });

  it("never resolves an ambiguous basename or a short alias to an OB slot", () => {
    const plan = planConversion({ ...source, Fhm2dTotalCount: 2,
      SubFileData: [...source.SubFileData, { ...source.SubFileData[0], fileIndex: 8, index: 1, fileUrl: "other/" + clip + ".nuanmb" }],
      SubFileStructure: [...source.SubFileStructure, { type: "Item", fileIndex: 8 }],
    }, [...readManifest(manifest), { path: "short.fbx", action: "jumpbgn_abg_gnd_fr" }]);
    expect(plan.rows[0].to).not.toEqual(plan.rows[1].to);
    expect(plan.rows.slice(2).every(row => row.candidateIndex === undefined)).toBe(true);
  });

  it("rejects traversal, duplicate output paths and dangling references before writing", () => {
    for (const path of ["../x.fbx", "C:\\x.fbx", "/root.fbx", ".\\..\\x.fbx", "CON.fbx", "a:b.fbx"]) {
      expect(() => planConversion(undefined, [{ path, action: null }])).toThrow("unsafe");
    }
    expect(() => planConversion(undefined, [{ path: "a/x.fbx", action: null }, { path: "b/X.fbx", action: null }])).toThrow("duplicate");
    expect(() => planConversion({ ...source, SubFileStructure: [{ type: "Item", fileIndex: 77 }] })).toThrow("invalidPack");
  });

  it("copies edited FBX from either legacy source without ever converting it into native data", async () => {
    const root = join(temp, "legacy");
    const file = join(root, "Body", "edited.fbx");
    const batch = join(root, "_Reports", "1", "ImportManifest.json");
    await fs.mkdir(dirname(file), { recursive: true });
    await fs.mkdir(dirname(batch), { recursive: true });
    await fs.writeFile(file, "edited");
    await fs.writeFile(batch, JSON.stringify(manifest));
    for (const [name, option] of [["folder", { folder: root }], ["batch", { manifest: batch }]] as const) {
      const plan = await scan({ ...inputs, ...option });
      expect(plan.structure).toBeUndefined();
      const out = await convert(plan, temp, name, noop);
      expect(await fs.readFile(join(out, plan.rows[0].to), "utf8")).toBe("edited");
      await expect(convert(plan, temp, name, noop)).rejects.toThrow("exists");
    }
    const plan = await scan({ ...inputs, folder: root });
    await fs.writeFile(file, "new edits");
    await expect(convert(plan, temp, "changed", noop)).rejects.toThrow("changed");
    expect(await fs.readFile(file, "utf8")).toBe("new edits");
  });

  it("discards a partially copied batch without modifying its source or unrelated files", async () => {
    const folder = join(temp, "original");
    await fs.mkdir(folder);
    await fs.writeFile(join(folder, "a.fbx"), "first");
    await fs.writeFile(join(folder, "b.fbx"), "second");
    const plan = await scan({ ...inputs, folder });
    await expect(convert(plan, temp, "converted", () => { throw new Error("interrupted"); }))
      .rejects.toThrow("interrupted");
    expect(await fs.readdir(temp)).toEqual(["original"]);
    expect(await fs.readFile(join(folder, "a.fbx"), "utf8")).toBe("first");
    expect(await fs.readFile(join(folder, "b.fbx"), "utf8")).toBe("second");
  });
});

// Opt-in local round trip. No game files or machine paths are committed.
const tool = process.env.OB_FHM2D_TOOL;
const packs: string[] = JSON.parse(process.env.OB_MOTION_FIXTURES || "[]");
for (const [i, pack] of packs.entries()) {
  it.skipIf(!tool)("rebuilds and re-extracts local pack " + (i + 1), async () => {
    const plan = await scan({ ...inputs, pack });
    const root = await convert(plan, temp, "classified", noop);
    const structure = join(root, "motion_structure.json");
    const original = JSON.parse(await fs.readFile(pack, "utf8"));
    // Compare against a native extraction of the original data. The workspace
    // name and its on-disk classification are not part of the OB directory tree.
    const baseline = join(temp, "baseline");
    await fs.mkdir(baseline);
    for (const row of plan.rows) {
      const copy = join(baseline, row.from);
      await fs.mkdir(dirname(copy), { recursive: true });
      await fs.copyFile(join(dirname(pack), row.from), copy);
    }
    const baselineStructure = join(baseline, basename(pack));
    await fs.copyFile(pack, baselineStructure);
    async function rebuild(input: string, name: string) {
      const dst = join(temp, name);
      await fs.mkdir(dst);
      execFileSync(tool!, ["pack", input, "--output", join(dst, "pack.fhm2d")]);
      const packed = (await fs.readdir(dst)).find(file => file.endsWith(".fhm2d"))!;
      execFileSync(tool!, ["extract", join(dst, packed), "--output", join(dst, "motion"), "--type", "motion", "--layout", "folder"]);
      const result = JSON.parse(await fs.readFile(join(dst, "motion_structure.json"), "utf8"));
      expect(result.SubFileStructure).toEqual(original.SubFileStructure);
      expect(result.SubFileData).toHaveLength(plan.rows.length);
      return { dst, result, packed: await fs.readFile(join(dst, packed)) };
    }
    const reference = await rebuild(baselineStructure, "reference");
    const byIndex = new Map(plan.rows.map(row => [row.fileIndex, row]));
    const replacement = process.env.OB_MOTION_EDITED_NUANMB;
    const target = plan.rows.find(row => replacement
      ? row.fileIndex === Number(process.env.OB_MOTION_EDITED_INDEX) : row.references?.length === 1);
    if (!target) throw new Error("No matching target slot for this pack");
    for (const run of ["unchanged", "one-change"]) {
      if (run === "one-change") {
        // Use a real edited clip when supplied. Otherwise exercise payload routing only.
        if (replacement) await fs.copyFile(replacement, join(root, target.to));
        else await fs.appendFile(join(root, target.to), Buffer.from("roundtrip-probe"));
      }
      const { dst, result, packed } = await rebuild(structure, run);
      if (run === "unchanged") expect(packed.equals(reference.packed)).toBe(true);
      let changes = 0;
      for (const file of result.SubFileData) {
        const row = byIndex.get(file.fileIndex)!;
        const relative = file.fileUrl.replaceAll("\\", "/").replace(/^\.\//, "");
        expect(file.fileUrl).toBe(reference.result.SubFileData.find(
          (entry: { fileIndex: number }) => entry.fileIndex === file.fileIndex,
        )?.fileUrl);
        const actual = await fs.readFile(join(dst, relative));
        const expected = await fs.readFile(join(root, row.to));
        const hash = (b: Buffer) => createHash("sha256").update(b).digest("hex");
        expect(hash(actual)).toBe(hash(expected));
        if (hash(actual) !== hash(await fs.readFile(join(dirname(pack), row.from)))) {
          expect(file.fileIndex).toBe(target.fileIndex);
          changes++;
        }
      }
      expect(changes).toBe(run === "unchanged" ? 0 : 1);
      console.log(basename(pack), run, plan.rows.length, "files,", changes, "changed,",
        plan.rows.filter(row => row.references!.length > 1).length, "shared");
    }
  }, 120000);
}
