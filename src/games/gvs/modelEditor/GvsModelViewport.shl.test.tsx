// Shared SHL table integration for EXVS Mod Project by kjjkjjzyayufqza.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Follow AGENTS.md and retain author attribution.

import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, expect, it, vi } from "vitest";
import { GvsModelEditorProperties } from "./GvsModelViewport";
import type { GvsUnitModelSession } from "./session";
import type { ShlFileData } from "@/components/ssbh-model-preview/shlIoService";

const mocks = vi.hoisted(() => ({ invoke: vi.fn(), error: vi.fn(), load: vi.fn().mockResolvedValue(undefined), select: vi.fn(), guard: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-fs", () => ({ readTextFile: vi.fn(), writeTextFile: vi.fn() }));
vi.mock("sonner", () => ({ toast: { error: mocks.error, success: vi.fn() } }));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string, options?: { defaultValue?: string }) => options?.defaultValue ?? key }) }));
vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewContext", () => ({
  DEFAULT_EDITOR_PREVIEW_RENDER_STYLE: "exvs2Deferred", SsbhModelPreviewProvider: ({ children }: { children: ReactNode }) => children,
  useSsbhModelPreview: () => ({ loading: false, previewInstances: [], activePreviewInstanceId: null, bundle: null, motionSelectedNuanmbPath: null,
    loadWorkspaceAt: mocks.load, selectWorkspaceModelPath: mocks.select, setWorkspaceSelectionGuard: mocks.guard }),
}));
vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewViewport", () => ({ SsbhModelPreviewViewport: () => null }));
vi.mock("@/components/ssbh-model-preview/SsbhEditorModalWindowShell", () => ({
  isSsbhEditorDialogActive: () => true,
  SsbhEditorModalWindowShell: ({ children, footer }: { children: ReactNode; footer: ReactNode }) => <section>{children}{footer}</section>,
}));
vi.mock("@/page/UnitModelEdit/components/UnitModelPropertiesPanel", () => ({
  UnitModelPropertiesPanel: ({ formatAdapter }: { formatAdapter: { extraInspect: ReactNode } }) => formatAdapter.extraInspect,
}));
vi.mock("./GvsMotionExchangePanel", () => ({ GvsMotionExchangePanel: () => null }));

const packageDir = "E:/test/gvs/chara";
const path = `${packageDir}/shell.shl`;
const session: GvsUnitModelSession = { type: "gvs", mode: "gvs", unitId: 0, workspaceRoot: "E:/test/gvs", sourceRoot: "E:/test/source",
  workspacePackage: packageDir, chara: { hash: 1, hashName: "00000001", source: null, packages: [packageDir] },
  effect: { hash: 0, hashName: "", source: null, packages: [] }, sound: { hash: 0, hashName: "", source: null, packages: [] } };
const original: ShlFileData = { version: 100, reserved08: 0, trailingData: [],
  records: [{ modelId: 0x12345678, modelType: 3, folderIndex: 29, slotIndex: 71, unk1: 1 }] };
beforeEach(() => {
  vi.clearAllMocks();
  mocks.invoke.mockImplementation(async (command: string, args: { document?: ShlFileData }) => {
    if (command === "parse_shl_file") return original;
    if (command === "gvs_write_model_document") return { type: "gvs", path, document: args.document };
    throw new Error(`Unexpected SHL command ${command}`);
  });
});

/** The resource tree opens the modal through the handler the properties panel registers. */
async function openFromTree(onWrote: () => void, onDirtyChange: (dirty: boolean) => void) {
  let open: ((target: string) => Promise<void>) | null = null;
  render(<GvsModelEditorProperties session={session} modelPath={null} selectedPath={path} revision={0} onWrote={onWrote} onDirtyChange={onDirtyChange}
    onRegisterOpenEditor={(handler) => { open = handler; }} />);
  await waitFor(() => expect(open).not.toBeNull());
  await act(async () => { await open?.(path); });
}

it("edits a bodyless GVS SHL through the shared modal and only the typed GVS writer", async () => {
  const wrote = vi.fn();
  const dirty = vi.fn();
  await openFromTree(wrote, dirty);
  expect(screen.queryByRole("button", { name: "Edit selected file" })).toBeNull();
  const field = await screen.findByLabelText("unk1 row 1");
  expect(screen.getByLabelText("Version")).toBeDisabled();
  expect(screen.getByRole("button", { name: "Add slot" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Remove slot 1" })).toBeDisabled();
  expect(screen.getByLabelText("Model folder row 1")).toBeDisabled();
  expect(screen.getByRole("option", { name: "Folder #29" })).toBeInTheDocument();
  expect(screen.queryByText(/At least one Body/)).toBeNull();
  fireEvent.change(field, { target: { value: "12" } });
  expect(dirty).toHaveBeenLastCalledWith(true);
  fireEvent.click(screen.getByRole("button", { name: "save" }));
  await waitFor(() => expect(wrote).toHaveBeenCalledOnce());
  expect(mocks.invoke).toHaveBeenCalledWith("gvs_write_model_document", { package: packageDir, path, type: "gvs",
    document: { ...original, records: [{ ...original.records[0], unk1: 12 }] } });
  expect(mocks.invoke.mock.calls.some(([command]) => command === "build_shl_file")).toBe(false);
  expect(dirty).toHaveBeenLastCalledWith(false);
});

it("retains the SHL draft when GVS native save rejects it", async () => {
  mocks.invoke.mockImplementation(async (command: string) => {
    if (command === "parse_shl_file") return original;
    throw new Error("GVS native SHL structure changed; reload");
  });
  const wrote = vi.fn();
  const dirty = vi.fn();
  await openFromTree(wrote, dirty);
  const field = await screen.findByLabelText("unk1 row 1");
  fireEvent.change(field, { target: { value: "12" } });
  await act(async () => { fireEvent.click(screen.getByRole("button", { name: "save" })); });
  expect(mocks.error).toHaveBeenCalledWith(expect.stringContaining("structure changed"));
  expect(wrote).not.toHaveBeenCalled();
  expect(dirty).toHaveBeenLastCalledWith(true);
  expect(field).toHaveValue(12);
});
