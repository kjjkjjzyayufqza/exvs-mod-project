import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import { UnitModelToolbar } from "./UnitModelToolbar";
import { appI18n } from "@/i18n/i18n";

describe("UnitModelToolbar EXVS Common entry", () => {
  it("offers an independent Open / Extract EXVS Common action", async () => {
    const user = userEvent.setup();
    const onOpenExvsCommon = vi.fn();
    render(
      <TooltipProvider>
        <UnitModelToolbar
          folderName=""
          statusLabel="No folder"
          hasErrors={false}
          validationValid={false}
          isValidating={false}
          busy={null}
          canUseLoadedRoot={false}
          canOperateOnRoot={false}
          canExportModels={false}
          onOpenFolder={vi.fn()}
          onExtractFhm2d={vi.fn()}
          onOpenExvsCommon={onOpenExvsCommon}
          onUseLoadedRoot={vi.fn()}
          onValidate={vi.fn()}
          onRepack={vi.fn()}
          onCopyReviewPayload={vi.fn()}
          onExportModels={vi.fn()}
          showGrid={false}
          showAxes={false}
          wireframe={false}
          showStats={false}
          onToggleGrid={vi.fn()}
          onToggleAxes={vi.fn()}
          onToggleWireframe={vi.fn()}
          onToggleStats={vi.fn()}
          onResetCamera={vi.fn()}
        />
      </TooltipProvider>,
    );

    await user.click(screen.getByRole("button", { name: /file/i }));
    await user.click(await screen.findByText("Open / Extract EXVS Common"));
    expect(onOpenExvsCommon).toHaveBeenCalledOnce();
  });

  it("uses GVS archive actions in the same toolbar without EXVS2 format entries", async () => {
    await appI18n.changeLanguage("en-US");
    const user = userEvent.setup();
    const extract = vi.fn();
    render(<TooltipProvider><UnitModelToolbar type="gvs" folderName="" statusLabel="No folder" hasErrors={false} validationValid={false} isValidating={false} busy={null}
      canUseLoadedRoot={false} canOperateOnRoot={false} canExportModels={false} onOpenFolder={vi.fn()} onExtractFhm2d={extract}
      onUseLoadedRoot={vi.fn()} onValidate={vi.fn()} onRepack={vi.fn()} onCopyReviewPayload={vi.fn()} onExportModels={vi.fn()}
      showGrid showAxes wireframe={false} showStats={false} onToggleGrid={vi.fn()} onToggleAxes={vi.fn()} onToggleWireframe={vi.fn()} onToggleStats={vi.fn()} onResetCamera={vi.fn()} /></TooltipProvider>);
    await user.click(screen.getByRole("button", { name: /file/i }));
    expect(screen.queryByText("Open / Extract EXVS Common")).toBeNull();
    await user.click(screen.getByRole("menuitem", { name: "Extract PS4 .bin to folder" }));
    expect(extract).toHaveBeenCalledOnce();
    expect(screen.queryByText("Extract .fhm2d to folders")).toBeNull();
  });
});
