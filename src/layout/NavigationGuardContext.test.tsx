import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { NavigationGuardProvider, useNavigationGuard, useNavigationGuardRegistration, type NavigationGuardCopy } from "./NavigationGuardContext";

const copy: NavigationGuardCopy = { title: "Unsaved GVS draft", description: "Keep the current draft?", stayLabel: "Stay here", discardLabel: "Discard draft" };
function Consumer({ active }: { active: boolean }) { useNavigationGuardRegistration(active ? copy : null); return null; }
function Navigate({ proceed }: { proceed: () => void }) { const { requestNavigation } = useNavigationGuard(); return <button onClick={() => requestNavigation(proceed)}>Navigate</button>; }
const blockedCopy = { ...copy, title: "GVS write in progress", discardDisabled: true };
function BlockingConsumer({ busy }: { busy: boolean }) { useNavigationGuardRegistration(busy ? blockedCopy : copy); return null; }

describe("kept-alive navigation guard ownership", () => {
  it("discards the active editor's draft before continuing a kept-alive navigation", async () => {
    const user = userEvent.setup(); const order: string[] = [];
    const draft = { ...copy, onDiscard: () => { order.push("discard"); } };
    function Draft() { useNavigationGuardRegistration(draft); return null; }
    render(<NavigationGuardProvider><Draft /><Navigate proceed={() => { order.push("navigate"); }} /></NavigationGuardProvider>);
    await user.click(screen.getByRole("button", { name: "Navigate" }));
    await user.click(screen.getByRole("button", { name: copy.discardLabel }));
    expect(order).toEqual(["discard", "navigate"]);
  });
  it("cannot discard an in-flight write even when a later dirty guard exists", async () => {
    const user = userEvent.setup(); const proceed = vi.fn();
    render(<NavigationGuardProvider><BlockingConsumer busy /><Consumer active /><Navigate proceed={proceed} /></NavigationGuardProvider>);
    await user.click(screen.getByRole("button", { name: "Navigate" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("GVS write in progress");
    expect(screen.getByRole("button", { name: copy.discardLabel })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: copy.discardLabel }));
    expect(proceed).not.toHaveBeenCalled();
  });
  it("refreshes a pending write guard when IO finishes and retains the pending navigation", async () => {
    const user = userEvent.setup(); const proceed = vi.fn();
    const app = (busy: boolean) => <NavigationGuardProvider><BlockingConsumer busy={busy} /><Navigate proceed={proceed} /></NavigationGuardProvider>;
    const { rerender } = render(app(true));
    await user.click(screen.getByRole("button", { name: "Navigate" }));
    expect(screen.getByRole("button", { name: copy.discardLabel })).toBeDisabled();
    rerender(app(false));
    expect(await screen.findByRole("alertdialog")).toHaveTextContent(copy.title);
    await user.click(screen.getByRole("button", { name: copy.discardLabel }));
    expect(proceed).toHaveBeenCalledOnce();
  });
  it("inactive registrations and their cleanup cannot clear another editor's guard", async () => {
    const user = userEvent.setup(); const proceed = vi.fn();
    const app = (inactiveMounted: boolean) => <NavigationGuardProvider><Consumer active />{inactiveMounted ? <Consumer active={false} /> : null}<Navigate proceed={proceed} /></NavigationGuardProvider>;
    const { rerender } = render(app(true));
    await user.click(screen.getByRole("button", { name: "Navigate" }));
    expect(proceed).not.toHaveBeenCalled();
    expect(await screen.findByRole("alertdialog")).toHaveTextContent(copy.title);
    await user.click(screen.getByRole("button", { name: copy.stayLabel }));
    rerender(app(false));
    await user.click(screen.getByRole("button", { name: "Navigate" }));
    expect(proceed).not.toHaveBeenCalled();
    expect(await screen.findByRole("alertdialog")).toHaveTextContent(copy.title);
    await user.click(screen.getByRole("button", { name: copy.discardLabel }));
    expect(proceed).toHaveBeenCalledOnce();
  });
});
