import { ArrowLeftRight, CopyPlus, Images, Package } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { formatDplid, guiPackDisplayName, guiPackMismatch, guiPackTypeLabel } from "@/services/guiPacks/guiPackModel";
import type { GuiPackSource, GuiPackStatus } from "@/services/guiPacks/guiPackTypes";
import { GuiPackPreviewThumb } from "../character-list/GuiPackPreviewThumb";
import { guiPackThumbDecodeSize } from "./guiPackThumbSettings";

const SOURCE_BADGE_CLASS: Record<GuiPackSource, string> = {
  empty: "border-border text-muted-foreground",
  workspace: "border-emerald-600/40 text-emerald-700 dark:text-emerald-400",
  obMod: "border-sky-600/40 text-sky-700 dark:text-sky-400",
  dplcache: "border-border text-muted-foreground",
  missing: "border-destructive/50 text-destructive",
};

export function GuiPackSourceBadge({ status }: { status: GuiPackStatus | undefined }) {
  const { t } = useTranslation("test-gui-packs");
  if (!status) {
    return <span className="text-[10px] text-muted-foreground">{t("source.resolving")}</span>;
  }
  return (
    <Badge variant="outline" className={cn("px-1 py-0 text-[10px]", SOURCE_BADGE_CLASS[status.source])}>
      {t(`source.${status.source}`)}
      {status.typeField !== null ? ` · ${t(`type.${guiPackTypeLabel(status.typeField)}`)}` : null}
    </Badge>
  );
}

type GuiPackCellProps = {
  dplid: number;
  status: GuiPackStatus | undefined;
  requiredType: number;
  allowZero: boolean;
  changed: boolean;
  /** Thumbnail edge in px (`guiPackThumbSize` setting). */
  thumbSize: number;
  /** Repoint and clone are off (read-only row or unsaved-state guard). */
  editDisabled?: boolean;
  onRepoint: () => void;
  onClone: () => void;
  onOpenTextures: () => void;
  /** Present only when this cell's pack is extracted and can be packed alone. */
  onRepack?: () => void;
};

export function GuiPackCell({
  dplid,
  status,
  requiredType,
  allowZero,
  changed,
  thumbSize,
  editDisabled = false,
  onRepoint,
  onClone,
  onOpenTextures,
  onRepack,
}: GuiPackCellProps) {
  const { t } = useTranslation("test-gui-packs");
  const isEmpty = dplid === 0;
  const name = isEmpty ? t("cell.noPack") : guiPackDisplayName(dplid, status);
  const mismatch = status ? guiPackMismatch(status, requiredType, allowZero) : null;
  const hasNoFiles = status?.fileCount === 0;

  return (
    <div
      className={cn(
        "flex min-w-0 items-center gap-2 rounded-md border border-transparent px-1 py-0.5",
        changed && "border-amber-500/60 bg-amber-500/5",
      )}
    >
      <div className="shrink-0" style={{ width: thumbSize, height: thumbSize }}>
        <GuiPackPreviewThumb
          nutexbPath={status?.previewNutexbPath ?? null}
          alt={name}
          className="h-full w-full"
          maxDimension={guiPackThumbDecodeSize(thumbSize)}
        />
      </div>
      <div className="min-w-0 flex-1">
        <div className="truncate text-xs font-medium" title={name} data-i18n-ignore="">
          {name}
        </div>
        <div className="flex min-w-0 items-center gap-1.5">
          <span className="font-mono text-[10px] text-muted-foreground" data-i18n-ignore="">
            {formatDplid(dplid)}
          </span>
          <GuiPackSourceBadge status={status} />
        </div>
        {mismatch ? (
          <div className="truncate text-[10px] text-destructive">
            {t(`mismatch.${mismatch}`, { type: requiredType })}
          </div>
        ) : null}
        {hasNoFiles ? (
          <div className="truncate text-[10px] text-amber-700 dark:text-amber-400">{t("cell.noFiles")}</div>
        ) : null}
      </div>
      <div className="flex shrink-0 items-center gap-0.5">
        <Button
          size="icon"
          variant="ghost"
          className="h-7 w-7"
          title={t("cell.repoint")}
          aria-label={t("cell.repoint")}
          disabled={editDisabled}
          onClick={onRepoint}
        >
          <ArrowLeftRight className="h-3.5 w-3.5" />
        </Button>
        <Button
          size="icon"
          variant="ghost"
          className="h-7 w-7"
          title={t("cell.clone")}
          aria-label={t("cell.clone")}
          disabled={editDisabled || isEmpty || status?.source === "missing"}
          onClick={onClone}
        >
          <CopyPlus className="h-3.5 w-3.5" />
        </Button>
        <Button
          size="icon"
          variant="ghost"
          className="h-7 w-7"
          title={hasNoFiles ? t("cell.noFiles") : t("cell.textures")}
          aria-label={t("cell.textures")}
          disabled={isEmpty || hasNoFiles || status?.source === "missing"}
          onClick={onOpenTextures}
        >
          <Images className="h-3.5 w-3.5" />
        </Button>
        {onRepack ? (
          <Button
            size="icon"
            variant="ghost"
            className="h-7 w-7"
            title={t("cell.repack")}
            aria-label={t("cell.repack")}
            onClick={onRepack}
          >
            <Package className="h-3.5 w-3.5" />
          </Button>
        ) : null}
      </div>
    </div>
  );
}
