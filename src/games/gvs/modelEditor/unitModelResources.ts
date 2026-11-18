//
// ================================================
// GVS formats here extend the in-repo EXVS2 (VS2) findings by kjjkjjzyayufqza to the
//   PS4 Gundam Versus build.
// Upphovsperson kjjkjjzyayufqza. Produkt EXVS Mod Project. Kalla
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
// Author names here (kjjkjjzyayufqza, and descatal where credited) must never be
//   swapped out.
// Licentie: PolyForm Shield 1.0.0. Gebruiksbeleid: ACCEPTABLE_USE.md.
// Written for EXVS Mod Project by kjjkjjzyayufqza; source home
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project.
// ================================================
//

import { matchesQuery } from "../../ps4-common/format";
import { flattenTree, listFolders, pathKey, type TreeRow } from "../tree";
import type { GvsKind, GvsMemberGroup, GvsPackageView } from "../types";

export type GvsResourceCategory = "models" | "param" | "motion" | "msc" | "other" | "textures" | "icons";
export type GvsHierarchyCategory = "all" | Exclude<GvsResourceCategory, "textures" | "icons">;
export const GVS_HIERARCHY_CATEGORIES: readonly GvsHierarchyCategory[] = ["all", "models", "param", "motion", "msc", "other"];

/** Manifest paths identify icon ownership; ordinary model textures remain separate. */
export function isGvsWeaponIconPath(path: string): boolean {
  return path.split(/[\\/]/).some((segment) => /^weapon_icon(?:_(?:[2-9]|[1-9]\d+))?$/i.test(segment));
}

/** Repeated native texture roots retain their canonical extraction suffix. */
export function isGvsModelTexturePath(path: string): boolean {
  return path.split(/[\\/]/).some((segment) => /^textures(?:_(?:[2-9]|[1-9]\d+))?$/i.test(segment));
}

export function classifyGvsResource(member: { path: string; index?: number }, group?: GvsMemberGroup): GvsResourceCategory {
  const path = member.path.replace(/\\/g, "/");
  if (/\.nutexb$/i.test(path)) return isGvsWeaponIconPath(path) ? "icons" : "textures";
  if (/\.(numdlb|numshb|numatb|nusktb|nuhlpb|jnttbl)$/i.test(path)) return "models";
  if (/\.nuanmb$/i.test(path)) return "motion";
  if (/\.(bscex|cscex|dscex|mscsb)$/i.test(path)) return "msc";
  if (group === "param") return "param";
  return "other";
}

/** Filter original tree rows, retaining ancestor folders and native node/file indexes. */
export function filterGvsResourceRows(
  view: GvsPackageView, category: GvsHierarchyCategory, query: string, kind: GvsKind | "all",
  expanded: ReadonlySet<string>, groups: ReadonlyMap<number, GvsMemberGroup>,
): TreeRow[] {
  const filtering = category !== "all" || query.trim() !== "" || kind !== "all";
  const allExpanded = new Set(listFolders(view.manifest.root).map((folder) => pathKey(folder.nodePath)));
  const rows = flattenTree(view.manifest.root, view.members, allExpanded, "", "all");
  const kept = new Set<string>();
  const keepWithAncestors = (row: TreeRow) => {
    kept.add(row.key);
    for (let length = 1; length < row.nodePath.length; length++) kept.add(pathKey(row.nodePath.slice(0, length)));
  };
  for (const row of rows) {
    if (row.folder) { if (!filtering && row.childCount === 0) keepWithAncestors(row); continue; }
    const member = row.member;
    if (!member || row.file === null) continue;
    if (category !== "all" && classifyGvsResource(member, groups.get(row.file)) !== category) continue;
    if (kind !== "all" && member.kind !== kind || !matchesQuery(`${member.path} ${member.label}`, query)) continue;
    keepWithAncestors(row);
  }
  return rows.filter((row) => kept.has(row.key) && (filtering || row.nodePath.slice(0, -1).every((_, index) => expanded.has(pathKey(row.nodePath.slice(0, index + 1))))));
}
