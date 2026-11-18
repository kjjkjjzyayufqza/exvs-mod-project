/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { copyFile, exists } from "@tauri-apps/plugin-fs";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { pickPath } from "@/lib/dialogPathMemory";
import { confirmRepack, repackChangeLine } from "../../ps4-common/repackConfirm";
import MscWorkspaceView from "@/page/TestEditor/components/msc-editor/MscWorkspaceView";
import { baseName, joinPath } from "../../ps4-common/format";
import { gvsApi } from "../api";
import type { GvsOtherFeature } from "../types";
import type { GvsUnitModelSession } from "./session";

export type GvsEditorTab = "model" | "param" | "motion" | "msc" | "other";

/** Reuse the full editors; only the GVS adapter owns package writes. */
export function GvsSessionEditors({
  session, packageDir, tab, paramIndex: _paramIndex, motionIndex, motionRelative, feature, revision,
  modRoot, isActive, onError, onWrote, onDirtyChange, onBusyChange, onRepack,
}: {
  session: GvsUnitModelSession;
  packageDir: string;
  tab: GvsEditorTab;
  paramIndex: number | null;
  motionIndex: number | null;
  motionRelative: string | null;
  feature: GvsOtherFeature | null;
  revision: number;
  modRoot: string;
  isActive: boolean;
  onError: (message: string) => void;
  onWrote: () => void;
  onDirtyChange: (dirty: boolean) => void;
  onBusyChange: (busy: boolean) => void;
  onRepack?: () => Promise<void>;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [frame, setFrame] = useState("");
  const [originalFrame, setOriginalFrame] = useState("");
  const [mscDirty, setMscDirty] = useState(false);
  const [mscBusy, setMscBusy] = useState(false);
  const [motionSource, setMotionSource] = useState("");
  const [loadNonce, setLoadNonce] = useState(0);
  const dirty = frame !== originalFrame || mscDirty;
  useEffect(() => { onDirtyChange(dirty); }, [dirty, onDirtyChange]);
  useEffect(() => { onBusyChange(busy || loading || mscBusy); }, [busy, loading, mscBusy, onBusyChange]);
  useEffect(() => () => { onDirtyChange(false); onBusyChange(false); }, [onBusyChange, onDirtyChange]);

  useEffect(() => {
    if (tab !== "motion") return;
    if (motionIndex === null) { setFrame(""); setOriginalFrame(""); setMotionSource(""); return; }
    let cancelled = false;
    setLoading(true); setFrame(""); setOriginalFrame("");
    void gvsApi.modelBundle(packageDir).then((view) => {
      if (cancelled) return;
      const member = view.bundle.members.find((item) => item.index === motionIndex);
      const value = member?.motionFrame === null || member?.motionFrame === undefined ? "" : String(member.motionFrame);
      setFrame(value); setOriginalFrame(value);
    }).catch((reason: unknown) => { if (!cancelled) onError(String(reason)); }).finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [packageDir, motionIndex, tab, revision, loadNonce, onError]);

  async function run(action: () => Promise<void | boolean>, wrote: boolean) {
    setBusy(true);
    try { const changed = await action(); if (wrote && changed !== false) onWrote(); }
    catch (reason) { onError(reason instanceof Error ? reason.message : String(reason)); }
    finally { setBusy(false); }
  }
  const packageRepack = useMemo(() => ({
    label: t("modelEditor.repack"),
    run: async () => {
      if (dirty) throw new Error(t("modelEditor.saveBeforeRepack"));
      if (onRepack) { await onRepack(); return; }
      if (!modRoot.trim()) throw new Error(t("modelEditor.modFolderRequired"));
      const targets = await gvsApi.unitModelRepackTargets(packageDir, modRoot);
      if (!targets.modPath) throw new Error(t("modelEditor.modTargetMissing"));
      const replacing = await exists(targets.modPath).catch(() => false);
      if (!(await confirmRepack(tc, t("modelEditor.repack"), {
        pack: session.chara.hashName,
        changes: repackChangeLine(tc, replacing),
        output: targets.modPath,
      }))) return;
      await gvsApi.repackUnitModel(packageDir, modRoot, session.sourceRoot, undefined, [...session.effect.packages, ...session.sound.packages]);
      onWrote();
    },
  }), [dirty, modRoot, onRepack, onWrote, packageDir, session.chara.hashName, session.effect.packages, session.sound.packages, session.sourceRoot, t, tc]);

  if (tab === "param") return null;

  if (tab === "msc") return <div className="h-full min-h-0" data-testid="gvs-msc-editor" data-format="gvs"><MscWorkspaceView
    packageType="gvs" workspaceRoot={session.workspaceRoot} mscFolderPath={packageDir} workspaceDefaultPath={packageDir}
    workspaceMode="unit" isActive={isActive} onUnsavedChanges={setMscDirty} packageRepack={packageRepack} onPackageFilesChanged={onWrote} onBusyChange={setMscBusy}
  /></div>;

  if (tab === "motion") return <div className="space-y-3 p-3" data-testid="gvs-motion-editor" data-format="gvs">
    <p className="break-all text-xs">{motionRelative ?? t("modelEditor.selectMotion")}</p>
    <label className="flex items-center gap-2">{t("modelEditor.endFrame")}<Input className="h-8 w-28" aria-label={t("modelEditor.endFrame")} value={frame} onChange={(event) => setFrame(event.target.value)} disabled={busy || loading || motionIndex === null} /></label>
    <div className="flex flex-wrap gap-2">
      <Button size="sm" data-testid="gvs-write-motion" disabled={busy || motionIndex === null || frame === originalFrame} onClick={() => void run(async () => {
        const value = Number(frame);
        if (!frame.trim() || !Number.isFinite(value) || value < 0) throw new Error(t("modelEditor.invalidFrame"));
        if (motionIndex === null) return;
        await gvsApi.modelBundleWriteMotion(packageDir, motionIndex, value); setOriginalFrame(frame);
      }, true)}>{t("modelEditor.writeMotion")}</Button>
      <Button size="sm" variant="outline" disabled={busy || motionIndex === null || dirty} onClick={() => void run(async () => {
        const source = await pickPath({ key: "gvs.modelEditor.replaceMotion", kind: "file", title: t("modelEditor.replaceMotion"), filters: [{ name: "NUANMB", extensions: ["nuanmb"] }] });
        if (!source || !motionRelative) return false;
        await gvsApi.importMotionMember(packageDir, joinPath(packageDir, motionRelative), source); setMotionSource(source);
      }, true)}>{t("modelEditor.replaceMotion")}</Button>
      <Button size="sm" variant="outline" disabled={busy || !motionRelative} onClick={() => void run(async () => {
        if (!motionRelative) return;
        const source = joinPath(packageDir, motionRelative);
        const output = await pickPath({ key: "gvs.modelEditor.exportMotion", kind: "save", title: t("modelEditor.exportMotion"), defaultFileName: baseName(motionRelative) });
        if (!output) return;
        if (output.replace(/\\/g, "/").toLowerCase() === source.replace(/\\/g, "/").toLowerCase()) throw new Error(t("modelEditor.exportSource"));
        await copyFile(source, output);
      }, false)}>{t("modelEditor.exportMotion")}</Button>
    </div>
    {motionSource ? <p className="break-all text-xs">{motionSource}</p> : null}
    <p className="text-xs text-muted-foreground">{t("modelEditor.motionPreviewHint")}</p>
  </div>;

  return tab === "other" && feature ? <p className="p-3 text-xs">{t(`modelEditor.roles.${feature.role}`)} &middot; {feature.summary}</p> : null;
}
