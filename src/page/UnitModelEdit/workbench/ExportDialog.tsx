import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { Download, FolderOpen, Square } from "lucide-react";
import { BlenderExecutablePathField } from "@/components/ssbh-model-preview/components/BlenderExecutablePathField";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { FOLDER_LAYOUT, finalFbxOutputPath } from "@/utils/nativeProjectPaths";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { planTasks, runExport, sceneUnits, validName, type ExportType, type Plan, type Preset } from "./exporter";
import type { LibraryState } from "./useUnitLibrary";
import type { Part } from "./parts";
import type { Motion } from "./library";
import { selectClass } from "./UnitLibraryPanel";
import { assemblyFor, type AssemblySource } from "./assembly";
import { ExportOutcome, type ExportProgress, type ExportResult } from "./ExportOutcome";

type Props = {
  assemblySource?: AssemblySource;
  root: string; state: LibraryState; parts: Part[]; groups: Map<string, Motion[]>;
  defaultFolder: string; selection?: ReadonlySet<string>;
  close: () => void;
};
/** Model, texture and motion export of the unit open in the unit model editor (standard or FOLDER LAYOUT). */
export function ExportDialog({ root, state, parts, groups, selection, defaultFolder, close, assemblySource }: Props) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const p = useSsbhModelPreview();
  const unit = state.loaded?.unit;
  const [name, setName] = useState((unit ? "U" + unit.id : "Model") + (selection ? "_Selected" : ""));
  const [folder, setFolder] = useState(defaultFolder);
  const [exportType, setExportType] = useState<ExportType>("standard");
  const finalFbx = exportType === "folder-layout";
  const [preset, setPreset] = useState<Preset>("ue");
  const [cm, setCm] = useState(10);
  const [scope, setScope] = useState<Plan["scope"]>(selection ? "selected" : "none");
  const [textures, setTextures] = useState<Plan["textures"]>(selection && !parts.some(p => selection.has(p.id)) ? "off" : "png");
  const [models, setModels] = useState(true);
  const [previewPath, setPreviewPath] = useState("");
  const [previewEnabled, setPreviewEnabled] = useState<boolean>();
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<ExportProgress>({ done: 0, total: 0, file: "" });
  const [result, setResult] = useState<ExportResult>();
  const [error, setError] = useState("");
  const controller = useRef<AbortController | null>(null);
  const selected = p.motionSelectedNuanmbPath;
  const currentGroups = useMemo(() => {
    if (scope !== "current") return groups;
    const current = state.loaded?.clips.find(c => c.path === selected);
    return new Map(current && p.activePreviewInstanceId ? [[p.activePreviewInstanceId, [current]]] : []);
  }, [scope, groups, selected, p.activePreviewInstanceId, state.loaded]);
  const plan: Plan = { name, preset, cm, unit, parts,
    groups: currentGroups, models, scope, selection, textures: finalFbx ? "off" : textures, images: [],
    exportType: finalFbx ? "folder-layout" : "standard",
    current: selected, profiles: p.materialProfileIdByInstanceId, structure: state.loaded?.structure };
  const tasks = planTasks(plan);
  const count = tasks.filter(task => task.clip).length;
  const hosts = assemblySource ? tasks.filter(task => task.part?.id === assemblySource.form.body.id) : [];
  const host = hosts.find(task => task.path === previewPath) ?? hosts.find(task => task.clip && task.clip.path === selected)
    ?? hosts.find(task => task.clip) ?? hosts[0];
  const assembly = !finalFbx && host && assemblySource ? assemblyFor(assemblySource, parts, groups, tasks, host) : undefined;
  const buildPreview = Boolean(assembly && (previewEnabled ??
    (selection && host?.clip && assembly.mounts.length > 0)));
  const validCm = Number.isFinite(cm) && cm >= 0.0001 && cm <= 100000;
  const canExport = validName(name) && folder && validCm && (scope === "selected" ? tasks.length > 0 :
    (tasks.length || plan.textures !== "off") && (scope === "none" || count));
  async function choose() {
    const path = await open({ directory: true, multiple: false, defaultPath: folder || undefined });
    if (path) { setFolder(path); setError(""); }
  }
  async function start() {
    if (controller.current || !canExport) return;
    const job = new AbortController();
    controller.current = job;
    setRunning(true); setError(""); setResult(undefined);
    try {
      setResult(await runExport(folder, finalFbx ? plan : { ...plan, assembly, buildPreview }, job.signal,
        (done, total, file) => setProgress({ done, total, file })));
    } catch (e) {
      const key = e instanceof Error ? e.message : String(e);
      setError(t(key, { defaultValue: key }));
    } finally { setRunning(false); controller.current = null; }
  }
  return <Dialog open onOpenChange={value => { if (!value && !running) close(); }}>
    <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-[620px]">
      <DialogHeader>
        <DialogTitle>{t(selection ? "exportSelected" : "export")} · {unit?.name || name}</DialogTitle>
        <DialogDescription className="break-all">{root}</DialogDescription>
      </DialogHeader>
      <fieldset disabled={running} className="min-w-0 space-y-3 text-xs">
        <label className="grid grid-cols-[7rem_1fr] items-center gap-2">{t("name")}
          <Input className="h-8 text-xs" value={name} onChange={e => { setName(e.target.value); setError(""); }} />
        </label>
        {!validName(name) && <p className="text-amber-600 dark:text-amber-400">{t("invalidName")}</p>}
        <div className="flex min-w-0 items-center gap-2">
          <Button size="sm" variant="outline" onClick={() => void choose().catch(e => setError(String(e)))}><FolderOpen />{t("choose")}</Button>
          <span className="break-all text-muted-foreground">{folder ? finalFbx ? finalFbxOutputPath(folder, name) : folder + "\\" + name : t("newOnly")}</span>
        </div>
        <label className="grid grid-cols-[7rem_1fr] items-center gap-2" htmlFor="studio-export-type">
          {t("exportType")}
          <select id="studio-export-type" className={selectClass} value={exportType} onChange={e => {
            setExportType(e.target.value === "folder-layout" ? "folder-layout" : "standard");
            setError(""); setResult(undefined);
          }}>
            <option value="standard">{t("exportStandard")}</option>
            <option value="folder-layout">{FOLDER_LAYOUT}</option>
          </select>
        </label>
        {finalFbx && <p className="text-muted-foreground">{t("folderLayoutHint")}</p>}
        <div className="grid grid-cols-[7rem_1fr_1fr] items-center gap-2">
          <span>{t("scale")}</span>
          <select className={selectClass} value={preset} aria-label={t("scale")} onChange={e => setPreset(e.target.value as Preset)}>
            <option value="ue">UE · cm</option><option value="unity">Unity · m</option><option value="exvs">EXVS</option>
          </select>
          <label className="flex items-center gap-1"><Input type="number" aria-label={t("calibration")} className="h-8 w-20 text-xs"
            min={0.0001} max={100000} step="any" value={cm || ""} onChange={e => setCm(Number(e.target.value))} />{t("cm")}</label>
        </div>
        <p className="text-right text-muted-foreground">{validCm ? t("factor") + " × " + sceneUnits(preset, cm).sourceToScene : t("calibration")}</p>
        <div className="space-y-3 rounded-lg border p-3">
          {selection ? <div className="flex justify-between gap-2">
            <span>{t("staticModels")} · {tasks.length - count}</span><span>{t("Motion")} · {count}</span>
          </div> : <label className="flex items-center gap-2"><input type="checkbox" checked={models} onChange={e => setModels(e.target.checked)} />{t("staticModels")} · {parts.length}</label>}
          {!finalFbx && (!selection || tasks.length > count) && <label className="flex items-center justify-between gap-2">{t("materials")}
            <select className={selectClass + " w-auto"} value={textures} onChange={e => setTextures(e.target.value as Plan["textures"])}>
              <option value="png">PNG · {t("fallback")}</option><option value="dds">DDS</option><option value="off">{t("skip")}</option>
            </select></label>}
          {!selection && <label className="flex items-center justify-between gap-2">{t("Motion")} · {count}
            <select className={selectClass + " w-auto"} value={scope} onChange={e => setScope(e.target.value as Plan["scope"])}>
              <option value="none">{t("skip")}</option>
              <option value="current" disabled={!selected || !p.motionClip}>{t("current")}</option>
              <option value="all" disabled={!state.loaded?.clips.length}>{t("all")}</option>
            </select></label>}
          {assembly && <div className="space-y-2 border-t pt-2">
            <label className="flex items-center gap-2">
              <input type="checkbox" checked={buildPreview} onChange={e => setPreviewEnabled(e.target.checked)} />
              {t("assemble")} · {assembly.form} · {t("linkedParts", { n: assembly.mounts.length })}
            </label>
            {buildPreview && <>
              <select className={selectClass} aria-label={t("previewTake")} value={host.path}
                onChange={e => setPreviewPath(e.target.value)}>
                {hosts.map(item => <option key={item.path} value={item.path}>{item.clip?.label ?? t("staticModels")}</option>)}
              </select>
              <p className="leading-5 text-muted-foreground">{t("previewHint")}</p>
            </>}
          </div>}
          {(count > 0 || scope === "all" || scope === "current" || buildPreview) && <>
            <p className="leading-5 text-muted-foreground">{t("blender")}</p>
            <BlenderExecutablePathField disabled={running} />
          </>}
          {scope === "all" && <p className="text-amber-600 dark:text-amber-400">{t("exclude")} · {Math.max(0, (state.loaded?.clips.length ?? 0) - count)}</p>}
        </div>
        <details open={!!selection}><summary className="cursor-pointer text-muted-foreground">{t("files")} · {tasks.length}</summary>
          <div className="max-h-28 overflow-auto break-all py-2 font-mono">{tasks.map(task => <div key={task.path}>{task.path}</div>)}</div>
        </details>
      </fieldset>
      <ExportOutcome running={running} progress={progress} result={result} error={error} onError={setError} />
      <div className="flex justify-end gap-2">
        {running ? <Button variant="outline" onClick={() => controller.current?.abort()}><Square />{t("stop")}</Button> :
          <><Button variant="outline" onClick={close}>{t("close")}</Button>
            <Button disabled={!canExport} onClick={() => void start()}>
              <Download />{t("run")}</Button></>}
      </div>
    </DialogContent>
  </Dialog>;
}
