/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { pickPath } from "@/lib/dialogPathMemory";
import { gvsApi } from "../api";
import { GVS_KINDS, gvsShort } from "../kinds";
import { defaultExpanded, flattenTree, targetFolder, type TreeRow } from "../tree";
import type { GvsKind } from "../types";
import type { ArchiveViewState } from "./useArchiveView";

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function RootNote({ state }: { state: ArchiveViewState }) {
  const { t } = useTranslation("gvs-workspace");
  if (state.error) return <p role="alert">{state.error}</p>;
  if (state.missing) return <p role="alert">{t("modelEditor.packageViewMissing")}</p>;
  if (!state.view) return <p>{t("modelEditor.packageChecking")}</p>;
  return null;
}

/** Effect and sound: member list and selection. No write controls. */
function ReadOnlyRoot({
  role,
  label,
  state,
  selected,
  onSelect,
}: {
  role: "effect" | "sound";
  label: string;
  state: ArchiveViewState;
  selected: number | null;
  onSelect: (index: number) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const members = state.view?.members ?? [];
  return (
    <section data-testid={`gvs-root-${role}`} aria-label={label}>
      <h2>{label}</h2>
      <p>{t("modelEditor.readOnly")}</p>
      <RootNote state={state} />
      <div role="tree">
        {members.map((member) => (
          <button
            key={member.index}
            type="button"
            role="treeitem"
            aria-selected={selected === member.index}
            data-testid={`gvs-member-${role}-${member.index}`}
            onClick={() => onSelect(member.index)}
          >
            {member.path}
          </button>
        ))}
      </div>
    </section>
  );
}

function CharaRoot({
  dir,
  state,
  selected,
  onSelect,
  onMutated,
  onError,
}: {
  dir: string;
  state: ArchiveViewState;
  selected: number | null;
  onSelect: (index: number) => void;
  onMutated: () => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const view = state.view;
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<GvsKind | "all">("all");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [expandedFor, setExpandedFor] = useState<string | null>(null);
  const [nodePath, setNodePath] = useState<number[] | null>(null);
  const [fileIndex, setFileIndex] = useState<number | null>(null);
  const [fileSource, setFileSource] = useState("");
  const [folderName, setFolderName] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (view && expandedFor !== view.dir) {
      setExpanded(defaultExpanded(view.manifest.root));
      setExpandedFor(view.dir);
    }
  }, [expandedFor, view]);

  const rows = useMemo(
    () => (view ? flattenTree(view.manifest.root, view.members, expanded, query, kind) : []),
    [expanded, kind, query, view],
  );
  const present = useMemo(() => new Set((view?.members ?? []).map((member) => member.kind)), [view]);

  function toggle(key: string) {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function pick(row: TreeRow) {
    setNodePath(row.nodePath);
    setFileIndex(row.file);
    if (row.file !== null) onSelect(row.file);
  }

  async function run(action: () => Promise<void>) {
    setBusy(true);
    try {
      await action();
      onMutated();
    } catch (reason) {
      onError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  function parentPath(): number[] {
    if (!view) return [];
    return targetFolder(view.manifest.root, nodePath ?? undefined);
  }

  async function addFile() {
    const file = await pickPath({ key: "gvs.modelEditor.addFile", kind: "file", title: t("modelEditor.addFile") });
    if (!file) return;
    await gvsApi.addFile(dir, parentPath(), file);
  }

  async function addFolder() {
    const name = folderName.trim();
    if (!name) throw new Error(t("modelEditor.folderNameRequired"));
    await gvsApi.addFolder(dir, parentPath(), name);
    setFolderName("");
  }

  async function removeNode() {
    if (!nodePath || nodePath.length === 0) throw new Error(t("modelEditor.selectNode"));
    await gvsApi.removeNode(dir, nodePath);
    setNodePath(null);
    setFileIndex(null);
  }

  async function replaceSelected(source: string) {
    if (fileIndex === null) throw new Error(t("modelEditor.selectFile"));
    if (!source.trim()) throw new Error(t("modelEditor.selectFile"));
    await gvsApi.replaceFile(dir, fileIndex, source);
  }

  async function browseReplace() {
    if (fileIndex === null) throw new Error(t("modelEditor.selectFile"));
    const picked = await pickPath({ key: "gvs.modelEditor.replaceFile", kind: "file", title: t("modelEditor.replaceFile") });
    if (!picked) return;
    setFileSource(picked);
    await replaceSelected(picked);
  }

  return (
    <section data-testid="gvs-root-chara" aria-label={t("modelEditor.rootChara")}>
      <h2>{t("modelEditor.rootChara")}</h2>
      <RootNote state={state} />
      <label>
        {t("modelEditor.search")}
        <input aria-label={t("modelEditor.search")} value={query} onChange={(event) => setQuery(event.target.value)} />
      </label>
      <label>
        {t("modelEditor.kindFilter")}
        <select aria-label={t("modelEditor.kindFilter")} value={kind} onChange={(event) => setKind(event.target.value as GvsKind | "all")}>
          <option value="all">{t("modelEditor.kindAll")}</option>
          {GVS_KINDS.filter((item) => present.has(item)).map((item) => (
            <option key={item} value={item}>
              {gvsShort(item)}
            </option>
          ))}
        </select>
      </label>
      <div role="tree">
        {rows.map((row) => (
          <div key={row.key} style={{ paddingLeft: row.depth * 12 }}>
            {row.folder ? (
              <button
                type="button"
                aria-expanded={expanded.has(row.key)}
                aria-label={expanded.has(row.key) ? t("modelEditor.collapse", { name: row.name }) : t("modelEditor.expand", { name: row.name })}
                onClick={() => toggle(row.key)}
              >
                {expanded.has(row.key) ? "-" : "+"}
              </button>
            ) : null}
            <button
              type="button"
              role="treeitem"
              aria-selected={row.file !== null && selected === row.file}
              data-testid={row.file === null ? undefined : `gvs-member-chara-${row.file}`}
              title={row.member?.path ?? row.name}
              onClick={() => pick(row)}
            >
              {row.name}
            </button>
          </div>
        ))}
      </div>
      <label>
        {t("modelEditor.folderName")}
        <input aria-label={t("modelEditor.folderName")} value={folderName} onChange={(event) => setFolderName(event.target.value)} />
      </label>
      <button type="button" data-testid="gvs-add-folder" disabled={busy || !view} onClick={() => void run(addFolder)}>
        {t("modelEditor.addFolder")}
      </button>
      <button type="button" data-testid="gvs-add-file" disabled={busy || !view} onClick={() => void run(addFile)}>
        {t("modelEditor.addFile")}
      </button>
      <button type="button" data-testid="gvs-remove-node" disabled={busy || !nodePath?.length} onClick={() => void run(removeNode)}>
        {t("modelEditor.removeNode")}
      </button>
      <label>
        {t("modelEditor.replaceFile")}
        <input aria-label={t("modelEditor.replaceFile")} value={fileSource} onChange={(event) => setFileSource(event.target.value)} />
      </label>
      <button type="button" data-testid="gvs-browse-replace" disabled={busy || fileIndex === null} onClick={() => void run(browseReplace)}>
        {t("modelEditor.browse")}
      </button>
      <button
        type="button"
        data-testid="gvs-replace-file"
        disabled={busy || fileIndex === null || !fileSource.trim()}
        onClick={() => void run(() => replaceSelected(fileSource))}
      >
        {t("modelEditor.replaceFile")}
      </button>
    </section>
  );
}

export function GvsSessionTree({
  charaDir,
  chara,
  effect,
  sound,
  selectedChara,
  selectedEffect,
  selectedSound,
  onSelectChara,
  onSelectEffect,
  onSelectSound,
  onMutated,
  onError,
}: {
  charaDir: string;
  chara: ArchiveViewState;
  effect: ArchiveViewState;
  sound: ArchiveViewState;
  selectedChara: number | null;
  selectedEffect: number | null;
  selectedSound: number | null;
  onSelectChara: (index: number) => void;
  onSelectEffect: (index: number) => void;
  onSelectSound: (index: number) => void;
  onMutated: () => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  return (
    <div>
      <CharaRoot dir={charaDir} state={chara} selected={selectedChara} onSelect={onSelectChara} onMutated={onMutated} onError={onError} />
      <ReadOnlyRoot role="effect" label={t("modelEditor.rootEffect")} state={effect} selected={selectedEffect} onSelect={onSelectEffect} />
      <ReadOnlyRoot role="sound" label={t("modelEditor.rootSound")} state={sound} selected={selectedSound} onSelect={onSelectSound} />
    </div>
  );
}
