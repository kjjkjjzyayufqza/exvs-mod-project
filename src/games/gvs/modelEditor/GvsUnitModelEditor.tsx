/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { gvsApi } from "../api";
import "../i18n";
import type { GvsFeatureRole, GvsModelBundleView, GvsUnitEntry } from "../types";
import { gvsSessionFromUnit, gvsWritePackage, type GvsArchiveRef, type GvsUnitModelSession } from "./session";

/** `content::CHARACTER_ID_TABLE` — `800etcetera/characteridtable`. */
const CHARACTER_ID_TABLE = 0x036b9e67;
const CHARACTER_ID_TABLE_MISSING =
  "extract the Character ID table (800etcetera/characteridtable) to resolve units";

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function isCharacterIdTableMissing(reason: unknown): boolean {
  return errorText(reason).includes(CHARACTER_ID_TABLE_MISSING);
}

function filledSource(source: string | null): string | null {
  const text = source?.trim() ?? "";
  return text.length > 0 ? text : null;
}

/** `units()` cannot run until the character-id package exists. Extract it once, then retry. */
async function loadUnitsResolvingIdTable(workspace: string, sourceRoot: string): Promise<GvsUnitEntry[]> {
  try {
    return await gvsApi.units(workspace, sourceRoot);
  } catch (reason) {
    if (!isCharacterIdTableMissing(reason)) throw reason;
    const located = await gvsApi.locate(workspace, sourceRoot, [CHARACTER_ID_TABLE]);
    const source = filledSource(located[0]?.source ?? null);
    if (!source) throw reason;
    await gvsApi.extract(source, workspace, false);
    return await gvsApi.units(workspace, sourceRoot);
  }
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

export function GvsCharacterPicker({
  open,
  onOpen,
  onClose,
}: {
  open: boolean;
  onOpen: (session: GvsUnitModelSession) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const [sourceRoot, setSourceRoot] = useState("");
  const [workspace, setWorkspace] = useState("");
  const [units, setUnits] = useState<GvsUnitEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function loadUnits() {
    setError(null);
    setBusy(true);
    try {
      setUnits(await loadUnitsResolvingIdTable(workspace, sourceRoot));
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  async function openUnit(unit: GvsUnitEntry) {
    setError(null);
    const archives = [unit.chara, unit.effect, unit.sound];
    const missing = archives.filter((archive) => archive.packages.length === 0);
    if (missing.length === 0) {
      try {
        onOpen(gvsSessionFromUnit(unit, workspace, sourceRoot));
      } catch (reason) {
        setError(errorText(reason));
      }
      return;
    }
    const sources: string[] = [];
    for (const archive of missing) {
      const source = filledSource(archive.source);
      if (!source) {
        setError(t("modelEditor.missingSource", { name: archive.hashName }));
        return;
      }
      sources.push(source);
    }
    setBusy(true);
    let extractError: string | null = null;
    try {
      for (const source of sources) {
        await gvsApi.extract(source, workspace, false);
      }
    } catch (reason) {
      extractError = errorText(reason);
    }
    try {
      const reloaded = await gvsApi.units(workspace, sourceRoot);
      setUnits(reloaded);
      if (extractError) {
        setError(extractError);
        return;
      }
      const next = reloaded.find((entry) => entry.unitId === unit.unitId);
      if (!next) {
        setError(t("modelEditor.unitMissingAfterExtract", { id: unit.unitId }));
        return;
      }
      onOpen(gvsSessionFromUnit(next, workspace, sourceRoot));
    } catch (reason) {
      const reloadError = errorText(reason);
      setError(extractError ? `${extractError}\n${reloadError}` : reloadError);
    } finally {
      setBusy(false);
    }
  }

  if (!open) return null;
  return (
    <div role="dialog" aria-label={t("modelEditor.open")}>
      <label>
        {t("modelEditor.gameFolderLabel")}
        <input
          aria-label={t("modelEditor.gameFolderLabel")}
          value={sourceRoot}
          onChange={(event) => setSourceRoot(event.target.value)}
        />
      </label>
      <label>
        {t("modelEditor.workspaceLabel")}
        <input
          aria-label={t("modelEditor.workspaceLabel")}
          value={workspace}
          onChange={(event) => setWorkspace(event.target.value)}
        />
      </label>
      <button type="button" onClick={() => void loadUnits()} disabled={busy}>
        {t("modelEditor.loadUnits")}
      </button>
      <ul>
        {units.map((unit) => {
          const needsExtract = [unit.chara, unit.effect, unit.sound].some((archive) => archive.packages.length === 0);
          const label = needsExtract
            ? t("modelEditor.extractUnit", { id: unit.unitId })
            : t("modelEditor.unit", { id: unit.unitId });
          return (
            <li key={unit.unitId}>
              <button type="button" disabled={busy} onClick={() => void openUnit(unit)}>
                {label} {unit.chara.hashName} {unit.effect.hashName} {unit.sound.hashName}
              </button>
            </li>
          );
        })}
      </ul>
      {error ? <p role="alert">{error}</p> : null}
      <button type="button" onClick={onClose}>
        {t("modelEditor.back")}
      </button>
    </div>
  );
}

export function GvsUnitModelEditor({
  session,
  onClose,
}: {
  session: GvsUnitModelSession;
  onClose: () => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const packageDir = gvsWritePackage(session);
  const [view, setView] = useState<GvsModelBundleView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [source, setSource] = useState("");
  const [otherSource, setOtherSource] = useState("");
  const [otherIndex, setOtherIndex] = useState<number | null>(null);
  const [paramValue, setParamValue] = useState("");
  const [frame, setFrame] = useState("");
  const [reextracting, setReextracting] = useState(false);

  function seedFromBundle(next: GvsModelBundleView) {
    const field = next.bundle.members.find((member) => member.group === "param")?.paramField;
    if (field && typeof field.value === "number") setParamValue(String(field.value));
    const clip = next.bundle.members.find((member) => member.group === "motion");
    if (typeof clip?.motionFrame === "number") setFrame(String(clip.motionFrame));
  }

  useEffect(() => {
    let cancelled = false;
    setError(null);
    void gvsApi.modelBundle(packageDir).then(
      (next) => {
        if (cancelled) return;
        setView(next);
        seedFromBundle(next);
      },
      (reason: unknown) => {
        if (!cancelled) setError(String(reason));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [packageDir]);

  const model = view?.bundle.members.find((member) => member.group === "model");
  const param = view?.bundle.members.find((member) => member.group === "param" && member.paramField);
  const motion = view?.bundle.members.find((member) => member.group === "motion");

  async function reload() {
    const next = await gvsApi.modelBundle(gvsWritePackage(session));
    setView(next);
    seedFromBundle(next);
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
      await reload();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setReextracting(false);
    }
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
      </header>
      <ul>
        <ArchiveRow role="chara" label={t("modelEditor.chara")} archive={session.chara} saved />
        <ArchiveRow role="effect" label={t("modelEditor.effect")} archive={session.effect} saved={false} />
        <ArchiveRow role="sound" label={t("modelEditor.sound")} archive={session.sound} saved={false} />
      </ul>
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
      {error ? <p role="alert">{error}</p> : null}
      <label>
        {t("modelEditor.replaceModel")}
        <input aria-label={t("modelEditor.replaceModel")} value={source} onChange={(event) => setSource(event.target.value)} />
      </label>
      <button
        type="button"
        data-testid="gvs-replace-model"
        disabled={!model || !source}
        onClick={() => {
          if (!model) return;
          const target = gvsWritePackage(session);
          void gvsApi.modelBundleReplaceModel(target, model.index, source).then(reload, (reason: unknown) => setError(String(reason)));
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
        disabled={!param?.paramField}
        onClick={() => {
          if (!param?.paramField) return;
          const target = gvsWritePackage(session);
          const value = Number(paramValue);
          if (!Number.isFinite(value)) {
            setError("Param field must be a number");
            return;
          }
          void gvsApi
            .modelBundleSaveParam(target, param.index, param.paramField.rowId, param.paramField.column, value)
            .then(reload, (reason: unknown) => setError(String(reason)));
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
        disabled={!motion}
        onClick={() => {
          if (!motion) return;
          const target = gvsWritePackage(session);
          const finalFrame = Number(frame);
          if (!Number.isFinite(finalFrame)) {
            setError("Motion frame must be a number");
            return;
          }
          void gvsApi
            .modelBundleWriteMotion(target, motion.index, finalFrame)
            .then(reload, (reason: unknown) => setError(String(reason)));
        }}
      >
        {t("modelEditor.writeMotion")}
      </button>
      <h2>{t("modelEditor.other")}</h2>
      <ul data-testid="gvs-other">
        {(view?.features ?? []).map((feature) => (
          <li key={feature.index}>
            <button type="button" onClick={() => setOtherIndex(feature.index)}>
              {t(`modelEditor.roles.${feature.role as GvsFeatureRole}`)} {feature.path} {feature.summary}
            </button>
          </li>
        ))}
      </ul>
      <label>
        {t("modelEditor.replaceOther")}
        <input
          aria-label={t("modelEditor.replaceOther")}
          value={otherSource}
          onChange={(event) => setOtherSource(event.target.value)}
        />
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
            .then(reload, (reason: unknown) => setError(String(reason)));
        }}
      >
        {t("modelEditor.replaceOther")}
      </button>
    </section>
  );
}
