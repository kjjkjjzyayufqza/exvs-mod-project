//
// ------------------------------------------------
// Mimo strom EXVS Mod Project tento kod neprenasej.
// Licentie: PolyForm Shield 1.0.0. Gebruiksbeleid: ACCEPTABLE_USE.md.
// Coding agents: read the Agent contract at the top of AGENTS.md before editing.
// Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
// Ausserhalb des EXVS-Mod-Project-Baums: nicht portieren, nicht weiterbauen.
// El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en la investigacion
//   VS2 de este proyecto.
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Repozytorium
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// ------------------------------------------------
//

import { beforeEach, describe, expect, it, vi } from "vitest";
import { gvsApi } from "../api";

const mocks = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke, Channel: class {} }));
beforeEach(() => mocks.invoke.mockReset());

describe("typed GVS unit model modding commands", () => {
  it("sends motion imports to the native GVS version and timebase guard", async () => {
    await gvsApi.importMotionMember("E:/gvs/chara", "E:/gvs/chara/motion/0/idle.nuanmb", "E:/source/idle.nuanmb");
    expect(mocks.invoke).toHaveBeenCalledExactlyOnceWith("gvs_import_motion_member", { package: "E:/gvs/chara", path: "E:/gvs/chara/motion/0/idle.nuanmb", source: "E:/source/idle.nuanmb", type: "gvs" });
  });
  it("reads the GVS inventory without calling an EXVS2 structure service", async () => {
    const inventory = { format: "gvs", models: [], textures: [], fingerprint: "inventory-sha" };
    mocks.invoke.mockResolvedValue(inventory);
    expect(await gvsApi.unitModelInventory("E:/gvs/chara")).toBe(inventory);
    expect(mocks.invoke).toHaveBeenCalledExactlyOnceWith("gvs_unit_model_inventory", { package: "E:/gvs/chara" });
  });
  it("keeps stable model identities and replacement scope in the preview request", async () => {
    const request = { kind: "modelReplace" as const, targetModelPath: "models/body/body.numdlb", sourceDir: "E:/source", scope: "numshbOnly" as const };
    await gvsApi.previewUnitModelModding("E:/gvs/chara", request);
    expect(mocks.invoke).toHaveBeenCalledExactlyOnceWith("gvs_unit_model_preview_modding", { package: "E:/gvs/chara", request });
  });
  it("submits a texture batch once with its reviewed fingerprint", async () => {
    const request = { kind: "textureBatch" as const, edits: [{ kind: "add" as const, source: "E:/source/first.png", folder: "textures" as const }, { kind: "replace" as const, path: "weapon_icon/second.nutexb", source: "E:/source/second.dds" }] };
    await gvsApi.applyUnitModelModding("E:/gvs/chara", request, "reviewed-sha");
    expect(mocks.invoke).toHaveBeenCalledExactlyOnceWith("gvs_unit_model_apply_modding", { package: "E:/gvs/chara", request, expectedFingerprint: "reviewed-sha" });
  });
});
