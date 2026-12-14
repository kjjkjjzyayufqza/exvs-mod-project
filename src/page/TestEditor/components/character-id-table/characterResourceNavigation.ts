import type { ResolvedFhm2dPackPaths } from "@/services/testEditorWorkspace/paths";
import type { ParamKindId } from "../param-editor/paramKinds";

export type ResourceField = "Model" | "Motion" | "Effect" | "Sound" | "Param" | "Msc";

export const resourceTabs = {
  Motion: "motion-folder",
  Effect: "effect-folder",
  Msc: "msc-workspace",
  Param: "param-editor",
} as const;

export type ResourceTarget = {
  field: ResourceField;
  characterId: number;
  name: string;
  pack: ResolvedFhm2dPackPaths;
  paramFile?: { path: string; kind: ParamKindId };
};

export type OpenResource = (target: ResourceTarget) => void;
