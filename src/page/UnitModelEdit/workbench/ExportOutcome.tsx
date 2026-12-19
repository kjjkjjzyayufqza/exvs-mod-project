import { useTranslation } from "react-i18next";
import { openPath } from "@tauri-apps/plugin-opener";
import { Button } from "@/components/ui/button";
import type { runExport } from "./exporter";

export type ExportResult = Awaited<ReturnType<typeof runExport>>;
export type ExportProgress = { done: number; total: number; file: string };

/** Progress, result and error lines shared by the model / motion export and the image export dialogs. */
export function ExportOutcome({ running, progress, result, error, onError }: {
  running: boolean; progress: ExportProgress; result?: ExportResult; error: string; onError: (message: string) => void;
}) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const reveal = (path: string) => void openPath(path).catch(e => onError(String(e)));
  return <>
    {running && <div className="space-y-1 text-xs" role="status"><progress className="w-full" value={progress.done} max={progress.total || 1} />
      <p className="truncate">{progress.done} / {progress.total} · {progress.file}</p></div>}
    {result && <div className="rounded-md bg-muted p-3 text-xs" role="status">
      {t(result.status)} · {result.count} {result.warnings.length > 0 && " · " + t("warnings") + " " + result.warnings.length}
      {result.reports ? <Button variant="link" size="sm" className="ml-3 h-auto p-0 text-xs"
        onClick={() => reveal(result.reports!)}>{t("report")}</Button> :
        result.status === "completed" && <Button variant="link" size="sm" className="ml-3 h-auto p-0 text-xs"
          onClick={() => reveal(result.root)}>{t("showFbxFolder")}</Button>}
      {result.preview && <Button variant="link" size="sm" className="ml-3 h-auto p-0 text-xs"
        onClick={() => reveal(result.root)}>{t("showPreview")}</Button>}
      {result.error && <p className="mt-2 break-all text-destructive">{t(result.error, { defaultValue: result.error })}</p>}
    </div>}
    {error && <div role="alert" className="break-all text-xs text-destructive">{error}</div>}
  </>;
}
