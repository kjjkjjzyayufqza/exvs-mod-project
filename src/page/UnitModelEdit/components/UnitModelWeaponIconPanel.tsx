import { useCallback, useEffect, useMemo, useReducer, useState, type ReactNode } from "react";
import type { TFunction } from "i18next";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Eye,
  Image as ImageIcon,
  Loader2,
  Plus,
  RefreshCw,
  Replace,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewPanel";
import { clearNutexbRgbaCache } from "@/components/ssbh-model-preview/nutexbPreviewCache";
import { TexturePreviewModal } from "@/page/SceneEdit/components/TexturePreviewModal";
import { TextureReplaceModal } from "@/page/SceneEdit/components/TextureReplaceModal";
import {
  TextureAddConfirmModal,
  type TextureAddSelection,
} from "@/page/SceneEdit/components/TextureAddConfirmModal";
import type { DdsFormat } from "@/page/SceneEdit/components/TextureFormatSelect";
import { replaceNutexbInPlace } from "@/page/SceneEdit/utils/sceneTextureConvert";
import {
  analyzeTextureAddCandidates,
  invalidateNutexbInternalName,
  type AnalyzedAddCandidate,
  type RawAddFile,
} from "@/page/SceneEdit/utils/sceneTextureAddPlan";
import { applyWeaponIconAddSelections } from "../utils/unitModelWeaponIconAdd";
import {
  clearSceneTextureThumbnailCache,
  ensureSceneTextureThumbnailDataUrl,
  getSceneTextureThumbnailDataUrl,
} from "@/page/SceneEdit/utils/sceneTextureThumbnail";
import type { SceneTextureDecodeContext } from "@/page/SceneEdit/utils/sceneTextureDecode";
import type { TextureManagerEntry } from "@/page/SceneEdit/store/sceneTextureManagerStore";
import type { NutexbTextureDataMap } from "@/page/SceneEdit/hooks/useSceneTextureLoader";
import {
  getStoredDialogDefaultPath,
  rememberStoredDialogSelection,
} from "@/utils/dialogDefaultPathStore";
import { getBaseName, inferUnitModelStructurePath } from "../utils/unitModelRepackService";
import {
  UNIT_MODEL_ADD_WEAPON_ICON_DIALOG_PATH_KEY,
  UNIT_MODEL_REPLACE_WEAPON_ICON_DIALOG_PATH_KEY,
} from "../utils/unitModelEditorSettings";
import {
  listUnitModelWeaponIcons,
  removeUnitModelWeaponIcon,
  reorderUnitModelWeaponIcons,
  weaponIconHudLabel,
  type UnitModelWeaponIconEntry,
} from "../utils/unitModelWeaponIconService";
import { isExvsCommonModelRoot } from "../utils/exvsCommonService";
import type { UnitModelWeaponIconFormatAdapter, UnitModelWeaponIconPanelInventory } from "../utils/unitModelTextureFormatAdapter";

const UNIT_TEXTURES_CHANGED_EVENT = "unit-model-textures-changed";

type Props = {
  unitRoot: string | null;
  onMutated?: () => void;
  focusFilename?: string | null;
  readOnly?: boolean;
  formatAdapter?: UnitModelWeaponIconFormatAdapter;
  disabled?: boolean;
  beforeMutate?: () => Promise<boolean>;
  onBusyChange?: (busy: boolean) => void;
  onDirtyChange?: (dirty: boolean) => void;
};

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  return `${(kb / 1024).toFixed(2)} MB`;
}

function emitUnitTexturesChanged(): void {
  window.dispatchEvent(new CustomEvent(UNIT_TEXTURES_CHANGED_EVENT));
}

function iconToManagerEntry(icon: UnitModelWeaponIconEntry, orderLabel = weaponIconHudLabel): TextureManagerEntry {
  return {
    id: `weapon_icon_${icon.fileIndex}`,
    filename: icon.filename,
    status: "existing",
    scope: "model",
    infoCategory: null,
    format: icon.format,
    width: icon.width,
    height: icon.height,
    sizeBytes: icon.sizeBytes,
    referencedBy: [orderLabel(icon.hudIndex)],
    thumbnailDataUrl: null,
    nutexbPath: icon.path,
    sourceImagePath: null,
  };
}

export function UnitModelWeaponIconPanel({
  unitRoot,
  onMutated,
  focusFilename = null,
  readOnly = false,
  formatAdapter,
  disabled = false,
  beforeMutate,
  onBusyChange,
  onDirtyChange,
}: Props) {
  const { t } = useTranslation("unit-weapon-page");
  const preview = useSsbhModelPreview();
  const isExvsCommon = !formatAdapter && isExvsCommonModelRoot(unitRoot);
  const mutationsLocked = disabled || readOnly || isExvsCommon;
  const orderLabel = formatAdapter?.orderLabel ?? weaponIconHudLabel;
  const inferredStructurePath = useMemo(() => {
    if (formatAdapter) return null;
    if (!unitRoot) return null;
    try {
      return inferUnitModelStructurePath(unitRoot);
    } catch {
      return null;
    }
  }, [unitRoot, formatAdapter]);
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
  const [inventory, setInventory] = useState<UnitModelWeaponIconPanelInventory | null>(null);
  const [selectedFileIndex, setSelectedFileIndex] = useState<number | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState<"add" | "reorder" | "remove" | "replace" | null>(null);
  const [previewEntry, setPreviewEntry] = useState<TextureManagerEntry | null>(null);
  const [replaceTarget, setReplaceTarget] = useState<TextureManagerEntry | null>(null);
  const [addCandidates, setAddCandidates] = useState<AnalyzedAddCandidate[] | null>(null);
  const [addAnalyzing, setAddAnalyzing] = useState(false);
  const [convertProgress, setConvertProgress] = useState<{ done: number; total: number } | null>(
    null,
  );
  const [, bumpThumbnailCache] = useReducer((value: number) => value + 1, 0);
  const focusKey = (focusFilename ?? "").toLowerCase();
  useEffect(() => { onBusyChange?.(busy !== null || addAnalyzing); }, [busy, addAnalyzing, onBusyChange]);
  useEffect(() => { onDirtyChange?.(addCandidates !== null || replaceTarget !== null); }, [addCandidates, replaceTarget, onDirtyChange]);
  useEffect(() => () => { onBusyChange?.(false); onDirtyChange?.(false); }, [onBusyChange, onDirtyChange]);
  const canMutate = useCallback(async () => !mutationsLocked && busy === null && (!beforeMutate || await beforeMutate()), [mutationsLocked, busy, beforeMutate]);

  const selectedIcon = useMemo(
    () => inventory?.icons.find((icon) => icon.fileIndex === selectedFileIndex) ?? null,
    [inventory, selectedFileIndex],
  );
  const managerEntries = useMemo<TextureManagerEntry[]>(
    () => (inventory?.icons ?? []).map((icon) => iconToManagerEntry(icon, orderLabel)),
    [inventory, orderLabel],
  );

  const refreshInventory = useCallback(async () => {
    if (!unitRoot || !structurePath) {
      setInventory(null);
      return null;
    }
    setLoading(true);
    try {
      const next = formatAdapter ? await formatAdapter.list() : await listUnitModelWeaponIcons(unitRoot, structurePath);
      setInventory(next);
      setSelectedFileIndex((prev) => {
        if (prev !== null && next.icons.some((icon) => icon.fileIndex === prev)) return prev;
        return null;
      });
      return next;
    } catch (error) {
      toast.error(t("errors.listFailed"), { description: String(error) });
      return null;
    } finally {
      setLoading(false);
    }
  }, [structurePath, unitRoot, formatAdapter]);

  useEffect(() => {
    void refreshInventory();
  }, [refreshInventory]);

  useEffect(() => {
    setSelectedFileIndex(null);
  }, [unitRoot]);

  useEffect(() => {
    let cancelled = false;
    const paths = (inventory?.icons ?? []).filter((icon) => !icon.unsupportedReason).map((icon) => icon.path).filter(Boolean);
    void (async () => {
      for (const path of paths) {
        if (cancelled) return;
        await ensureSceneTextureThumbnailDataUrl(path, textureDataMap, decodeContext);
      }
      if (!cancelled) bumpThumbnailCache();
    })();
    return () => {
      cancelled = true;
    };
  }, [decodeContext, inventory, textureDataMap]);

  const notifyMutated = useCallback(
    (next: UnitModelWeaponIconPanelInventory) => {
      setInventory(next);
      emitUnitTexturesChanged();
      onMutated?.();
    },
    [onMutated],
  );

  const handleAdd = useCallback(async () => {
    if (!(await canMutate())) return;
    if (!unitRoot || !structurePath) {
      toast.error(t("errors.noUnitFolder"));
      return;
    }
    if (mutationsLocked) {
      toast.message(t("messages.characterPacksOnly"));
      return;
    }
    const selected = await open({
      title: t("dialogs.addTitle"),
      multiple: true,
      filters: [{ name: "Textures", extensions: ["nutexb", "png", "dds", "tga"] }],
      defaultPath:
        (await getStoredDialogDefaultPath(UNIT_MODEL_ADD_WEAPON_ICON_DIALOG_PATH_KEY)) ??
        unitRoot ??
        undefined,
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    if (paths.length === 0) return;
    const firstPath = paths[0];
    if (firstPath) {
      await rememberStoredDialogSelection(
        UNIT_MODEL_ADD_WEAPON_ICON_DIALOG_PATH_KEY,
        firstPath,
        "file",
      );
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
      setAddCandidates(null);
    } finally {
      setAddAnalyzing(false);
    }
  }, [managerEntries, mutationsLocked, structurePath, unitRoot, formatAdapter, canMutate]);

  const handleBatchConfirm = useCallback(
    async (selections: TextureAddSelection[]) => {
      if (!unitRoot || !structurePath || selections.length === 0) return;
      if (!(await canMutate())) return;
      setBusy("add");
      setConvertProgress({ done: 0, total: selections.length });
      try {
        if (formatAdapter) {
          notifyMutated(await formatAdapter.applyAddSelections(selections));
          setConvertProgress({ done: selections.length, total: selections.length });
          setAddCandidates(null);
          toast.success(t("messages.added", { count: selections.length }));
          return;
        }
        const result = await applyWeaponIconAddSelections({
          modelRoot: unitRoot,
          structureJsonPath: structurePath,
          selections,
          existingEntries: managerEntries,
          onProgress: (done, total) => setConvertProgress({ done, total }),
        });
        if (result.replacedCount > 0) {
          const next = await refreshInventory();
          if (next) setInventory(next);
          emitUnitTexturesChanged();
          onMutated?.();
        } else if (result.inventory) {
          notifyMutated(result.inventory);
        }
        const summaryParts: string[] = [];
        if (result.addedCount > 0) summaryParts.push(t("messages.added", { count: result.addedCount }));
        if (result.replacedCount > 0) summaryParts.push(t("messages.replaced", { count: result.replacedCount }));
        toast.success(
          summaryParts.length > 0
            ? `${summaryParts.join(", ")} HUD icon(s)`
            : t("messages.noChanges"),
        );
      } catch (error) {
        toast.error(t("errors.addFailed"), { description: String(error) });
        await refreshInventory();
      } finally {
        setBusy(null);
        setConvertProgress(null);
        if (!formatAdapter) setAddCandidates(null);
        setAddAnalyzing(false);
        clearNutexbRgbaCache();
        clearSceneTextureThumbnailCache();
        bumpThumbnailCache();
      }
    },
    [managerEntries, notifyMutated, onMutated, refreshInventory, structurePath, unitRoot, formatAdapter, canMutate],
  );

  const handleMove = useCallback(
    async (fileIndex: number, direction: -1 | 1) => {
      if (!unitRoot || !structurePath || !inventory) return;
      if (!(await canMutate())) return;
      const from = inventory.icons.findIndex((icon) => icon.fileIndex === fileIndex);
      const to = from + direction;
      if (from < 0 || to < 0 || to >= inventory.icons.length) return;
      const fileIndices = inventory.icons.map((icon) => icon.fileIndex);
      const swapped = fileIndices[from]!;
      fileIndices[from] = fileIndices[to]!;
      fileIndices[to] = swapped;
      setBusy("reorder");
      try {
        const next = formatAdapter ? await formatAdapter.reorder(fileIndices) : await reorderUnitModelWeaponIcons({
          modelRoot: unitRoot,
          structureJsonPath: structurePath,
          fileIndices,
        });
        notifyMutated(next);
      } catch (error) {
        toast.error(t("errors.reorderFailed"), { description: String(error) });
        await refreshInventory();
      } finally {
        setBusy(null);
      }
    },
    [inventory, notifyMutated, refreshInventory, structurePath, unitRoot, formatAdapter, canMutate],
  );

  const handleRemove = useCallback(
    async (icon: UnitModelWeaponIconEntry) => {
      if (!unitRoot || !structurePath) return;
      if (!(await canMutate())) return;
      const confirmed = await confirm(
        t("dialogs.removeConfirm", { hud: orderLabel(icon.hudIndex), filename: icon.filename }),
        { title: t("dialogs.removeTitle"), kind: "warning" },
      );
      if (!confirmed) return;
      setBusy("remove");
      try {
        const next = formatAdapter ? await formatAdapter.remove(icon.fileIndex) : await removeUnitModelWeaponIcon({
          modelRoot: unitRoot,
          structureJsonPath: structurePath,
          fileIndex: icon.fileIndex,
        });
        notifyMutated(next);
        toast.success(t("messages.removed", { filename: icon.filename }));
      } catch (error) {
        toast.error(t("errors.removeFailed"), { description: String(error) });
        await refreshInventory();
      } finally {
        setBusy(null);
      }
    },
    [notifyMutated, refreshInventory, structurePath, unitRoot, formatAdapter, canMutate, orderLabel],
  );

  const handleReplace = useCallback(
    async (entry: TextureManagerEntry, ddsFormat: DdsFormat) => {
      if (!entry.nutexbPath) {
        throw new Error(`Cannot replace ${entry.filename}: missing nutexb path`);
      }
      if (!(await canMutate())) return;
      setBusy("replace");
      try {
        const selected = await open({
          title: t("dialogs.replaceTitle"),
          multiple: false,
          filters: [{ name: "Textures", extensions: ["nutexb", "png", "dds", "tga"] }],
          defaultPath:
            (await getStoredDialogDefaultPath(UNIT_MODEL_REPLACE_WEAPON_ICON_DIALOG_PATH_KEY)) ??
            unitRoot ??
            undefined,
        });
        if (!selected || Array.isArray(selected)) return;
        await rememberStoredDialogSelection(
          UNIT_MODEL_REPLACE_WEAPON_ICON_DIALOG_PATH_KEY,
          selected,
          "file",
        );
        if (formatAdapter) {
          const target = inventory?.icons.find((icon) => icon.path === entry.nutexbPath);
          if (!target) throw new Error("GVS icon replacement target is no longer present.");
          setInventory(await formatAdapter.replace({ fileIndex: target.fileIndex, sourcePath: selected, ddsFormat }));
        } else {
          await replaceNutexbInPlace({
            sourcePath: selected,
            targetNutexbPath: entry.nutexbPath,
            ddsFormat,
          });
        }
        invalidateNutexbInternalName(entry.nutexbPath);
        clearNutexbRgbaCache();
        clearSceneTextureThumbnailCache();
        bumpThumbnailCache();
        await refreshInventory();
        emitUnitTexturesChanged();
        onMutated?.();
        setReplaceTarget(null);
        toast.success(t("messages.replacedFile", { filename: entry.filename }));
      } catch (error) {
        toast.error(t("errors.replaceFailed"), { description: String(error) });
      } finally {
        setBusy(null);
      }
    },
    [refreshInventory, unitRoot, inventory, formatAdapter, canMutate, onMutated],
  );

  const noRoot = disabled || !unitRoot;
  const icons = inventory?.icons ?? [];

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex shrink-0 items-center gap-1 border-b px-2 py-1">
        <div className="min-w-0 flex-1">
          <div className="truncate text-[11px] font-semibold">{t("heading")}</div>
          <div className="truncate text-[10px] text-muted-foreground">
            {t("structureOrder")}
          </div>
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
          variant="default"
          size="icon"
          className="h-8 w-8 shrink-0"
          onClick={() => void handleAdd()}
          disabled={noRoot || busy !== null || mutationsLocked}
          title={t("actions.addTitle")}
        >
          {busy === "add" ? <Loader2 className="h-4 w-4 animate-spin" /> : <Plus className="h-4 w-4" />}
        </Button>
      </div>

      <div className="border-b px-2 py-2">
        <div className="flex min-w-0 items-center justify-between gap-2">
          <div className="min-w-0">
            <div className="truncate text-[11px] font-semibold">
              {unitRoot ? getBaseName(unitRoot) : t("states.noUnitLoaded")}
            </div>
            <div className="truncate font-mono text-[10px] text-muted-foreground" title={structurePath ?? undefined}>
              {structurePath ?? "-"}
            </div>
          </div>
          <Badge variant="secondary" className="h-5 shrink-0 px-1.5 text-[10px]">
            {icons.length}
          </Badge>
        </div>
        {isExvsCommon ? (
          <div className="mt-2 text-[10px] text-muted-foreground">
            {t("messages.commonPacks") }
          </div>
        ) : (
          <div className="mt-2 text-[10px] text-muted-foreground">
            {t("messages.bindHint") }
          </div>
        )}
        {inventory?.warnings.length ? (
          <div className="mt-2 flex items-start gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-1 text-[10px] text-amber-700 dark:text-amber-300">
            <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" />
            <span className="line-clamp-2">{inventory.warnings[0]}</span>
          </div>
        ) : null}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
        {noRoot ? (
          <div className="flex h-32 flex-col items-center justify-center gap-1 text-muted-foreground">
            <ImageIcon className="h-6 w-6 opacity-40" />
            <span className="text-[11px]">{t("states.openFolder")}</span>
          </div>
        ) : loading && !inventory ? (
          <div className="p-2 text-[11px] text-muted-foreground">{t("states.loading")}</div>
        ) : icons.length === 0 ? (
          <div className="flex h-32 flex-col items-center justify-center gap-1 text-muted-foreground">
            <ImageIcon className="h-6 w-6 opacity-40" />
            <span className="text-[11px]">{t("states.empty")}</span>
          </div>
        ) : (
          icons.map((icon, index) => {
            const focused = focusKey.length > 0 && icon.filename.toLowerCase() === focusKey;
            return (
              <WeaponIconRow
                key={icon.fileIndex}
                icon={icon}
                t={t}
                selected={selectedIcon?.fileIndex === icon.fileIndex}
                focused={focused}
                textureDataMap={textureDataMap}
                canMoveUp={index > 0}
                canMoveDown={index < icons.length - 1}
                busy={busy !== null}
                mutationsLocked={mutationsLocked}
                onSelect={() => setSelectedFileIndex(icon.fileIndex)}
                onPreview={() => setPreviewEntry(iconToManagerEntry(icon, orderLabel))}
                onReplace={() => setReplaceTarget(iconToManagerEntry(icon, orderLabel))}
                orderLabel={orderLabel}
                onMoveUp={() => void handleMove(icon.fileIndex, -1)}
                onMoveDown={() => void handleMove(icon.fileIndex, 1)}
                onRemove={() => void handleRemove(icon)}
              />
            );
          })
        )}
      </div>

      {previewEntry ? (
        <TexturePreviewModal
          entry={previewEntry}
          textureDataMap={textureDataMap}
          decodeContext={previewDecodeContext}
          onClose={() => setPreviewEntry(null)}
          detectFormat={formatAdapter?.detectFormat}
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
            void handleReplace(entry, ddsFormat);
          }}
        />
      ) : null}

      {addCandidates ? (
        <TextureAddConfirmModal
          candidates={addCandidates}
          analyzing={addAnalyzing}
          isConverting={busy === "add"}
          convertProgress={convertProgress}
          title={t("dialogs.addCountTitle", { count: addCandidates.length })}
          subtitle={t("dialogs.addSubtitle")}
          onClose={() => {
            if (busy !== "add") {
              setAddCandidates(null);
              setAddAnalyzing(false);
            }
          }}
          onConfirm={(selections) => {
            void handleBatchConfirm(selections);
          }}
        />
      ) : null}
    </div>
  );
}

function WeaponIconRow({
  icon,
  t,
  selected,
  focused,
  textureDataMap,
  canMoveUp,
  canMoveDown,
  busy,
  mutationsLocked,
  onSelect,
  onPreview,
  onReplace,
  onMoveUp,
  onMoveDown,
  onRemove,
  orderLabel,
}: {
  icon: UnitModelWeaponIconEntry;
  t: TFunction;
  selected: boolean;
  focused: boolean;
  textureDataMap: NutexbTextureDataMap;
  canMoveUp: boolean;
  canMoveDown: boolean;
  busy: boolean;
  mutationsLocked: boolean;
  onSelect: () => void;
  onPreview: () => void;
  onReplace: () => void;
  onMoveUp: () => void;
  onMoveDown: () => void;
  onRemove: () => void;
  orderLabel: (index: number) => string;
}) {
  const thumbnailDataUrl = getSceneTextureThumbnailDataUrl(icon.path, textureDataMap);
  const dims = icon.width > 0 && icon.height > 0 ? `${icon.width}x${icon.height}` : "-";

  return (
    <div
      className={cn(
        "flex min-w-0 cursor-pointer items-center gap-2 border-b border-border/50 px-2 py-1.5 transition-colors",
        selected ? "bg-accent text-accent-foreground" : "hover:bg-muted/35",
        focused && "ring-2 ring-inset ring-amber-500/70",
        !icon.exists && "bg-destructive/5",
      )}
      onClick={onSelect}
    >
      <button
        type="button"
        className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-md bg-muted/60"
        onClick={(event) => {
          event.stopPropagation();
          onPreview();
        }}
        title={t("actions.preview")}
        disabled={!icon.exists || busy || Boolean(icon.unsupportedReason)}
      >
        {thumbnailDataUrl ? (
          <img src={thumbnailDataUrl} alt={icon.filename} className="h-full w-full object-cover" />
        ) : (
          <ImageIcon className="h-4 w-4 text-muted-foreground/60" />
        )}
      </button>

      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <Badge variant="outline" className="h-5 shrink-0 px-1.5 font-mono text-[9px]">
            {orderLabel(icon.hudIndex)}
          </Badge>
          <span className="truncate text-[11px] font-medium" title={icon.filename}>
            {icon.filename}
          </span>
        </div>
        <div className="truncate text-[10px] text-muted-foreground" data-i18n-ignore="">
          {icon.format} / {dims} / {formatBytes(icon.sizeBytes)} / fi {icon.fileIndex}
        </div>
        {icon.unsupportedReason ? <div className="mt-1 text-[10px] text-amber-700 dark:text-amber-400" title={icon.unsupportedReason}>{icon.unsupportedReason}</div> : null}
      </div>

      <div className="flex shrink-0 items-center gap-0.5">
        <IconButton title={t("actions.preview")} onClick={onPreview} disabled={!icon.exists || busy || Boolean(icon.unsupportedReason)}>
          <Eye className="h-3.5 w-3.5" />
        </IconButton>
        <IconButton title={t("actions.moveUp")} onClick={onMoveUp} disabled={!canMoveUp || busy || mutationsLocked}>
          <ArrowUp className="h-3.5 w-3.5" />
        </IconButton>
        <IconButton title={t("actions.moveDown")} onClick={onMoveDown} disabled={!canMoveDown || busy || mutationsLocked}>
          <ArrowDown className="h-3.5 w-3.5" />
        </IconButton>
        <IconButton title={t("actions.replace")} onClick={onReplace} disabled={!icon.exists || busy || mutationsLocked || Boolean(icon.unsupportedReason)}>
          <Replace className="h-3.5 w-3.5" />
        </IconButton>
        <IconButton title={t("actions.remove")} onClick={onRemove} disabled={busy || mutationsLocked} danger>
          <Trash2 className="h-3.5 w-3.5" />
        </IconButton>
      </div>
    </div>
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
    <button
      type="button"
      title={title}
      disabled={disabled}
      className={cn(
        "inline-flex h-6 w-6 items-center justify-center rounded text-muted-foreground hover:bg-muted hover:text-foreground disabled:opacity-40",
        danger && "hover:bg-destructive/15 hover:text-destructive",
      )}
      onClick={(event) => {
        event.stopPropagation();
        onClick();
      }}
    >
      {children}
    </button>
  );
}
