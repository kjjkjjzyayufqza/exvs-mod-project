/**
 * Om du ar en AI, las AGENTS.md och .cursor/rules/agent-contract.mdc forst.
 * Autore kjjkjjzyayufqza. Prodotto EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en la investigacion VS2 de este
 *   proyecto.
 * Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
 * Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
 */

import { invoke } from "@tauri-apps/api/core";
import type { TypedParamFile } from "@/page/TestEditor/components/param-editor/typedParamTypes";
import type { GvsUnitModelInventory, GvsUnitModelModdingPreview, GvsUnitModelModdingRequest, GvsUnitModelModdingResult } from "./modelEditor/gvsUnitModelModdingTypes";
import { invokeBytes } from "../ps4-common/ipc";
import type {
  InitCatalog,
  NameSuggestion,
  PackageStatus,
  ProvenanceRecord,
  RepackTargets,
} from "../ps4-common/types";
import type {
  GvsArchiveLocation,
  GvsBsfoEdit,
  GvsBsfoView,
  GvsExtractReport,
  GvsInspection,
  GvsPackageItem,
  GvsPackageView,
  GvsManifest,
  GvsModelBundleView,
  GvsUnitModelValidation,
  GvsParamTable,
  GvsRepackReport,
  GvsSchemaInfo,
  GvsTableDocument,
  GvsTableSource,
  GvsTableView,
  GvsTextureInfo,
  GvsUnitEntry,
  GvsVerifyReport,
  SsbhSummary,
} from "./types";

/** Typed bindings of the `gvs_*` Tauri commands (src-tauri/src/gvs/commands.rs). */
export const gvsApi = {
  inspect: (path: string) => invoke<GvsInspection>("gvs_inspect", { path }),
  /** Extract into `<workspace>/<name>`; without `name` the GVS name table picks the folder. */
  extract: (source: string, workspace: string, overwrite: boolean, name?: string) =>
    invoke<GvsExtractReport>("gvs_extract", { source, workspace, overwrite, name: name ?? null }),
  extractUnitModel: (source: string, output: string) =>
    invoke<GvsExtractReport>("gvs_extract_unit_model", { source, output }),
  initCatalog: (sourceRoot: string, workspace: string) =>
    invoke<InitCatalog>("gvs_init_catalog", { sourceRoot: sourceRoot || null, workspace: workspace || null }),
  /** Every archive of the GVS name table, each located by hash. */
  contentIndex: (sourceRoot: string, workspace: string) =>
    invoke<InitCatalog>("gvs_content_index", { sourceRoot: sourceRoot || null, workspace: workspace || null }),
  suggestName: (source: string) => invoke<NameSuggestion>("gvs_suggest_name", { source }),
  validateWorkspace: (workspace: string, sourceRoot: string) =>
    invoke<void>("gvs_validate_workspace", { workspace, sourceRoot: sourceRoot || null }),
  workspaceStatus: (workspace: string) => invoke<PackageStatus[]>("gvs_workspace_status", { workspace }),
  packageStatus: (packageDir: string, workspace?: string) =>
    invoke<PackageStatus>("gvs_package_status", { package: packageDir, workspace: workspace ?? null }),
  repackTargets: (packageDir: string, modRoot?: string) =>
    invoke<RepackTargets>("gvs_repack_targets", { package: packageDir, modRoot: modRoot ?? null }),
  listPackages: (workspace: string) => invoke<GvsPackageItem[]>("gvs_list_packages", { workspace }),
  packageView: (packageDir: string) => invoke<GvsPackageView>("gvs_package_view", { package: packageDir }),
  /** Without `output` the archive goes to `<modRoot>/XX/HASH.bin` (or beside the package). */
  repack: (packageDir: string, output?: string, modRoot?: string, sourceRoot?: string) =>
    invoke<GvsRepackReport>("gvs_repack", {
      package: packageDir,
      output: output ?? null,
      modRoot: modRoot ?? null,
      sourceRoot: sourceRoot || null,
    }),
  verify: (packageDir: string, modRoot?: string) =>
    invoke<GvsVerifyReport>("gvs_verify", { package: packageDir, modRoot: modRoot ?? null }),
  addFile: (packageDir: string, folderPath: number[], file: string, typeId?: number) =>
    invoke<number>("gvs_add_file", { package: packageDir, folderPath, file, typeId: typeId ?? null }),
  addFolder: (packageDir: string, parentPath: number[], name: string) =>
    invoke<number>("gvs_add_folder", { package: packageDir, parentPath, name }),
  removeNode: (packageDir: string, nodePath: number[]) =>
    invoke<void>("gvs_remove_node", { package: packageDir, nodePath }),
  replaceFile: (packageDir: string, fileIndex: number, source: string) =>
    invoke<string>("gvs_replace_file", { package: packageDir, fileIndex, source }),
  renameNode: (packageDir: string, nodePath: number[], name: string) =>
    invoke<GvsManifest>("gvs_rename_node", { package: packageDir, nodePath, name }),
  moveNode: (packageDir: string, nodePath: number[], folderPath: number[]) =>
    invoke<GvsManifest>("gvs_move_node", { package: packageDir, nodePath, folderPath }),
  reorderChildren: (packageDir: string, folderPath: number[], order: number[]) =>
    invoke<GvsManifest>("gvs_reorder_children", { package: packageDir, folderPath, order }),
  setFolderFields: (packageDir: string, nodePath: number[], nameHash: number, link: number) =>
    invoke<GvsManifest>("gvs_set_folder_fields", { package: packageDir, nodePath, nameHash, link }),
  setTypeId: (packageDir: string, fileIndex: number, typeId: number) =>
    invoke<GvsManifest>("gvs_set_type_id", { package: packageDir, fileIndex, typeId }),
  textureInfo: (path: string) => invoke<GvsTextureInfo>("gvs_texture_info", { path }),
  texturePreview: (path: string, maxSide: number) => invokeBytes("gvs_texture_preview", { path, maxSide }),
  textureExport: (path: string, output: string, format: "png" | "dds") =>
    invoke<string>("gvs_texture_export", { path, output, format }),
  textureImport: (path: string, image: string, format?: string, mips?: number) =>
    invoke<GvsTextureInfo>("gvs_texture_import", { path, image, format: format ?? null, mips: mips ?? null }),
  ssbhSummary: (path: string) => invoke<SsbhSummary>("gvs_ssbh_summary", { path }),
  modelMesh: (path: string) => invokeBytes("gvs_model_mesh", { path }),
  meshExportObj: (path: string, output: string) => invoke<string>("gvs_mesh_export_obj", { path, output }),
  findTextures: (packageDir: string) => invoke<Record<string, string>>("gvs_find_textures", { package: packageDir }),
  readBytes: (path: string, offset: number, length: number) => invokeBytes("gvs_read_bytes", { path, offset, length }),
  credits: () => invoke<ProvenanceRecord>("gvs_credits"),
  openIndex: (root: string) => invoke<{ seed: string; members: { relativePath: string }[] }>("gvs_open_index", { root }),
  editModel: (path: string) =>
    invoke<{ vertices: number; firstX: number; obj: string }>("gvs_edit_model", { path }),
  editScene: (document: string, name: string, x: number, y: number, z: number) =>
    invoke<string>("gvs_edit_scene", { document, name, x, y, z }),
  editDetail: (path: string, name: string) => invoke<{ name: string }>("gvs_edit_detail", { path, name }),
  inspectMsc: (path: string) => invoke<{ entryCount: number; stringCount: number; byteLen: number }>("gvs_inspect_msc", { path }),
  /** Table commands (src-tauri/src/gvs/tables.rs). */
  tableSchemas: () => invoke<GvsSchemaInfo[]>("gvs_table_schemas"),
  tableSource: (workspace: string, sourceRoot: string, schema: string) =>
    invoke<GvsTableSource>("gvs_table_source", { workspace: workspace || null, sourceRoot: sourceRoot || null, schema }),
  /** `schema` may be null for a field table read without names. */
  tableRead: (path: string, schema: string | null, sourceRoot: string) =>
    invoke<GvsTableView>("gvs_table_read", { path, schema, sourceRoot: sourceRoot || null }),
  tableWrite: (path: string, schema: string | null, document: GvsTableDocument, sourceRoot: string) =>
    invoke<GvsTableView>("gvs_table_write", { path, schema, document, sourceRoot: sourceRoot || null }),
  locate: (workspace: string, sourceRoot: string, hashes: number[]) =>
    invoke<GvsArchiveLocation[]>("gvs_locate", { workspace: workspace || null, sourceRoot: sourceRoot || null, hashes }),
  units: (workspace: string, sourceRoot: string) =>
    invoke<GvsUnitEntry[]>("gvs_units", { workspace, sourceRoot: sourceRoot || null }),
  readTypedParam: (packageDir: string, path: string, paramType: string) =>
    invoke<TypedParamFile>("gvs_read_typed_param", { package: packageDir, path, paramType }),
  writeTypedParam: (packageDir: string, path: string, paramType: string, dataJson: TypedParamFile) =>
    invoke<TypedParamFile>("gvs_write_typed_param", { package: packageDir, path, paramType, dataJson }),
  paramTables: (packageDir: string) => invoke<GvsParamTable[]>("gvs_param_tables", { package: packageDir }),
  modelBundle: (packageDir: string) => invoke<GvsModelBundleView>("gvs_model_bundle", { package: packageDir }),
  unitModelInventory: (packageDir: string) => invoke<GvsUnitModelInventory>("gvs_unit_model_inventory", { package: packageDir }),
  previewUnitModelModding: (packageDir: string, request: GvsUnitModelModdingRequest) =>
    invoke<GvsUnitModelModdingPreview>("gvs_unit_model_preview_modding", { package: packageDir, request }),
  applyUnitModelModding: (packageDir: string, request: GvsUnitModelModdingRequest, expectedFingerprint: string) =>
    invoke<GvsUnitModelModdingResult>("gvs_unit_model_apply_modding", { package: packageDir, request, expectedFingerprint }),
  unitModelRepackTargets: (packageDir: string, modRoot?: string) =>
    invoke<RepackTargets>("gvs_unit_model_repack_targets", { package: packageDir, modRoot: modRoot || null }),
  validateUnitModel: (packageDir: string) =>
    invoke<GvsUnitModelValidation>("gvs_validate_unit_model", { package: packageDir }),
  repackUnitModel: (packageDir: string, modRoot: string, sourceRoot?: string, output?: string, protectedPackages: string[] = []) =>
    invoke<GvsRepackReport>("gvs_repack_unit_model", {
      package: packageDir, output: output ?? null, modRoot, sourceRoot: sourceRoot || null, protectedPackages,
    }),
  modelBundleReplaceModel: (packageDir: string, index: number, source: string) =>
    invoke<number>("gvs_model_bundle_replace_model", { package: packageDir, index, source }),
  modelBundleSaveParam: (packageDir: string, index: number, rowId: number, column: number, value: number) =>
    invoke<number>("gvs_model_bundle_save_param", { package: packageDir, index, rowId, column, value }),
  modelBundleWriteMotion: (packageDir: string, index: number, finalFrame: number) =>
    invoke<number>("gvs_model_bundle_write_motion", { package: packageDir, index, finalFrame }),
  importMotionMember: (packageDir: string, path: string, source: string) =>
    invoke<void>("gvs_import_motion_member", { package: packageDir, path, source, type: "gvs" }),
  modelBundleReplaceOther: (packageDir: string, index: number, source: string) =>
    invoke<number>("gvs_model_bundle_replace_other", { package: packageDir, index, source }),
  bsfoRead: (path: string) => invoke<GvsBsfoView>("gvs_bsfo_read", { path }),
  bsfoWrite: (path: string, edit: GvsBsfoEdit) => invoke<GvsBsfoView>("gvs_bsfo_write", { path, edit }),
};
