import type { UnitModelModelListRowModel } from "../components/UnitModelModelListRow";
import type { UnitModelSourceTexturePlan } from "../components/UnitModelSourceValidationPreview";
import type { ImportConfig, StaticMeshImportProgress } from "@/page/SceneEdit/utils/sceneSessionService";
import type { UnitModelMutationResult, UnitModelNumshbReplacePreview, UnitModelReplacePreview, UnitModelSourceValidation, UnitModelStaticMeshStageResult } from "./unitModelModelService";
import type { CreateNumatbTemplateFromUnitModelResult } from "./unitModelNumatbTemplateService";
import type { UnitModelTreeNode } from "./unitModelStructureTree";
import type { NumatbTextureOptions } from "@/components/ssbh-model-preview/numatbTextureOptionsContext";

export type UnitModelManagerMutationSummary = Pick<UnitModelMutationResult, "modelCount" | "totalFiles" | "removedFiles" | "syncWarning">;

export interface UnitModelManagerStaticMeshOptions {
  sourcePath: string;
  config: ImportConfig;
  includeGeometryNames: string[];
}

/** Resource formats supply real identities and mutations while sharing the editor workflow. */
export interface UnitModelManagerFormatAdapter {
  type: "gvs";
  documentPath: string;
  textureOptions?: NumatbTextureOptions;
  models: UnitModelModelListRowModel[];
  validateSourceFolder(sourceDir: string): Promise<{
    validation: UnitModelSourceValidation;
    texturePlan: UnitModelSourceTexturePlan;
    warnings: string[];
    blockers: string[];
  }>;
  addModel(sourceDir: string): Promise<UnitModelManagerMutationSummary>;
  removeModel(modelLabel: string): Promise<UnitModelManagerMutationSummary>;
  previewReplacement(modelLabel: string, sourceDir: string): Promise<UnitModelReplacePreview>;
  previewNumshbReplacement(modelLabel: string, sourceDir: string): Promise<UnitModelNumshbReplacePreview>;
  replaceModel(modelLabel: string, sourceDir: string): Promise<UnitModelManagerMutationSummary>;
  replaceNumshb(modelLabel: string, sourceDir: string): Promise<UnitModelManagerMutationSummary>;
  importStaticMesh(options: UnitModelManagerStaticMeshOptions, onProgress: (progress: StaticMeshImportProgress) => void): Promise<UnitModelManagerMutationSummary>;
  stageStaticMesh(options: UnitModelManagerStaticMeshOptions & { outputDir: string }, onProgress: (progress: StaticMeshImportProgress) => void): Promise<UnitModelStaticMeshStageResult>;
  revealModel(model: UnitModelTreeNode): Promise<void>;
  createNumatbTemplate(model: UnitModelTreeNode): Promise<CreateNumatbTemplateFromUnitModelResult>;
}
