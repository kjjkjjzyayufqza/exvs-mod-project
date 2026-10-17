import { useDeferredValue, useMemo, useState } from "react";
import { ArrowLeftRight } from "lucide-react";
import { useTranslation } from "react-i18next";

import { AppRndModalShell } from "@/components/AppRndModalShell";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { formatDplid, guiPackDisplayName, guiPackMismatch } from "@/services/guiPacks/guiPackModel";
import type { GuiPackContext } from "@/services/guiPacks/guiPackTypes";
import { GuiPackCandidateList } from "./GuiPackCandidateList";
import { GuiPackSourceBadge } from "./GuiPackCell";
import { GuiPackThumbSizeControl } from "./GuiPackViewParts";
import { filterGuiPackCandidates, withTypedPackId } from "./guiPackViewModel";
import { useGuiPackCandidates } from "./useGuiPackCandidates";
import { useGuiPackStatuses } from "./useGuiPackStatuses";

const PICKER_DIMENSIONS = { width: 680, height: 620, minWidth: 480, minHeight: 420 };

type GuiPackPickerDialogProps = {
  title: string;
  requiredType: number;
  allowZero: boolean;
  currentDplid: number;
  context: GuiPackContext;
  /** Thumbnail file indexes of the column's table (see `GUI_TABLE_PREVIEW_FILE_INDEXES`). */
  previewFileIndexes?: readonly number[];
  onClose: () => void;
  onPick: (dplid: number) => void;
};

export function GuiPackPickerDialog({
  title,
  requiredType,
  allowZero,
  currentDplid,
  context,
  previewFileIndexes,
  onClose,
  onPick,
}: GuiPackPickerDialogProps) {
  const { t } = useTranslation("test-gui-packs");
  const [query, setQuery] = useState("");
  const [workspaceOnly, setWorkspaceOnly] = useState(false);
  const [selectedDplid, setSelectedDplid] = useState<number | null>(null);
  const deferredQuery = useDeferredValue(query);
  const { candidates, error, isLoading } = useGuiPackCandidates(context.workspaceRoot);

  const filtered = useMemo(
    () =>
      withTypedPackId(
        filterGuiPackCandidates(candidates, deferredQuery, workspaceOnly),
        deferredQuery,
        (dplid) => guiPackDisplayName(dplid),
      ),
    [candidates, deferredQuery, workspaceOnly],
  );

  const { statuses } = useGuiPackStatuses(context, selectedDplid === null ? [] : [selectedDplid]);
  const selectedStatus = selectedDplid === null ? undefined : statuses.get(selectedDplid);
  const selectedMismatch = selectedStatus ? guiPackMismatch(selectedStatus, requiredType, allowZero) : null;
  const canUse =
    selectedDplid !== null && selectedDplid !== currentDplid && selectedStatus !== undefined && selectedMismatch === null;

  return (
    <AppRndModalShell
      titleId="gui-pack-picker-title"
      title={title}
      subtitle={t("picker.subtitle", { current: formatDplid(currentDplid), type: requiredType })}
      headerIcon={<ArrowLeftRight className="h-5 w-5 text-primary" />}
      dimensions={PICKER_DIMENSIONS}
      storageKey="app.rnd-size.gui-pack-picker"
      onClose={onClose}
      footer={
        <div className="flex w-full items-center justify-between gap-2 px-4 py-3">
          <div className="min-w-0 truncate text-xs text-muted-foreground">
            {selectedDplid === null ? (
              t("picker.noSelection")
            ) : (
              <span className="inline-flex items-center gap-1.5">
                <span className="font-mono" data-i18n-ignore="">
                  {formatDplid(selectedDplid)}
                </span>
                <GuiPackSourceBadge status={selectedStatus} />
                {selectedMismatch ? (
                  <span className="text-destructive">
                    {t(`mismatch.${selectedMismatch}`, { type: requiredType })}
                  </span>
                ) : null}
              </span>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-2">
            {allowZero ? (
              <Button
                size="sm"
                variant="outline"
                disabled={currentDplid === 0}
                onClick={() => onPick(0)}
              >
                {t("picker.clear")}
              </Button>
            ) : null}
            <Button size="sm" variant="outline" onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <Button size="sm" disabled={!canUse} onClick={() => selectedDplid !== null && onPick(selectedDplid)}>
              {t("picker.use")}
            </Button>
          </div>
        </div>
      }
    >
      <div className="flex min-h-0 flex-1 flex-col gap-3 p-4">
        <div className="flex flex-wrap items-center gap-3">
          <Input
            autoFocus
            value={query}
            placeholder={t("picker.searchPlaceholder")}
            onChange={(event) => setQuery(event.target.value)}
            className="min-w-[14rem] flex-1"
          />
          <div className="flex items-center gap-2">
            <Checkbox
              id="gui-pack-picker-workspace-only"
              checked={workspaceOnly}
              onCheckedChange={(checked) => setWorkspaceOnly(checked === true)}
            />
            <Label htmlFor="gui-pack-picker-workspace-only" className="text-xs">
              {t("picker.workspaceOnly")}
            </Label>
          </div>
          <GuiPackThumbSizeControl />
        </div>
        {error ? <div className="text-xs text-destructive" data-i18n-ignore="">{error}</div> : null}
        <div className="text-xs text-muted-foreground">
          {isLoading ? t("picker.loading") : t("picker.count", { count: filtered.length })}
        </div>
        <GuiPackCandidateList
          candidates={filtered}
          context={context}
          selectedDplid={selectedDplid}
          requiredType={requiredType}
          previewFileIndexes={previewFileIndexes}
          onSelect={(candidate) => setSelectedDplid(candidate.dplid)}
          onActivate={(candidate, status) => {
            setSelectedDplid(candidate.dplid);
            const fits = status !== undefined && guiPackMismatch(status, requiredType, allowZero) === null;
            if (fits && candidate.dplid !== currentDplid) onPick(candidate.dplid);
          }}
          className="flex-1"
        />
      </div>
    </AppRndModalShell>
  );
}
