import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import { listFhm2dNameMappingEntries } from "@/utils/fhm2dNameMapping";
import type { WorkspaceGuiPack } from "../character-list/guiPackIndex";
import { mergeGuiPackCandidates } from "./guiPackViewModel";

/** Every `009gui` pack the workspace holds plus every named `009gui` pack of the name map. */
export function useGuiPackCandidates(workspaceRoot: string | null) {
  const [workspacePacks, setWorkspacePacks] = useState<WorkspaceGuiPack[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [isLoading, setIsLoading] = useState(false);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    if (!workspaceRoot) {
      setWorkspacePacks([]);
      return;
    }
    let cancelled = false;
    setIsLoading(true);
    setError(null);
    invoke<WorkspaceGuiPack[]>("list_workspace_gui_packs", { workspaceRoot })
      .then((packs) => {
        if (!cancelled) setWorkspacePacks(packs);
      })
      .catch((reason: unknown) => {
        if (cancelled) return;
        setWorkspacePacks([]);
        setError(reason instanceof Error ? reason.message : String(reason));
      })
      .finally(() => {
        if (!cancelled) setIsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [revision, workspaceRoot]);

  const candidates = useMemo(
    () => mergeGuiPackCandidates(workspacePacks, listFhm2dNameMappingEntries()),
    [workspacePacks],
  );
  const reload = useCallback(() => setRevision((value) => value + 1), []);

  return { candidates, workspacePacks, error, isLoading, reload };
}
