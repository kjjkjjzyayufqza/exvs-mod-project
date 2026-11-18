import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { appI18n } from "@/i18n/i18n";
import { UnitModelPropertiesPanel } from "./UnitModelPropertiesPanel";

vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewPanel", () => ({ SsbhModelPreviewInspector: () => <div>Shared model inspector</div> }));
vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewMotionPanel", () => ({ SsbhModelPreviewMotionPanel: ({ motionImportPanel, motionEditPanel }: { motionImportPanel?: React.ReactNode; motionEditPanel?: React.ReactNode }) => <div>Shared motion controls{motionImportPanel}{motionEditPanel}</div> }));
vi.mock("@/components/ui/scroll-area", () => ({ ScrollArea: ({ children }: { children: React.ReactNode }) => <div>{children}</div> }));

const base = { unitRoot: null, structurePath: null, obModPath: "", validation: null, lastRepack: null, onValidate: vi.fn(), onOpenOutput: vi.fn(), isValidating: false };
beforeEach(async () => { await appI18n.changeLanguage("en-US"); });
describe("typed shared model properties", () => {
  it("keeps the shared Inspect/Motion chrome and replaces setup metadata for GVS", async () => {
    const user = userEvent.setup();
    render(<UnitModelPropertiesPanel {...base} formatAdapter={{ type: "gvs", details: <p>Opened GVS package</p>, validation: <p>Complete archive checks</p>, extraInspect: <p>Selected member</p>, motionImportPanel: <p>GVS scoped import</p>, motionEditPanel: <p>GVS scoped edit</p> }} />);
    expect(screen.getByText("Opened GVS package")).toBeInTheDocument();
    expect(screen.getByText("Complete archive checks")).toBeInTheDocument();
    expect(screen.getByText("Shared model inspector")).toBeInTheDocument();
    expect(screen.queryByText(/OB Mod/)).toBeNull();
    await user.click(screen.getByRole("tab", { name: "Motion" }));
    expect(screen.getByText("Shared motion controls")).toBeInTheDocument();
    expect(screen.getByText("GVS scoped import")).toBeInTheDocument();
  });
  it("retains EXVS2 metadata and shared inspector when no adapter is provided", () => {
    render(<UnitModelPropertiesPanel {...base} obModPath="E:/ob-mod" />);
    expect(screen.getByText("E:/ob-mod")).toBeInTheDocument();
    expect(screen.getByText("Shared model inspector")).toBeInTheDocument();
    expect(screen.queryByText("Opened GVS package")).toBeNull();
  });
});
