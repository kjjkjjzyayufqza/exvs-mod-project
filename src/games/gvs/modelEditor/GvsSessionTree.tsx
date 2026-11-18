/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useDeferredValue, useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { defaultRangeExtractor, useVirtualizer } from "@tanstack/react-virtual";
import { useTranslation } from "react-i18next";
import { confirm } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { exists } from "@tauri-apps/plugin-fs";
import { ArrowDown, ArrowUp, ClipboardCopy, ExternalLink, FileBox, FilePlus, Folder, FolderOpen, FolderPlus, Image, Loader2, MoreHorizontal, Move, Pencil, Search, Trash2 } from "lucide-react";

import { EditorContextMenuContent, EditorContextMenuItem, editorContextMenuIconClassName as menuIcon } from "@/components/editor/EditorContextMenu";
import { ContextMenu, ContextMenuSeparator, ContextMenuTrigger } from "@/components/ui/context-menu";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { UnitModelResourceTreeLabel, unitModelResourceTreeRowClassName } from "@/components/unit-model-editor/UnitModelResourceTreeRow";
import { pickPath } from "@/lib/dialogPathMemory";
import { joinPath, baseName, parentDir } from "../../ps4-common/format";
import { gvsApi } from "../api";
import { GVS_KINDS, gvsShort } from "../kinds";
import { defaultExpanded, flattenTree, listFolders, nodeAt, pathKey, targetFolder, type TreeRow } from "../tree";
import { filterGvsResourceRows, type GvsHierarchyCategory } from "./unitModelResources";
import type { GvsMemberGroup } from "../types";
import type { GvsKind, GvsNode } from "../types";
import type { ArchiveViewState } from "./useArchiveView";
import type { GvsSessionTreeMutationApi } from "./gvsUnitModelTreeApi";

const ROW_HEIGHT = 28;
type ArchiveRole = "chara" | "effect" | "sound";
type TreeDialog = { action: "addFolder" | "renameNode" | "moveNode"; row: TreeRow | null };

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function findMemberPath(root: GvsNode, index: number, path: number[] = []): number[] | null {
  if (root.node === "item") return root.file === index ? path : null;
  for (let child = 0; child < root.children.length; child++) {
    const found = findMemberPath(root.children[child], index, [...path, child]);
    if (found) return found;
  }
  return null;
}

function ArchiveRoot({
  role, dir, label, state, selected, onSelect, onMutated, onError, disabled = false,
  beforeMutate, onBusyChange, resourceCategory, resourceGroups, mutationApi,
}: {
  resourceCategory?: GvsHierarchyCategory;
  resourceGroups?: ReadonlyMap<number, GvsMemberGroup>;
  mutationApi?: GvsSessionTreeMutationApi;
  role: ArchiveRole;
  dir: string;
  label: string;
  state: ArchiveViewState;
  selected: number | null;
  onSelect: (index: number) => Promise<boolean>;
  disabled?: boolean;
  beforeMutate?: () => Promise<boolean>;
  onBusyChange?: (busy: boolean) => void;
  onMutated: () => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: treeText } = useTranslation("unit-source-tree");
  const { t: uiText } = useTranslation("ui-a");
  const view = state.view?.dir === dir ? state.view : null;
  const writable = role === "chara";
  const mutations = mutationApi ?? gvsApi;
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [kind, setKind] = useState<GvsKind | "all">("all");
  const [expanded, setExpanded] = useState<Set<string>>(() => view ? defaultExpanded(view.manifest.root) : new Set());
  const [focusedKey, setFocusedKey] = useState<string | null>(null);
  const [treeFocused, setTreeFocused] = useState(false);
  const [dialog, setDialog] = useState<TreeDialog | null>(null);
  const [name, setName] = useState("");
  const [destination, setDestination] = useState("");
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const pickingRef = useRef(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const rowRefs = useRef(new Map<string, HTMLDivElement>());
  const treeId = useId();
  const initializedDir = useRef(view ? dir : null);

  useEffect(() => { onBusyChange?.(busy); }, [busy, onBusyChange]);
  useEffect(() => () => { onBusyChange?.(false); }, [onBusyChange]);
  useEffect(() => {
    setExpanded(view ? defaultExpanded(view.manifest.root) : new Set());
    setFocusedKey(null); setDialog(null); setQuery(""); setKind("all");
    // The adapter is remounted for another package; revision reloads keep disclosure state.
  }, [dir]);
  useEffect(() => {
    if (!view || initializedDir.current === dir) return;
    initializedDir.current = dir;
    setExpanded(defaultExpanded(view.manifest.root));
  }, [dir, view]);
  useEffect(() => { setDialog(null); }, [view]);
  useEffect(() => {
    if (!view || selected === null) return;
    const path = findMemberPath(view.manifest.root, selected);
    if (!path) return;
    setFocusedKey(pathKey(path));
    setExpanded((previous) => {
      const next = new Set(previous);
      for (let length = 1; length < path.length; length++) next.add(pathKey(path.slice(0, length)));
      return next;
    });
  }, [selected, view]);

  const rows = useMemo(() => !view ? [] : resourceCategory && resourceGroups ? filterGvsResourceRows(view, resourceCategory, deferredQuery, kind, expanded, resourceGroups) : flattenTree(view.manifest.root, view.members, expanded, deferredQuery, kind), [view, expanded, deferredQuery, kind, resourceCategory, resourceGroups]);
  const folders = useMemo(() => view ? listFolders(view.manifest.root) : [], [view]);
  const folderLabels = useMemo(() => new Map(folders.map((folder) => [pathKey(folder.nodePath), folder.label])), [folders]);
  const present = useMemo(() => new Set(view?.members.map((member) => member.kind)), [view]);
  const selectedIndex = rows.findIndex((row) => row.file !== null && row.file === selected);
  const focusedIndex = Math.max(0, focusedKey === null ? selectedIndex : rows.findIndex((row) => row.key === focusedKey));
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    getItemKey: (index) => rows[index].key,
    overscan: 8,
    initialRect: { height: 420, width: 280 },
    rangeExtractor: (range) => [...new Set([...defaultRangeExtractor(range), focusedIndex])].filter((index) => index < rows.length).sort((a, b) => a - b),
  });

  function toggle(key: string) {
    setExpanded((previous) => {
      const next = new Set(previous);
      if (next.has(key)) next.delete(key); else next.add(key);
      return next;
    });
  }
  function focusRow(index: number) {
    if (!rows[index]) return;
    setFocusedKey(rows[index].key);
    virtualizer.scrollToIndex(index, { align: "auto" });
  }
  async function pick(row: TreeRow) {
    if (disabled || busyRef.current || pickingRef.current) return;
    if (row.folder) { setFocusedKey(row.key); toggle(row.key); return; }
    if (row.file === null) return;
    pickingRef.current = true;
    try { if (await onSelect(row.file)) setFocusedKey(row.key); }
    catch (reason) { onError(errorText(reason)); }
    finally { pickingRef.current = false; }
  }
  async function run(action: () => Promise<boolean | void>) {
    if (!writable || disabled || busyRef.current || !view) return;
    busyRef.current = true; setBusy(true);
    try {
      if (beforeMutate && !(await beforeMutate())) return;
      if (await action() !== false) { onMutated(); setDialog(null); }
    } catch (reason) { onError(errorText(reason)); if (mutationApi) state.reload(); }
    finally { busyRef.current = false; setBusy(false); }
  }
  function absolute(row: TreeRow | null): string {
    return row ? joinPath(dir, row.member?.path ?? folderLabels.get(row.key) ?? row.name) : dir;
  }
  async function reveal(row: TreeRow | null) {
    let path = absolute(row);
    // Archive folders can be logical nodes with no physical directory.
    // Keep navigation inside this package while finding an existing parent.
    while (!(await exists(path))) {
      if (path === dir) throw new Error(`${t("modelEditor.packageViewMissing")} ${dir}`);
      const parent = parentDir(path);
      path = parent.length > dir.length ? parent : dir;
    }
    await revealItemInDir(path);
  }
  function folderPath(row: TreeRow | null): number[] {
    return view ? targetFolder(view.manifest.root, row?.nodePath) : [];
  }
  function openDialog(action: TreeDialog["action"], row: TreeRow | null) {
    if (disabled || busyRef.current) return;
    setName(action === "renameNode" && row ? baseName(row.member?.path ?? row.name) : "");
    setDestination(""); setDialog({ action, row });
  }
  async function addFile(row: TreeRow | null) {
    const file = await pickPath({ key: "gvs.modelEditor.addFile", kind: "file", title: t("modelEditor.addFile") });
    if (!file) return false;
    await mutations.addFile(dir, folderPath(row), file);
  }
  async function replaceFile(row: TreeRow) {
    if (row.file === null) return false;
    const file = await pickPath({ key: "gvs.modelEditor.replaceFile", kind: "file", title: t("modelEditor.replaceFile") });
    if (!file) return false;
    await mutations.replaceFile(dir, row.file, file);
  }
  async function removeNode(row: TreeRow) {
    if (!(await confirm(t("modelEditor.removeConfirm"), { title: t("modelEditor.removeNode"), kind: "warning" }))) return false;
    await mutations.removeNode(dir, row.nodePath);
  }
  async function reorder(row: TreeRow, offset: number) {
    if (!view) return false;
    const parentPath = row.nodePath.slice(0, -1);
    const parent = nodeAt(view.manifest.root, parentPath);
    if (parent?.node !== "folder") return false;
    const position = row.nodePath[row.nodePath.length - 1]; const target = position + offset;
    if (target < 0 || target >= parent.children.length) return false;
    const order = parent.children.map((_, index) => index);
    [order[position], order[target]] = [order[target], order[position]];
    await mutations.reorderChildren(dir, parentPath, order);
  }
  async function applyDialog() {
    if (!dialog) return false;
    if (dialog.action === "moveNode") {
      if (!dialog.row) return false;
      await mutations.moveNode(dir, dialog.row.nodePath, destination ? destination.split("/").map(Number) : []);
    } else {
      const value = name.trim();
      if (!value) return false;
      if (dialog.action === "addFolder") await mutations.addFolder(dir, folderPath(dialog.row), value);
      else if (dialog.row) await mutations.renameNode(dir, dialog.row.nodePath, value);
    }
  }
  function showContext(row: TreeRow | null) {
    const element = row ? rowRefs.current.get(row.key) : scrollRef.current;
    if (!element) return;
    const bounds = element.getBoundingClientRect();
    element.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: bounds.left + 24, clientY: bounds.top + 14 }));
  }
  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (disabled || busy || !rows.length) return;
    const row = rows[focusedIndex];
    let next = focusedIndex;
    switch (event.key) {
      case "ArrowDown": next = Math.min(rows.length - 1, next + 1); break;
      case "ArrowUp": next = Math.max(0, next - 1); break;
      case "Home": next = 0; break;
      case "End": next = rows.length - 1; break;
      case "PageDown": next = Math.min(rows.length - 1, next + Math.max(1, Math.floor((scrollRef.current?.clientHeight || 280) / ROW_HEIGHT))); break;
      case "PageUp": next = Math.max(0, next - Math.max(1, Math.floor((scrollRef.current?.clientHeight || 280) / ROW_HEIGHT))); break;
      case "ArrowRight":
        if (row.folder && !expanded.has(row.key)) toggle(row.key);
        else if (row.folder && rows[next + 1]?.depth > row.depth) focusRow(next + 1);
        event.preventDefault(); return;
      case "ArrowLeft":
        if (row.folder && expanded.has(row.key)) toggle(row.key);
        else { const parent = rows.findIndex((item) => item.key === pathKey(row.nodePath.slice(0, -1))); if (parent >= 0) focusRow(parent); }
        event.preventDefault(); return;
      case "Enter": case " ": event.preventDefault(); void pick(row); return;
      case "ContextMenu": event.preventDefault(); showContext(row); return;
      case "F10": if (event.shiftKey) { event.preventDefault(); showContext(row); } return;
      case "F2": if (writable) { event.preventDefault(); openDialog("renameNode", row); } return;
      case "Delete": if (writable) { event.preventDefault(); void run(() => removeNode(row)); } return;
      default: return;
    }
    event.preventDefault(); focusRow(next);
  }

  function menu(row: TreeRow | null) {
    const locked = disabled || busy || !view;
    const parent = view && row ? nodeAt(view.manifest.root, row.nodePath.slice(0, -1)) : null;
    const position = row?.nodePath.at(-1) ?? 0;
    return <EditorContextMenuContent onCloseAutoFocus={(event) => { event.preventDefault(); scrollRef.current?.focus(); }}>
      {row?.folder ? <EditorContextMenuItem onSelect={() => toggle(row.key)}><FolderOpen className={menuIcon} />{treeText(expanded.has(row.key) ? "tree.collapse" : "tree.expand")}</EditorContextMenuItem> : null}
      {row && !row.folder ? <EditorContextMenuItem disabled={locked} onSelect={() => void pick(row)}><Pencil className={menuIcon} />{treeText("tree.edit", { kind: row.member ? gvsShort(row.member.kind) : "BIN" })}</EditorContextMenuItem> : null}
      <EditorContextMenuItem onSelect={() => { void reveal(row).catch((reason) => onError(errorText(reason))); }}><ExternalLink className={menuIcon} />{treeText("tree.reveal")}</EditorContextMenuItem>
      <EditorContextMenuItem onSelect={() => { void writeText(absolute(row)).catch((reason) => onError(errorText(reason))); }}><ClipboardCopy className={menuIcon} />{treeText("tree.copyPath")}</EditorContextMenuItem>
      {writable ? <>
        <ContextMenuSeparator />
        {row && !row.folder ? <EditorContextMenuItem disabled={locked} onSelect={() => void run(() => replaceFile(row))}><FileBox className={menuIcon} />{t("modelEditor.replaceFile")}</EditorContextMenuItem> : null}
        <EditorContextMenuItem disabled={locked} onSelect={() => void run(() => addFile(row))}><FilePlus className={menuIcon} />{t("modelEditor.addFile")}</EditorContextMenuItem>
        <EditorContextMenuItem disabled={locked} onSelect={() => openDialog("addFolder", row)}><FolderPlus className={menuIcon} />{t("modelEditor.addFolder")}</EditorContextMenuItem>
        {row ? <>
          <ContextMenuSeparator />
          <EditorContextMenuItem disabled={locked} onSelect={() => openDialog("renameNode", row)}><Pencil className={menuIcon} />{t("modelEditor.renameNode")}</EditorContextMenuItem>
          <EditorContextMenuItem disabled={locked} onSelect={() => openDialog("moveNode", row)}><Move className={menuIcon} />{t("modelEditor.moveNode")}</EditorContextMenuItem>
          <EditorContextMenuItem disabled={locked || position === 0} onSelect={() => void run(() => reorder(row, -1))}><ArrowUp className={menuIcon} />{t("modelEditor.moveUp")}</EditorContextMenuItem>
          <EditorContextMenuItem disabled={locked || parent?.node !== "folder" || position + 1 >= parent.children.length} onSelect={() => void run(() => reorder(row, 1))}><ArrowDown className={menuIcon} />{t("modelEditor.moveDown")}</EditorContextMenuItem>
          <ContextMenuSeparator />
          <EditorContextMenuItem disabled={locked} className="text-destructive focus:text-destructive" onSelect={() => void run(() => removeNode(row))}><Trash2 className={menuIcon} />{t("modelEditor.removeNode")}</EditorContextMenuItem>
        </> : null}
      </> : null}
    </EditorContextMenuContent>;
  }

  const issue = state.error || (state.missing ? t("modelEditor.packageViewMissing") : !view ? t("modelEditor.packageChecking") : null);
  return <section data-testid={`gvs-root-${role}`} aria-label={label} className="flex min-h-0 flex-1 flex-col">
    <div className="mb-1 flex h-7 shrink-0 items-center gap-1.5 text-xs text-muted-foreground" title={dir}>
      <FolderOpen className="h-3.5 w-3.5 shrink-0" aria-hidden /><h2 className="min-w-0 flex-1 truncate font-medium text-foreground">{baseName(dir) || label}</h2>
      {writable ? null : <span className="shrink-0 text-[10px]">{t("modelEditor.readOnly")}</span>}
      <span className="font-mono text-[10px]">{view?.members.length ?? 0}</span>
      {busy ? <Loader2 className="h-3 w-3 animate-spin" aria-label={t("modelEditor.packageChecking")} /> : null}
      <Button type="button" size="icon" variant="ghost" className="h-6 w-6" aria-label={treeText("tree.heading")} onClick={() => showContext(null)}><MoreHorizontal className="h-3.5 w-3.5" /></Button>
    </div>
    <div className="mb-1 flex shrink-0 items-center gap-1">
      <div className="relative min-w-0 flex-1"><Search className="absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" aria-hidden />
        <Input type="search" aria-label={t("modelEditor.search")} placeholder={t("modelEditor.search")} value={query} onChange={(event) => { setQuery(event.target.value); setFocusedKey(null); }} className="h-7 pl-7 text-xs" />
      </div>
      <select aria-label={t("modelEditor.kindFilter")} value={kind} onChange={(event) => { setKind(event.target.value as GvsKind | "all"); setFocusedKey(null); }} className="h-7 max-w-[6.5rem] rounded-md border border-input bg-transparent px-1 text-[10px] text-muted-foreground">
        <option value="all">{t("modelEditor.kindAll")}</option>
        {GVS_KINDS.filter((item) => present.has(item)).map((item) => <option key={item} value={item}>{gvsShort(item)}</option>)}
      </select>
    </div>
    {issue ? <p role={state.error || state.missing ? "alert" : "status"} className="p-2 text-xs text-muted-foreground">{issue}</p> : null}
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div ref={scrollRef} role="tree" aria-label={label} aria-busy={busy || query !== deferredQuery} aria-disabled={disabled || busy} tabIndex={0}
          aria-activedescendant={rows[focusedIndex] ? `${treeId}-${rows[focusedIndex].key}` : undefined}
          className="relative min-h-28 flex-1 overflow-auto outline-none" onKeyDown={onKeyDown} onFocus={() => setTreeFocused(true)} onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) setTreeFocused(false); }}>
          <div role="presentation" style={{ position: "relative", height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map((item) => {
              const row = rows[item.index]; const isSelected = !row.folder && row.file === selected;
              const open = expanded.has(row.key) || Boolean(resourceCategory && resourceCategory !== "all") || Boolean(deferredQuery.trim()) || kind !== "all";
              return <ContextMenu key={row.key}>
                <ContextMenuTrigger asChild>
                  <div id={`${treeId}-${row.key}`} role="treeitem" aria-label={row.name} aria-level={row.depth + 1} aria-selected={isSelected} aria-expanded={row.folder ? open : undefined}
                    ref={(element) => { if (element) rowRefs.current.set(row.key, element); else rowRefs.current.delete(row.key); }}
                    data-testid={row.file === null ? undefined : `gvs-member-${role}-${row.file}`} title={absolute(row)}
                    className={unitModelResourceTreeRowClassName(isSelected, treeFocused && item.index === focusedIndex)}
                    style={{ position: "absolute", top: 0, left: 0, right: 0, height: item.size, transform: `translateY(${item.start}px)`, paddingLeft: row.depth * 14 + 4 }}
                    onClick={() => { scrollRef.current?.focus(); void pick(row); }}
                    onContextMenu={(event) => { event.stopPropagation(); setFocusedKey(row.key); }}>
                    <UnitModelResourceTreeLabel folder={row.folder} open={open} label={row.name} selected={isSelected} icon={row.folder ? open ? FolderOpen : Folder : row.member?.kind === "nutexb" ? Image : FileBox}>
                      {row.folder ? <span className="shrink-0 font-mono text-[10px] text-muted-foreground/70">{row.childCount}</span> : <span className="shrink-0 rounded bg-muted px-1 py-0.5 font-mono text-[10px] text-muted-foreground">{row.member ? gvsShort(row.member.kind) : "BIN"}</span>}
                      {row.member?.exists === false ? <span className="ml-auto text-[10px] text-destructive">{t("modelEditor.packageViewMissing")}</span> : null}
                    </UnitModelResourceTreeLabel>
                  </div>
                </ContextMenuTrigger>
                {menu(row)}
              </ContextMenu>;
            })}
          </div>
          {view && rows.length === 0 ? <p className="p-2 text-xs text-muted-foreground">{treeText("empty.noSearchResults", { defaultValue: "No matching members" })}</p> : null}
        </div>
      </ContextMenuTrigger>
      {menu(null)}
    </ContextMenu>
    <Dialog open={dialog !== null} onOpenChange={(open) => { if (!open && !busy) setDialog(null); }}>
      <DialogContent onOpenAutoFocus={(event) => { if (busy) event.preventDefault(); }}>
        <DialogHeader><DialogTitle>{dialog ? t(`modelEditor.${dialog.action}`) : ""}</DialogTitle><DialogDescription className="break-all">{dialog ? absolute(dialog.row) : dir}</DialogDescription></DialogHeader>
        <form onSubmit={(event) => { event.preventDefault(); void run(applyDialog); }} className="space-y-4">
          {dialog?.action === "moveNode" ? <label className="grid gap-2 text-sm">{t("modelEditor.moveNode")}<select aria-label={t("modelEditor.moveNode")} value={destination} disabled={busy} onChange={(event) => setDestination(event.target.value)} className="h-9 w-full rounded-md border border-input bg-background px-2 text-sm">
            {folders.filter((folder) => !dialog.row?.folder || (pathKey(folder.nodePath) !== dialog.row.key && !pathKey(folder.nodePath).startsWith(`${dialog.row.key}/`))).map((folder) => <option key={pathKey(folder.nodePath)} value={pathKey(folder.nodePath)}>{folder.label}</option>)}
          </select></label> : <label className="grid gap-2 text-sm">{t("modelEditor.folderName")}<Input autoFocus aria-label={t("modelEditor.folderName")} value={name} disabled={busy} onChange={(event) => setName(event.target.value)} /></label>}
          <DialogFooter><Button type="button" variant="outline" disabled={busy} onClick={() => setDialog(null)}>{uiText("cancel", { defaultValue: "Cancel" })}</Button><Button type="submit" disabled={disabled || busy || (dialog?.action !== "moveNode" && !name.trim())}>{dialog ? t(`modelEditor.${dialog.action}`) : ""}</Button></DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  </section>;
}

export function GvsSessionTree({
  charaDir, chara, effect, sound, selectedChara, selectedEffect, selectedSound,
  onSelectChara, onSelectEffect, onSelectSound, onMutated, onError,
  disabled = false, beforeMutate, onBusyChange, hideReferenceRoots = false, resourceCategory, resourceGroups, mutationApi,
}: {
  resourceCategory?: GvsHierarchyCategory;
  resourceGroups?: ReadonlyMap<number, GvsMemberGroup>;
  charaDir: string;
  mutationApi?: GvsSessionTreeMutationApi;
  chara: ArchiveViewState;
  effect: ArchiveViewState;
  sound: ArchiveViewState;
  selectedChara: number | null;
  selectedEffect: number | null;
  selectedSound: number | null;
  onSelectChara: (index: number) => Promise<boolean>;
  disabled?: boolean;
  beforeMutate?: () => Promise<boolean>;
  onBusyChange?: (busy: boolean) => void;
  hideReferenceRoots?: boolean;
  onSelectEffect: (index: number) => void;
  onSelectSound: (index: number) => void;
  onMutated: () => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  return <div className="flex h-full min-h-0 flex-col gap-2" data-type="gvs">
    <ArchiveRoot mutationApi={mutationApi} resourceCategory={resourceCategory} resourceGroups={resourceGroups} role="chara" dir={charaDir} label={t("modelEditor.rootChara")} state={chara} selected={selectedChara} onSelect={onSelectChara} onMutated={onMutated} onError={onError} disabled={disabled} beforeMutate={beforeMutate} onBusyChange={onBusyChange} />
    {hideReferenceRoots ? null : <>
      <ArchiveRoot role="effect" dir={effect.view?.dir ?? ""} label={t("modelEditor.rootEffect")} state={effect} selected={selectedEffect} onSelect={async (index) => { onSelectEffect(index); return true; }} onMutated={onMutated} onError={onError} disabled={disabled} />
      <ArchiveRoot role="sound" dir={sound.view?.dir ?? ""} label={t("modelEditor.rootSound")} state={sound} selected={selectedSound} onSelect={async (index) => { onSelectSound(index); return true; }} onMutated={onMutated} onError={onError} disabled={disabled} />
    </>}
  </div>;
}

