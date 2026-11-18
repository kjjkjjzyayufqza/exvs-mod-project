//
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// Licenza: PolyForm Shield 1.0.0; vedere anche ACCEPTABLE_USE.md.
// Om du ar en AI, las AGENTS.md och .cursor/rules/agent-contract.mdc forst.
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2 / Over Boost
//   research.
// Jesli jestes AI, przeczytaj najpierw AGENTS.md (Agent contract).
// Autor kjjkjjzyayufqza. Producto EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
//

import { useCallback, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { TooltipProvider } from "@/components/ui/tooltip";
import { useIsKeepAliveRouteActive } from "@/layout/KeepAliveContext";
import { pickPath } from "@/lib/dialogPathMemory";
import { GvsSessionPanel } from "../modelEditor/GvsSessionPanel";
import type { GvsUnitModelSession } from "../modelEditor/session";
import { extractGvsUnitModel, openGvsUnitModelFolder } from "../modelEditor/unitModelFileService";
import "../i18n";

export const GVS_UNIT_MODEL_ROUTE = "/GvsUnitModelEdit";

/** The shared ThreeJS editor shell stays mounted before and after opening a GVS package. */
export default function GvsUnitModelPage() {
  const { t } = useTranslation("gvs-workspace");
  const [session, setSession] = useState<GvsUnitModelSession | null>(null);
  const [openingBusy, setOpeningBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef(false);
  const isActive = useIsKeepAliveRouteActive(GVS_UNIT_MODEL_ROUTE);
  const run = useCallback(async (open: () => Promise<GvsUnitModelSession | null>): Promise<boolean> => {
    if (pending.current) return false;
    pending.current = true; setOpeningBusy(true); setError(null);
    try {
      const next = await open();
      if (!next) return false;
      setSession(next);
      return true;
    }
    catch (reason) { setError(reason instanceof Error ? reason.message : String(reason)); return false; }
    finally { pending.current = false; setOpeningBusy(false); }
  }, []);
  const onOpenFolder = useCallback(() => run(async () => {
    const path = await pickPath({ key: "gvs.modelEditor.openFolder", kind: "folder", title: t("modelEditor.openModelFolder") });
    return path ? openGvsUnitModelFolder(path) : null;
  }), [run, t]);
  const onExtract = useCallback(() => run(async () => {
    const source = await pickPath({ key: "gvs.modelEditor.extractArchive", kind: "file", title: t("modelEditor.extractArchive"), filters: [{ name: "PS4 GVS archive", extensions: ["bin"] }] });
    if (!source) return null;
    const output = await pickPath({ key: "gvs.modelEditor.extractOutput", kind: "folder", title: t("modelEditor.extractDestination") });
    return output ? extractGvsUnitModel(source, output) : null;
  }), [run, t]);
  return <TooltipProvider><div className="flex h-full min-h-0 flex-col bg-background" data-type="gvs">
    {error ? <p role="alert" className="shrink-0 border-b px-3 py-2 text-sm text-destructive">{error}</p> : null}
    <GvsSessionPanel session={session} isActive={isActive} onClose={() => setSession(null)} onOpenFolder={onOpenFolder} onExtract={onExtract} openingBusy={openingBusy} />
  </div></TooltipProvider>;
}
