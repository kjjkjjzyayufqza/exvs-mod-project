import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Box, LoaderCircle, RefreshCw, Search, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { filterUnits, type Unit } from "./library";
import type { LibraryState } from "./useUnitLibrary";

export const control = "h-8 min-w-0 rounded-md border bg-background px-2 text-xs focus-visible:outline-sky-500";
export const accent = "bg-sky-600 text-white hover:bg-sky-500";
export function UnitLibraryPanel({ state, blocked, onWorkspace, images }: {
  state: LibraryState; blocked: boolean; onWorkspace: () => void;
  images?: { unit?: Unit; select: (unit: Unit) => void };
}) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [query, setQuery] = useState("");
  const [series, setSeries] = useState("");
  const [role, setRole] = useState("");
  const [cost, setCost] = useState("");
  const { library, loading, loaded, selection, problem } = state;
  const units = library?.units ?? [];
  const results = useMemo(() => filterUnits(units, query, series, role, cost), [units, query, series, role, cost]);
  const options = useMemo(() => ({
    series: [...new Set(units.map(u => u.series).filter(Boolean))].sort(),
    costs: [...new Set(units.flatMap(u => u.cost === undefined ? [] : [u.cost]))].sort((a, b) => b - a),
    roles: [...new Set(units.map(u => u.role))],
  }), [units]);
  const selected = images ? images.unit : selection?.unit ?? loaded?.unit;
  const container = useRef<HTMLDivElement>(null);
  useEffect(() => {
    container.current?.querySelector<HTMLButtonElement>('[aria-pressed="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [selected?.id]);
  // The preview context updates at playback rate. Retain the rows while the filter is unchanged.
  const select = images?.select ?? state.select;
  const rows = useMemo(() => results.map(u => <button key={u.id} disabled={blocked || loading} aria-pressed={selected?.id === u.id}
    onClick={() => void select(u)}
    className="flex w-full flex-col gap-1 border-b border-l-2 border-l-transparent px-3 py-2.5 text-left hover:bg-muted aria-pressed:border-l-sky-500 aria-pressed:bg-sky-500/10">
    <div className="flex w-full items-center gap-2">
      <span className="truncate text-sm font-medium">{u.name}</span>
      {u.cost != null && <span className="ml-auto shrink-0 rounded bg-muted px-1.5 text-[11px] font-medium tabular-nums">{u.cost}</span>}
    </div>
    <span className="w-full truncate text-xs text-muted-foreground">{u.id} · {u.series || t(u.role)}</span>
  </button>), [results, blocked, loading, selected?.id, select, t]);
  return <section aria-label={t("library")} className="flex h-full min-h-0 flex-col border-r bg-card">
    <div className="space-y-2 border-b p-3">
      <div className="flex items-center gap-2 text-sm font-medium">
        <Box className="size-4 text-sky-500" />{t("library")}
        <span className="text-xs tabular-nums text-muted-foreground">{results.length} / {units.length}</span>
        <Button size="icon" variant="ghost" className="ml-auto size-7" title={t("refresh")} aria-label={t("refresh")}
          onClick={state.refresh} disabled={loading}><RefreshCw className={cn("size-3.5", loading && "animate-spin")} /></Button>
      </div>
      <div className="relative">
        <Search className="absolute left-2 top-2 size-4 text-muted-foreground" />
        <input className={cn(control, "w-full px-8")} placeholder={t("search")} value={query}
          onChange={e => setQuery(e.target.value)} onKeyDown={e => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing && results[0] && !loading && !blocked) void select(results[0]);
          }} />
        {query && <button className="absolute right-2 top-2" aria-label={t("clear")} onClick={() => setQuery("")}><X className="size-4" /></button>}
      </div>
      <select className={cn(control, "w-full")} aria-label={t("series")} value={series} onChange={e => setSeries(e.target.value)}>
        <option value="">{t("series")}</option>
        {options.series.map(value => <option key={value}>{value}</option>)}
      </select>
      <div className="grid grid-cols-2 gap-2">
        <select className={control} value={cost} aria-label={t("cost")} onChange={e => setCost(e.target.value)}>
          <option value="">{t("cost")}</option>
          {options.costs.map(value => <option key={value} value={value}>{value}</option>)}
        </select>
        <select className={control} value={role} aria-label={t("roles")} onChange={e => setRole(e.target.value)}>
          <option value="">{t("roles")}</option>
          {options.roles.map(value => <option key={value} value={value}>{t(value)}</option>)}
        </select>
      </div>
    </div>
    {loading && <div role="status" className="flex items-center gap-2 p-3 text-xs"><LoaderCircle className="size-4 animate-spin" />{t("loading")}</div>}
    {problem && <div role="alert" className="break-words bg-amber-500/10 p-3 text-xs leading-5">{problem}
      {!library && <Button className="mt-2 block" size="sm" variant="outline" onClick={onWorkspace}>{t("workspaceButton")}</Button>}
    </div>}
    {!images && selection && <div className="border-b bg-sky-500/10 p-3 text-xs leading-5">
      <b>{selection.unit.name}</b> · {t("missing")}
      {[selection.model, selection.motion].map(a => a && !a.workspacePack.existing && a.sourceExists &&
        <div key={a.fieldKey}>{t(a.fieldKey)} · {a.hashHex}</div>)}
      <div className="mt-2 flex flex-wrap gap-1">
        <Button size="sm" className={accent} disabled={blocked || loading} onClick={() => void state.select(selection.unit, true)}>{t("extract")}</Button>
        <Button variant="ghost" size="sm" onClick={state.cancel}>{t("cancel")}</Button>
      </div>
    </div>}
    <div ref={container} className="min-h-0 flex-1 overflow-auto" key={[query, series, cost, role].join("|")}>
      {rows}
      {!loading && library && !results.length && <button className="w-full p-4 text-xs text-sky-500"
        onClick={() => { setSeries(""); setRole(""); setCost(""); setQuery(""); }}>{t("reset")}</button>}
    </div>
  </section>;
}
