/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useState } from "react";

import { gvsApi } from "../api";
import type { GvsPackageView } from "../types";

export interface ArchiveViewState {
  view: GvsPackageView | null;
  error: string | null;
  missing: boolean;
  reload: () => void;
}

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/** `gvs_package_view` for one directory. `dir` null skips the call. */
export function useArchiveView(dir: string | null): ArchiveViewState {
  const [view, setView] = useState<GvsPackageView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [missing, setMissing] = useState(false);
  const [nonce, setNonce] = useState(0);

  useEffect(() => {
    if (!dir) {
      setView(null);
      setError(null);
      setMissing(false);
      return;
    }
    let cancelled = false;
    void gvsApi.packageView(dir).then(
      (next) => {
        if (cancelled) return;
        if (!next?.manifest?.root || !Array.isArray(next.members)) {
          setView(null);
          setMissing(true);
          setError(null);
          return;
        }
        setView(next);
        setMissing(false);
        setError(null);
      },
      (reason: unknown) => {
        if (cancelled) return;
        setView(null);
        setMissing(false);
        setError(errorText(reason));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [dir, nonce]);

  return { view, error, missing, reload: () => setNonce((value) => value + 1) };
}
