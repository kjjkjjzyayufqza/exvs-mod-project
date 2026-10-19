import { useMemo, type ReactNode } from "react";
import { Package, RefreshCw } from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";
import { Slider } from "@/components/ui/slider";
import { cn } from "@/lib/utils";
import type { GuiPackFolderPlan } from "@/services/guiPacks/guiPackTypes";
import { useConfigStore } from "@/store/configStore";
import type { CatalogPackToolbarLabels } from "../workspace-layout/CatalogPackToolbarButtons";
import {
  GUI_PACK_THUMB_SIZE_STEP,
  MAX_GUI_PACK_THUMB_SIZE,
  MIN_GUI_PACK_THUMB_SIZE,
} from "./guiPackThumbSettings";
import type { GuiPackContextResult } from "./guiPackViewModel";

export function useCatalogPackLabels(): CatalogPackToolbarLabels {
  const { t } = useTranslation("test-gui-packs");
  return useMemo(
    () => ({
      initPack: t("init.initPack"),
      initializing: t("init.initializing"),
      renameZeroBin: t("init.rename"),
      renaming: t("init.renaming"),
      setObDplcacheInit: t("init.setDplcache"),
      unpacked: t("init.unpacked"),
      alreadyNamed: t("init.alreadyNamed"),
      formatRenamed: (names: string) => t("init.renamed", { names }),
    }),
    [t],
  );
}

type GuiTableRepackButtonProps = {
  /** Unsaved edits or a read-only pack. `null` when this table can be packed. */
  blockedReason: string | null;
  busy?: boolean;
  onRepack: () => void;
};

/** Opens the single-pack repack dialog for the table this page is editing. */
export function GuiTableRepackButton({ blockedReason, busy = false, onRepack }: GuiTableRepackButtonProps) {
  const { t } = useTranslation("test-gui-packs");
  return (
    <Button
      size="sm"
      variant="outline"
      disabled={blockedReason !== null || busy}
      title={blockedReason ?? t("common.repackTableTitle")}
      onClick={onRepack}
    >
      <Package className="mr-1.5 h-4 w-4" />
      {t("common.repackTable")}
    </Button>
  );
}

/** Why pack lookups are off: no workspace or no OB dplcache folder. */
export function GuiPackContextNotice({ result }: { result: GuiPackContextResult }) {
  const { t } = useTranslation("test-gui-packs");
  if (result.ok) return null;
  return (
    <div className="mt-1 text-xs text-amber-700 dark:text-amber-400">{t(`context.${result.missing}`)}</div>
  );
}

/** Thumbnail size slider shared by every GUI pack list; applies while dragging, saved on release. */
export function GuiPackThumbSizeControl() {
  const { t } = useTranslation("test-gui-packs");
  const thumbSize = useConfigStore((state) => state.guiPackThumbSize);
  const setThumbSize = useConfigStore((state) => state.setGuiPackThumbSize);
  const apply = (persist: boolean) => (values: number[]) => {
    setThumbSize(values[0], persist).catch((reason: unknown) => {
      toast.error(reason instanceof Error ? reason.message : String(reason));
    });
  };
  return (
    <div className="flex items-center gap-2">
      <span className="text-xs text-muted-foreground">{t("common.thumbSize")}</span>
      <Slider
        className="w-28"
        min={MIN_GUI_PACK_THUMB_SIZE}
        max={MAX_GUI_PACK_THUMB_SIZE}
        step={GUI_PACK_THUMB_SIZE_STEP}
        value={[thumbSize]}
        aria-label={t("common.thumbSize")}
        onValueChange={apply(false)}
        onValueCommit={apply(true)}
      />
      <span className="w-12 text-right font-mono text-xs tabular-nums text-muted-foreground" data-i18n-ignore="">
        {thumbSize} px
      </span>
    </div>
  );
}

/** Where an extract or clone will land, or why it cannot. */
export function GuiPackFolderTarget({
  plan,
  error,
  isChecking,
}: {
  plan: GuiPackFolderPlan | null;
  error: string | null;
  isChecking: boolean;
}) {
  const { t } = useTranslation("test-gui-packs");
  if (error) {
    return (
      <p className="text-xs text-destructive" data-i18n-ignore="">
        {error}
      </p>
    );
  }
  if (!plan) {
    return isChecking ? <p className="text-xs text-muted-foreground">{t("folder.checking")}</p> : null;
  }
  return (
    <div className="space-y-1 text-xs">
      <div className="flex min-w-0 items-baseline gap-2">
        <span className="shrink-0 text-muted-foreground">{t("folder.target")}</span>
        <span className={cn("min-w-0 break-all font-mono", plan.exists && "text-destructive")} data-i18n-ignore="">
          {plan.relativePath}
        </span>
      </div>
      {plan.exists ? <p className="text-destructive">{t("folder.taken")}</p> : null}
    </div>
  );
}

/** Placeholder rows shaped like pack rows (thumbnail, two text lines) while data loads. */
export function GuiPackRowsSkeleton({ rows, className }: { rows: number; className?: string }) {
  const { t } = useTranslation("test-gui-packs");
  const thumbSize = useConfigStore((state) => state.guiPackThumbSize);
  return (
    <div className={cn("divide-y", className)} role="status" aria-label={t("common.loading")}>
      {Array.from({ length: rows }, (_, index) => (
        <div key={index} className="flex items-center gap-3 px-2 py-2">
          <Skeleton
            className="shrink-0 motion-reduce:animate-none"
            style={{ width: thumbSize, height: thumbSize }}
          />
          <div className="flex-1 space-y-1.5">
            <Skeleton className="h-3 w-2/5 motion-reduce:animate-none" />
            <Skeleton className="h-2.5 w-1/4 motion-reduce:animate-none" />
          </div>
          <Skeleton className="h-7 w-24 shrink-0 motion-reduce:animate-none" />
        </div>
      ))}
    </div>
  );
}

export type GuiTableNotReadyState =
  | { status: "idle" | "loading" }
  | { status: "error"; message: string; canInit: boolean };

/** A table view before its data is ready: loading rows, the Init call to action, or the read error. */
export function GuiTableNotReady({
  title,
  state,
  onReload,
  initAction,
  children,
}: {
  title: string;
  state: GuiTableNotReadyState;
  onReload: () => void;
  initAction: ReactNode;
  /** Controls that stay usable before the data loads (table selector). */
  children?: ReactNode;
}) {
  const { t } = useTranslation("test-gui-packs");
  const reloadButton = (
    <Button size="sm" variant="outline" onClick={onReload}>
      <RefreshCw className="mr-1.5 h-4 w-4" />
      {t("common.reload")}
    </Button>
  );
  const renderState = () => {
    if (state.status !== "error") return <GuiPackRowsSkeleton rows={8} />;
    if (state.canInit) {
      return (
        <GuiPackEmptyState
          title={t("common.notInitializedTitle")}
          body={state.message}
          action={
            <>
              {initAction}
              {reloadButton}
            </>
          }
        />
      );
    }
    return <GuiPackEmptyState tone="error" title={t("common.loadFailed")} body={state.message} action={reloadButton} />;
  };
  return (
    <Card className="h-full rounded-none border-none bg-transparent shadow-none">
      <CardHeader className="p-0 pb-4">
        <CardTitle>{title}</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3 p-0">
        {children}
        {renderState()}
      </CardContent>
    </Card>
  );
}

/** Centered message for a view or list with nothing to show, plus the action that fixes it. */
export function GuiPackEmptyState({
  title,
  body,
  action,
  tone = "neutral",
  className,
}: {
  title: string;
  body?: string;
  action?: ReactNode;
  tone?: "neutral" | "error";
  className?: string;
}) {
  return (
    <div
      className={cn(
        "flex flex-col items-start gap-2 rounded-md border border-dashed px-4 py-5",
        tone === "error" ? "border-destructive/40 bg-destructive/5" : "bg-muted/20",
        className,
      )}
    >
      <p className={cn("text-sm font-medium", tone === "error" && "text-destructive")} data-i18n-ignore="">
        {title}
      </p>
      {body ? (
        <p className="max-w-[65ch] text-xs text-muted-foreground" data-i18n-ignore="">
          {body}
        </p>
      ) : null}
      {action ? <div className="mt-1 flex flex-wrap items-center gap-2">{action}</div> : null}
    </div>
  );
}
