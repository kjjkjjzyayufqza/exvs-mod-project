import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { resolveGuiPacks } from "@/services/guiPacks/guiPackApi";
import type { GuiPackContext, GuiPackStatus } from "@/services/guiPacks/guiPackTypes";

/** Scrolling changes the visible ids every frame; resolve once it settles. */
const RESOLVE_DELAY_MS = 120;

function requestKey(context: GuiPackContext | null, previewFileIndexes: readonly number[] | undefined): string {
  if (!context) return "";
  return [context.workspaceRoot, context.dplCachePath, context.obModPath ?? "", previewFileIndexes?.join(",") ?? ""].join(
    "|",
  );
}

/**
 * Pack status (source, type, workspace folder) of the given ids. Ids already
 * resolved are cached until `invalidate` drops them or the context changes.
 * `previewFileIndexes` picks the preview texture of workspace packs by file index.
 */
export function useGuiPackStatuses(
  context: GuiPackContext | null,
  dplids: readonly number[],
  previewFileIndexes?: readonly number[],
) {
  const [statuses, setStatuses] = useState<ReadonlyMap<number, GuiPackStatus>>(() => new Map());
  const [error, setError] = useState<string | null>(null);
  const [pendingCount, setPendingCount] = useState(0);
  const pendingRef = useRef(new Set<number>());
  const key = requestKey(context, previewFileIndexes);
  const keyRef = useRef(key);

  useEffect(() => {
    if (keyRef.current === key) return;
    keyRef.current = key;
    pendingRef.current = new Set();
    setStatuses(new Map());
    setError(null);
  }, [key]);

  // Callers pass a fresh array every render (visible virtual rows); key it by content.
  const requestedKey = [...new Set(dplids.map((id) => id >>> 0))].sort((a, b) => a - b).join(",");
  const requested = useMemo(
    () => (requestedKey ? requestedKey.split(",").map(Number) : []),
    [requestedKey],
  );

  useEffect(() => {
    if (!context) return;
    const missing = requested.filter((id) => !statuses.has(id) && !pendingRef.current.has(id));
    if (missing.length === 0) return;
    const requestKey = key;
    const timer = window.setTimeout(() => {
      const pending = pendingRef.current;
      missing.forEach((id) => pending.add(id));
      setPendingCount((count) => count + 1);
      resolveGuiPacks(missing, context, previewFileIndexes)
        .then((list) => {
          if (keyRef.current !== requestKey) return;
          setError(null);
          setStatuses((previous) => {
            const next = new Map(previous);
            for (const status of list) next.set(status.dplid >>> 0, status);
            return next;
          });
        })
        .catch((reason: unknown) => {
          if (keyRef.current !== requestKey) return;
          setError(reason instanceof Error ? reason.message : String(reason));
        })
        .finally(() => {
          missing.forEach((id) => pending.delete(id));
          setPendingCount((count) => count - 1);
        });
    }, RESOLVE_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [context, key, previewFileIndexes, requested, statuses]);

  /** Re-resolve these ids (after an extract or clone changed where they live). */
  const invalidate = useCallback((ids: readonly number[]) => {
    setStatuses((previous) => {
      const next = new Map(previous);
      ids.forEach((id) => next.delete(id >>> 0));
      return next;
    });
  }, []);

  const invalidateAll = useCallback(() => setStatuses(new Map()), []);

  return { statuses, error, isResolving: pendingCount > 0, invalidate, invalidateAll };
}
