/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { confirm } from "@tauri-apps/plugin-dialog";
import { exists } from "@tauri-apps/plugin-fs";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { TooltipProvider } from "@/components/ui/tooltip";
import { UnitModelToolbar } from "@/page/UnitModelEdit/components/UnitModelToolbar";
import { UnitModelEditorShell } from "@/components/unit-model-editor/UnitModelEditorShell";
import { SsbhModelPreviewViewport, type SsbhModelPreviewViewportHandle } from "@/components/ssbh-model-preview/SsbhModelPreviewViewport";
import { DaeExportDialog, type DaeExportConfig } from "@/page/SceneEdit/components/DaeExportDialog";
import { buildUnitModelExportDialogState } from "@/page/UnitModelEdit/utils/unitModelExport";
import { writeObjectAsFBX } from "@/page/SceneEdit/utils/fbxExportService";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { ssbhEditorKindForPath } from "@/components/ssbh-model-preview/useSsbhFileEditorSessions";
import { pickPath } from "@/lib/dialogPathMemory";
import type { GvsUnitModelValidation } from "../types";
import { FolderTree, Image, ScanLine, X } from "lucide-react";
import { UNIT_MODEL_HIERARCHY_TABS_LIST, UNIT_MODEL_HIERARCHY_TAB_TRIGGER, UNIT_MODEL_HIERARCHY_TAB_BADGE } from "@/page/UnitModelEdit/utils/unitModelEditorSettings";
import { GvsModdingPanels } from "./GvsModdingPanels";
import type { GvsUnitModelInventory } from "./gvsUnitModelModdingTypes";
import { createGvsUnitModelTreeApi } from "./gvsUnitModelTreeApi";
import { GvsValidationReport } from "./GvsValidationReport";
import { classifyGvsResource, GVS_HIERARCHY_CATEGORIES, type GvsHierarchyCategory } from "./unitModelResources";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useNavigationGuardRegistration } from "@/layout/NavigationGuardContext";
import { joinPath } from "../../ps4-common/format";
import { confirmRepack, repackChangeLine } from "../../ps4-common/repackConfirm";
import { readSetting, readSettingMirror } from "../../ps4-common/settings";
import type { PackageStatus } from "../../ps4-common/types";
import { gvsApi } from "../api";
import type { GvsModelBundleView } from "../types";
import { GvsModelViewport, GvsModelEditorProperties, type GvsOpenEditorHandler } from "./GvsModelViewport";
import { GvsSessionEditors, type GvsEditorTab } from "./GvsSessionEditors";
import { GvsParamModals, type GvsParamOpenRequest } from "./GvsParamModals";
import { GvsSessionPreview } from "./GvsSessionPreview";
import { GvsSessionTree } from "./GvsSessionTree";
import { firstGroupIndexes, type GroupIndexes, type SessionPick } from "./selection";
import { gvsWritePackage, type GvsUnitModelSession } from "./session";
import { useArchiveView } from "./useArchiveView";
import { collectGvsFbxTextureSources } from "./gvsFbxTextureSources";

export interface GvsSessionPanelProps {
  session: GvsUnitModelSession | null;
  onClose: () => void;
  onOpenFolder?: () => Promise<boolean>;
  onExtract?: () => Promise<boolean>;
  isActive?: boolean;
  openingBusy?: boolean;
}

export function GvsSessionPanel(props: GvsSessionPanelProps) {
  const [modelImportSuspended, setModelImportSuspended] = useState(false);
  return <GvsModelViewport session={props.session} modelPath={null} revision={0} onWrote={() => undefined} suspended={props.isActive === false || modelImportSuspended}>
    <TooltipProvider><GvsEditorContents {...props} onViewportSuspendChange={setModelImportSuspended} /></TooltipProvider>
  </GvsModelViewport>;
}

function GvsEditorContents({ session, onClose, onOpenFolder, onExtract, openingBusy = false, isActive = true, onViewportSuspendChange }: GvsSessionPanelProps & { onViewportSuspendChange: (suspended: boolean) => void }) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const packageDir = session ? gvsWritePackage(session) : "";
  const [modRoot, setModRoot] = useState(() => readSettingMirror("gvs.modRoot"));
  useEffect(() => {
    let cancelled = false;
    void readSetting("gvs.modRoot").then((root) => {
      if (!cancelled) setModRoot(root);
    }).catch(() => undefined);
    return () => { cancelled = true; };
  }, []);
  const p = useSsbhModelPreview();
  const effectDir = session?.effect.packages[0] ?? null;
  const soundDir = session?.sound.packages[0] ?? null;
  const chara = useArchiveView(packageDir || null);
  const effect = useArchiveView(effectDir);
  const sound = useArchiveView(soundDir);
  const archivesRef = useRef({ chara, effect, sound });
  const treeMutations = useMemo(() => createGvsUnitModelTreeApi(chara.view?.manifest), [chara.view?.manifest]);
  archivesRef.current = { chara, effect, sound };
  const [view, setView] = useState<GvsModelBundleView | null>(null);
  const [inventory, setInventory] = useState<GvsUnitModelInventory | null>(null);
  const [inventoryLoading, setInventoryLoading] = useState(false);
  const [moddingBusy, setModdingBusy] = useState(false);
  const [moddingDirty, setModdingDirty] = useState(false);
  const [moddingDraftEpoch, setModdingDraftEpoch] = useState(0);
  const [status, setStatus] = useState<PackageStatus | null>(null);
  const [groups, setGroups] = useState<GroupIndexes>({ model: null, param: null, motion: null });
  const groupsRef = useRef(groups); groupsRef.current = groups;
  const viewRef = useRef(view); viewRef.current = view;
  const [active, setActive] = useState<SessionPick | null>(null);
  const [tab, setTab] = useState<GvsEditorTab>("model");
  const [leftTab, setLeftTab] = useState<"hierarchy" | "textures" | "icons">("hierarchy");
  const [category, setCategory] = useState<GvsHierarchyCategory>("all");
  const [motionRequestPath, setMotionRequestPath] = useState<string | null>(null);
  const [motionRequestId, setMotionRequestId] = useState(0);
  const [selectionRequestId, setSelectionRequestId] = useState(0);
  const [propertiesTab, setPropertiesTab] = useState<"inspect" | "motion">("inspect");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [reextracting, setReextracting] = useState(false);
  const [editorBusy, setEditorBusy] = useState(false);
  const [packBusy, setPackBusy] = useState(false);
  const [treeBusy, setTreeBusy] = useState(false);
  const [transferBusy, setTransferBusy] = useState(false);
  const [previewBusy, setPreviewBusy] = useState(false);
  const [editorDirty, setEditorDirty] = useState(false);
  const [paramDirty, setParamDirty] = useState(false);
  const [paramRequest, setParamRequest] = useState<GvsParamOpenRequest | null>(null);
  const [previewDirty, setPreviewDirty] = useState(false);
  const [draftEpoch, setDraftEpoch] = useState(0);
  const [revision, setRevision] = useState(0);
  const [validation, setValidation] = useState<GvsUnitModelValidation | null>(null);
  const [lastOutput, setLastOutput] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [exportOpen, setExportOpen] = useState(false);
  const [exportInstanceIds, setExportInstanceIds] = useState<string[] | null>(null);
  const viewportHandle = useRef<SsbhModelPreviewViewportHandle | null>(null);
  const openEditorRef = useRef<GvsOpenEditorHandler | null>(null);
  const registerOpenEditor = useCallback((handler: GvsOpenEditorHandler | null) => { openEditorRef.current = handler; }, []);
  const dirty = editorDirty || previewDirty || moddingDirty || paramDirty;
  const busy = openingBusy || loading || inventoryLoading || moddingBusy || reextracting || editorBusy || packBusy || treeBusy || transferBusy || previewBusy;
  const reportError = useCallback((message: string) => setError(message), []);
  const dirtyRef = useRef(dirty); dirtyRef.current = dirty;

  const discardDrafts = useCallback(() => {
    setEditorDirty(false); setPreviewDirty(false); setModdingDirty(false); setParamDirty(false); setParamRequest(null);
    setDraftEpoch((value) => value + 1); setModdingDraftEpoch((value) => value + 1);
  }, []);
  const guardCopy = useMemo(() => (dirty || busy) && isActive ? {
    title: busy ? t("modelEditor.busyNavigationTitle", { defaultValue: "File operation in progress" }) : t("modelEditor.unsavedTitle"),
    description: busy ? t("modelEditor.busyNavigationDescription", { defaultValue: "Wait for the current file operation to finish before leaving this editor." }) : t("modelEditor.unsavedDescription"),
    stayLabel: t("modelEditor.stay"), discardLabel: busy ? t("modelEditor.busyNavigationLeave", { defaultValue: "Leave" }) : t("modelEditor.discard"),
    discardDisabled: busy, onDiscard: discardDrafts,
  } : null, [dirty, busy, isActive, discardDrafts, t]);
  useNavigationGuardRegistration(guardCopy);
  const beforeLeave = useCallback(async () => {
    if (!dirtyRef.current) return true;
    const accepted = await confirm(t("modelEditor.unsavedDescription"), { title: t("modelEditor.unsavedTitle"), kind: "warning" });
    if (accepted) discardDrafts();
    return accepted;
  }, [discardDrafts, t]);
  const beforeModdingMutate = useCallback(async () => {
    if (!editorDirty && !previewDirty && !paramDirty) return true;
    const accepted = await confirm(t("modelEditor.unsavedDescription"), { title: t("modelEditor.unsavedTitle"), kind: "warning" });
    if (accepted) { setEditorDirty(false); setPreviewDirty(false); setParamDirty(false); setParamRequest(null); setDraftEpoch((value) => value + 1); }
    return accepted;
  }, [editorDirty, previewDirty, paramDirty, t]);

  const applyBundle = useCallback((next: GvsModelBundleView) => {
    const previous = viewRef.current;
    const defaults = firstGroupIndexes(next.bundle.members);
    const resolve = (group: keyof GroupIndexes) => {
      const path = previous?.bundle.members.find((member) => member.index === groupsRef.current[group])?.path;
      return next.bundle.members.find((member) => member.group === group && member.path === path)?.index ?? defaults[group];
    };
    setGroups({ model: resolve("model"), param: resolve("param"), motion: resolve("motion") });
    setActive((current) => {
      if (!current || current.role !== "chara" || !previous) return current;
      const path = previous.bundle.members.find((member) => member.index === current.index)?.path;
      const replacement = next.bundle.members.find((member) => member.path === path);
      return replacement ? { role: "chara", index: replacement.index } : null;
    });
    setView(next);
  }, []);
  const refreshStatus = useCallback(async () => {
    const next = await gvsApi.packageStatus(packageDir, session?.workspaceRoot ?? "");
    setStatus(next);
  }, [packageDir, session?.workspaceRoot ?? ""]);
  const reloadBundle = useCallback(async () => { if (packageDir) applyBundle(await gvsApi.modelBundle(packageDir)); }, [applyBundle, packageDir]);
  const reloadInventory = useCallback(async () => {
    if (!packageDir) return;
    const next = await gvsApi.unitModelInventory(packageDir);
    if (next.format !== "gvs") throw new Error("Invalid GVS model inventory type");
    setInventory(next);
  }, [packageDir]);
  const afterWrite = useCallback(() => {
    setLoading(true);
    setValidation(null);
    setRevision((value) => value + 1);
    archivesRef.current.chara.reload();
    void Promise.all([reloadBundle(), refreshStatus(), reloadInventory()]).catch((reason: unknown) => reportError(String(reason))).finally(() => setLoading(false));
  }, [refreshStatus, reloadBundle, reloadInventory, reportError]);
  useEffect(() => {
    let cancelled = false;
    if (!packageDir) { setInventory(null); setInventoryLoading(false); return; }
    setInventoryLoading(true);
    void gvsApi.unitModelInventory(packageDir).then((next) => {
      if (next.format !== "gvs") throw new Error("Invalid GVS model inventory type");
      if (!cancelled) setInventory(next);
    }).catch((reason: unknown) => { if (!cancelled) reportError(String(reason)); }).finally(() => { if (!cancelled) setInventoryLoading(false); });
    return () => { cancelled = true; };
  }, [packageDir, reportError]);
  useEffect(() => {
    let cancelled = false;
    setMotionRequestPath(null); setTab("model"); setLeftTab("hierarchy"); setCategory("all");
    if (!packageDir) { setView(null); setActive(null); setLoading(false); setValidation(null); return; }
    setLoading(true);
    void Promise.all([gvsApi.modelBundle(packageDir), gvsApi.packageStatus(packageDir, session?.workspaceRoot ?? "")]).then(([bundle, nextStatus]) => {
      if (cancelled) return;
      applyBundle(bundle); setStatus(nextStatus);
      const first = bundle.bundle.members.find((member) => /\.numdlb$/i.test(member.path)) ?? bundle.bundle.members[0];
      if (first) { setActive({ role: "chara", index: first.index }); if (first.group === "model") setGroups((prev) => ({ ...prev, model: first.index })); }
    }).catch((reason: unknown) => { if (!cancelled) reportError(String(reason)); }).finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [applyBundle, packageDir, reportError, session?.workspaceRoot ?? ""]);

  const model = view?.bundle.members.find((member) => member.index === groups.model);
  const motion = view?.bundle.members.find((member) => member.index === groups.motion);
  const selected = active?.role === "chara" ? view?.bundle.members.find((member) => member.index === active.index) : null;
  const feature = selected ? view?.features.find((item) => item.index === selected.index) ?? null : null;
  const preview = useMemo(() => {
    if (!active) return { dir: null, member: null };
    const archive = active.role === "chara" ? chara : active.role === "effect" ? effect : sound;
    return { dir: active.role === "chara" ? packageDir : active.role === "effect" ? effectDir : soundDir,
      member: archive.view?.members.find((member) => member.index === active.index) ?? null };
  }, [active, chara, effect, sound, effectDir, soundDir, packageDir]);
  const resourceGroups = useMemo(() => new Map(view?.bundle.members.map((member) => [member.index, member.group]) ?? []), [view]);
  const resourceCounts = useMemo(() => {
    const counts = { all: 0, models: 0, param: 0, motion: 0, msc: 0, other: 0, textures: 0, icons: 0 };
    for (const member of view?.bundle.members ?? []) {
      const resource = classifyGvsResource(member, member.group); counts[resource]++;
      counts.all++;
    }
    return counts;
  }, [view]);
  const motionPaths = useMemo(() => (view?.bundle.members ?? []).filter((member) => classifyGvsResource(member, member.group) === "motion").map((member) => joinPath(packageDir, member.path)), [view, packageDir]);
  const reflectMotionPath = useCallback((path: string | null) => {
    const normalized = path?.replace(/\\/g, "/").toLowerCase();
    const member = viewRef.current?.bundle.members.find((item) => joinPath(packageDir, item.path).replace(/\\/g, "/").toLowerCase() === normalized);
    setGroups((previous) => ({ ...previous, motion: member?.index ?? null }));
    setActive((current) => {
      const selectedMotion = current?.role === "chara" && viewRef.current?.bundle.members.some((item) => item.index === current.index && /\.nuanmb$/i.test(item.path));
      return selectedMotion ? member ? { role: "chara", index: member.index } : null : current;
    });
    // Reflected per-model selection is not a new playback request.
  }, [packageDir]);
  async function select(role: SessionPick["role"], index: number): Promise<boolean> {
    if (busy || !(await beforeLeave())) return false;
    if (role !== "chara") { setActive({ role, index }); setTab("other"); return true; }
    const member = view?.bundle.members.find((item) => item.index === index);
    if (!member) return false;
    setActive({ role, index }); setSelectionRequestId((value) => value + 1);
    const resource = classifyGvsResource(member, member.group);
    // Like the unit model tree, one click on a member with a shared modal editor opens that editor.
    // Param tables already open their own typed modal.
    const opensModal = resource !== "param" && ssbhEditorKindForPath(member.path) !== null;
    if (resource === "models") { setGroups((prev) => ({ ...prev, model: index })); setTab("model"); setPropertiesTab("inspect"); }
    else if (resource === "param") { setParamRequest({ nonce: Date.now(), index }); setTab("model"); setPropertiesTab("inspect"); }
    else if (resource === "motion") {
      setGroups((prev) => ({ ...prev, motion: index })); setTab("motion"); setPropertiesTab("motion");
      setMotionRequestPath(joinPath(packageDir, member.path)); setMotionRequestId((value) => value + 1);
    } else { setTab(resource === "msc" ? "msc" : opensModal ? "model" : "other"); setPropertiesTab("inspect"); if (resource === "textures" || resource === "icons") setLeftTab(resource); }
    if (opensModal) await openEditorRef.current?.(joinPath(packageDir, member.path));
    return true;
  }
  async function switchLeftTab(next: "hierarchy" | "textures" | "icons") {
    if (next === leftTab || busy || !(await beforeLeave())) return;
    setLeftTab(next);
    if (selected && (next === "hierarchy" ? ["textures", "icons"].includes(classifyGvsResource(selected, selected.group)) : classifyGvsResource(selected, selected.group) !== next)) { setActive(null); setTab("model"); }
  }
  async function switchCategory(next: GvsHierarchyCategory) {
    if (next === category || busy || !(await beforeLeave())) return;
    setCategory(next);
    if (selected && next !== "all" && classifyGvsResource(selected, selected.group) !== next) { setActive(null); setTab("model"); }
  }
  async function reextract() {
    if (busy || !session || session.unitId === 0 || !(await beforeLeave())) return;
    if (!(await confirm(t("modelEditor.reextractConfirm"), { title: t("modelEditor.reextract"), kind: "warning" }))) return;
    const source = session?.chara.source?.trim();
    if (!source) { reportError(t("modelEditor.missingSource", { name: session?.chara.hashName ?? "" })); return; }
    setReextracting(true);
    try {
      await gvsApi.extract(source, session?.workspaceRoot ?? "", true);
      setActive(null); discardDrafts(); afterWrite();
    } catch (reason) { reportError(String(reason)); } finally { setReextracting(false); }
  }
  async function check() {
    if (!packageDir) return null;
    const report = await gvsApi.validateUnitModel(packageDir);
    if (report.format !== "gvs") throw new Error(t("modelEditor.wrongValidationType"));
    setValidation(report);
    return report;
  }
  async function validate() {
    if (busy || dirty || !packageDir) return;
    setPackBusy(true); setError(null);
    try { await check(); } catch (reason) { reportError(String(reason)); } finally { setPackBusy(false); }
  }
  async function repack() {
    if (busy || dirty || !session) return;
    setPackBusy(true); setError(null);
    try {
      const report = await check();
      if (!report?.valid) throw new Error(t("modelEditor.validationFailed"));
      const protectedPackages = [...session.effect.packages, ...session.sound.packages];
      const root = ((await readSetting("gvs.modRoot")) || modRoot).trim();
      let output = "";
      let explicit = false;
      if (root) {
        const targets = await gvsApi.unitModelRepackTargets(packageDir, root);
        if (!targets.modPath) throw new Error(t("modelEditor.modTargetMissing"));
        output = targets.modPath;
      } else {
        const picked = await pickPath({ key: "gvs.modelEditor.repackBin", kind: "save", title: t("modelEditor.repack"),
          defaultFileName: `${session.chara.hashName.replace(/\.bin$/i, "")}.bin`, filters: [{ name: "GVS archive", extensions: ["bin"] }] });
        if (!picked) return;
        if (!/\.bin$/i.test(picked)) throw new Error("GVS output must be a .bin archive");
        output = picked;
        explicit = true;
      }
      const replacing = await exists(output).catch(() => false);
      const accepted = await confirmRepack(tc, t("modelEditor.repack"), {
        pack: session.chara.hashName,
        changes: repackChangeLine(tc, replacing, t("modelEditor.repackCounts", report.counts)),
        output,
      });
      if (!accepted) return;
      const packed = explicit
        ? await gvsApi.repackUnitModel(packageDir, "", session.sourceRoot, output, protectedPackages)
        : await gvsApi.repackUnitModel(packageDir, root, session.sourceRoot, undefined, protectedPackages);
      setLastOutput(packed.outputPath); setNotice(`${packed.outputPath} \u00b7 SHA-256 ${packed.outputSha256}`); await refreshStatus();
    } catch (reason) { reportError(String(reason)); } finally { setPackBusy(false); }
  }
  async function exportModels(config: DaeExportConfig) {
    setExportOpen(false); setPackBusy(true); setError(null);
    try {
      const objects = viewportHandle.current?.getExportObjectsByInstanceId();
      const targets = buildUnitModelExportDialogState(p.previewInstances.filter((instance) => !exportInstanceIds || exportInstanceIds.includes(instance.id)))?.targets ?? [];
      if (!objects || targets.length === 0) throw new Error("No loaded model geometry to export");
      const textureState = { usedNames: new Set<string>(), sourceToRelative: new Map<string, string>() };
      for (const target of targets) {
        const object = objects.get(target.nodeId)?.object;
        if (!object) throw new Error(`No loaded geometry for ${target.name}`);
        const exported = object.clone(true);
        exported.scale.multiplyScalar(config.scaleFactor);
        const output = joinPath(config.outputDirectory, `${target.name}.fbx`);
        if (config.exportTextures && !target.rootPath) throw new Error(`No model folder for ${target.name}; textures cannot be collected`);
        const sourceTextures = config.exportTextures && target.rootPath
          ? await collectGvsFbxTextureSources(packageDir, target.rootPath, inventory ?? await gvsApi.unitModelInventory(packageDir))
          : [];
        await writeObjectAsFBX(exported, output, { outputDir: config.outputDirectory, upAxis: config.upAxis, exportTextures: config.exportTextures, modelType: "gvs", textureState,
          sourceTextures, textureExporter: (source, destination, format) => gvsApi.textureExport(source, destination, format) });
      }
      setNotice(`${targets.length} FBX`);
    } catch (reason) { reportError(String(reason)); } finally { setPackBusy(false); }
  }
  const openGuarded = async (action?: () => Promise<boolean>) => {
    if (busy) return;
    // Keep drafts until a new package actually commits; cancelling its file dialog is reversible.
    if (dirtyRef.current && !(await confirm(t("modelEditor.unsavedDescription"), { title: t("modelEditor.unsavedTitle"), kind: "warning" }))) return;
    if (await action?.()) discardDrafts();
  };
  const openMember = (path: string) => {
    const normalized = path.replace(/\\/g, "/").toLowerCase();
    const exact = view?.bundle.members.find((member) => member.path.replace(/\\/g, "/").toLowerCase() === normalized);
    const matches = exact ? [exact] : view?.bundle.members.filter((member) => member.path.split(/[\\/]/).pop()?.toLowerCase() === normalized) ?? [];
    if (matches.length === 1) void select("chara", matches[0].index).then((allowed) => {
      if (allowed && !/\.nutexb$/i.test(path)) setLeftTab("hierarchy");
    }).catch((reason: unknown) => reportError(String(reason)));
    else reportError(`Cannot resolve GVS member: ${path}`);
  };
  const exportModel = (path: string) => {
    const absolute = joinPath(packageDir, path).replace(/\\/g, "/").toLowerCase();
    const instance = p.previewInstances.find((item) => item.modlPath.replace(/\\/g, "/").toLowerCase() === absolute);
    if (!instance) { reportError(`Model geometry is not loaded: ${path}`); return; }
    setExportInstanceIds([instance.id]); setExportOpen(true);
  };
  const detail = <div className="space-y-2 text-[11px]">
    <p data-testid="gvs-workspace" className="break-all font-mono text-[10px]">{packageDir || t("modelEditor.openFolderPrompt", { defaultValue: "Open a GVS model folder or extract a .bin archive." })}</p>
    {session ? <>
      <p>GVS &middot; {session.chara.hashName}</p>
      <Button size="sm" variant="outline" disabled={busy} onClick={() => void beforeLeave().then((allowed) => { if (allowed) onClose(); })}>{t("modelEditor.closeModel", { defaultValue: "Close model" })}</Button>
      {session.unitId !== 0 ? <Button size="sm" variant="outline" data-testid="gvs-reextract" disabled={busy || !session.chara.source} onClick={() => void reextract()}>{t("modelEditor.reextract")}</Button> : null}
      {status?.error ? <p role="alert">{status.error}</p> : null}
    </> : null}
    {view ? <p data-testid="gvs-archive-contents">{t("modelEditor.archiveContents", {
      files: view.bundle.members.length, models: view.bundle.counts.model, params: view.bundle.counts.param, motions: view.bundle.counts.motion,
      msc: view.features.filter((item) => item.role === "msc").length,
      other: view.bundle.counts.other - view.features.filter((item) => item.role === "msc").length,
    })}</p> : null}
  </div>;
  const validationDetails = <div className="space-y-2 text-xs">
    <Button size="sm" variant="outline" data-testid="gvs-verify" disabled={busy || dirty || !packageDir} onClick={() => void validate()}>{t("modelEditor.verify")}</Button>
    {validation ? <GvsValidationReport report={validation} /> : null}
    {notice ? <p data-testid="gvs-pack-notice" className="break-all">{notice}</p> : null}
    {lastOutput ? <Button size="sm" variant="outline" onClick={() => void revealItemInDir(lastOutput)}>{t("modelEditor.revealOutput", { defaultValue: "Show output" })}</Button> : null}
  </div>;
  const sourceTree = <div className="flex h-full min-h-0 flex-col">
    <div className="shrink-0 border-b px-2 py-2"><select className="h-8 w-full rounded-md border border-input bg-background px-2 text-xs focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring" aria-label={t("modelEditor.resources.category")} disabled={busy} value={category} onChange={(event) => void switchCategory(event.target.value as GvsHierarchyCategory)}>
      {GVS_HIERARCHY_CATEGORIES.map((value) => <option key={value} value={value}>{t(`modelEditor.resources.${value}`)} ({resourceCounts[value]})</option>)}
    </select></div>
    <div className="min-h-0 flex-1 overflow-auto p-2 text-xs"><GvsSessionTree mutationApi={treeMutations} charaDir={packageDir} chara={chara} effect={effect} sound={sound}
      resourceCategory={category} resourceGroups={resourceGroups}
      selectedChara={active?.role === "chara" ? active.index : null} selectedEffect={active?.role === "effect" ? active.index : null} selectedSound={active?.role === "sound" ? active.index : null}
      onSelectChara={(index) => select("chara", index)} onSelectEffect={(index) => { void select("effect", index); }} onSelectSound={(index) => { void select("sound", index); }}
      hideReferenceRoots={!effectDir && !soundDir} disabled={busy} beforeMutate={beforeLeave} onBusyChange={setTreeBusy} onMutated={afterWrite} onError={reportError} /></div>
  </div>;
  const hierarchy = <div className="flex h-full min-h-0 flex-col border-r">
    <Tabs value={leftTab} onValueChange={(value) => void switchLeftTab(value as typeof leftTab)} className="flex min-h-0 flex-1 flex-col">
      <TabsList className={UNIT_MODEL_HIERARCHY_TABS_LIST} aria-label={t("modelEditor.resources.navigation")}>
        {(["hierarchy", "textures", "icons"] as const).map((value) => {
          const Icon = value === "hierarchy" ? FolderTree : value === "textures" ? Image : ScanLine;
          return <TabsTrigger key={value} value={value} disabled={busy} className={UNIT_MODEL_HIERARCHY_TAB_TRIGGER}><Icon aria-hidden="true" className="mr-1 size-3 shrink-0" /><span className="truncate">{t(`modelEditor.resources.${value}`)}</span><span className={UNIT_MODEL_HIERARCHY_TAB_BADGE}>{resourceCounts[value === "hierarchy" ? "all" : value]}</span></TabsTrigger>;
        })}
      </TabsList>
      {session ? <GvsModdingPanels key={`${packageDir}:${moddingDraftEpoch}`} packageDir={packageDir} inventory={inventory} tab={leftTab} tree={sourceTree}
        selectedPath={selected?.path} activeModelPath={p.bundle?.modlPath} disabled={busy} beforeMutate={beforeModdingMutate}
        onBusyChange={setModdingBusy} onDirtyChange={setModdingDirty} onMutated={afterWrite} onInventory={setInventory}
        onOpenMember={openMember} onExportModel={exportModel} onViewportSuspendChange={onViewportSuspendChange} />
        : <p className="p-3 text-xs text-muted-foreground">{t("modelEditor.openFolderPrompt", { defaultValue: "Open a GVS model folder or extract a .bin archive." })}</p>}
    </Tabs>
  </div>;
  const extra = <>
    {error ? <div role="alert" className="m-2 break-all text-xs text-destructive">{error}<button type="button" onClick={() => setError(null)} aria-label={t("modelEditor.dismissError")}><X aria-hidden="true" className="size-3.5" /></button></div> : null}
    {session && tab !== "model" ? <div className="min-h-64 p-2"><GvsSessionEditors key={`${packageDir}:${draftEpoch}`} session={session} packageDir={packageDir} tab={tab}
      paramIndex={groups.param} motionIndex={groups.motion} motionRelative={motion?.path ?? null} feature={feature} revision={revision} modRoot="" onRepack={repack}
      isActive={isActive} onError={reportError} onWrote={afterWrite} onDirtyChange={setEditorDirty} onBusyChange={setEditorBusy} /></div> : null}
    {preview.member && (tab === "other" || preview.member.kind === "nutexb") && !(active?.role === "chara" && preview.member.kind === "nutexb") ? <GvsSessionPreview dir={preview.dir} member={preview.member}
      readOnly={active?.role !== "chara"} onWrote={afterWrite} revision={revision} disabled={busy} onBusyChange={setTransferBusy} /> : null}
  </>;
  const toolbar = <UnitModelToolbar type="gvs" folderName={packageDir.split(/[\\/]/).pop() ?? ""}
    statusLabel={loading ? "Checking..." : !packageDir ? "No folder" : validation?.valid ? "Ready to repack" : "Pending validation"}
    hasErrors={Boolean(error || validation?.errors.length)} validationValid={Boolean(validation?.valid && !dirty)} isValidating={packBusy}
    busy={busy ? "validate" : null} canUseLoadedRoot={false} canOperateOnRoot={Boolean(packageDir && !dirty)} canExportModels={Boolean(p.bundle)}
    onOpenFolder={() => void openGuarded(onOpenFolder)} onExtractFhm2d={() => void openGuarded(onExtract)} onUseLoadedRoot={() => undefined}
    onValidate={() => void validate()} onRepack={() => void repack()} onCopyReviewPayload={() => void writeText(JSON.stringify({ type: "gvs", package: packageDir, validation }, null, 2))}
    onExportModels={() => { setExportInstanceIds(null); setExportOpen(true); }} showGrid={p.showGrid} showAxes={p.showAxesGizmo} wireframe={p.wireframe} showStats={p.showStats}
    onToggleGrid={() => p.setShowGrid(!p.showGrid)} onToggleAxes={() => p.setShowAxesGizmo(!p.showAxesGizmo)} onToggleWireframe={() => p.setWireframe(!p.wireframe)}
    onToggleStats={() => p.setShowStats(!p.showStats)} onResetCamera={p.requestCameraFit} />;
  return <section data-testid="gvs-session" data-mode="gvs" data-type="gvs" className="h-full min-h-0" aria-label={t("modelEditor.session")}>
    <UnitModelEditorShell type="gvs" toolbar={toolbar} hierarchy={hierarchy} viewport={<SsbhModelPreviewViewport ref={viewportHandle} />}
      properties={<GvsModelEditorProperties key={`${packageDir}:${draftEpoch}`} session={session} modelPath={model ? joinPath(packageDir, model.path) : null} onRegisterOpenEditor={registerOpenEditor}
        selectedPath={selected ? joinPath(packageDir, selected.path) : null} motionPath={motionRequestPath}
        selectionRequestId={selectionRequestId} motionRequestId={motionRequestId} workspacePath={packageDir || null} motionPaths={motionPaths} onMotionPathChange={reflectMotionPath}
        revision={revision} onWrote={afterWrite} onDirtyChange={setPreviewDirty} onBusyChange={setPreviewBusy} beforeTabChange={async () => !busy && await beforeLeave()} propertiesTab={propertiesTab} onPropertiesTabChange={setPropertiesTab} details={detail} validation={validationDetails} extraInspect={extra} />} />
    <DaeExportDialog open={exportOpen} targets={buildUnitModelExportDialogState(p.previewInstances.filter((instance) => !exportInstanceIds || exportInstanceIds.includes(instance.id)))?.targets ?? []}
      onExport={(config) => void exportModels(config)} onCancel={() => setExportOpen(false)} availableFormats={["fbx"]} defaultFormats={["fbx"]}
      outputDialogPathKey="gvs.modelEditor.exportFbx" />
    {packageDir ? <GvsParamModals packageDir={packageDir} request={paramRequest} onDirtyChange={setParamDirty} onWrote={afterWrite} onError={reportError} /> : null}
  </section>;
}
