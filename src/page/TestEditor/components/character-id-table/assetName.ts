import { suggestFhm2dStructureName } from "@/utils/fhm2dNameMapping";
import { sanitizeFhm2dStructureName } from "@/utils/fhm2dStructureMetadata";
import type { AssetRefInfo } from "./assetRef";

function lastSegment(path: string) {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

/**
 * Folder name an extraction of this pack creates: the FHM2D name map's name for the hash on its
 * route (fhm2d-name-map.generated.json), or `<Field>_<hash>` when the map has no entry.
 */
export function extractStructureName(asset: Pick<AssetRefInfo, "fieldKey" | "hashHex" | "routeId">): string {
  const fallbackName = sanitizeFhm2dStructureName(`${asset.fieldKey}_${asset.hashHex.replace(/^0x/i, "")}`);
  return suggestFhm2dStructureName(asset.hashHex, { routeId: asset.routeId, fallbackName }) ?? fallbackName;
}

/** Plaintext name of a referenced pack: its workspace folder when unpacked, otherwise the name an extraction creates. */
export function assetPlainName(asset: Pick<AssetRefInfo, "fieldKey" | "hashHex" | "routeId" | "workspacePack">): string {
  const existing = asset.workspacePack.existing;
  return existing ? lastSegment(existing.folderPath) : extractStructureName(asset);
}

/** Plaintext name of an unpacked workspace pack folder. */
export function packFolderName(folderPath: string): string {
  return lastSegment(folderPath);
}
