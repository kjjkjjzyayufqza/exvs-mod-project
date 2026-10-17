import { useEffect, useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useTranslation } from "react-i18next";

import { cn } from "@/lib/utils";
import { formatDplid, guiPackMismatch } from "@/services/guiPacks/guiPackModel";
import type { GuiPackContext, GuiPackStatus } from "@/services/guiPacks/guiPackTypes";
import { GuiPackPreviewThumb } from "../character-list/GuiPackPreviewThumb";
import { useConfigStore } from "@/store/configStore";
import { GuiPackSourceBadge } from "./GuiPackCell";
import { guiPackRowHeight, guiPackThumbDecodeSize } from "./guiPackThumbSettings";
import type { GuiPackCandidate } from "./guiPackViewModel";
import { useGuiPackStatuses } from "./useGuiPackStatuses";

type GuiPackCandidateListProps = {
  candidates: readonly GuiPackCandidate[];
  context: GuiPackContext;
  selectedDplid: number | null;
  /** When set, rows of another pack type show why they do not fit. */
  requiredType?: number;
  /** Thumbnail file indexes in order of preference (see `GUI_TABLE_PREVIEW_FILE_INDEXES`). */
  previewFileIndexes?: readonly number[];
  onSelect: (candidate: GuiPackCandidate) => void;
  /** Double-click: use the pack right away (its status is passed once resolved). */
  onActivate?: (candidate: GuiPackCandidate, status: GuiPackStatus | undefined) => void;
  className?: string;
};

/** Virtualized pack list; statuses resolve only for the rows on screen. */
export function GuiPackCandidateList({
  candidates,
  context,
  selectedDplid,
  requiredType,
  previewFileIndexes,
  onSelect,
  onActivate,
  className,
}: GuiPackCandidateListProps) {
  const { t } = useTranslation("test-gui-packs");
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const thumbSize = useConfigStore((state) => state.guiPackThumbSize);
  const rowHeight = guiPackRowHeight(thumbSize);
  const virtualizer = useVirtualizer({
    count: candidates.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 6,
  });
  useEffect(() => {
    virtualizer.measure();
  }, [rowHeight, virtualizer]);
  const virtualItems = virtualizer.getVirtualItems();
  const { statuses } = useGuiPackStatuses(
    context,
    virtualItems.map((item) => candidates[item.index].dplid),
    previewFileIndexes,
  );

  if (candidates.length === 0) {
    return (
      <div className={cn("flex items-center justify-center text-sm text-muted-foreground", className)}>
        {t("picker.noResults")}
      </div>
    );
  }

  return (
    <div ref={scrollRef} className={cn("min-h-0 overflow-y-auto rounded-md border", className)}>
      <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualItems.map((item) => {
          const candidate = candidates[item.index];
          const status = statuses.get(candidate.dplid);
          const mismatch =
            requiredType !== undefined && status ? guiPackMismatch(status, requiredType, false) : null;
          const isSelected = candidate.dplid === selectedDplid;
          const previewPath = previewFileIndexes
            ? (status?.previewNutexbPath ?? null)
            : (candidate.previewNutexbPath ?? status?.previewNutexbPath ?? null);
          return (
            <button
              key={candidate.dplid}
              type="button"
              className={cn(
                "absolute left-0 top-0 flex w-full items-center gap-2 border-b px-2 text-left transition-colors",
                "hover:bg-accent focus-visible:bg-accent focus-visible:outline-none",
                isSelected && "bg-primary/10 hover:bg-primary/15",
                mismatch && "opacity-60",
              )}
              style={{ height: item.size, transform: `translateY(${item.start}px)` }}
              aria-pressed={isSelected}
              onClick={() => onSelect(candidate)}
              onDoubleClick={onActivate ? () => onActivate(candidate, status) : undefined}
            >
              <div className="shrink-0" style={{ width: thumbSize, height: thumbSize }}>
                <GuiPackPreviewThumb
                  nutexbPath={previewPath}
                  alt={candidate.name}
                  className="h-full w-full"
                  maxDimension={guiPackThumbDecodeSize(thumbSize)}
                />
              </div>
              <div className="min-w-0 flex-1">
                <div className="truncate text-xs font-medium" data-i18n-ignore="">
                  {candidate.name}
                </div>
                <div className="flex min-w-0 items-center gap-1.5 text-[10px] text-muted-foreground">
                  <span className="shrink-0 font-mono" data-i18n-ignore="">
                    {formatDplid(candidate.dplid)}
                  </span>
                  <span className="min-w-0 truncate" data-i18n-ignore="">
                    {candidate.packagePath ?? ""}
                  </span>
                </div>
                {mismatch ? (
                  <div className="truncate text-[10px] text-destructive">
                    {t(`mismatch.${mismatch}`, { type: requiredType })}
                  </div>
                ) : null}
                {status?.fileCount === 0 ? (
                  <div className="truncate text-[10px] text-amber-700 dark:text-amber-400">{t("cell.noFiles")}</div>
                ) : null}
              </div>
              <GuiPackSourceBadge status={status} />
            </button>
          );
        })}
      </div>
    </div>
  );
}
