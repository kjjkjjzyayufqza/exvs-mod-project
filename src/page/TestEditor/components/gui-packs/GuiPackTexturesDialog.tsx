import { useCallback, useEffect, useRef, useState } from "react";
import { join } from "@tauri-apps/api/path";
import { openPath } from "@tauri-apps/plugin-opener";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Download, FileBox, FolderOpen, Images, Package, RefreshCw, Upload } from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";

import { AppRndModalShell } from "@/components/AppRndModalShell";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { pickPath } from "@/lib/dialogPathMemory";
import { DiskNutexbImage } from "@/page/MiscTools/components/nutexb-view/DiskNutexbImage";
import { exportNutexbPng, listGuiPackMembers, replaceGuiTextureFromPng } from "@/services/guiPacks/guiPackApi";
import { formatDplid, guiPackDisplayName, guiPackPackagePath } from "@/services/guiPacks/guiPackModel";
import type { GuiPackContext, GuiPackMember, GuiPackMembers } from "@/services/guiPacks/guiPackTypes";
import type { WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import { useConfigStore } from "@/store/configStore";
import { findFhm2dNameMapping } from "@/utils/fhm2dNameMapping";
import { sanitizeFhm2dStructureName } from "@/utils/fhm2dStructureMetadata";
import { extractWorkspaceGuiPack } from "../character-list/guiPackExtract";
import { GuiPackSourceBadge } from "./GuiPackCell";
import {
  GuiPackEmptyState,
  GuiPackFolderTarget,
  GuiPackRowsSkeleton,
  GuiPackThumbSizeControl,
} from "./GuiPackViewParts";
import { useGuiPackFolderPlan } from "./useGuiPackFolderPlan";
import { guiPackRowHeight, guiPackThumbDecodeSize } from "./guiPackThumbSettings";
import { exportPngNames, guiContentPackIdentity, guiPackConvertDir, guiPackIdentity, pngFileNameFor } from "./guiPackViewModel";
import { useGuiPackStatuses } from "./useGuiPackStatuses";

const TEXTURES_DIMENSIONS = { width: 760, height: 680, minWidth: 520, minHeight: 440 };
/** A member row also holds three text lines and the row buttons, so it never gets shorter than this. */
const MIN_MEMBER_ROW_HEIGHT = 76;
const PNG_FILTERS = [{ name: "PNG", extensions: ["png"] }];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

type GuiPackTexturesDialogProps = {
  dplid: number;
  context: GuiPackContext;
  onClose: () => void;
  onPackMutated?: (pack: WorkspacePackIdentity) => void;
  onRequestFhm2dRepack?: (pack: WorkspacePackIdentity) => void;
  /** The pack moved into the workspace (extracted). */
  onPackExtracted?: (dplid: number) => void;
};

export function GuiPackTexturesDialog({
  dplid,
  context,
  onClose,
  onPackMutated,
  onRequestFhm2dRepack,
  onPackExtracted,
}: GuiPackTexturesDialogProps) {
  const { t } = useTranslation("test-gui-packs");
  const { statuses, error: statusError, invalidate } = useGuiPackStatuses(context, [dplid]);
  const status = statuses.get(dplid);
  const mapping = findFhm2dNameMapping(formatDplid(dplid), { routePrefix: "009gui" });
  const [members, setMembers] = useState<GuiPackMembers | null>(null);
  const [membersError, setMembersError] = useState<string | null>(null);
  const [isLoadingMembers, setIsLoadingMembers] = useState(false);
  const [busyPath, setBusyPath] = useState<string | null>(null);
  const [isExportingAll, setIsExportingAll] = useState(false);
  const [thumbRevision, setThumbRevision] = useState<Record<string, number>>({});
  const [packagePathDraft, setPackagePathDraft] = useState<string | null>(null);
  const [nameDraft, setNameDraft] = useState<string | null>(null);
  const [isExtracting, setIsExtracting] = useState(false);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const thumbSize = useConfigStore((state) => state.guiPackThumbSize);

  const structureJsonPath = status?.source === "workspace" ? status.structureJsonPath : null;
  const folderPath = status?.source === "workspace" ? status.folderPath : null;
  const contentPackIdentity = guiContentPackIdentity(status);
  const packagePath = packagePathDraft ?? guiPackPackagePath(dplid) ?? "";
  const hashSuffix = formatDplid(dplid).slice(2).toLowerCase();
  const baseExtractName = sanitizeFhm2dStructureName(mapping?.name ?? `ob_${hashSuffix}`);
  // With nested package paths (`tournament` and `tournament/pcbinfo`) the plain
  // name can land on a folder of other packs; the id-suffixed name nests inside it.
  const [useHashSuffix, setUseHashSuffix] = useState(false);
  const extractName = nameDraft ?? (useHashSuffix ? `${baseExtractName}_${hashSuffix}` : baseExtractName);
  const needsExtract = status?.source === "dplcache" || status?.source === "obMod";
  const folderPlan = useGuiPackFolderPlan(needsExtract ? context.workspaceRoot : "", packagePath, extractName, "extract");
  useEffect(() => {
    if (nameDraft === null && !useHashSuffix && folderPlan.plan?.exists) setUseHashSuffix(true);
  }, [folderPlan.plan, nameDraft, useHashSuffix]);

  const loadMembers = useCallback(async () => {
    if (!structureJsonPath) return;
    setIsLoadingMembers(true);
    setMembersError(null);
    try {
      setMembers(await listGuiPackMembers(structureJsonPath));
    } catch (reason) {
      setMembers(null);
      setMembersError(errorText(reason));
    } finally {
      setIsLoadingMembers(false);
    }
  }, [structureJsonPath]);

  useEffect(() => {
    void loadMembers();
  }, [loadMembers]);

  const memberList = members?.members ?? [];
  const textureMembers = memberList.filter((member) => member.kind === "nutexb");
  const memberRowHeight = Math.max(MIN_MEMBER_ROW_HEIGHT, guiPackRowHeight(thumbSize));
  const virtualizer = useVirtualizer({
    count: memberList.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => memberRowHeight,
    overscan: 4,
  });
  useEffect(() => {
    virtualizer.measure();
  }, [memberRowHeight, virtualizer]);

  const notifyMutated = useCallback(() => {
    if (structureJsonPath && folderPath) onPackMutated?.(guiPackIdentity({ structureJsonPath, folderPath }));
  }, [folderPath, onPackMutated, structureJsonPath]);

  const handleExtract = async () => {
    setIsExtracting(true);
    try {
      const extracted = await extractWorkspaceGuiPack({
        dplCachePath: context.dplCachePath,
        workspaceRoot: context.workspaceRoot,
        obModPath: context.obModPath,
        hash: dplid,
        packagePath: packagePath.trim(),
        structureName: extractName,
      });
      toast.success(t("textures.extracted", { name: extracted.name }), {
        description: extracted.workspaceRelative,
      });
      onPackMutated?.(
        guiPackIdentity({ structureJsonPath: extracted.structureJsonPath, folderPath: extracted.folderPath }),
      );
      invalidate([dplid]);
      onPackExtracted?.(dplid);
    } catch (reason) {
      toast.error(errorText(reason));
    } finally {
      setIsExtracting(false);
    }
  };

  const handleReplace = async (member: GuiPackMember) => {
    if (!folderPath) return;
    const pngPath = await pickPath({
      key: "gui-pack-texture-png",
      kind: "file",
      title: t("textures.pickPng", { name: member.fileName }),
      filters: PNG_FILTERS,
    });
    if (!pngPath) return;
    setBusyPath(member.filePath);
    try {
      const info = await replaceGuiTextureFromPng({
        nutexbPath: member.filePath,
        pngPath,
        convertDir: guiPackConvertDir(folderPath),
      });
      toast.success(t("textures.replaced", { name: member.fileName, width: info.width, height: info.height }));
      setThumbRevision((previous) => ({ ...previous, [member.filePath]: (previous[member.filePath] ?? 0) + 1 }));
      notifyMutated();
      await loadMembers();
    } catch (reason) {
      toast.error(errorText(reason));
    } finally {
      setBusyPath(null);
    }
  };

  const handleExport = async (member: GuiPackMember) => {
    const outputPath = await pickPath({
      key: "gui-pack-texture-export",
      kind: "save",
      title: t("textures.exportOne", { name: member.fileName }),
      filters: PNG_FILTERS,
      defaultFileName: pngFileNameFor(member.fileName),
    });
    if (!outputPath) return;
    setBusyPath(member.filePath);
    try {
      await exportNutexbPng(member.filePath, outputPath);
      toast.success(t("textures.exported", { path: outputPath }));
    } catch (reason) {
      toast.error(errorText(reason));
    } finally {
      setBusyPath(null);
    }
  };

  const handleExportAll = async () => {
    const folder = await pickPath({ key: "gui-pack-texture-export-all", kind: "folder", title: t("textures.exportAll") });
    if (!folder) return;
    setIsExportingAll(true);
    try {
      const names = exportPngNames(textureMembers);
      for (const [index, member] of textureMembers.entries()) {
        await exportNutexbPng(member.filePath, await join(folder, names[index]));
      }
      toast.success(t("textures.exportedAll", { count: textureMembers.length, path: folder }));
    } catch (reason) {
      toast.error(errorText(reason));
    } finally {
      setIsExportingAll(false);
    }
  };

  const lmbCount = memberList.filter((member) => member.kind === "lmb").length;
  const otherCount = memberList.length - textureMembers.length - lmbCount;
  const isBusy = busyPath !== null || isExportingAll;

  const renderBody = () => {
    if (statusError) {
      return <div className="p-4 text-sm text-destructive" data-i18n-ignore="">{statusError}</div>;
    }
    if (!status) {
      return <div className="p-4 text-sm text-muted-foreground">{t("textures.resolving")}</div>;
    }
    if (status.source === "empty" || status.source === "missing") {
      return <div className="p-4 text-sm text-destructive">{t("textures.missing")}</div>;
    }
    if (status.fileCount === 0) {
      return (
        <div className="p-4">
          <GuiPackEmptyState title={t("textures.emptyPackTitle")} body={t("textures.emptyPackBody")} />
        </div>
      );
    }
    if (status.source !== "workspace") {
      return (
        <div className="space-y-4 p-4">
          <p className="text-sm text-muted-foreground">{t("textures.notInWorkspace")}</p>
          <p className="text-xs text-amber-700 dark:text-amber-400">{t("textures.extractInPlaceNotice")}</p>
          <div className="space-y-1.5">
            <Label htmlFor="gui-pack-extract-package">{t("clone.packagePath")}</Label>
            <Input
              id="gui-pack-extract-package"
              value={packagePath}
              data-i18n-ignore=""
              onChange={(event) => setPackagePathDraft(event.target.value)}
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="gui-pack-extract-name">{t("textures.extractName")}</Label>
            <Input
              id="gui-pack-extract-name"
              value={extractName}
              data-i18n-ignore=""
              onChange={(event) => setNameDraft(sanitizeFhm2dStructureName(event.target.value))}
            />
          </div>
          <GuiPackFolderTarget {...folderPlan} />
          <Button
            size="sm"
            disabled={isExtracting || folderPlan.isChecking || !folderPlan.plan || folderPlan.plan.exists}
            onClick={() => void handleExtract()}
          >
            {isExtracting ? t("textures.extracting") : t("textures.extract")}
          </Button>
        </div>
      );
    }
    if (membersError) {
      return (
        <div className="p-4">
          <GuiPackEmptyState tone="error" title={t("textures.loadFailed")} body={membersError} />
        </div>
      );
    }
    if (!members) {
      return <GuiPackRowsSkeleton rows={6} className="p-4" />;
    }
    return (
      <div className="flex min-h-0 flex-1 flex-col gap-2 p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <p className="max-w-[65ch] text-xs text-muted-foreground">{t("textures.inPlaceNotice")}</p>
          <GuiPackThumbSizeControl />
        </div>
        <div ref={scrollRef} className="min-h-0 flex-1 overflow-y-auto rounded-md border">
          <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map((item) => {
              const member = memberList[item.index];
              const texture = member.texture;
              const isMemberBusy = busyPath === member.filePath;
              return (
                <div
                  key={member.filePath}
                  className="absolute left-0 top-0 flex w-full items-center gap-3 border-b px-3"
                  style={{ height: item.size, transform: `translateY(${item.start}px)` }}
                >
                  <div
                    className="shrink-0 overflow-hidden rounded bg-black"
                    style={{ width: thumbSize, height: thumbSize }}
                  >
                    {member.kind === "nutexb" ? (
                      <DiskNutexbImage
                        key={`${member.filePath}:${thumbRevision[member.filePath] ?? 0}`}
                        path={member.filePath}
                        mode="thumb"
                        maxDimension={guiPackThumbDecodeSize(thumbSize)}
                      />
                    ) : (
                      <div className="flex h-full w-full items-center justify-center text-[10px] font-semibold text-muted-foreground">
                        <FileBox className="mr-1 h-3.5 w-3.5" />
                        {member.kind === "lmb" ? "LMB" : t("textures.otherKind")}
                      </div>
                    )}
                  </div>
                  <div className="min-w-0 flex-1 text-xs">
                    <div className="truncate font-medium" title={member.filePath} data-i18n-ignore="">
                      {member.fileIndex}: {member.fileName}
                    </div>
                    <div className="flex flex-wrap gap-x-3 text-muted-foreground">
                      {texture ? (
                        <>
                          <span className="font-mono" data-i18n-ignore="">
                            {texture.width}×{texture.height}
                          </span>
                          <span data-i18n-ignore="">{texture.imageFormat}</span>
                          <span>{t("textures.mips", { count: texture.mipmapCount })}</span>
                        </>
                      ) : null}
                      <span className="font-mono" data-i18n-ignore="">
                        {formatBytes(member.byteLen)}
                      </span>
                    </div>
                    {member.kind === "lmb" ? (
                      <div className="text-[10px] text-muted-foreground">{t("textures.lmbOpaque")}</div>
                    ) : null}
                  </div>
                  {member.kind === "nutexb" ? (
                    <div className="flex shrink-0 items-center gap-1">
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={isBusy}
                        onClick={() => void handleReplace(member)}
                      >
                        <Upload className="mr-1 h-3.5 w-3.5" />
                        {isMemberBusy ? t("textures.working") : t("textures.replace")}
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        className="h-8 w-8"
                        disabled={isBusy}
                        title={t("textures.export")}
                        aria-label={t("textures.export")}
                        onClick={() => void handleExport(member)}
                      >
                        <Download className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  ) : null}
                </div>
              );
            })}
          </div>
        </div>
      </div>
    );
  };

  const packName = mapping?.name ?? guiPackDisplayName(dplid, status);

  return (
    <AppRndModalShell
      titleId="gui-pack-textures-title"
      title={t("textures.title", { name: packName })}
      subtitle={formatDplid(dplid)}
      headerIcon={<Images className="h-5 w-5 text-primary" />}
      dimensions={TEXTURES_DIMENSIONS}
      storageKey="app.rnd-size.gui-pack-textures"
      onClose={onClose}
      closeDisabled={isBusy || isExtracting}
      headerActions={
        <div className="flex items-center gap-1.5">
          <GuiPackSourceBadge status={status} />
          {folderPath ? (
            <Button
              size="icon"
              variant="ghost"
              className="h-7 w-7"
              title={t("textures.openFolder")}
              aria-label={t("textures.openFolder")}
              onClick={() => void openPath(folderPath)}
            >
              <FolderOpen className="h-3.5 w-3.5" />
            </Button>
          ) : null}
          {contentPackIdentity && onRequestFhm2dRepack ? (
            <Button
              size="sm"
              variant="outline"
              className="h-7 px-2 text-xs"
              title={t("textures.repackTitle")}
              disabled={isBusy || isExtracting}
              onClick={() => onRequestFhm2dRepack(contentPackIdentity)}
            >
              <Package className="mr-1 h-3.5 w-3.5" />
              {t("textures.repack")}
            </Button>
          ) : null}
          {structureJsonPath ? (
            <Button
              size="icon"
              variant="ghost"
              className="h-7 w-7"
              title={t("common.reload")}
              aria-label={t("common.reload")}
              disabled={isLoadingMembers || isBusy}
              onClick={() => void loadMembers()}
            >
              <RefreshCw className="h-3.5 w-3.5" />
            </Button>
          ) : null}
        </div>
      }
      footer={
        members ? (
          <div className="flex items-center justify-between gap-2 px-4 py-3">
            <div className="flex gap-3 text-xs text-muted-foreground">
              <span>{t("textures.countTextures", { count: textureMembers.length })}</span>
              <span>{t("textures.countLmb", { count: lmbCount })}</span>
              {otherCount > 0 ? <span>{t("textures.countOther", { count: otherCount })}</span> : null}
            </div>
            <Button
              size="sm"
              variant="outline"
              disabled={isBusy || textureMembers.length === 0}
              onClick={() => void handleExportAll()}
            >
              <Download className="mr-1 h-3.5 w-3.5" />
              {isExportingAll ? t("textures.working") : t("textures.exportAll")}
            </Button>
          </div>
        ) : undefined
      }
    >
      {renderBody()}
    </AppRndModalShell>
  );
}
