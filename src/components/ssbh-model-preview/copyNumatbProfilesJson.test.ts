import { beforeEach, describe, expect, it, vi } from "vitest";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { toast } from "sonner";
import { createEmptyNumatbFile } from "./daeSsbhTypes";
import {
  buildNumatbClipboardExportPayload,
  copyNumatbProfilesJsonToClipboard,
  mergeImportedNumdlbRows,
  parseNumatbProfilesJsonText,
  siblingNumdlbPath,
} from "./copyNumatbProfilesJson";

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeText: vi.fn(),
}));

vi.mock("sonner", () => ({
  toast: {
    success: vi.fn(),
    error: vi.fn(),
  },
}));

describe("copyNumatbProfilesJson", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("buildNumatbClipboardExportPayload normalizes both profiles", () => {
    const maya = createEmptyNumatbFile();
    const nust = createEmptyNumatbFile();

    const payload = buildNumatbClipboardExportPayload({
      modelName: "Test Model",
      mayaProfile: maya,
      nustProfile: nust,
      mirrorTexturePathsAcrossProfiles: true,
    });

    expect(payload.modelName).toBe("Test Model");
    expect(payload.mayaProfile).toEqual(maya);
    expect(payload.nustProfile).toEqual(nust);
    expect(payload.mirrorTexturePathsAcrossProfiles).toBe(true);
  });

  it("copyNumatbProfilesJsonToClipboard writes formatted JSON", async () => {
    const payload = buildNumatbClipboardExportPayload({
      mayaProfile: createEmptyNumatbFile(),
      nustProfile: createEmptyNumatbFile(),
    });

    const ok = await copyNumatbProfilesJsonToClipboard(payload);

    expect(ok).toBe(true);
    expect(writeText).toHaveBeenCalledWith(JSON.stringify(payload, null, 2));
    expect(toast.success).toHaveBeenCalledWith("Copied NUMATB profiles JSON to clipboard");
  });

  it("copyNumatbProfilesJsonToClipboard reports clipboard failures", async () => {
    vi.mocked(writeText).mockRejectedValueOnce(new Error("denied"));

    const ok = await copyNumatbProfilesJsonToClipboard(
      buildNumatbClipboardExportPayload({
        mayaProfile: createEmptyNumatbFile(),
        nustProfile: createEmptyNumatbFile(),
      }),
    );

    expect(ok).toBe(false);
    expect(toast.error).toHaveBeenCalledWith("Failed to copy NUMATB profiles to clipboard");
  });

  it("parseNumatbProfilesJsonText accepts mayaProfile and nustProfile bundle JSON", () => {
    const maya = createEmptyNumatbFile();
    const nust = createEmptyNumatbFile();
    maya.entries.push({
      material_label: "export_00_hull_color",
      shader_label: "",
      textures: [{ param_id: "DiffuseMap", data: "color_palette" }],
    });
    nust.entries.push({
      material_label: "export_00_hull_color",
      shader_label: "vstgStandard_VertexColor",
      textures: [{ param_id: "BaseColorMap", data: "color_palette" }],
      booleans: [{ param_id: "UseBaseColorMap", data: true }],
    });

    const payload = parseNumatbProfilesJsonText(
      JSON.stringify({
        modelName: "N1_rocket",
        mirrorTexturePathsAcrossProfiles: true,
        mayaProfile: maya,
        nustProfile: nust,
      }),
    );

    expect(payload.modelName).toBe("N1_rocket");
    expect(payload.mayaProfile.entries[0]?.material_label).toBe("export_00_hull_color");
    expect(payload.nustProfile.entries[0]?.textures?.[0]?.data).toBe("color_palette");
    expect(payload.mirrorTexturePathsAcrossProfiles).toBe(true);
  });

  it("parseNumatbProfilesJsonText reads one numdlb document", () => {
    const payload = parseNumatbProfilesJsonText(
      JSON.stringify({
        mayaProfile: createEmptyNumatbFile(),
        nustProfile: createEmptyNumatbFile(),
        numdlb: {
          entries: [
            { mesh_object_name: "SARM_UP", mesh_object_subindex: 0, material_label: "pbr1Mtl" },
          ],
        },
      }),
    );

    expect(payload.numdlbMaterialMappings).toEqual([
      { meshObjectName: "SARM_UP", meshObjectSubindex: 0, materialLabel: "pbr1Mtl" },
    ]);
  });

  it("parseNumatbProfilesJsonText rejects two numdlb sections", () => {
    expect(() =>
      parseNumatbProfilesJsonText(
        JSON.stringify({
          mayaProfile: createEmptyNumatbFile(),
          nustProfile: createEmptyNumatbFile(),
          numdlb: { entries: [] },
          numdlbMaterialMappings: [],
        }),
      ),
    ).toThrow(/only one of numdlb or numdlbMaterialMappings/);
  });

  it("siblingNumdlbPath strips the maya and nust profile suffix", () => {
    expect(siblingNumdlbPath("D:\\model\\body__nust__.numatb")).toBe("D:\\model\\body.numdlb");
    expect(siblingNumdlbPath("D:/model/body_m001__maya__.numatb")).toBe("D:/model/body.numdlb");
  });

  it("mergeImportedNumdlbRows applies one material label onto existing meshes", () => {
    const merged = mergeImportedNumdlbRows(
      [
        { meshObjectName: "part1", meshObjectSubindex: 0, materialLabel: "old" },
        { meshObjectName: "SARM_UP", meshObjectSubindex: 0, materialLabel: "old" },
      ],
      [{ meshObjectName: "SARM_UP", meshObjectSubindex: 0, materialLabel: "pbr1Mtl" }],
    );

    expect(merged).toEqual([
      { meshObjectName: "part1", meshObjectSubindex: 0, materialLabel: "pbr1Mtl" },
      { meshObjectName: "SARM_UP", meshObjectSubindex: 0, materialLabel: "pbr1Mtl" },
    ]);
  });
});
