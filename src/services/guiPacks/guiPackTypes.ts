/** Pack type field (structure JSON `Magic`) of single-image GUI packs. */
export const GUI_TYPE_IMAGE = 31;
/** Pack type field of LMB screen packs. */
export const GUI_TYPE_LMB = 1000;

export type GuiPackFieldSpec = {
  hash: number;
  label: string;
  requiredType: number;
  allowZero: boolean;
};

export type GuiTableSpec = {
  id: string;
  packHash: number;
  fileIndex: number;
  numberField: number;
  enabledField: number | null;
  labelField: number | null;
  packFields: GuiPackFieldSpec[];
};

export type GuiFieldColumn = {
  hash: number;
  offset: number;
  flags: number;
  kind: number;
};

export type GuiFieldRow = {
  rowId: number;
  cells: number[];
  texts: Array<string | null>;
};

export type GuiFieldTable = {
  fileSize: number;
  rowSize: number;
  columns: GuiFieldColumn[];
  rows: GuiFieldRow[];
};

export type GuiTableDocument = {
  spec: GuiTableSpec;
  filePath: string;
  table: GuiFieldTable;
};

export type GuiIdTableRow = {
  key: number;
  words: number[];
};

export type HudIdTableDocument = {
  filePath: string;
  table: {
    fileSize: number;
    recordSize: number;
    rows: GuiIdTableRow[];
  };
};

export type GuiCellEdit = {
  rowId: number;
  fieldHash: number;
  value: number;
};

export type HudIdTableEdit = {
  key: number;
  dplid: number;
};

export type GuiPackContext = {
  workspaceRoot: string;
  dplCachePath: string;
  obModPath: string | null;
};

export type GuiPackSource = "empty" | "workspace" | "obMod" | "dplcache" | "missing";

export type GuiPackStatus = {
  dplid: number;
  source: GuiPackSource;
  typeField: number | null;
  /** Files the pack lists; `0` for empty stub packs (OB ships some). */
  fileCount: number | null;
  name: string | null;
  folderPath: string | null;
  structureJsonPath: string | null;
  fhm2dPath: string | null;
  previewNutexbPath: string | null;
};

export type ClonedGuiPackResult = {
  donorHash: number;
  newHash: number;
  newFileName: string;
  outputPath: string;
  workspaceRelative: string;
  structureJsonPath: string;
  structureName: string;
};

/** `extract`: under the pack's own id; `clone`: a new id beside the donor. */
export type GuiPackFolderMode = "extract" | "clone";

export type GuiPackFolderPlan = {
  folderPath: string;
  /** `009gui/...`, relative to the workspace root. */
  relativePath: string;
  /** The folder already exists; the extract or clone would be refused. */
  exists: boolean;
};

export type GuiTextureInfo = {
  name: string;
  width: number;
  height: number;
  depth: number;
  imageFormat: string;
  mipmapCount: number;
  layerCount: number;
  dataSize: number;
  isSwizzled: boolean;
};

export type GuiPackMemberKind = "nutexb" | "lmb" | "other";

export type GuiPackMember = {
  fileIndex: number;
  filePath: string;
  fileName: string;
  kind: GuiPackMemberKind;
  byteLen: number;
  texture: GuiTextureInfo | null;
};

export type GuiPackMembers = {
  typeField: number;
  members: GuiPackMember[];
};
