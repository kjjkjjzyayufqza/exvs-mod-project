import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Box, Boxes, Download, FolderOpen, Images, PanelsTopLeft } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { describeParts, groupClips, suggestMounts, type Part } from "./parts";
import { useUnitLibrary, type UnitLink } from "./useUnitLibrary";
import { UnitLibraryPanel, accent, control } from "./UnitLibraryPanel";
import { MotionBrowser, Transport, type FrameTick } from "./MotionBrowser";
import { ExportDialog } from "./ExportDialog";
import { useWorkbenchMaterials } from "./useWorkbenchMaterials";

type Props = {
  root: string | null; link?: UnitLink; foreground: boolean; common: boolean; busy: boolean; editing: boolean;
  load: (root: string) => Promise<void>; pickFolder: () => void; onWorkspace: () => void;
};
export function useModelStudio({ root, foreground, link, common, busy, editing, load, pickFolder, onWorkspace }: Props) {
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
  const parts = useMemo(() => describeParts(p.previewInstances), [p.previewInstances]);
  const bodies = useMemo(() => parts.filter(part => part.body), [parts]);
  const [form, setForm] = useState("");
  const body = bodies.find(part => part.id === form) ?? bodies[0];
  const chosen = parts.find(part => part.id === p.activePreviewInstanceId);
  const mounts = useMemo(() => body ? suggestMounts(body, parts) : [], [body, parts]);
  const [shown, setShown] = useState<Set<string>>(new Set());
  const hidden = useMemo(() => new Set(parts.filter(part => !shown.has(part.id)).map(p => p.id)), [shown, parts]);
  const groups = useMemo(() => groupClips(parts, loaded?.clips ?? [], body?.id), [parts, loaded?.clips, body?.id]);
  useEffect(() => { if (link) setBrowse(true); }, [link]);
  useEffect(() => {
    setForm("");
    setShown(new Set(bodies.slice(0, 1).map(part => part.id)));
  }, [bodies]);
  useEffect(() => {
    if (active && body && !p.loading && !chosen) p.setActivePreviewInstanceId(body.id);
  }, [active, body, chosen, p.loading, p.setActivePreviewInstanceId]);
  const selectPart = (part: Part) => {
    if (part.body) setForm(part.id);
    setShown(prev => {
      const next = new Set(prev);
      if (part.body) for (const other of bodies) next.delete(other.id);
      next.add(part.id);
      return next;
    });
    p.setActivePreviewInstanceId(part.id);
  };
  const attach = () => {
    const available = mounts.filter(m => !p.modelAttachments.some(existing =>
      existing.childInstanceId === m.childInstanceId ||
      (existing.parentInstanceId === m.parentInstanceId && existing.parentBoneName === m.parentBoneName)));
    const unique = available.filter(m => available.filter(other => other.parentBoneName === m.parentBoneName).length === 1);
    p.setModelAttachments([...p.modelAttachments, ...unique]);
    setShown(prev => new Set([...prev, ...p.modelAttachments.filter(a => a.parentInstanceId === body?.id).map(a => a.childInstanceId),
      ...unique.map(a => a.childInstanceId)]));
    p.requestCameraFit();
  };
  const canExport = Boolean(root && parts.length && !loading && !blocked && !p.loadError && !common);
  return {
    active, hidden, loading, materials, onFrameTick,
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
        <Button size="sm" className={accent} disabled={!canExport} onClick={() => setDialog("3d")}><Download />{t("export")}</Button>
      </>}
    </div>,
    library: <UnitLibraryPanel state={libraryState} blocked={blocked} onWorkspace={onWorkspace} />,
    banner: active && <div className="flex shrink-0 items-center gap-3 border-b bg-muted/20 px-3 py-2 text-xs">
      <Box className="size-4 shrink-0 text-sky-500" />
      {body && <select aria-label={t("form")} className={control} value={body.id} onChange={e => {
        const part = bodies.find(part => part.id === e.target.value);
        if (part) selectPart(part);
      }}>{bodies.map(part => <option key={part.id} value={part.id}>{t("form")} · {part.name}</option>)}</select>}
      <span className="truncate text-muted-foreground">{parts.length ? t("stats", { parts: parts.length, motions: loaded?.clips.length ?? 0 }) : t("pick")}</span>
      <button className="ml-auto shrink-0 text-sky-600 dark:text-sky-300" onClick={() => void p.pickMotionNuanmbFile()}
        disabled={!chosen || p.loading}>{t("openClip")}</button>
    </div>,
    transport: active && <Transport listener={listener} />,
    motions: <MotionBrowser parts={parts} active={chosen ?? body} groups={groups} hidden={hidden} onSelect={selectPart}
      toggle={id => setShown(prev => { const next = new Set(prev); if (!next.delete(id)) next.add(id); return next; })}
      mounts={mounts.length} attach={attach} />,
    dialog: dialog && root && <ExportDialog root={root} imagesOnly={dialog === "2d"} state={libraryState}
      parts={parts} groups={groups} close={() => setDialog(undefined)} />,
  };
}
