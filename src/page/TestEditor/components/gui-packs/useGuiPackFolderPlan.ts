import { useEffect, useState } from "react";

import { planGuiPackFolder } from "@/services/guiPacks/guiPackApi";
import type { GuiPackFolderMode, GuiPackFolderPlan } from "@/services/guiPacks/guiPackTypes";

/** Typing a folder name changes the request on every key; ask once it settles. */
const PLAN_DELAY_MS = 200;

type FolderPlanState = {
  plan: GuiPackFolderPlan | null;
  error: string | null;
  isChecking: boolean;
};

/**
 * Target folder of an extract or clone, from the backend's own path rules.
 * Off (no plan) while the workspace, package path or name is empty.
 */
export function useGuiPackFolderPlan(
  workspaceRoot: string,
  packagePath: string,
  structureName: string,
  mode: GuiPackFolderMode,
): FolderPlanState {
  const [state, setState] = useState<FolderPlanState>({ plan: null, error: null, isChecking: false });
  const root = workspaceRoot.trim();
  const packagePathValue = packagePath.trim();
  const name = structureName.trim();

  useEffect(() => {
    if (!root || !packagePathValue || !name) {
      setState({ plan: null, error: null, isChecking: false });
      return;
    }
    let cancelled = false;
    setState((previous) => ({ ...previous, isChecking: true }));
    const timer = window.setTimeout(() => {
      planGuiPackFolder({ workspaceRoot: root, packagePath: packagePathValue, structureName: name, mode })
        .then((plan) => {
          if (!cancelled) setState({ plan, error: null, isChecking: false });
        })
        .catch((reason: unknown) => {
          if (cancelled) return;
          setState({ plan: null, error: reason instanceof Error ? reason.message : String(reason), isChecking: false });
        });
    }, PLAN_DELAY_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [mode, name, packagePathValue, root]);

  return state;
}
