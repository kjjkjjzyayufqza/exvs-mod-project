import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Box, LoaderCircle, RefreshCw, Search, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { filterUnits, type Library, type Unit } from "./library";

/** Native select styled like the workspace editors (FileTreeViewOptionsForm). */
export const selectClass =
  "h-8 w-full min-w-0 rounded-md border border-input bg-background px-2 text-xs shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";

type Props = {
  library?: Library; loading: boolean; problem: string; refresh: () => void;
  selected?: Unit; onSelect: (unit: Unit) => void; blocked: boolean; onWorkspace: () => void;
  /** Shown above the list, for example the packs a unit still needs unpacked. */
  notice?: ReactNode;
};

/** Searchable unit list of the workspace's character ID table, filtered by series, cost and role. */
export function UnitLibraryPanel({ library, loading, problem, refresh, selected, onSelect, blocked, onWorkspace, notice }: Props) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [query, setQuery] = useState("");
  const [series, setSeries] = useState("");
  const [role, setRole] = useState("");
  const [cost, setCost] = useState("");
  const units = library?.units ?? [];
  const results = useMemo(() => filterUnits(units, query, series, role, cost), [units, query, series, role, cost]);
  const options = useMemo(() => ({
    series: [...new Set(units.map(u => u.series).filter(Boolean))].sort(),
    costs: [...new Set(units.flatMap(u => u.cost === undefined ? [] : [u.cost]))].sort((a, b) => b - a),
    roles: [...new Set(units.map(u => u.role))],
  }), [units]);
  const container = useRef<HTMLDivElement>(null);
  useEffect(() => {
    container.current?.querySelector<HTMLButtonElement>('[aria-pressed="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [selected?.id]);
  // The preview context updates at playback rate. Retain the rows while the filter is unchanged.
  const rows = useMemo(() => results.map(u => <button key={u.id} disabled={blocked || loading} aria-pressed={selected?.id === u.id}
    onClick={() => onSelect(u)}
    className={cn("relative flex w-full flex-col gap-1 px-3 py-2 text-left transition-colors",
      selected?.id === u.id ? "bg-primary/10 text-primary" : "text-foreground/80 hover:bg-muted/60")}>
    <div className="flex w-full items-center gap-2">
      <span className={cn("truncate text-sm", selected?.id === u.id && "font-medium")}>{u.name}</span>
      {u.cost != null && <span className="ml-auto shrink-0 rounded bg-muted px-1.5 text-[11px] font-medium tabular-nums text-muted-foreground">{u.cost}</span>}
    </div>
    <span className="w-full truncate text-xs text-muted-foreground">{u.id} · {u.series || t(u.role)}</span>
    {selected?.id === u.id && <span className="absolute left-0 top-1/2 h-5 w-0.5 -translate-y-1/2 rounded-full bg-primary" />}
  </button>), [results, blocked, loading, selected?.id, onSelect, t]);
  return <section aria-label={t("library")} className="flex h-full min-h-0 flex-col">
    <div className="space-y-2 border-b p-3">
      <div className="flex items-center gap-2 text-sm font-medium">
        <Box className="size-4 text-muted-foreground" />{t("library")}
        <span className="text-xs tabular-nums text-muted-foreground">{results.length} / {units.length}</span>
        <Button size="icon" variant="ghost" className="ml-auto size-7" title={t("refresh")} aria-label={t("refresh")}
          onClick={refresh} disabled={loading}><RefreshCw className={cn("size-3.5", loading && "animate-spin")} /></Button>
      </div>
      <div className="relative">
        <Search className="absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
        <Input className="h-8 bg-background/50 pl-8 pr-8 text-xs transition-colors focus-visible:bg-background" placeholder={t("search")} value={query}
          onChange={e => setQuery(e.target.value)} onKeyDown={e => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing && results[0] && !loading && !blocked) onSelect(results[0]);
          }} />
        {query && <button type="button" aria-label={t("clear")} onClick={() => setQuery("")}
          className="absolute right-1.5 top-1/2 flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded-sm text-muted-foreground transition-colors hover:bg-muted-foreground/10 hover:text-foreground">
          <X className="h-3.5 w-3.5" />
        </button>}
      </div>
      <select className={selectClass} aria-label={t("series")} value={series} onChange={e => setSeries(e.target.value)}>
        <option value="">{t("series")}</option>
        {options.series.map(value => <option key={value}>{value}</option>)}
      </select>
      <div className="grid grid-cols-2 gap-2">
        <select className={selectClass} value={cost} aria-label={t("cost")} onChange={e => setCost(e.target.value)}>
          <option value="">{t("cost")}</option>
          {options.costs.map(value => <option key={value} value={value}>{value}</option>)}
        </select>
        <select className={selectClass} value={role} aria-label={t("roles")} onChange={e => setRole(e.target.value)}>
          <option value="">{t("roles")}</option>
          {options.roles.map(value => <option key={value} value={value}>{t(value)}</option>)}
        </select>
      </div>
    </div>
    {loading && <div role="status" className="flex items-center gap-2 p-3 text-xs text-muted-foreground"><LoaderCircle className="size-4 animate-spin" />{t("loading")}</div>}
    {problem && <div role="alert" className="break-words border-b p-3 text-xs leading-5 text-destructive">{problem}
      {!library && <Button className="mt-2 block" size="sm" variant="outline" onClick={onWorkspace}>{t("workspaceButton")}</Button>}
    </div>}
    {notice}
    <div ref={container} className="min-h-0 flex-1 overflow-auto" key={[query, series, cost, role].join("|")}>
      {rows}
      {!loading && library && !results.length && <Button variant="link" size="sm" className="w-full text-xs"
        onClick={() => { setSeries(""); setRole(""); setCost(""); setQuery(""); }}>{t("reset")}</Button>}
    </div>
  </section>;
}
