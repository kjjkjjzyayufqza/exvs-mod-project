import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Box, Boxes, Download, FolderOpen, Images, PanelsTopLeft } from "lucide-react";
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

type Props = ModelSource & {
  root: string | null; link?: UnitLink; foreground: boolean; common: boolean; busy: boolean; editing: boolean;
  load: (root: string) => Promise<void>; pickFolder: () => void; onWorkspace: () => void;
};
export function useModelStudio({ structureJson, structurePath, structureModelNames, root, foreground, link, common, busy, editing, load, pickFolder, onWorkspace }: Props) {
  const p = useSsbhModelPreview();
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [browse, setBrowse] = useState(true);
  const [dialog, setDialog] = useState<"3d" | "2d">();
  const active = browse && !common;
  const materials = useWorkbenchMaterials(active ? p.drawMaterialBindingsByDrawKey : undefined);
  const listener = useRef<FrameTick | null>(null);
  const onFrameTick = useCallback<FrameTick>((clip, frame) => listener.current?.(clip, frame), []);
  const blocked = busy || p.loading || editing;
  const libraryState = useUnitLibrary(foreground, root, link, load, blocked);
  const { loaded, loading } = libraryState;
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
  useEffect(() => { if (link) setBrowse(true); }, [link]);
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
  return {
    active, hidden, attachments, loading, materials, onFrameTick,
    header: <div className="flex min-w-0 shrink-0 items-center gap-2 overflow-x-auto border-b bg-card px-3 py-2">
      <div className="flex shrink-0 rounded-md bg-muted p-1">
        {([true, false] as const).map(mode => <button key={String(mode)} aria-pressed={active === mode}
          disabled={mode && common || loading} onClick={() => setBrowse(mode)}
          className="inline-flex h-7 items-center gap-1.5 rounded px-3 text-xs font-medium text-muted-foreground hover:text-foreground aria-pressed:bg-background aria-pressed:text-sky-600 aria-pressed:shadow-sm dark:aria-pressed:text-sky-300">
          {mode ? <Boxes className="size-4" /> : <PanelsTopLeft className="size-4" />}{t(mode ? "browse" : "edit")}
        </button>)}
      </div>
      <div className="min-w-0 flex-1 truncate px-2 text-sm font-medium" title={root ?? ""}>
        {loaded ? <>{loaded.unit.name} <span className="ml-1 font-mono text-xs text-muted-foreground">{loaded.unit.id}</span></> :
          root?.split(/[\\/]/).at(-1) || t("title")}
      </div>
      {active && <Button variant="outline" size="sm" disabled={loading || blocked} onClick={pickFolder}><FolderOpen />{t("open")}</Button>}
      {!common && <>
        <Button size="sm" variant="outline" disabled={!canExport} onClick={() => setDialog("2d")}><Images />{t("images")}</Button>
        <Button size="sm" className={accent} disabled={!canExport || scanning} onClick={() => setDialog("3d")}><Download />{t("export")}</Button>
      </>}
    </div>,
    library: <UnitLibraryPanel state={libraryState} blocked={blocked} onWorkspace={onWorkspace} />,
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
    motions: <MotionBrowser key={form?.id} parts={parts} active={chosen ?? body} groups={groups} hidden={hidden}
      onSelect={selectPart} toggle={toggle} panel={form && <LinkPanel form={form} preview={linked} />} />,
    dialog: dialog && root && <ExportDialog root={root} imagesOnly={dialog === "2d"} state={libraryState}
      parts={parts} groups={groups} close={() => setDialog(undefined)} />,
  };
}
