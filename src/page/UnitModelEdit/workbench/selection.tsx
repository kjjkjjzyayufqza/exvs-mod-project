import { useCallback, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";

export function useExportSelection(source: string) {
  const [state, setState] = useState(() => ({ source, keys: new Set<string>() }));
  const keys = useMemo(() => state.source === source ? state.keys : new Set<string>(), [source, state]);
  if (state.source !== source) setState({ source, keys });
  const change = useCallback((items: string[], checked: boolean) => setState(prev => {
    const next = new Set(prev.source === source ? prev.keys : []);
    for (const item of items) {
      if (checked) next.add(item);
      else next.delete(item);
    }
    return { source, keys: next };
  }), [source]);
  const clear = useCallback(() => setState({ source, keys: new Set() }), [source]);
  return useMemo(() => ({ keys, change, clear }), [keys, change, clear]);
}
export type ExportSelection = ReturnType<typeof useExportSelection>;

export function ExportCheck({ selection, items, label, group }: {
  selection: ExportSelection; items: string[]; label: string; group?: boolean;
}) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const count = items.filter(id => selection.keys.has(id)).length;
  const title = group ? label : t("selectExport", { name: label });
  return <input type="checkbox" aria-label={title} title={title}
    className={cn("size-3.5 shrink-0 cursor-pointer accent-primary", !group && "ml-1")}
    checked={!!items.length && count === items.length} disabled={!items.length}
    ref={node => { if (node) node.indeterminate = count > 0 && count < items.length; }}
    onChange={e => selection.change(items, e.target.checked)} />;
}
