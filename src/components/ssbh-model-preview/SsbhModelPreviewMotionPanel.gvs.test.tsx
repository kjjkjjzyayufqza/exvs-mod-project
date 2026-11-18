import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SsbhModelPreviewMotionPanel } from "./SsbhModelPreviewMotionPanel";

const state = vi.hoisted(() => ({
  assetType: "gvs", previewInstances: [], activePreviewInstanceId: null,
  motionStatesByInstanceId: new Map(), motionNuanmbPaths: [], motionSelectedNuanmbPath: null,
  motionManifest: null, motionClip: null, previewBusy: false,
}));
vi.mock("./SsbhModelPreviewContext", () => ({ useSsbhModelPreview: () => state }));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock("./components/MotionFbxImportPanel", () => ({ MotionFbxImportPanel: () => <div data-testid="generic-import" /> }));
vi.mock("./components/MotionClipOpsPanel", () => ({ MotionClipOpsPanel: () => <div data-testid="generic-edit" /> }));
vi.mock("./components/MotionFbxExportPanel", () => ({ MotionFbxExportPanel: () => <div /> }));
vi.mock("./components/MotionBatchExportPanel", () => ({ MotionBatchExportPanel: () => <div /> }));

describe("shared motion panel format isolation", () => {
  beforeEach(() => { state.assetType = "gvs"; });
  it("uses GVS scoped writers and never renders generic import or clip-write controls", () => {
    render(<SsbhModelPreviewMotionPanel motionImportPanel={<div data-testid="gvs-import" />} motionEditPanel={<div data-testid="gvs-edit" />} />);
    fireEvent.mouseDown(screen.getByRole("tab", { name: "motionPanel.tabConvert" }), { button: 0, ctrlKey: false });
    expect(screen.getByTestId("gvs-import")).toBeInTheDocument();
    expect(screen.queryByTestId("generic-import")).toBeNull();
    fireEvent.mouseDown(screen.getByRole("tab", { name: "motionPanel.tabEdit" }), { button: 0, ctrlKey: false });
    expect(screen.getByTestId("gvs-edit")).toBeInTheDocument();
    expect(screen.queryByTestId("generic-edit")).toBeNull();
  });
  it("preserves the EXVS2 default writer controls", () => {
    state.assetType = "exvs2";
    render(<SsbhModelPreviewMotionPanel motionImportPanel={<div data-testid="gvs-import" />} />);
    expect(screen.getByRole("button", { name: "motionPanel.openNuanmb" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "motionPanel.openFolder" })).toBeInTheDocument();
    fireEvent.mouseDown(screen.getByRole("tab", { name: "motionPanel.tabConvert" }), { button: 0, ctrlKey: false });
    expect(screen.getByTestId("generic-import")).toBeInTheDocument();
    expect(screen.queryByTestId("gvs-import")).toBeNull();
  });
  it("uses the GVS workspace catalogue instead of external motion source pickers", () => {
    render(<SsbhModelPreviewMotionPanel />);
    expect(screen.queryByRole("button", { name: "motionPanel.openNuanmb" })).toBeNull();
    expect(screen.queryByRole("button", { name: "motionPanel.openFolder" })).toBeNull();
    expect(screen.queryByRole("button", { name: "motionPanel.previewAnimationFbx" })).toBeNull();
  });
});
