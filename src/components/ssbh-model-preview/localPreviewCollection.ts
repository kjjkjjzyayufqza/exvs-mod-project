import type { PreviewCollectionSnapshot, PreviewCollectionSourceItem } from "./fhm2dMemoryPreviewTypes";

/** Per-provider state; GVS must never mutate the EXVS2 memory collection. */
export function createLocalPreviewCollection() {
  let items: PreviewCollectionSourceItem[] = [];
  let active: string | null = null;
  let query = "";
  let viewRange: "all" | "single" = "all";
  let controlRange: "all" | "single" = "single";
  const hidden = new Set<string>();
  function snapshot(): PreviewCollectionSnapshot {
    const needle = query.trim().toLocaleLowerCase();
    const filtered = items.filter((item) => !needle || `${item.displayLabel} ${item.modlPath}`.toLocaleLowerCase().includes(needle));
    return {
      query, viewRange, controlRange, allVisible: hidden.size === 0, activeItemId: active,
      selectedItemIds: [], hiddenItemIds: [...hidden], totalCount: items.length, filteredCount: filtered.length,
      items: filtered.map((item) => ({ ...item, visible: !hidden.has(item.id), selected: false, active: item.id === active })),
    };
  }
  return {
    replace: async (next: PreviewCollectionSourceItem[]) => {
      items = [...next]; hidden.clear(); active = items[0]?.id ?? null; viewRange = "all"; query = "";
      return snapshot();
    },
    append: async (next: PreviewCollectionSourceItem[]) => {
      const known = new Set(items.map((item) => item.id));
      items = [...items, ...next.filter((item) => !known.has(item.id))];
      active ??= items[0]?.id ?? null;
      return snapshot();
    },
    query: async (next: string) => { query = next; return snapshot(); },
    view: async (next: "all" | "single") => { viewRange = next; return snapshot(); },
    control: async (next: "all" | "single") => { controlRange = next; return snapshot(); },
    active: async (id: string) => {
      if (!items.some((item) => item.id === id)) throw new Error(`Unknown preview model: ${id}`);
      active = id; return snapshot();
    },
    clearActive: async () => { active = null; return snapshot(); },
    visibility: async (id: string) => {
      if (hidden.has(id)) hidden.delete(id); else hidden.add(id);
      return snapshot();
    },
    allVisibility: async () => {
      if (hidden.size) hidden.clear(); else items.forEach((item) => hidden.add(item.id));
      return snapshot();
    },
    removeMissing: async (validIds: string[]) => {
      const valid = new Set(validIds);
      items = items.filter((item) => valid.has(item.id));
      for (const id of hidden) if (!valid.has(id)) hidden.delete(id);
      if (active && !valid.has(active)) active = items[0]?.id ?? null;
      return snapshot();
    },
  };
}
