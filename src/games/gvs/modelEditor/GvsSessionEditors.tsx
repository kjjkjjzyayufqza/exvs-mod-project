/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";

import { pickPath } from "@/lib/dialogPathMemory";
import type { TypedFieldValue, TypedParamFile } from "@/page/TestEditor/components/param-editor/typedParamTypes";
import { baseName, joinPath } from "../../ps4-common/format";
import { gvsApi } from "../api";
import { cellText, parseCell } from "../editors/tableModel";
import type { GvsOtherFeature, GvsParamTable, GvsTableView } from "../types";
import { BASE_MAX_DURABILITY, CARD_IMAGE_ARCHIVES, SYSTEM_SOUND_BANKS, UNIT_COST_VALUE } from "./knownHashes";
import type { GvsUnitModelSession } from "./session";

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

interface TypedSession {
  path: string;
  kind: string;
  data: TypedParamFile;
  dirty: boolean;
}

function hex(value: number): string {
  return `0x${(value >>> 0).toString(16).toUpperCase().padStart(8, "0")}`;
}

/** Param, motion file, MSC, cost, and read-only locate actions. No workspace store. */
export function GvsSessionEditors({
  session,
  packageDir,
  paramIndex,
  motionIndex,
  motionRelative,
  otherIndex,
  feature,
  onError,
  onWrote,
}: {
  session: GvsUnitModelSession;
  packageDir: string;
  paramIndex: number | null;
  motionIndex: number | null;
  motionRelative: string | null;
  otherIndex: number | null;
  feature: GvsOtherFeature | null;
  onError: (message: string) => void;
  onWrote: () => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const [table, setTable] = useState<GvsParamTable | null>(null);
  const [typed, setTyped] = useState<TypedSession | null>(null);
  const [cost, setCost] = useState<GvsTableView | null>(null);
  const [costText, setCostText] = useState("");
  const [durabilityText, setDurabilityText] = useState("");
  const [motionSource, setMotionSource] = useState("");
  const [mscSource, setMscSource] = useState("");
  const [mscCount, setMscCount] = useState<number | null>(null);
  const [located, setLocated] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (paramIndex === null) {
      setTable(null);
      setTyped(null);
      return undefined;
    }
    let cancelled = false;
    setTable(null);
    setTyped(null);
    const load = async () => {
      const tables = await gvsApi.paramTables(packageDir);
      if (!Array.isArray(tables)) throw new Error(t("modelEditor.paramTablesMissing"));
      const match = tables.find((item) => item.index === paramIndex);
      if (!match) throw new Error(t("modelEditor.paramTableMissing"));
      const data = await invoke<TypedParamFile>("parse_typed_param_file", { path: match.path, paramType: match.kind });
      if (!data?.entries?.length) throw new Error(t("modelEditor.typedParamMissing"));
      if (cancelled) return;
      setTable(match);
      setTyped({ path: match.path, kind: match.kind, data, dirty: false });
    };
    void load().catch((reason: unknown) => {
      if (!cancelled) onError(errorText(reason));
    });
    return () => {
      cancelled = true;
    };
  }, [onError, packageDir, paramIndex, t]);

  useEffect(() => {
    if (!table || table.kind !== "characterparam") {
      setCost(null);
      return undefined;
    }
    let cancelled = false;
    const load = async () => {
      const view = await gvsApi.tableRead(table.path, null, session.sourceRoot);
      if (!view?.document?.rows?.length) throw new Error(t("modelEditor.costMissing"));
      const columns = view.document.columns;
      const costIndex = columns.findIndex((column) => column.hash === UNIT_COST_VALUE);
      const durabilityIndex = columns.findIndex((column) => column.hash === BASE_MAX_DURABILITY);
      if (costIndex < 0 || durabilityIndex < 0) throw new Error(t("modelEditor.costMissing"));
      if (cancelled) return;
      setCost(view);
      setCostText(cellText(view.document.rows[0].cells[costIndex]));
      setDurabilityText(cellText(view.document.rows[0].cells[durabilityIndex]));
    };
    void load().catch((reason: unknown) => {
      if (!cancelled) onError(errorText(reason));
    });
    return () => {
      cancelled = true;
    };
  }, [onError, session.sourceRoot, t, table]);

  const mscPath = feature?.role === "msc" ? joinPath(packageDir, feature.path) : null;
  useEffect(() => {
    if (!mscPath) {
      setMscCount(null);
      return undefined;
    }
    let cancelled = false;
    void gvsApi.inspectMsc(mscPath).then(
      (report) => {
        if (cancelled) return;
        if (!report || typeof report.entryCount !== "number") {
          onError(t("modelEditor.mscMissing"));
          return;
        }
        setMscCount(report.entryCount);
      },
      (reason: unknown) => {
        if (!cancelled) onError(errorText(reason));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [mscPath, onError, t]);

  async function run(action: () => Promise<void>, wrote: boolean) {
    setBusy(true);
    try {
      await action();
      if (wrote) onWrote();
    } catch (reason) {
      onError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  function updateCell(key: string, text: string) {
    if (!typed) return;
    const current = typed.data.entries[0]?.[key];
    let value: TypedFieldValue;
    if (typeof current === "number") {
      const numeric = Number(text);
      if (!Number.isFinite(numeric)) {
        onError(t("modelEditor.paramCellNumber"));
        return;
      }
      value = numeric;
    } else if (typeof current === "string") {
      value = text;
    } else {
      onError(t("modelEditor.paramCellNumber"));
      return;
    }
    const entries = typed.data.entries.map((entry, index) => (index === 0 ? { ...entry, [key]: value } : entry));
    setTyped({ ...typed, dirty: true, data: { ...typed.data, entries } });
  }

  async function saveTyped() {
    if (!typed) throw new Error(t("modelEditor.typedParamMissing"));
    await invoke("build_typed_param_file", { dataJson: typed.data, outputPath: typed.path, paramType: typed.kind });
    setTyped({ ...typed, dirty: false });
  }

  async function saveCost() {
    if (!cost || !table) throw new Error(t("modelEditor.costMissing"));
    const columns = cost.document.columns;
    const costIndex = columns.findIndex((column) => column.hash === UNIT_COST_VALUE);
    const durabilityIndex = columns.findIndex((column) => column.hash === BASE_MAX_DURABILITY);
    if (costIndex < 0 || durabilityIndex < 0) throw new Error(t("modelEditor.costMissing"));
    const rows = cost.document.rows.map((row, index) => {
      if (index !== 0) return row;
      const cells = [...row.cells];
      cells[costIndex] = parseCell(columns[costIndex].kind, costText);
      cells[durabilityIndex] = parseCell(columns[durabilityIndex].kind, durabilityText);
      return { ...row, cells };
    });
    const written = await gvsApi.tableWrite(table.path, null, { ...cost.document, rows }, session.sourceRoot);
    if (!written?.document) throw new Error(t("modelEditor.costMissing"));
    setCost(written);
  }

  async function replaceMotion(source: string) {
    if (motionIndex === null) throw new Error(t("modelEditor.selectFile"));
    if (!source.trim()) throw new Error(t("modelEditor.selectFile"));
    await gvsApi.replaceFile(packageDir, motionIndex, source);
  }

  async function browseMotion() {
    if (motionIndex === null) throw new Error(t("modelEditor.selectFile"));
    const picked = await pickPath({ key: "gvs.modelEditor.replaceMotion", kind: "file", title: t("modelEditor.replaceMotion") });
    if (!picked) return;
    setMotionSource(picked);
    await replaceMotion(picked);
  }

  async function exportMotion() {
    if (!motionRelative) throw new Error(t("modelEditor.selectFile"));
    const source = joinPath(packageDir, motionRelative);
    const output = await pickPath({
      key: "gvs.modelEditor.exportMotion",
      kind: "save",
      title: t("modelEditor.exportMotion"),
      defaultFileName: baseName(motionRelative),
    });
    if (!output) return;
    const fs = await import("@tauri-apps/plugin-fs");
    if (typeof fs.copyFile !== "function") throw new Error(t("modelEditor.exportUnavailable"));
    await fs.copyFile(source, output);
  }

  async function replaceMsc() {
    if (otherIndex === null || !mscSource.trim()) throw new Error(t("modelEditor.selectFile"));
    await gvsApi.replaceFile(packageDir, otherIndex, mscSource);
  }

  async function showArchives(hashes: readonly number[], includeUnit: string | null) {
    const locatedRows = await gvsApi.locate(session.workspaceRoot, session.sourceRoot, [...hashes]);
    if (!Array.isArray(locatedRows) || locatedRows.length === 0) throw new Error(t("modelEditor.locateMissing"));
    const lines: string[] = [];
    if (includeUnit) {
      const view = await gvsApi.packageView(includeUnit);
      if (!view?.members) throw new Error(t("modelEditor.packageViewMissing"));
      lines.push(`${includeUnit} ${view.members.length}`);
    }
    for (const row of locatedRows) {
      const dir = row.packages[0];
      if (!dir) {
        lines.push(`${hex(row.hash)} ${t("modelEditor.notExtracted")}`);
        continue;
      }
      const view = await gvsApi.packageView(dir);
      if (!view?.members) throw new Error(t("modelEditor.packageViewMissing"));
      lines.push(`${hex(row.hash)} ${dir} ${view.members.length}`);
    }
    setLocated(lines);
  }

  const entry = typed?.data.entries[0];
  const cellKeys = entry ? Object.keys(entry) : [];

  return (
    <div data-testid="gvs-member-editors">
      <p data-testid="gvs-cost-hashes">
        {t("modelEditor.unitCost")} {t("modelEditor.baseDurability")}
      </p>
      {table ? <p data-testid="gvs-param-path">{table.path}</p> : null}
      {cellKeys.map((key) => (
        <label key={key}>
          {t("modelEditor.typedParamCell", { name: key })}
          <input
            aria-label={t("modelEditor.typedParamCell", { name: key })}
            value={entry ? cellText(entry[key] as number | string) : ""}
            onChange={(event) => updateCell(key, event.target.value)}
          />
        </label>
      ))}
      <button type="button" data-testid="gvs-save-typed-param" disabled={busy || !typed?.dirty} onClick={() => void run(saveTyped, true)}>
        {t("modelEditor.saveTypedParam")}
      </button>
      {cost ? (
        <div>
          <label>
            {t("modelEditor.unitCost")}
            <input aria-label={t("modelEditor.unitCost")} value={costText} onChange={(event) => setCostText(event.target.value)} />
          </label>
          <label>
            {t("modelEditor.baseDurability")}
            <input aria-label={t("modelEditor.baseDurability")} value={durabilityText} onChange={(event) => setDurabilityText(event.target.value)} />
          </label>
          <button type="button" data-testid="gvs-save-cost" disabled={busy} onClick={() => void run(saveCost, true)}>
            {t("modelEditor.saveCost")}
          </button>
        </div>
      ) : null}
      <label>
        {t("modelEditor.motionPath")}
        <input aria-label={t("modelEditor.motionPath")} value={motionSource} onChange={(event) => setMotionSource(event.target.value)} />
      </label>
      <button type="button" data-testid="gvs-browse-motion" disabled={busy || motionIndex === null} onClick={() => void run(browseMotion, true)}>
        {t("modelEditor.browse")}
      </button>
      <button
        type="button"
        data-testid="gvs-replace-motion"
        disabled={busy || motionIndex === null || !motionSource.trim()}
        onClick={() => void run(() => replaceMotion(motionSource), true)}
      >
        {t("modelEditor.replaceMotion")}
      </button>
      <button type="button" data-testid="gvs-export-motion" disabled={busy || !motionRelative} onClick={() => void run(exportMotion, false)}>
        {t("modelEditor.exportMotion")}
      </button>
      {mscCount !== null ? <p data-testid="gvs-msc-entries">{t("modelEditor.mscEntries", { count: mscCount })}</p> : null}
      <label>
        {t("modelEditor.mscPath")}
        <input aria-label={t("modelEditor.mscPath")} value={mscSource} onChange={(event) => setMscSource(event.target.value)} />
      </label>
      <button type="button" data-testid="gvs-replace-msc" disabled={busy || otherIndex === null || !mscSource.trim()} onClick={() => void run(replaceMsc, true)}>
        {t("modelEditor.replaceMsc")}
      </button>
      <button
        type="button"
        data-testid="gvs-show-effect"
        disabled={busy}
        onClick={() => void run(() => showArchives([session.effect.hash], session.effect.packages[0] ?? null), false)}
      >
        {t("modelEditor.showEffect")}
      </button>
      <button
        type="button"
        data-testid="gvs-show-sound-banks"
        disabled={busy}
        onClick={() => void run(() => showArchives([session.sound.hash, ...SYSTEM_SOUND_BANKS], session.sound.packages[0] ?? null), false)}
      >
        {t("modelEditor.showSoundBanks")}
      </button>
      <button type="button" data-testid="gvs-show-card-icons" disabled={busy} onClick={() => void run(() => showArchives(CARD_IMAGE_ARCHIVES, null), false)}>
        {t("modelEditor.showCardIcons")}
      </button>
      {located ? (
        <ul data-testid="gvs-locate-result">
          {located.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
