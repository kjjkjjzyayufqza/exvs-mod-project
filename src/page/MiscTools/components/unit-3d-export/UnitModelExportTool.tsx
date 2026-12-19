import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";
import { readTextFile } from "@tauri-apps/plugin-fs";
import { Box } from "lucide-react";
import { AppRndModalShell } from "@/components/AppRndModalShell";
import { Button } from "@/components/ui/button";
import { SsbhModelPreviewProvider, useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { SsbhModelPreviewViewport } from "@/components/ssbh-model-preview/SsbhModelPreviewViewport";
import { useNavigationGuard } from "@/layout/NavigationGuardContext";
import { useConfigStore } from "@/store/configStore";
import { useModelStudio } from "@/page/UnitModelEdit/workbench/useModelStudio";
import { inferUnitModelStructurePath } from "@/page/UnitModelEdit/utils/unitModelRepackService";
import { buildUnitModelStructureTree, collectModelGroupNames } from "@/page/UnitModelEdit/utils/unitModelStructureTree";
import { toolWindowDimensions } from "../toolWindowSize";


/**
 * Unit 3D export: preview a unit's unpacked model with its motion pack and linked parts, then export
 * models, textures and motions as FBX (standard or FOLDER LAYOUT). Read-only toward the workspace.
 */
export function UnitModelExportTool() {
  const { t } = useTranslation("misc-tools-b");
  const [isOpen, setIsOpen] = useState(false);
  return <>
    <Button variant="outline" className="w-full" onClick={() => setIsOpen(true)}>{t("unitExport.open")}</Button>
    {isOpen && <UnitModelExportWindow onClose={() => setIsOpen(false)} />}
  </>;
}

function UnitModelExportWindow({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation("misc-tools-b");
  const [root, setRoot] = useState<string | null>(null);
  const renderStyle = useConfigStore(state => state.unitModelPreviewRenderStyle);
  const dimensions = useMemo(() => toolWindowDimensions(1040, 600), []);
  return <AppRndModalShell titleId="misc-tools-unit-export-title" title={t("unitExport.title")} subtitle={t("unitExport.subtitle")}
    headerIcon={<Box className="h-5 w-5" />} dimensions={dimensions} onClose={onClose}>
    <SsbhModelPreviewProvider workspaceRoot={root} defaultLightingPreset="softCharacter" defaultPreviewRenderStyle={renderStyle}>
      <UnitModelExportBody root={root} onRoot={setRoot} />
    </SsbhModelPreviewProvider>
  </AppRndModalShell>;
}

function useStructure(root: string | null) {
  const structurePath = root ? inferUnitModelStructurePath(root) : null;
  const [structure, setStructure] = useState<{ path: string; json: unknown; error?: string }>();
  useEffect(() => {
    if (!structurePath) { setStructure(undefined); return; }
    let live = true;
    void readTextFile(structurePath).then(raw => {
      if (live) setStructure({ path: structurePath, json: JSON.parse(raw.replace(/^\uFEFF/, "")) });
    }).catch(error => {
      if (live) setStructure({ path: structurePath, json: null, error: String(error) });
    });
    return () => { live = false; };
  }, [structurePath]);
  const current = structure?.path === structurePath ? structure : undefined;
  const names = useMemo(() => current?.json ? collectModelGroupNames(buildUnitModelStructureTree(current.json).root) : [],
    [current]);
  return { structurePath, structureJson: current?.json ?? null, structureModelNames: names, error: current?.error };
}

function UnitModelExportBody({ root, onRoot }: { root: string | null; onRoot: (root: string) => void }) {
  const p = useSsbhModelPreview();
  const navigate = useNavigate();
  const { requestNavigation } = useNavigationGuard();
  const { structurePath, structureJson, structureModelNames, error } = useStructure(root);
  const load = useCallback(async (folder: string) => {
    onRoot(folder);
    await p.loadModelAt(folder);
    p.requestCameraFit();
  }, [onRoot, p.loadModelAt, p.requestCameraFit]);
  const studio = useModelStudio({ structureJson, structurePath, structureModelNames, root, load,
    onWorkspace: () => requestNavigation(() => navigate("/")) });
  return <div className="flex min-h-0 flex-1 flex-col">
    <div className="flex shrink-0 items-center gap-2 border-b px-3 py-2 text-sm">
      <span className="min-w-0 truncate font-medium" title={root ?? undefined}>
        {studio.unit ? <>{studio.unit.name} <span className="ml-1 font-mono text-xs text-muted-foreground">{studio.unit.id}</span></> :
          root?.split(/[\\/]/).at(-1)}
      </span>
      {error && <span role="alert" className="min-w-0 truncate text-xs text-destructive" title={error}>{error}</span>}
    </div>
    <div className="grid min-h-0 flex-1 grid-cols-[260px_minmax(0,1fr)_320px]">
      <div className="min-h-0 overflow-hidden border-r">{studio.units}</div>
      <div className="relative min-h-0">
        <SsbhModelPreviewViewport embedded hostModelAttachments={studio.linked.attachments}
          hostHiddenPreviewInstanceIds={studio.linked.hidden} />
      </div>
      <div className="min-h-0 overflow-hidden border-l">{studio.unitMotions}</div>
    </div>
    {studio.dialog}
  </div>;
}
