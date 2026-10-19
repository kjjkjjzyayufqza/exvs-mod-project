/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useState } from "react";
import { useTranslation } from "react-i18next";

import { gvsApi } from "../api";
import type { PackageStatus } from "../../ps4-common/types";

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/** Repack and verify the chara package. GVS has no change baseline. */
export function GvsSessionPackBar({
  packageDir,
  status,
  onRefresh,
  onError,
}: {
  packageDir: string;
  status: PackageStatus | null;
  onRefresh: () => Promise<void>;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const [modRoot, setModRoot] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  async function repack() {
    const root = modRoot.trim();
    if (!root) throw new Error(t("modelEditor.modFolderRequired"));
    const targets = await gvsApi.repackTargets(packageDir, root);
    if (!targets?.modPath) throw new Error(t("modelEditor.modTargetMissing"));
    const report = await gvsApi.repack(packageDir, targets.modPath, undefined);
    setNotice(t("modelEditor.repacked", { path: report.outputPath }));
    await onRefresh();
  }

  async function verify() {
    const report = await gvsApi.verify(packageDir);
    setNotice(t("modelEditor.verified", { digest: report.rebuiltSha256, identical: String(report.identical) }));
  }

  async function run(action: () => Promise<void>) {
    setBusy(true);
    try {
      await action();
    } catch (reason) {
      onError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div>
      {status?.error ? <p role="alert">{status.error}</p> : null}
      <label>
        {t("modelEditor.modFolder")}
        <input aria-label={t("modelEditor.modFolder")} value={modRoot} onChange={(event) => setModRoot(event.target.value)} />
      </label>
      <button type="button" data-testid="gvs-repack" disabled={busy} onClick={() => void run(repack)}>
        {t("modelEditor.repack")}
      </button>
      <button type="button" data-testid="gvs-verify" disabled={busy} onClick={() => void run(verify)}>
        {t("modelEditor.verify")}
      </button>
      {notice ? <p data-testid="gvs-pack-notice">{notice}</p> : null}
    </div>
  );
}
