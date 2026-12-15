import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, ImageOff, Images, LoaderCircle, Search } from "lucide-react";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { listImages, previewImage, type ImageItem } from "./images";
import type { Library, Unit } from "./library";
import { ExportCheck, useExportSelection } from "./selection";
import { control } from "./UnitLibraryPanel";

const categories = ["Unit", "Pilot", "Icons"];
const checker = "bg-[conic-gradient(#80808018_25%,transparent_0_50%,#80808018_0_75%,transparent_0)] bg-[length:24px_24px]";
type Catalog = { source: string; images: ImageItem[]; warnings: string[] };
type Preview = { url?: string; error?: string };

function usePreviews(images: ImageItem[], current?: ImageItem) {
  const [previews, setPreviews] = useState(new Map<ImageItem, Preview>());
  const priority = useRef<ImageItem | undefined>(undefined);
  useEffect(() => { priority.current = current; }, [current]);
  useEffect(() => {
    let cancelled = false;
    const urls: string[] = [];
    const pending = new Set(images);
    setPreviews(new Map());
    // Limit concurrent archive sessions. A clicked image jumps the thumbnail queue.
    async function worker() {
      while (!cancelled && pending.size) {
        const next = priority.current && pending.has(priority.current) ? priority.current : pending.values().next().value!;
        pending.delete(next);
        let result: Preview;
        try {
          const url = await previewImage(next);
          if (url.startsWith("blob:")) {
            if (cancelled) URL.revokeObjectURL(url);
            else urls.push(url);
          }
          result = { url };
        } catch (e) { result = { error: String(e) }; }
        if (!cancelled) setPreviews(prev => new Map(prev).set(next, result));
      }
    }
    void worker();
    void worker();
    return () => {
      cancelled = true;
      for (const url of urls) URL.revokeObjectURL(url);
    };
  }, [images]);
  return previews;
}

const empty: ImageItem[] = [];
export function useImageBrowser(active: boolean, root: string | null, library?: Library, unit?: Unit) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const source = JSON.stringify([library?.workspaceRoot, root, unit?.id, unit?.model]);
  const selection = useExportSelection(source);
  const [catalog, setCatalog] = useState<Catalog>();
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const [focus, setFocus] = useState("");
  const [fit, setFit] = useState(true);
  const [size, setSize] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const ready = !!(root || unit);
  useEffect(() => {
    setFocus(""); setCategory(""); setQuery(""); setFit(true);
  }, [source]);
  useEffect(() => {
    setCatalog(undefined);
    if (!active || !ready) return;
    let cancelled = false;
    void listImages(root, library, unit, () => cancelled).then(({ images, warnings }) => {
      if (cancelled) return;
      const sorted = [...images].sort((a, b) => categories.indexOf(a.category) - categories.indexOf(b.category));
      setCatalog({ source, images: sorted, warnings });
    }).catch(error => {
      if (!cancelled) setCatalog({ source, images: [], warnings: [String(error)] });
    });
    return () => { cancelled = true; };
  }, [active, ready, root, library, unit, source]);

  const data = active && catalog?.source === source ? catalog : undefined;
  const images = data?.images ?? empty;
  const selected = useMemo(() => images.filter(img => selection.keys.has(img.name)), [images, selection.keys]);
  const filtered = images.filter(img => (!category || img.category === category) &&
    [img.name, ...img.fields].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
  const current = filtered.find(img => img.name === focus) ?? filtered[0];
  const index = filtered.indexOf(current);
  const previews = usePreviews(images, current);
  const preview = current && previews.get(current);
  useEffect(() => {
    setSize("");
    list.current?.querySelector('[aria-pressed="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [current]);
  const loading = ready && !data;
  const hint = !ready ? t("pickImages") : loading ? t("loading") : t("empty");
  const panel = <section className="flex h-full min-h-0 flex-col border-l bg-card text-xs">
    <div className="space-y-2 border-b p-3">
      <div className="flex items-center justify-between gap-2">
        <h3 className="font-semibold">{t("images")}</h3>
        <span className="tabular-nums text-muted-foreground">{filtered.length} / {images.length}</span>
      </div>
      <select className={cn(control, "w-full")} value={category} aria-label={t("imageTypes")} onChange={e => setCategory(e.target.value)}>
        <option value="">{t("imageTypes")}</option>
        {categories.map(c => <option key={c} value={c}>{t(c)} · {images.filter(i => i.category === c).length}</option>)}
      </select>
      <div className="relative">
        <Search className="absolute left-2 top-2 size-4 text-muted-foreground" />
        <input type="search" className={cn(control, "w-full pl-8")} value={query} placeholder={t("imageSearch")}
          aria-label={t("imageSearch")} onChange={e => setQuery(e.target.value)} />
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
        <label className="flex items-center gap-2">
          <ExportCheck group label={t("selectImages")} items={filtered.map(i => i.name)} selection={selection} />
          {t("selectImages")}
        </label>
        {!!selected.length && <button className="text-sky-500" onClick={selection.clear}>{t("clearSelection")}</button>}
      </div>
    </div>
    <div ref={list} className="min-h-0 flex-1 overflow-y-auto p-2">
      {filtered.map(img => <div key={img.name} className={cn("flex items-center gap-2 rounded-md pr-1 hover:bg-muted",
        current === img && "bg-sky-500/10")}>
        <ExportCheck label={img.name} items={[img.name]} selection={selection} />
        <button className="flex min-w-0 flex-1 items-center gap-2 py-2 text-left" title={img.name}
          aria-pressed={current === img} onClick={() => setFocus(img.name)}>
          <span className={cn("grid size-12 shrink-0 place-items-center overflow-hidden rounded border", checker)}>
            {previews.get(img)?.url ? <img alt="" loading="lazy" className="size-12 object-contain" src={previews.get(img)?.url} /> :
              previews.get(img)?.error ? <ImageOff className="size-4 text-muted-foreground" /> : <Images className="size-4 text-muted-foreground" />}
          </span>
          <span className="min-w-0 space-y-1">
            <span className={cn("block truncate font-medium", current === img && "text-sky-500")}>{t(img.category)} · {img.fields.join(", ")}</span>
            <span className="block truncate font-mono text-[11px] text-muted-foreground">{img.name}</span>
          </span>
        </button>
      </div>)}
    </div>
    {!!data?.warnings.length && <div className="max-h-24 overflow-auto break-words border-t p-3 leading-5 text-amber-500">
      {data.warnings.map((warning, i) => <p key={i}>{warning === "iconsNeedModel" ? t("iconsNeedModel") : warning}</p>)}
    </div>}
  </section>;
  const viewport = <section className="flex h-full min-h-0 flex-col text-xs" aria-label={t("images")}>
    {current ? <>
      <div className="flex shrink-0 items-center gap-2 border-b bg-card px-3 py-2">
        <Images className="size-4 shrink-0 text-sky-500" />
        <span className="min-w-0 flex-1 truncate font-medium">{t(current.category)} · {current.fields.join(", ")}</span>
        <Button size="icon" variant="ghost" className="size-7" aria-label={t("prevImage")} disabled={index <= 0}
          onClick={() => setFocus(filtered[index - 1].name)}><ChevronLeft /></Button>
        <span className="tabular-nums">{index + 1} / {filtered.length}</span>
        <Button size="icon" variant="ghost" className="size-7" aria-label={t("nextImage")} disabled={index + 1 >= filtered.length}
          onClick={() => setFocus(filtered[index + 1].name)}><ChevronRight /></Button>
        <div className="flex shrink-0 rounded-md bg-muted p-0.5">
          {[true, false].map(value => <button key={String(value)} aria-pressed={fit === value} onClick={() => setFit(value)}
            className="rounded px-2 py-1.5 text-muted-foreground aria-pressed:bg-background aria-pressed:text-sky-500">
            {value ? t("fitImage") : "1:1"}</button>)}
        </div>
      </div>
      <div key={current.name} className={cn("flex min-h-0 flex-1 overflow-auto p-4", checker)}>
        {preview?.url ? <img alt={current.name} src={preview.url} onLoad={e =>
          setSize(e.currentTarget.naturalWidth + " × " + e.currentTarget.naturalHeight)}
          className={cn("m-auto shrink-0", fit ? "h-full w-full object-contain" : "max-w-none")} /> :
          preview?.error ? <p role="alert" className="m-auto break-all text-destructive">{preview.error}</p> :
          <LoaderCircle className="m-auto size-6 animate-spin text-sky-500" />}
      </div>
      <footer className="flex flex-wrap items-center gap-3 border-t bg-card px-3 py-2 text-muted-foreground">
        <span className="min-w-0 flex-1 truncate font-mono">{current.name}.png</span>
        <span className="tabular-nums">{size}</span>
        <label className="flex items-center gap-2 text-foreground">
          <ExportCheck label={t("currentImage")} items={[current.name]} selection={selection} />{t("currentImage")}
        </label>
      </footer>
    </> : <div role="status" className="m-auto flex flex-col items-center gap-3 p-5 text-muted-foreground">
      {loading ? <LoaderCircle className="size-7 animate-spin" /> : <Images className="size-8" />}
      <p>{hint}</p>
    </div>}
  </section>;
  return { panel, viewport, selected };
}
