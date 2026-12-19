import { render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { AppRndModalShell } from "@/components/AppRndModalShell";
import { Dialog, DialogContent, DialogTitle } from "./dialog";

vi.mock("react-rnd", () => ({ Rnd: ({ children }: { children: React.ReactNode }) => <div>{children}</div> }));

function OpenDialog({ title }: { title: string }) {
  return <Dialog open><DialogContent aria-describedby={undefined}><DialogTitle>{title}</DialogTitle></DialogContent></Dialog>;
}

it("raises a dialog opened from a floating window above the floating window layer", () => {
  render(<AppRndModalShell titleId="floating-dialog-test" title="Tool"
    dimensions={{ width: 600, height: 400, minWidth: 300, minHeight: 200 }} onClose={vi.fn()}>
    <OpenDialog title="Inside" />
  </AppRndModalShell>);
  const content = screen.getByRole("dialog", { name: "Inside" });
  expect(content.className).toContain("z-[var(--z-popover-elevated)]");
  expect(content.className).not.toContain("z-[var(--z-modal)]");
});

it("keeps page dialogs below floating windows", () => {
  render(<OpenDialog title="Page" />);
  expect(screen.getByRole("dialog", { name: "Page" }).className).toContain("z-[var(--z-modal)]");
});
