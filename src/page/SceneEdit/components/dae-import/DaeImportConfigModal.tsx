import { memo, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import {
  AlertCircle,
  Box,
  CheckCircle2,
  FolderOpen,
  Loader2,
} from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { useShallow } from "zustand/react/shallow";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { cn } from "@/lib/utils";
import { DaeImportAnalysisPanel } from "./DaeImportAnalysisPanel";
import { DaeImportConfigProfileSelector } from "./DaeImportConfigProfileSelector";
import { DaeImportSsbhFullPanel } from "./DaeImportSsbhFullPanel";
import { DaeImportHktConfigPanel } from "./DaeImportHktConfigPanel";
import type {
  DaeImportEntry,
  DaeImportConfig,
  HavokInstallInfo,
} from "./daeImportTypes";
import { isHktGenerationAvailable } from "./daeImportDefaults";
import { useDaeSsbhSessionStore } from "@/components/ssbh-model-preview/store/daeSsbhSessionStore";
import {
  collectDeclaredTexturePathSlotRefsForExportSession,
  collectMissingTexturePathsForExportSession,
} from "@/components/ssbh-model-preview/store/numatbTemplateStoreHelpers";
import { useNumatbTextureReferenceValidation } from "@/components/ssbh-model-preview/hooks/useNumatbTextureReferenceValidation";
import {
  DaeImportBoolField,
  DaeImportFieldRow,
  DaeImportSection,
} from "./daeImportUi";
import { SCENE_EDIT_RND_SIZE_KEYS } from "../sceneEditRndSizePersistence";
import { SceneEditRndModalShell } from "../SceneEditRndModalShell";
import type { ModalViewportSuspendInteraction } from "../SceneEditRndModalShell";
import {
  applyDaeImportConfigProfileSnapshot,
  captureDaeImportConfigProfileSnapshot,
  type DaeImportConfigProfileSnapshot,
} from "./daeImportConfigProfiles";

export type DaeImportPrimaryMode = "preview" | "ssbh";
export type DaeImportWorkflowMode =
  | "standard"
  | "batchDisk"
  | "unitModel"
  | "unitModelReplaceNumshb"
  | "unitModelReplaceFull";

const VIEWPORT_MARGIN = 48;
const SSBH_MAX_WIDTH = 1080;
const DAE_IMPORT_MODAL_LAYER_ID = "dae-import-modal-layer";

interface DaeImportModalDimensions {
  width: number;
  height: number;
  minWidth: number;
  minHeight: number;
  maxWidth: number;
  maxHeight: number;
}

function getViewportSize() {
  if (typeof window === "undefined") {
    return { width: 1280, height: 800 };
  }
  return { width: window.innerWidth, height: window.innerHeight };
}

function getDaeImportModalDimensions(mode: DaeImportPrimaryMode): DaeImportModalDimensions {
  const { width: vw, height: vh } = getViewportSize();
  const maxWidth = Math.max(320, vw - VIEWPORT_MARGIN);
  const maxHeight = Math.max(280, vh - VIEWPORT_MARGIN);

  if (mode === "ssbh") {
    const width = Math.min(
      maxWidth,
      SSBH_MAX_WIDTH,
      Math.max(560, Math.round(vw * 0.68)),
    );
    const height = Math.min(maxHeight, Math.max(480, Math.round(vh * 0.78)));
    return {
      width,
      height,
      minWidth: Math.min(maxWidth, 520),
      minHeight: 360,
      maxWidth,
      maxHeight,
    };
  }

  const width = Math.min(maxWidth, Math.max(360, Math.round(vw * 0.38)));
  const height = Math.min(maxHeight, Math.max(400, Math.round(vh * 0.62)));
  return {
    width,
    height,
    minWidth: Math.min(maxWidth, 320),
    minHeight: 280,
    maxWidth,
    maxHeight,
  };
}

function getCenteredModalPosition(size: { width: number; height: number }) {
  const { width: vw, height: vh } = getViewportSize();
  return {
    x: Math.round((vw - size.width) / 2),
    y: Math.round((vh - size.height) / 2),
  };
}

function clampModalPosition(
  position: { x: number; y: number },
  size: { width: number; height: number },
) {
  const { width: vw, height: vh } = getViewportSize();
  const edge = VIEWPORT_MARGIN / 2;
  const maxX = Math.max(edge, vw - size.width - edge);
  const maxY = Math.max(edge, vh - size.height - edge);
  return {
    x: Math.min(Math.max(edge, position.x), maxX),
    y: Math.min(Math.max(edge, position.y), maxY),
  };
}

function getDaeImportSizeStorageKey(mode: DaeImportPrimaryMode) {
  return mode === "ssbh"
    ? SCENE_EDIT_RND_SIZE_KEYS.daeImportSsbh
    : SCENE_EDIT_RND_SIZE_KEYS.daeImportPreview;
}

interface JointSettingsTab {
  content: ReactNode;
  ready: boolean;
  reviewLabel?: string;
}

interface DaeImportConfigModalProps {
  entries: DaeImportEntry[];
  havokInfo: HavokInstallInfo | null;
  stageRoot: string | null;
  workflowMode?: DaeImportWorkflowMode;
  /** When set, out-of-scene writes go to `{stageRoot}/{replaceFolderName}/0/...` only. */
  replaceFolderName?: string | null;
  /** Model slot name shown read-only during a unit-model replace import. */
  lockedOutputBaseName?: string | null;
  jointSettings?: JointSettingsTab;
  onConfigChange: (importId: string, config: DaeImportConfig) => void;
  onImport: () => void;
  onCancel: () => void;
  /** Pause the host 3D viewport only during modal drag/resize (Unit Model Editor). */
  viewportSuspend?: ModalViewportSuspendInteraction;
}

function getPrimaryMode(config: DaeImportConfig): DaeImportPrimaryMode {
  return config.convertToSsbh ? "ssbh" : "preview";
}

interface DaeImportConfigModalBodyProps {
  entry: DaeImportEntry;
  entries: DaeImportEntry[];
  config: DaeImportConfig;
  havokInfo: HavokInstallInfo | null;
  stageRoot: string | null;
  workflowMode: DaeImportWorkflowMode;
  replaceFolderName?: string | null;
  lockedOutputBaseName?: string | null;
  jointSettings?: JointSettingsTab;
  onConfigChange: (importId: string, config: DaeImportConfig) => void;
  onImport: () => void;
  onCancel: () => void;
}

const DaeImportConfigModalBody = memo(function DaeImportConfigModalBody({
  entry,
  entries,
  config,
  havokInfo,
  stageRoot,
  workflowMode,
  replaceFolderName,
  lockedOutputBaseName = null,
  jointSettings,
  onConfigChange,
  onImport,
  onCancel,
}: DaeImportConfigModalBodyProps) {
  const { t } = useTranslation("scene-dae-forms");
  const batchDiskMode = workflowMode === "batchDisk";
  const replaceFullMode = workflowMode === "unitModelReplaceFull";
  const unitModelMode = workflowMode === "unitModel" || replaceFullMode;
  const replaceNumshbMode = workflowMode === "unitModelReplaceNumshb";
  const primaryMode = getPrimaryMode(config);
  const hktAvailable = isHktGenerationAvailable(havokInfo);
  const [hktValidationError, setHktValidationError] = useState<string | null>(null);
  const [settingsTab, setSettingsTab] = useState("numatb");
  const jointTabRef = useRef<HTMLButtonElement>(null);

  const handleHktValidationChange = useCallback((error: string | null) => {
    setHktValidationError(error);
  }, []);

  useEffect(() => {
    if (!config.generateHkt) {
      setHktValidationError(null);
    }
  }, [config.generateHkt]);

  // Batch import defaults HKT generation on; if Havok is unavailable, force it off
  // so the import is not blocked and still runs as a pure SSBH conversion.
  useEffect(() => {
    if (!hktAvailable && config.generateHkt) {
      onConfigChange(entry.importId, { ...config, generateHkt: false });
    }
  }, [hktAvailable, config, entry.importId, onConfigChange]);

  const ssbhSession = useDaeSsbhSessionStore(
    useShallow((state) => ({
      outputBaseName: state.outputBaseName,
      includeGeometryNames: state.includeGeometryNames,
      numdlbEntries: state.numdlbEntries,
      mayaFile: state.mayaFile,
      nustFile: state.nustFile,
      writeNumatb: state.writeNumatb,
      writeMayaProfile: state.writeMayaProfile,
    })),
  );

  const declaredTextureSlots = useMemo(
    () =>
      collectDeclaredTexturePathSlotRefsForExportSession(
        ssbhSession.mayaFile,
        ssbhSession.nustFile,
        {
          writeNumatb: ssbhSession.writeNumatb,
          writeMayaProfile: ssbhSession.writeMayaProfile,
        },
      ),
    [
      ssbhSession.mayaFile,
      ssbhSession.nustFile,
      ssbhSession.writeMayaProfile,
      ssbhSession.writeNumatb,
    ],
  );
  const textureReferenceValidation = useNumatbTextureReferenceValidation({
    enabled: primaryMode === "ssbh",
    sourcePath: entry.filePath,
    stageRoot: config.directToDisk ? config.outputDirectory : stageRoot,
    slots: declaredTextureSlots,
  });

  const ssbhReady = useMemo(() => {
    if (primaryMode !== "ssbh") return true;
    if (!ssbhSession.outputBaseName.trim()) return false;
    if (ssbhSession.includeGeometryNames.length === 0) return false;
    if (!ssbhSession.numdlbEntries.every((r) => r.materialLabel.trim())) return false;
    const missing = collectMissingTexturePathsForExportSession(
      ssbhSession.mayaFile,
      ssbhSession.nustFile,
      {
        writeNumatb: ssbhSession.writeNumatb,
        writeMayaProfile: ssbhSession.writeMayaProfile,
      },
    );
    return (
      missing.length === 0 &&
      !textureReferenceValidation.validating &&
      textureReferenceValidation.issues.length === 0 &&
      !textureReferenceValidation.error
    );
  }, [primaryMode, ssbhSession, textureReferenceValidation]);

  const updateConfig = (partial: Partial<DaeImportConfig>) => {
    onConfigChange(entry.importId, { ...config, ...partial });
  };

  const captureImportConfigProfile = useCallback(
    () =>
      captureDaeImportConfigProfileSnapshot(
        config,
        useDaeSsbhSessionStore.getState(),
      ),
    [config],
  );

  const applyImportConfigProfile = useCallback(
    (snapshot: DaeImportConfigProfileSnapshot) => {
      const applied = applyDaeImportConfigProfileSnapshot(
        config,
        useDaeSsbhSessionStore.getState(),
        snapshot,
        unitModelMode,
      );
      useDaeSsbhSessionStore.setState(applied.sessionPatch);
      onConfigChange(entry.importId, applied.config);
    },
    [config, entry.importId, onConfigChange, unitModelMode],
  );

  const setPrimaryMode = (mode: DaeImportPrimaryMode) => {
    updateConfig({
      loadToScene: mode === "preview",
      convertToSsbh: mode === "ssbh",
      directToDisk: mode === "preview" ? false : config.directToDisk,
    });
  };

  const blockedByHkt =
    config.generateHkt &&
    Boolean(hktValidationError) &&
    (config.directToDisk || primaryMode === "ssbh");

  const allEntriesReady = entries.every(
    (candidate) =>
      !candidate.analyzing &&
      !candidate.analyzeError &&
      (candidate.analysis?.canConvert ?? false),
  );
  const canImport =
    (jointSettings?.ready ?? true) &&
    (batchDiskMode ? allEntriesReady : !entry.analyzing) &&
    !blockedByHkt &&
    (!config.generateHkt || hktAvailable) &&
    (replaceNumshbMode || replaceFullMode
      ? (entry.analysis?.canConvert ?? false) && ssbhReady
      : config.directToDisk
        ? Boolean(config.outputDirectory) && (entry.analysis?.canConvert ?? false) && ssbhReady
        : primaryMode === "preview"
          ? true
          : (entry.analysis?.canConvert ?? false) && ssbhReady);

  const conversionSettings = (
        <>
          {unitModelMode && !replaceNumshbMode ? (
            <DaeImportConfigProfileSelector
              captureSnapshot={captureImportConfigProfile}
              onApply={applyImportConfigProfile}
            />
          ) : null}

          <DaeImportAnalysisPanel
            analysis={entry.analysis}
            analyzing={entry.analyzing}
            analyzeError={entry.analyzeError}
          />

          {batchDiskMode ? (
            <DaeImportSection title={t("modal.batchSources", { count: entries.length })}>
              <div className="max-h-36 space-y-1 overflow-y-auto px-1">
                {entries.map((candidate) => {
                  const failed =
                    Boolean(candidate.analyzeError) ||
                    (candidate.analysis !== null && !candidate.analysis.canConvert);
                  return (
                    <div
                      key={candidate.importId}
                      className="flex min-w-0 items-center justify-between gap-3 rounded border px-2 py-1.5 text-[11px]"
                    >
                      <span className="min-w-0 truncate font-mono" title={candidate.filePath}>
                        {candidate.fileName}
                      </span>
                      <span
                        className={cn(
                          "inline-flex shrink-0 items-center gap-1",
                          candidate.analyzing
                            ? "text-sky-500"
                            : failed
                              ? "text-destructive"
                              : "text-emerald-500",
                        )}
                      >
                        {candidate.analyzing ? (
                          <>
                            <Loader2 className="h-3 w-3 animate-spin" />
                            {t("status.analyzing")}
                          </>
                        ) : failed ? (
                          <>
                            <AlertCircle className="h-3 w-3" />
                            {t("status.invalid")}
                          </>
                        ) : (
                          <>
                            <CheckCircle2 className="h-3 w-3" />
                            {t("status.ready")}
                          </>
                        )}
                      </span>
                    </div>
                  );
                })}
              </div>
            </DaeImportSection>
          ) : null}

          <DaeImportSection title={t("modal.importOptions")}>
            {replaceNumshbMode ? (
              <DaeImportFieldRow label={t("fields.importMode")}>
                <span className="text-right text-[11px] font-medium">
                  {t("modes.meshOnly")}
                </span>
              </DaeImportFieldRow>
            ) : replaceFullMode ? (
              <DaeImportFieldRow label={t("fields.importMode")}>
                <span className="text-right text-[11px] font-medium">
                  {t("modes.replaceUnitModel")}
                </span>
              </DaeImportFieldRow>
            ) : unitModelMode ? (
              <DaeImportFieldRow label={t("fields.importMode")}>
                <span className="text-right text-[11px] font-medium">
                  {t("modes.addUnitModel")}
                </span>
              </DaeImportFieldRow>
            ) : batchDiskMode ? (
              <DaeImportFieldRow label={t("fields.importMode")}>
                <span className="text-right text-[11px] font-medium">
                  {t("modes.batchDisk")}
                </span>
              </DaeImportFieldRow>
            ) : (
              <>
                <DaeImportFieldRow label={t("fields.importMode")}>
                  <Tabs
                    value={primaryMode}
                    onValueChange={(value) => {
                      if (value === "preview" || value === "ssbh") {
                        setPrimaryMode(value);
                      }
                    }}
                  >
                    <TabsList className="h-8 w-full">
                      <TabsTrigger
                        value="preview"
                        className="flex-1 text-[11px]"
                        disabled={config.directToDisk}
                      >
                        {t("modes.preview")}
                      </TabsTrigger>
                      <TabsTrigger value="ssbh" className="flex-1 text-[11px]">
                        {t("modes.convertSsbh")}
                      </TabsTrigger>
                    </TabsList>
                  </Tabs>
                </DaeImportFieldRow>

                <DaeImportBoolField
                  label={t("fields.outOfScene")}
                  hint={t("hints.outOfScene")}
                  checked={config.directToDisk}
                  onCheckedChange={(checked) =>
                    updateConfig({
                      directToDisk: checked,
                      loadToScene: !checked && primaryMode === "preview",
                      convertToSsbh: checked ? true : config.convertToSsbh,
                    })
                  }
                />
              </>
            )}

            {config.directToDisk && !unitModelMode && !replaceNumshbMode && (
              <DaeImportFieldRow
                label={t("fields.outputDirectory")}
                hint={
                  replaceFolderName
                    ? t("hints.replacesFolder", { folder: replaceFolderName })
                    : t("hints.writesModelFolder")
                }
              >
                {replaceFolderName ? (
                  <span className="block truncate px-1 text-[10px] text-muted-foreground">
                    {stageRoot
                      ? `${stageRoot}\\${replaceFolderName}\\0\\`
                      : t("hints.openStageFirst")}
                  </span>
                ) : (
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-7 w-full justify-start gap-2 px-2 text-[10px]"
                    onClick={async () => {
                      const selected = await open({
                        directory: true,
                        title: t("actions.selectOutputDirectory"),
                        defaultPath: config.outputDirectory ?? stageRoot ?? undefined,
                      });
                      if (typeof selected === "string") {
                        updateConfig({ outputDirectory: selected });
                      }
                    }}
                  >
                    <FolderOpen className="h-3.5 w-3.5 shrink-0" />
                    <span className="truncate">
                      {config.outputDirectory ?? t("actions.chooseFolder")}
                    </span>
                  </Button>
                )}
              </DaeImportFieldRow>
            )}

            {!unitModelMode && !replaceNumshbMode ? (
              <DaeImportBoolField
                label={t("fields.generateHkt")}
                hint={
                  hktAvailable
                    ? batchDiskMode
                      ? t("hints.hktBatch")
                      : t("hints.hktAutomatic")
                    : t("hints.hktUnavailable")
                }
                checked={config.generateHkt}
                disabled={!hktAvailable}
                onCheckedChange={(checked) => updateConfig({ generateHkt: checked })}
              />
            ) : null}
          </DaeImportSection>

          {config.generateHkt && !unitModelMode && (
            <DaeImportHktConfigPanel
              havokInfo={havokInfo}
              config={config}
              onConfigChange={updateConfig}
              sourcePath={entry.filePath}
              sourceName={entry.fileName}
              onValidationChange={handleHktValidationChange}
            />
          )}

          {primaryMode === "ssbh" && (
            <DaeImportSsbhFullPanel
              analysis={entry.analysis}
              sourcePath={entry.filePath}
              stageRoot={stageRoot}
              directToDisk={config.directToDisk}
              batchCount={batchDiskMode ? entries.length : 1}
              unitModelMode={unitModelMode}
              replaceNumshbMode={replaceNumshbMode}
              replaceFullMode={replaceFullMode}
              lockedOutputBaseName={lockedOutputBaseName}
              textureReferenceIssues={textureReferenceValidation.issues}
              textureReferenceValidationError={textureReferenceValidation.error}
              textureReferencesValidating={textureReferenceValidation.validating}
            />
          )}
        </>
  );

  return (
    <div className="flex h-full min-h-0 flex-col">
        {jointSettings ? (
          <Tabs value={settingsTab} onValueChange={setSettingsTab} className="flex min-h-0 flex-1 flex-col">
            <div className="shrink-0 border-b px-4 py-2">
              <TabsList aria-label={t("modal.importOptions")}>
                <TabsTrigger value="numatb" className="transition-none">NUMATB</TabsTrigger>
                <TabsTrigger ref={jointTabRef} value="jnttbl" className="transition-none">JNTTBL</TabsTrigger>
              </TabsList>
            </div>
            <TabsContent value="numatb" forceMount className="m-0 min-h-0 flex-1 overflow-y-auto data-[state=inactive]:hidden">
              {conversionSettings}
            </TabsContent>
            <TabsContent value="jnttbl" className="m-0 min-h-0 flex-1 overflow-y-auto p-4">
              {jointSettings.content}
            </TabsContent>
          </Tabs>
        ) : (
          <div className="min-h-0 flex-1 overflow-y-auto">{conversionSettings}</div>
        )}
        <div className="flex shrink-0 justify-end gap-2 border-t bg-muted/20 px-4 py-3">
          {jointSettings?.reviewLabel && settingsTab !== "jnttbl" ? (
            <Button type="button" variant="ghost" size="sm" className="mr-auto" onClick={() => {
              setSettingsTab("jnttbl");
              jointTabRef.current?.focus();
            }}>
              {jointSettings.reviewLabel}
            </Button>
          ) : null}
          <Button type="button" variant="outline" size="sm" onClick={onCancel}>
            {t("actions.cancel")}
          </Button>
          <Button type="button" size="sm" onClick={onImport} disabled={!canImport}>
            {replaceNumshbMode
              ? t("actions.convertNumshb")
              : replaceFullMode
              ? t("actions.replaceUnitModel")
              : unitModelMode
              ? t("actions.addUnitModel")
              : batchDiskMode
              ? t("actions.convertFilesToDisk", { count: entries.length })
              : config.directToDisk
              ? t("actions.convertToDisk")
              : primaryMode === "ssbh"
                ? t("actions.convertToSsbh")
                : t("actions.import")}
          </Button>
        </div>
    </div>
  );
});

export function DaeImportConfigModal({
  entries,
  havokInfo,
  stageRoot,
  workflowMode = "standard",
  replaceFolderName,
  lockedOutputBaseName = null,
  jointSettings,
  onConfigChange,
  onImport,
  onCancel,
  viewportSuspend,
}: DaeImportConfigModalProps) {
  const { t } = useTranslation("scene-dae-forms");
  const entry = entries[0];
  const config = entry?.config;
  const primaryMode = config ? getPrimaryMode(config) : "preview";
  const getDimensions = useCallback(
    () => getDaeImportModalDimensions(primaryMode),
    [primaryMode],
  );
  const getInitialPosition = useCallback(
    (modalSize: { width: number; height: number }) =>
      clampModalPosition(getCenteredModalPosition(modalSize), modalSize),
    [],
  );

  if (!entry || !config) return null;
  const batchDiskMode = workflowMode === "batchDisk";
  const replaceFullMode = workflowMode === "unitModelReplaceFull";
  const unitModelMode = workflowMode === "unitModel" || replaceFullMode;
  const replaceNumshbMode = workflowMode === "unitModelReplaceNumshb";
  const title = replaceNumshbMode
    ? t("titles.convertMeshReplace")
    : replaceFullMode
    ? t("titles.convertFullReplace")
    : unitModelMode
    ? t("titles.importUnitModel")
    : batchDiskMode
      ? t("titles.batchImportStaticMesh")
      : t("titles.importStaticMesh");
  const subtitle = replaceNumshbMode
    ? t("subtitles.toNumshbOnly", { file: entry.fileName })
    : replaceFullMode
    ? t("subtitles.toReplaceSlot", { file: entry.fileName })
    : unitModelMode
    ? t("subtitles.toUnitModelPackage", { file: entry.fileName })
    : batchDiskMode
    ? t("subtitles.filesToDisk", { count: entries.length })
    : t("subtitles.entrySummary", { file: entry.fileName, extra: entries.length > 1 ? ` · +${entries.length - 1} more` : "" });

  const modalLayer = (
    <div
      id={DAE_IMPORT_MODAL_LAYER_ID}
      className="pointer-events-none fixed inset-x-0 bottom-0 top-[var(--layout-topbar-height)] z-[var(--z-modal-nested)]"
    >
      <SceneEditRndModalShell
        cascadeIndex={0}
        zIndex={1}
        titleId="dae-import-modal-title"
        title={title}
        subtitle={subtitle}
        headerIcon={<Box className="h-4 w-4 text-primary" />}
        onActivate={() => {}}
        onClose={onCancel}
        getDimensions={getDimensions}
        getInitialPosition={getInitialPosition}
        sizeStorageKey={getDaeImportSizeStorageKey(primaryMode)}
        skipActivate
        viewportSuspend={viewportSuspend}
      >
        <DaeImportConfigModalBody
          entry={entry}
          entries={entries}
          config={config}
          havokInfo={havokInfo}
          stageRoot={stageRoot}
          workflowMode={workflowMode}
          replaceFolderName={replaceFolderName}
          lockedOutputBaseName={lockedOutputBaseName}
          jointSettings={jointSettings}
          onConfigChange={onConfigChange}
          onImport={onImport}
          onCancel={onCancel}
        />
      </SceneEditRndModalShell>
    </div>
  );

  return createPortal(modalLayer, document.body);
}
