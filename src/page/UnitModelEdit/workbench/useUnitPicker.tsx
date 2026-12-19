import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { assetPlainName } from "@/page/TestEditor/components/character-id-table/assetName";
import { UnitLibraryPanel } from "./UnitLibraryPanel";
import { useUnitLibrary, type UnitLink } from "./useUnitLibrary";

type Options = {
  active: boolean; root: string | null; link?: UnitLink; load: (root: string) => Promise<void>;
  blocked: boolean; onWorkspace: () => void;
  /** Also resolve and read the unit's motion pack (the 3D export tool); the editor only opens the model. */
  motions: boolean;
};

/**
 * The workspace unit list: a click opens the unit's unpacked model folder through `load`.
 * A unit whose packs are not unpacked yet shows their plaintext names and an explicit Unpack action.
 */
export function useUnitPicker({ active, root, link, load, blocked, onWorkspace, motions }: Options) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const state = useUnitLibrary(active, root, link, load, blocked, { motions });
  const { loading, selection: pending } = state;
  const notice = pending && <div className="border-b bg-muted/40 p-3 text-xs leading-5">
    <span className="font-medium">{pending.unit.name}</span> · {t("missing")}
    {[pending.model, pending.motion].map(a => a && !a.workspacePack.existing && a.sourceExists &&
      <div key={a.fieldKey} className="font-mono text-muted-foreground">{t(a.fieldKey)} · {assetPlainName(a)}</div>)}
    <div className="mt-2 flex flex-wrap gap-1">
      <Button size="sm" disabled={blocked || loading} onClick={() => void state.select(pending.unit, true)}>{t("unpack")}</Button>
      <Button variant="ghost" size="sm" onClick={state.cancel}>{t("cancel")}</Button>
    </div>
  </div>;
  const panel = <UnitLibraryPanel library={state.library} loading={loading} problem={state.problem} refresh={state.refresh}
    selected={pending?.unit ?? state.loaded?.unit} onSelect={unit => void state.select(unit)}
    blocked={blocked} onWorkspace={onWorkspace} notice={notice} />;
  return { state, panel };
}
