import { useDeferredValue, useMemo, useState } from "react";
import { RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { guiPackDisplayName } from "@/services/guiPacks/guiPackModel";
import type { WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import { useConfigStore } from "@/store/configStore";
import { GuiPackCandidateList } from "./GuiPackCandidateList";
import { GuiPackTexturesDialog } from "./GuiPackTexturesDialog";
import { GuiPackEmptyState, GuiPackThumbSizeControl } from "./GuiPackViewParts";
import { buildGuiPackContext, filterGuiPackCandidates, withTypedPackId } from "./guiPackViewModel";
import { useGuiPackCandidates } from "./useGuiPackCandidates";

type GuiImagesViewProps = {
  folderPath: string;
  isActive: boolean;
  onPackMutated?: (pack: WorkspacePackIdentity) => void;
  onRequestFhm2dRepack?: (pack: WorkspacePackIdentity) => void;
};

/** Every `009gui` pack by name or id; opens the texture editor of one pack. */
export default function GuiImagesView({ folderPath, isActive, onPackMutated, onRequestFhm2dRepack }: GuiImagesViewProps) {
  const { t } = useTranslation("test-gui-packs");
  const obDplCachePath = useConfigStore((state) => state.obDplCachePath);
  const obModPath = useConfigStore((state) => state.obModPath);
  const contextResult = useMemo(
    () => buildGuiPackContext(folderPath, obDplCachePath, obModPath),
    [folderPath, obDplCachePath, obModPath],
  );
  const context = contextResult.ok ? contextResult.context : null;
  const { candidates, error, isLoading, reload } = useGuiPackCandidates(folderPath || null);
  const [query, setQuery] = useState("");
  const [workspaceOnly, setWorkspaceOnly] = useState(false);
  const [openDplid, setOpenDplid] = useState<number | null>(null);
  // Remounting the list drops its cached pack statuses after an extract.
  const [listRevision, setListRevision] = useState(0);
  const deferredQuery = useDeferredValue(query);

  const filtered = useMemo(
    () =>
      withTypedPackId(
        filterGuiPackCandidates(candidates, deferredQuery, workspaceOnly),
        deferredQuery,
        (dplid) => guiPackDisplayName(dplid),
      ),
    [candidates, deferredQuery, workspaceOnly],
  );

  if (!isActive) {
    return <div className="h-full w-full" />;
  }

  return (
    <Card className="flex h-full flex-col rounded-none border-none bg-transparent shadow-none">
      <CardHeader className="p-0 pb-3">
        <div className="workspace-pane-header">
          <div className="workspace-pane-identity">
            <CardTitle>{t("images.title")}</CardTitle>
            <div className="mt-1 text-xs text-muted-foreground">
              {isLoading ? t("picker.loading") : t("picker.count", { count: filtered.length })}
            </div>
            {error ? <div className="mt-1 text-xs text-destructive" data-i18n-ignore="">{error}</div> : null}
          </div>
          <div className="workspace-pane-actions">
            <GuiPackThumbSizeControl />
            <Button size="sm" variant="outline" disabled={isLoading} onClick={reload}>
              <RefreshCw className="mr-1.5 h-4 w-4" />
              {t("common.reload")}
            </Button>
          </div>
        </div>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2 p-0">
        <p className="text-xs text-muted-foreground">{t("images.hint")}</p>
        <div className="flex flex-wrap items-center gap-3">
          <Input
            value={query}
            placeholder={t("picker.searchPlaceholder")}
            onChange={(event) => setQuery(event.target.value)}
            className="h-8 max-w-sm"
          />
          <div className="flex items-center gap-2">
            <Checkbox
              id="gui-images-workspace-only"
              checked={workspaceOnly}
              onCheckedChange={(checked) => setWorkspaceOnly(checked === true)}
            />
            <Label htmlFor="gui-images-workspace-only" className="text-xs">
              {t("picker.workspaceOnly")}
            </Label>
          </div>
        </div>
        {contextResult.ok ? (
          <GuiPackCandidateList
            key={listRevision}
            candidates={filtered}
            context={contextResult.context}
            selectedDplid={openDplid}
            onSelect={(candidate) => setOpenDplid(candidate.dplid)}
            className="flex-1"
          />
        ) : (
          <GuiPackEmptyState title={t("images.setupTitle")} body={t(`context.${contextResult.missing}`)} />
        )}
      </CardContent>
      {context && openDplid !== null ? (
        <GuiPackTexturesDialog
          dplid={openDplid}
          context={context}
          onClose={() => setOpenDplid(null)}
          onPackMutated={onPackMutated}
          onRequestFhm2dRepack={onRequestFhm2dRepack}
          onPackExtracted={() => {
            reload();
            setListRevision((value) => value + 1);
          }}
        />
      ) : null}
    </Card>
  );
}
