import { memo, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Eye, EyeOff, Play, Search, Square } from "lucide-react";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import type { Part } from "./parts";
import type { Motion } from "./library";
import { selectClass } from "./UnitLibraryPanel";
import { ExportCheck, type ExportSelection } from "./selection";
import { clipKey } from "./exporter";

const toggleClass = "h-7 px-2 text-[10px]";

const ClipList = memo(function ClipList({ clips, current, onPlay, owner, selection }: {
  clips: Motion[]; current: string | null; onPlay: (path: string) => void;
  owner: string; selection?: ExportSelection;
}) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [category, setCategory] = useState("");
  const [query, setQuery] = useState("");
  const categories = useMemo(() => [...new Set(clips.map(c => c.category))].sort(), [clips]);
  const filtered = useMemo(() => clips.filter(c => (!category || c.category === category) &&
    c.source.toLowerCase().includes(query.trim().toLowerCase())), [category, query, clips]);
  return <>
    <div className="flex items-center justify-between gap-2 px-3 pt-3 text-sm font-medium">
      <label className="flex items-center gap-2">
        {selection && <ExportCheck group selection={selection} label={t("selectClips")}
          items={filtered.map(c => clipKey(owner, c.path))} />}
        {t("Motion")}
      </label>
      <span className="text-xs font-normal tabular-nums text-muted-foreground">{filtered.length} / {clips.length}</span>
    </div>
    <div className="space-y-2 p-3">
      <select aria-label={t("category")} value={category} className={selectClass} onChange={e => setCategory(e.target.value)}>
        <option value="">{t("category")}</option>
        {categories.map(c => <option value={c} key={c}>{c.split("/").map(s => t("categoryNames." + s, { defaultValue: s })).join(" / ")}</option>)}
      </select>
      <div className="relative">
        <Search className="absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
        <Input className="h-8 bg-background/50 pl-8 text-xs transition-colors focus-visible:bg-background" placeholder={t("motionSearch")}
          value={query} onChange={e => setQuery(e.target.value)}
          onKeyDown={e => { if (e.key === "Enter" && !e.nativeEvent.isComposing && filtered.length) onPlay(filtered[0].path); }} />
      </div>
    </div>
    <div key={category + query} className="min-h-0 flex-1 overflow-auto px-2 pb-2">
      {filtered.map(clip => <div key={clip.path} className="flex items-center gap-1 rounded-md hover:bg-muted/60">
        {selection && <ExportCheck selection={selection} items={[clipKey(owner, clip.path)]} label={clip.label} />}
        <button title={clip.source} aria-pressed={clip.path === current} onClick={() => onPlay(clip.path)}
          className="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-2 text-left text-xs transition-colors aria-pressed:bg-primary/10 aria-pressed:text-primary">
          <Play className={cn("size-3 shrink-0", clip.path === current ? "fill-current" : "text-muted-foreground")} />
          <span className="truncate">{clip.label}</span>
        </button>
      </div>)}
      {!filtered.length && <p className="px-2 py-4 text-xs leading-5 text-muted-foreground">{t(clips.length ? "empty" : "noClips")}</p>}
    </div>
  </>;
});

const empty: Motion[] = [];
export function MotionBrowser({ parts, active, groups, hidden, toggle, onSelect, panel, selection }: {
  parts: Part[]; active?: Part; groups: Map<string, Motion[]>; hidden: ReadonlySet<string>;
  toggle: (id: string) => void; onSelect: (p: Part) => void; panel?: React.ReactNode;
  selection?: ExportSelection;
}) {
  const p = useSsbhModelPreview();
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [unbound, setUnbound] = useState(false);
  const key = unbound && groups.has("") ? "" : active?.id ?? "";
  const profiles = active?.instance.bundle.matlProfileCatalog;
  const exportable = parts.filter(p => p.instance.bundle.sourceKind === "disk" && p.instance.modlPath).map(p => p.id);
  const materialsOn = Object.values(p.textureSlotLoadEnabled).some(Boolean);
  const clipCounts = (id: string) => {
    const clips = groups.get(id) ?? empty;
    const picked = selection && clips.filter(clip => selection.keys.has(clipKey(id, clip.path))).length;
    return picked ? <span className="text-primary">{picked} / {clips.length}</span> : clips.length;
  };
  return <section className="flex min-h-0 flex-1 flex-col">
    <div className="flex shrink-0 items-center justify-between gap-2 p-3">
      <label className="flex items-center gap-2 text-sm font-medium">
        {selection && <ExportCheck group selection={selection} items={exportable} label={t("selectParts")} />}
        {t("parts")} <span className="text-xs tabular-nums text-muted-foreground">{parts.length}</span>
      </label>
      {panel}
    </div>
    <div className="max-h-[28%] overflow-y-auto border-b px-2 pb-2">
      {parts.map(part => <div className={cn("flex items-center rounded-md text-xs transition-colors hover:bg-muted/60",
        active?.id === part.id && "bg-primary/10 text-primary")} key={part.id}>
        {selection && <ExportCheck selection={selection} items={exportable.includes(part.id) ? [part.id] : []} label={part.name} />}
        <button className="p-2 text-muted-foreground" title={t("visibility")} aria-label={t("visibility") + " " + part.name}
          aria-pressed={!hidden.has(part.id)} onClick={() => toggle(part.id)}>
          {hidden.has(part.id) ? <EyeOff className="size-4" /> : <Eye className="size-4 text-foreground" />}
        </button>
        <button onClick={() => { onSelect(part); setUnbound(false); }} title={part.instance.displayLabel}
          className="flex min-w-0 flex-1 items-center gap-1 py-2 pr-2 text-left">
          <span className="truncate">{part.body ? t("body") + " · " : ""}{part.name}</span>
          <span className="ml-auto text-muted-foreground">{clipCounts(part.id)}</span>
        </button>
      </div>)}
      {!parts.length && <p className="px-1 pb-2 text-xs leading-5 text-muted-foreground">{t("pick")}</p>}
    </div>
    {active && profiles && profiles.profiles.length > 1 &&
      <div className="shrink-0 px-3 pt-2">
        <select className={selectClass} aria-label={t("materials")}
          value={p.materialProfileIdByInstanceId[active.id] ?? profiles.defaultProfileId}
          onChange={e => p.setPreviewMaterialProfile(active.id, e.target.value)}>
          {profiles.profiles.map(item => <option key={item.id} value={item.id}>{item.fileName}</option>)}
        </select>
      </div>}
    {active && <div className="flex flex-wrap items-center gap-1 border-b px-3 py-2">
      <Button type="button" size="sm" variant="ghost" className={cn(toggleClass, "gap-1")} onClick={p.resetMotionPose}>
        <Square className="size-3" />{t("static")}
      </Button>
      {([
        ["lock", p.motionRootLocked, p.setMotionRootLocked],
        ["bones", p.showSkeleton, p.setShowSkeleton],
        ["material", materialsOn, p.setAllTextureSlotsLoadEnabled],
      ] as const).map(([name, on, change]) => <Button key={name} type="button" size="sm" variant={on ? "secondary" : "ghost"}
        className={toggleClass} aria-pressed={on} onClick={() => change(!on)}>{t(name)}</Button>)}
      {groups.has("") && <Button type="button" size="sm" variant={unbound ? "secondary" : "ghost"} className={cn(toggleClass, "ml-auto")}
        aria-pressed={unbound} onClick={() => setUnbound(!unbound)}>
        {t(unbound ? "bound" : "unbound")} · {groups.get("")!.length}
      </Button>}
    </div>}
    {active && p.motionSampleError && <div role="alert" className="max-h-16 shrink-0 overflow-auto break-words border-b px-3 py-2 text-xs text-destructive">
      {p.motionSampleError}
    </div>}
    {unbound && groups.has("") && <p className="px-3 pt-2 text-xs text-amber-600 dark:text-amber-400">{t("manual")} · {active?.name}</p>}
    {active && <ClipList key={key} owner={key} selection={key && exportable.includes(key) && active.instance.bundle.skelPath ? selection : undefined}
      clips={groups.get(key) ?? empty} current={p.motionSelectedNuanmbPath} onPlay={p.loadWorkspaceMotionPath} />}
  </section>;
}
