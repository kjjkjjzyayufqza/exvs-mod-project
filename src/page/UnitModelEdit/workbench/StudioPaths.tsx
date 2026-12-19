import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { stat } from "@tauri-apps/plugin-fs";
import { FolderCog, FolderOpen, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { getBlender51PathOverride, setBlender51PathOverride } from "@/components/ssbh-model-preview/motionFbxExportService";
import { TEST_EDITOR_FOLDER_STORE_KEY, useConfigStore } from "@/store/configStore";

// Separate from extractOutputPath, which is for unpacked archives.
const exportKey = "modelStudioExportFolder";
const fields = [TEST_EDITOR_FOLDER_STORE_KEY, "obDplCachePath", exportKey, "blender", "obModPath"] as const;
type Field = typeof fields[number];
type Paths = Record<Field, string>;

function SetupDialog({ initial, done }: { initial: Paths; done: (output?: string) => void }) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [paths, setPaths] = useState(initial);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const update = (key: Field, value: string) => {
    setError("");
    setPaths(previous => ({ ...previous, [key]: value }));
  };
  async function choose(key: Field) {
    try {
      const file = key === "blender";
      const picked = await open({ title: t("paths." + key), directory: !file, multiple: false,
        defaultPath: paths[key] || undefined, filters: file ? [{ name: "Blender", extensions: ["exe"] }] : undefined });
      if (typeof picked === "string") update(key, picked);
    } catch (err) { setError(String(err)); }
  }
  async function save() {
    setSaving(true);
    setError("");
    try {
      const next = { ...paths };
      for (const key of fields) {
        const path = next[key] = paths[key].trim().replace(/^"(.*)"$/, "$1").trim();
        if (!path || path === initial[key]) continue;
        const info = await stat(path).catch(() => null);
        if (key === "blender" ? !info?.isFile || !/(?:^|[\\/])blender\.exe$/i.test(path) : !info?.isDirectory) {
          setError(t(key === "blender" ? "paths.badBlender" : "paths.badFolder", { label: t("paths." + key) }));
          return;
        }
      }
      const { setSetting } = useConfigStore.getState();
      for (const key of fields) {
        if (key !== "blender" && initial[key] !== next[key]) await setSetting(key, next[key]);
      }
      if (initial.blender !== next.blender) setBlender51PathOverride(next.blender || null);
      done(next[exportKey]);
    } catch (err) { setError(String(err)); }
    finally { setSaving(false); }
  }
  return <Dialog open onOpenChange={value => { if (!value && !saving) done(); }}>
    <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-[640px]">
      <DialogHeader>
        <DialogTitle>{t("paths.title")}</DialogTitle>
        <DialogDescription>{t("paths.description")}</DialogDescription>
      </DialogHeader>
      <fieldset className="min-w-0 space-y-4" disabled={saving}>
        {fields.map((key, i) => <div key={key} className="space-y-1.5">
          <label className="flex items-center gap-2 text-sm font-medium" htmlFor={"studio-" + key}>
            <span className="grid size-5 place-items-center rounded-full bg-muted text-xs text-muted-foreground">{i + 1}</span>
            {t("paths." + key)}
          </label>
          <p className="text-xs leading-5 text-muted-foreground">{t("paths." + key + "Hint")}</p>
          <div className="flex gap-2">
            <Input id={"studio-" + key} className="h-8 flex-1 text-xs" value={paths[key]}
              placeholder={t(key === "blender" ? "paths.detect" : "paths.folder")} onChange={e => update(key, e.target.value)} />
            <Button size="sm" variant="outline" aria-label={t("paths.browse") + " " + t("paths." + key)}
              onClick={() => void choose(key)}><FolderOpen />{t("paths.browse")}</Button>
          </div>
        </div>)}
      </fieldset>
      {error && <p role="alert" className="break-words text-xs text-destructive">{error}</p>}
      <div className="flex justify-end gap-2">
        <Button variant="outline" disabled={saving} onClick={() => done()}>{t("cancel")}</Button>
        <Button disabled={saving} onClick={() => void save()}>{t("paths.save")}</Button>
      </div>
    </DialogContent>
  </Dialog>;
}

export function useStudioPaths(blocked: boolean) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const store = useConfigStore(s => s.store);
  const testEditorFolder = useConfigStore(s => s.testEditorFolder ?? "");
  const obDplCachePath = useConfigStore(s => s.obDplCachePath ?? "");
  const obModPath = useConfigStore(s => s.obModPath ?? "");
  const [output, setOutput] = useState("");
  const [open, setOpen] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  useEffect(() => {
    let live = true;
    if (store) void store.get<string>(exportKey).then(value => {
      if (live && typeof value === "string") setOutput(value);
    }).catch(() => {});
    return () => { live = false; };
  }, [store]);
  const show = () => setOpen(true);
  return {
    output,
    button: <Button size="sm" variant="outline" onClick={show} disabled={blocked || !store}><FolderCog />{t("paths.title")}</Button>,
    // Export folder and Blender are picked in the export dialog itself; only the two read paths gate browsing.
    guide: store && !dismissed && (!testEditorFolder || !obDplCachePath) &&
      <div className="flex shrink-0 items-center gap-3 border-b bg-muted/40 px-4 py-2 text-xs">
        <FolderCog className="size-4 shrink-0 text-muted-foreground" />
        <p className="min-w-0 leading-5">{t("paths.guide")}</p>
        <Button className="ml-auto" size="sm" onClick={show} disabled={blocked}>{t("paths.start")}</Button>
        <Button variant="ghost" size="icon" className="size-7" aria-label={t("close")} onClick={() => setDismissed(true)}><X /></Button>
      </div>,
    dialog: open && <SetupDialog initial={{ testEditorFolder, obDplCachePath, obModPath, [exportKey]: output,
      blender: getBlender51PathOverride() ?? "" }} done={folder => {
      if (folder !== undefined) { setOutput(folder); setDismissed(true); }
      setOpen(false);
    }} />,
  };
}
