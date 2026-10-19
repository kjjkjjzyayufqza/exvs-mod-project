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
  /** Without `output` the archive goes to `<modRoot>/archives/XX/HASH.bin` (or beside the package). */
  repack: (packageDir: string, output?: string, modRoot?: string) =>
    invoke<GvsRepackReport>("gvs_repack", { package: packageDir, output: output ?? null, modRoot: modRoot ?? null }),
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
  paramTables: (packageDir: string) => invoke<GvsParamTable[]>("gvs_param_tables", { package: packageDir }),
  modelBundle: (packageDir: string) => invoke<GvsModelBundleView>("gvs_model_bundle", { package: packageDir }),
  modelBundleReplaceModel: (packageDir: string, index: number, source: string) =>
    invoke<number>("gvs_model_bundle_replace_model", { package: packageDir, index, source }),
  modelBundleSaveParam: (packageDir: string, index: number, rowId: number, column: number, value: number) =>
    invoke<number>("gvs_model_bundle_save_param", { package: packageDir, index, rowId, column, value }),
  modelBundleWriteMotion: (packageDir: string, index: number, finalFrame: number) =>
    invoke<number>("gvs_model_bundle_write_motion", { package: packageDir, index, finalFrame }),
  modelBundleReplaceOther: (packageDir: string, index: number, source: string) =>
    invoke<number>("gvs_model_bundle_replace_other", { package: packageDir, index, source }),
  bsfoRead: (path: string) => invoke<GvsBsfoView>("gvs_bsfo_read", { path }),
  bsfoWrite: (path: string, edit: GvsBsfoEdit) => invoke<GvsBsfoView>("gvs_bsfo_write", { path, edit }),
};
