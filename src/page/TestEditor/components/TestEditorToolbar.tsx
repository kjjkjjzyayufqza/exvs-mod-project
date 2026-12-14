import { Loader2, RefreshCw, Package, Eraser, Settings2, PanelLeftClose, PanelLeftOpen, PackageCheck } from "lucide-react";
import { MotionWorkspaceTool } from "@/page/MiscTools/components/motion-workspace/MotionWorkspaceTool";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { FilePathInput } from "@/components/ui/filePathInput";

interface TestEditorToolbarProps {
  currentDir: string;
  folderStoreKey: string;
  isLoading: boolean;
  hasDirtyFolders: boolean;
  onPickFolder: (path: string) => void;
  onRefresh: () => void;
  onOpenWorkspaceLayout: () => void;
  onRepack: () => void;
  onClearDirty: () => void;
  filesVisible: boolean;
  toggleFiles: () => void;
  dirtyCount: number;
}

export function TestEditorToolbar({
  currentDir,
  folderStoreKey,
  isLoading,
  hasDirtyFolders,
  onPickFolder,
  onRefresh,
  onOpenWorkspaceLayout,
  onRepack,
  onClearDirty,
  filesVisible, toggleFiles, dirtyCount,
}: TestEditorToolbarProps) {
  const { t } = useTranslation("test-workspace");
  const { t: w } = useTranslation("ob-workspace");
  const ToggleIcon = filesVisible ? PanelLeftClose : PanelLeftOpen;
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 bg-background px-2 pt-1">
      <div className="flex min-w-0 flex-1 items-center gap-2 max-w-2xl">
        <Button size="icon" variant="outline" onClick={toggleFiles} aria-pressed={filesVisible}
          title={w(filesVisible ? "hideFiles" : "showFiles")} aria-label={w(filesVisible ? "hideFiles" : "showFiles")}>
          <ToggleIcon />
        </Button>
        <div className="relative min-w-0 flex-1">
          {isLoading ? (
            <Loader2 className="absolute left-2.5 top-1/2 h-4 w-4 -translate-y-1/2 animate-spin text-muted-foreground z-10" />
          ) : (
            <Package className="absolute left-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground z-10" />
          )}
          <FilePathInput
            storeKey={folderStoreKey}
            picker={{ kind: "folder", multiple: false }}
            onPickedValue={(picked) => {
              if (Array.isArray(picked)) return;
              onPickFolder(picked);
            }}
            disabled={isLoading}
            placeholder={t("toolbar.folderPlaceholder")}
            className="h-9 pl-9 text-sm w-full bg-muted/50 hover:bg-muted transition-colors"
          />
        </div>
        <Button
          variant="outline"
          size="icon"
          className="h-9 w-9 shrink-0"
          onClick={onRefresh}
          disabled={isLoading || !currentDir}
          title={t("toolbar.refresh")}
        >
          <RefreshCw className={`h-4 w-4 ${isLoading ? "animate-spin" : ""}`} />
        </Button>
        <Button
          variant="outline"
          size="icon"
          className="h-9 w-9 shrink-0"
          onClick={onOpenWorkspaceLayout}
          disabled={isLoading || !currentDir}
          title={t("toolbar.layout")}
          aria-label={t("toolbar.layout")}
        >
          <Settings2 className="h-4 w-4" />
        </Button>
      </div>

      <div className="ml-auto flex items-center gap-2">
        <span className="mr-2 hidden text-xs text-muted-foreground 2xl:inline">{dirtyCount ? w("status", { count: dirtyCount }) : w("clean")}</span>
        <MotionWorkspaceTool compact />
        <Button
          size="sm"
          disabled={!hasDirtyFolders || isLoading}
          onClick={onRepack}
          className="relative h-9 px-4 font-medium"
        >
          <PackageCheck />{t("toolbar.repackChanges")}
          {hasDirtyFolders && (
            <span className="ml-2 flex h-2 w-2 rounded-full bg-yellow-400 animate-pulse" />
          )}
        </Button>
        <Button
          variant="outline"
          size="icon"
          disabled={!hasDirtyFolders || isLoading}
          onClick={onClearDirty}
          className="h-9 w-9 shrink-0"
          title={t("toolbar.clearDirty")}
        >
          <Eraser className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
}
