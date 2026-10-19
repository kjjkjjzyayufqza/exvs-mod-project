/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { pickPath } from "@/lib/dialogPathMemory";
import { gvsApi } from "../api";
import type { PackageStatus } from "../../ps4-common/types";
import type { GvsFeatureRole, GvsModelBundleView } from "../types";
import { GvsSessionEditors } from "./GvsSessionEditors";
import { GvsSessionPackBar } from "./GvsSessionPackBar";
import { GvsSessionPreview } from "./GvsSessionPreview";
import { GvsSessionTree } from "./GvsSessionTree";
import { firstGroupIndexes, type GroupIndexes, type SessionPick } from "./selection";
import { gvsWritePackage, type GvsArchiveRef, type GvsUnitModelSession } from "./session";
import { useArchiveView } from "./useArchiveView";

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function filledSource(source: string | null): string | null {
  const text = source?.trim() ?? "";
  return text.length > 0 ? text : null;
}

function ArchiveRow({
  role,
  label,
  archive,
  saved,
}: {
  role: "chara" | "effect" | "sound";
  label: string;
  archive: GvsArchiveRef;
  saved: boolean;
}) {
  const { t } = useTranslation("gvs-workspace");
  return (
    <li data-testid={`gvs-archive-${role}`} data-saved={saved ? "true" : "false"}>
      <span>{label}</span> <code>{archive.hashName}</code>
      {saved ? null : <span>{t("modelEditor.notSaved")}</span>}
    </li>
  );
}

export function GvsSessionPanel({ session, onClose }: { session: GvsUnitModelSession; onClose: () => void }) {
  const { t } = useTranslation("gvs-workspace");
  const packageDir = gvsWritePackage(session);
  const effectDir = session.effect.packages[0] ?? null;
  const soundDir = session.sound.packages[0] ?? null;
  const charaView = useArchiveView(packageDir);
  const effectView = useArchiveView(effectDir);
  const soundView = useArchiveView(soundDir);
  const [view, setView] = useState<GvsModelBundleView | null>(null);
  const [status, setStatus] = useState<PackageStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [groups, setGroups] = useState<GroupIndexes>({ model: null, param: null, motion: null });
  const [otherIndex, setOtherIndex] = useState<number | null>(null);
  const [active, setActive] = useState<SessionPick | null>(null);
  const [source, setSource] = useState("");
  const [otherSource, setOtherSource] = useState("");
  const [paramValue, setParamValue] = useState("");
  const [frame, setFrame] = useState("");
  const [reextracting, setReextracting] = useState(false);
  const groupsRef = useRef(groups);
  groupsRef.current = groups;

  const reportError = useCallback((message: string) => {
    setError(message);
  }, []);

  const applyBundle = useCallback((next: GvsModelBundleView) => {
    setView(next);
    const initial =
      groupsRef.current.model === null && groupsRef.current.param === null && groupsRef.current.motion === null;
    const indexes = initial ? firstGroupIndexes(next.bundle.members) : groupsRef.current;
    if (initial) setGroups(indexes);
    const param = next.bundle.members.find((member) => member.index === indexes.param);
    if (param?.paramField && typeof param.paramField.value === "number") setParamValue(String(param.paramField.value));
    const motion = next.bundle.members.find((member) => member.index === indexes.motion);
    if (typeof motion?.motionFrame === "number") setFrame(String(motion.motionFrame));
  }, []);

  const refreshStatus = useCallback(async () => {
    const next = await gvsApi.packageStatus(packageDir, session.workspaceRoot);
    if (!next || typeof next.dir !== "string") throw new Error(t("modelEditor.statusMissing"));
    setStatus(next);
  }, [packageDir, session.workspaceRoot, t]);

  const reloadBundle = useCallback(async () => {
    applyBundle(await gvsApi.modelBundle(packageDir));
  }, [applyBundle, packageDir]);

  const afterWrite = useCallback(async () => {
    await reloadBundle();
    await refreshStatus();
    charaView.reload();
  }, [charaView, reloadBundle, refreshStatus]);

  useEffect(() => {
    let cancelled = false;
    setError(null);
    void gvsApi.modelBundle(packageDir).then(
      (next) => {
        if (!cancelled) applyBundle(next);
      },
      (reason: unknown) => {
        if (!cancelled) setError(errorText(reason));
      },
    );
    void refreshStatus().catch((reason: unknown) => {
      if (!cancelled) setError(errorText(reason));
    });
    return () => {
      cancelled = true;
    };
  }, [applyBundle, packageDir, refreshStatus]);

  const paramMember = view?.bundle.members.find((member) => member.index === groups.param) ?? null;
  const motionMember = view?.bundle.members.find((member) => member.index === groups.motion) ?? null;
  const feature = view?.features.find((item) => item.index === otherIndex) ?? null;

  const preview = useMemo(() => {
    if (!active) return { dir: null as string | null, member: null };
    const sourceView = active.role === "chara" ? charaView.view : active.role === "effect" ? effectView.view : soundView.view;
    const dir = active.role === "chara" ? packageDir : active.role === "effect" ? effectDir : soundDir;
    return { dir, member: sourceView?.members.find((item) => item.index === active.index) ?? null };
  }, [active, charaView.view, effectDir, effectView.view, packageDir, soundDir, soundView.view]);

  function selectChara(index: number) {
    setActive({ role: "chara", index });
    const member = view?.bundle.members.find((item) => item.index === index);
    if (!member) {
      setError(t("modelEditor.memberMissing", { index }));
      return;
    }
    if (member.group === "model" || member.group === "param" || member.group === "motion") {
      const group = member.group;
      setGroups((prev) => ({ ...prev, [group]: index }));
    }
    if (member.group === "other") setOtherIndex(index);
    if (member.group === "param" && member.paramField && typeof member.paramField.value === "number") {
      setParamValue(String(member.paramField.value));
    }
    if (member.group === "motion" && typeof member.motionFrame === "number") setFrame(String(member.motionFrame));
  }

  async function reextractArchives() {
    setError(null);
    const archives = [session.chara, session.effect, session.sound];
    const sources: string[] = [];
    for (const archive of archives) {
      const archiveSource = filledSource(archive.source);
      if (!archiveSource) {
        setError(t("modelEditor.missingSource", { name: archive.hashName }));
        return;
      }
      sources.push(archiveSource);
    }
    if (!session.workspaceRoot.trim()) {
      setError(t("modelEditor.missingWorkspace"));
      return;
    }
    setReextracting(true);
    try {
      for (const archiveSource of sources) {
        await gvsApi.extract(archiveSource, session.workspaceRoot, true);
      }
      await reloadBundle();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setReextracting(false);
    }
  }

  async function replaceModel(index: number, file: string) {
    await gvsApi.modelBundleReplaceModel(gvsWritePackage(session), index, file);
    await afterWrite();
  }

  async function browseModel() {
    if (groups.model === null) throw new Error(t("modelEditor.selectFile"));
    const picked = await pickPath({ key: "gvs.modelEditor.replaceModel", kind: "file", title: t("modelEditor.replaceModel") });
    if (!picked) return;
    setSource(picked);
    await replaceModel(groups.model, picked);
  }

  return (
    <section data-testid="gvs-session" data-mode="gvs" aria-label={t("modelEditor.session")}>
      <header>
        <h1>{t("modelEditor.session")}</h1>
        <p>{t("modelEditor.unit", { id: session.unitId })}</p>
        <p data-testid="gvs-workspace">
          {t("modelEditor.workspace")} {packageDir}
        </p>
        <p>{t("modelEditor.effectSound")}</p>
        <p>{t("modelEditor.hidden")}</p>
        <Button type="button" variant="outline" onClick={onClose}>
          {t("modelEditor.back")}
        </Button>
        <Button type="button" variant="outline" data-testid="gvs-reextract" disabled={reextracting} onClick={() => void reextractArchives()}>
          {t("modelEditor.reextract")}
        </Button>
        <GvsSessionPackBar packageDir={packageDir} status={status} onRefresh={refreshStatus} onError={reportError} />
      </header>
      <ul>
        <ArchiveRow role="chara" label={t("modelEditor.chara")} archive={session.chara} saved />
        <ArchiveRow role="effect" label={t("modelEditor.effect")} archive={session.effect} saved={false} />
        <ArchiveRow role="sound" label={t("modelEditor.sound")} archive={session.sound} saved={false} />
      </ul>
      <GvsSessionTree
        charaDir={packageDir}
        chara={charaView}
        effect={effectView}
        sound={soundView}
        selectedChara={active?.role === "chara" ? active.index : null}
        selectedEffect={active?.role === "effect" ? active.index : null}
        selectedSound={active?.role === "sound" ? active.index : null}
        onSelectChara={selectChara}
        onSelectEffect={(index) => setActive({ role: "effect", index })}
        onSelectSound={(index) => setActive({ role: "sound", index })}
        onMutated={() => {
          void afterWrite().catch((reason: unknown) => setError(errorText(reason)));
        }}
        onError={reportError}
      />
      <h2>{t("modelEditor.preview")}</h2>
      <ul data-testid="gvs-preview">
        {(view?.preview ?? []).map((mesh) => (
          <li key={`${mesh.mesh}:${mesh.name}`}>
            {mesh.name} {t("modelEditor.vertices", { count: mesh.vertices })}{" "}
            {mesh.texture
              ? `${t("modelEditor.boundTexture")} ${mesh.texture} ${mesh.textureMember ?? ""}`
              : t("modelEditor.noTexture")}
          </li>
        ))}
      </ul>
      <GvsSessionPreview dir={preview.dir} member={preview.member} />
      {error ? <p role="alert">{error}</p> : null}
      <label>
        {t("modelEditor.replaceModel")}
        <input aria-label={t("modelEditor.replaceModel")} value={source} onChange={(event) => setSource(event.target.value)} />
      </label>
      <button type="button" data-testid="gvs-browse-model" disabled={groups.model === null} onClick={() => void browseModel().catch((reason: unknown) => setError(errorText(reason)))}>
        {t("modelEditor.browse")}
      </button>
      <button
        type="button"
        data-testid="gvs-replace-model"
        disabled={groups.model === null || !source}
        onClick={() => {
          if (groups.model === null) return;
          void replaceModel(groups.model, source).catch((reason: unknown) => setError(errorText(reason)));
        }}
      >
        {t("modelEditor.replaceModel")}
      </button>
      <label>
        {t("modelEditor.saveParam")}
        <input aria-label={t("modelEditor.saveParam")} value={paramValue} onChange={(event) => setParamValue(event.target.value)} />
      </label>
      <button
        type="button"
        data-testid="gvs-save-param"
        disabled={!paramMember?.paramField}
        onClick={() => {
          if (!paramMember?.paramField) return;
          const value = Number(paramValue);
          if (!Number.isFinite(value)) {
            setError("Param field must be a number");
            return;
          }
          const target = gvsWritePackage(session);
          void gvsApi
            .modelBundleSaveParam(target, paramMember.index, paramMember.paramField.rowId, paramMember.paramField.column, value)
            .then(afterWrite, (reason: unknown) => setError(errorText(reason)));
        }}
      >
        {t("modelEditor.saveParam")}
      </button>
      <label>
        {t("modelEditor.writeMotion")}
        <input aria-label={t("modelEditor.writeMotion")} value={frame} onChange={(event) => setFrame(event.target.value)} />
      </label>
      <button
        type="button"
        data-testid="gvs-write-motion"
        disabled={!motionMember}
        onClick={() => {
          if (!motionMember) return;
          const finalFrame = Number(frame);
          if (!Number.isFinite(finalFrame)) {
            setError("Motion frame must be a number");
            return;
          }
          const target = gvsWritePackage(session);
          void gvsApi
            .modelBundleWriteMotion(target, motionMember.index, finalFrame)
            .then(afterWrite, (reason: unknown) => setError(errorText(reason)));
        }}
      >
        {t("modelEditor.writeMotion")}
      </button>
      <h2>{t("modelEditor.other")}</h2>
      <ul data-testid="gvs-other">
        {(view?.features ?? []).map((item) => (
          <li key={item.index}>
            <button
              type="button"
              onClick={() => {
                setOtherIndex(item.index);
                setActive({ role: "chara", index: item.index });
              }}
            >
              {t(`modelEditor.roles.${item.role as GvsFeatureRole}`)} {item.path} {item.summary}
            </button>
          </li>
        ))}
      </ul>
      <label>
        {t("modelEditor.replaceOther")}
        <input aria-label={t("modelEditor.replaceOther")} value={otherSource} onChange={(event) => setOtherSource(event.target.value)} />
      </label>
      <button
        type="button"
        data-testid="gvs-replace-other"
        disabled={otherIndex === null || !otherSource}
        onClick={() => {
          if (otherIndex === null) return;
          const target = gvsWritePackage(session);
          void gvsApi
            .modelBundleReplaceOther(target, otherIndex, otherSource)
            .then(afterWrite, (reason: unknown) => setError(errorText(reason)));
        }}
      >
        {t("modelEditor.replaceOther")}
      </button>
      <GvsSessionEditors
        session={session}
        packageDir={packageDir}
        paramIndex={groups.param}
        motionIndex={groups.motion}
        motionRelative={motionMember?.path ?? null}
        otherIndex={otherIndex}
        feature={feature}
        onError={reportError}
        onWrote={() => {
          void afterWrite().catch((reason: unknown) => setError(errorText(reason)));
        }}
      />
    </section>
  );
}
