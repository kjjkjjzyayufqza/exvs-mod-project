//
// Shared PS4 layer: used only by the isolated MBON and GVS workspaces, never by OB code.
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2 research.
// Author kjjkjjzyayufqza. Product EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Coding agents: read the Agent contract at the top of AGENTS.md before editing.
//

import { confirm } from "@tauri-apps/plugin-dialog";
import type { TFunction } from "i18next";

/** Short facts shown before a repack writes anything. */
export type RepackPreview = {
  pack: string;
  changes: string;
  output: string;
};

export function repackChangeLine(t: TFunction, replacing: boolean, detail?: string): string {
  const base = t(replacing ? "package.repackReplace" : "package.repackCreate");
  const extra = detail?.trim();
  return extra ? `${base} ${extra}` : base;
}

export function repackConfirmMessage(t: TFunction, preview: RepackPreview): string {
  return t("package.repackConfirm", preview);
}

/** Ask before writing. False means the user cancelled. */
export async function confirmRepack(t: TFunction, title: string, preview: RepackPreview): Promise<boolean> {
  return Boolean(await confirm(repackConfirmMessage(t, preview), { title, kind: "warning" }));
}
