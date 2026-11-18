import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UnitModelEditorShell } from "./UnitModelEditorShell";

vi.mock("@/components/ui/resizable", () => ({
  ResizablePanelGroup: ({ children, id }: { children: React.ReactNode; id: string }) => <div data-testid={id}>{children}</div>,
  ResizablePanel: ({ children, id, defaultSize }: { children: React.ReactNode; id: string; defaultSize: string }) => <div data-testid={id} data-size={defaultSize}>{children}</div>,
  ResizableHandle: () => <hr />,
}));

describe("shared Unit Model Editor layout", () => {
  for (const type of ["exvs2", "gvs"] as const) {
    it(`uses the same immediate three-pane editor for ${type}`, () => {
      const prefix = type === "exvs2" ? "unit-model" : "gvs-unit-model";
      render(<UnitModelEditorShell type={type} toolbar={<nav>File tools</nav>} hierarchy={<div>Resources</div>} viewport={<canvas aria-label="Three.js viewport" />} properties={<div>Inspect and motion</div>} />);
      expect(screen.getByRole("navigation")).toHaveTextContent("File tools");
      expect(screen.getByLabelText("Three.js viewport")).toBeInTheDocument();
      expect(screen.getByTestId(`${prefix}-hierarchy`)).toHaveAttribute("data-size", "20%");
      expect(screen.getByTestId(`${prefix}-viewport`)).toHaveAttribute("data-size", "60%");
      expect(screen.getByTestId(`${prefix}-properties`)).toHaveAttribute("data-size", "20%");
    });
  }
});
