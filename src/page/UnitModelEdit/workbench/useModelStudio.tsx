import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Download, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { Part } from "./parts";
import { useRecognition, type ModelSource } from "./useRecognition";
import { useLinkedPreview } from "./useLinkedPreview";
import { LinkPanel } from "./LinkPanel";
import type { UnitLink } from "./useUnitLibrary";
import { useUnitPicker } from "./useUnitPicker";
import { selectClass } from "./UnitLibraryPanel";
import { MotionBrowser } from "./MotionBrowser";
import { ExportDialog } from "./ExportDialog";
import { useExportSelection } from "./selection";
import { useStudioPaths } from "./StudioPaths";

type Props = ModelSource & {
  root: string | null; link?: UnitLink; load: (root: string) => Promise<void>; onWorkspace: () => void;
};

/**
 * Unit 3D export (MiscTools): pick a unit, play its motion pack with linked parts following the body,
 * and export models, textures and motions (standard or FOLDER LAYOUT). Must run inside its own
 * SsbhModelPreviewProvider; the panels are `units`, `unitMotions` and `dialog`, the viewport takes `linked`.
 */
export function useModelStudio({ structureJson, structurePath, structureModelNames, root, link, load, onWorkspace }: Props) {
  const p = useSsbhModelPreview();
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [dialog, setDialog] = useState<"all" | "selected">();
  const blocked = p.loading;
  const units = useUnitPicker({ active: true, root, link, load, blocked, onWorkspace, motions: true });
  const libraryState = units.state;
  const { loaded, loading, library } = libraryState;
  const paths = useStudioPaths(blocked || loading);
  const selection = useExportSelection(JSON.stringify([library?.workspaceRoot, root, loaded?.unit.id]));
  const source = useMemo(() => ({ structureJson, structurePath, structureModelNames }),
    [structureJson, structurePath, structureModelNames]);
  const { parts, forms, groups, scanning } = useRecognition(p.previewInstances, source, loaded?.unit.id, loaded?.clips);
  const [selected, setSelected] = useState("");
  const form = forms.find(f => f.id === selected) ?? forms[0];
  const body = form?.body;
  const chosen = parts.find(part => part.id === p.activePreviewInstanceId);
  const state = body ? p.motionStatesByInstanceId.get(body.id) : undefined;
  const linked = useLinkedPreview(form, parts, groups, state, p.modelAttachments, p.activePreviewInstanceId);
  const { hidden, attachments, update } = linked;
  useEffect(() => { setSelected(""); }, [root]);
  const currentBody = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (!body || p.loading) { currentBody.current = undefined; return; }
    if (currentBody.current === body.id && chosen) return;
    currentBody.current = body.id;
    if (chosen?.id !== body.id) p.setActivePreviewInstanceId(body.id);
  }, [body, chosen, p.loading, p.setActivePreviewInstanceId]);
  const selectPart = (part: Part, id?: string) => {
    if (chosen && chosen.id !== part.id) p.clearMotion();
    if (part.body) {
      const target = id ?? (part === body ? form?.id : forms.find(f => f.body === part)?.id);
      if (target) setSelected(target);
      currentBody.current = part.id;
    }
    if (hidden.has(part.id) && (!part.body || body === part)) update(part.id, { visible: true });
    if (chosen?.id !== part.id) p.setActivePreviewInstanceId(part.id);
  };
  const toggle = (id: string) => {
    const part = parts.find(p => p.id === id);
    if (part?.body && part !== body) selectPart(part);
    else update(id, { visible: hidden.has(id) });
  };
  const canExport = Boolean(root && parts.length && !loading && !blocked && !p.loadError);
  const count = selection.keys.size;
  return {
    unit: loaded?.unit,
    /** Host-side mounts and visibility for the viewport: linked parts follow the selected form's body. */
    linked: { attachments, hidden },
    units: units.panel,
    unitMotions: <div className="flex h-full min-h-0 flex-col">
      <div className="space-y-2 border-b px-3 py-2 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          {form && <select aria-label={t("form")} className={selectClass + " w-auto max-w-[60%]"} value={form.id} onChange={e => {
            const next = forms.find(f => f.id === e.target.value);
            if (next) selectPart(next.body, next.id);
          }}>{forms.map(f => <option key={f.id} value={f.id}>{t("form")} · {f.name}</option>)}</select>}
          <span className="min-w-0 truncate text-muted-foreground">
            {parts.length ? t("stats", { parts: parts.length, motions: loaded?.clips.length ?? 0 }) : t("pick")}
          </span>
        </div>
        {scanning ? <p role="status" className="text-muted-foreground">{t("scanning")}</p> :
          linked.failures.length ? <p role="alert" className="text-amber-600 dark:text-amber-400">{t("linkFailed")}</p> :
          linked.pending ? <p role="status" className="text-muted-foreground">{t("loading")}</p> :
          attachments.some(a => a.companion) && <p className="truncate text-muted-foreground">
            {t("response")} · {linked.rows.filter(r => r.active && r.companion).map(r => r.part.name).join(" / ")}
          </p>}
        <div className="flex flex-wrap items-center gap-1">
          {paths.button}
          <Button size="sm" variant={count ? "default" : "outline"} disabled={!count || !canExport || scanning}
            onClick={() => setDialog("selected")}>
            <Download />{t("exportSelected")} · {count}
          </Button>
          {count > 0 && <Button variant="ghost" size="icon" className="size-8" aria-label={t("clearSelection")}
            title={t("clearSelection")} onClick={selection.clear}><X /></Button>}
          <Button size="sm" variant="outline" disabled={!canExport || scanning} onClick={() => setDialog("all")}>
            {t("export")}
          </Button>
        </div>
      </div>
      {paths.guide}
      <MotionBrowser selection={selection} key={form?.id} parts={parts} active={chosen ?? body} groups={groups} hidden={hidden}
        onSelect={selectPart} toggle={toggle} panel={form && <LinkPanel form={form} preview={linked} />} />
    </div>,
    dialog: <>
      {paths.dialog}
      {dialog && <ExportDialog root={root ?? ""}
        assemblySource={form ? { form, choices: linked.choices, manual: p.modelAttachments } : undefined}
        defaultFolder={paths.output} state={libraryState} selection={dialog === "selected" ? selection.keys : undefined}
        parts={parts} groups={groups} close={() => setDialog(undefined)} />}
    </>,
  };
}
