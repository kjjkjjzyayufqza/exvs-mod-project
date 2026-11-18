import {
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { invoke } from "@tauri-apps/api/core";
import { join } from "@tauri-apps/api/path";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Copy,
  Download,
  Eye,
  Image as ImageIcon,
  Link2,
  Loader2,
  Plus,
  RefreshCw,
  Replace,
  Search,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import {
  EditorContextMenuContent,
  EditorContextMenuItem,
  editorContextMenuIconClassName,
  stopEditorContextMenuBubble,
} from "@/components/editor/EditorContextMenu";
import { ContextMenu, ContextMenuTrigger } from "@/components/ui/context-menu";
import {
  getStoredDialogDefaultPath,
  rememberStoredDialogSelection,
} from "@/utils/dialogDefaultPathStore";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewPanel";
import { clearNutexbRgbaCache } from "@/components/ssbh-model-preview/nutexbPreviewCache";
import {
  TextureAddConfirmModal,
  type TextureAddSelection,
} from "@/page/SceneEdit/components/TextureAddConfirmModal";
import { TexturePreviewModal } from "@/page/SceneEdit/components/TexturePreviewModal";
import { TextureReplaceModal } from "@/page/SceneEdit/components/TextureReplaceModal";
import type { DdsFormat } from "@/page/SceneEdit/components/TextureFormatSelect";
import {
  convertImageToNutexb,
  exportNutexbToPng,
  reencodeNutexbWithFormat,
  replaceNutexbInPlace,
} from "@/page/SceneEdit/utils/sceneTextureConvert";
import {
  analyzeTextureAddCandidates,
  findTextureEntryForDuplicate,
  invalidateNutexbInternalName,
  type AnalyzedAddCandidate,
  type RawAddFile,
} from "@/page/SceneEdit/utils/sceneTextureAddPlan";
import {
  clearSceneTextureThumbnailCache,
  ensureSceneTextureThumbnailDataUrl,
  getSceneTextureThumbnailDataUrl,
  lookupSceneTextureData,
  tryCacheThumbnailFromMap,
} from "@/page/SceneEdit/utils/sceneTextureThumbnail";
import type { SceneTextureDecodeContext } from "@/page/SceneEdit/utils/sceneTextureDecode";
import type { TextureManagerEntry } from "@/page/SceneEdit/store/sceneTextureManagerStore";
import type { NutexbTextureDataMap } from "@/page/SceneEdit/hooks/useSceneTextureLoader";
import {
  addUnitModelNutexb,
  listUnitModelTextures,
  registerUnitModelPoolOrphans,
  removeUnitModelNutexb,
  unitTextureToManagerEntry,
  type UnitModelTextureEntry,
  type UnitModelTextureInventory,
} from "../utils/unitModelTextureService";
import type { UnitModelTextureFormatAdapter, UnitModelTexturePanelInventory } from "../utils/unitModelTextureFormatAdapter";
import { getBaseName, inferUnitModelStructurePath } from "../utils/unitModelRepackService";
import {
  UNIT_MODEL_ADD_TEXTURE_DIALOG_PATH_KEY,
  UNIT_MODEL_BATCH_EXPORT_TEXTURES_DIALOG_PATH_KEY,
  UNIT_MODEL_EXPORT_TEXTURE_DIALOG_PATH_KEY,
  UNIT_MODEL_REPLACE_TEXTURE_DIALOG_PATH_KEY,
} from "../utils/unitModelEditorSettings";
import {
  addExvsCommonTexture,
  isExvsCommonModelRoot,
  removeExvsCommonTexture,
} from "../utils/exvsCommonService";

const ASYNC_THUMB_CONCURRENCY = 4;
const UNIT_TEXTURES_CHANGED_EVENT = "unit-model-textures-changed";
const UNIT_TEXTURE_ROW_ESTIMATE_SIZE = 64;

type Props = {
  unitRoot: string | null;
  /** When true, fills the parent panel (left Textures tab) instead of a fixed min height card. */
  embedded?: boolean;
  /** When set, scroll to + highlight the texture with this filename (basename, case-insensitive). */
  focusTextureFilename?: string | null;
  /** Open the numatb that references a texture, given a numatb basename (from `referencedBy`). */
  onOpenReferencingNumatb?: (numatbBasename: string) => void;
  formatAdapter?: UnitModelTextureFormatAdapter;
  disabled?: boolean;
  beforeMutate?: () => Promise<boolean>;
  onBusyChange?: (busy: boolean) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onMutated?: () => void;
};

function inferLoadedRoot(preview: ReturnType<typeof useSsbhModelPreview>): string | null {
  const active = preview.previewInstances.find((inst) => inst.id === preview.activePreviewInstanceId);
  const bundle = active?.bundle ?? preview.previewInstances[0]?.bundle ?? preview.bundle;
  if (!bundle || bundle.sourceKind !== "disk") return null;
  return bundle.rootFolder || null;
}

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  return `${(kb / 1024).toFixed(2)} MB`;
}

function textureDims(texture: UnitModelTextureEntry): string {
  return texture.width > 0 && texture.height > 0 ? `${texture.width}x${texture.height}` : "-";
}

function emitUnitTexturesChanged(): void {
  window.dispatchEvent(new CustomEvent(UNIT_TEXTURES_CHANGED_EVENT));
}

export function UnitModelTexturePanel({
  unitRoot,
  embedded = false,
  focusTextureFilename = null,
  onOpenReferencingNumatb,
  formatAdapter,
  disabled = false,
  beforeMutate,
  onBusyChange,
  onDirtyChange,
  onMutated,
}: Props) {
  const { t } = useTranslation("unit-texture-panel");
  const focusKey = (focusTextureFilename ?? "").toLowerCase();
  const preview = useSsbhModelPreview();
  const loadedRoot = inferLoadedRoot(preview);
  const activeRoot = unitRoot ?? loadedRoot;
  const isExvsCommon = !formatAdapter && isExvsCommonModelRoot(activeRoot);
  const inferredStructurePath = useMemo(() => {
    if (formatAdapter) return null;
    if (!activeRoot) return null;
    try {
      return inferUnitModelStructurePath(activeRoot);
    } catch {
      return null;
    }
  }, [activeRoot, formatAdapter]);
  const structurePath = formatAdapter?.manifestPath ?? inferredStructurePath;
  const decodeContext = useMemo<SceneTextureDecodeContext>(
    () => ({ sourceKind: "disk", sessionId: null, maxDimension: 64, resolvePreviewDataUrl: formatAdapter?.previewDataUrl }),
    [formatAdapter],
  );
  const previewDecodeContext = useMemo<SceneTextureDecodeContext>(
    () => ({ sourceKind: "disk", sessionId: null, maxDimension: null, resolvePreviewDataUrl: formatAdapter?.previewDataUrl }),
    [formatAdapter],
  );
  const textureDataMap = preview.textureDataMap as unknown as NutexbTextureDataMap;
  const [inventory, setInventory] = useState<UnitModelTexturePanelInventory | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState<"add" | "register" | "replace" | "remove" | "export" | "batchExport" | "format" | null>(null);
  const [previewEntry, setPreviewEntry] = useState<TextureManagerEntry | null>(null);
  const [previewFormatDirty, setPreviewFormatDirty] = useState(false);
  const [replaceTarget, setReplaceTarget] = useState<TextureManagerEntry | null>(null);
  const [addCandidates, setAddCandidates] = useState<AnalyzedAddCandidate[] | null>(null);
  const [addAnalyzing, setAddAnalyzing] = useState(false);
  const [convertProgress, setConvertProgress] = useState<{ done: number; total: number } | null>(null);
  const [batchExportProgress, setBatchExportProgress] = useState<{ done: number; total: number } | null>(null);
  const [, bumpThumbnailCache] = useReducer((value: number) => value + 1, 0);
  const textureListRef = useRef<HTMLDivElement | null>(null);
  const deferredSearchQuery = useDeferredValue(searchQuery);
  useEffect(() => { onBusyChange?.(busy !== null || addAnalyzing); }, [busy, addAnalyzing, onBusyChange]);
  useEffect(() => { onDirtyChange?.(addCandidates !== null || replaceTarget !== null || previewFormatDirty); }, [addCandidates, replaceTarget, previewFormatDirty, onDirtyChange]);
  useEffect(() => () => { onBusyChange?.(false); onDirtyChange?.(false); }, [onBusyChange, onDirtyChange]);
  const canMutate = useCallback(async () => !disabled && busy === null && (!beforeMutate || await beforeMutate()), [disabled, busy, beforeMutate]);

  const managerEntries = useMemo<TextureManagerEntry[]>(
    () => inventory?.textures.map(unitTextureToManagerEntry) ?? [],
    [inventory],
  );
  const selectedTexture = useMemo(
    () => inventory?.textures.find((texture) => texture.id === selectedId) ?? null,
    [inventory, selectedId],
  );
  const filteredTextures = useMemo(() => {
    const textures = inventory?.textures ?? [];
    const q = deferredSearchQuery.trim().toLowerCase();
    if (!q) return textures;
    return textures.filter((texture) => {
      return (
        texture.filename.toLowerCase().includes(q) ||
        texture.internalName?.toLowerCase().includes(q) ||
        texture.referencedBy.some((ref) => ref.toLowerCase().includes(q))
      );
    });
  }, [deferredSearchQuery, inventory]);
  const getTextureListScrollElement = useCallback(() => textureListRef.current, []);
  const textureRowVirtualizer = useVirtualizer({
    count: filteredTextures.length,
    getScrollElement: getTextureListScrollElement,
    getItemKey: (index) => filteredTextures[index]?.id ?? index,
    estimateSize: () => UNIT_TEXTURE_ROW_ESTIMATE_SIZE,
    overscan: 8,
  });
  const focusedTextureIndex = useMemo(() => {
    if (!focusKey) return -1;
    return filteredTextures.findIndex((texture) => texture.filename.toLowerCase() === focusKey);
  }, [filteredTextures, focusKey]);

  useEffect(() => {
    if (focusedTextureIndex < 0) return;
    textureRowVirtualizer.scrollToIndex(focusedTextureIndex, { align: "center" });
  }, [focusedTextureIndex, textureRowVirtualizer]);

  const refreshInventory = useCallback(async () => {
    if (!activeRoot || !structurePath) {
      setInventory(null);
      return null;
    }
    setLoading(true);
    try {
      const next = formatAdapter ? await formatAdapter.list() : await listUnitModelTextures(activeRoot, structurePath);
      setInventory(next);
      setSelectedId((prev) => {
        if (prev && next.textures.some((texture) => texture.id === prev)) return prev;
        return null;
      });
      return next;
    } catch (error) {
      toast.error(t("errors.listFailed"), { description: String(error) });
      return null;
    } finally {
      setLoading(false);
    }
  }, [activeRoot, structurePath, formatAdapter]);

  useEffect(() => {
    void refreshInventory();
  }, [refreshInventory]);

  useEffect(() => {
    setSelectedId(null);
  }, [activeRoot]);

  useEffect(() => {
    let cancelled = false;
    let frameId = 0;
    let cursor = 0;
    const textures = (inventory?.textures ?? []).filter((texture) => !texture.unsupportedReason);
    const asyncPaths = new Set<string>();

    const finishAsync = async () => {
      const paths = Array.from(asyncPaths);
      if (paths.length === 0 || cancelled) return;
      let workerCursor = 0;
      const worker = async () => {
        while (!cancelled) {
          const index = workerCursor++;
          if (index >= paths.length) return;
          await ensureSceneTextureThumbnailDataUrl(
            paths[index]!,
            textureDataMap,
            decodeContext,
          );
        }
      };
      await Promise.all(
        Array.from({ length: Math.min(ASYNC_THUMB_CONCURRENCY, paths.length) }, () => worker()),
      );
      if (!cancelled) bumpThumbnailCache();
    };

    const processBatch = () => {
      if (cancelled) return;
      const end = Math.min(cursor + 32, textures.length);
      for (; cursor < end; cursor += 1) {
        const path = textures[cursor]?.path;
        if (!path) continue;
        const cached = tryCacheThumbnailFromMap(path, textureDataMap);
        if (!cached) asyncPaths.add(path);
      }
      if (cursor < textures.length) {
        frameId = requestAnimationFrame(processBatch);
        return;
      }
      bumpThumbnailCache();
      void finishAsync();
    };

    frameId = requestAnimationFrame(processBatch);
    return () => {
      cancelled = true;
      cancelAnimationFrame(frameId);
    };
  }, [inventory, textureDataMap, decodeContext]);

  const reloadPreviewAfterDiskChange = useCallback(async () => {
    clearNutexbRgbaCache();
    clearSceneTextureThumbnailCache();
    bumpThumbnailCache();
    if (!formatAdapter && preview.previewInstances.length > 0) {
      try {
        await preview.reloadCurrentModel();
      } catch (error) {
        toast.error(t("errors.previewReloadFailed"), { description: String(error) });
      }
    }
  }, [preview, formatAdapter]);

  const handleAddTexture = useCallback(async () => {
    if (!(await canMutate())) return;
    if (!activeRoot || !structurePath) {
      toast.error(t("errors.noUnitFolder"));
      return;
    }
    const selected = await open({
      title: t("dialogs.addTitle"),
      multiple: true,
      filters: [{ name: "Textures", extensions: ["nutexb", "png", "dds", "tga"] }],
      defaultPath:
        (await getStoredDialogDefaultPath(UNIT_MODEL_ADD_TEXTURE_DIALOG_PATH_KEY)) ??
        activeRoot ??
        undefined,
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    if (paths.length === 0) return;
    const firstPath = paths[0];
    if (firstPath) {
      await rememberStoredDialogSelection(UNIT_MODEL_ADD_TEXTURE_DIALOG_PATH_KEY, firstPath, "file");
    }

    const files: RawAddFile[] = paths.map((path) => ({
      sourcePath: path,
      filename: getBaseName(path),
    }));
    setAddAnalyzing(true);
    setAddCandidates(
      files.map((file) => ({
        id: file.sourcePath,
        sourcePath: file.sourcePath,
        filename: file.filename,
        nutexbFilename: file.filename.replace(/\.[^.]+$/, ".nutexb"),
        isNutexb: file.filename.toLowerCase().endsWith(".nutexb"),
        internalName: null,
        duplicate: false,
        duplicateReason: null,
        duplicateOf: null,
      })),
    );

    try {
      const analyzed = formatAdapter ? await formatAdapter.analyze(files, managerEntries) : await analyzeTextureAddCandidates(files, managerEntries);
      setAddCandidates(analyzed);
    } catch (error) {
      toast.error(t("errors.analyzeFailed"), { description: String(error) });
    } finally {
      setAddAnalyzing(false);
    }
  }, [activeRoot, structurePath, managerEntries, formatAdapter, canMutate]);

  const handleRegisterPoolOrphans = useCallback(async () => {
    if (!(await canMutate())) return;
    if (!activeRoot || !structurePath) return;
    if (isExvsCommon) {
      toast.message(t("messages.exvsCommonAdd"));
      return;
    }
    setBusy("register");
    try {
      const next = formatAdapter ? await formatAdapter.registerOrphans() : await registerUnitModelPoolOrphans({
        modelRoot: activeRoot,
        structureJsonPath: structurePath,
      });
      setInventory(next);
      onMutated?.();
      emitUnitTexturesChanged();
      const registeredWarning = next.warnings.find((warning) =>
        warning.startsWith("Registered "),
      );
      if (registeredWarning) {
        toast.success(t("messages.registered", { detail: registeredWarning }));
      } else {
        toast.message(t("messages.noOrphans"));
      }
    } catch (error) {
      toast.error(t("errors.registerFailed"), { description: String(error) });
      await refreshInventory();
    } finally {
      setBusy(null);
    }
  }, [activeRoot, isExvsCommon, structurePath, refreshInventory, formatAdapter, canMutate, onMutated]);

  const handleBatchConfirm = useCallback(
    async (selections: TextureAddSelection[]) => {
      if (!activeRoot || !structurePath || selections.length === 0) return;
      if (!(await canMutate())) return;
      setBusy("add");
      setConvertProgress({ done: 0, total: selections.length });
      try {
        if (formatAdapter) {
          setInventory(await formatAdapter.applyAddSelections(selections));
          setConvertProgress({ done: selections.length, total: selections.length });
          await reloadPreviewAfterDiskChange();
          emitUnitTexturesChanged();
          onMutated?.();
          setAddCandidates(null);
          toast.success(t("messages.exportedCount", { count: selections.length }));
          return;
        }
        let done = 0;
        let addedCount = 0;
        let replacedCount = 0;
        let nextInventory: UnitModelTextureInventory | null = null;
        const entriesForLookup = managerEntries;

        for (const { candidate, ddsFormat, replace } of selections) {
          if (replace) {
            const existing = findTextureEntryForDuplicate(entriesForLookup, candidate);
            if (!existing?.nutexbPath) {
              throw new Error(
                existing
                  ? t("errors.cannotRemoveReferenced")
                  : t("errors.cannotRemoveReferenced"),
              );
            }
            await replaceNutexbInPlace({
              sourcePath: candidate.sourcePath,
              targetNutexbPath: existing.nutexbPath,
              ddsFormat,
            });
            invalidateNutexbInternalName(existing.nutexbPath);
            replacedCount += 1;
            done += 1;
            setConvertProgress({ done, total: selections.length });
            continue;
          }

          const sourceNutexbPath = candidate.isNutexb
            ? candidate.sourcePath
            : (
                await convertImageToNutexb({
                  sourcePath: candidate.sourcePath,
                  ddsFormat,
                })
              ).outputNutexbPath;
          if (isExvsCommon) {
            await addExvsCommonTexture({
              modelRoot: activeRoot,
              structureJsonPath: structurePath,
              sourcePath: sourceNutexbPath,
              targetFilename: candidate.nutexbFilename,
            });
            nextInventory = await listUnitModelTextures(activeRoot, structurePath);
          } else {
            nextInventory = await addUnitModelNutexb({
              modelRoot: activeRoot,
              structureJsonPath: structurePath,
              sourcePath: sourceNutexbPath,
              targetFilename: candidate.nutexbFilename,
            });
          }
          invalidateNutexbInternalName(sourceNutexbPath);
          addedCount += 1;
          done += 1;
          setConvertProgress({ done, total: selections.length });
        }

        if (replacedCount > 0) {
          await refreshInventory();
          await reloadPreviewAfterDiskChange();
        } else if (nextInventory) {
          setInventory(nextInventory);
        }
        emitUnitTexturesChanged();
        const summaryParts: string[] = [];
        if (addedCount > 0) summaryParts.push(t("messages.exportedCount", { count: addedCount }));
        if (replacedCount > 0) summaryParts.push(t("messages.exportedCount", { count: replacedCount }));
        toast.success(
          summaryParts.length > 0
            ? summaryParts.join(", ")
            : t("messages.noOrphans"),
        );
      } catch (error) {
        toast.error(t("errors.addFailed"), { description: String(error) });
        await refreshInventory();
      } finally {
        setBusy(null);
        setConvertProgress(null);
        if (!formatAdapter) setAddCandidates(null);
        setAddAnalyzing(false);
        clearSceneTextureThumbnailCache();
        bumpThumbnailCache();
      }
    },
    [activeRoot, isExvsCommon, structurePath, refreshInventory, reloadPreviewAfterDiskChange, managerEntries, formatAdapter, canMutate, onMutated],
  );

  const handleReplaceTexture = useCallback(
    async (entry: TextureManagerEntry, ddsFormat: DdsFormat) => {
      if (!entry.nutexbPath) return;
      if (!(await canMutate())) return;
      setBusy("replace");
      try {
        const selected = await open({
          title: t("dialogs.replaceTitle", { name: entry.filename }),
          multiple: false,
          filters: [{ name: "Textures", extensions: ["nutexb", "png", "dds", "tga"] }],
          defaultPath:
            (await getStoredDialogDefaultPath(UNIT_MODEL_REPLACE_TEXTURE_DIALOG_PATH_KEY)) ??
            activeRoot ??
            undefined,
        });
        if (typeof selected !== "string" || !selected.trim()) return;
        await rememberStoredDialogSelection(
          UNIT_MODEL_REPLACE_TEXTURE_DIALOG_PATH_KEY,
          selected.trim(),
          "file",
        );
        if (formatAdapter) {
          const target = inventory?.textures.find((texture) => texture.path === entry.nutexbPath);
          if (!target) throw new Error("GVS replacement target is no longer present.");
          setInventory(await formatAdapter.replace({ fileIndex: target.fileIndex, sourcePath: selected.trim(), ddsFormat }));
        } else {
          await replaceNutexbInPlace({
            sourcePath: selected.trim(),
            targetNutexbPath: entry.nutexbPath,
            ddsFormat,
          });
        }
        invalidateNutexbInternalName(entry.nutexbPath);
        await refreshInventory();
        await reloadPreviewAfterDiskChange();
        emitUnitTexturesChanged();
        onMutated?.();
        setReplaceTarget(null);
        toast.success(t("messages.replaced", { name: entry.filename }));
      } catch (error) {
        toast.error(t("errors.replaceFailed"), { description: String(error) });
      } finally {
        setBusy(null);
      }
    },
    [refreshInventory, reloadPreviewAfterDiskChange, activeRoot, inventory, formatAdapter, canMutate, onMutated],
  );

  const handleRemoveTexture = useCallback(
    async (texture: UnitModelTextureEntry) => {
      if (!activeRoot || !structurePath) return;
      if (!(await canMutate())) return;
      if (!texture.canRemove) {
        toast.error(t("errors.cannotRemoveReferenced"), {
          description: texture.referencedBy.length
            ? texture.referencedBy.join(", ")
            : t("labels.structureRefs", { count: texture.structureRefCount }),
        });
        return;
      }
      const ok = await confirm(t("dialogs.removeConfirm", { name: texture.filename }), {
        title: t("dialogs.removeTitle"),
        kind: "warning",
      });
      if (!ok) return;
      setBusy("remove");
      try {
        let next: UnitModelTexturePanelInventory;
        if (formatAdapter) {
          next = await formatAdapter.remove(texture.fileIndex);
        } else if (isExvsCommon) {
          await removeExvsCommonTexture({
              modelRoot: activeRoot,
              structureJsonPath: structurePath,
              fileIndex: texture.fileIndex,
          });
          next = await listUnitModelTextures(activeRoot, structurePath);
        } else {
          next = await removeUnitModelNutexb({
              modelRoot: activeRoot,
              structureJsonPath: structurePath,
              fileIndex: texture.fileIndex,
          });
        }
        setInventory(next);
        clearSceneTextureThumbnailCache();
        bumpThumbnailCache();
        emitUnitTexturesChanged();
        onMutated?.();
        toast.success(t("messages.removed", { name: texture.filename }));
      } catch (error) {
        toast.error(t("errors.removeFailed"), { description: String(error) });
      } finally {
        setBusy(null);
      }
    },
    [activeRoot, isExvsCommon, structurePath, formatAdapter, canMutate, onMutated],
  );

  const handleExportTexture = useCallback(async (texture: UnitModelTextureEntry) => {
    setBusy("export");
    try {
      let output: string | null;
      if (formatAdapter) {
        const storedDir = await getStoredDialogDefaultPath(UNIT_MODEL_EXPORT_TEXTURE_DIALOG_PATH_KEY);
        const filename = texture.filename.replace(/\.nutexb$/i, ".png");
        const selected = await save({ title: "Export nutexb to PNG", defaultPath: storedDir ? await join(storedDir, filename) : filename, filters: [{ name: "PNG", extensions: ["png"] }] });
        output = selected?.trim() ? await formatAdapter.exportPng(texture.path, selected.trim()) : null;
        if (output) await rememberStoredDialogSelection(UNIT_MODEL_EXPORT_TEXTURE_DIALOG_PATH_KEY, output, "file");
      } else output = await exportNutexbToPng({
        nutexbPath: texture.path,
        suggestedFilename: texture.filename.replace(/\.nutexb$/i, ".png"),
        dialogPathKey: UNIT_MODEL_EXPORT_TEXTURE_DIALOG_PATH_KEY,
      });
      if (output) toast.success(t("messages.exported", { name: getBaseName(output) }));
    } catch (error) {
      toast.error(t("errors.exportFailed"), { description: String(error) });
    } finally {
      setBusy(null);
    }
  }, [formatAdapter]);

  const handleBatchExportTextures = useCallback(async () => {
    const textures = (inventory?.textures ?? []).filter((texture) => texture.exists && !texture.unsupportedReason);
    if (textures.length === 0) {
      toast.error(t("errors.noTexturesToExport"));
      return;
    }

    const selected = await open({
      title: t("dialogs.batchExportTitle"),
      directory: true,
      multiple: false,
      defaultPath: await getStoredDialogDefaultPath(UNIT_MODEL_BATCH_EXPORT_TEXTURES_DIALOG_PATH_KEY),
    });
    if (typeof selected !== "string" || !selected.trim()) return;

    const outputDir = selected.trim();
    await rememberStoredDialogSelection(
      UNIT_MODEL_BATCH_EXPORT_TEXTURES_DIALOG_PATH_KEY,
      outputDir,
      "directory",
    );
    const usedNames = new Set<string>();
    const outputNameForTexture = (texture: UnitModelTextureEntry) => {
      const baseName = texture.filename.replace(/\.nutexb$/i, ".png");
      let outputName = baseName;
      let suffix = 2;
      while (usedNames.has(outputName.toLowerCase())) {
        outputName = baseName.replace(/\.png$/i, `_${suffix++}.png`);
      }
      usedNames.add(outputName.toLowerCase());
      return outputName;
    };

    setBusy("batchExport");
    setBatchExportProgress({ done: 0, total: textures.length });
    const failures: string[] = [];
    try {
      let done = 0;
      for (const texture of textures) {
        const outputPath = await join(outputDir, outputNameForTexture(texture));
        try {
          if (formatAdapter) await formatAdapter.exportPng(texture.path, outputPath);
          else await invoke("nutexb_export_png", {
            inputPath: texture.path,
            outputPath,
          });
        } catch (error) {
          failures.push(`${texture.filename}: ${String(error)}`);
        } finally {
          done += 1;
          setBatchExportProgress({ done, total: textures.length });
        }
      }

      if (failures.length > 0) {
        toast.error(t("errors.batchExportFailed"), {
          description: t("messages.batchPartial", {
            done: textures.length - failures.length,
            total: textures.length,
            detail: failures[0],
          }),
        });
      } else {
        toast.success(t("messages.exportedCount", { count: textures.length }));
      }
    } finally {
      setBusy(null);
      setBatchExportProgress(null);
    }
  }, [inventory, formatAdapter]);

  const handlePreviewFormatApply = useCallback(
    async (ddsFormat: DdsFormat) => {
      if (!previewEntry?.nutexbPath) return;
      if (!(await canMutate())) return;
      setBusy("format");
      try {
        if (formatAdapter) {
          const target = inventory?.textures.find((texture) => texture.path === previewEntry.nutexbPath);
          if (!target) throw new Error("GVS format target is no longer present.");
          setInventory(await formatAdapter.reencode(target.fileIndex, ddsFormat));
        } else {
        await reencodeNutexbWithFormat({
          nutexbPath: previewEntry.nutexbPath,
          ddsFormat,
          sourceImagePath: previewEntry.sourceImagePath,
        });
        }
        invalidateNutexbInternalName(previewEntry.nutexbPath);
        await refreshInventory();
        await reloadPreviewAfterDiskChange();
        emitUnitTexturesChanged();
        onMutated?.();
        setPreviewEntry((prev) => (prev ? { ...prev, format: ddsFormat } : prev));
      } catch (error) {
        toast.error(t("errors.reencodeFailed"), { description: String(error) });
      } finally {
        setBusy(null);
      }
    },
    [previewEntry, refreshInventory, reloadPreviewAfterDiskChange, inventory, formatAdapter, canMutate, onMutated],
  );

  const copyPath = useCallback(async (texture: UnitModelTextureEntry) => {
    await navigator.clipboard.writeText(texture.path);
    toast.success(t("messages.copiedPath"));
  }, []);

  const openPreview = useCallback((texture: UnitModelTextureEntry) => {
    setSelectedId(texture.id);
    setPreviewEntry(unitTextureToManagerEntry(texture));
  }, []);

  const noRoot = disabled || !activeRoot || !structurePath;

  return (
    <div
      className={cn(
        "flex flex-col bg-background",
        embedded ? "h-full min-h-0" : "min-h-[520px] rounded-md border",
      )}
    >
      <div className="flex items-center gap-2 border-b bg-muted/20 px-2 py-2">
        <div className="relative min-w-0 flex-1">
          <Search className="absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={searchQuery}
            onChange={(event) => setSearchQuery(event.target.value)}
            placeholder={t("labels.searchPlaceholder")}
            className="h-8 pl-7 text-xs"
            disabled={noRoot}
          />
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="h-8 w-8 shrink-0"
          onClick={() => void refreshInventory()}
          disabled={noRoot || loading}
          title={t("actions.refresh")}
        >
          {loading ? <Loader2 className="h-4 w-4 animate-spin" /> : <RefreshCw className="h-4 w-4" />}
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="icon"
          className="h-8 w-8 shrink-0"
          onClick={() => void handleBatchExportTextures()}
          disabled={noRoot || busy !== null || !inventory?.textures.some((texture) => texture.exists && !texture.unsupportedReason)}
          title={
            batchExportProgress
              ? t("progress.exporting", batchExportProgress)
              : t("actions.batchExportPng")
          }
        >
          {busy === "batchExport" ? <Loader2 className="h-4 w-4 animate-spin" /> : <Download className="h-4 w-4" />}
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="icon"
          className="h-8 w-8 shrink-0"
          onClick={() => void handleRegisterPoolOrphans()}
          disabled={noRoot || busy !== null || isExvsCommon}
          title={t("actions.registerOrphans")}
        >
          {busy === "register" ? <Loader2 className="h-4 w-4 animate-spin" /> : <Link2 className="h-4 w-4" />}
        </Button>
        <Button
          type="button"
          variant="default"
          size="icon"
          className="h-8 w-8 shrink-0"
          onClick={() => void handleAddTexture()}
          disabled={noRoot || busy !== null}
          title={t("actions.add")}
        >
          <Plus className="h-4 w-4" />
        </Button>
      </div>

      <div className="border-b px-2 py-2">
        <div className="flex min-w-0 items-center justify-between gap-2">
          <div className="min-w-0">
            <div className="truncate text-[11px] font-semibold">
              {activeRoot ? getBaseName(activeRoot) : t("states.noUnitLoaded")}
            </div>
            <div className="truncate font-mono text-[10px] text-muted-foreground" title={structurePath ?? undefined}>
              {structurePath ?? "-"}
            </div>
          </div>
          <Badge variant="secondary" className="h-5 shrink-0 px-1.5 text-[10px]">
            {inventory?.textures.length ?? 0}
          </Badge>
        </div>
        {inventory?.warnings.length ? (
          <div className="mt-2 flex items-start gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-1 text-[10px] text-amber-700 dark:text-amber-300">
            <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" />
            <span className="line-clamp-2">{inventory.warnings[0]}</span>
          </div>
        ) : null}
      </div>

      <div ref={textureListRef} className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
        {noRoot ? (
          <div className="flex h-32 flex-col items-center justify-center gap-1 text-muted-foreground">
            <ImageIcon className="h-6 w-6 opacity-40" />
            <span className="text-[11px]">{t("states.openFolder")}</span>
          </div>
        ) : loading && !inventory ? (
          <div className="space-y-2 p-2">
            {Array.from({ length: 8 }).map((_, index) => (
              <Skeleton key={index} className="h-12 w-full rounded-md" />
            ))}
          </div>
        ) : filteredTextures.length === 0 ? (
          <div className="flex h-32 flex-col items-center justify-center gap-1 text-muted-foreground">
            <ImageIcon className="h-6 w-6 opacity-40" />
            <span className="text-[11px]">{searchQuery.trim() ? t("states.noMatching") : t("states.noEntries")}</span>
          </div>
        ) : (
          <div className="relative w-full" style={{ height: textureRowVirtualizer.getTotalSize() }}>
            {textureRowVirtualizer.getVirtualItems().map((virtualRow) => {
              const texture = filteredTextures[virtualRow.index];
              if (!texture) return null;
              return (
                <div
                  key={texture.id}
                  ref={textureRowVirtualizer.measureElement}
                  data-index={virtualRow.index}
                  className="absolute left-0 top-0 w-full border-b border-border/50"
                  style={{ transform: `translateY(${virtualRow.start}px)` }}
                >
                  <UnitTextureRow
                    texture={texture}
                    selected={selectedTexture?.id === texture.id}
                    focused={focusKey.length > 0 && texture.filename.toLowerCase() === focusKey}
                    textureDataMap={textureDataMap}
                    onSelect={() => setSelectedId(texture.id)}
                    onPreview={() => openPreview(texture)}
                    onExport={() => void handleExportTexture(texture)}
                    onReplace={() => setReplaceTarget(unitTextureToManagerEntry(texture))}
                    onRemove={() => void handleRemoveTexture(texture)}
                    onCopyPath={() => void copyPath(texture)}
                    onOpenReferencingNumatb={onOpenReferencingNumatb}
                    busy={disabled || busy !== null}
                  />
                </div>
              );
            })}
          </div>
        )}
      </div>

      {previewEntry ? (
        <TexturePreviewModal
          entry={previewEntry}
          textureDataMap={textureDataMap}
          decodeContext={previewDecodeContext}
          onClose={() => setPreviewEntry(null)}
          onFormatApply={handlePreviewFormatApply}
          detectFormat={formatAdapter?.detectFormat}
          onDirtyChange={setPreviewFormatDirty}
          isReencoding={busy === "format"}
        />
      ) : null}

      {replaceTarget ? (
        <TextureReplaceModal
          entry={replaceTarget}
          onClose={() => { if (busy === null) setReplaceTarget(null); }}
          detectFormat={formatAdapter?.detectFormat}
          working={busy === "replace"}
          locked={busy !== null}
          onConfirm={(ddsFormat) => {
            const entry = replaceTarget;
            void handleReplaceTexture(entry, ddsFormat);
          }}
        />
      ) : null}

      {addCandidates ? (
        <TextureAddConfirmModal
          candidates={addCandidates}
          analyzing={addAnalyzing}
          isConverting={busy === "add"}
          convertProgress={convertProgress}
          onClose={() => {
            if (busy !== "add") {
              setAddCandidates(null);
              setAddAnalyzing(false);
            }
          }}
          onConfirm={handleBatchConfirm}
        />
      ) : null}
    </div>
  );
}

function UnitTextureRow({
  texture,
  selected,
  focused = false,
  textureDataMap,
  onSelect,
  onPreview,
  onExport,
  onReplace,
  onRemove,
  onCopyPath,
  onOpenReferencingNumatb,
  busy,
}: {
  texture: UnitModelTextureEntry;
  selected: boolean;
  focused?: boolean;
  textureDataMap: NutexbTextureDataMap;
  onSelect: () => void;
  onPreview: () => void;
  onExport: () => void;
  onReplace: () => void;
  onRemove: () => void;
  onCopyPath: () => void;
  onOpenReferencingNumatb?: (numatbBasename: string) => void;
  busy: boolean;
}) {
  const { t } = useTranslation("unit-texture-panel");
  const thumbnailDataUrl = getSceneTextureThumbnailDataUrl(texture.path, textureDataMap);
  const loadedData = lookupSceneTextureData(textureDataMap, texture.path);
  const dims =
    loadedData && loadedData.width > 0 && loadedData.height > 0
      ? `${loadedData.width}x${loadedData.height}`
      : textureDims(texture);
  const referenced = texture.structureRefCount > 0 || texture.numatbReferenceCount > 0;
  const codecUnavailable = Boolean(texture.unsupportedReason);

  const rowBody = (
    <div
      className={cn(
        "flex min-w-0 cursor-pointer items-center gap-2 px-2 py-1.5 transition-colors",
        selected ? "bg-accent text-accent-foreground" : "hover:bg-muted/35",
        focused && "ring-2 ring-inset ring-amber-500/70",
        !texture.exists && "bg-destructive/5",
      )}
      onClick={onSelect}
      onContextMenu={stopEditorContextMenuBubble}
    >
      <button
        type="button"
        className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-md bg-muted/60"
        onClick={(event) => {
          event.stopPropagation();
          onPreview();
        }}
        title={t("actions.preview")}
        disabled={!texture.exists || busy || codecUnavailable}
      >
        {thumbnailDataUrl ? (
          <img
            src={thumbnailDataUrl}
            alt={texture.filename}
            className="h-full w-full object-cover outline outline-1 -outline-offset-1 outline-black/10 dark:outline-white/10"
          />
        ) : (
          <ImageIcon className="h-4 w-4 text-muted-foreground/60" />
        )}
      </button>

      <div className="min-w-0 flex-1">
        <div className="truncate text-[11px] font-medium" title={texture.filename}>
          {texture.filename}
        </div>
        <div className="truncate text-[10px] text-muted-foreground">
          {texture.format} / {dims} / {formatBytes(texture.sizeBytes)}
        </div>
        {texture.internalName && texture.internalName !== texture.filename.replace(/\.nutexb$/i, "") ? (
          <div className="truncate font-mono text-[9px] text-muted-foreground" title={texture.internalName}>
            {texture.internalName}
          </div>
        ) : null}
        {texture.unsupportedReason ? (
          <div className="mt-1 text-[10px] text-amber-700 dark:text-amber-400" title={texture.unsupportedReason}>
            {texture.unsupportedReason}
          </div>
        ) : null}
        {selected && onOpenReferencingNumatb && texture.referencedBy.length > 0 ? (
          <div className="mt-1 flex flex-wrap items-center gap-1">
            <span className="text-[9px] text-muted-foreground">{t("labels.usedBy")}</span>
            {texture.referencedBy.map((mat) => (
              <button
                key={mat}
                type="button"
                className="rounded bg-muted px-1 py-0.5 font-mono text-[9px] text-muted-foreground transition-colors hover:bg-primary/15 hover:text-primary"
                title={t("actions.open", { name: mat })}
                onClick={(event) => {
                  event.stopPropagation();
                  onOpenReferencingNumatb(mat);
                }}
              >
                {mat}
              </button>
            ))}
          </div>
        ) : null}
      </div>

      <div className="flex shrink-0 flex-col items-end gap-1">
        <div className="flex items-center gap-1">
          {!texture.exists ? (
            <Badge variant="destructive" className="h-5 px-1.5 text-[9px]">
              {t("states.missing")}
            </Badge>
          ) : referenced ? (
            <Badge variant="secondary" className="h-5 px-1.5 text-[9px]" title={texture.referencedBy.join(", ")}>
              {t("labels.ref", { count: texture.numatbReferenceCount || texture.structureRefCount })}
            </Badge>
          ) : (
            <Badge variant="outline" className="h-5 px-1.5 text-[9px]">
              {t("states.loose")}
            </Badge>
          )}
        </div>
        <div className="flex items-center gap-0.5">
          <IconButton title={t("actions.preview")} onClick={onPreview} disabled={!texture.exists || busy || codecUnavailable}>
            <Eye className="h-3.5 w-3.5" />
          </IconButton>
          <IconButton title={t("actions.exportPng")} onClick={onExport} disabled={!texture.exists || busy || codecUnavailable}>
            <Download className="h-3.5 w-3.5" />
          </IconButton>
          <IconButton title={t("actions.replace")} onClick={onReplace} disabled={!texture.exists || busy || codecUnavailable}>
            <Replace className="h-3.5 w-3.5" />
          </IconButton>
          <IconButton title={t("actions.copyPath")} onClick={onCopyPath} disabled={busy}>
            <Copy className="h-3.5 w-3.5" />
          </IconButton>
          <IconButton title={t("actions.remove")} onClick={onRemove} disabled={!texture.canRemove || busy} danger={texture.canRemove}>
            <Trash2 className="h-3.5 w-3.5" />
          </IconButton>
        </div>
      </div>
    </div>
  );

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{rowBody}</ContextMenuTrigger>
      <EditorContextMenuContent>
        <EditorContextMenuItem onSelect={onPreview} disabled={!texture.exists || busy || codecUnavailable}>
          <Eye className={editorContextMenuIconClassName} />
          <span>{t("actions.preview")}</span>
        </EditorContextMenuItem>
        <EditorContextMenuItem onSelect={onExport} disabled={!texture.exists || busy || codecUnavailable}>
          <Download className={editorContextMenuIconClassName} />
          <span>{t("actions.exportPng")}</span>
        </EditorContextMenuItem>
        <EditorContextMenuItem onSelect={onReplace} disabled={!texture.exists || busy || codecUnavailable}>
          <Replace className={editorContextMenuIconClassName} />
          <span>{t("actions.replace")}</span>
        </EditorContextMenuItem>
        <EditorContextMenuItem onSelect={onCopyPath} disabled={busy}>
          <Copy className={editorContextMenuIconClassName} />
          <span>{t("actions.copyPath")}</span>
        </EditorContextMenuItem>
        <EditorContextMenuItem
          onSelect={onRemove}
          disabled={!texture.canRemove || busy}
          className={texture.canRemove ? "text-destructive focus:text-destructive" : undefined}
        >
          <Trash2 className={editorContextMenuIconClassName} />
          <span>{t("actions.remove")}</span>
        </EditorContextMenuItem>
      </EditorContextMenuContent>
    </ContextMenu>
  );
}

function IconButton({
  title,
  onClick,
  disabled,
  danger = false,
  children,
}: {
  title: string;
  onClick: () => void;
  disabled?: boolean;
  danger?: boolean;
  children: ReactNode;
}) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      className={cn("h-6 w-6", danger && "text-destructive hover:text-destructive")}
      title={title}
      disabled={disabled}
      onClick={(event) => {
        event.stopPropagation();
        onClick();
      }}
    >
      {children}
    </Button>
  );
}
