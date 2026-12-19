import { useEffect, useRef, type ReactNode } from "react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

const ACTION_WIDTHS = ["w-20", "w-24", "w-16", "w-24"] as const;
const ROW_TEXT_WIDTHS = ["w-3/5", "w-2/5", "w-1/2", "w-2/3"] as const;
const LIST_ROW_COUNT = 9;
const DETAIL_FIELD_COUNT = 8;

function SkeletonBar({ className }: { className?: string }) {
  return <div className={cn("workspace-skeleton-bar", className)} />;
}

/**
 * Polite status for screen readers. A live region reads changes only, so the
 * text is written after the empty region is on the page.
 */
function LoadingStatus({ label }: { label: string }) {
  const statusRef = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    const status = statusRef.current;
    if (!status) return;
    status.textContent = label;
    return () => {
      status.textContent = "";
    };
  }, [label]);
  return <p ref={statusRef} role="status" className="sr-only" />;
}

/** Rows shaped like list entries (icon, name, detail line). */
function SkeletonRows({ rows }: { rows: number }) {
  return (
    <>
      {Array.from({ length: rows }, (_, index) => (
        <div key={index} className="flex items-center gap-2.5">
          <SkeletonBar className="size-7 shrink-0" />
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            <SkeletonBar className={cn("h-3", ROW_TEXT_WIDTHS[index % ROW_TEXT_WIDTHS.length])} />
            <SkeletonBar className="h-2.5 w-1/4" />
          </div>
        </div>
      ))}
    </>
  );
}

type WorkspaceRowsSkeletonProps = {
  /** Announced to screen readers while the list loads. */
  label: string;
  rows?: number;
  className?: string;
};

/** Stands in for a list panel while its entries are read. */
export function WorkspaceRowsSkeleton({ label, rows = LIST_ROW_COUNT, className }: WorkspaceRowsSkeletonProps) {
  return (
    <div className={cn("flex min-h-0 flex-col", className)}>
      <LoadingStatus label={label} />
      <div className="workspace-skeleton workspace-skeleton-delayed flex flex-col gap-2.5 p-2" aria-hidden="true">
        <SkeletonRows rows={rows} />
      </div>
    </div>
  );
}

type WorkspacePaneSkeletonProps = {
  /** The editor's own title, drawn at once so the header does not move when the data arrives. */
  title: ReactNode;
  /** Class of the editor's title, when it differs from the default card title. */
  titleClassName?: string;
  /** Announced to screen readers while the file loads. */
  label: string;
};

/**
 * Stands in for a list / detail editor while its file is read: the same card
 * header, toolbar row and two-column body, so the layout does not shift.
 */
export function WorkspacePaneSkeleton({ title, titleClassName, label }: WorkspacePaneSkeletonProps) {
  return (
    <div className="h-full w-full">
      <LoadingStatus label={label} />
      <Card className="h-full flex flex-col border-none shadow-none rounded-none bg-transparent">
        <CardHeader className="p-0 pb-4">
          <div className="workspace-pane-header">
            <div className="workspace-pane-identity">
              <CardTitle className={titleClassName}>{title}</CardTitle>
              <div className="workspace-skeleton workspace-skeleton-delayed mt-2 flex flex-col gap-1.5" aria-hidden="true">
                <SkeletonBar className="h-3 w-3/5" />
                <SkeletonBar className="h-3 w-2/5" />
              </div>
            </div>
            <div className="workspace-pane-actions workspace-skeleton workspace-skeleton-delayed" aria-hidden="true">
              {ACTION_WIDTHS.map((width, index) => (
                <SkeletonBar key={index} className={cn("h-8", width)} />
              ))}
            </div>
          </div>
        </CardHeader>
        <CardContent className="workspace-dual-shell flex min-h-0 flex-1 flex-col overflow-hidden p-0" aria-hidden="true">
          <div className="workspace-dual workspace-skeleton workspace-skeleton-delayed min-h-0 flex-1">
            <div className="workspace-skeleton-list">
              <SkeletonBar className="mb-1 h-8 w-full" />
              <SkeletonRows rows={LIST_ROW_COUNT} />
            </div>
            <div className="workspace-skeleton-detail">
              {Array.from({ length: DETAIL_FIELD_COUNT }, (_, index) => (
                <div key={index} className="flex flex-col gap-1.5">
                  <SkeletonBar className="h-2.5 w-1/3" />
                  <SkeletonBar className="h-8 w-full" />
                </div>
              ))}
            </div>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

/**
 * Thin sweep along the top edge of a pane whose file is read again. The pane
 * keeps showing its current content; the parent must be `relative`.
 */
export function WorkspaceBusyBar({ isActive }: { isActive: boolean }) {
  return isActive ? <div className="workspace-busy-bar" aria-hidden="true" /> : null;
}
