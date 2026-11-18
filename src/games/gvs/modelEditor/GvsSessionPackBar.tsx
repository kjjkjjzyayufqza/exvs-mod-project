/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { exists } from "@tauri-apps/plugin-fs";
import { confirmRepack, repackChangeLine } from "../../ps4-common/repackConfirm";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { pickPath } from "@/lib/dialogPathMemory";
import { readSetting, readSettingMirror, writeSetting } from "../../ps4-common/settings";
import type { PackageStatus } from "../../ps4-common/types";
import type { GvsUnitModelValidation } from "../types";
import { gvsApi } from "../api";

export function GvsSessionPackBar({
  packageDir, sourceRoot, protectedPackages, status, disabled = false, revision = 0, onRefresh, onError, onModRootChange, onBusyChange,
}: {
  packageDir: string;
  sourceRoot: string;
  protectedPackages: string[];
  status: PackageStatus | null;
  disabled?: boolean;
  revision?: number;
  onRefresh: () => Promise<void>;
  onError: (message: string) => void;
  onModRootChange?: (root: string) => void;
  onBusyChange?: (busy: boolean) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const [modRoot, setModRoot] = useState(() => readSettingMirror("gvs.modRoot"));
  const [busy, setBusy] = useState(false);
  const [validation, setValidation] = useState<GvsUnitModelValidation | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  useEffect(() => { let cancelled = false; void readSetting("gvs.modRoot").then((root) => {
    if (!cancelled) setModRoot(root);
  }).catch((reason: unknown) => onError(String(reason))); return () => { cancelled = true; }; }, [onError]);
  useEffect(() => { setValidation(null); setNotice(null); }, [packageDir, revision]);
  useEffect(() => { onModRootChange?.(modRoot); }, [modRoot, onModRootChange]);
  useEffect(() => { onBusyChange?.(busy); }, [busy, onBusyChange]);
  useEffect(() => () => { onBusyChange?.(false); }, [onBusyChange]);

  const rememberRoot = useCallback((value: string) => {
    setModRoot(value);
    void writeSetting("gvs.modRoot", value).catch((reason: unknown) => onError(String(reason)));
  }, [onError]);

  async function check() {
    const report = await gvsApi.validateUnitModel(packageDir);
    if (report.format !== "gvs") throw new Error(t("modelEditor.wrongValidationType"));
    setValidation(report);
    return report;
  }
  async function repack() {
    const root = modRoot.trim();
    if (!root) throw new Error(t("modelEditor.modFolderRequired"));
    const report = await check();
    if (!report.valid) throw new Error(t("modelEditor.validationFailed"));
    const targets = await gvsApi.unitModelRepackTargets(packageDir, root);
    if (!targets.modPath) throw new Error(t("modelEditor.modTargetMissing"));
    const replacing = await exists(targets.modPath).catch(() => false);
    if (!(await confirmRepack(tc, t("modelEditor.repack"), {
      pack: packageDir.split(/[\\/]/).pop() || packageDir,
      changes: repackChangeLine(tc, replacing),
      output: targets.modPath,
    }))) return;
    const packed = await gvsApi.repackUnitModel(packageDir, root, sourceRoot, undefined, protectedPackages);
    setNotice(t("modelEditor.repacked", { path: packed.outputPath }) + ` · SHA-256 ${packed.outputSha256}`);
    await onRefresh();
  }
  async function run(action: () => Promise<unknown>) {
    setBusy(true); setNotice(null);
    try { await action(); } catch (reason) { onError(reason instanceof Error ? reason.message : String(reason)); }
    finally { setBusy(false); }
  }
  return (
    <div className="space-y-2" data-format="gvs">
      {status?.error ? <p role="alert">{status.error}</p> : null}
      <div className="flex flex-wrap items-center gap-2">
        <Input className="h-8 max-w-sm" aria-label={t("modelEditor.modFolder")} value={modRoot} disabled={busy} onChange={(event) => rememberRoot(event.target.value)} placeholder={t("modelEditor.modFolder")} />
        <Button size="sm" variant="outline" disabled={busy} onClick={() => void run(async () => {
          const root = await pickPath({ key: "gvs.modelEditor.modRoot", kind: "folder", title: t("modelEditor.modFolder") });
          if (root) rememberRoot(root);
        })}>{t("modelEditor.browse")}</Button>
        <Button size="sm" variant="outline" data-testid="gvs-verify" disabled={disabled || busy} onClick={() => void run(check)}>{t("modelEditor.verify")}</Button>
        <Button size="sm" data-testid="gvs-repack" disabled={disabled || busy || !modRoot.trim()} onClick={() => void run(repack)}>{busy ? t("modelEditor.working") : t("modelEditor.repack")}</Button>
      </div>
      {disabled ? <p className="text-xs text-muted-foreground">{t("modelEditor.saveBeforeRepack")}</p> : null}
      {validation ? <div data-testid="gvs-validation" className="text-xs">
        <p>{t(validation.valid ? "modelEditor.validationPassed" : "modelEditor.validationFailed", validation.counts)}</p>
        {[...validation.errors, ...validation.warnings].map((issue, index) => <p key={index} className={index < validation.errors.length ? "text-destructive" : "text-muted-foreground"}>{issue.phase} {issue.path}: {issue.message}</p>)}
      </div> : null}
      {notice ? <p data-testid="gvs-pack-notice" className="break-all text-xs">{notice}</p> : null}
    </div>
  );
}
