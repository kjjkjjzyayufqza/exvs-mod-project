import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  Boxes,
  ChevronDown,
  ChevronRight,
  ClipboardCopy,
  ExternalLink,
  FileBox,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Layers,
  Pencil,
  ShieldHalf,
  Sparkles,
} from "lucide-react";

import { CopyInfoToAiButton } from "@/components/CopyInfoToAiButton";
import {
  EditorContextMenuContent,
  EditorContextMenuItem,
  editorContextMenuIconClassName,
  stopEditorContextMenuBubble,
} from "@/components/editor/EditorContextMenu";
import { ContextMenu, ContextMenuSeparator, ContextMenuTrigger } from "@/components/ui/context-menu";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { UnitModelResourceTreeLabel, unitModelResourceTreeRowClassName } from "@/components/unit-model-editor/UnitModelResourceTreeRow";
import { ssbhEditorKindForPath, type SsbhEditorKind } from "@/components/ssbh-model-preview/useSsbhFileEditorSessions";
import { listUnitModelVernierFiles } from "@/components/ssbh-model-preview/vernierIoService";
import { UnitModelControlNameRepairButton } from "./UnitModelControlNameRepairButton";

import { normalizeComparePath, resolveUnitModelNodeAbsPath } from "../utils/unitModelNodePaths";
import { getParentDir } from "../utils/unitModelRepackService";
import {
  buildUnitModelStructureTree,
  type UnitModelFolderRole,
  type UnitModelStructureTree,
  type UnitModelTreeNode,
} from "../utils/unitModelStructureTree";
import { isWeaponIconFileUrl } from "../utils/unitModelWeaponIconService";

export interface UnitModelStructureTreeViewProps {
  /** Parsed `_structure.json` object. `null` while no model is loaded. */
  structureJson: unknown | null;
  structureJsonPath?: string | null;
  modelRoot?: string | null;
  /** Reload structure JSON after disk/structure mutations. */
  onMutated?: () => void;
  controlEditorsOpen?: boolean;
  selectedFileIndex?: number | null;
  onSelectNode?: (node: UnitModelTreeNode) => void;
  /** Open the editor for an editable item node (click or context menu). */
  onOpenEditor?: (filePath: string, kind: SsbhEditorKind) => void;
  /** Reveal a node's file in the OS file explorer. */
  onRevealNode?: (node: UnitModelTreeNode) => void;
  /** Copy a node's absolute path to the clipboard. */
  onCopyNodePath?: (node: UnitModelTreeNode) => void;
  /** Jump a nutexb node to the Textures tab. */
  onShowTextureInPanel?: (node: UnitModelTreeNode) => void;
  /** Normalized-lowercase relative fileUrls with unsaved editor edits. */
  editingPaths?: ReadonlySet<string>;
  /** Normalized-lowercase relative fileUrls saved during this workspace session. */
  modifiedPaths?: ReadonlySet<string>;
  className?: string;
}

const ROLE_ICON: Record<UnitModelFolderRole, typeof Folder> = {
  root: Folder,
  models: Boxes,
  "model-group": FileBox,
  "texture-container": Layers,
  "weapon-icon": ImageIcon,
  nuhlpb: Sparkles,
  ragdoll: ShieldHalf,
  nudnbb: Folder,
  unknown: Folder,
};

function nodeChildKey(node: UnitModelTreeNode): string {
  return node.id;
}

function defaultExpanded(root: UnitModelTreeNode): Set<string> {
  const expanded = new Set<string>([root.id]);
  for (const child of root.children ?? []) {
    if (child.kind === "folder") expanded.add(child.id);
  }
  return expanded;
}

interface TreeRowProps {
  node: UnitModelTreeNode;
  depth: number;
  expanded: Set<string>;
  toggle: (id: string) => void;
  selectedFileIndex?: number | null;
  onSelectNode?: (node: UnitModelTreeNode) => void;
  onOpenEditor?: UnitModelStructureTreeViewProps["onOpenEditor"];
  editorKindForPath: (filePath: string) => SsbhEditorKind | null;
  onRevealNode?: (node: UnitModelTreeNode) => void;
  onCopyNodePath?: (node: UnitModelTreeNode) => void;
  onShowTextureInPanel?: (node: UnitModelTreeNode) => void;
  editingPaths?: ReadonlySet<string>;
  modifiedPaths?: ReadonlySet<string>;
  structureJsonPath?: string | null;
}

function TreeRow({
  node,
  depth,
  expanded,
  toggle,
  selectedFileIndex,
  onSelectNode,
  onOpenEditor,
  editorKindForPath,
  onRevealNode,
  onCopyNodePath,
  onShowTextureInPanel,
  editingPaths,
  modifiedPaths,
  structureJsonPath,
}: TreeRowProps) {
  const { t } = useTranslation("unit-source-tree");
  const isFolder = node.kind === "folder";
  const isOpen = expanded.has(node.id);
  const isSelected = node.kind === "item" && selectedFileIndex != null && node.fileIndex === selectedFileIndex;
  const Icon = isFolder ? (isOpen ? FolderOpen : ROLE_ICON[node.role ?? "unknown"]) : FileBox;

  const fileRef = node.kind === "item" ? node.fileUrl ?? node.fileType ?? "" : "";
  const filePath = node.kind === "item" && node.fileUrl && structureJsonPath
    ? resolveUnitModelNodeAbsPath(structureJsonPath, node.fileUrl)
    : null;
  const editableKind = filePath ? editorKindForPath(filePath) : null;
  const openEditor = editableKind && filePath && onOpenEditor
    ? () => onOpenEditor(filePath, editableKind)
    : undefined;
  const cursor = isFolder || openEditor ? "cursor-pointer" : "cursor-default";
  const isNutexb = node.kind === "item" && fileRef.toLowerCase().endsWith(".nutexb");
  const compareKey = node.fileUrl ? node.fileUrl.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase() : null;
  const hasUnsaved = Boolean(compareKey && editingPaths?.has(compareKey));
  const wasModified = !hasUnsaved && Boolean(compareKey && modifiedPaths?.has(compareKey));
  const hasMenu = Boolean(
    onRevealNode ||
      onCopyNodePath ||
      openEditor ||
      isNutexb ||
      isFolder,
  );

  const rowInner = (
    <div
      className={cn(unitModelResourceTreeRowClassName(isSelected), cursor)}
      style={{ paddingLeft: `${depth * 14 + 4}px` }}
      onContextMenu={stopEditorContextMenuBubble}
    >
      <button
        type="button"
        className={cn("flex min-w-0 flex-1 items-center gap-1.5 text-left", cursor)}
        onClick={() => {
          if (isFolder) toggle(node.id);
          onSelectNode?.(node);
          openEditor?.();
        }}
      >
        <UnitModelResourceTreeLabel folder={isFolder} open={isOpen} icon={Icon} label={node.label} selected={isSelected} />
        {hasUnsaved ? (
          <span
            className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-500"
            title={t("tree.unsaved")}
            aria-label={t("tree.unsaved")}
          />
        ) : null}
        {wasModified ? (
          <span
            className="h-1.5 w-1.5 shrink-0 rounded-full bg-sky-500"
            title={t("tree.modified")}
            aria-label={t("tree.modified")}
          />
        ) : null}
        {node.kind === "item" && node.fileType ? (
          <span className="shrink-0 rounded bg-muted px-1 py-0.5 font-mono text-[10px] text-muted-foreground">
            {node.fileType}
          </span>
        ) : null}
        {isFolder && (node.children?.length ?? 0) > 0 ? (
          <span className="shrink-0 font-mono text-[10px] text-muted-foreground/70">
            {node.children?.length}
          </span>
        ) : null}
      </button>
      <CopyInfoToAiButton
        size="icon"
        variant="ghost"
        className="h-6 w-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
        label={t("tree.copyNodeInfo", { name: isFolder ? node.role ?? t("tree.folder") : node.label })}
        buildPayload={() => ({
          kind: "unit-model-structure-node",
          scope: isFolder ? `folder:${node.role ?? "unknown"}` : `item:${node.fileIndex}`,
          note: structureJsonPath ? `from ${structureJsonPath}` : undefined,
          data: node,
        })}
      />
    </div>
  );

  return (
    <li>
      {hasMenu ? (
        <ContextMenu>
          <ContextMenuTrigger asChild>{rowInner}</ContextMenuTrigger>
          <EditorContextMenuContent>
            {isFolder ? (
              <>
                <EditorContextMenuItem onSelect={() => toggle(node.id)}>
                  {isOpen ? (
                    <ChevronDown className={editorContextMenuIconClassName} />
                  ) : (
                    <ChevronRight className={editorContextMenuIconClassName} />
                  )}
                  <span>{isOpen ? t("tree.collapse") : t("tree.expand")}</span>
                </EditorContextMenuItem>
                <ContextMenuSeparator />
              </>
            ) : null}
            {editableKind && openEditor ? (
              <EditorContextMenuItem onSelect={openEditor}>
                <Pencil className={editorContextMenuIconClassName} />
                <span>{t("tree.edit", { kind: editableKind.toUpperCase() })}</span>
              </EditorContextMenuItem>
            ) : null}
            {isNutexb ? (
              <EditorContextMenuItem onSelect={() => onShowTextureInPanel?.(node)}>
                <ImageIcon className={editorContextMenuIconClassName} />
                <span>
                  {isWeaponIconFileUrl(node.fileUrl) || node.role === "weapon-icon"
                    ? t("tree.showIcons")
                    : t("tree.showTextures")}
                </span>
              </EditorContextMenuItem>
            ) : null}
            {openEditor || isNutexb ? <ContextMenuSeparator /> : null}
            {onRevealNode ? (
              <EditorContextMenuItem onSelect={() => onRevealNode(node)}>
                <ExternalLink className={editorContextMenuIconClassName} />
                <span>{t("tree.reveal")}</span>
              </EditorContextMenuItem>
            ) : null}
            {onCopyNodePath ? (
              <EditorContextMenuItem onSelect={() => onCopyNodePath(node)}>
                <ClipboardCopy className={editorContextMenuIconClassName} />
                <span>{t("tree.copyPath")}</span>
              </EditorContextMenuItem>
            ) : null}
          </EditorContextMenuContent>
        </ContextMenu>
      ) : (
        rowInner
      )}
      {isFolder && isOpen && (node.children?.length ?? 0) > 0 ? (
        <ul>
          {node.children?.map((child) => (
            <TreeRow
              key={nodeChildKey(child)}
              node={child}
              depth={depth + 1}
              expanded={expanded}
              toggle={toggle}
              selectedFileIndex={selectedFileIndex}
              onSelectNode={onSelectNode}
              onOpenEditor={onOpenEditor}
              editorKindForPath={editorKindForPath}
              onRevealNode={onRevealNode}
              onCopyNodePath={onCopyNodePath}
              onShowTextureInPanel={onShowTextureInPanel}
              editingPaths={editingPaths}
              modifiedPaths={modifiedPaths}
              structureJsonPath={structureJsonPath}
            />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

/**
 * Left-side structure viewer for the Unit Model Editor: a collapsible tree of the canonical
 * `_structure.json` (models, texture sets, weapon_icon, nuhlpb, ragdoll, nudnbb, control bins),
 * with a "Copy info to AI" affordance on the whole tree and every node.
 */
export function UnitModelStructureTreeView({
  structureJson,
  structureJsonPath,
  modelRoot,
  onMutated,
  controlEditorsOpen = false,
  selectedFileIndex,
  onSelectNode,
  onOpenEditor,
  onRevealNode,
  onCopyNodePath,
  onShowTextureInPanel,
  editingPaths,
  modifiedPaths,
  className,
}: UnitModelStructureTreeViewProps) {
  const { t } = useTranslation("unit-source-tree");
  const parsed = useMemo<{ tree: UnitModelStructureTree | null; error: string | null }>(() => {
    if (structureJson == null) return { tree: null, error: null };
    try {
      return { tree: buildUnitModelStructureTree(structureJson), error: null };
    } catch (error) {
      return { tree: null, error: error instanceof Error ? error.message : String(error) };
    }
  }, [structureJson]);

  const [expanded, setExpanded] = useState<Set<string>>(() =>
    parsed.tree ? defaultExpanded(parsed.tree.root) : new Set(),
  );
  const [controlRepairBusy, setControlRepairBusy] = useState(false);
  const [vernierDiscovery, setVernierDiscovery] = useState<{
    unitRoot: string;
    structurePath: string;
    tree: UnitModelStructureTree;
    paths: ReadonlySet<string>;
  } | null>(null);

  useEffect(() => {
    const tree = parsed.tree;
    if (!modelRoot || !structureJsonPath || !tree || !onOpenEditor) return;

    let cancelled = false;
    void listUnitModelVernierFiles(modelRoot).then((files) => {
      if (cancelled) return;
      const discovered = new Set(files.map(normalizeComparePath));
      const paths = new Set<string>();
      const remaining = [tree.root];
      // An unreferenced backup should never mask the editor for a manifest member.
      while (remaining.length && paths.size < discovered.size) {
        const node = remaining.pop()!;
        if (node.fileUrl) {
          const key = normalizeComparePath(resolveUnitModelNodeAbsPath(structureJsonPath, node.fileUrl));
          if (discovered.has(key)) paths.add(key);
        }
        for (const child of node.children ?? []) remaining.push(child);
      }
      setVernierDiscovery({ unitRoot: modelRoot, structurePath: structureJsonPath, tree, paths });
    }).catch(() => {
      if (!cancelled) {
        setVernierDiscovery({ unitRoot: modelRoot, structurePath: structureJsonPath, tree, paths: new Set() });
      }
    });
    return () => { cancelled = true; };
  }, [modelRoot, structureJsonPath, parsed.tree, onOpenEditor]);

  const editorKindForPath = (filePath: string): SsbhEditorKind | null => {
    if (controlRepairBusy) return null;
    const kind = ssbhEditorKindForPath(filePath);
    const isRootMember = modelRoot != null
      && normalizeComparePath(getParentDir(filePath)) === normalizeComparePath(modelRoot);
    if (!vernierDiscovery || vernierDiscovery.unitRoot !== modelRoot
      || vernierDiscovery.structurePath !== structureJsonPath || vernierDiscovery.tree !== parsed.tree) {
      if (isRootMember && (kind === "vernier" || kind === "shl") && structureJsonPath && parsed.tree && onOpenEditor) {
        return null;
      }
      return kind;
    }
    if (vernierDiscovery.paths.has(normalizeComparePath(filePath))) return "vernier";
    if (kind === "vernier" && vernierDiscovery.paths.size > 0 && isRootMember) {
      return null;
    }
    return kind;
  };

  const toggle = (id: string) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <div className={cn("flex h-full min-h-0 flex-col border-r bg-card/40", className)}>
      <div className="flex flex-wrap items-center justify-between gap-2 border-b px-3 py-2">
        <div className="min-w-0">
          <h2 className="text-sm font-semibold tracking-tight">{t("tree.heading")}</h2>
          {parsed.tree ? (
            <p className="truncate font-mono text-[11px] text-muted-foreground">
              {t("tree.summary", { magic: parsed.tree.summary.magic, files: parsed.tree.summary.totalFiles, models: parsed.tree.summary.modelCount, textures: parsed.tree.summary.textureCount })}
            </p>
          ) : (
            <p className="truncate text-[11px] text-muted-foreground">{t("tree.noModel")}</p>
          )}
        </div>
        {parsed.tree ? (
          <div className="flex flex-wrap items-center gap-1">
            {structureJsonPath && onMutated && (
              <UnitModelControlNameRepairButton
                structureJsonPath={structureJsonPath}
                tree={parsed.tree}
                controlEditorsOpen={controlEditorsOpen}
                busy={controlRepairBusy}
                onBusyChange={setControlRepairBusy}
                onRepaired={onMutated}
              />
            )}
            <CopyInfoToAiButton
              label={t("tree.copyStructure")}
              buildPayload={() => ({
                kind: "unit-model-structure-tree",
                scope: "structure-tree",
                note: structureJsonPath ? `from ${structureJsonPath}` : undefined,
                data: { summary: parsed.tree?.summary, structureJson },
              })}
            />
          </div>
        ) : null}
      </div>

      <ScrollArea className="min-h-0 flex-1">
        {parsed.error ? (
          <div className="m-3 rounded-md border border-red-500/40 bg-red-500/5 p-3 text-xs text-red-600 dark:text-red-400">
            {t("tree.parseFailed")}: {parsed.error}
          </div>
        ) : parsed.tree ? (
          <ul className="px-1.5 py-2">
            <TreeRow
              node={parsed.tree.root}
              depth={0}
              expanded={expanded}
              toggle={toggle}
              selectedFileIndex={selectedFileIndex}
              onSelectNode={onSelectNode}
              onOpenEditor={onOpenEditor}
              editorKindForPath={editorKindForPath}
              onRevealNode={onRevealNode}
              onCopyNodePath={onCopyNodePath}
              onShowTextureInPanel={onShowTextureInPanel}
              editingPaths={editingPaths}
              modifiedPaths={modifiedPaths}
              structureJsonPath={structureJsonPath}
            />
          </ul>
        ) : (
          <div className="flex h-full flex-col items-center justify-center gap-2 px-6 py-12 text-center">
            <Folder className="h-8 w-8 text-muted-foreground/50" aria-hidden />
            <p className="text-xs text-muted-foreground">
              {t("tree.empty")}
            </p>
          </div>
        )}
      </ScrollArea>
    </div>
  );
}
