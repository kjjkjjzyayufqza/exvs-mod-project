import { memo, useImperativeHandle, useLayoutEffect, useMemo, useState, type RefObject } from "react";
import type { MotionClip } from "@/components/ssbh-model-preview/motionPreviewTypes";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, Eye, EyeOff, Pause, Play, Repeat, Search, Square } from "lucide-react";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { Part } from "./parts";
import type { Motion } from "./library";
import { control } from "./UnitLibraryPanel";
import { ExportCheck, type ExportSelection } from "./selection";
import { clipKey } from "./exporter";

export type FrameTick = (clip: MotionClip, frame: number) => void;

export function Transport({ listener }: { listener: RefObject<FrameTick | null> }) {
  const p = useSsbhModelPreview();
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [liveFrame, setLiveFrame] = useState(0);
  useLayoutEffect(() => {
    setLiveFrame(Math.floor(p.motionFrame));
  }, [p.motionFrame, p.motionPlaying, p.motionClip]);
  useImperativeHandle(listener, () => (clip: MotionClip, frame: number) => {
    if (p.motionPlaying && p.motionClip === clip) setLiveFrame(Math.floor(frame));
  }, [p.motionClip, p.motionPlaying]);
  const frame = p.motionPlaying ? liveFrame : Math.floor(p.motionFrame);
  const end = Math.floor(p.motionClip?.finalFrameIndex ?? 0);
  const seek = (frame: number) => { p.setMotionPlaying(false); p.setMotionFrame(Math.max(0, Math.min(frame, end))); };
  return <div className="shrink-0 space-y-1.5 border-t bg-card px-3 py-2 text-xs">
    <div className="flex items-center gap-2">
      <Button size="icon" variant="ghost" className="size-7" aria-label={t("back")} disabled={!end} onClick={() => seek(frame - 1)}><ChevronLeft /></Button>
      <Button size="icon" variant="outline" className="size-8" aria-label={t(p.motionPlaying ? "pause" : "play")} disabled={!p.motionClip}
        onClick={() => {
          if (p.motionPlaying) seek(frame);
          else {
            if (p.motionFrame >= end) p.setMotionFrame(0);
            p.setMotionPlaying(true);
          }
        }}>
        {p.motionPlaying ? <Pause /> : <Play />}
      </Button>
      <Button size="icon" variant="ghost" className="size-7" aria-label={t("next")} disabled={!end} onClick={() => seek(frame + 1)}><ChevronRight /></Button>
      <input className="min-w-0 flex-1 accent-sky-500" type="range" aria-label={t("frame")} min={0} max={end} value={frame} disabled={!end} onChange={e => seek(Number(e.target.value))} />
      <span className="min-w-16 text-right tabular-nums">{frame} / {end}</span>
      <Button size="icon" variant="ghost" className="size-7 aria-pressed:text-sky-500" aria-pressed={p.motionLoop} aria-label={t("loop")} onClick={() => p.setMotionLoop(!p.motionLoop)}><Repeat /></Button>
      <select className={control} aria-label={t("speed")} value={p.motionSpeed} onChange={e => p.setMotionSpeed(Number(e.target.value))}>
        {[0.25, 0.5, 1, 1.5, 2].map(speed => <option key={speed} value={speed}>{speed}×</option>)}
      </select>
    </div>
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted-foreground">
      {([
        ["lock", p.motionRootLocked, p.setMotionRootLocked],
        ["bones", p.showSkeleton, p.setShowSkeleton],
        ["material", Object.values(p.textureSlotLoadEnabled).some(Boolean), p.setAllTextureSlotsLoadEnabled],
      ] as const).map(([key, value, change]) => <label key={key} className="inline-flex items-center gap-1.5">
        <input type="checkbox" checked={value} onChange={e => change(e.target.checked)} className="accent-sky-500" />{t(key)}
      </label>)}
      {p.motionSampling && <span role="status">{t("loading")}</span>}
    </div>
    {p.motionSampleError && <div role="alert" className="max-h-16 overflow-auto break-words text-destructive">{p.motionSampleError}</div>}
  </div>;
}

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
    <div className="flex items-center justify-between gap-2 px-3 pt-3 text-sm font-semibold">
      <label className="flex items-center gap-2">
        {selection && <ExportCheck group selection={selection} label={t("selectClips")}
          items={filtered.map(c => clipKey(owner, c.path))} />}
        {t("Motion")}
      </label>
      <span className="text-xs font-normal tabular-nums text-muted-foreground">{filtered.length} / {clips.length}</span>
    </div>
    <div className="space-y-2 p-3">
      <select aria-label={t("category")} value={category} className={cn(control, "w-full")} onChange={e => setCategory(e.target.value)}>
        <option value="">{t("category")}</option>
        {categories.map(c => <option value={c} key={c}>{c.split("/").map(s => t("categoryNames." + s, { defaultValue: s })).join(" / ")}</option>)}
      </select>
      <div className="relative"><Search className="absolute left-2 top-2 size-4 text-muted-foreground" />
        <input className={cn(control, "w-full pl-8")} placeholder={t("motionSearch")} value={query} onChange={e => setQuery(e.target.value)}
          onKeyDown={e => { if (e.key === "Enter" && !e.nativeEvent.isComposing && filtered.length) onPlay(filtered[0].path); }} />
      </div>
    </div>
    <div key={category + query} className="min-h-0 flex-1 overflow-auto px-2 pb-2">
      {filtered.map(clip => <div key={clip.path} className="flex items-center gap-1 rounded-md hover:bg-muted">
        {selection && <ExportCheck selection={selection} items={[clipKey(owner, clip.path)]} label={clip.label} />}
        <button title={clip.source} aria-pressed={clip.path === current} onClick={() => onPlay(clip.path)}
          className="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-2 text-left text-xs aria-pressed:bg-sky-500/15 aria-pressed:text-sky-500">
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
  const clipCounts = (id: string) => {
    const clips = groups.get(id) ?? empty;
    const picked = selection && clips.filter(clip => selection.keys.has(clipKey(id, clip.path))).length;
    return picked ? <span className="text-sky-500">{picked} / {clips.length}</span> : clips.length;
  };
  return <section className="flex h-full min-h-0 flex-col border-l bg-card">
    <div className="flex shrink-0 items-center justify-between gap-2 p-3">
      <label className="flex items-center gap-2 text-sm font-semibold">
        {selection && <ExportCheck group selection={selection} items={exportable} label={t("selectParts")} />}
        {t("parts")} <span className="text-xs text-muted-foreground">{parts.length}</span>
      </label>
      {panel}
    </div>
    <div className="max-h-[28%] overflow-y-auto border-b px-2 pb-2">
      {parts.map(part => <div className={cn("flex items-center rounded-md text-xs hover:bg-muted", active?.id === part.id && "bg-sky-500/10")} key={part.id}>
        {selection && <ExportCheck selection={selection} items={exportable.includes(part.id) ? [part.id] : []} label={part.name} />}
        <button className="p-2 text-muted-foreground" title={t("visibility")} aria-label={t("visibility") + " " + part.name}
          aria-pressed={!hidden.has(part.id)} onClick={() => toggle(part.id)}>
          {hidden.has(part.id) ? <EyeOff className="size-4" /> : <Eye className="size-4 text-sky-500" />}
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
      <select className={cn(control, "mx-3 mt-2 shrink-0")} aria-label={t("materials")}
        value={p.materialProfileIdByInstanceId[active.id] ?? profiles.defaultProfileId}
        onChange={e => p.setPreviewMaterialProfile(active.id, e.target.value)}>
        {profiles.profiles.map(item => <option key={item.id} value={item.id}>{item.fileName}</option>)}
      </select>}
    {active && <div className="flex flex-wrap gap-2 border-b px-3 py-2 text-xs">
      <button className="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground" onClick={p.resetMotionPose}><Square className="size-3" />{t("static")}</button>
      {groups.has("") && <button aria-pressed={unbound} className="ml-auto text-muted-foreground aria-pressed:text-sky-500" onClick={() => setUnbound(!unbound)}>
        {t(unbound ? "bound" : "unbound")} · {groups.get("")!.length}
      </button>}
    </div>}
    {unbound && groups.has("") && <p className="px-3 pt-2 text-xs text-amber-500">{t("manual")} · {active?.name}</p>}
    {active && <ClipList key={key} owner={key} selection={key && exportable.includes(key) && active.instance.bundle.skelPath ? selection : undefined}
      clips={groups.get(key) ?? empty} current={p.motionSelectedNuanmbPath} onPlay={p.loadWorkspaceMotionPath} />}
  </section>;
}
