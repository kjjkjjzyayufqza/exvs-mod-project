import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { Download, FolderOpen, Square } from "lucide-react";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { planTasks, runExport, validName, type Plan } from "@/page/UnitModelEdit/workbench/exporter";
import { ExportOutcome, type ExportProgress, type ExportResult } from "@/page/UnitModelEdit/workbench/ExportOutcome";
import type { ImageItem } from "@/page/UnitModelEdit/workbench/images";
import type { Unit } from "@/page/UnitModelEdit/workbench/library";

/** Writes the checked pictures as PNG plus ImageBindings.json into a new folder. */
export function ImageExportDialog({ unit, images, defaultFolder, source, close }: {
  unit?: Unit; images: ImageItem[]; defaultFolder: string; source: string; close: () => void;
}) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [name, setName] = useState((unit ? "U" + unit.id : "Images") + "_2D");
  const [folder, setFolder] = useState(defaultFolder);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<ExportProgress>({ done: 0, total: 0, file: "" });
  const [result, setResult] = useState<ExportResult>();
  const [error, setError] = useState("");
  const controller = useRef<AbortController | null>(null);
  const plan: Plan = { name, preset: "ue", cm: 10, unit, parts: [], groups: new Map(), models: false, scope: "none",
    textures: "off", profiles: {}, images };
  const tasks = planTasks(plan);
  const canExport = validName(name) && Boolean(folder) && tasks.length > 0;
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
      setResult(await runExport(folder, plan, job.signal, (done, total, file) => setProgress({ done, total, file })));
    } catch (e) {
      const key = e instanceof Error ? e.message : String(e);
      setError(t(key, { defaultValue: key }));
    } finally { setRunning(false); controller.current = null; }
  }
  return <Dialog open onOpenChange={value => { if (!value && !running) close(); }}>
    <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-[620px]">
      <DialogHeader>
        <DialogTitle>{t("exportSelected")} · {unit?.name || name}</DialogTitle>
        <DialogDescription className="break-all">{source}</DialogDescription>
      </DialogHeader>
      <fieldset disabled={running} className="min-w-0 space-y-3 text-xs">
        <label className="grid grid-cols-[7rem_1fr] items-center gap-2">{t("name")}
          <Input className="h-8 text-xs" value={name} onChange={e => { setName(e.target.value); setError(""); }} />
        </label>
        {!validName(name) && <p className="text-amber-600 dark:text-amber-400">{t("invalidName")}</p>}
        <div className="flex min-w-0 items-center gap-2">
          <Button size="sm" variant="outline" onClick={() => void choose().catch(e => setError(String(e)))}><FolderOpen />{t("choose")}</Button>
          <span className="break-all text-muted-foreground">{folder ? folder + "\\" + name : t("newOnly")}</span>
        </div>
        <p>{t("images")} · {tasks.length} PNG</p>
        <details open><summary className="cursor-pointer text-muted-foreground">{t("files")} · {tasks.length}</summary>
          <div className="max-h-28 overflow-auto break-all py-2 font-mono">{tasks.map(task => <div key={task.path}>{task.path}</div>)}</div>
        </details>
      </fieldset>
      <ExportOutcome running={running} progress={progress} result={result} error={error} onError={setError} />
      <div className="flex justify-end gap-2">
        {running ? <Button variant="outline" onClick={() => controller.current?.abort()}><Square />{t("stop")}</Button> :
          <><Button variant="outline" onClick={close}>{t("close")}</Button>
            <Button disabled={!canExport} onClick={() => void start()}><Download />{t("run")}</Button></>}
      </div>
    </DialogContent>
  </Dialog>;
}
