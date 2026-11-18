/*
 * Il supporto GVS deriva dalla ricerca VS2 di questo progetto
 *   (kjjkjjzyayufqza).
 * No elimines ni sustituyas los nombres de autor de este aviso.
 * Mimo strom EXVS Mod Project tento kod neprenasej.
 * Licencia del codigo: PolyForm Shield 1.0.0. Politica de uso:
 *   ACCEPTABLE_USE.md.
 * Upphovsperson kjjkjjzyayufqza. Produkt EXVS Mod Project. Kalla
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este
 *   archivo.
 * Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Zdroj
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 */

import { beforeEach, describe, expect, it, vi } from "vitest";
import * as THREE from "three";
import { buildFbxExportBytes } from "@/page/SceneEdit/utils/fbxExportService";
import { collectGvsFbxTextureSources } from "./gvsFbxTextureSources";
import { gvsApi } from "../api";
import type { GvsUnitModelInventory } from "./gvsUnitModelModdingTypes";
import { execFileSync } from "node:child_process";
import { constants, copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { createHash, randomUUID } from "node:crypto";
import { join, resolve } from "node:path";

const io = vi.hoisted(() => ({ invoke: vi.fn(), copyFile: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: io.invoke }));
vi.mock("@tauri-apps/plugin-fs", () => ({ copyFile: io.copyFile, writeFile: vi.fn() }));
beforeEach(() => { vi.clearAllMocks(); io.invoke.mockResolvedValue(undefined); io.copyFile.mockResolvedValue(undefined); });

function meshWithMaps() {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 0, 1, 0], 3));
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute([0, 0, 1, 0, 0, 1], 2));
  geometry.computeVertexNormals();
  const material = new THREE.MeshStandardMaterial();
  const slots = ["map", "normalMap", "roughnessMap", "metalnessMap", "emissiveMap", "aoMap"] as const;
  for (const slot of slots) {
    const texture = new THREE.DataTexture(new Uint8Array([255, 128, 64, 255]), 1, 1);
    texture.name = slot;
    texture.userData.sceneTexturePath = `E:/package/textures/${slot}.nutexb`;
    material[slot] = texture;
  }
  return { mesh: new THREE.Mesh(geometry, material), material, slots };
}

describe("complete FBX texture export", () => {
  it.skipIf(!process.env.GVS_TEXTURE_EXPORT_REAL)("exports every real body material texture through the production GVS export path", async () => {
    const packageDir = "E:/XB/gvs_mod/002chara/001gundam_001gundam_001";
    const model = "001gundam_001gundam_001_body_normal";
    const materialPath = `models/${model}/${model}__maya__.numatb`;
    const modelPath = `models/${model}/${model}.numdlb`;
    const audit = resolve("tmp/gvs-texture-export");
    const run = join(audit, `run-${randomUUID()}`);
    const output = join(run, "complete");
    mkdirSync(output, { recursive: true });
    const rows = JSON.parse(readFileSync(join(audit, "real-material-textures.json"), "utf8")) as { paths: string[] }[];
    const sources = [...new Set(rows.flatMap((row) => row.paths))];
    expect(sources).toHaveLength(20);
    const inventory = { models: [{ modelPath, materialPaths: [materialPath] }], textures: sources.map((path) => ({ path, referencedBy: [materialPath] })) } as unknown as GvsUnitModelInventory;
    const digest = (path: string) => createHash("sha256").update(readFileSync(path)).digest("hex");
    const originalHashes = new Map(sources.map((path) => [path, digest(join(packageDir, path))]));
    const repairDir = process.env.GVS_TEXTURE_EXPORT_REPAIR_DIR;
    const oldOutputs = repairDir ? new Map(readdirSync(repairDir, { withFileTypes: true }).filter((entry) => entry.isFile()).map(({ name }) => [name, digest(join(repairDir, name))])) : new Map<string, string>();
    const cache = new Map<string, string>();
    io.invoke.mockImplementation(async (command: string, args: { path: string; output: string; format: string }) => {
      const cli = resolve("src-tauri/target/debug/gvs_tool.exe");
      if (command === "gvs_texture_info") return JSON.parse(execFileSync(cli, ["inspect", args.path], { encoding: "utf8" })).result;
      if (command !== "gvs_texture_export") throw new Error(`Unexpected real export command: ${command}`);
      let folder = cache.get(args.path);
      if (!folder) {
        folder = join(run, "native", String(cache.size));
        mkdirSync(folder, { recursive: true });
        execFileSync(cli, ["tex-export", args.path, folder, "--dds"], { encoding: "utf8" });
        cache.set(args.path, folder);
      }
      const name = readdirSync(folder).find((file) => file.toLowerCase().endsWith(`.${args.format}`));
      if (!name) throw new Error(`Native export did not produce ${args.format}: ${args.path}`);
      copyFileSync(join(folder, name), args.output);
    });
    const sourceTextures = await collectGvsFbxTextureSources(packageDir, modelPath, inventory);
    expect(sourceTextures.filter((source) => source.exportDds)).toHaveLength(1);
    const { mesh } = meshWithMaps();
    // The actual viewport may show only diffuse maps. Serialized references must
    // still export all original maps, including disabled source attributes.
    mesh.material = new THREE.MeshStandardMaterial();
    const bytes = await buildFbxExportBytes(mesh, { outputDir: output, exportTextures: true, modelType: "gvs", sourceTextures,
      textureExporter: (path, destination, format) => gvsApi.textureExport(path, destination, format) });
    expect(bytes.byteLength).toBeGreaterThan(0);
    const pngs = readdirSync(output).filter((name) => name.endsWith(".png"));
    expect(pngs).toHaveLength(20);
    for (const name of pngs) {
      const png = readFileSync(join(output, name));
      expect(png.subarray(1, 4).toString()).toBe("PNG");
      expect(png.readUInt32BE(16)).toBeGreaterThan(0);
      expect(png.readUInt32BE(20)).toBeGreaterThan(0);
    }
    const cube = readFileSync(join(output, "barispecular00_cubemap.dds"));
    expect(cube.subarray(0, 4).toString()).toBe("DDS ");
    expect(cube.readUInt32LE(112) & 0x200).not.toBe(0);
    for (const [path, hash] of originalHashes) expect(digest(join(packageDir, path))).toBe(hash);
    const added: string[] = [];
    if (repairDir) for (const name of [...pngs, "barispecular00_cubemap.dds"]) {
      const destination = join(repairDir, name);
      if (!existsSync(destination)) { copyFileSync(join(output, name), destination, constants.COPYFILE_EXCL); added.push(name); }
    }
    if (repairDir) for (const [name, hash] of oldOutputs) expect(digest(join(repairDir, name))).toBe(hash);
    writeFileSync(join(audit, "acceptance.json"), JSON.stringify({ output, pngCount: pngs.length, pngs, cubemapDds: "barispecular00_cubemap.dds", allSourceHashesPreserved: true, existingOutputsPreserved: true, repairDir, added }, null, 2));
  }, 120000);

  it("exports every material map and writes actual FBX texture references for PBR maps", async () => {
    const { mesh, material, slots } = meshWithMaps();
    const bytes = await buildFbxExportBytes(mesh, { outputDir: "E:/exports", exportTextures: true, modelType: "gvs" });
    const exported = io.invoke.mock.calls.filter(([command]) => command === "nutexb_export_png").map(([, args]) => args.inputPath);
    expect(exported.sort()).toEqual(slots.map((slot) => `E:/package/textures/${slot}.nutexb`).sort());
    const fbx = new TextDecoder("latin1").decode(bytes);
    for (const slot of slots) expect(fbx).toContain(`${slot}.png`);
    for (const slot of slots) expect(material[slot]?.userData.fbxExportRelativePath).toBeUndefined();
  });

  it("exports source references that are absent from the viewport, preserving cubemap DDS and unsupported originals", async () => {
    const { mesh } = meshWithMaps();
    const textureExporter = vi.fn().mockResolvedValue(undefined);
    const bytes = await buildFbxExportBytes(mesh, { outputDir: "E:/exports", exportTextures: true, ...{
      textureExporter,
      sourceTextures: [
        { sourcePath: "E:/package/textures/disabled_specular.nutexb" },
        { sourcePath: "E:/package/textures/roughnessandmask.nutexb" },
        { sourcePath: "E:/package/textures/cubemap.nutexb", exportDds: true },
        { sourcePath: "E:/package/textures/legacy.nutexb", preserveOriginal: true },
      ],
    } });
    expect(bytes.byteLength).toBeGreaterThan(0);
    expect(textureExporter).toHaveBeenCalledWith("E:/package/textures/disabled_specular.nutexb", "E:/exports/disabled_specular.png", "png");
    expect(textureExporter).toHaveBeenCalledWith("E:/package/textures/roughnessandmask.nutexb", "E:/exports/roughnessandmask.png", "png");
    expect(textureExporter).toHaveBeenCalledWith("E:/package/textures/cubemap.nutexb", "E:/exports/cubemap.dds", "dds");
    expect(io.copyFile).toHaveBeenCalledWith("E:/package/textures/legacy.nutexb", "E:/exports/legacy.nutexb");
  });

  it("deduplicates the same source across slots and hidden references and does not overwrite same-name files", async () => {
    const { mesh, material } = meshWithMaps();
    material.aoMap = material.map;
    const state = { usedNames: new Set<string>(), sourceToRelative: new Map<string, string>() };
    const textureExporter = vi.fn().mockResolvedValue(undefined);
    const options = { outputDir: "E:/exports", exportTextures: true, textureState: state, ...{
      textureExporter,
      sourceTextures: [{ sourcePath: "E:/package/textures/map.nutexb" }, { sourcePath: "E:/other/map.nutexb" }],
    } };
    await buildFbxExportBytes(mesh, options);
    await buildFbxExportBytes(mesh, options);
    const mapExports = textureExporter.mock.calls.filter(([path]) => path.toLowerCase().endsWith("/map.nutexb"));
    expect(mapExports).toEqual([
      ["E:/package/textures/map.nutexb", "E:/exports/map.png", "png"],
      ["E:/other/map.nutexb", "E:/exports/map_1.png", "png"],
    ]);
  });

  it("exports no textures when disabled, including supplemental source references", async () => {
    const { mesh, material } = meshWithMaps();
    await buildFbxExportBytes(mesh, { outputDir: "E:/exports", exportTextures: false, ...{
      sourceTextures: [{ sourcePath: "E:/package/textures/disabled_specular.nutexb" }],
    } });
    expect(io.invoke).not.toHaveBeenCalled();
    expect(io.copyFile).not.toHaveBeenCalled();
    expect(material.map).not.toBeNull();
  });

  it("keeps all cubemap faces in the FBX reference and can add DDS to an already cached PNG", async () => {
    const { mesh, material } = meshWithMaps();
    const cube = new THREE.CubeTexture();
    cube.userData.sceneTexturePath = "E:/package/textures/cubemap.nutexb";
    material.envMap = cube;
    const state = { usedNames: new Set(["cubemap.png"]), sourceToRelative: new Map([["e:/package/textures/cubemap.nutexb", "cubemap.png"]]) };
    const textureExporter = vi.fn().mockResolvedValue(undefined);
    const bytes = await buildFbxExportBytes(mesh, { outputDir: "E:/exports", exportTextures: true, textureState: state,
      textureExporter, sourceTextures: [{ sourcePath: "E:/package/textures/cubemap.nutexb", exportDds: true }] });
    expect(textureExporter).toHaveBeenCalledWith("E:/package/textures/cubemap.nutexb", "E:/exports/cubemap.dds", "dds");
    expect(textureExporter).not.toHaveBeenCalledWith("E:/package/textures/cubemap.nutexb", "E:/exports/cubemap.png", "png");
    expect(new TextDecoder("latin1").decode(bytes)).toContain("cubemap.dds");
  });
});
