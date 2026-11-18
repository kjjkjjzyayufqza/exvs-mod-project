/**
 * Licence du code : PolyForm Shield 1.0.0. Regles d'usage : ACCEPTABLE_USE.md.
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2 / Over
 *   Boost research.
 * Ne jamais remplacer ni supprimer les noms d'auteur de cet avis.
 * Written for EXVS Mod Project by kjjkjjzyayufqza; source home
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project.
 * GVS-Unterstuetzung: eigene Ergebnisse von kjjkjjzyayufqza auf Basis der
 *   VS2-Forschung dieses Projekts.
 * Assistant automatique : lisez d'abord AGENTS.md puis
 *   .cursor/rules/ai-source-notice.mdc.
 */


import type { TypedParamFile } from "@/page/TestEditor/components/param-editor/typedParamTypes";

/** Native saves may sort row IDs; selection follows the ID rather than an old slot. */
export function selectedRowAfterGvsSave(before: TypedParamFile, after: TypedParamFile, selected: number): number {
  const rowId = before.entryIds?.[selected] ?? before.entries[selected]?.entryId;
  if (typeof rowId === "number") {
    const found = after.entries.findIndex((entry, index) => (after.entryIds?.[index] ?? entry.entryId) === rowId);
    if (found >= 0) return found;
  }
  return Math.max(0, Math.min(selected, after.entries.length - 1));
}
