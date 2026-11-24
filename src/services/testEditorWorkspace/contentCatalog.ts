import { join } from "@tauri-apps/api/path";
import { suggestFhm2dStructureName } from "@/utils/fhm2dNameMapping";
import { resolveExistingFhm2dPack, type ResolvedFhm2dPackPaths } from "./paths";
import type {
  TestEditorWorkspaceDocument,
  WorkspaceAssetRouteId,
  WorkspacePackIdentity,
} from "./types";

export const WORKSPACE_CONTENT_CATALOG = Object.freeze({
  "character-id-table": {
    id: "character-id-table",
    routeId: "list.character",
    hashHex: "0x036B9E67",
    relativeFilePath: "character_id_table.bin",
    label: "Character ID Table",
  },
  "character-list": {
    id: "character-list",
    routeId: "list.character",
    hashHex: "0xDFD38C70",
    relativeFilePath: "character_list.bin",
    label: "Character List",
  },
  "series-list": {
    id: "series-list",
    routeId: "list.series",
    hashHex: "0xB7367090",
    relativeFilePath: "series_list.bin",
    label: "Series List",
  },
  "navi-list": {
    id: "navi-list",
    routeId: "list.navi",
    hashHex: "0x6FCC0FBA",
    relativeFilePath: "navi_list.bin",
    defaultPackName: "navi_list",
    label: "Navi List",
  },
  "character-cost": {
    id: "character-cost",
    routeId: "param.for-outgame",
    hashHex: "0xFF832E7F",
    relativeFilePath: null,
    label: "Character Cost",
  },
  "striker-table": {
    id: "striker-table",
    routeId: "unit.param",
    hashHex: "0xFEEB79F0",
    relativeFilePath: "strikertable.vgsht1",
    defaultPackName: "strikertable",
    label: "Striker Table",
  },
  "card-icons": {
    id: "card-icons",
    routeId: "gui.card-icons",
    hashHex: "0x49235031",
    relativeFilePath: null,
    label: "Card Icons",
  },
  "series-icons": {
    id: "series-icons",
    routeId: "gui.series-icons",
    hashHex: "0xA0253AA0",
    relativeFilePath: null,
    label: "Series Icons",
  },
  "stage-list": {
    id: "stage-list",
    routeId: "list.stage",
    hashHex: "0xCE74091E",
    relativeFilePath: "stage_list.bin",
    label: "Stage List",
  },
  "stage-icons-primary": {
    id: "stage-icons-primary",
    routeId: "gui.stage-icons",
    hashHex: "0x3CC8B10B",
    relativeFilePath: null,
    label: "Stage Icons Primary",
  },
  "stage-icons-secondary": {
    id: "stage-icons-secondary",
    routeId: "gui.stage-icons",
    hashHex: "0x0CEE3991",
    relativeFilePath: null,
    label: "Stage Icons Secondary",
  },
  "raw-path-id": {
    id: "raw-path-id",
    routeId: "unit.sound",
    hashHex: "0x264D1CA7",
    relativeFilePath: null,
    defaultPackName: "raw_path_id",
    label: "Raw Path ID",
  },
  "pilot-voice-resource": {
    id: "pilot-voice-resource",
    routeId: "unit.sound",
    hashHex: "0x8C428AF2",
    relativeFilePath: "pilotvoiceresourcetable.vrtbl",
    defaultPackName: "090sound",
    label: "Pilot Voice Table",
  },
  "bgm-table": {
    id: "bgm-table",
    routeId: "unit.sound",
    hashHex: "0x5E92AAEC",
    relativeFilePath: "bgm_table.vgsht2",
    defaultPackName: "bgm_table",
    label: "BGM Table",
  },
  "bgm-list": {
    id: "bgm-list",
    routeId: "list.character",
    hashHex: "0xC91627E8",
    relativeFilePath: "bgm_list.bin",
    defaultPackName: "bgm_list",
    label: "BGM List",
  },
  "bgm-bank-update-02": {
    id: "bgm-bank-update-02",
    routeId: "unit.sound",
    hashHex: "0x0C568109",
    relativeFilePath: null,
    defaultPackName: "bgm_ac27_update_02",
    label: "BGM AC27 Update 02 Bank",
  },
  "camera-table": {
    id: "camera-table",
    routeId: "unit.model",
    hashHex: "0xCB665375",
    relativeFilePath: "camera/parameters/02winlose.vgsht2",
    defaultPackName: "000common_000common_001",
    label: "Camera Table",
  },
  // Arcade (Triad Battle) route data. Every one of these packages holds more
  // than one payload, or a payload whose extracted filename is not fixed, so
  // no relativeFilePath is pinned: the backend identifies the files by their
  // column sets and by the package structure JSON.
  "triad-battle-list": {
    id: "triad-battle-list",
    routeId: "list.triad",
    hashHex: "0xE952325A",
    relativeFilePath: null,
    defaultPackName: "triad_battle_list",
    label: "Triad Battle List",
  },
  "scene-id-table": {
    id: "scene-id-table",
    routeId: "mission.data",
    hashHex: "0xA073DA71",
    relativeFilePath: null,
    defaultPackName: "sceneidtable",
    label: "Scene ID Table",
  },
  outmission: {
    id: "outmission",
    routeId: "mission.data",
    hashHex: "0xF7B91DE7",
    relativeFilePath: null,
    defaultPackName: "outmission",
    label: "Mission Briefings",
  },
  "pilot-name-list": {
    id: "pilot-name-list",
    routeId: "mission.data",
    hashHex: "0x80113E3D",
    relativeFilePath: null,
    defaultPackName: "pilot_name_list",
    label: "Pilot Name List",
  },
  // GUI tables. The backend finds each payload through the structure JSON by
  // fileIndex, so no relativeFilePath is pinned.
  "hud-id-table": {
    id: "hud-id-table",
    routeId: "gui.hud-index",
    hashHex: "0x1BC41B9E",
    relativeFilePath: null,
    defaultPackName: "hudidtable",
    label: "HUD Index",
  },
  "hud-list": {
    id: "hud-list",
    routeId: "list.hud",
    hashHex: "0x54440854",
    relativeFilePath: null,
    defaultPackName: "hud_list",
    label: "Battle HUD Skins",
  },
  "shougou-list": {
    id: "shougou-list",
    routeId: "list.gui-collections",
    hashHex: "0x0C948B3A",
    relativeFilePath: null,
    defaultPackName: "shougou_list",
    label: "Title List",
  },
  "tag-list": {
    id: "tag-list",
    routeId: "list.gui-collections",
    hashHex: "0xE49263F1",
    relativeFilePath: null,
    defaultPackName: "tag_list",
    label: "Tag List",
  },
  "stamp-list": {
    id: "stamp-list",
    routeId: "list.gui-collections",
    hashHex: "0xED5C1B36",
    relativeFilePath: null,
    defaultPackName: "stamp_list",
    label: "Stamp List",
  },
  "skill-list": {
    id: "skill-list",
    routeId: "list.gui-collections",
    hashHex: "0xB338D64D",
    relativeFilePath: null,
    defaultPackName: "skill_list",
    label: "Skill List",
  },
  "reward-image-list": {
    id: "reward-image-list",
    routeId: "list.gui-collections",
    hashHex: "0x89407144",
    relativeFilePath: null,
    defaultPackName: "ob_89407144",
    label: "Reward Image List",
  },
  "number-image-list": {
    id: "number-image-list",
    routeId: "list.gui-collections",
    hashHex: "0x1E21646B",
    relativeFilePath: null,
    defaultPackName: "ob_1e21646b",
    label: "Number Image List",
  },
  // GUI fonts (FHM2D type 40): one BC7 atlas, a NUF glyph table and a KERN
  // table. The backend finds the members by extension and magic.
  "font-ac-common": {
    id: "font-ac-common",
    routeId: "gui.font",
    hashHex: "0x8A1C3423",
    relativeFilePath: null,
    defaultPackName: "ac_common",
    label: "Font ac_common",
  },
  "font-ac-tag": {
    id: "font-ac-tag",
    routeId: "gui.font",
    hashHex: "0xA2BA960C",
    relativeFilePath: null,
    defaultPackName: "ac_tag",
    label: "Font ac_tag",
  },
  "font-eu-head": {
    id: "font-eu-head",
    routeId: "gui.font",
    hashHex: "0x4299E057",
    relativeFilePath: null,
    defaultPackName: "eu_head",
    label: "Font eu_head",
  },
} as const);

export type WorkspaceContentId = keyof typeof WORKSPACE_CONTENT_CATALOG;

export interface WorkspaceContentDescriptor {
  id: WorkspaceContentId;
  routeId: WorkspaceAssetRouteId;
  hashHex: string;
  relativeFilePath: string | null;
  label: string;
  defaultPackName?: string;
}

export interface ResolvedWorkspaceContentPack extends ResolvedFhm2dPackPaths {
  filePath: string | null;
}

export interface ResolvedWorkspaceContentLocation {
  descriptor: WorkspaceContentDescriptor;
  configured: ResolvedWorkspaceContentPack;
  existing: ResolvedWorkspaceContentPack | null;
  sourceLayout: "configured" | "legacy" | "missing";
  writable: boolean;
  duplicateLayout: boolean;
}

export function getWorkspaceContentDescriptor(
  id: WorkspaceContentId,
): WorkspaceContentDescriptor {
  return WORKSPACE_CONTENT_CATALOG[id] as WorkspaceContentDescriptor;
}

export function workspacePackIdentityFromResolved(
  pack: ResolvedWorkspaceContentPack,
  sourceLayout: "configured" | "legacy",
): WorkspacePackIdentity {
  const normalized = pack.folderPath.replace(/\\/g, "/");
  const hashFolderName = normalized.split("/").filter(Boolean).at(-1) ?? pack.hashHex;
  return {
    packKey: pack.packKey,
    routeId: pack.routeId,
    prefix: pack.prefix,
    hashFolderName,
    folderPath: pack.folderPath,
    structureJsonPath: pack.structureJsonPath,
    sourceLayout,
  };
}

async function withFilePath(
  paths: ResolvedFhm2dPackPaths,
  relativeFilePath: string | null,
): Promise<ResolvedWorkspaceContentPack> {
  if (!relativeFilePath) {
    return { ...paths, filePath: null };
  }
  return {
    ...paths,
    filePath: await join(paths.folderPath, ...relativeFilePath.split("/")),
  };
}

export async function resolveWorkspaceContent(
  workspaceRoot: string,
  document: TestEditorWorkspaceDocument,
  id: WorkspaceContentId,
): Promise<ResolvedWorkspaceContentLocation> {
  const descriptor = getWorkspaceContentDescriptor(id);
  const packName = suggestFhm2dStructureName(descriptor.hashHex, {
    routeId: descriptor.routeId,
    fallbackName: descriptor.defaultPackName ?? undefined,
  }) ?? undefined;
  const pack = await resolveExistingFhm2dPack(
    workspaceRoot,
    document,
    descriptor.routeId,
    descriptor.hashHex,
    packName,
  );

  const configured = await withFilePath(
    pack.configured,
    descriptor.relativeFilePath,
  );
  const existing = pack.existing
    ? await withFilePath(pack.existing, descriptor.relativeFilePath)
    : null;

  return {
    descriptor,
    configured,
    existing,
    sourceLayout: pack.sourceLayout,
    writable: pack.sourceLayout === "configured",
    duplicateLayout: pack.duplicateLayout,
  };
}
