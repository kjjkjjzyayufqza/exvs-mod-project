import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, useTransition } from "react";
import { dirname } from "@tauri-apps/api/path";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { FolderChangePayload, TestTreeNode } from "./types";
import {
  applyPayloadQueue,
  findNode,
  buildFileTreeRevealSearchValue,
  getDirtyPackFromPath,
  normalizeTree,
  type RawTreeNode,
} from "./utils/testEditorTreeOps";
import { useTestEditorPageActive } from "./hooks/useTestEditorPageActive";
import { useTestEditorFolderWatch } from "./hooks/useTestEditorFolderWatch";
import { collectStructureJsonPathKeys, normalizeStructureJsonPathKey } from "./components/fileTreeNodeRowUtils";
import { TestEditorWorkspaceArea } from "./components/TestEditorWorkspaceArea";
import { isExvsCommonPackIdentity } from "@/page/UnitModelEdit/utils/exvsCommonService";
import { TEST_EDITOR_FOLDER_STORE_KEY, trimmedConfigPath, useConfigStore } from "@/store/configStore";
import { TestEditorToolbar } from "./components/TestEditorToolbar";
import ListeningRepackDialog from "./components/ListeningRepackDialog";
import { resolveMscWorkspaceFolderPathForSelection } from "./utils/mscWorkspaceUtils";
import { useFileTreeStarOrder } from "./utils/fileTreeStars";
import { visibleFileTreeNodes } from "./utils/visibleFileTree";
import { useFileTreeViewOptions } from "./hooks/useFileTreeViewOptions";
import { useFileTreeSearchTerm } from "./hooks/useFileTreeSearchTerm";
import { useTestEditorWorkspace } from "@/hooks/useTestEditorWorkspace";
import { WorkspaceLayoutDialog } from "./components/workspace-layout/WorkspaceLayoutDialog";
import { NumdlbEditorModalHost } from "@/components/ssbh-model-preview/NumdlbEditorModalHost";
import type { NumdlbEditorWindowSession } from "@/components/ssbh-model-preview/NumdlbEditorModalWindow";
import {
  cloneNumdlbReadResult,
  assertNumdlbValidForSave,
  isNumdlbDraftDirty,
} from "@/components/ssbh-model-preview/numdlbEditorUtils";
import { NuhlpbEditorModalHost } from "@/components/ssbh-model-preview/NuhlpbEditorModalHost";
import type { NuhlpbEditorWindowSession } from "@/components/ssbh-model-preview/NuhlpbEditorModalWindow";
import {
  cloneNuhlpbReadResult,
  isNuhlpbDraftDirty,
} from "@/components/ssbh-model-preview/nuhlpbEditorUtils";
import { JnttblEditorModalHost } from "@/components/ssbh-model-preview/JnttblEditorModalHost";
import type { JnttblEditorWindowSession } from "@/components/ssbh-model-preview/JnttblEditorModalWindow";
import {
  assertJnttblValidForSave,
  cloneJnttblEditorDocument,
  computeNextJnttblDirtyState,
  readResultToEditorDocument,
  resolveJnttblBoneCountForSave,
} from "@/components/ssbh-model-preview/jnttblEditorUtils";
import {
  jnttblReadFile,
  jnttblWriteFile,
  type JnttblEditorDocument,
} from "@/components/ssbh-model-preview/jnttblIoService";
import {
  ssbhReadNumdlbMapping,
  ssbhWriteNumdlbMapping,
  ssbhReadNuhlpb,
  ssbhWriteNuhlpb,
  ssbhTemplateReadNumatb,
  ssbhTemplateWriteNumatb,
  type NumdlbReadResult,
  type NuhlpbReadResult,
} from "@/components/ssbh-model-preview/ssbhDaeIoService";
import { ensureMatlDataSerdeFields, type NumatbProfileKind } from "@/components/ssbh-model-preview/daeSsbhTypes";
import { NumatbEditorModalHost } from "@/components/ssbh-model-preview/NumatbEditorModalHost";
import type { NumatbEditorWindowSession } from "@/components/ssbh-model-preview/NumatbEditorModalWindow";
import {
  buildNumatbModalBundleFromLoadedFile,
  cloneNumatbBundle,
  detectNumatbProfileFromMatl,
  detectNumatbProfileFromPath,
  type NumatbModalBundle,
} from "@/components/ssbh-model-preview/numatbEditorUtils";
import { EffectProjectEditorModalHost } from "@/components/ssbh-model-preview/EffectProjectEditorModalHost";
import type { EffectProjectEditorWindowSession } from "@/components/ssbh-model-preview/EffectProjectEditorModalWindow";
import {
  effectProjectReadFile,
  effectProjectWriteFile,
} from "@/components/ssbh-model-preview/effectProjectIoService";
import {
  assertEffectProjectValidForSave,
  cloneEffectProjectDocument,
  computeNextEffectProjectDirtyState,
  sortEffectProjectRowsByEffectProjectIdAscending,
  type EffectProjectEditorDocument,
} from "@/components/ssbh-model-preview/effectProjectEditorUtils";
import {
  EffectProjectAuxiliaryCacheService,
  createIdleAuxiliarySnapshot,
} from "@/components/ssbh-model-preview/effectProjectAuxiliaryCache";
import type { TestEditorWorkspaceDocument, WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";

const WATCH_COMMAND = "watch_folder";

const TestEditorPage = () => {
  const { t } = useTranslation("test-workspace");
  const store = useConfigStore((s) => s.store);
  const getSetting = useConfigStore((s) => s.getSetting);
  const obModPath = useConfigStore((s) => trimmedConfigPath(s.obModPath));
  const [treeData, setTreeData] = useState<TestTreeNode[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [currentDir, setCurrentDir] = useState("");
  // Persisted per workspace root so the filter survives reload, hot reload, and app restart.
  const { searchTerm, setSearchTerm } = useFileTreeSearchTerm(currentDir || undefined);
  const [isLoading, setIsLoading] = useState(false);
  const [selectedJsonPath, setSelectedJsonPath] = useState<string | null>(null);
  const [pendingJsonPath, setPendingJsonPath] = useState<string | null>(null);
  const [hasUnsavedChanges, setHasUnsavedChanges] = useState(false);
  const [showUnsavedDialog, setShowUnsavedDialog] = useState(false);
  const [dirtyPacks, setDirtyPacks] = useState<Map<string, WorkspacePackIdentity>>(() => new Map());
  const [isRepackDialogOpen, setIsRepackDialogOpen] = useState(false);
  const [repackDialogPacks, setRepackDialogPacks] = useState<WorkspacePackIdentity[] | null>(null);
  const [isWorkspaceLayoutOpen, setIsWorkspaceLayoutOpen] = useState(false);
  const isPageActive = useTestEditorPageActive();
  const workspaceLayout = useTestEditorWorkspace(currentDir || null);
  const treeDataRef = useRef<TestTreeNode[]>([]);
  treeDataRef.current = treeData;
  const workspaceDocumentRef = useRef<TestEditorWorkspaceDocument>(workspaceLayout.document);
  useEffect(() => {
    workspaceDocumentRef.current = workspaceLayout.document;
    setDirtyPacks(new Map());
  }, [workspaceLayout.document]);
  // NOTE: This inline SSBH editor session management is LEGACY. The canonical,
  // reusable implementation now lives in
  // `@/components/ssbh-model-preview/useSsbhFileEditorSessions` + `SsbhFileEditorHosts`
  // (used by the Unit Model Editor). For the unit-model flow this inline copy is
  // deprecated; new consumers MUST use the shared hook. TestEditor is intentionally
  // left on this copy to avoid a risky refactor -- migrate when convenient.
  const [numdlbSessions, setNumdlbSessions] = useState<NumdlbEditorWindowSession[]>([]);
  const numdlbZIndexRef = useRef(1000);
  const numdlbSessionsRef = useRef(numdlbSessions);
  numdlbSessionsRef.current = numdlbSessions;
  const [numdlbGuard, setNumdlbGuard] = useState<{ sessionId: string; action: "close" | "reload" } | null>(
    null,
  );

  const [nuhlpbSessions, setNuhlpbSessions] = useState<NuhlpbEditorWindowSession[]>([]);
  const nuhlpbZIndexRef = useRef(2000);
  const nuhlpbSessionsRef = useRef(nuhlpbSessions);
  nuhlpbSessionsRef.current = nuhlpbSessions;
  const [nuhlpbGuard, setNuhlpbGuard] = useState<{ sessionId: string; action: "close" | "reload" } | null>(
    null,
  );

  const [jnttblSessions, setJnttblSessions] = useState<JnttblEditorWindowSession[]>([]);
  const jnttblZIndexRef = useRef(3000);
  const jnttblZLayerSettersRef = useRef(new Map<string, (z: number) => void>());
  const jnttblSessionsRef = useRef(jnttblSessions);
  jnttblSessionsRef.current = jnttblSessions;
  const [jnttblGuard, setJnttblGuard] = useState<{ sessionId: string; action: "close" | "reload" } | null>(
    null,
  );

  const [numatbSessions, setNumatbSessions] = useState<NumatbEditorWindowSession[]>([]);
  const [, startTreeTransition] = useTransition();
  const [, startNumatbTransition] = useTransition();
  const [, startEffectProjectTransition] = useTransition();
  const numatbZIndexRef = useRef(4000);
  const numatbSessionsRef = useRef(numatbSessions);
  numatbSessionsRef.current = numatbSessions;
  const [numatbGuard, setNumatbGuard] = useState<{ sessionId: string; action: "close" | "reload" } | null>(
    null,
  );

  const [effectProjectSessions, setEffectProjectSessions] = useState<EffectProjectEditorWindowSession[]>([]);
  const effectProjectZIndexRef = useRef(5000);
  const effectProjectZLayerSettersRef = useRef(new Map<string, (z: number) => void>());
  const effectProjectSessionsRef = useRef(effectProjectSessions);
  effectProjectSessionsRef.current = effectProjectSessions;
  const [effectProjectGuard, setEffectProjectGuard] = useState<{
    sessionId: string;
    action: "close" | "reload";
  } | null>(null);
  const effectProjectAuxiliaryCacheRef = useRef(new EffectProjectAuxiliaryCacheService());

  const flushQueuedPayloads = useCallback((queued: FolderChangePayload[]) => {
    if (!queued.length) return;
    startTreeTransition(() => {
      setTreeData((prev) => applyPayloadQueue(prev, queued));
    });

    const nextDirty = new Map<string, WorkspacePackIdentity>();
    const workspaceDocument = workspaceDocumentRef.current;
    const structureJsonPathKeys = collectStructureJsonPathKeys(treeDataRef.current);
    queued.forEach((payload) => {
      payload.ops?.forEach((op) => {
        const isDir = (op.node as { isDir?: boolean; is_dir?: boolean }).isDir ?? (op.node as { is_dir?: boolean }).is_dir;
        if (!isDir && op.node.name.toLowerCase().endsWith("_structure.json")) {
          structureJsonPathKeys.add(normalizeStructureJsonPathKey(op.node.path));
        }
        const pack = getDirtyPackFromPath(
          op.node.path,
          currentDir,
          isDir,
          workspaceDocument,
          structureJsonPathKeys,
        );
        if (!pack) return;
        if (isExvsCommonPackIdentity(pack)) return;
        nextDirty.set(pack.packKey, pack);
      });
    });

    if (nextDirty.size > 0) {
      setDirtyPacks((prev) => {
        const merged = new Map(prev);
        nextDirty.forEach((pack) => merged.set(pack.packKey, pack));
        return merged;
      });
    }
  }, [currentDir, startTreeTransition]);

  useTestEditorFolderWatch({ isPageActive, onFlush: flushQueuedPayloads });

  const loadFolder = useCallback(async (directoryPath: string) => {
    setIsLoading(true);
    try {
      setCurrentDir(directoryPath);
      const initial = await invoke<RawTreeNode[]>(WATCH_COMMAND, { path: directoryPath });
      setTreeData(normalizeTree(initial ?? []));
      setSelectedId(null);
      setDirtyPacks(new Map());
      setNumdlbSessions([]);
      setNumdlbGuard(null);
      setNuhlpbSessions([]);
      setNuhlpbGuard(null);
      setJnttblSessions([]);
      setJnttblGuard(null);
      setNumatbSessions([]);
      setNumatbGuard(null);
      effectProjectAuxiliaryCacheRef.current.clearAllSessions();
      setEffectProjectSessions([]);
      setEffectProjectGuard(null);
    } catch (error) {
      console.error(error);
      toast.error(t("toast.folderWatchFailed"));
    } finally {
      setIsLoading(false);
    }
  }, [t]);

  const refreshFolder = useCallback(async () => {
    if (!currentDir) return;
    setIsLoading(true);
    try {
      const fresh = await invoke<RawTreeNode[]>(WATCH_COMMAND, { path: currentDir });
      setTreeData(normalizeTree(fresh ?? []));
    } catch (error) {
      console.error(error);
      toast.error(t("toast.refreshFolderFailed"));
    } finally {
      setIsLoading(false);
    }
  }, [currentDir, t]);

  const deferredSearchTerm = useDeferredValue(searchTerm);

  const [filesVisible, setFilesVisible] = useState(true);
  const revealInTreeByPath = useCallback((targetPath: string) => {
    const searchValue = buildFileTreeRevealSearchValue(targetPath);
    if (!searchValue) return;
    setFilesVisible(true);
    setSearchTerm(searchValue);
  }, [setSearchTerm]);

  useEffect(() => {
    const hydrate = async () => {
      if (!store) return;
      const saved = await getSetting<string>(TEST_EDITOR_FOLDER_STORE_KEY);
      if (!saved) return;
      await loadFolder(saved);
    };

    hydrate();
  }, [store, getSetting, loadFolder]);

  const { starOrder, toggleStar, starredPathSet } = useFileTreeStarOrder(
    currentDir || undefined
  );
  const { viewOptions, setViewOptions } = useFileTreeViewOptions(currentDir || undefined);
  const fileTreeData = useMemo(
    () => visibleFileTreeNodes(treeData, deferredSearchTerm, viewOptions, starOrder),
    [treeData, deferredSearchTerm, starOrder, viewOptions],
  );
  const selectedNode = useMemo(() => findNode(treeData, selectedId), [treeData, selectedId]);
  const [mscWorkspaceFolderPath, setMscWorkspaceFolderPath] = useState<string | null>(null);
  /** Last tree-resolved MSC pack path. Used so a manual Pick folder is not overwritten until selection moves. */
  const lastSelectionMscPathRef = useRef<string | null>(null);
  /** True after the user picks a folder in MSC Workspace; cleared when tree selection resolves a different pack. */
  const mscFolderManualPickRef = useRef(false);
  const dirtyPackList = useMemo(() => Array.from(dirtyPacks.values()), [dirtyPacks]);

  const handleMscWorkspaceFolderChange = useCallback((path: string | null) => {
    mscFolderManualPickRef.current = Boolean(path);
    setMscWorkspaceFolderPath(path);
  }, []);

  useEffect(() => {
    let cancelled = false;
    const sync = async () => {
      try {
        const next = await resolveMscWorkspaceFolderPathForSelection({
          currentDir,
          selectedNode,
          dirnameOfFile: dirname,
        });
        if (cancelled) return;

        if (next) {
          const prevSelection = lastSelectionMscPathRef.current;
          lastSelectionMscPathRef.current = next;
          // Follow tree selection when it first resolves or moves to another MSC pack.
          // Do not clobber a manual Pick folder while selection stays on the same pack.
          if (!mscFolderManualPickRef.current || next !== prevSelection) {
            mscFolderManualPickRef.current = false;
            setMscWorkspaceFolderPath(next);
          }
          return;
        }

        lastSelectionMscPathRef.current = null;
        // Selection has no MSC pack: keep the last folder (manual or previous) instead of
        // clearing back to empty / parent-only state.
      } catch {
        // Keep existing path on transient resolve errors.
      }
    };
    void sync();
    return () => {
      cancelled = true;
    };
  }, [currentDir, selectedNode]);
  const hasDirtyFolders = dirtyPackList.length > 0;

  const handleDiscardChanges = useCallback(() => {
    if (pendingJsonPath) {
      setSelectedJsonPath(pendingJsonPath);
      setHasUnsavedChanges(false);

      // Find and select the new JSON file node
      const findNodeByPath = (nodes: TestTreeNode[], path: string): TestTreeNode | null => {
        for (const node of nodes) {
          if (node.path === path) return node;
          if (node.children) {
            const found = findNodeByPath(node.children, path);
            if (found) return found;
          }
        }
        return null;
      };

      const newNode = findNodeByPath(treeData, pendingJsonPath);
      if (newNode) {
        setSelectedId(newNode.id);
      }

      setPendingJsonPath(null);
    }
    setShowUnsavedDialog(false);
  }, [pendingJsonPath, treeData]);

  const handleCancelSelection = useCallback(() => {
    setPendingJsonPath(null);
    setShowUnsavedDialog(false);
  }, []);

  const handleRepackSuccess = useCallback((packKey: string) => {
    setDirtyPacks((prev) => {
      if (!prev.has(packKey)) return prev;
      const next = new Map(prev);
      next.delete(packKey);
      return next;
    });
  }, []);

  const handlePackMutated = useCallback(
    (pack: WorkspacePackIdentity) => {
      if (isExvsCommonPackIdentity(pack)) return;
      setDirtyPacks((prev) => {
        const next = new Map(prev);
        next.set(pack.packKey, pack);
        return next;
      });
    },
    [],
  );

  const handleRepackComplete = useCallback(() => {
    setIsRepackDialogOpen(false);
    setRepackDialogPacks(null);
  }, []);

  const openRepackChangesDialog = useCallback(() => {
    setRepackDialogPacks(null);
    setIsRepackDialogOpen(true);
  }, []);

  const handleRepackDialogOpenChange = useCallback((open: boolean) => {
    setIsRepackDialogOpen(open);
    if (!open) {
      setRepackDialogPacks(null);
    }
  }, []);

  const requestFhm2dRepack = useCallback((pack: WorkspacePackIdentity) => {
    if (isExvsCommonPackIdentity(pack)) {
      toast.error(t("repackDialog.exvsCommonBlocked"));
      return;
    }
    setRepackDialogPacks([pack]);
    setIsRepackDialogOpen(true);
  }, [t]);

  const openNumdlbSession = useCallback((filePath: string) => {
    const normalized = filePath.trim().toLowerCase();
    setNumdlbSessions((prev) => {
      const existing = prev.find((s) => s.filePath.trim().toLowerCase() === normalized);
      if (existing) {
        const nextZ = ++numdlbZIndexRef.current;
        return prev.map((s) => (s.id === existing.id ? { ...s, zIndex: nextZ } : s));
      }
      const id = crypto.randomUUID();
      const nextZ = ++numdlbZIndexRef.current;
      const newSession: NumdlbEditorWindowSession = {
        id,
        filePath,
        loading: true,
        saving: false,
        loadError: null,
        baseData: null,
        draftData: null,
        materialLabelOptions: [],
        zIndex: nextZ,
      };
      void ssbhReadNumdlbMapping(filePath)
        .then((data) => {
          const base = cloneNumdlbReadResult(data);
          const draft = cloneNumdlbReadResult(data);
          setNumdlbSessions((p) =>
            p.map((s) =>
              s.id === id
                ? {
                    ...s,
                    loading: false,
                    loadError: null,
                    baseData: base,
                    draftData: draft,
                  }
                : s,
            ),
          );
        })
        .catch((err) => {
          setNumdlbSessions((p) =>
            p.map((s) =>
              s.id === id ? { ...s, loading: false, loadError: String(err) } : s,
            ),
          );
        });
      return [...prev, newSession];
    });
  }, []);

  const activateNumdlbSession = useCallback((sessionId: string) => {
    setNumdlbSessions((prev) => {
      const nextZ = ++numdlbZIndexRef.current;
      return prev.map((s) => (s.id === sessionId ? { ...s, zIndex: nextZ } : s));
    });
  }, []);

  const updateNumdlbDraft = useCallback((sessionId: string, next: NumdlbReadResult) => {
    setNumdlbSessions((prev) =>
      prev.map((s) => (s.id === sessionId ? { ...s, draftData: next } : s)),
    );
  }, []);

  const saveNumdlbSession = useCallback(async (sessionId: string) => {
    const snapshot = numdlbSessionsRef.current.find((x) => x.id === sessionId);
    if (!snapshot?.draftData) return;
    try {
      assertNumdlbValidForSave(snapshot.draftData);
    } catch (e) {
      toast.error(String(e));
      return;
    }
    const draft = snapshot.draftData;
    const path = snapshot.filePath;
    setNumdlbSessions((prev) =>
      prev.map((x) => (x.id === sessionId ? { ...x, saving: true } : x)),
    );
    try {
      await ssbhWriteNumdlbMapping({
        filePath: path,
        modelName: draft.modelName,
        skeletonFileName: draft.skeletonFileName,
        materialFileNames: draft.materialFileNames,
        meshFileName: draft.meshFileName,
        animationFileName: draft.animationFileName,
        entries: draft.entries,
      });
      const saved = cloneNumdlbReadResult(draft);
      setNumdlbSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? { ...s, saving: false, baseData: saved, draftData: saved }
            : s,
        ),
      );
      toast.success(t("toast.savedNumdlb"));
    } catch (e) {
      toast.error(String(e));
      setNumdlbSessions((prev) => prev.map((s) => (s.id === sessionId ? { ...s, saving: false } : s)));
    }
  }, []);

  const resetNumdlbSession = useCallback((sessionId: string) => {
    setNumdlbSessions((prev) =>
      prev.map((s) => {
        if (s.id !== sessionId || !s.baseData) return s;
        return { ...s, draftData: cloneNumdlbReadResult(s.baseData) };
      }),
    );
  }, []);

  const reloadNumdlbSession = useCallback(async (sessionId: string) => {
    let fp = "";
    setNumdlbSessions((prev) => {
      const s = prev.find((x) => x.id === sessionId);
      if (!s) return prev;
      fp = s.filePath;
      return prev.map((x) => (x.id === sessionId ? { ...x, loading: true, loadError: null } : x));
    });
    if (!fp) return;
    try {
      const data = await ssbhReadNumdlbMapping(fp);
      const base = cloneNumdlbReadResult(data);
      const draft = cloneNumdlbReadResult(data);
      setNumdlbSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? { ...s, loading: false, loadError: null, baseData: base, draftData: draft }
            : s,
        ),
      );
      toast.success(t("toast.reloadedNumdlb"));
    } catch (e) {
      const msg = String(e);
      setNumdlbSessions((prev) =>
        prev.map((s) => (s.id === sessionId ? { ...s, loading: false, loadError: msg } : s)),
      );
      toast.error(msg);
    }
  }, []);

  const requestCloseNumdlbSession = useCallback((sessionId: string) => {
    const s = numdlbSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (isNumdlbDraftDirty(s.baseData, s.draftData)) {
      setNumdlbGuard({ sessionId, action: "close" });
      return;
    }
    setNumdlbSessions((prev) => prev.filter((x) => x.id !== sessionId));
  }, []);

  const requestReloadNumdlbSession = useCallback(
    (sessionId: string) => {
      const s = numdlbSessionsRef.current.find((x) => x.id === sessionId);
      if (!s) return;
      if (isNumdlbDraftDirty(s.baseData, s.draftData)) {
        setNumdlbGuard({ sessionId, action: "reload" });
        return;
      }
      void reloadNumdlbSession(sessionId);
    },
    [reloadNumdlbSession],
  );

  const dismissNumdlbGuard = useCallback(() => {
    setNumdlbGuard(null);
  }, []);

  const discardNumdlbGuard = useCallback(() => {
    setNumdlbGuard((g) => {
      if (!g) return null;
      const { sessionId, action } = g;
      if (action === "close") {
        setNumdlbSessions((prev) => prev.filter((x) => x.id !== sessionId));
      } else {
        void reloadNumdlbSession(sessionId);
      }
      return null;
    });
  }, [reloadNumdlbSession]);

  const saveAndFinishNumdlbGuard = useCallback(async () => {
    if (!numdlbGuard) return;
    const { sessionId, action } = numdlbGuard;
    await saveNumdlbSession(sessionId);
    const s = numdlbSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (isNumdlbDraftDirty(s.baseData, s.draftData)) {
      return;
    }
    setNumdlbGuard(null);
    if (action === "close") {
      setNumdlbSessions((prev) => prev.filter((x) => x.id !== sessionId));
    } else {
      void reloadNumdlbSession(sessionId);
    }
  }, [numdlbGuard, saveNumdlbSession, reloadNumdlbSession]);

  const openNuhlpbSession = useCallback((filePath: string) => {
    const normalized = filePath.trim().toLowerCase();
    setNuhlpbSessions((prev) => {
      const existing = prev.find((s) => s.filePath.trim().toLowerCase() === normalized);
      if (existing) {
        const nextZ = ++nuhlpbZIndexRef.current;
        return prev.map((s) => (s.id === existing.id ? { ...s, zIndex: nextZ } : s));
      }
      const id = crypto.randomUUID();
      const nextZ = ++nuhlpbZIndexRef.current;
      const newSession: NuhlpbEditorWindowSession = {
        id,
        filePath,
        loading: true,
        saving: false,
        loadError: null,
        baseData: null,
        draftData: null,
        zIndex: nextZ,
      };
      void ssbhReadNuhlpb(filePath)
        .then((data) => {
          const base = cloneNuhlpbReadResult(data);
          const draft = cloneNuhlpbReadResult(data);
          setNuhlpbSessions((p) =>
            p.map((s) =>
              s.id === id ? { ...s, loading: false, loadError: null, baseData: base, draftData: draft } : s,
            ),
          );
        })
        .catch((err) => {
          setNuhlpbSessions((p) =>
            p.map((s) => (s.id === id ? { ...s, loading: false, loadError: String(err) } : s)),
          );
        });
      return [...prev, newSession];
    });
  }, []);

  const activateNuhlpbSession = useCallback((sessionId: string) => {
    setNuhlpbSessions((prev) => {
      const nextZ = ++nuhlpbZIndexRef.current;
      return prev.map((s) => (s.id === sessionId ? { ...s, zIndex: nextZ } : s));
    });
  }, []);

  const updateNuhlpbDraft = useCallback((sessionId: string, next: NuhlpbReadResult) => {
    setNuhlpbSessions((prev) =>
      prev.map((s) => (s.id === sessionId ? { ...s, draftData: next } : s)),
    );
  }, []);

  const saveNuhlpbSession = useCallback(async (sessionId: string) => {
    const snapshot = nuhlpbSessionsRef.current.find((x) => x.id === sessionId);
    if (!snapshot?.draftData) return;
    const draft = snapshot.draftData;
    const path = snapshot.filePath;
    setNuhlpbSessions((prev) =>
      prev.map((x) => (x.id === sessionId ? { ...x, saving: true } : x)),
    );
    try {
      await ssbhWriteNuhlpb({
        filePath: path,
        majorVersion: draft.majorVersion,
        minorVersion: draft.minorVersion,
        aimConstraints: draft.aimConstraints,
        orientConstraints: draft.orientConstraints,
      });
      const saved = cloneNuhlpbReadResult(draft);
      setNuhlpbSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId ? { ...s, saving: false, baseData: saved, draftData: saved } : s,
        ),
      );
      toast.success(t("toast.savedNuhlpb"));
    } catch (e) {
      toast.error(String(e));
      setNuhlpbSessions((prev) => prev.map((s) => (s.id === sessionId ? { ...s, saving: false } : s)));
    }
  }, []);

  const resetNuhlpbSession = useCallback((sessionId: string) => {
    setNuhlpbSessions((prev) =>
      prev.map((s) => {
        if (s.id !== sessionId || !s.baseData) return s;
        return { ...s, draftData: cloneNuhlpbReadResult(s.baseData) };
      }),
    );
  }, []);

  const reloadNuhlpbSession = useCallback(async (sessionId: string) => {
    let fp = "";
    setNuhlpbSessions((prev) => {
      const s = prev.find((x) => x.id === sessionId);
      if (!s) return prev;
      fp = s.filePath;
      return prev.map((x) => (x.id === sessionId ? { ...x, loading: true, loadError: null } : x));
    });
    if (!fp) return;
    try {
      const data = await ssbhReadNuhlpb(fp);
      const base = cloneNuhlpbReadResult(data);
      const draft = cloneNuhlpbReadResult(data);
      setNuhlpbSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId ? { ...s, loading: false, loadError: null, baseData: base, draftData: draft } : s,
        ),
      );
      toast.success(t("toast.reloadedNuhlpb"));
    } catch (e) {
      const msg = String(e);
      setNuhlpbSessions((prev) =>
        prev.map((s) => (s.id === sessionId ? { ...s, loading: false, loadError: msg } : s)),
      );
      toast.error(msg);
    }
  }, []);

  const requestCloseNuhlpbSession = useCallback((sessionId: string) => {
    const s = nuhlpbSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (isNuhlpbDraftDirty(s.baseData, s.draftData)) {
      setNuhlpbGuard({ sessionId, action: "close" });
      return;
    }
    setNuhlpbSessions((prev) => prev.filter((x) => x.id !== sessionId));
  }, []);

  const requestReloadNuhlpbSession = useCallback(
    (sessionId: string) => {
      const s = nuhlpbSessionsRef.current.find((x) => x.id === sessionId);
      if (!s) return;
      if (isNuhlpbDraftDirty(s.baseData, s.draftData)) {
        setNuhlpbGuard({ sessionId, action: "reload" });
        return;
      }
      void reloadNuhlpbSession(sessionId);
    },
    [reloadNuhlpbSession],
  );

  const dismissNuhlpbGuard = useCallback(() => {
    setNuhlpbGuard(null);
  }, []);

  const discardNuhlpbGuard = useCallback(() => {
    setNuhlpbGuard((g) => {
      if (!g) return null;
      const { sessionId, action } = g;
      if (action === "close") {
        setNuhlpbSessions((prev) => prev.filter((x) => x.id !== sessionId));
      } else {
        void reloadNuhlpbSession(sessionId);
      }
      return null;
    });
  }, [reloadNuhlpbSession]);

  const saveAndFinishNuhlpbGuard = useCallback(async () => {
    if (!nuhlpbGuard) return;
    const { sessionId, action } = nuhlpbGuard;
    await saveNuhlpbSession(sessionId);
    const s = nuhlpbSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (isNuhlpbDraftDirty(s.baseData, s.draftData)) return;
    setNuhlpbGuard(null);
    if (action === "close") {
      setNuhlpbSessions((prev) => prev.filter((x) => x.id !== sessionId));
    } else {
      void reloadNuhlpbSession(sessionId);
    }
  }, [nuhlpbGuard, saveNuhlpbSession, reloadNuhlpbSession]);

  const registerJnttblZLayer = useCallback((sessionId: string, setZ: (z: number) => void) => {
    jnttblZLayerSettersRef.current.set(sessionId, setZ);
    return () => {
      jnttblZLayerSettersRef.current.delete(sessionId);
    };
  }, []);

  const openJnttblSession = useCallback((filePath: string) => {
    const normalized = filePath.trim().toLowerCase();
    setJnttblSessions((prev) => {
      const existing = prev.find((s) => s.filePath.trim().toLowerCase() === normalized);
      if (existing) {
        const nextZ = ++jnttblZIndexRef.current;
        queueMicrotask(() => {
          const setter = jnttblZLayerSettersRef.current.get(existing.id);
          if (setter) setter(nextZ);
        });
        return prev;
      }
      const id = crypto.randomUUID();
      const nextZ = ++jnttblZIndexRef.current;
      const newSession: JnttblEditorWindowSession = {
        id,
        filePath,
        loading: true,
        saving: false,
        loadError: null,
        baseData: null,
        draftData: null,
        isDirty: false,
        zIndex: nextZ,
      };
      void jnttblReadFile(filePath)
        .then((data) => {
          const doc = readResultToEditorDocument(data);
          const base = cloneJnttblEditorDocument(doc);
          const draft = cloneJnttblEditorDocument(doc);
          setJnttblSessions((p) =>
            p.map((s) =>
              s.id === id
                ? {
                    ...s,
                    loading: false,
                    loadError: null,
                    baseData: base,
                    draftData: draft,
                    isDirty: false,
                  }
                : s,
            ),
          );
        })
        .catch((err) => {
          setJnttblSessions((p) =>
            p.map((s) => (s.id === id ? { ...s, loading: false, loadError: String(err) } : s)),
          );
        });
      return [...prev, newSession];
    });
  }, []);

  const activateJnttblSession = useCallback((sessionId: string) => {
    const nextZ = ++jnttblZIndexRef.current;
    const setter = jnttblZLayerSettersRef.current.get(sessionId);
    if (setter) setter(nextZ);
  }, []);

  const updateJnttblDraft = useCallback((sessionId: string, next: JnttblEditorDocument) => {
    setJnttblSessions((prev) =>
      prev.map((s) =>
        s.id === sessionId
          ? {
              ...s,
              draftData: next,
              isDirty: computeNextJnttblDirtyState({
                wasDirty: s.isDirty,
                base: s.baseData,
                draft: next,
              }),
            }
          : s,
      ),
    );
  }, []);

  const saveJnttblSession = useCallback(async (sessionId: string) => {
    const snapshot = jnttblSessionsRef.current.find((x) => x.id === sessionId);
    if (!snapshot?.draftData) return;
    try {
      assertJnttblValidForSave(snapshot.draftData);
    } catch (e) {
      toast.error(String(e));
      return;
    }
    const draft = snapshot.draftData;
    const path = snapshot.filePath;
    const override = draft.nusktbPathOverride;
    setJnttblSessions((prev) =>
      prev.map((x) => (x.id === sessionId ? { ...x, saving: true } : x)),
    );
    try {
      await jnttblWriteFile({
        filePath: path,
        version: draft.version,
        boneCount: resolveJnttblBoneCountForSave(draft),
        flag: draft.flag,
        entries: draft.entries,
      });
      const fresh = await jnttblReadFile(path);
      const doc = readResultToEditorDocument(fresh);
      const saved = cloneJnttblEditorDocument({
        ...doc,
        nusktbPathOverride: override,
      });
      setJnttblSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? { ...s, saving: false, baseData: saved, draftData: saved, isDirty: false }
            : s,
        ),
      );
      toast.success(t("toast.savedJntt"));
    } catch (e) {
      toast.error(String(e));
      setJnttblSessions((prev) => prev.map((s) => (s.id === sessionId ? { ...s, saving: false } : s)));
    }
  }, []);

  const resetJnttblSession = useCallback((sessionId: string) => {
    setJnttblSessions((prev) =>
      prev.map((s) => {
        if (s.id !== sessionId || !s.baseData) return s;
        return { ...s, draftData: cloneJnttblEditorDocument(s.baseData), isDirty: false };
      }),
    );
  }, []);

  const reloadJnttblSession = useCallback(async (sessionId: string) => {
    let fp = "";
    setJnttblSessions((prev) => {
      const s = prev.find((x) => x.id === sessionId);
      if (!s) return prev;
      fp = s.filePath;
      return prev.map((x) => (x.id === sessionId ? { ...x, loading: true, loadError: null } : x));
    });
    if (!fp) return;
    try {
      const data = await jnttblReadFile(fp);
      const doc = readResultToEditorDocument(data);
      const base = cloneJnttblEditorDocument(doc);
      const draft = cloneJnttblEditorDocument(doc);
      setJnttblSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? { ...s, loading: false, loadError: null, baseData: base, draftData: draft, isDirty: false }
            : s,
        ),
      );
      toast.success(t("toast.reloadedJntt"));
    } catch (e) {
      const msg = String(e);
      setJnttblSessions((prev) =>
        prev.map((s) => (s.id === sessionId ? { ...s, loading: false, loadError: msg } : s)),
      );
      toast.error(msg);
    }
  }, []);

  const requestCloseJnttblSession = useCallback((sessionId: string) => {
    const s = jnttblSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (s.isDirty) {
      setJnttblGuard({ sessionId, action: "close" });
      return;
    }
    setJnttblSessions((prev) => prev.filter((x) => x.id !== sessionId));
  }, []);

  const requestReloadJnttblSession = useCallback(
    (sessionId: string) => {
      const s = jnttblSessionsRef.current.find((x) => x.id === sessionId);
      if (!s) return;
      if (s.isDirty) {
        setJnttblGuard({ sessionId, action: "reload" });
        return;
      }
      void reloadJnttblSession(sessionId);
    },
    [reloadJnttblSession],
  );

  const dismissJnttblGuard = useCallback(() => {
    setJnttblGuard(null);
  }, []);

  const discardJnttblGuard = useCallback(() => {
    setJnttblGuard((g) => {
      if (!g) return null;
      const { sessionId, action } = g;
      if (action === "close") {
        setJnttblSessions((prev) => prev.filter((x) => x.id !== sessionId));
      } else {
        void reloadJnttblSession(sessionId);
      }
      return null;
    });
  }, [reloadJnttblSession]);

  const saveAndFinishJnttblGuard = useCallback(async () => {
    if (!jnttblGuard) return;
    const { sessionId, action } = jnttblGuard;
    await saveJnttblSession(sessionId);
    const s = jnttblSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (s.isDirty) return;
    setJnttblGuard(null);
    if (action === "close") {
      setJnttblSessions((prev) => prev.filter((x) => x.id !== sessionId));
    } else {
      void reloadJnttblSession(sessionId);
    }
  }, [jnttblGuard, saveJnttblSession, reloadJnttblSession]);

  const registerEffectProjectZLayer = useCallback((sessionId: string, setZ: (z: number) => void) => {
    effectProjectZLayerSettersRef.current.set(sessionId, setZ);
    return () => {
      effectProjectZLayerSettersRef.current.delete(sessionId);
    };
  }, []);

  const closeEffectProjectSessionImmediately = useCallback((sessionId: string) => {
    effectProjectAuxiliaryCacheRef.current.cancelSession(sessionId);
    setEffectProjectSessions((prev) => prev.filter((x) => x.id !== sessionId));
  }, []);

  const startAuxiliaryScanForEffectProject = useCallback((sessionId: string, filePath: string) => {
    effectProjectAuxiliaryCacheRef.current.startScan({
      sessionId,
      effectProjectPath: filePath,
      onUpdate: (auxiliary) => {
        setEffectProjectSessions((prev) =>
          prev.map((session) => (session.id === sessionId ? { ...session, auxiliary } : session)),
        );
      },
    });
  }, []);

  const openEffectProjectSession = useCallback((filePath: string) => {
    const normalized = filePath.trim().toLowerCase();
    setEffectProjectSessions((prev) => {
      const existing = prev.find((s) => s.filePath.trim().toLowerCase() === normalized);
      if (existing) {
        const nextZ = ++effectProjectZIndexRef.current;
        queueMicrotask(() => {
          const setter = effectProjectZLayerSettersRef.current.get(existing.id);
          if (setter) setter(nextZ);
        });
        return prev;
      }
      const id = crypto.randomUUID();
      const nextZ = ++effectProjectZIndexRef.current;
      const newSession: EffectProjectEditorWindowSession = {
        id,
        filePath,
        loading: true,
        saving: false,
        loadError: null,
        baseData: null,
        draftData: null,
        draftSyncGeneration: 0,
        isDirty: false,
        zIndex: nextZ,
        auxiliary: createIdleAuxiliarySnapshot(),
      };
      void effectProjectReadFile(filePath)
        .then((data) => {
          const base = cloneEffectProjectDocument(data);
          const draft = cloneEffectProjectDocument(data);
          setEffectProjectSessions((p) =>
            p.map((s) =>
              s.id === id
                ? {
                    ...s,
                    loading: false,
                    loadError: null,
                    baseData: base,
                    draftData: draft,
                    draftSyncGeneration: 1,
                    isDirty: false,
                    auxiliary: createIdleAuxiliarySnapshot(),
                  }
                : s,
            ),
          );
          queueMicrotask(() => {
            startAuxiliaryScanForEffectProject(id, filePath);
          });
        })
        .catch((err) => {
          setEffectProjectSessions((p) =>
            p.map((s) => (s.id === id ? { ...s, loading: false, loadError: String(err) } : s)),
          );
        });
      return [...prev, newSession];
    });
  }, [startAuxiliaryScanForEffectProject]);

  const activateEffectProjectSession = useCallback((sessionId: string) => {
    const nextZ = ++effectProjectZIndexRef.current;
    const setter = effectProjectZLayerSettersRef.current.get(sessionId);
    if (setter) setter(nextZ);
  }, []);

  const updateEffectProjectDraft = useCallback((sessionId: string, next: EffectProjectEditorDocument) => {
    startEffectProjectTransition(() => {
      setEffectProjectSessions((prev) =>
        prev.map((s) => {
          if (s.id !== sessionId) return s;
          return {
            ...s,
            draftData: next,
            isDirty: computeNextEffectProjectDirtyState({
              base: s.baseData,
              draft: next,
            }),
          };
        }),
      );
    });
  }, [startEffectProjectTransition]);

  const saveEffectProjectSession = useCallback(async (sessionId: string, forcedDraft?: EffectProjectEditorDocument) => {
    const snapshot = effectProjectSessionsRef.current.find((x) => x.id === sessionId);
    if (!snapshot) return;
    const draft = forcedDraft ?? snapshot.draftData;
    if (!draft) return;
    const sortedForSave = sortEffectProjectRowsByEffectProjectIdAscending(cloneEffectProjectDocument(draft));
    try {
      assertEffectProjectValidForSave(sortedForSave);
    } catch (e) {
      toast.error(String(e));
      return;
    }
    const path = snapshot.filePath;
    setEffectProjectSessions((prev) => prev.map((x) => (x.id === sessionId ? { ...x, saving: true } : x)));
    try {
      await effectProjectWriteFile({ filePath: path, document: sortedForSave });
      const fresh = await effectProjectReadFile(path);
      const saved = cloneEffectProjectDocument(fresh);
      setEffectProjectSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? {
                ...s,
                saving: false,
                baseData: saved,
                draftData: saved,
                isDirty: false,
                draftSyncGeneration: (s.draftSyncGeneration ?? 0) + 1,
              }
            : s,
        ),
      );
      toast.success(t("toast.savedEffectProject"));
    } catch (e) {
      toast.error(String(e));
      setEffectProjectSessions((prev) => prev.map((s) => (s.id === sessionId ? { ...s, saving: false } : s)));
    }
  }, []);

  const resetEffectProjectSession = useCallback((sessionId: string) => {
    setEffectProjectSessions((prev) =>
      prev.map((s) => {
        if (s.id !== sessionId || !s.baseData) return s;
        return {
          ...s,
          draftData: cloneEffectProjectDocument(s.baseData),
          isDirty: false,
          draftSyncGeneration: (s.draftSyncGeneration ?? 0) + 1,
        };
      }),
    );
  }, []);

  const reloadEffectProjectSession = useCallback(async (sessionId: string) => {
    let fp = "";
    effectProjectAuxiliaryCacheRef.current.cancelSession(sessionId);
    setEffectProjectSessions((prev) => {
      const s = prev.find((x) => x.id === sessionId);
      if (!s) return prev;
      fp = s.filePath;
      return prev.map((x) =>
        x.id === sessionId
          ? { ...x, loading: true, loadError: null, auxiliary: createIdleAuxiliarySnapshot() }
          : x,
      );
    });
    if (!fp) return;
    try {
      const data = await effectProjectReadFile(fp);
      const base = cloneEffectProjectDocument(data);
      const draft = cloneEffectProjectDocument(data);
      setEffectProjectSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? {
                ...s,
                loading: false,
                loadError: null,
                baseData: base,
                draftData: draft,
                isDirty: false,
                draftSyncGeneration: (s.draftSyncGeneration ?? 0) + 1,
                auxiliary: createIdleAuxiliarySnapshot(),
              }
            : s,
        ),
      );
      queueMicrotask(() => {
        startAuxiliaryScanForEffectProject(sessionId, fp);
      });
      toast.success(t("toast.reloadedEffectProject"));
    } catch (e) {
      const msg = String(e);
      setEffectProjectSessions((prev) =>
        prev.map((s) => (s.id === sessionId ? { ...s, loading: false, loadError: msg } : s)),
      );
      toast.error(msg);
    }
  }, [startAuxiliaryScanForEffectProject]);

  const requestCloseEffectProjectSession = useCallback((sessionId: string) => {
    const s = effectProjectSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (s.isDirty) {
      setEffectProjectGuard({ sessionId, action: "close" });
      return;
    }
    closeEffectProjectSessionImmediately(sessionId);
  }, [closeEffectProjectSessionImmediately]);

  const requestReloadEffectProjectSession = useCallback(
    (sessionId: string) => {
      const s = effectProjectSessionsRef.current.find((x) => x.id === sessionId);
      if (!s) return;
      if (s.isDirty) {
        setEffectProjectGuard({ sessionId, action: "reload" });
        return;
      }
      void reloadEffectProjectSession(sessionId);
    },
    [reloadEffectProjectSession],
  );

  const dismissEffectProjectGuard = useCallback(() => {
    setEffectProjectGuard(null);
  }, []);

  const discardEffectProjectGuard = useCallback(() => {
    setEffectProjectGuard((g) => {
      if (!g) return null;
      const { sessionId, action } = g;
      if (action === "close") {
        closeEffectProjectSessionImmediately(sessionId);
      } else {
        void reloadEffectProjectSession(sessionId);
      }
      return null;
    });
  }, [closeEffectProjectSessionImmediately, reloadEffectProjectSession]);

  const saveAndFinishEffectProjectGuard = useCallback(async () => {
    if (!effectProjectGuard) return;
    const { sessionId, action } = effectProjectGuard;
    await saveEffectProjectSession(sessionId);
    const s = effectProjectSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (s.isDirty) return;
    setEffectProjectGuard(null);
    if (action === "close") {
      closeEffectProjectSessionImmediately(sessionId);
    } else {
      void reloadEffectProjectSession(sessionId);
    }
  }, [
    closeEffectProjectSessionImmediately,
    effectProjectGuard,
    saveEffectProjectSession,
    reloadEffectProjectSession,
  ]);

  const openNumatbSession = useCallback((filePath: string) => {
    const normalized = filePath.trim().toLowerCase();
    setNumatbSessions((prev) => {
      const existing = prev.find((s) => s.filePath.trim().toLowerCase() === normalized);
      if (existing) {
        const nextZ = ++numatbZIndexRef.current;
        return prev.map((s) => (s.id === existing.id ? { ...s, zIndex: nextZ } : s));
      }
      const id = crypto.randomUUID();
      const nextZ = ++numatbZIndexRef.current;
      const pathProfile = detectNumatbProfileFromPath(filePath);
      const newSession: NumatbEditorWindowSession = {
        id,
        filePath,
        primaryProfile: pathProfile,
        loading: true,
        saving: false,
        loadError: null,
        baseData: null,
        draftData: null,
        isDirty: false,
        zIndex: nextZ,
      };
      void ssbhTemplateReadNumatb(filePath)
        .then((data) => {
          // Content wins: any non-empty shader_label → nust, else maya.
          const contentProfile = detectNumatbProfileFromMatl(data);
          const bundle = buildNumatbModalBundleFromLoadedFile(data, contentProfile);
          const base = cloneNumatbBundle(bundle);
          const draft = cloneNumatbBundle(bundle);
          setNumatbSessions((p) =>
            p.map((s) =>
              s.id === id
                ? {
                    ...s,
                    primaryProfile: contentProfile,
                    loading: false,
                    loadError: null,
                    baseData: base,
                    draftData: draft,
                    isDirty: false,
                  }
                : s,
            ),
          );
        })
        .catch((err) => {
          setNumatbSessions((p) =>
            p.map((s) => (s.id === id ? { ...s, loading: false, loadError: String(err) } : s)),
          );
        });
      return [...prev, newSession];
    });
  }, []);

  const activateNumatbSession = useCallback((sessionId: string) => {
    setNumatbSessions((prev) => {
      const nextZ = ++numatbZIndexRef.current;
      return prev.map((s) => (s.id === sessionId ? { ...s, zIndex: nextZ } : s));
    });
  }, []);

  const updateNumatbDraft = useCallback((sessionId: string, next: NumatbModalBundle) => {
    startNumatbTransition(() => {
      setNumatbSessions((prev) =>
        prev.map((s) => (s.id === sessionId ? { ...s, draftData: next, isDirty: true } : s)),
      );
    });
  }, [startNumatbTransition]);

  const saveNumatbSession = useCallback(async (sessionId: string) => {
    const snapshot = numatbSessionsRef.current.find((x) => x.id === sessionId);
    if (!snapshot?.draftData) return;
    const draft = snapshot.draftData;
    const path = snapshot.filePath;
    const matl =
      snapshot.primaryProfile === "maya"
        ? ensureMatlDataSerdeFields(draft.mayaFile)
        : ensureMatlDataSerdeFields(draft.nustFile);
    setNumatbSessions((prev) => prev.map((x) => (x.id === sessionId ? { ...x, saving: true } : x)));
    try {
      await ssbhTemplateWriteNumatb(path, matl);
      const savedBundle = cloneNumatbBundle(draft);
      setNumatbSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? {
                ...s,
                saving: false,
                baseData: savedBundle,
                draftData: savedBundle,
                isDirty: false,
              }
            : s,
        ),
      );
      toast.success(t("toast.savedNumatb"));
    } catch (e) {
      toast.error(String(e));
      setNumatbSessions((prev) => prev.map((s) => (s.id === sessionId ? { ...s, saving: false } : s)));
    }
  }, []);

  const resetNumatbSession = useCallback((sessionId: string) => {
    setNumatbSessions((prev) =>
      prev.map((s) => {
        if (s.id !== sessionId || !s.baseData) return s;
        return { ...s, draftData: cloneNumatbBundle(s.baseData), isDirty: false };
      }),
    );
  }, []);

  const reloadNumatbSession = useCallback(async (sessionId: string) => {
    let fp = "";
    setNumatbSessions((prev) => {
      const s = prev.find((x) => x.id === sessionId);
      if (!s) return prev;
      fp = s.filePath;
      return prev.map((x) => (x.id === sessionId ? { ...x, loading: true, loadError: null } : x));
    });
    if (!fp) return;
    try {
      const data = await ssbhTemplateReadNumatb(fp);
      const contentProfile = detectNumatbProfileFromMatl(data);
      const bundle = buildNumatbModalBundleFromLoadedFile(data, contentProfile);
      const base = cloneNumatbBundle(bundle);
      const draft = cloneNumatbBundle(bundle);
      setNumatbSessions((prev) =>
        prev.map((s) =>
          s.id === sessionId
            ? {
                ...s,
                primaryProfile: contentProfile,
                loading: false,
                loadError: null,
                baseData: base,
                draftData: draft,
                isDirty: false,
              }
            : s,
        ),
      );
      toast.success(t("toast.reloadedNumatb"));
    } catch (e) {
      const msg = String(e);
      setNumatbSessions((prev) =>
        prev.map((s) => (s.id === sessionId ? { ...s, loading: false, loadError: msg } : s)),
      );
      toast.error(msg);
    }
  }, []);

  const requestCloseNumatbSession = useCallback((sessionId: string) => {
    const s = numatbSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (s.isDirty) {
      setNumatbGuard({ sessionId, action: "close" });
      return;
    }
    setNumatbSessions((prev) => prev.filter((x) => x.id !== sessionId));
  }, []);

  const requestReloadNumatbSession = useCallback(
    (sessionId: string) => {
      const s = numatbSessionsRef.current.find((x) => x.id === sessionId);
      if (!s) return;
      if (s.isDirty) {
        setNumatbGuard({ sessionId, action: "reload" });
        return;
      }
      void reloadNumatbSession(sessionId);
    },
    [reloadNumatbSession],
  );

  const dismissNumatbGuard = useCallback(() => {
    setNumatbGuard(null);
  }, []);

  const discardNumatbGuard = useCallback(() => {
    setNumatbGuard((g) => {
      if (!g) return null;
      const { sessionId, action } = g;
      if (action === "close") {
        setNumatbSessions((prev) => prev.filter((x) => x.id !== sessionId));
      } else {
        void reloadNumatbSession(sessionId);
      }
      return null;
    });
  }, [reloadNumatbSession]);

  const saveAndFinishNumatbGuard = useCallback(async () => {
    if (!numatbGuard) return;
    const { sessionId, action } = numatbGuard;
    await saveNumatbSession(sessionId);
    const s = numatbSessionsRef.current.find((x) => x.id === sessionId);
    if (!s) return;
    if (s.isDirty) {
      return;
    }
    setNumatbGuard(null);
    if (action === "close") {
      setNumatbSessions((prev) => prev.filter((x) => x.id !== sessionId));
    } else {
      void reloadNumatbSession(sessionId);
    }
  }, [numatbGuard, saveNumatbSession, reloadNumatbSession]);

  const handleFileSelect = useCallback(
    (node: TestTreeNode | null) => {
      if (!node || node.isDir) {
        setSelectedId(node?.id ?? null);
        return;
      }

      const lower = node.name.toLowerCase();
      if (lower.endsWith(".numdlb")) {
        setSelectedId(node.id);
        openNumdlbSession(node.path);
        return;
      }

      if (lower.endsWith(".nuhlpb")) {
        setSelectedId(node.id);
        openNuhlpbSession(node.path);
        return;
      }

      if (lower.endsWith(".jnttbl")) {
        setSelectedId(node.id);
        openJnttblSession(node.path);
        return;
      }

      if (lower.endsWith(".numatb")) {
        setSelectedId(node.id);
        openNumatbSession(node.path);
        return;
      }

      if (!lower.endsWith(".json")) {
        setSelectedId(node.id);
        return;
      }

      if (hasUnsavedChanges && selectedJsonPath !== node.path) {
        setPendingJsonPath(node.path);
        setShowUnsavedDialog(true);
        return;
      }

      setSelectedJsonPath(node.path);
      setSelectedId(node.id);
    },
    [hasUnsavedChanges, selectedJsonPath, openNumdlbSession, openNuhlpbSession, openJnttblSession, openNumatbSession],
  );

  return (
    <div className="flex h-full min-h-0 flex-col bg-background text-xs overflow-hidden">
      <div className="shrink-0">
        <TestEditorToolbar
        filesVisible={filesVisible}
        toggleFiles={() => setFilesVisible(visible => !visible)}
        dirtyCount={dirtyPackList.length}
        currentDir={currentDir}
        folderStoreKey={TEST_EDITOR_FOLDER_STORE_KEY}
        isLoading={isLoading}
        hasDirtyFolders={hasDirtyFolders}
        onPickFolder={loadFolder}
        onRefresh={refreshFolder}
        onOpenWorkspaceLayout={() => setIsWorkspaceLayoutOpen(true)}
        onRepack={openRepackChangesDialog}
        onClearDirty={() => setDirtyPacks(new Map())}
      />
      </div>

      <div className="flex-1 min-h-0 p-2 overflow-hidden">
        <TestEditorWorkspaceArea
          filesVisible={filesVisible}
          folderStoreKey={TEST_EDITOR_FOLDER_STORE_KEY}
          currentDir={currentDir}
          fileTreeData={fileTreeData}
          onFileSelect={handleFileSelect}
          selectedId={selectedId}
          searchTerm={searchTerm}
          onSearchChange={setSearchTerm}
          onPickFolder={loadFolder}
          onRefresh={refreshFolder}
          isLoading={isLoading}
          selectedJsonPath={selectedJsonPath}
          hasUnsavedChanges={hasUnsavedChanges}
          workspaceTreeData={treeData}
          dirtyPacks={dirtyPackList}
          obModPath={obModPath}
          onRequestFhm2dRepack={requestFhm2dRepack}
          onPackMutated={handlePackMutated}
          onPackRepacked={handleRepackSuccess}
          starredPathSet={starredPathSet}
          onToggleStar={toggleStar}
          viewOptions={viewOptions}
          onViewOptionsChange={setViewOptions}
          mscWorkspaceFolderPath={mscWorkspaceFolderPath}
          onMscWorkspaceFolderChange={handleMscWorkspaceFolderChange}
          onUnsavedChanges={setHasUnsavedChanges}
          onRevealTreeFolder={revealInTreeByPath}
          onOpenAsEffectProject={openEffectProjectSession}
          workspaceDocument={workspaceLayout.document}
          workspaceRouteRoots={workspaceLayout.routeRoots}
        />
      </div>

      <ListeningRepackDialog
        open={isRepackDialogOpen}
        onOpenChange={handleRepackDialogOpenChange}
        dirtyPacks={repackDialogPacks ?? dirtyPackList}
        modFolderPath={obModPath || undefined}
        onPackRepacked={handleRepackSuccess}
        onComplete={handleRepackComplete}
      />

      <WorkspaceLayoutDialog
        open={isWorkspaceLayoutOpen}
        controller={workspaceLayout}
        onOpenChange={setIsWorkspaceLayoutOpen}
      />

      <AlertDialog open={showUnsavedDialog} onOpenChange={setShowUnsavedDialog}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("unsaved.title")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("unsaved.fileDescription")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel onClick={handleCancelSelection}>{t("unsaved.cancel")}</AlertDialogCancel>
            <AlertDialogAction onClick={handleDiscardChanges}>{t("unsaved.discardChanges")}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <NumdlbEditorModalHost
        sessions={numdlbSessions}
        onActivateSession={activateNumdlbSession}
        onCloseRequest={requestCloseNumdlbSession}
        onReloadRequest={requestReloadNumdlbSession}
        onDraftChange={updateNumdlbDraft}
        onSave={saveNumdlbSession}
        onReset={resetNumdlbSession}
      />

      <AlertDialog
        open={numdlbGuard !== null}
        onOpenChange={(open) => {
          if (!open) setNumdlbGuard(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("unsaved.numdlbTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {numdlbGuard?.action === "close"
                ? t("unsaved.closeHint")
                : t("unsaved.reloadHint")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="flex-col gap-2 sm:flex-row sm:justify-end">
            <AlertDialogCancel type="button" onClick={dismissNumdlbGuard}>
              {t("unsaved.cancel")}
            </AlertDialogCancel>
            <Button type="button" variant="outline" onClick={discardNumdlbGuard}>
              {t("unsaved.discard")}
            </Button>
            <Button type="button" onClick={() => void saveAndFinishNumdlbGuard()}>
              {numdlbGuard?.action === "close" ? t("unsaved.saveAndClose") : t("unsaved.saveAndReload")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <NuhlpbEditorModalHost
        sessions={nuhlpbSessions}
        onActivateSession={activateNuhlpbSession}
        onCloseRequest={requestCloseNuhlpbSession}
        onReloadRequest={requestReloadNuhlpbSession}
        onDraftChange={updateNuhlpbDraft}
        onSave={saveNuhlpbSession}
        onReset={resetNuhlpbSession}
      />

      <AlertDialog
        open={nuhlpbGuard !== null}
        onOpenChange={(open) => {
          if (!open) setNuhlpbGuard(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("unsaved.nuhlpbTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {nuhlpbGuard?.action === "close"
                ? t("unsaved.closeHint")
                : t("unsaved.reloadHint")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="flex-col gap-2 sm:flex-row sm:justify-end">
            <AlertDialogCancel type="button" onClick={dismissNuhlpbGuard}>
              {t("unsaved.cancel")}
            </AlertDialogCancel>
            <Button type="button" variant="outline" onClick={discardNuhlpbGuard}>
              {t("unsaved.discard")}
            </Button>
            <Button type="button" onClick={() => void saveAndFinishNuhlpbGuard()}>
              {nuhlpbGuard?.action === "close" ? t("unsaved.saveAndClose") : t("unsaved.saveAndReload")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <NumatbEditorModalHost
        sessions={numatbSessions}
        onActivateSession={activateNumatbSession}
        onCloseRequest={requestCloseNumatbSession}
        onReloadRequest={requestReloadNumatbSession}
        onDraftChange={updateNumatbDraft}
        onSave={saveNumatbSession}
        onReset={resetNumatbSession}
      />

      <AlertDialog
        open={numatbGuard !== null}
        onOpenChange={(open) => {
          if (!open) setNumatbGuard(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("unsaved.numatbTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {numatbGuard?.action === "close"
                ? t("unsaved.closeHint")
                : t("unsaved.reloadHint")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="flex-col gap-2 sm:flex-row sm:justify-end">
            <AlertDialogCancel type="button" onClick={dismissNumatbGuard}>
              {t("unsaved.cancel")}
            </AlertDialogCancel>
            <Button type="button" variant="outline" onClick={discardNumatbGuard}>
              {t("unsaved.discard")}
            </Button>
            <Button type="button" onClick={() => void saveAndFinishNumatbGuard()}>
              {numatbGuard?.action === "close" ? t("unsaved.saveAndClose") : t("unsaved.saveAndReload")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <JnttblEditorModalHost
        sessions={jnttblSessions}
        onRegisterZLayer={registerJnttblZLayer}
        onActivateSession={activateJnttblSession}
        onCloseRequest={requestCloseJnttblSession}
        onReloadRequest={requestReloadJnttblSession}
        onDraftChange={updateJnttblDraft}
        onSave={saveJnttblSession}
        onReset={resetJnttblSession}
      />

      <AlertDialog
        open={jnttblGuard !== null}
        onOpenChange={(open) => {
          if (!open) setJnttblGuard(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("unsaved.jnttTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {jnttblGuard?.action === "close"
                ? t("unsaved.closeHint")
                : t("unsaved.reloadHint")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="flex-col gap-2 sm:flex-row sm:justify-end">
            <AlertDialogCancel type="button" onClick={dismissJnttblGuard}>
              {t("unsaved.cancel")}
            </AlertDialogCancel>
            <Button type="button" variant="outline" onClick={discardJnttblGuard}>
              {t("unsaved.discard")}
            </Button>
            <Button type="button" onClick={() => void saveAndFinishJnttblGuard()}>
              {jnttblGuard?.action === "close" ? t("unsaved.saveAndClose") : t("unsaved.saveAndReload")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <EffectProjectEditorModalHost
        sessions={effectProjectSessions}
        onRegisterZLayer={registerEffectProjectZLayer}
        onActivateSession={activateEffectProjectSession}
        onCloseRequest={requestCloseEffectProjectSession}
        onReloadRequest={requestReloadEffectProjectSession}
        onDraftChange={updateEffectProjectDraft}
        onSave={saveEffectProjectSession}
        onReset={resetEffectProjectSession}
      />

      <AlertDialog
        open={effectProjectGuard !== null}
        onOpenChange={(open) => {
          if (!open) setEffectProjectGuard(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("unsaved.effectProjectTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {effectProjectGuard?.action === "close"
                ? t("unsaved.closeHint")
                : t("unsaved.reloadHint")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="flex-col gap-2 sm:flex-row sm:justify-end">
            <AlertDialogCancel type="button" onClick={dismissEffectProjectGuard}>
              {t("unsaved.cancel")}
            </AlertDialogCancel>
            <Button type="button" variant="outline" onClick={discardEffectProjectGuard}>
              {t("unsaved.discard")}
            </Button>
            <Button type="button" onClick={() => void saveAndFinishEffectProjectGuard()}>
              {effectProjectGuard?.action === "close" ? t("unsaved.saveAndClose") : t("unsaved.saveAndReload")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
};

export default TestEditorPage;

