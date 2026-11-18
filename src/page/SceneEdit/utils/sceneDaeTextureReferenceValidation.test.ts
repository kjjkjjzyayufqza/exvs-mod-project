import { describe, expect, it, vi } from "vitest";
import { createEmptyNumatbFile } from "@/components/ssbh-model-preview/daeSsbhTypes";

const { sceneValidateImportTextureRefs } = vi.hoisted(() => ({
  sceneValidateImportTextureRefs: vi.fn(),
}));

vi.mock("./sceneSessionService", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./sceneSessionService")>();
  return {
    ...actual,
    sceneValidateImportTextureRefs,
  };
});

import { assertSsbhSessionTextureReferencesResolvable } from "./sceneDaeSessionImport";

describe("assertSsbhSessionTextureReferencesResolvable", () => {
  it("uses the host inventory validator for the final conversion gate", async () => {
    sceneValidateImportTextureRefs.mockClear();
    const nustFile = createEmptyNumatbFile();
    nustFile.entries.push({ material_label: "body", shader_label: "vsChara", textures: [{ param_id: "Texture0", data: "Body_Color" }] });
    const validateReferences = vi.fn().mockResolvedValue({ unresolvedReferences: [] });
    await expect(assertSsbhSessionTextureReferencesResolvable({
      sessionState: { writeNumatb: true, writeMayaProfile: false, mayaFile: createEmptyNumatbFile(), nustFile },
      sourcePath: "source.fbx", stageRoot: "gvs-package", validateReferences,
    })).resolves.toBeUndefined();
    expect(validateReferences).toHaveBeenCalledExactlyOnceWith({ sourcePath: "source.fbx", stageRoot: "gvs-package", references: ["Body_Color"] });
    expect(sceneValidateImportTextureRefs).not.toHaveBeenCalled();
  });

  it("blocks conversion with profile, material, parameter, and value details", async () => {
    const nustFile = createEmptyNumatbFile();
    nustFile.entries.push({
      material_label: "rock",
      shader_label: "vstgStandard_VertexColor",
      textures: [],
      textures2: [
        { param_id: "BaseColorMap", data: "world_1_test-RGB" },
      ],
    });
    sceneValidateImportTextureRefs.mockResolvedValue({
      unresolvedReferences: ["world_1_test-RGB"],
    });

    await expect(
      assertSsbhSessionTextureReferencesResolvable({
        sessionState: {
          writeNumatb: true,
          writeMayaProfile: false,
          mayaFile: createEmptyNumatbFile(),
          nustFile,
        },
        sourcePath: "E:/models/rock.fbx",
        stageRoot: "E:/stage",
      }),
    ).rejects.toThrow(
      "Nust / rock / BaseColorMap: world_1_test-RGB",
    );
  });

  it("allows conversion when every declared reference resolves", async () => {
    const nustFile = createEmptyNumatbFile();
    nustFile.entries.push({
      material_label: "rock",
      shader_label: "vstgStandard_VertexColor",
      textures: [{ param_id: "BaseColorMap", data: "rock_color" }],
    });
    sceneValidateImportTextureRefs.mockResolvedValue({
      unresolvedReferences: [],
    });

    await expect(
      assertSsbhSessionTextureReferencesResolvable({
        sessionState: {
          writeNumatb: true,
          writeMayaProfile: false,
          mayaFile: createEmptyNumatbFile(),
          nustFile,
        },
        sourcePath: "E:/models/rock.fbx",
        stageRoot: "E:/stage",
      }),
    ).resolves.toBeUndefined();
  });
});
