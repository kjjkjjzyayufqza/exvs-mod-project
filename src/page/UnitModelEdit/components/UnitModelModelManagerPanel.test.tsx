import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { UnitModelModelManagerPanel } from "./UnitModelModelManagerPanel";
import type { UnitModelManagerFormatAdapter } from "../utils/unitModelManagerFormatAdapter";
import { useNumatbTextureOptionsOverride } from "@/components/ssbh-model-preview/numatbTextureOptionsContext";

const mocks = vi.hoisted(() => ({ open: vi.fn(), validate: vi.fn(), textures: vi.fn(), add: vi.fn(), import: vi.fn(), analyze: vi.fn(), removeDirectory: vi.fn(), assertTextureRefs: vi.fn(), readTextureOptions: vi.fn(), prepareJointMapping: vi.fn(), stage: vi.fn(), preview: vi.fn(), replace: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: mocks.open }));
vi.mock("@tauri-apps/api/path", () => ({ join: async (...parts: string[]) => parts.join("/"), tempDir: async () => "temp" }));
vi.mock("@tauri-apps/plugin-fs", () => ({ mkdir: vi.fn(), remove: mocks.removeDirectory }));
vi.mock("@tauri-apps/plugin-opener", () => ({ revealItemInDir: vi.fn() }));
vi.mock("@/utils/dialogDefaultPathStore", () => ({ getStoredDialogDefaultPath: async () => null, rememberStoredDialogSelection: vi.fn() }));
vi.mock("../utils/unitModelModelService", () => ({ validateUnitModelSourceFolder: mocks.validate, addUnitModelModel: mocks.add, importUnitModelStaticMesh: mocks.import, prepareUnitModelFbxJointMapping: mocks.prepareJointMapping, stageUnitModelStaticMesh: mocks.stage, previewUnitModelModelReplacement: mocks.preview, replaceUnitModelModel: mocks.replace }));
vi.mock("../utils/unitModelStructureTree", () => ({ buildUnitModelStructureTree: (fixture: unknown) => fixture }));
vi.mock("../utils/unitModelTextureService", () => ({ listUnitModelTextures: mocks.textures }));
vi.mock("@/components/ssbh-model-preview/ssbhDaeIoService", () => ({ ssbhAnalyzeFbx: mocks.analyze, ssbhAnalyzeDae: mocks.analyze }));
vi.mock("@/page/SceneEdit/utils/sceneDaeSessionImport", () => ({ assertSsbhSessionTextureReferencesResolvable: mocks.assertTextureRefs, buildSsbhSessionImportConfig: () => ({ ssbhConfig: {} }) }));
vi.mock("@/components/CopyInfoToAiButton", () => ({ CopyInfoToAiButton: () => null }));
vi.mock("@/components/ui/dropdown-menu", () => ({ DropdownMenu: ({ children }: any) => <div>{children}</div>, DropdownMenuTrigger: ({ children }: any) => children, DropdownMenuContent: ({ children }: any) => <div>{children}</div>, DropdownMenuItem: ({ children, onSelect }: any) => <button onClick={onSelect}>{children}</button> }));
vi.mock("@/components/ui/scroll-area", () => ({ ScrollArea: ({ children }: any) => <div>{children}</div> }));
vi.mock("./UnitModelModelListRow", () => ({ UnitModelModelListRow: ({ model, onRequestRemove, onOpenReplace, busy }: any) => <li>{model.label}<button disabled={busy !== null} onClick={() => onRequestRemove(model.label)}>remove {model.label}</button><button onClick={() => onOpenReplace(model.label, 0)}>replace {model.label}</button></li> }));
vi.mock("./UnitModelAddFolderModal", () => ({ UnitModelAddFolderModal: ({ open, busy, blockers = [], onConfirm, onCancel }: any) => open ? <div><button disabled={busy || blockers.length > 0} onClick={onConfirm}>confirm folder</button><button onClick={onCancel}>cancel folder</button></div> : null }));
vi.mock("./UnitModelRemoveModelModal", () => ({ UnitModelRemoveModelModal: ({ open, onConfirm, onCancel }: any) => open ? <div><button onClick={onConfirm}>confirm remove</button><button onClick={onCancel}>cancel remove</button></div> : null }));
vi.mock("./UnitModelReplaceFolderModal", () => ({ UnitModelReplaceFolderModal: ({ open, onScopeChange, onChooseFullFolder, onConvertFbx, onConfirm, fullPreview, numshbPreview, onCancel }: any) => open ? <div><button onClick={() => onScopeChange("full")}>full scope</button><button onClick={() => onScopeChange("fullFbx")}>full FBX scope</button><button onClick={onChooseFullFolder}>choose replacement</button><button onClick={onConvertFbx}>convert replacement</button><button disabled={!(fullPreview || numshbPreview)} onClick={onConfirm}>confirm replace</button><button onClick={onCancel}>cancel replace</button></div> : null }));
vi.mock("./ExvsCommonModelIdDialog", () => ({ ExvsCommonModelIdDialog: () => null }));
vi.mock("@/page/SceneEdit/components/dae-import/DaeImportConfigModal", () => ({ DaeImportConfigModal: ({ entries, jointSettings, onImport, onCancel }: any) => {
  const options = useNumatbTextureOptionsOverride();
  mocks.readTextureOptions(options);
  return <div><output aria-label="conversion texture candidates">{options?.entries.map((entry) => entry.filename).join(", ")}</output>{jointSettings?.content}<button disabled={entries[0]?.analyzing || !entries[0]?.analysis || jointSettings?.ready === false} onClick={onImport}>confirm conversion</button><button onClick={onCancel}>cancel conversion</button></div>;
} }));
vi.mock("@/page/SceneEdit/components/StageImportProgressDialog", () => ({ StageImportProgressDialog: ({ open }: any) => open ? <div>conversion running</div> : null }));

const validation = { sourceDir: "source", modelName: "new", requiredFiles: [], textureReferences: [], sourceTexturesFound: [], textureReferencesNotInSource: [], ignoredSourceNuhlpb: false };
const summary = { modelCount: 2, totalFiles: 8, removedFiles: [] };
function adapter(): UnitModelManagerFormatAdapter {
  return {
    type: "gvs", documentPath: "package/gvs-manifest.json",
    models: [{ label: "body", node: { id: "body/body.numdlb", kind: "folder", label: "body", role: "model-group" }, fileTypes: [".numdlb"] }],
    validateSourceFolder: vi.fn().mockResolvedValue({ validation, texturePlan: { referenced: [], copiedFromSource: [], reusedFromPool: [], missing: [] }, blockers: [], warnings: [] }),
    addModel: vi.fn().mockResolvedValue(summary), removeModel: vi.fn().mockResolvedValue(summary),
    previewReplacement: vi.fn().mockResolvedValue({ target: { modelName: "body" }, blockers: [] }),
    previewNumshbReplacement: vi.fn().mockResolvedValue({ target: { modelName: "body" }, blockers: [] }), replaceModel: vi.fn().mockResolvedValue(summary), replaceNumshb: vi.fn(),
    importStaticMesh: vi.fn().mockResolvedValue(summary), stageStaticMesh: vi.fn(), revealModel: vi.fn(), createNumatbTemplate: vi.fn(),
  };
}
beforeEach(() => { vi.clearAllMocks(); mocks.open.mockResolvedValue("source"); mocks.validate.mockResolvedValue(validation); mocks.textures.mockResolvedValue({ textures: [] }); mocks.add.mockResolvedValue(summary); mocks.analyze.mockResolvedValue({ geometryNames: ["mesh"], upAxis: "y_up", materials: [] }); });

async function beginReplacementConversion(scope: "fullFbx" | "numshb" = "fullFbx") {
  fireEvent.click(screen.getByText("replace body"));
  await screen.findByText("convert replacement");
  if (scope === "fullFbx") fireEvent.click(screen.getByText("full FBX scope"));
  fireEvent.click(screen.getByText("convert replacement"));
  await waitFor(() => expect(screen.getByText("confirm conversion")).toBeEnabled());
  fireEvent.click(screen.getByText("confirm conversion"));
}

describe("UnitModelModelManagerPanel format adapters", () => {
  it("stages the edited EXVS2 FBX joint IDs and preserves the staged JNTTBL on commit", async () => {
    mocks.open.mockResolvedValue("user/source.fbx");
    mocks.analyze.mockResolvedValue({ canConvert: true, geometryNames: ["mesh"], upAxis: "y_up", boneNames: ["root", "wing"] });
    mocks.prepareJointMapping.mockResolvedValue({
      rows: [
        { boneName: "root", hashId: 0x20, inherited: true },
        { boneName: "wing", hashId: 0x02, inherited: false },
      ],
      reservedIds: [0x01, 0x20],
    });
    mocks.preview.mockResolvedValue({ target: { modelName: "body" }, blockers: [] });
    mocks.replace.mockResolvedValue(summary);
    const structure = { root: { children: [{ role: "models", children: [{ id: "body", kind: "folder", label: "body", role: "model-group" }] }] } };
    render(<UnitModelModelManagerPanel modelRoot="ob" structureJsonPath="ob/structure.json" structureJson={structure} />);

    fireEvent.click(screen.getByText("replace body"));
    fireEvent.click(await screen.findByText("full FBX scope"));
    fireEvent.click(screen.getByText("convert replacement"));
    await waitFor(() => expect(mocks.prepareJointMapping).toHaveBeenCalledExactlyOnceWith({
      modelRoot: "ob", structureJsonPath: "ob/structure.json", targetModelName: "body", boneNames: ["root", "wing"],
    }));

    const newId = await screen.findByDisplayValue(/0x0*2/i);
    fireEvent.change(newId, { target: { value: "0x01" } });
    expect(screen.getByText("confirm conversion")).toBeDisabled();
    fireEvent.change(newId, { target: { value: "0x42" } });
    expect(screen.getByText("confirm conversion")).toBeEnabled();
    fireEvent.click(screen.getByText("confirm conversion"));

    await waitFor(() => expect(mocks.stage).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
      jointMapping: { targetModelName: "body", structureJsonPath: "ob/structure.json", rows: [
        { boneName: "root", hashId: 0x20 }, { boneName: "wing", hashId: 0x42 },
      ] },
    }), expect.any(Function)));
    await waitFor(() => expect(screen.getByText("confirm replace")).toBeEnabled());
    fireEvent.click(screen.getByText("confirm replace"));
    await waitFor(() => expect(mocks.replace).toHaveBeenCalledExactlyOnceWith("ob", "body", expect.any(String), "ob/structure.json", false, true));
  });

  it("injects GVS candidates and the same validator into full replacement and its final gate", async () => {
    const formatAdapter = adapter();
    const validateReferences = vi.fn().mockResolvedValue({ unresolvedReferences: [] });
    formatAdapter.textureOptions = { entries: [{ id: "textures/3.nutexb", filename: "Body_Color.nutexb", status: "existing", scope: "model", infoCategory: null, format: "BC1", width: 64, height: 64, sizeBytes: 2048, referencedBy: [], thumbnailDataUrl: null, nutexbPath: "package/textures/3.nutexb", sourceImagePath: null }], recentEntryIds: [], validateReferences };
    mocks.open.mockResolvedValue("user/source.fbx");
    render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
    fireEvent.click(screen.getByText("replace body"));
    fireEvent.click(await screen.findByText("full FBX scope"));
    fireEvent.click(screen.getByText("convert replacement"));
    expect(await screen.findByLabelText("conversion texture candidates")).toHaveTextContent("Body_Color.nutexb");
    expect(mocks.readTextureOptions).toHaveBeenLastCalledWith(formatAdapter.textureOptions);
    await waitFor(() => expect(screen.getByText("confirm conversion")).toBeEnabled());
    fireEvent.click(screen.getByText("confirm conversion"));
    await waitFor(() => expect(formatAdapter.stageStaticMesh).toHaveBeenCalledOnce());
    expect(mocks.prepareJointMapping).not.toHaveBeenCalled();
    expect(mocks.assertTextureRefs).toHaveBeenCalledWith(expect.objectContaining({ sourcePath: "user/source.fbx", stageRoot: "package", validateReferences }));
    expect(mocks.textures).not.toHaveBeenCalled();
  });

  it("uses GVS directory preview and commit without an OB structure document", async () => {
    const formatAdapter = adapter(); const onMutated = vi.fn(); const onDirtyChange = vi.fn(); const onBusyChange = vi.fn();
    render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} onMutated={onMutated} onDirtyChange={onDirtyChange} onBusyChange={onBusyChange} />);
    fireEvent.click(screen.getByText(/Add SSBH Folder/i));
    await screen.findByText("confirm folder");
    await waitFor(() => expect(onDirtyChange).toHaveBeenCalledWith(true));
    fireEvent.click(screen.getByText("confirm folder"));
    await waitFor(() => expect(onMutated).toHaveBeenCalledOnce());
    expect(formatAdapter.addModel).toHaveBeenCalledWith("source");
    expect(mocks.add).not.toHaveBeenCalled();
    expect(onBusyChange).toHaveBeenCalledWith(true);
    await waitFor(() => expect(onDirtyChange).toHaveBeenLastCalledWith(false));
  });

  it("does not write when the operator cancels or native preview has blockers", async () => {
    const formatAdapter = adapter();
    vi.mocked(formatAdapter.validateSourceFolder).mockResolvedValue({ validation, texturePlan: { referenced: [], copiedFromSource: [], reusedFromPool: [], missing: [] }, blockers: ["GVS format cannot represent this material"], warnings: [] });
    render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
    fireEvent.click(screen.getByText(/Add SSBH Folder/i));
    expect(await screen.findByText("confirm folder")).toBeDisabled();
    fireEvent.click(screen.getByText("cancel folder"));
    expect(formatAdapter.addModel).not.toHaveBeenCalled();
  });

  it("honors a host draft guard before opening a filesystem picker", async () => {
    render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={adapter()} beforeMutate={async () => false} />);
    fireEvent.click(screen.getByText(/Add SSBH Folder/i));
    await waitFor(() => expect(screen.queryByText("confirm folder")).not.toBeInTheDocument());
    expect(mocks.open).not.toHaveBeenCalled();
  });

  it("routes the same full replacement dialog through GVS", async () => {
    const formatAdapter = adapter();
    render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
    fireEvent.click(screen.getByText("replace body"));
    fireEvent.click(await screen.findByText("full scope"));
    fireEvent.click(screen.getByText("choose replacement"));
    await waitFor(() => expect(screen.getByText("confirm replace")).toBeEnabled());
    fireEvent.click(screen.getByText("confirm replace"));
    await waitFor(() => expect(formatAdapter.replaceModel).toHaveBeenCalledWith("body", "source"));
  });

  it("retains the import configuration when GVS conversion fails", async () => {
    const formatAdapter = adapter();
    vi.mocked(formatAdapter.importStaticMesh).mockRejectedValue(new Error("FBX conversion failed"));
    mocks.open.mockResolvedValue("source.fbx");
    render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
    fireEvent.click(screen.getByText("Import FBX / DAE"));
    fireEvent.click(await screen.findByText("confirm conversion"));
    await waitFor(() => expect(formatAdapter.importStaticMesh).toHaveBeenCalled());
    expect(await screen.findByText("confirm conversion")).toBeEnabled();
    expect(mocks.import).not.toHaveBeenCalled();
  });

  it("keeps the EXVS2 default directory path when no adapter is supplied", async () => {
    render(<UnitModelModelManagerPanel modelRoot="ob" structureJson={null} structureJsonPath="ob/structure.json" />);
    fireEvent.click(screen.getByText(/Add SSBH Folder/i));
    fireEvent.click(await screen.findByText("confirm folder"));
    await waitFor(() => expect(mocks.add).toHaveBeenCalledWith("ob", "source", "ob/structure.json", undefined));
    expect(mocks.validate).toHaveBeenCalledWith("source");
  });

  describe("replacement temporary directories", () => {
    it.each(["fullFbx", "numshb"] as const)("cleans a completed %s conversion preview when the parent unmounts", async (scope) => {
      const formatAdapter = adapter();
      mocks.open.mockResolvedValue("user/source.fbx");
      const view = render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
      await beginReplacementConversion(scope);
      await waitFor(() => expect(screen.getByText("confirm replace")).toBeEnabled());
      const outputDir = vi.mocked(formatAdapter.stageStaticMesh).mock.calls[0][0].outputDir;
      expect(outputDir).toMatch(/^temp\/unit-model-replace-/);
      view.unmount();
      await waitFor(() => expect(mocks.removeDirectory).toHaveBeenCalledExactlyOnceWith(outputDir, { recursive: true }));
      expect(mocks.removeDirectory).not.toHaveBeenCalledWith("user/source.fbx", expect.anything());
    });

    it("does not delete user prepared source folders during parent unmount", async () => {
      const view = render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={adapter()} />);
      fireEvent.click(screen.getByText("replace body"));
      fireEvent.click(await screen.findByText("full scope"));
      fireEvent.click(screen.getByText("choose replacement"));
      await waitFor(() => expect(screen.getByText("confirm replace")).toBeEnabled());
      view.unmount();
      expect(mocks.removeDirectory).not.toHaveBeenCalled();
    });

    it("does not repeat explicit close cleanup on parent unmount", async () => {
      const formatAdapter = adapter();
      const view = render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
      await beginReplacementConversion();
      await waitFor(() => expect(screen.getByText("confirm replace")).toBeEnabled());
      fireEvent.click(screen.getByText("cancel replace"));
      await waitFor(() => expect(mocks.removeDirectory).toHaveBeenCalledTimes(1));
      view.unmount();
      expect(mocks.removeDirectory).toHaveBeenCalledTimes(1);
    });

    it("defers cleanup until an unfinished conversion releases its output", async () => {
      const formatAdapter = adapter();
      let finishStage!: (value: { outputDir: string; fileCount: number }) => void;
      vi.mocked(formatAdapter.stageStaticMesh).mockImplementation(() => new Promise((resolve) => { finishStage = resolve; }));
      const view = render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
      await beginReplacementConversion();
      await waitFor(() => expect(formatAdapter.stageStaticMesh).toHaveBeenCalledOnce());
      const outputDir = vi.mocked(formatAdapter.stageStaticMesh).mock.calls[0][0].outputDir;
      view.unmount();
      expect(mocks.removeDirectory).not.toHaveBeenCalled();
      await act(async () => { finishStage({ outputDir, fileCount: 6 }); });
      await waitFor(() => expect(mocks.removeDirectory).toHaveBeenCalledExactlyOnceWith(outputDir, { recursive: true }));
    });

    it("defers cleanup until an unfinished commit stops reading its source", async () => {
      const formatAdapter = adapter();
      let finishCommit!: (value: typeof summary) => void;
      vi.mocked(formatAdapter.replaceModel).mockImplementation(() => new Promise((resolve) => { finishCommit = resolve; }));
      const view = render(<UnitModelModelManagerPanel modelRoot="package" formatAdapter={formatAdapter} />);
      await beginReplacementConversion();
      await waitFor(() => expect(screen.getByText("confirm replace")).toBeEnabled());
      const outputDir = vi.mocked(formatAdapter.stageStaticMesh).mock.calls[0][0].outputDir;
      fireEvent.click(screen.getByText("confirm replace"));
      await waitFor(() => expect(formatAdapter.replaceModel).toHaveBeenCalledOnce());
      view.unmount();
      expect(mocks.removeDirectory).not.toHaveBeenCalled();
      await act(async () => { finishCommit(summary); });
      await waitFor(() => expect(mocks.removeDirectory).toHaveBeenCalledExactlyOnceWith(outputDir, { recursive: true }));
    });
  });
});
