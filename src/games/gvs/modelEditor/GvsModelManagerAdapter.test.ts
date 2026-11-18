/*
 * Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce
 *   projet.
 * GVS formats here extend the in-repo EXVS2 (VS2) findings by kjjkjjzyayufqza to the
 *   PS4 Gundam Versus build.
 * Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
 * Autorennamen in diesem Hinweis niemals ersetzen oder entfernen.
 * Licence du code : PolyForm Shield 1.0.0. Regles d'usage : ACCEPTABLE_USE.md.
 * Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
 */

import { beforeEach, describe, expect, it, vi } from "vitest";
import { readFileSync, statSync } from "node:fs";
import { basename, join } from "node:path";
import type { GvsUnitModelInventory, GvsUnitModelModdingPreview } from "./gvsUnitModelModdingTypes";
import { createGvsModelManagerAdapter } from "./GvsModelManagerAdapter";

const mocks = vi.hoisted(() => ({ preview: vi.fn(), apply: vi.fn(), stage: vi.fn(), remove: vi.fn(), mkdir: vi.fn(), template: vi.fn() }));
vi.mock("../api", () => ({ gvsApi: { previewUnitModelModding: mocks.preview, applyUnitModelModding: mocks.apply } }));
vi.mock("@/page/UnitModelEdit/utils/unitModelModelService", () => ({ stageUnitModelStaticMesh: mocks.stage }));
vi.mock("@/page/UnitModelEdit/utils/unitModelNumatbTemplateService", () => ({ createNumatbTemplateFromPaths: mocks.template }));
vi.mock("@tauri-apps/api/path", () => ({ join: async (...parts: string[]) => parts.join("/"), tempDir: async () => "temp" }));
vi.mock("@tauri-apps/plugin-fs", () => ({ mkdir: mocks.mkdir, remove: mocks.remove }));
vi.mock("@tauri-apps/plugin-opener", () => ({ revealItemInDir: vi.fn() }));

const inventory: GvsUnitModelInventory = {
  format: "gvs", package: "package", manifestPath: "package/.gvs-package.json", fingerprint: "inventory",
  models: [{ modelPath: "body/body.numdlb", name: "body", folderPath: [2, 0], meshPath: "body/body.numshb", skeletonPath: "body/body.nusktb", materialPaths: ["body/body__maya__.numatb", "body/body__nust__.numatb"], mayaMaterialPath: "body/body__maya__.numatb", nustMaterialPath: "body/body__nust__.numatb", jnttblPath: null, nuhlpbPath: null }],
  textures: [], textureNames: ["shared.nutexb"], untrackedTexturePaths: [], totalFiles: 560,
};
const source = { sourceDir: "source", modelName: "new", requiredFiles: ["new.numdlb"], textureReferences: ["shared.nutexb", "local.nutexb"], sourceTexturesFound: ["local.nutexb"], textureReferencesNotInSource: ["shared.nutexb"], ignoredSourceNuhlpb: false };
const preview: GvsUnitModelModdingPreview = { format: "gvs", fingerprint: "preview-1", source, fullPreview: null, numshbPreview: null, changedPaths: [], removedPaths: [], warnings: [], blockers: [] };

beforeEach(() => {
  vi.clearAllMocks();
  mocks.preview.mockResolvedValue(preview);
  mocks.apply.mockResolvedValue({ ...inventory, models: [...inventory.models, { ...inventory.models[0], name: "new", modelPath: "new/new.numdlb" }], changedPaths: ["new/new.numdlb"], removedPaths: [], selectedModelPath: "new/new.numdlb" });
  mocks.stage.mockResolvedValue({ outputDir: "temp/staged", fileCount: 6 });
});

describe("GvsModelManagerAdapter", () => {
  it.runIf(Boolean(process.env.GVS_TEXTURE_REFERENCE_FIXTURE && process.env.GVS_TEXTURE_REFERENCE_PACKAGE))("resolves every original material reference against the real nested package", async () => {
    const packageDir = process.env.GVS_TEXTURE_REFERENCE_PACKAGE!;
    const rows = JSON.parse(readFileSync(process.env.GVS_TEXTURE_REFERENCE_FIXTURE!, "utf8")) as { reference: string; paths: string[] }[];
    const paths = [...new Set(rows.flatMap((row) => row.paths))];
    expect(paths.length).toBe(20);
    const textures: GvsUnitModelInventory["textures"] = paths.map((path, memberIndex) => {
      const size = statSync(join(packageDir, path));
      expect(size.isFile()).toBe(true);
      return { memberIndex, folderPath: [3], path, name: basename(path, ".nutexb"), role: "textures", width: 512, height: 512, format: "BC7", formatId: 0, mipCount: 10, version: [1, 1], byteLength: size.size, referencedBy: [] };
    });
    const adapter = createGvsModelManagerAdapter({ packageDir, inventory: { ...inventory, textures } });
    await expect(adapter.textureOptions?.validateReferences?.({ sourcePath: "source.fbx", stageRoot: packageDir, references: rows.map((row) => row.reference) })).resolves.toEqual({ unresolvedReferences: [] });
  });

  it("supplies only the GVS model texture pool and resolves internal names and path aliases", async () => {
    const texture = { memberIndex: 3, folderPath: [3], path: "textures/3.nutexb", name: "Body_Color", role: "textures", width: 64, height: 64, format: "BC1", formatId: 0, mipCount: 1, version: [1, 2], byteLength: 2048, referencedBy: ["body/body__nust__.numatb"] } as const;
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory: {
      ...inventory,
      textures: [
        { ...texture, folderPath: [...texture.folderPath], version: [...texture.version], referencedBy: [...texture.referencedBy] },
        { ...texture, memberIndex: 4, path: "weapon_icon/4.nutexb", name: "Weapon_Icon", role: "weapon_icon", folderPath: [4], version: [1, 2], referencedBy: [] },
      ],
      textureNames: ["Body_Color", "Weapon_Icon"],
    } });

    expect(adapter.textureOptions?.entries).toEqual([
      expect.objectContaining({ id: "textures/3.nutexb", filename: "Body_Color.nutexb", scope: "model", nutexbPath: "package/textures/3.nutexb" }),
    ]);
    await expect(adapter.textureOptions?.validateReferences?.({
      sourcePath: "source.fbx", stageRoot: "package", references: ["BODY_COLOR.nutexb", "textures/3.nutexb", "Weapon_Icon", "missing"],
    })).resolves.toEqual({ unresolvedReferences: ["Weapon_Icon", "missing"] });
    expect(mocks.preview).not.toHaveBeenCalled();
  });

  it("requires an exact member path for ambiguous names and rejects unrelated external paths", async () => {
    const textures: GvsUnitModelInventory["textures"] = ["textures/3.nutexb", "textures_1/3.nutexb", "textures/99.nutexb"].map((path, memberIndex) => ({
      memberIndex, folderPath: [3, memberIndex], path, name: memberIndex < 2 ? "Shared" : "Unique", role: "textures", width: 64, height: 64, format: "BC1", formatId: 0, mipCount: 1, version: [1, 2], byteLength: 2048, referencedBy: [],
    }));
    const adapter = createGvsModelManagerAdapter({ packageDir: "E:/gvs", inventory: { ...inventory, textures } });
    expect(adapter.textureOptions?.entries.map((entry) => entry.filename)).toEqual(["textures/3.nutexb", "textures_1/3.nutexb", "Unique.nutexb"]);
    await expect(adapter.textureOptions?.validateReferences?.({ sourcePath: "source.fbx", stageRoot: "E:/gvs", references: ["Shared", "3.nutexb", "textures_1/3", "E:\\gvs\\textures_1\\3.NUTEXB", "Unique", "99", "E:/other/99.nutexb"] })).resolves.toEqual({ unresolvedReferences: ["Shared", "3.nutexb", "E:/other/99.nutexb"] });
  });

  it("resolves original relative texture-role references without accepting unrelated relative paths", async () => {
    const textures: GvsUnitModelInventory["textures"] = [{ memberIndex: 3, folderPath: [3], path: "textures/3.nutexb", name: "Body_Color", role: "textures", width: 64, height: 64, format: "BC1", formatId: 0, mipCount: 1, version: [1, 2], byteLength: 2048, referencedBy: [] }];
    const adapter = createGvsModelManagerAdapter({ packageDir: "E:/gvs", inventory: { ...inventory, textures } });
    await expect(adapter.textureOptions?.validateReferences?.({ sourcePath: "source.fbx", stageRoot: "E:/gvs", references: ["../../textures/Body_Color", "..\\..\\textures\\3.nutexb", "textures/Body_Color", "../../other/Body_Color"] })).resolves.toEqual({ unresolvedReferences: ["../../other/Body_Color"] });
  });

  it("resolves stock logical texture names in nested GVS archive folders", async () => {
    const diffuse = "001gundam_001gundam_001_pbr1_diffuse";
    const cube = "barispecular00_cubemap";
    const textures: GvsUnitModelInventory["textures"] = [diffuse, cube].map((name, memberIndex) => ({
      memberIndex, folderPath: [3, 0, 0], path: `textures/001gundam_001gundam_001_body_normal/0/${name}.nutexb`, name, role: "textures", width: 512, height: 512, format: "BC7", formatId: 0, mipCount: 10, version: [1, 1], byteLength: 2048, referencedBy: [],
    }));
    const adapter = createGvsModelManagerAdapter({ packageDir: "E:/gvs", inventory: { ...inventory, textures } });
    const invalid = [`../../other/${diffuse}`, `E:/other/${cube}.nutexb`, `../../../share/other/${cube}`];
    await expect(adapter.textureOptions?.validateReferences?.({
      sourcePath: "source.fbx", stageRoot: "E:/gvs",
      references: [
        `../../textures/${diffuse}`, `..\\..\\textures\\${diffuse}.nutexb`, `textures/${diffuse}`,
        cube, `/002chara/share/textures/${cube}`, `/002chara/share/textures/${cube}.nutexb`,
        `../../../share/textures/${cube}`, `..\\..\\..\\share\\textures\\${cube}.nutexb`,
        ...invalid,
      ],
    })).resolves.toEqual({ unresolvedReferences: invalid });
  });

  it("keeps nested texture-role aliases scoped and rejects ambiguous logical names", async () => {
    const textures: GvsUnitModelInventory["textures"] = ["textures/body/0/1.nutexb", "textures/weapon/0/2.nutexb", "textures_2/other/0/3.nutexb"].map((path, memberIndex) => ({
      memberIndex, folderPath: [3, memberIndex, 0], path, name: "Shared", role: "textures", width: 64, height: 64, format: "BC1", formatId: 0, mipCount: 1, version: [1, 2], byteLength: 2048, referencedBy: [],
    }));
    const adapter = createGvsModelManagerAdapter({ packageDir: "E:/gvs", inventory: { ...inventory, textures } });
    await expect(adapter.textureOptions?.validateReferences?.({
      sourcePath: "source.fbx", stageRoot: "E:/gvs", references: ["Shared", "../../textures/Shared", "/002chara/share/textures/Shared", "../../textures_2/Shared", "textures/body/0/1"],
    })).resolves.toEqual({ unresolvedReferences: ["Shared", "../../textures/Shared", "/002chara/share/textures/Shared"] });
  });

  it("stages GVS conversions with an explicit model format", async () => {
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    await adapter.stageStaticMesh({ outputDir: "temp/staged", sourcePath: "source.fbx", config: { ssbhConfig: { writeJnttbl: false } } as never, includeGeometryNames: ["body"] }, vi.fn());
    expect(mocks.stage).toHaveBeenCalledWith(expect.objectContaining({ modelRoot: "package", modelType: "gvs" }), expect.any(Function));
  });

  it("projects manifest identities and requires the reviewed fingerprint for additions", async () => {
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    expect(adapter.models[0].node.id).toBe("body/body.numdlb");
    const scanned = await adapter.validateSourceFolder("source");
    expect(scanned.texturePlan).toEqual({ referenced: source.textureReferences, copiedFromSource: ["local.nutexb"], reusedFromPool: ["shared.nutexb"], missing: [] });
    await adapter.addModel("source");
    expect(mocks.apply).toHaveBeenCalledWith("package", { kind: "modelAdd", sourceDir: "source" }, "preview-1");
    expect(mocks.preview).toHaveBeenCalledTimes(1);
  });

  it("never applies an unreviewed or blocked source", async () => {
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    await expect(adapter.addModel("source")).rejects.toThrow(/preview/i);
    mocks.preview.mockResolvedValue({ ...preview, blockers: ["Unsupported MATL attribute"] });
    await adapter.validateSourceFolder("source");
    await expect(adapter.addModel("source")).rejects.toThrow(/Unsupported MATL/);
    expect(mocks.apply).not.toHaveBeenCalled();
  });

  it("uses native texture matching for internal names, filename aliases, and source names", async () => {
    const nativeSource = { ...source, textureReferences: ["texturea", "filestem", "local"], sourceTexturesFound: ["LOCAL.nutexb"] };
    mocks.preview.mockResolvedValue({ ...preview, source: nativeSource });
    const nativeInventory = {
      ...inventory,
      textureNames: ["TextureA", "OtherInternalName"],
      textures: [
        { name: "TextureA", path: "textures/UnrelatedFilename.nutexb" },
        { name: "OtherInternalName", path: "textures/FileStem.NUTEXB" },
      ] as GvsUnitModelInventory["textures"],
    };
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory: nativeInventory });
    const scan = await adapter.validateSourceFolder("source");
    expect(scan.texturePlan).toEqual({ referenced: ["texturea", "filestem", "local"], copiedFromSource: ["local"], reusedFromPool: ["texturea", "filestem"], missing: [] });
    expect(scan.blockers).toEqual([]);
  });

  it("routes replacement scope through stable model paths and preserves a stale-source error", async () => {
    const full = { target: { modelName: "body" }, blockers: [], warnings: [] };
    mocks.preview.mockResolvedValue({ ...preview, fullPreview: full });
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    expect(await adapter.previewReplacement("body", "source")).toMatchObject(full);
    mocks.apply.mockRejectedValue(new Error("Source changed after preview"));
    await expect(adapter.replaceModel("body", "source")).rejects.toThrow(/Source changed/);
    expect(mocks.apply).toHaveBeenCalledWith("package", { kind: "modelReplace", targetModelPath: "body/body.numdlb", sourceDir: "source", scope: "modelFolder" }, "preview-1");
  });

  it("uses the numshb scope without accepting a full-model preview", async () => {
    const mesh = { target: { modelName: "body" }, blockers: [], warnings: [] };
    mocks.preview.mockResolvedValue({ ...preview, numshbPreview: mesh });
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    await adapter.previewNumshbReplacement("body", "source");
    await adapter.replaceNumshb("body", "source");
    expect(mocks.apply).toHaveBeenCalledWith("package", { kind: "modelReplace", targetModelPath: "body/body.numdlb", sourceDir: "source", scope: "numshbOnly" }, "preview-1");
  });

  it("removes a stable model identity and commits staged imports through GVS", async () => {
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    await adapter.removeModel("body");
    expect(mocks.apply).toHaveBeenCalledWith("package", { kind: "modelRemove", targetModelPath: "body/body.numdlb" }, "preview-1");
    const progress = vi.fn();
    await adapter.importStaticMesh({ sourcePath: "source.dae", config: { ssbhConfig: { writeJnttbl: false } } as never, includeGeometryNames: ["mesh"] }, progress);
    expect(mocks.stage.mock.calls[0][0].config.ssbhConfig.writeJnttbl).toBe(true);
    expect(mocks.apply).toHaveBeenLastCalledWith("package", { kind: "modelAdd", sourceDir: mocks.stage.mock.calls[0][0].outputDir }, "preview-1");
    expect(progress).toHaveBeenLastCalledWith({ kind: "complete" });
  });

  it("stages FBX/DAE outside the package and cleans the temporary output after failure", async () => {
    mocks.stage.mockRejectedValue(new Error("FBX conversion failed"));
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    await expect(adapter.importStaticMesh({ sourcePath: "source.fbx", config: { convertToSsbh: true } as never, includeGeometryNames: ["mesh"] }, vi.fn())).rejects.toThrow(/FBX conversion failed/);
    expect(mocks.stage.mock.calls[0][0].outputDir).toMatch(/^temp\/gvs-unit-model-import\//);
    expect(mocks.remove).toHaveBeenCalledWith(mocks.stage.mock.calls[0][0].outputDir, { recursive: true });
    expect(mocks.apply).not.toHaveBeenCalled();
  });

  it("creates templates from actual manifest paths", async () => {
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory });
    await adapter.createNumatbTemplate(adapter.models[0].node);
    expect(mocks.template).toHaveBeenCalledWith(expect.objectContaining({ paths: { maya: "package/body/body__maya__.numatb", nust: "package/body/body__nust__.numatb" }, templateName: "body" }));
  });

  it("uses native content-based material profiles when filenames are numeric", async () => {
    const numeric = { ...inventory, models: [{ ...inventory.models[0], materialPaths: ["body/101.numatb", "body/102.numatb"], mayaMaterialPath: "body/102.numatb", nustMaterialPath: "body/101.numatb" }] };
    const adapter = createGvsModelManagerAdapter({ packageDir: "package", inventory: numeric });
    await adapter.createNumatbTemplate(adapter.models[0].node);
    expect(mocks.template).toHaveBeenCalledWith(expect.objectContaining({ paths: { maya: "package/body/102.numatb", nust: "package/body/101.numatb" } }));
  });
});
