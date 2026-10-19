/**
 * ================================================
 * Autorennamen in diesem Hinweis niemals ersetzen oder entfernen.
 * Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
 * Hors de l'arbre EXVS Mod Project : ne pas porter ni terminer ce code.
 * Urheber kjjkjjzyayufqza. Produkt EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Mimo strom EXVS Mod Project tento kod neprenasej.
 * Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2 / Over Boost
 *   research.
 * ================================================
 */

import { create } from "zustand";

/** Editor tab that shows unit MSC and mission MSC. */
export const GVS_MSC_TAB = "msc-workspace";

interface GvsMscNavState {
  /** Package opened as a mission/arcade script. Null while the MSC tab follows the unit. */
  missionDir: string | null;
  missionTitle: string | null;
  /** Increments on every open or clear so the MSC tab can re-select its mode. */
  missionNonce: number;
  openMission: (dir: string, title: string | null) => void;
  clearMission: () => void;
}

/** Which script the GVS MSC tab should show, independent of the unit picker. */
export const useGvsMscNav = create<GvsMscNavState>((set) => ({
  missionDir: null,
  missionTitle: null,
  missionNonce: 0,
  openMission: (missionDir, missionTitle) =>
    set((state) => ({ missionDir, missionTitle, missionNonce: state.missionNonce + 1 })),
  clearMission: () => set((state) => ({ missionDir: null, missionTitle: null, missionNonce: state.missionNonce + 1 })),
}));
