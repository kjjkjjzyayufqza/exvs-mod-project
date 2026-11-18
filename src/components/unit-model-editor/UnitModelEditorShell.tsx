import type { ComponentProps, ReactNode } from "react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";

type PanelGroupProps = ComponentProps<typeof ResizablePanelGroup>;

export interface UnitModelEditorShellProps {
  type: "exvs2" | "gvs";
  toolbar: ReactNode;
  hierarchy: ReactNode;
  viewport: ReactNode;
  properties: ReactNode;
  defaultLayout?: PanelGroupProps["defaultLayout"];
  onLayoutChanged?: PanelGroupProps["onLayoutChanged"];
}

/** One editor composition; resource adapters own each game's binary format. */
export function UnitModelEditorShell({ type, toolbar, hierarchy, viewport, properties, defaultLayout, onLayoutChanged }: UnitModelEditorShellProps) {
  const prefix = type === "exvs2" ? "unit-model" : "gvs-unit-model";
  return <div data-unit-model-type={type} className="flex h-full min-h-0 min-w-0 flex-1 flex-col">
    {toolbar}
    <ResizablePanelGroup id={`${prefix}-edit-layout`} orientation="horizontal" className="flex min-h-0 min-w-0 flex-1"
      defaultLayout={defaultLayout} onLayoutChanged={onLayoutChanged} resizeTargetMinimumSize={{ fine: 16, coarse: 24 }}>
      <ResizablePanel id={`${prefix}-hierarchy`} defaultSize="20%" minSize="10%" maxSize="50%" className="min-w-0">
        {hierarchy}
      </ResizablePanel>
      <ResizableHandle withHandle className="relative z-30 w-1.5 shrink-0 bg-border/20 hover:bg-primary/25" />
      <ResizablePanel id={`${prefix}-viewport`} defaultSize="60%" minSize="35%" maxSize="80%" className="relative z-0 min-w-0">
        <div className="relative h-full min-h-0 min-w-0 overflow-hidden bg-muted/20">{viewport}</div>
      </ResizablePanel>
      <ResizableHandle withHandle className="relative z-30 w-1.5 shrink-0 bg-border/20 hover:bg-primary/25" />
      <ResizablePanel id={`${prefix}-properties`} defaultSize="20%" minSize="10%" maxSize="50%" className="relative z-20 min-w-0 overflow-hidden">
        {properties}
      </ResizablePanel>
    </ResizablePanelGroup>
  </div>;
}
