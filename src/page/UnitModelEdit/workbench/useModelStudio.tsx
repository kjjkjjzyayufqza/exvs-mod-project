import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Box, Boxes, Download, FolderOpen, Images, PanelsTopLeft, X } from "lucide-react";
import { TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Button } from "@/components/ui/button";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { Part } from "./parts";
import { useRecognition, type ModelSource } from "./useRecognition";
import { useLinkedPreview } from "./useLinkedPreview";
import { LinkPanel } from "./LinkPanel";
import { useUnitLibrary, type UnitLink } from "./useUnitLibrary";
import { UnitLibraryPanel, accent, control } from "./UnitLibraryPanel";
import { MotionBrowser, Transport, type FrameTick } from "./MotionBrowser";
import { ExportDialog } from "./ExportDialog";
import { useWorkbenchMaterials } from "./useWorkbenchMaterials";

import { useImageBrowser } from "./ImageBrowser";
import { useExportSelection } from "./selection";
import { useStudioPaths } from "./StudioPaths";
import type { Unit } from "./library";

const tabs = [["browse", Boxes], ["images", Images], ["edit", PanelsTopLeft]] as const;
type Mode = typeof tabs[number][0];
type Props = ModelSource & {
  root: string | null; link?: UnitLink; foreground: boolean; common: boolean; busy: boolean; editing: boolean;
  load: (root: string) => Promise<void>; pickFolder: () => void; onWorkspace: () => void;
};
export function useModelStudio({ structureJson, structurePath, structureModelNames, root, foreground, link, common, busy, editing, load, pickFolder, onWorkspace }: Props) {
  const p = useSsbhModelPreview();
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [tab, setTab] = useState<Mode>("browse");
  const [dialog, setDialog] = useState<"all" | "selected" | "images">();
  const mode = common ? "edit" : tab;
  const imageMode = mode === "images";
  const active = mode !== "edit";
  const materials = useWorkbenchMaterials(active ? p.drawMaterialBindingsByDrawKey : undefined);
  const listener = useRef<FrameTick | null>(null);
  const onFrameTick = useCallback<FrameTick>((clip, frame) => listener.current?.(clip, frame), []);
  const blocked = busy || p.loading || editing;
  const libraryState = useUnitLibrary(foreground, root, link, load, blocked);
  const { loaded, loading, library } = libraryState;
  const paths = useStudioPaths(blocked || loading);
  const selection = useExportSelection(JSON.stringify([library?.workspaceRoot, root, loaded?.unit.id]));
  const [imageUnitId, setImageUnitId] = useState<number>();
  const selectImageUnit = useCallback((unit: Unit) => setImageUnitId(unit.id), []);
  const imageUnit = (imageMode && library?.units.find(u => u.id === imageUnitId)) || loaded?.unit;
  const imageRoot = imageUnit?.id === loaded?.unit.id ? root : null;
  const pictures = useImageBrowser(imageMode, imageRoot, library, imageUnit);
  const switchTab = (next: string) => {
    if (next !== "browse" && next !== "edit" && next !== "images") return;
    if (next === "images") setImageUnitId(loaded?.unit.id);
    if (imageMode && next === "browse" && imageUnit && imageUnit.id !== loaded?.unit.id) {
      void libraryState.select(imageUnit);
    }
    setTab(next);
  };
  const displayedUnit = imageMode ? imageUnit : loaded?.unit;
  const source = useMemo(() => ({ structureJson, structurePath, structureModelNames }),
    [structureJson, structurePath, structureModelNames]);
  const { parts, forms, groups, scanning } = useRecognition(p.previewInstances, source, loaded?.unit.id, loaded?.clips);
  const [selected, setSelected] = useState("");
  const form = forms.find(f => f.id === selected) ?? forms[0];
  const body = form?.body;
  const chosen = parts.find(part => part.id === p.activePreviewInstanceId);
  const state = active && body ? p.motionStatesByInstanceId.get(body.id) : undefined;
  const linked = useLinkedPreview(form, parts, groups, state, p.modelAttachments, p.activePreviewInstanceId);
  const { hidden, attachments, update } = linked;
  useEffect(() => { if (link) setTab("browse"); }, [link]);
  useEffect(() => { setSelected(""); }, [root]);
  const currentBody = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (!active || !body || p.loading) { currentBody.current = undefined; return; }
    if (currentBody.current === body.id && chosen) return;
    currentBody.current = body.id;
    if (chosen?.id !== body.id) p.setActivePreviewInstanceId(body.id);
  }, [active, body, chosen, p.loading, p.setActivePreviewInstanceId]);
  const selectPart = (part: Part, id?: string) => {
    if (chosen && chosen.id !== part.id) p.clearMotion();
    if (part.body) {
      const target = id ?? (part === body ? form?.id : forms.find(f => f.body === part)?.id);
      if (target) setSelected(target);
      currentBody.current = part.id;
    }
    if (hidden.has(part.id) && (!part.body || body === part)) update(part.id, { visible: true });
    if (chosen?.id !== part.id) p.setActivePreviewInstanceId(part.id);
  };
  const toggle = (id: string) => {
    const part = parts.find(p => p.id === id);
    if (part?.body && part !== body) selectPart(part);
    else update(id, { visible: hidden.has(id) });
  };
  const canExport = Boolean(root && parts.length && !loading && !blocked && !p.loadError && !common);
  const count = imageMode ? pictures.selected.length : selection.keys.size;
  return {
    active, hidden, attachments, loading, materials, onFrameTick, mode, switchTab, imageMode, pictures,
    header: <>
      <div className="flex min-w-0 shrink-0 items-center gap-2 overflow-x-auto border-b bg-card px-3 py-2">
        <TabsList aria-label={t("title")} className="shrink-0">
          {tabs.map(([key, Icon]) => <TabsTrigger key={key} value={key}
            disabled={(key !== "edit" && common) || loading}
            className="h-7 gap-1.5 rounded px-3 text-xs data-[state=active]:text-sky-600 dark:data-[state=active]:text-sky-300">
            <Icon className="size-4" />{t(key)}
          </TabsTrigger>)}
        </TabsList>
        <div className="min-w-0 flex-1 truncate px-2 text-sm font-medium" title={displayedUnit?.name ?? root ?? ""}>
          {displayedUnit ? <>{displayedUnit.name} <span className="ml-1 font-mono text-xs text-muted-foreground">{displayedUnit.id}</span></> :
            root?.split(/[\\/]/).at(-1) || t("title")}
        </div>
        {paths.button}
        {mode === "browse" && <Button variant="outline" size="sm" disabled={loading || blocked} onClick={pickFolder}>
          <FolderOpen />{t("open")}</Button>}
        {active && <div className="flex shrink-0 items-center gap-1">
          {!imageMode && count > 0 && <Button variant="ghost" size="icon" className="size-7"
            aria-label={t("clearSelection")} title={t("clearSelection")} onClick={selection.clear}><X /></Button>}
          <Button size="sm" variant={imageMode || count ? "default" : "outline"} className={imageMode || count ? accent : ""}
            disabled={!count || loading || (!imageMode && (!canExport || scanning))}
            onClick={() => setDialog(imageMode ? "images" : "selected")}>
            <Download />{t("exportSelected")} · {count}
          </Button>
        </div>}
        {!common && !imageMode && <Button size="sm" variant={mode === "browse" && count ? "outline" : "default"}
          className={mode === "browse" && count ? "" : accent} disabled={!canExport || scanning} onClick={() => setDialog("all")}>
          <Download />{t("export")}</Button>}
      </div>
      {active && paths.guide}
    </>,
    library: <UnitLibraryPanel state={libraryState} blocked={blocked} onWorkspace={onWorkspace}
      images={imageMode ? { unit: imageUnit, select: selectImageUnit } : undefined} />,
    banner: active && <div className="flex shrink-0 items-center gap-3 border-b bg-muted/20 px-3 py-2 text-xs">
      <Box className="size-4 shrink-0 text-sky-500" />
      {form && <select aria-label={t("form")} className={control} value={form.id} onChange={e => {
        const next = forms.find(f => f.id === e.target.value);
        if (next) selectPart(next.body, next.id);
      }}>{forms.map(f => <option key={f.id} value={f.id}>{t("form")} · {f.name}</option>)}</select>}
      <span className="truncate text-muted-foreground">{parts.length ? t("stats", { parts: parts.length, motions: loaded?.clips.length ?? 0 }) : t("pick")}</span>
      {scanning ? <span role="status">{t("scanning")}</span> :
        linked.failures.length ? <span role="alert" className="text-amber-500">{t("linkFailed")}</span> :
        linked.pending ? <span role="status">{t("loading")}</span> :
        attachments.some(a => a.companion) && <span className="truncate text-sky-500">
          {t("response")} · {linked.rows.filter(r => r.active && r.companion).map(r => r.part.name).join(" / ")}
        </span>}
      <button className="ml-auto shrink-0 text-sky-600 dark:text-sky-300" onClick={() => void p.pickMotionNuanmbFile()}
        disabled={!chosen || p.loading}>{t("openClip")}</button>
    </div>,
    transport: active && <Transport listener={listener} />,
    motions: <MotionBrowser selection={selection} key={form?.id} parts={parts} active={chosen ?? body} groups={groups} hidden={hidden}
      onSelect={selectPart} toggle={toggle} panel={form && <LinkPanel form={form} preview={linked} />} />,
    dialog: <>
      {paths.dialog}
      {dialog && <ExportDialog root={(dialog === "images" ? imageRoot ?? library?.workspaceRoot : root) ?? ""}
        assemblySource={form && dialog !== "images" ? { form, choices: linked.choices, manual: p.modelAttachments } : undefined}
        defaultFolder={paths.output} state={libraryState} selection={dialog === "selected" ? selection.keys : undefined}
        imageExport={dialog === "images" ? { unit: imageUnit, images: pictures.selected } : undefined}
        parts={parts} groups={groups} close={() => setDialog(undefined)} />}
    </>,
  };
}
