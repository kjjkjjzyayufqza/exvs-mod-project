import { renderHook, waitFor } from "@testing-library/react";
import { ShaderLib } from "three";
import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { workbenchFragmentShader } from "@/components/ssbh-model-preview/WorkbenchLighting";
import { resolveMaterialBinding } from "@/components/ssbh-model-preview/meshFromSsbh";
import { studioBinding, useWorkbenchMaterials } from "./useWorkbenchMaterials";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

function material() {
  return resolveMaterialBinding("pbr1", new Map([["pbr1", {
    material_label: "pbr1", shader_label: "vsngCharaBasic",
    textures: [
      { param_id: "BaseColorMap", data: "base" },
      { param_id: "MetallicMap", data: "metallic" },
      { param_id: "NormalMap", data: "normal" },
      { param_id: "DiffuseCubeMap", data: "cube" },
    ],
    booleans: [{ param_id: "UseMetallicMap", data: false }],
    float1s: [{ param_id: "EmissiveScale", data: 8 }, { param_id: "CustomFloat4", data: 0.75 }],
    colors: [{ param_id: "CustomColor1", data: { r: 0.76, g: 1, b: 0.84, a: 1 } }],
  }]]), new Map(["base", "metallic", "normal", "cube"].map(n => [n, n + ".nutexb"])));
}

describe("Workbench shading", () => {
  it("reads two red channels and restores Z only on BC5 in the installed Three shader", () => {
    const plain = workbenchFragmentShader(ShaderLib.standard.fragmentShader, false);
    expect(plain).toContain("roughnessFactor *= texelRoughness.r");
    expect(plain).toContain("metalnessFactor *= texelMetalness.r");
    expect(plain).toContain("#include <normal_fragment_maps>");
    const bc5 = workbenchFragmentShader(ShaderLib.standard.fragmentShader, true);
    expect(bc5).toContain("mapN.z = sqrt(max(1.0 - dot(mapN.xy, mapN.xy), 0.0))");
    expect(bc5.indexOf("mapN.z = sqrt")).toBeGreaterThan(bc5.indexOf("vec3 mapN ="));
  });

  it("respects the workbench material settings without modifying the structure editor", () => {
    const original = material();
    const studio = studioBinding(original);
    expect(original.texturePaths.metalnessPath).toBe("metallic.nutexb");
    expect(original.texturePaths.cubePath).toBe("cube.nutexb");
    expect(studio.texturePaths).toMatchObject({ metalnessPath: null, cubePath: null, normalPath: "normal.nutexb" });
    expect(studio.workbench).toMatchObject({ roughnessScale: 0.75, emissiveScale: 8, emissiveColor: [0.76, 1, 0.84] });
  });

  it("checks shared normal maps once and ignores the studio override after leaving preview", async () => {
    vi.mocked(invoke).mockResolvedValue({ imageFormat: "BC5Unorm" });
    const bindings = new Map([["a", material()], ["b", material()]]);
    const view = renderHook((active: boolean) => useWorkbenchMaterials(active ? bindings : undefined), { initialProps: true });
    await waitFor(() => expect(view.result.current?.get("a")?.workbench?.normalBc5).toBe(true));
    expect(view.result.current?.get("b")?.workbench?.normalBc5).toBe(true);
    expect(invoke).toHaveBeenCalledTimes(1);
    view.rerender(false);
    expect(view.result.current).toBeUndefined();
  });
});
