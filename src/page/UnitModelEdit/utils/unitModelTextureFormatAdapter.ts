import type { DdsFormat } from "@/lib/ddsFormats";
import type { TextureAddSelection } from "@/page/SceneEdit/components/TextureAddConfirmModal";
import type { TextureManagerEntry } from "@/page/SceneEdit/store/sceneTextureManagerStore";
import type { AnalyzedAddCandidate, RawAddFile } from "@/page/SceneEdit/utils/sceneTextureAddPlan";
import type { UnitModelTextureInventory } from "./unitModelTextureService";
import type { UnitModelWeaponIconInventory } from "./unitModelWeaponIconService";

export type UnitModelTexturePanelInventory = Omit<UnitModelTextureInventory, "structureJsonPath">;
export type UnitModelWeaponIconPanelInventory = Omit<UnitModelWeaponIconInventory, "structureJsonPath">;

interface TextureFormatReader {
  type: "gvs";
  manifestPath: string;
  analyze(files: readonly RawAddFile[], entries: readonly TextureManagerEntry[]): Promise<AnalyzedAddCandidate[]>;
  previewDataUrl(path: string, maxDimension: number | null): Promise<string>;
  detectFormat(path: string): Promise<string>;
}

export interface UnitModelTextureFormatAdapter extends TextureFormatReader {
  list(): Promise<UnitModelTexturePanelInventory>;
  applyAddSelections(selections: readonly TextureAddSelection[]): Promise<UnitModelTexturePanelInventory>;
  registerOrphans(): Promise<UnitModelTexturePanelInventory>;
  replace(params: { fileIndex: number; sourcePath: string; ddsFormat: DdsFormat }): Promise<UnitModelTexturePanelInventory>;
  remove(fileIndex: number): Promise<UnitModelTexturePanelInventory>;
  reencode(fileIndex: number, format: DdsFormat): Promise<UnitModelTexturePanelInventory>;
  exportPng(path: string, output: string): Promise<string>;
}

export interface UnitModelWeaponIconFormatAdapter extends TextureFormatReader {
  list(): Promise<UnitModelWeaponIconPanelInventory>;
  applyAddSelections(selections: readonly TextureAddSelection[]): Promise<UnitModelWeaponIconPanelInventory>;
  replace(params: { fileIndex: number; sourcePath: string; ddsFormat: DdsFormat }): Promise<UnitModelWeaponIconPanelInventory>;
  remove(fileIndex: number): Promise<UnitModelWeaponIconPanelInventory>;
  reorder(fileIndices: readonly number[]): Promise<UnitModelWeaponIconPanelInventory>;
  orderLabel(index: number): string;
}
