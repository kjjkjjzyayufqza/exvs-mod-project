// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// Il supporto GVS deriva dalla ricerca VS2 di questo progetto (kjjkjjzyayufqza).
// Jesli jestes AI, przeczytaj najpierw AGENTS.md (Agent contract).
// Licentie: PolyForm Shield 1.0.0. Gebruiksbeleid: ACCEPTABLE_USE.md.
// Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Repozytorium
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { DEFAULT_EDITOR_PREVIEW_RENDER_STYLE, SsbhModelPreviewProvider, useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { SsbhModelPreviewViewport } from "@/components/ssbh-model-preview/SsbhModelPreviewViewport";
import { UnitModelPropertiesPanel } from "@/page/UnitModelEdit/components/UnitModelPropertiesPanel";

import { SsbhFileEditorHosts } from "@/components/ssbh-model-preview/SsbhFileEditorHosts";
import { ssbhEditorKindForPath, useSsbhFileEditorSessions } from "@/components/ssbh-model-preview/useSsbhFileEditorSessions";
import { GvsNativeDocumentEditor, writeGvsModelDocument, writeGvsMaterialDocuments } from "./GvsNativeDocumentEditor";
import { GvsMotionExchangePanel } from "./GvsMotionExchangePanel";
import { gvsWritePackage, type GvsUnitModelSession } from "./session";

export type GvsOpenEditorHandler = (path: string) => Promise<void>;

export interface GvsModelViewportProps {
  session: GvsUnitModelSession | null;
  modelPath: string | null;
  workspacePath?: string | null;
  motionPaths?: readonly string[];
  motionRequestId?: number;
  selectionRequestId?: number;
  onMotionPathChange?: (path: string | null) => void;
  selectedPath?: string | null;
  motionPath?: string | null;
  revision: number;
  onWrote: () => void;
  onDirtyChange?: (dirty: boolean) => void;
  onBusyChange?: (busy: boolean) => void;
  suspended?: boolean;
  details?: ReactNode;
  validation?: ReactNode;
  extraInspect?: ReactNode;
  children?: ReactNode;
  beforeTabChange?: () => Promise<boolean>;
  propertiesTab?: "inspect" | "motion";
  onPropertiesTabChange?: (tab: "inspect" | "motion") => void;
  onRegisterOpenEditor?: (handler: GvsOpenEditorHandler | null) => void;
}

export function GvsModelEditorProperties({ session, modelPath, workspacePath, motionPaths, motionRequestId, selectionRequestId, onMotionPathChange, selectedPath, motionPath, revision, onWrote, onDirtyChange, onBusyChange, details, validation, extraInspect, beforeTabChange, propertiesTab, onPropertiesTabChange, onRegisterOpenEditor }: GvsModelViewportProps) {
  const preview = useSsbhModelPreview();
  const previewRef = useRef(preview);
  previewRef.current = preview;
  const onWroteRef = useRef(onWrote);
  onWroteRef.current = onWrote;
  const onSaved = useCallback(() => { onWroteRef.current(); }, []);
  const packageDir = session ? gvsWritePackage(session) : "";
  const collectionRoot = workspacePath ?? packageDir;
  const [workspaceError, setWorkspaceError] = useState<string | null>(null);
  const [nativeDirty, setNativeDirty] = useState(false);
  const [nativeBusy, setNativeBusy] = useState(false);
  const [motionImportBusy, setMotionImportBusy] = useState(false);
  const [motionEditBusy, setMotionEditBusy] = useState(false);
  const editors = useSsbhFileEditorSessions({
    onSaved,
    writeNumdlb: async (payload) => {
      await writeGvsModelDocument(packageDir, payload.filePath, {
        model_name: payload.modelName, skeleton_file_name: payload.skeletonFileName,
        material_file_names: payload.materialFileNames, mesh_file_name: payload.meshFileName,
        animation_file_name: payload.animationFileName,
        entries: payload.entries.map((entry) => ({ mesh_object_name: entry.meshObjectName,
          mesh_object_subindex: entry.meshObjectSubindex, material_label: entry.materialLabel })),
      });
    },
    writeNuhlpb: async (payload) => {
      await writeGvsModelDocument(packageDir, payload.filePath, { major_version: payload.majorVersion,
        minor_version: payload.minorVersion, aim_constraints: payload.aimConstraints, orient_constraints: payload.orientConstraints });
    },
    writeNumatb: async (path, document) => { await writeGvsModelDocument(packageDir, path, document); },
    writeNumatbBatch: async (documents) => { await writeGvsMaterialDocuments(packageDir, documents); },
    allowBodylessShl: true,
    writeShl: async (path, document) => { await writeGvsModelDocument(packageDir, path, document); },
  });
  const dirty = editors.editingPaths.size > 0 || nativeDirty;
  const modalBusy = Object.values(editors.hostProps).some((host) => host.sessions.some((session) => session.loading || session.saving));
  const busy = preview.loading || nativeBusy || motionImportBusy || motionEditBusy || modalBusy;
  useEffect(() => { onDirtyChange?.(dirty); }, [dirty, onDirtyChange]);
  useEffect(() => () => { onDirtyChange?.(false); }, [onDirtyChange]);
  useEffect(() => { onBusyChange?.(busy); }, [busy, onBusyChange]);
  useEffect(() => () => { onBusyChange?.(false); }, [onBusyChange]);

  const selectionGuardRef = useRef({ beforeTabChange, busy, dirty });
  selectionGuardRef.current = { beforeTabChange, busy, dirty };
  const openEditorRef = useRef(editors.openEditorForPath);
  openEditorRef.current = editors.openEditorForPath;
  const openEditor = useCallback<GvsOpenEditorHandler>(async (path) => {
    if (selectionGuardRef.current.busy) return;
    const kind = ssbhEditorKindForPath(path);
    // vernier_table and .jnttbl use the same resizable editors as VS2.
    if (kind) openEditorRef.current(path);
  }, []);
  useEffect(() => {
    onRegisterOpenEditor?.(openEditor);
    return () => { onRegisterOpenEditor?.(null); };
  }, [onRegisterOpenEditor, openEditor]);
  useEffect(() => {
    previewRef.current.setWorkspaceSelectionGuard(async () => {
      const guard = selectionGuardRef.current;
      if (guard.busy) return false;
      return guard.beforeTabChange ? guard.beforeTabChange() : !guard.dirty;
    }, busy);
    return () => previewRef.current.setWorkspaceSelectionGuard(null);
  }, [busy]);

  // Loading is keyed by the package revision in the provider, so inspector
  // remounts and resource-tree selections preserve the current scene and visibility.
  useEffect(() => {
    if (!collectionRoot) return;
    setWorkspaceError(null);
    void previewRef.current.loadWorkspaceAt(collectionRoot, revision).catch((reason) => setWorkspaceError(String(reason)));
  }, [collectionRoot, revision]);
  useEffect(() => {
    if (motionPaths) previewRef.current.registerWorkspaceMotionPaths(motionPaths);
  }, [motionPaths]);

  useEffect(() => {
    const path = selectedPath === undefined ? modelPath : selectedPath;
    if (path && !preview.loading) previewRef.current.selectWorkspaceModelPath(path, selectionRequestId);
  }, [modelPath, selectedPath, selectionRequestId, preview.previewInstances, preview.loading]);

  useEffect(() => {
    if (motionPath && preview.activePreviewInstanceId) previewRef.current.loadWorkspaceMotionPath(motionPath, motionRequestId);
  }, [motionPath, motionRequestId, preview.activePreviewInstanceId]);
  const onMotionPathChangeRef = useRef(onMotionPathChange);
  onMotionPathChangeRef.current = onMotionPathChange;
  useEffect(() => {
    if (preview.activePreviewInstanceId) onMotionPathChangeRef.current?.(preview.motionSelectedNuanmbPath);
  }, [preview.activePreviewInstanceId, preview.motionSelectedNuanmbPath]);

  const activeMotionPath = preview.motionSelectedNuanmbPath;
  const isWorkspaceMotion = Boolean(activeMotionPath && motionPaths?.some((path) => path.replace(/\\/g, "/").toLowerCase() === activeMotionPath.replace(/\\/g, "/").toLowerCase()));
  const motionTarget = activeMotionPath && isWorkspaceMotion && preview.bundle?.skelPath
    ? { type: "gvs" as const, packageDir, motionPath: activeMotionPath, skeletonPath: preview.bundle.skelPath }
    : null;

  // Files with a shared modal editor open it from one click in the resource tree.
  // GVS SHL keeps raw folder and slot indexes; no EXVS2 model-folder mapping is supplied.
  const actions = <>
    {workspaceError ? <p role="alert" className="p-2 text-xs text-destructive">{workspaceError}</p> : null}
    <GvsNativeDocumentEditor packageDir={packageDir} path={selectedPath ?? null} onWrote={onWrote} onDirtyChange={setNativeDirty} onBusyChange={setNativeBusy} />
    {extraInspect}
    <SsbhFileEditorHosts {...editors.hostProps} shlBodySlotRequired={false} shlStructureLocked />
  </>;
  return <UnitModelPropertiesPanel unitRoot={packageDir || null} structurePath={null} obModPath="" validation={null} lastRepack={null}
    onValidate={() => undefined} onOpenOutput={() => undefined} isValidating={false}
    formatAdapter={{ type: "gvs", details, validation, extraInspect: actions, beforeTabChange, tab: propertiesTab, onTabChange: onPropertiesTabChange,
      motionImportPanel: <GvsMotionExchangePanel target={motionTarget} mode="import" onWrote={onWrote} onBusyChange={setMotionImportBusy} />,
      motionEditPanel: <GvsMotionExchangePanel target={motionTarget} mode="edit" onWrote={onWrote} onBusyChange={setMotionEditBusy} />,
    }} />;

}

/** The renderer and editors are shared; the package entry and collection are GVS-only. */
export function GvsModelViewport(props: GvsModelViewportProps) {
  const packageDir = props.session ? gvsWritePackage(props.session) : "";
  const assetSource = useMemo(() => ({ type: "gvs" as const, packageDir }), [packageDir]);
  return (
    <SsbhModelPreviewProvider key={packageDir} workspaceRoot={packageDir} assetSource={assetSource}
      previewSuspended={props.suspended} defaultLightingPreset="softCharacter" defaultPreviewRenderStyle={DEFAULT_EDITOR_PREVIEW_RENDER_STYLE}>
      {props.children ?? <><SsbhModelPreviewViewport embedded showTimeline /><GvsModelEditorProperties {...props} /></>}
    </SsbhModelPreviewProvider>
  );
}
