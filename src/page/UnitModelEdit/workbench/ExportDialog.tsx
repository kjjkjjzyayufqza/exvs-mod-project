import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { Download, FolderOpen, Square } from "lucide-react";
import { BlenderExecutablePathField } from "@/components/ssbh-model-preview/components/BlenderExecutablePathField";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { planTasks, runExport, sceneUnits, validName, type Plan, type Preset } from "./exporter";
import { listImages, previewImage, type ImageItem } from "./images";
import type { LibraryState } from "./useUnitLibrary";
import type { Part } from "./parts";
import type { Motion } from "./library";
import { accent, control } from "./UnitLibraryPanel";

function ImagePicker({ root, state, selection, update }: {
  root: string; state: LibraryState; selection: ImageItem[]; update: (items: ImageItem[]) => void;
}) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [images, setImages] = useState<ImageItem[]>();
  const [warnings, setWarnings] = useState<string[]>([]);
  const [item, setItem] = useState<ImageItem>();
  const [url, setUrl] = useState("");
  useEffect(() => {
    let live = true;
    void listImages(root, state.library, state.loaded?.unit).then(result => {
      if (live) { setImages(result.images); setWarnings(result.warnings); setItem(result.images[0]); }
    }).catch(error => { if (live) { setImages([]); setWarnings([String(error)]); } });
    return () => { live = false; };
  }, [root, state.library, state.loaded?.unit]);
  useEffect(() => {
    let live = true, preview = "";
    setUrl("");
    if (item) void previewImage(item).then(value => {
      if (!live) return URL.revokeObjectURL(value);
      preview = value;
      setUrl(value);
    }).catch(error => { if (live) setWarnings(prev => [...prev, String(error)]); });
    return () => { live = false; if (preview) URL.revokeObjectURL(preview); };
  }, [item]);
  return <div className="space-y-2">
    {!images ? <span role="status">{t("loading")}</span> : !images.length ? <span>{t("empty")}</span> :
      <div className="grid grid-cols-2 gap-2">
        <div className="max-h-56 overflow-y-auto">
          <label className="flex gap-2 p-2"><input type="checkbox" checked={selection.length === images.length}
            onChange={e => update(e.target.checked ? images : [])} />{t("selectAll")} · {images.length}</label>
          {images.map(image => <div key={image.name} className={cn("flex gap-2 rounded p-2", item === image && "bg-sky-500/10")}>
            <input type="checkbox" aria-label={image.name} checked={selection.some(i => i.name === image.name)}
              onChange={e => update(e.target.checked ? [...selection, image] : selection.filter(i => i.name !== image.name))} />
            <button className="truncate" title={image.name} onClick={() => setItem(image)}>{t(image.category)} · {image.fields.join(", ")}</button>
          </div>)}
        </div>
        <div className="grid h-56 place-items-center rounded-md bg-muted/60">
          {url && <img alt={item?.name} className="max-h-52 max-w-full object-contain" src={url} />}
        </div>
      </div>}
    {!!warnings.length && <div className="max-h-14 overflow-auto break-all text-amber-500">{warnings.join(" · ")}</div>}
  </div>;
}

type Props = {
  root: string; state: LibraryState; parts: Part[]; groups: Map<string, Motion[]>;
  imagesOnly: boolean; close: () => void;
};
export function ExportDialog({ root, state, parts, groups, imagesOnly, close }: Props) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const p = useSsbhModelPreview();
  const unit = state.loaded?.unit;
  const [name, setName] = useState((unit ? "U" + unit.id : "Model") + (imagesOnly ? "_2D" : ""));
  const [folder, setFolder] = useState("");
  const [preset, setPreset] = useState<Preset>("ue");
  const [cm, setCm] = useState(10);
  const [images, setImages] = useState<ImageItem[]>([]);
  const [scope, setScope] = useState<Plan["scope"]>("none");
  const [textures, setTextures] = useState<Plan["textures"]>(imagesOnly ? "off" : "png");
  const [models, setModels] = useState(!imagesOnly);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState({ done: 0, total: 0, file: "" });
  const [result, setResult] = useState<Awaited<ReturnType<typeof runExport>>>();
  const [error, setError] = useState("");
  const controller = useRef<AbortController | null>(null);
  const selected = p.motionSelectedNuanmbPath;
  const currentGroups = useMemo(() => {
    if (scope !== "current") return groups;
    const current = state.loaded?.clips.find(c => c.path === selected);
    return new Map(current && p.activePreviewInstanceId ? [[p.activePreviewInstanceId, [current]]] : []);
  }, [scope, groups, selected, p.activePreviewInstanceId, state.loaded]);
  const plan: Plan = { name, preset, cm, unit, parts, groups: currentGroups, models, scope, textures, images,
    current: selected, profiles: p.materialProfileIdByInstanceId, structure: state.loaded?.structure };
  const tasks = planTasks(plan);
  const count = tasks.filter(task => task.clip).length;
  const validCm = Number.isFinite(cm) && cm >= 0.0001 && cm <= 100000;
  const canExport = validName(name) && folder && validCm && (tasks.length || textures !== "off") && (scope === "none" || count);
  async function choose() {
    const path = await open({ directory: true, multiple: false });
    if (path) { setFolder(path); setError(""); }
  }
  async function start() {
    if (controller.current || !canExport) return;
    const job = new AbortController();
    controller.current = job;
    setRunning(true); setError(""); setResult(undefined);
    try {
      setResult(await runExport(folder, plan, job.signal, (done, total, file) => setProgress({ done, total, file })));
    } catch (e) {
      const key = e instanceof Error ? e.message : String(e);
      setError(t(key, { defaultValue: key }));
    } finally { setRunning(false); controller.current = null; }
  }
  return <Dialog open onOpenChange={value => { if (!value && !running) close(); }}>
    <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-[620px]">
      <DialogHeader>
        <DialogTitle>{t(imagesOnly ? "images" : "export")} · {unit?.name || name}</DialogTitle>
        <DialogDescription className="break-all">{root}</DialogDescription>
      </DialogHeader>
      <fieldset disabled={running} className="min-w-0 space-y-3 text-xs">
        <label className="grid grid-cols-[7rem_1fr] items-center gap-2">{t("name")}
          <input className={control} value={name} onChange={e => { setName(e.target.value); setError(""); }} />
        </label>
        {!validName(name) && <p className="text-amber-500">{t("invalidName")}</p>}
        <div className="flex min-w-0 items-center gap-2">
          <Button size="sm" variant="outline" onClick={() => void choose().catch(e => setError(String(e)))}><FolderOpen />{t("choose")}</Button>
          <span className="break-all text-muted-foreground">{folder ? folder + "\\" + name : t("newOnly")}</span>
        </div>
        {imagesOnly ? <ImagePicker root={root} state={state} selection={images} update={setImages} /> :
          <>
            <div className="grid grid-cols-[7rem_1fr_1fr] items-center gap-2">
              <span>{t("scale")}</span>
              <select className={control} value={preset} aria-label={t("scale")} onChange={e => setPreset(e.target.value as Preset)}>
                <option value="ue">UE · cm</option><option value="unity">Unity · m</option><option value="exvs">EXVS</option>
              </select>
              <label className="flex items-center gap-1"><input type="number" aria-label={t("calibration")} className={cn(control, "w-20")}
                min={0.0001} max={100000} step="any" value={cm || ""} onChange={e => setCm(Number(e.target.value))} />{t("cm")}</label>
            </div>
            <p className="text-right text-muted-foreground">{validCm ? t("factor") + " × " + sceneUnits(preset, cm).sourceToScene : t("calibration")}</p>
            <div className="space-y-3 rounded-lg border p-3">
              <label className="flex items-center gap-2"><input type="checkbox" checked={models} onChange={e => setModels(e.target.checked)} />{t("staticModels")} · {parts.length}</label>
              <label className="flex items-center justify-between gap-2">{t("materials")}
                <select className={control} value={textures} onChange={e => setTextures(e.target.value as Plan["textures"])}>
                  <option value="png">PNG · {t("fallback")}</option><option value="dds">DDS</option><option value="off">{t("skip")}</option>
                </select></label>
              <label className="flex items-center justify-between gap-2">{t("Motion")} · {count}
                <select className={control} value={scope} onChange={e => setScope(e.target.value as Plan["scope"])}>
                  <option value="none">{t("skip")}</option>
                  <option value="current" disabled={!selected || !p.motionClip}>{t("current")}</option>
                  <option value="all" disabled={!state.loaded?.clips.length}>{t("all")}</option>
                </select></label>
              {scope !== "none" && <>
                <p className="leading-5 text-muted-foreground">{t("blender")}</p>
                <BlenderExecutablePathField disabled={running} />
              </>}
              {scope === "all" && <p className="text-amber-500">{t("exclude")} · {Math.max(0, (state.loaded?.clips.length ?? 0) - count)}</p>}
            </div>
          </>}
        <details><summary className="cursor-pointer text-muted-foreground">{t("files")} · {tasks.length}</summary>
          <div className="max-h-28 overflow-auto break-all py-2 font-mono">{tasks.map(task => <div key={task.path}>{task.path}</div>)}</div>
        </details>
      </fieldset>
      {running && <div className="space-y-1 text-xs" role="status"><progress className="w-full" value={progress.done} max={progress.total || 1} />
        <p className="truncate">{progress.done} / {progress.total} · {progress.file}</p></div>}
      {result && <div className="rounded-md bg-muted p-3 text-xs" role="status">
        {t(result.status)} · {result.count} {result.warnings.length > 0 && " · " + t("warnings") + " " + result.warnings.length}
        <button className="ml-3 text-sky-500" onClick={() => void openPath(result.reports).catch(e => setError(String(e)))}>{t("report")}</button>
        {result.error && <p className="mt-2 break-all text-destructive">{result.error}</p>}
      </div>}
      {error && <div role="alert" className="break-all text-xs text-destructive">{error}</div>}
      <div className="flex justify-end gap-2">
        {running ? <Button variant="outline" onClick={() => controller.current?.abort()}><Square />{t("stop")}</Button> :
          <><Button variant="outline" onClick={close}>{t("close")}</Button>
            <Button className={accent} disabled={!canExport} onClick={() => void start()}>
              <Download />{t("run")}</Button></>}
      </div>
    </DialogContent>
  </Dialog>;
}
