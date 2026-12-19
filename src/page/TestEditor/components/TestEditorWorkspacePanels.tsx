import { memo, type ReactNode } from "react";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";

type Props = {
  filesVisible?: boolean;
  left: ReactNode;
  center: ReactNode;
};

/**
 * Horizontal split for the file tree and the main editor.
 * Kept as a separate memoized shell so layout structure is isolated from session modal state.
 */
export const TestEditorWorkspacePanels = memo(function TestEditorWorkspacePanels({ left, center, filesVisible }: Props) {
  const showFiles = filesVisible ?? true;
  return (
    <ResizablePanelGroup
      orientation="horizontal"
      className="h-full min-h-0 rounded-lg border bg-card shadow-sm"
    >
      {showFiles && <ResizablePanel id="workspace-files" defaultSize={filesVisible == null ? "22%" : "18%"}
        minSize={filesVisible == null ? "15%" : "170px"} maxSize={filesVisible == null ? undefined : "50%"}>
        <div className="h-full">{left}</div>
      </ResizablePanel>}

      {showFiles && <ResizableHandle withHandle className="w-1 bg-border hover:bg-primary/20 transition-colors" />}

      <ResizablePanel id="workspace-editors" defaultSize={filesVisible == null ? "78%" : undefined} minSize="40%">
        <div className="h-full min-h-0 min-w-0 overflow-hidden bg-muted/30">{center}</div>
      </ResizablePanel>
    </ResizablePanelGroup>
  );
});

TestEditorWorkspacePanels.displayName = "TestEditorWorkspacePanels";
