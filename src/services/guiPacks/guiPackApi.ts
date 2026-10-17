import { invoke } from "@tauri-apps/api/core";

import type {
  ClonedGuiPackResult,
  GuiCellEdit,
  GuiPackContext,
  GuiPackFolderMode,
  GuiPackFolderPlan,
  GuiPackMembers,
  GuiPackStatus,
  GuiTableDocument,
  GuiTextureInfo,
  HudIdTableDocument,
  HudIdTableEdit,
} from "./guiPackTypes";

export function readGuiTable(tableId: string, structureJsonPath: string): Promise<GuiTableDocument> {
  return invoke<GuiTableDocument>("read_gui_table", { tableId, structureJsonPath });
}

export function writeGuiTable(input: {
  tableId: string;
  structureJsonPath: string;
  edits: GuiCellEdit[];
  context: GuiPackContext;
}): Promise<GuiTableDocument> {
  return invoke<GuiTableDocument>("write_gui_table", input);
}

export function readHudIdTable(structureJsonPath: string): Promise<HudIdTableDocument> {
  return invoke<HudIdTableDocument>("read_hud_id_table", { structureJsonPath });
}

export function writeHudIdTable(input: {
  structureJsonPath: string;
  edits: HudIdTableEdit[];
  context: GuiPackContext;
}): Promise<HudIdTableDocument> {
  return invoke<HudIdTableDocument>("write_hud_id_table", input);
}

/**
 * Status of each pack. With `previewFileIndexes`, a workspace pack's preview is
 * the first of those file indexes that is a texture (none when no index matches).
 */
export function resolveGuiPacks(
  dplids: number[],
  context: GuiPackContext,
  previewFileIndexes?: readonly number[],
): Promise<GuiPackStatus[]> {
  return invoke<GuiPackStatus[]>("resolve_gui_packs", {
    dplids,
    context,
    previewFileIndexes: previewFileIndexes ? [...previewFileIndexes] : null,
  });
}

export function cloneGuiPackForConsumer(request: {
  dplCachePath: string;
  workspaceRoot: string;
  obModPath: string | null;
  donorHash: number;
  consumerKey: string;
  structureName: string;
  packagePath: string;
}): Promise<ClonedGuiPackResult> {
  return invoke<ClonedGuiPackResult>("clone_gui_pack_for_consumer", { request });
}

/** Where an extract or clone would land, and whether that folder is already taken. */
export function planGuiPackFolder(request: {
  workspaceRoot: string;
  packagePath: string;
  structureName: string;
  mode: GuiPackFolderMode;
}): Promise<GuiPackFolderPlan> {
  return invoke<GuiPackFolderPlan>("plan_gui_pack_folder", { request });
}

export function listGuiPackMembers(structureJsonPath: string): Promise<GuiPackMembers> {
  return invoke<GuiPackMembers>("list_gui_pack_members", { structureJsonPath });
}

export function replaceGuiTextureFromPng(input: {
  nutexbPath: string;
  pngPath: string;
  convertDir: string;
}): Promise<GuiTextureInfo> {
  return invoke<GuiTextureInfo>("replace_gui_texture_from_png", input);
}

export function exportNutexbPng(inputPath: string, outputPath: string): Promise<void> {
  return invoke<void>("nutexb_export_png", { inputPath, outputPath });
}
