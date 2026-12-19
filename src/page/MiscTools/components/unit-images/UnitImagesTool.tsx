import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";
import { Download, Images } from "lucide-react";
import { AppRndModalShell } from "@/components/AppRndModalShell";
import { Button } from "@/components/ui/button";
import { useNavigationGuard } from "@/layout/NavigationGuardContext";
import { UnitLibraryPanel } from "@/page/UnitModelEdit/workbench/UnitLibraryPanel";
import { useLibrary } from "@/page/UnitModelEdit/workbench/useUnitLibrary";
import { useStudioPaths } from "@/page/UnitModelEdit/workbench/StudioPaths";
import { useImageBrowser } from "./ImageBrowser";
import { ImageExportDialog } from "./ImageExportDialog";
import { toolWindowDimensions } from "../toolWindowSize";


/** Browses and exports a unit's GUI pictures and weapon icons from the unpacked workspace. */
export function UnitImagesTool() {
  const { t } = useTranslation("misc-tools-b");
  const [isOpen, setIsOpen] = useState(false);
  return <>
    <Button variant="outline" className="w-full" onClick={() => setIsOpen(true)}>{t("unitImages.open")}</Button>
    {isOpen && <UnitImagesWindow onClose={() => setIsOpen(false)} />}
  </>;
}

function UnitImagesWindow({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation("misc-tools-b");
  const { t: s } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const navigate = useNavigate();
  const { requestNavigation } = useNavigationGuard();
  const data = useLibrary(true);
  const [unitId, setUnitId] = useState<number>();
  const unit = data.library?.units.find(u => u.id === unitId);
  const pictures = useImageBrowser(true, null, data.library, unit);
  const paths = useStudioPaths(data.loading);
  const [exporting, setExporting] = useState(false);
  const count = pictures.selected.length;
  const dimensions = useMemo(() => toolWindowDimensions(920, 560), []);
  return <AppRndModalShell titleId="misc-tools-unit-images-title" title={t("unitImages.title")} subtitle={t("unitImages.subtitle")}
    headerIcon={<Images className="h-5 w-5" />} dimensions={dimensions} closeDisabled={exporting} onClose={onClose}>
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-2 border-b px-3 py-2">
        <div className="min-w-0 flex-1 truncate text-sm font-medium" title={unit?.name}>
          {unit && <>{unit.name} <span className="ml-1 font-mono text-xs text-muted-foreground">{unit.id}</span></>}
        </div>
        {paths.button}
        <Button size="sm" variant={count ? "default" : "outline"} disabled={!count} onClick={() => setExporting(true)}>
          <Download />{s("exportSelected")} · {count}
        </Button>
      </div>
      {paths.guide}
      <div className="grid min-h-0 flex-1 grid-cols-[260px_minmax(0,1fr)_300px]">
        <div className="min-h-0 overflow-hidden border-r">
          <UnitLibraryPanel library={data.library} loading={data.loading} problem={data.problem} refresh={data.refresh}
            selected={unit} onSelect={next => setUnitId(next.id)} blocked={false}
            onWorkspace={() => requestNavigation(() => navigate("/"))} />
        </div>
        <div className="min-h-0 overflow-hidden">{pictures.viewport}</div>
        <div className="min-h-0 overflow-hidden">{pictures.panel}</div>
      </div>
    </div>
    {paths.dialog}
    {exporting && <ImageExportDialog unit={unit} images={pictures.selected} defaultFolder={paths.output}
      source={data.library?.workspaceRoot ?? ""} close={() => setExporting(false)} />}
  </AppRndModalShell>;
}
