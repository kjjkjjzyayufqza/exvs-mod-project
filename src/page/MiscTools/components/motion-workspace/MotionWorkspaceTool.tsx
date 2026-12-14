import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { ArrowRight, FolderOpen, FolderTree, LoaderCircle, X } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { convert, scan, type Inputs, type Preview } from "./convert";
import { ConversionError, fileName, type Source } from "./plan";

const empty = { pack: "", folder: "", manifest: "" };
const sources: Source[] = ["pack", "folder", "manifest"];

interface MotionWorkspaceToolProps {
  compact?: boolean;
  resolvePack?: () => Promise<string | undefined>;
}

export function MotionWorkspaceTool({ compact = false, resolvePack }: MotionWorkspaceToolProps) {
  const { t } = useTranslation("motion-workspace");
  const { t: workspace } = useTranslation("ob-workspace");
  const [inputs, setInputs] = useState<Inputs>(empty);
  const [preview, setPreview] = useState<Preview>();
  const [parent, setParent] = useState("");
  const [name, setName] = useState("OB-Motions");
  const [busy, setBusy] = useState<"scan" | "copy" | "pick" | null>(null);
  const [progress, setProgress] = useState(0);
  const [error, setError] = useState("");
  const [result, setResult] = useState("");
  const [query, setQuery] = useState("");
  const [review, setReview] = useState(false);

  function change(source: Source, value: string) {
    const next = { ...inputs, [source]: value };
    if (source === "folder") next.manifest = "";
    if (source === "manifest") next.folder = "";
    setInputs(next);
    setPreview(undefined);
    setQuery("");
    setReview(false);
    setResult("");
    setError("");
  }

  async function run(kind: NonNullable<typeof busy>, task: () => Promise<void>) {
    setBusy(kind);
    setError("");
    try {
      await task();
    } catch (e) {
      setError(e instanceof ConversionError ? [t("errors." + e.code), e.detail].join(" ") : String(e));
    } finally {
      setBusy(null);
    }
  }

  function pick(source: Source | "parent") {
    void run("pick", async () => {
      const directory = source === "folder" || source === "parent";
      const value = await open({ directory, multiple: false, title: t(source),
        filters: directory ? undefined : [{ name: "JSON", extensions: ["json"] }] });
      if (typeof value !== "string") return;
      if (source === "parent") { setParent(value); setResult(""); }
      else change(source, value);
    });
  }

  const rows = preview?.rows ?? [];
  const visible = rows.filter(row => (!review || row.fallback) &&
    (row.from + " " + row.to).toLowerCase().includes(query.toLowerCase().trim()));
  const counts = {
    native: rows.filter(r => r.kind === "nuanmb").length,
    fbx: rows.filter(r => r.kind === "fbx").length,
    shared: rows.filter(r => (r.references?.length ?? 0) > 1).length,
    candidates: rows.filter(r => r.candidateIndex !== undefined).length,
  };

  function handleOpenChange(open: boolean) {
    if (!open && !busy) setError("");
    if (open && resolvePack && !inputs.pack && !preview && !busy) {
      void run("pick", async () => {
        const path = await resolvePack();
        if (path) change("pack", path);
        else setError(workspace("missingPack"));
      });
    }
  }

  const dialog = (
        <Dialog onOpenChange={handleOpenChange}>
          <DialogTrigger asChild>
            {compact ? <Button variant="outline" className="h-9 border-sky-500/35 bg-sky-500/10 text-sky-700 hover:bg-sky-500/20 dark:text-sky-300"
              title={t("summary")}><FolderTree />{workspace(resolvePack ? "unitConverter" : "converter")}</Button> :
              <Button className="w-full" variant="outline">{t("open")}</Button>}
          </DialogTrigger>
          <DialogContent className="sm:max-w-3xl max-h-[88vh] overflow-y-auto" hideCloseButton={!!busy}
            onEscapeKeyDown={e => { if (busy) e.preventDefault(); }}
            onInteractOutside={e => { if (busy) e.preventDefault(); }}>
            <DialogHeader>
              <DialogTitle>{t("title")}</DialogTitle>
              <DialogDescription>{t("description")}</DialogDescription>
            </DialogHeader>
            <div className="space-y-2">
              {sources.map(source => (
                <div key={source} className="flex items-center gap-2 text-sm">
                  <Button className="w-48 shrink-0 justify-start" variant="outline" disabled={!!busy}
                    onClick={() => pick(source)}><FolderOpen />{t(source)}</Button>
                  <span className="truncate text-muted-foreground" title={inputs[source]}>
                    {inputs[source] || t(source + "Hint")}
                  </span>
                  {inputs[source] && <Button variant="ghost" size="icon" className="ml-auto shrink-0"
                    disabled={!!busy} aria-label={t("clear") + " " + t(source)}
                    onClick={() => change(source, "")}><X /></Button>}
                </div>
              ))}
            </div>

            {preview && <>
              <div className="space-y-2">
                <div className="flex flex-wrap items-center gap-3 text-sm">
                  <span className="font-semibold">{t("totals", counts)}</span>
                  <span className="text-muted-foreground">{t("bindings", counts)}</span>
                  <Button variant={review ? "secondary" : "outline"} size="sm" aria-pressed={review}
                    onClick={() => setReview(!review)}>
                    {t("review", { n: rows.filter(r => r.fallback).length })}
                  </Button>
                </div>
                <Input value={query} onChange={e => setQuery(e.target.value)} placeholder={t("filter")} />
                <div className="max-h-56 overflow-auto rounded border divide-y text-xs">
                  {!visible.length && <p className="p-3 text-muted-foreground">{t("noMatches")}</p>}
                  {visible.map(row => (
                    <div className="grid grid-cols-[minmax(0,1fr)_1rem_minmax(0,1.35fr)] items-center gap-2 p-2"
                      key={row.to}>
                      <div className="min-w-0">
                        <div className="truncate" title={row.from}>{fileName(row.from)}</div>
                        <div className="text-muted-foreground">
                          {row.kind === "nuanmb" ? "#" + row.fileIndex + " · " + t("references", { n: row.references!.length }) :
                            row.candidateIndex !== undefined ? t("candidate", { n: row.candidateIndex }) : t("copyOnly")}
                        </div>
                      </div>
                      <ArrowRight className="size-3 text-muted-foreground" />
                      <span className="break-all" title={row.to}>
                        {row.fallback && <span className="mr-2 text-amber-600 dark:text-amber-400">{t("suggested")}</span>}
                        {row.to}
                      </span>
                    </div>
                  ))}
                </div>
                <p className="text-xs text-muted-foreground">{preview.structure ? t("nativeHint") : t("fbxOnly")}</p>
              </div>
              <div className="flex gap-2 items-center">
                <Button variant="outline" disabled={!!busy} onClick={() => pick("parent")}><FolderOpen />{t("parent")}</Button>
                <span className="truncate text-sm text-muted-foreground" title={parent}>{parent || t("parentHint")}</span>
                <span>/</span>
                <Input className="w-44 ml-auto" disabled={!!busy} value={name} aria-label={t("newFolder")}
                  onChange={e => { setName(e.target.value); setResult(""); }} />
              </div>
            </>}

            {busy === "copy" && <Progress value={100 * progress / rows.length} />}
            {error && <p role="alert" className="text-sm break-all text-destructive">{error}</p>}
            {result && <div role="status" className="rounded border p-3 text-sm break-all">{t("done")} {result}</div>}
            <DialogFooter>
              <Button variant={preview ? "outline" : "default"} disabled={!!busy || !Object.values(inputs).some(Boolean)}
                onClick={() => void run("scan", async () => {
                  setResult(""); setPreview(undefined); setQuery(""); setReview(false);
                  setPreview(await scan(inputs));
                })}>
                {busy === "scan" && <LoaderCircle className="animate-spin" />}{t("scan")}
              </Button>
              {result ? <Button onClick={() => void run("pick", () => openPath(result))}>{t("reveal")}</Button> :
                preview && <Button disabled={!!busy || !parent || !name.trim()}
                  onClick={() => void run("copy", async () => {
                    setProgress(0);
                    setResult(await convert(preview, parent, name, setProgress));
                  })}>
                  {busy === "copy" ? t("copying", { n: progress, total: rows.length }) : t("convert")}
                </Button>}
            </DialogFooter>
          </DialogContent>
        </Dialog>
  );
  if (compact) return dialog;
  return (
    <Card>
      <CardHeader className="pb-3">
        <CardTitle className="flex items-center gap-2"><FolderTree className="size-5" />{t("title")}</CardTitle>
        <CardDescription>{t("summary")}</CardDescription>
      </CardHeader>
      <CardContent>{dialog}</CardContent>
    </Card>
  );
}
