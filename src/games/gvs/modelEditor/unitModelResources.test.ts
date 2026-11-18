/*
 * ................................................
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   / Over Boost research.
 * Coding agents: read the Agent contract at the top of AGENTS.md before
 *   editing.
 * Licentie: PolyForm Shield 1.0.0. Gebruiksbeleid: ACCEPTABLE_USE.md.
 * Written for EXVS Mod Project by kjjkjjzyayufqza; source home
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project.
 * Assistant automatique : lisez d'abord AGENTS.md puis
 *   .cursor/rules/ai-source-notice.mdc.
 * ................................................
 */


import { describe, expect, it } from "vitest";
import { classifyGvsResource, filterGvsResourceRows } from "./unitModelResources";
import type { GvsPackageView } from "../types";
const fields = { nameHash: 0, kind: 0, reservedA: 0, link: 0, reservedB: 0 };
const paths = ["models/body.numdlb", "models/body.nutexb", "models/body.nuhlpb", "params/0450.bin", "scripts/0.bscex", "motion/idle.nuanmb", "misc/collision.hkt"];
const groups = new Map([[3, "param" as const]]);
const view = { members: paths.map((path, index) => ({ index, path, label: path, kind: "binary" })), manifest: { root: { node: "folder", name: "", fields, children: paths.map((path, index) => ({ node: "folder", name: path.split("/")[0], fields, children: [{ node: "item", file: index, fields }] })) } } } as unknown as GvsPackageView;
describe("GVS hierarchy resource classification", () => {
 it("separates model helpers, textures, MSC and otherwise unclassified members", () => {
  expect(paths.map((path, index) => classifyGvsResource({ index, path }, groups.get(index)))).toEqual(["models", "textures", "models", "param", "msc", "motion", "other"]);
 });
 it("filters actual members while retaining their original ancestor paths and file indexes", () => {
  const rows = filterGvsResourceRows(view, "models", "body.nuhlpb", "all", new Set(), groups);
  expect(rows.map((row) => row.name)).toEqual(["models", "body.nuhlpb"]);
  expect(rows[1].nodePath).toEqual([2, 0]); expect(rows[1].file).toBe(2);
 });
 it("recognizes only exact weapon_icon path segments as icons", () => {
  expect(classifyGvsResource({ path: "weapon_icon/001_BEAMRIFLE.nutexb" })).toBe("icons");
  expect(classifyGvsResource({ path: "nested\\weapon_icon\\001_BAZOOKA.nutexb" })).toBe("icons");
  expect(classifyGvsResource({ path: "textures/weapon_icon_body.nutexb" })).toBe("textures");
  expect(classifyGvsResource({ path: "weapon_icons/body.nutexb" })).toBe("textures");
 });
 it("keeps repeated native icon roots separate while preserving their icon category", () => {
  expect(classifyGvsResource({ path: "weapon_icon_2/0/rifle.nutexb" })).toBe("icons");
  expect(classifyGvsResource({ path: "nested\\WEAPON_ICON_12\\bazooka.nutexb" })).toBe("icons");
  for (const folder of ["weapon_icon_0", "weapon_icon_1", "weapon_icon_02", "weapon_icon_body", "weapon_icon_2_extra"]) {
   expect(classifyGvsResource({ path: `${folder}/body.nutexb` })).toBe("textures");
  }
 });
 it("keeps all original members in All, including textures and icons", () => {
  expect(filterGvsResourceRows(view, "all", "", "all", new Set(paths.map((_, index) => String(index))), groups).filter((row) => !row.folder).map((row) => row.file)).toEqual([0,1,2,3,4,5,6]);
 });
 it("preserves collapsed ancestor folders in All", () => {
  expect(filterGvsResourceRows(view, "all", "", "all", new Set(), groups).map((row) => row.nodePath)).toEqual([[0], [1], [2], [3], [4], [5], [6]]);
 });
 it("retains ancestors of nested empty folders in All", () => {
  const emptyView = { ...view, members: [], manifest: { ...view.manifest, root: { node: "folder" as const, name: "", fields, children: [{ node: "folder" as const, name: "new", fields, children: [{ node: "folder" as const, name: "empty", fields, children: [] }] }] } } };
  const rows = filterGvsResourceRows(emptyView, "all", "", "all", new Set(["0"]), groups);
  expect(rows.map((row) => row.name)).toEqual(["new", "empty"]);
  expect(rows.map((row) => row.nodePath)).toEqual([[0], [0, 0]]);
 });
 it("keeps MSC and textures out of Other and model filters", () => {
  expect(filterGvsResourceRows(view, "other", "", "all", new Set(), groups).filter((row) => !row.folder).map((row) => row.file)).toEqual([6]);
  expect(filterGvsResourceRows(view, "models", "", "all", new Set(), groups).filter((row) => !row.folder).map((row) => row.file)).toEqual([0, 2]);
 });
});
