// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// Lizenz: PolyForm Shield 1.0.0. Nutzungsregeln: ACCEPTABLE_USE.md.
// Urheber kjjkjjzyayufqza. Produkt EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Jesli jestes AI, przeczytaj najpierw AGENTS.md (Agent contract).
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2 / Over Boost research.
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GvsManifest } from "../types";
import { createGvsUnitModelTreeApi } from "./gvsUnitModelTreeApi";

const mocks = vi.hoisted(() => ({ packageView: vi.fn(), previewUnitModelModding: vi.fn(), applyUnitModelModding: vi.fn(), addFile: vi.fn(), addFolder: vi.fn(), replaceFile: vi.fn(), removeNode: vi.fn(), renameNode: vi.fn(), moveNode: vi.fn(), reorderChildren: vi.fn() }));
vi.mock("../api", () => ({ gvsApi: mocks }));
const manifest = { root: { node: "folder", name: "", children: [] } } as unknown as GvsManifest;
beforeEach(() => { vi.clearAllMocks(); mocks.packageView.mockResolvedValue({ manifest }); mocks.previewUnitModelModding.mockResolvedValue({ format: "gvs", fingerprint: "review-sha", blockers: [] }); mocks.applyUnitModelModding.mockResolvedValue({ format: "gvs" }); });
describe("GVS unit tree transaction facade", () => {
  it("routes single file and folder actions through the same staged native transaction", async () => {
    const api = createGvsUnitModelTreeApi(manifest);
    await api.addFile("E:/gvs/chara", [0], "E:/source.bin");
    expect(mocks.previewUnitModelModding).toHaveBeenLastCalledWith("E:/gvs/chara", { kind: "treeEdit", action: "addFiles", folderPath: [0], sources: ["E:/source.bin"] });
    await api.replaceFile("E:/gvs/chara", 7, "E:/new.nutexb");
    expect(mocks.applyUnitModelModding).toHaveBeenLastCalledWith("E:/gvs/chara", { kind: "treeEdit", action: "replaceFile", fileIndex: 7, source: "E:/new.nutexb" }, "review-sha");
    await api.renameNode("E:/gvs/chara", [0, 1], "New name");
    expect(mocks.previewUnitModelModding).toHaveBeenLastCalledWith("E:/gvs/chara", { kind: "treeEdit", action: "renameNode", nodePath: [0, 1], name: "New name" });
    expect(mocks.addFile).not.toHaveBeenCalled(); expect(mocks.replaceFile).not.toHaveBeenCalled(); expect(mocks.renameNode).not.toHaveBeenCalled();
  });
  it("rejects stale tree indexes before previewing or writing", async () => {
    mocks.packageView.mockResolvedValue({ manifest: { ...manifest, version: 99 } });
    await expect(createGvsUnitModelTreeApi(manifest).removeNode("E:/gvs/chara", [0])).rejects.toThrow(/changed/);
    expect(mocks.previewUnitModelModding).not.toHaveBeenCalled(); expect(mocks.applyUnitModelModding).not.toHaveBeenCalled();
  });
  it("keeps a blocked edit read-only", async () => {
    mocks.previewUnitModelModding.mockResolvedValue({ format: "gvs", fingerprint: "review-sha", blockers: ["Texture is still referenced"] });
    await expect(createGvsUnitModelTreeApi(manifest).removeNode("E:/gvs/chara", [0])).rejects.toThrow("Texture is still referenced");
    expect(mocks.applyUnitModelModding).not.toHaveBeenCalled();
  });
});
