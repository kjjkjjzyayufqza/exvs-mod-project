import { beforeEach, describe, expect, it, vi } from "vitest";
import { EXVS2_PREVIEW_SOURCE, isDirectPreviewModelPath, listTypedPreviewModels, loadTypedPreviewBundle, scopedWorkspaceMotionPaths } from "./previewAssetSource";
import { createLocalPreviewCollection } from "./localPreviewCollection";
import type { SsbhModelPreviewBundle } from "./types";

const invoke = vi.hoisted(() => vi.fn().mockResolvedValue({}));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

function profiledBundle(): SsbhModelPreviewBundle {
  const profiles = ["maya", "nust"].map((id) => ({ id, fileName: `body__${id}__.numatb`, filePath: `E:/gvs/chara/body__${id}__.numatb`,
    matl: { entries: [] }, textureRefs: [`${id}_base`], resolvedNutexbPaths: [`E:/gvs/chara/${id}.nutexb`],
    textureResolve: [{ reference: `${id}_base`, nutexbPath: `E:/gvs/chara/${id}.nutexb` }] }));
  const selected = profiles[1]!;
  return { rootFolder: "E:/gvs/chara", modlPath: "E:/gvs/chara/body.numdlb", meshPath: "E:/gvs/chara/body.numshb", skelPath: null,
    modl: {}, mesh: {}, skel: null, matlPaths: [selected.filePath], matl: selected.matl,
    textureRefs: selected.textureRefs, resolvedNutexbPaths: selected.resolvedNutexbPaths, textureResolve: selected.textureResolve,
    matlProfileCatalog: { defaultProfileId: "nust", profiles }, warnings: [], sourceKind: "disk" };
}

describe("typed SSBH preview routing", () => {
  beforeEach(() => invoke.mockClear());
  it("defaults GVS materials and texture bindings to Maya while preserving the native snapshot and EXVS2 choice", async () => {
    const native = profiledBundle();
    const original = JSON.stringify(native);
    invoke.mockResolvedValueOnce(native).mockResolvedValueOnce(native);
    const selected = await loadTypedPreviewBundle({ type: "gvs", packageDir: "E:/gvs/chara" }, native.modlPath);
    const maya = native.matlProfileCatalog!.profiles[0]!;
    expect(selected.matlProfileCatalog?.defaultProfileId).toBe("maya");
    expect(selected.matl).toBe(maya.matl);
    expect(selected.matlPaths).toEqual([maya.filePath]);
    expect(selected.textureRefs).toEqual(maya.textureRefs);
    expect(selected.resolvedNutexbPaths).toEqual(maya.resolvedNutexbPaths);
    expect(selected.textureResolve).toEqual(maya.textureResolve);
    expect(JSON.stringify(native)).toBe(original);
    const exvs2 = await loadTypedPreviewBundle(EXVS2_PREVIEW_SOURCE, native.modlPath);
    expect(exvs2).toBe(native);
    expect(exvs2.matlProfileCatalog?.defaultProfileId).toBe("nust");
  });
  it("retains an available GVS profile when Maya or a profile catalogue is absent", async () => {
    const native = profiledBundle();
    native.matlProfileCatalog!.profiles = native.matlProfileCatalog!.profiles.filter((profile) => profile.id !== "maya");
    const legacy = { ...native, matlProfileCatalog: null };
    invoke.mockResolvedValueOnce(native).mockResolvedValueOnce(legacy);
    const source = { type: "gvs" as const, packageDir: "E:/gvs/chara" };
    expect(await loadTypedPreviewBundle(source, native.modlPath)).toBe(native);
    expect(await loadTypedPreviewBundle(source, native.modlPath)).toBe(legacy);
  });
  it("keeps the EXVS2 command and arguments unchanged", async () => {
    await loadTypedPreviewBundle(EXVS2_PREVIEW_SOURCE, "E:/ob/body.numdlb");
    await listTypedPreviewModels(EXVS2_PREVIEW_SOURCE, "E:/ob");
    expect(invoke.mock.calls).toEqual([
      ["ssbh_load_model_preview", { rootPath: "E:/ob/body.numdlb" }],
      ["ssbh_list_numdlb_under_tree", { rootPath: "E:/ob" }],
    ]);
  });
  it("routes GVS exclusively through its package-scoped commands", async () => {
    const source = { type: "gvs" as const, packageDir: "E:/gvs/chara" };
    await loadTypedPreviewBundle(source, "E:/gvs/chara/0/body.numdlb");
    await listTypedPreviewModels(source, "E:/gvs/chara/0");
    expect(invoke.mock.calls).toEqual([
      ["gvs_load_model_preview", { package: source.packageDir, path: "E:/gvs/chara/0/body.numdlb" }],
      ["gvs_list_preview_models", { package: source.packageDir, rootPath: "E:/gvs/chara/0" }],
    ]);
  });
  it("resolves a selected GVS native model member as a file rather than a folder", () => {
    const source = { type: "gvs" as const, packageDir: "E:/gvs/chara" };
    for (const extension of ["numshb", "numatb", "nusktb", "numdlb"]) {
      expect(isDirectPreviewModelPath(source, `E:/gvs/chara/0/body.${extension}`)).toBe(true);
    }
    expect(isDirectPreviewModelPath(EXVS2_PREVIEW_SOURCE, "E:/ob/body.numshb")).toBe(false);
    expect(isDirectPreviewModelPath(source, "E:/gvs/chara/0")).toBe(false);
  });
  it("keeps collection selection and visibility independent between providers", async () => {
    const first = createLocalPreviewCollection();
    const second = createLocalPreviewCollection();
    await first.replace([{ id: "body", displayLabel: "Body", modlPath: "body.numdlb" }]);
    await second.replace([{ id: "wing", displayLabel: "Wing", modlPath: "wing.numdlb" }]);
    await first.visibility("body");
    const independent = await second.query("");
    expect(independent.activeItemId).toBe("wing");
    expect(independent.hiddenItemIds).toEqual([]);
    expect(independent.totalCount).toBe(1);
    expect(invoke).not.toHaveBeenCalled();
  });
  it("registers only this GVS workspace's animation members without performing IO", () => {
    const source = { type: "gvs" as const, packageDir: "E:/gvs/chara" };
    const paths = ["E:/gvs/chara/idle.nuanmb", "E:\\gvs\\chara\\IDLE.NUANMB", "E:/other/run.nuanmb", "E:/gvs/chara/../other/run.nuanmb", "E:/gvs/chara/model.numdlb"];
    expect(scopedWorkspaceMotionPaths(source, paths)).toEqual([paths[0]]);
    expect(scopedWorkspaceMotionPaths(EXVS2_PREVIEW_SOURCE, paths)).toEqual([]);
    expect(invoke).not.toHaveBeenCalled();
  });
});
