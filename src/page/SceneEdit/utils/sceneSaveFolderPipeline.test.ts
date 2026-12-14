import { describe, expect, it, vi, beforeEach } from "vitest";

vi.mock("@tauri-apps/plugin-fs", () => ({
  readDir: vi.fn(),
  writeFile: vi.fn(),
  writeTextFile: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("./sceneDeleteConfirm", () => ({
  buildDeletePreview: vi.fn(),
  executeDelete: vi.fn(),
}));

vi.mock("./sceneSessionService", () => ({
  sceneSaveAsFolder: vi.fn(),
  sceneImportDae: vi.fn(),
  sceneConfigureImport: vi.fn(),
  sceneExecuteImport: vi.fn(),
  sceneGetImportConfig: vi.fn(),
}));

vi.mock("./sceneDaeSessionImport", () => ({
  retargetAndReconvertSessionImport: vi.fn(),
  resolveSessionImportConfigForSave: vi.fn(),
}));

vi.mock("./sceneSavePipeline", () => ({
  createBakedImportedDaeExportObject: vi.fn(),
}));

vi.mock("./sceneDaeSsbhSave", () => ({
  buildImportedDaeStageRegistrationPlan: vi.fn(),
  createImportedDaeMaterialProfile: vi.fn(() => ({
    major_version: 1,
    minor_version: 6,
    entries: [{ material_label: "pbr1Mtl", shader_label: "vsngCharaBasic", textures: [] }],
  })),
  createImportedDaePlacementRow: vi.fn(),
}));

vi.mock("./sceneStageStructure", () => ({
  resolveStagePackStructureTarget: vi.fn(() => ({
    packRoot: "E:/stage/16F73C97",
    structurePath: "E:/stage/16F73C97_structure.json",
    structurePathCandidates: [
      "E:/stage/16F73C97_structure.json",
      "E:/stage/0x16F73C97_structure.json",
    ],
    packFolderName: "16F73C97",
    hashHex: "0x16F73C97",
  })),
}));

vi.mock("./daeExportImport", () => ({
  serializeDaeToBytes: vi.fn(() => [60, 67, 79, 76]),
}));

vi.mock("./sceneInfoFolder", () => ({
  resolveOrCreateInfoFolder: vi.fn((stageRoot: string) => Promise.resolve(`${stageRoot}/info`)),
}));

import { writeFile, writeTextFile, readDir } from "@tauri-apps/plugin-fs";
import { invoke } from "@tauri-apps/api/core";
import { buildDeletePreview, executeDelete } from "./sceneDeleteConfirm";
import { executeSaveFolderPipeline, type SaveFolderParams } from "./sceneSaveFolderPipeline";
import { useSceneDirtyStore } from "../store/sceneDirtyStore";
import type { SaveStepInfo } from "../components/SaveProgressDialog";
import type { PlanParam } from "../types/planParam";
import type { ImportedDaeObject } from "../components/MapViewport";
import type { PlanParam } from "../types/planParam";
import {
  sceneConfigureImport,
  sceneExecuteImport,
  sceneGetImportConfig,
  sceneImportDae,
  sceneSaveAsFolder,
} from "./sceneSessionService";
import {
  resolveSessionImportConfigForSave,
  retargetAndReconvertSessionImport,
} from "./sceneDaeSessionImport";
import { buildImportedDaeStageRegistrationPlan } from "./sceneDaeSsbhSave";
import { DEFAULT_HKT_SIMPLIFY } from "./hktSimplifyUtils";
import { createBakedImportedDaeExportObject } from "./sceneSavePipeline";
import { resolveStagePackStructureTarget } from "./sceneStageStructure";

const mockWriteFile = vi.mocked(writeFile);
const mockWriteTextFile = vi.mocked(writeTextFile);
const mockReadDir = vi.mocked(readDir);
const mockInvoke = vi.mocked(invoke);
const mockBuildDeletePreview = vi.mocked(buildDeletePreview);
const mockExecuteDelete = vi.mocked(executeDelete);
const mockSceneSaveAsFolder = vi.mocked(sceneSaveAsFolder);
const mockSceneImportDae = vi.mocked(sceneImportDae);
const mockSceneConfigureImport = vi.mocked(sceneConfigureImport);
const mockSceneExecuteImport = vi.mocked(sceneExecuteImport);
const mockSceneGetImportConfig = vi.mocked(sceneGetImportConfig);
const mockRetargetAndReconvertSessionImport = vi.mocked(retargetAndReconvertSessionImport);
const mockResolveSessionImportConfigForSave = vi.mocked(resolveSessionImportConfigForSave);
const mockBuildImportedDaeStageRegistrationPlan = vi.mocked(buildImportedDaeStageRegistrationPlan);
const mockCreateBakedImportedDaeExportObject = vi.mocked(createBakedImportedDaeExportObject);
const mockResolveStagePackStructureTarget = vi.mocked(resolveStagePackStructureTarget);

const DEFAULT_TRANSFORM = {
  posX: 0,
  posY: 0,
  posZ: 0,
  rotX: 0,
  rotY: 0,
  rotZ: 0,
  scaleX: 1,
  scaleY: 1,
  scaleZ: 1,
};

function makeImportedDaeObject(overrides?: Partial<ImportedDaeObject>): ImportedDaeObject {
  return {
    id: "dae_obj_1",
    name: "sample_mesh",
    sourcePath: "E:/models/sample.dae",
    scene: {} as ImportedDaeObject["scene"],
    transform: { ...DEFAULT_TRANSFORM },
    ...overrides,
  };
}

function makeParams(overrides?: Partial<SaveFolderParams>): SaveFolderParams {
  return {
    stageRoot: "E:/stage/16F73C97/0/0",
    dirtyStore: useSceneDirtyStore.getState(),
    graphicParams: [{ key: "fog_density", value: "0.5" }],
    placementHeader: ["VDK_TYPE", "VDK_OBJECTNUMBER", "VDK_POSITION_X"],
    placementEntries: [],
    subModels: [],
    importedDaeObjects: [],
    sceneSessionId: null,
    onProgress: vi.fn(),
    onDeleteConfirm: vi.fn().mockResolvedValue(true),
    ...overrides,
  };
}

describe("sceneSaveFolderPipeline", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useSceneDirtyStore.getState().reset();
    mockReadDir.mockResolvedValue([]);
    mockWriteFile.mockResolvedValue(undefined);
    mockWriteTextFile.mockResolvedValue(undefined);
    mockSceneSaveAsFolder.mockResolvedValue({ success: true, filesWritten: 4, warnings: [] });
    mockSceneImportDae.mockResolvedValue("import-new");
    mockSceneExecuteImport.mockResolvedValue({
      importId: "import-new",
      name: "sample_mesh",
      ssbhGenerated: true,
      hktGenerated: false,
      hktDetail: null,
      warnings: [],
    });
    mockRetargetAndReconvertSessionImport.mockResolvedValue(undefined);
    mockResolveSessionImportConfigForSave.mockResolvedValue({
      loadToScene: false,
      convertToSsbh: true,
      generateHkt: false,
      hktSimplify: { ...DEFAULT_HKT_SIMPLIFY },
      ssbhConfig: {
        baseFilename: "sample_mesh",
        scaleFactor: 1,
        upAxis: "y_up",
        writeNumdlb: true,
        writeNumshb: true,
        writeNusktb: true,
        writeNumatb: true,
        writeJnttbl: true,
        writeMayaProfile: true,
        materialTemplate: null,
        mayaFile: {
          major_version: 1,
          minor_version: 6,
          entries: [{ material_label: "pbr1Mtl", shader_label: "vsngCharaBasic", textures: [] }],
        },
        nustFile: {
          major_version: 1,
          minor_version: 6,
          entries: [{ material_label: "pbr1Mtl", shader_label: "vsngCharaBasic", textures: [] }],
        },
      },
    });
    mockBuildImportedDaeStageRegistrationPlan.mockReturnValue({
      baseFilename: "sample_mesh",
      folderName: "sample_mesh",
      outputDir: "E:/stage/16F73C97/0/0/sample_mesh/0",
    });
    mockCreateBakedImportedDaeExportObject.mockReturnValue({} as ReturnType<typeof createBakedImportedDaeExportObject>);
    mockInvoke.mockImplementation(async (cmd: string, _args?: unknown) => {
      if (cmd === "restore_shared_textures") {
        return { texturesCollected: 0, subdirsRemoved: 0, warnings: [] };
      }
      if (cmd === "load_stage_bundle") {
        return {
          rootPath: "E:/stage",
          baseModel: null,
          subModels: [],
          graphicParams: [],
          placementHeader: [],
          placementEntries: [],
          warnings: [],
        };
      }
      if (cmd === "rebuild_stage_structure_json") {
        return null;
      }
      return null;
    });
  });

  it("writes plan_param.spbin when the spawn plan is dirty", async () => {
    useSceneDirtyStore.getState().markGlobalDirty("planParam");
    const plan: PlanParam = {
      limit: 1000,
      limitPadding: 0,
      spawnPairs: [{ first: [1, 2, 3, 1], second: [4, 5, 6, 3.5] }],
      markers: [{ position: [0, 0, 0], parameter: 0 }],
      respawnPoints: [],
    };
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "encode_plan_param") return [9, 8, 7];
      if (cmd === "restore_shared_textures") {
        return { texturesCollected: 0, subdirsRemoved: 0, warnings: [] };
      }
      if (cmd === "load_stage_bundle") {
        return {
          rootPath: "E:/stage",
          baseModel: null,
          subModels: [],
          graphicParams: [],
          placementHeader: [],
          placementEntries: [],
          warnings: [],
        };
      }
      return null;
    });
    const result = await executeSaveFolderPipeline(makeParams({ planParam: plan }));
    expect(result.success).toBe(true);
    expect(mockInvoke).toHaveBeenCalledWith("encode_plan_param", { plan });
    expect(mockWriteFile).toHaveBeenCalledWith(
      "E:/stage/16F73C97/0/0/info/plan_param.spbin",
      Uint8Array.from([9, 8, 7]),
    );
  });

  it("does not write plan_param.spbin when the spawn plan is clean", async () => {
    const result = await executeSaveFolderPipeline(makeParams({
      planParam: {
        limit: 1000,
        limitPadding: 0,
        spawnPairs: [],
        markers: [],
        respawnPoints: [],
      },
    }));
    expect(result.success).toBe(true);
    expect(mockWriteFile).not.toHaveBeenCalled();
  });

  it("leaves graphic_param.csv on disk when graphic params are clean", async () => {
    const params = makeParams();
    const result = await executeSaveFolderPipeline(params);
    expect(result.success).toBe(true);
    expect(mockWriteTextFile).not.toHaveBeenCalled();
  });

  it("writes graphic_param.csv when graphic params are dirty", async () => {
    useSceneDirtyStore.getState().markGlobalDirty("graphicParams");
    const params = makeParams();
    const result = await executeSaveFolderPipeline(params);
    expect(result.success).toBe(true);
    expect(mockWriteTextFile).toHaveBeenCalledWith(
      "E:/stage/16F73C97/0/0/info/graphic_param.csv",
      "fog_density,0.5\r\n",
    );
  });

  it("leaves placement.csv on disk when placement order is clean", async () => {
    const params = makeParams({
      placementEntries: [{
        vdkType: "OBJECT",
        objectNumber: 0,
        posX: 0,
        posY: 0,
        posZ: 0,
        rotX: 0,
        rotY: 0,
        rotZ: 0,
        scaleX: 1,
        scaleY: 1,
        scaleZ: 1,
        rawFields: ["OBJECT", "0", "0"],
      }],
    });
    await executeSaveFolderPipeline(params);
    expect(mockWriteTextFile).not.toHaveBeenCalled();
  });

  it("writes placement.csv when placement order is dirty", async () => {
    useSceneDirtyStore.getState().markGlobalDirty("placementOrder");
    const params = makeParams({
      placementEntries: [{
        vdkType: "OBJECT",
        objectNumber: 0,
        posX: 0,
        posY: 0,
        posZ: 0,
        rotX: 0,
        rotY: 0,
        rotZ: 0,
        scaleX: 1,
        scaleY: 1,
        scaleZ: 1,
        rawFields: ["OBJECT", "0", "0"],
      }],
    });
    await executeSaveFolderPipeline(params);
    expect(mockWriteTextFile).toHaveBeenCalledWith(
      "E:/stage/16F73C97/0/0/info/placement.csv",
      expect.stringContaining("OBJECT,0,0"),
    );
  });

  it("skips delete phase when no objects are deleted", async () => {
    const params = makeParams();
    await executeSaveFolderPipeline(params);
    expect(mockBuildDeletePreview).not.toHaveBeenCalled();
    expect(mockExecuteDelete).not.toHaveBeenCalled();
  });

  it("executes delete when dirty store has deleted objects and user confirms", async () => {
    const store = useSceneDirtyStore.getState();
    store.markObjectDeleted("box01");
    mockBuildDeletePreview.mockResolvedValue({
      previews: [{ folderName: "box01", folderPath: "E:/stage/box01", files: ["a.bin"], totalSizeBytes: 100 }],
      totalFiles: 1,
      totalSizeBytes: 100,
    });
    mockExecuteDelete.mockResolvedValue(undefined);

    const params = makeParams();
    const result = await executeSaveFolderPipeline(params);
    expect(result.success).toBe(true);
    expect(result.deletedCount).toBe(1);
    expect(mockExecuteDelete).toHaveBeenCalledWith("E:/stage/16F73C97/0/0", ["box01"]);
  });

  it("aborts save when user cancels delete confirmation", async () => {
    const store = useSceneDirtyStore.getState();
    store.markObjectDeleted("box01");
    mockBuildDeletePreview.mockResolvedValue({
      previews: [],
      totalFiles: 0,
      totalSizeBytes: 0,
    });

    const params = makeParams({
      onDeleteConfirm: vi.fn().mockResolvedValue(false),
    });
    const result = await executeSaveFolderPipeline(params);
    expect(result.success).toBe(false);
    expect(mockExecuteDelete).not.toHaveBeenCalled();
  });

  it("calls restore_shared_textures with pack root for nested stageRoot", async () => {
    const params = makeParams();
    const result = await executeSaveFolderPipeline(params);
    expect(result.success).toBe(true);
    expect(mockResolveStagePackStructureTarget).toHaveBeenCalledWith("E:/stage/16F73C97/0/0");
    expect(mockInvoke).toHaveBeenCalledWith("restore_shared_textures", {
      stageRoot: "E:/stage/16F73C97",
    });
  });

  it("records migrated texture count from restore result", async () => {
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === "restore_shared_textures") {
        return { texturesCollected: 7, subdirsRemoved: 2, warnings: [] };
      }
      if (cmd === "rebuild_stage_structure_json") return null;
      return { rootPath: "E:/stage", baseModel: null, subModels: [], graphicParams: [], placementHeader: [], placementEntries: [], warnings: [] };
    });

    const params = makeParams();
    const result = await executeSaveFolderPipeline(params);
    expect(result.migratedTextures).toBe(7);
  });

  it("reports progress for all phases", async () => {
    const onProgress = vi.fn();
    const params = makeParams({ onProgress });
    await executeSaveFolderPipeline(params);

    const stepIds = onProgress.mock.calls.map((c) => (c[0] as SaveStepInfo).id);
    expect(stepIds).toContain("delete");
    expect(stepIds).toContain("migrate");
    expect(stepIds).toContain("convert");
    expect(stepIds).toContain("csv");
    expect(stepIds).toContain("structure");
  });

  it("skips structure rebuild when skipStructureRebuild is true", async () => {
    const onProgress = vi.fn();
    const params = makeParams({ onProgress, skipStructureRebuild: true });
    await executeSaveFolderPipeline(params);

    const stepIds = onProgress.mock.calls.map((c) => (c[0] as SaveStepInfo).id);
    expect(stepIds).not.toContain("structure");
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "rebuild_stage_structure_json",
      expect.anything(),
    );
  });

  it("reloads bundle for sky placement sync even without structural changes", async () => {
    const params = makeParams();
    const result = await executeSaveFolderPipeline(params);
    expect(result.reloadedBundle).toBeNull();
    expect(result.hasStructuralChanges).toBe(false);
    expect(mockInvoke).toHaveBeenCalledWith("load_stage_bundle", {
      stageRoot: "E:/stage/16F73C97/0/0",
    });
  });

  it("reloads bundle after structural changes", async () => {
    const store = useSceneDirtyStore.getState();
    store.markObjectAdded("sample_mesh");

    const importedObject = makeImportedDaeObject();
    const params = makeParams({ importedDaeObjects: [importedObject] });
    const result = await executeSaveFolderPipeline(params);
    expect(result.hasStructuralChanges).toBe(true);
    expect(result.reloadedBundle).toBeDefined();
    expect(mockInvoke).toHaveBeenCalledWith("load_stage_bundle", {
      stageRoot: "E:/stage/16F73C97/0/0",
    });
  });

  it("retargets and re-converts pre-converted session imports before save", async () => {
    const store = useSceneDirtyStore.getState();
    store.markObjectAdded("sample_mesh");

    const importedObject = makeImportedDaeObject({ sessionImportId: "import-existing" });
    const params = makeParams({
      sceneSessionId: "session-1",
      importedDaeObjects: [importedObject],
    });

    const result = await executeSaveFolderPipeline(params);

    expect(result.success).toBe(true);
    expect(result.convertedCount).toBe(1);
    expect(result.convertedDaeObjectIds).toEqual([importedObject.id]);
    expect(mockResolveSessionImportConfigForSave).toHaveBeenCalledWith(
      "session-1",
      "import-existing",
      "sample_mesh",
    );
    expect(mockRetargetAndReconvertSessionImport).toHaveBeenCalledWith(
      "session-1",
      "import-existing",
      expect.objectContaining({
        loadToScene: false,
        convertToSsbh: true,
        ssbhConfig: expect.objectContaining({
          writeMayaProfile: true,
          mayaFile: expect.any(Object),
          nustFile: expect.any(Object),
        }),
      }),
      "sample_mesh",
    );
    expect(mockSceneGetImportConfig).not.toHaveBeenCalled();
    expect(mockSceneImportDae).not.toHaveBeenCalled();
    expect(mockSceneExecuteImport).not.toHaveBeenCalled();
    expect(mockSceneSaveAsFolder).toHaveBeenCalledWith(
      "session-1",
      "E:/stage/16F73C97/0/0",
    );
  });

  it("replaces a model: re-targets the session import without pre-deleting the folder", async () => {
    const params = makeParams({
      sceneSessionId: "session-1",
      modelReplacements: [
        {
          folderName: "stage_floor",
          isBase: false,
          sessionImportId: "imp-1",
          sourcePath: "E:/m/floor.dae",
          sourceName: "floor.dae",
        },
      ],
    });

    const result = await executeSaveFolderPipeline(params);

    expect(result.success).toBe(true);
    expect(result.replacedCount).toBe(1);
    expect(result.hasStructuralChanges).toBe(true);
    expect(mockExecuteDelete).not.toHaveBeenCalled();
    expect(mockResolveSessionImportConfigForSave).toHaveBeenCalledWith(
      "session-1",
      "imp-1",
      "stage_floor",
    );
    expect(mockRetargetAndReconvertSessionImport).toHaveBeenCalledWith(
      "session-1",
      "imp-1",
      expect.any(Object),
      "stage_floor",
    );
    expect(mockSceneSaveAsFolder).toHaveBeenCalledWith("session-1", "E:/stage/16F73C97/0/0");
  });

  it("removes only the legacy base subfolder after save commits replacements", async () => {
    const params = makeParams({
      sceneSessionId: "session-1",
      modelReplacements: [
        {
          folderName: "base",
          isBase: true,
          sessionImportId: "imp-base",
          sourcePath: "E:/m/base.dae",
          sourceName: "base.dae",
          legacySlotSubfolder: "001stage001_base",
        },
      ],
    });

    const result = await executeSaveFolderPipeline(params);

    expect(result.success).toBe(true);
    expect(mockExecuteDelete).toHaveBeenCalledWith("E:/stage/16F73C97/0/0", [
      "base/001stage001_base",
    ]);
  });

  it("leaves replacedCount at 0 and no structural change when there are no replacements", async () => {
    const result = await executeSaveFolderPipeline(makeParams());
    expect(result.replacedCount).toBe(0);
    expect(result.hasStructuralChanges).toBe(false);
  });

  it("fails the save when a replacement is requested without a scene session", async () => {
    const params = makeParams({
      sceneSessionId: null,
      modelReplacements: [
        {
          folderName: "base",
          isBase: true,
          sessionImportId: "imp-2",
          sourcePath: "E:/m/base.dae",
          sourceName: "base.dae",
        },
      ],
    });
    const result = await executeSaveFolderPipeline(params);
    expect(result.success).toBe(false);
    expect(mockExecuteDelete).not.toHaveBeenCalled();
  });

  it("converts preview-only imported DAE through the session pipeline on save", async () => {
    const store = useSceneDirtyStore.getState();
    store.markObjectAdded("sample_mesh");

    const importedObject = makeImportedDaeObject();
    const params = makeParams({
      sceneSessionId: "session-1",
      importedDaeObjects: [importedObject],
    });

    const result = await executeSaveFolderPipeline(params);

    expect(result.success).toBe(true);
    expect(result.convertedCount).toBe(1);
    expect(result.convertedDaeObjectIds).toEqual([importedObject.id]);
    expect(mockResolveSessionImportConfigForSave).not.toHaveBeenCalled();
    expect(mockRetargetAndReconvertSessionImport).not.toHaveBeenCalled();
    expect(mockSceneImportDae).toHaveBeenCalled();
    expect(mockSceneConfigureImport).toHaveBeenCalledWith(
      "session-1",
      "import-new",
      expect.objectContaining({
        loadToScene: false,
        convertToSsbh: true,
      }),
    );
    expect(mockSceneExecuteImport).toHaveBeenCalled();
    expect(mockSceneSaveAsFolder).toHaveBeenCalledWith(
      "session-1",
      "E:/stage/16F73C97/0/0",
    );
  });
});
