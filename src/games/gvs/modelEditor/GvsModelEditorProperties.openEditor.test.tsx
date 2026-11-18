import { act, render, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GvsModelEditorProperties } from "./GvsModelViewport";
import type { SsbhFileEditorHostProps } from "@/components/ssbh-model-preview/useSsbhFileEditorSessions";
import type { GvsUnitModelSession } from "./session";

const mocks = vi.hoisted(() => ({ open: vi.fn(), load: vi.fn().mockResolvedValue(undefined), select: vi.fn(), guard: vi.fn(), loading: false,
  realSessions: false, hosts: null as SsbhFileEditorHostProps | null, invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewContext", () => ({
  DEFAULT_EDITOR_PREVIEW_RENDER_STYLE: "exvs2Deferred",
  SsbhModelPreviewProvider: ({ children }: { children: React.ReactNode }) => children,
  useSsbhModelPreview: () => ({ loading: mocks.loading, previewInstances: [], activePreviewInstanceId: null, bundle: null, motionSelectedNuanmbPath: null, loadWorkspaceAt: mocks.load, selectWorkspaceModelPath: mocks.select, setWorkspaceSelectionGuard: mocks.guard }),
}));
vi.mock("@/components/ssbh-model-preview/useSsbhFileEditorSessions", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/components/ssbh-model-preview/useSsbhFileEditorSessions")>();
  return { ...actual, useSsbhFileEditorSessions: (options: Parameters<typeof actual.useSsbhFileEditorSessions>[0]) =>
    mocks.realSessions ? actual.useSsbhFileEditorSessions(options) : { editingPaths: new Set(), hostProps: { numatb: { sessions: [] } }, openEditorForPath: mocks.open } };
});
vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewViewport", () => ({ SsbhModelPreviewViewport: () => null }));
vi.mock("@/components/ssbh-model-preview/SsbhFileEditorHosts", () => ({ SsbhFileEditorHosts: (props: SsbhFileEditorHostProps) => { mocks.hosts = props; return null; } }));
vi.mock("@/page/UnitModelEdit/components/UnitModelPropertiesPanel", () => ({ UnitModelPropertiesPanel: ({ formatAdapter }: { formatAdapter: { extraInspect: React.ReactNode } }) => formatAdapter.extraInspect }));
vi.mock("./GvsNativeDocumentEditor", async (importOriginal) => ({ ...await importOriginal<typeof import("./GvsNativeDocumentEditor")>(), GvsNativeDocumentEditor: () => null }));
vi.mock("./GvsMotionExchangePanel", () => ({ GvsMotionExchangePanel: () => null }));

beforeEach(() => { vi.clearAllMocks(); mocks.loading = false; mocks.realSessions = false; mocks.hosts = null; });

describe("GvsModelEditorProperties explicit opener", () => {
  it("registers an explicit shared-editor opener and unregisters it on unmount", async () => {
    const register = vi.fn();
    const view = render(<GvsModelEditorProperties session={null} modelPath={null} selectedPath={null} revision={0} onWrote={vi.fn()} onRegisterOpenEditor={register} />);
    const open = register.mock.calls.at(-1)?.[0];
    expect(open).toBeTypeOf("function");
    await act(async () => { await open("package/material/101.numatb"); });
    expect(mocks.open).toHaveBeenCalledExactlyOnceWith("package/material/101.numatb");
    view.unmount();
    expect(register).toHaveBeenLastCalledWith(null);
  });

  it("does not replay editor requests during selection changes or remounts", async () => {
    const register = vi.fn();
    const props = { session: null, modelPath: null, revision: 0, onWrote: vi.fn(), onRegisterOpenEditor: register };
    const view = render(<GvsModelEditorProperties {...props} selectedPath={null} />);
    const open = register.mock.calls.at(-1)?.[0];
    expect(open).toBeTypeOf("function");
    await act(async () => { await open("package/material/101.numatb"); });
    view.rerender(<GvsModelEditorProperties {...props} selectedPath="package/material/102.numatb" />);
    expect(mocks.open).toHaveBeenCalledTimes(1);
    view.unmount();
    render(<GvsModelEditorProperties {...props} selectedPath="package/material/102.numatb" />);
    expect(mocks.open).toHaveBeenCalledTimes(1);
  });

  it("rejects unsupported editors and pauses opening during in-flight preview work", async () => {
    const register = vi.fn();
    const props = { session: null, modelPath: null, revision: 0, onWrote: vi.fn(), onRegisterOpenEditor: register };
    const view = render(<GvsModelEditorProperties {...props} />);
    const open = register.mock.calls.at(-1)?.[0];
    expect(open).toBeTypeOf("function");
    await act(async () => { await open("package/unsupported.bin"); });
    expect(mocks.open).not.toHaveBeenCalled();
    mocks.loading = true;
    view.rerender(<GvsModelEditorProperties {...props} />);
    await act(async () => { await open("package/material/101.numatb"); });
    expect(mocks.open).not.toHaveBeenCalled();
  });

  it("opens vernier_table and jnttbl in the shared VS2 editors", async () => {
    const register = vi.fn();
    render(<GvsModelEditorProperties session={null} modelPath={null} revision={0} onWrote={vi.fn()} onRegisterOpenEditor={register} />);
    const open = register.mock.calls.at(-1)?.[0];
    await act(async () => { await open("002chara/001gundam_001gundam_001/vernier_table_001gundam_001gundam_001.bin"); });
    await act(async () => { await open("002chara/001gundam_001gundam_001/models/body/body.jnttbl"); });
    expect(mocks.open).toHaveBeenNthCalledWith(1, "002chara/001gundam_001gundam_001/vernier_table_001gundam_001gundam_001.bin");
    expect(mocks.open).toHaveBeenNthCalledWith(2, "002chara/001gundam_001gundam_001/models/body/body.jnttbl");
  });

  it("opens a GVS shell in the shared editor", async () => {
    const register = vi.fn();
    render(<GvsModelEditorProperties session={null} modelPath={null} revision={0} onWrote={vi.fn()} onRegisterOpenEditor={register} />);
    const open = register.mock.calls.at(-1)?.[0];
    await act(async () => { await open("package/shell.shl"); });
    expect(mocks.open).toHaveBeenCalledExactlyOnceWith("package/shell.shl");
  });

  it("saves the two loaded NUMATB profiles in one typed GVS transaction", async () => {
    mocks.realSessions = true;
    const packageDir = "E:/test/gvs/chara";
    const mayaPath = `${packageDir}/body__maya__.numatb`;
    const nustPath = `${packageDir}/body__nust__.numatb`;
    const material = (profile: string) => ({ major_version: 1, minor_version: 5, entries: [{ material_label: profile,
      shader_label: profile === "maya" ? "" : "SFX_PBS_test", textures: [], samplers: [], floats: [], booleans: [], vectors: [], colors: [], rasterizer_states: [], blend_states: [] }] });
    mocks.invoke.mockImplementation(async (command: string, args: { filePath?: string; documents?: unknown[] }) => {
      if (command === "ssbh_template_read_numatb") return material(args.filePath === mayaPath ? "maya" : "nust");
      if (command === "gvs_write_material_documents") return args.documents;
      throw new Error(`Unexpected material command ${command}`);
    });
    const register = vi.fn();
    const wrote = vi.fn();
    const session: GvsUnitModelSession = { type: "gvs", mode: "gvs", unitId: 0, workspacePackage: packageDir, workspaceRoot: "E:/test/gvs", sourceRoot: "E:/test/source",
      chara: { hash: 1, hashName: "00000001", source: null, packages: [packageDir] }, effect: { hash: 0, hashName: "", source: null, packages: [] }, sound: { hash: 0, hashName: "", source: null, packages: [] } };
    render(<GvsModelEditorProperties session={session} modelPath={null} revision={0} onWrote={wrote} onRegisterOpenEditor={register} />);
    await act(async () => { await register.mock.calls.at(-1)?.[0](mayaPath); });
    await waitFor(() => expect(mocks.hosts?.numatb.sessions[0]?.loading).toBe(false));
    const editor = mocks.hosts!.numatb.sessions[0];
    expect(editor.draftData?.mayaFile.entries[0].material_label).toBe("maya");
    expect(editor.draftData?.nustFile.entries[0].material_label).toBe("nust");
    const draft = structuredClone(editor.draftData!);
    draft.mayaFile.entries[0].material_label = "edited_maya";
    draft.nustFile.entries[0].material_label = "edited_nust";
    act(() => { mocks.hosts!.numatb.onDraftChange(editor.id, draft); });
    await act(async () => { await mocks.hosts!.numatb.onSave(editor.id); });
    const saves = mocks.invoke.mock.calls.filter(([command]) => command === "gvs_write_material_documents");
    expect(saves).toHaveLength(1);
    expect(saves[0][1]).toEqual({ package: packageDir, type: "gvs", documents: [
      { path: mayaPath, document: draft.mayaFile }, { path: nustPath, document: draft.nustFile },
    ] });
    expect(mocks.invoke.mock.calls.some(([command]) => command === "ssbh_template_write_numatb" || command === "gvs_write_model_document")).toBe(false);
    expect(wrote).toHaveBeenCalledOnce();
  });
});
