import { render, screen, waitFor, cleanup, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TextureAddSelection } from "@/page/SceneEdit/components/TextureAddConfirmModal";
import type { TextureManagerEntry } from "@/page/SceneEdit/store/sceneTextureManagerStore";
import type { AnalyzedAddCandidate } from "@/page/SceneEdit/utils/sceneTextureAddPlan";
import type { UnitModelTextureFormatAdapter, UnitModelWeaponIconFormatAdapter } from "../utils/unitModelTextureFormatAdapter";
import { UnitModelTexturePanel } from "./UnitModelTexturePanel";
import { UnitModelWeaponIconPanel } from "./UnitModelWeaponIconPanel";
import { ensureSceneTextureThumbnailDataUrl } from "@/page/SceneEdit/utils/sceneTextureThumbnail";

const mocks = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn(), confirm: vi.fn(), invoke: vi.fn(),
  replace: vi.fn(), reencode: vi.fn(), convert: vi.fn(), legacyIconAdd: vi.fn(), toast: vi.fn(),
  textureDataMap: new Map(), previewInstances: [],
}));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke, convertFileSrc: (path: string) => path }));
vi.mock("@tauri-apps/api/path", () => ({ join: async (...parts: string[]) => parts.join("/") }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: mocks.open, save: mocks.save, confirm: mocks.confirm }));
vi.mock("sonner", () => ({ toast: { success: mocks.toast, error: mocks.toast, message: mocks.toast } }));
vi.mock("@/utils/dialogDefaultPathStore", () => ({ getStoredDialogDefaultPath: vi.fn(async () => null), rememberStoredDialogSelection: vi.fn(async () => undefined) }));
vi.mock("@/components/ssbh-model-preview/SsbhModelPreviewPanel", () => ({ useSsbhModelPreview: () => ({ previewInstances: mocks.previewInstances, textureDataMap: mocks.textureDataMap, reloadCurrentModel: vi.fn() }) }));
vi.mock("@/components/ssbh-model-preview/nutexbPreviewCache", () => ({ clearNutexbRgbaCache: vi.fn() }));
vi.mock("@/page/SceneEdit/utils/sceneTextureConvert", () => ({ replaceNutexbInPlace: mocks.replace, reencodeNutexbWithFormat: mocks.reencode,
  convertImageToNutexb: mocks.convert, exportNutexbToPng: vi.fn() }));
vi.mock("../utils/unitModelWeaponIconAdd", () => ({ applyWeaponIconAddSelections: mocks.legacyIconAdd }));
vi.mock("@/page/SceneEdit/utils/sceneTextureThumbnail", () => ({ clearSceneTextureThumbnailCache: vi.fn(), ensureSceneTextureThumbnailDataUrl: vi.fn(async () => null),
  getSceneTextureThumbnailDataUrl: () => null, lookupSceneTextureData: () => null, tryCacheThumbnailFromMap: () => null }));
vi.mock("@tanstack/react-virtual", () => ({ useVirtualizer: (options: { count: number }) => ({ getTotalSize: () => options.count * 64,
  getVirtualItems: () => Array.from({ length: options.count }, (_, index) => ({ index, key: index, start: index * 64 })), scrollToIndex: vi.fn(), measureElement: vi.fn() }) }));
vi.mock("@/page/SceneEdit/components/TextureAddConfirmModal", () => ({ TextureAddConfirmModal: (props: { candidates: AnalyzedAddCandidate[]; onConfirm: (selections: TextureAddSelection[]) => void; onClose: () => void; isConverting: boolean }) =>
  <div><button disabled={props.isConverting} onClick={() => props.onConfirm(props.candidates.map((candidate) => ({ candidate, ddsFormat: "BC7RgbaUnorm", replace: false })))}>add-confirm</button><button onClick={props.onClose}>add-cancel</button></div> }));
vi.mock("@/page/SceneEdit/components/TextureReplaceModal", () => ({ TextureReplaceModal: (props: { onConfirm: (format: "BC7RgbaUnorm") => void; locked: boolean }) =>
  <button disabled={props.locked} onClick={() => props.onConfirm("BC7RgbaUnorm")}>replace-confirm</button> }));
vi.mock("@/page/SceneEdit/components/TexturePreviewModal", () => ({ TexturePreviewModal: (props: { entry: TextureManagerEntry; onFormatApply?: (format: "BC3RgbaUnorm") => void }) =>
  <div data-testid="shared-preview">{props.entry.filename}{props.onFormatApply && <button onClick={() => props.onFormatApply?.("BC3RgbaUnorm")}>format-confirm</button>}</div> }));

const root = "E:/unit";
const candidate: AnalyzedAddCandidate = { id: "input", sourcePath: "E:/in/new.png", filename: "new.png", nutexbFilename: "new.nutexb", isNutexb: false,
  internalName: null, duplicate: false, duplicateReason: null, duplicateOf: null };
function adapters() {
  const textureInventory = { modelRoot: root, warnings: [], textures: [
    { id: "body", index: 0, fileType: ".nutexb", fileIndex: 25, fileUrl: "textures/body.nutexb", filename: "body.nutexb", path: `${root}/textures/body.nutexb`, exists: true,
      sizeBytes: 100, internalName: "body", format: "BC1_UNORM", width: 64, height: 64, structureRefCount: 0, numatbReferenceCount: 0, referencedBy: ["models/body/Maya.numatb"], canRemove: true },
  ] };
  const iconInventory = { modelRoot: root, folderPresent: true, warnings: [], icons: [
    { hudIndex: 0, fileIndex: 90, filename: "rifle.nutexb", path: `${root}/weapon_icon/rifle.nutexb`, fileUrl: "weapon_icon/rifle.nutexb", exists: true, sizeBytes: 100, internalName: "rifle", format: "BC3_UNORM", width: 64, height: 64 },
    { hudIndex: 1, fileIndex: 91, filename: "bazooka.nutexb", path: `${root}/weapon_icon/bazooka.nutexb`, fileUrl: "weapon_icon/bazooka.nutexb", exists: true, sizeBytes: 100, internalName: "bazooka", format: "BC3_UNORM", width: 64, height: 64 },
  ] };
  const readers = { type: "gvs" as const, manifestPath: `${root}/gvs_manifest.json`, analyze: vi.fn(async () => [candidate]), previewDataUrl: vi.fn(async () => "data:image/png;base64,AA=="), detectFormat: vi.fn(async () => "BC1RgbaUnorm") };
  const textures = { ...readers, list: vi.fn(async () => textureInventory), applyAddSelections: vi.fn(async () => textureInventory), registerOrphans: vi.fn(async () => textureInventory),
    replace: vi.fn(async () => textureInventory), remove: vi.fn(async () => textureInventory), reencode: vi.fn(async () => textureInventory), exportPng: vi.fn(async (_path: string, output: string) => output) } satisfies UnitModelTextureFormatAdapter;
  const icons = { ...readers, list: vi.fn(async () => iconInventory), applyAddSelections: vi.fn(async () => iconInventory), replace: vi.fn(async () => iconInventory), remove: vi.fn(async () => iconInventory),
    reorder: vi.fn(async () => iconInventory), orderLabel: (index: number) => `#${index}` } satisfies UnitModelWeaponIconFormatAdapter;
  return { textures, icons };
}
beforeEach(() => { vi.clearAllMocks(); mocks.open.mockResolvedValue("E:/in/new.png"); mocks.confirm.mockResolvedValue(true); mocks.save.mockResolvedValue("E:/out/body.png"); });
afterEach(cleanup);

describe("shared GVS texture panels", () => {
  it("routes add, replacement, register, reencode and removal through the adapter", async () => {
    const { textures } = adapters(); const user = userEvent.setup(); const onMutated = vi.fn();
    const onReference = vi.fn();
    render(<UnitModelTexturePanel unitRoot={root} formatAdapter={textures} onMutated={onMutated} onOpenReferencingNumatb={onReference} />);
    await screen.findByText("body.nutexb");
    await user.click(screen.getByTitle("actions.add")); await user.click(await screen.findByText("add-confirm"));
    await waitFor(() => expect(textures.applyAddSelections).toHaveBeenCalledTimes(1));
    await user.click(screen.getByTitle("actions.registerOrphans")); await waitFor(() => expect(textures.registerOrphans).toHaveBeenCalledOnce());
    await user.click(screen.getByTitle("actions.replace")); await user.click(screen.getByText("replace-confirm"));
    await waitFor(() => expect(textures.replace).toHaveBeenCalledWith({ fileIndex: 25, sourcePath: "E:/in/new.png", ddsFormat: "BC7RgbaUnorm" }));
    await user.click(screen.getAllByTitle("actions.preview")[0]); await user.click(screen.getByText("format-confirm"));
    await waitFor(() => expect(textures.reencode).toHaveBeenCalledWith(25, "BC3RgbaUnorm"));
    await user.click(screen.getByText("models/body/Maya.numatb")); expect(onReference).toHaveBeenCalledWith("models/body/Maya.numatb");
    await user.click(screen.getByTitle("actions.remove")); await waitFor(() => expect(textures.remove).toHaveBeenCalledWith(25));
    expect(onMutated).toHaveBeenCalledTimes(5);
    expect(mocks.replace).not.toHaveBeenCalled(); expect(mocks.reencode).not.toHaveBeenCalled(); expect(mocks.convert).not.toHaveBeenCalled();
    expect(mocks.invoke.mock.calls.some(([command]) => String(command).includes("unit_model"))).toBe(false);
  });
  it("keeps failed add configuration, cancels without writes, and respects the external draft guard", async () => {
    const { textures } = adapters(); const user = userEvent.setup(); const dirty = vi.fn();
    textures.applyAddSelections.mockRejectedValueOnce(new Error("native blocker"));
    const view = render(<UnitModelTexturePanel unitRoot={root} formatAdapter={textures} onDirtyChange={dirty} />);
    await screen.findByText("body.nutexb"); await user.click(screen.getByTitle("actions.add")); await user.click(await screen.findByText("add-confirm"));
    await waitFor(() => expect(textures.applyAddSelections).toHaveBeenCalledOnce());
    expect(await screen.findByText("add-confirm")).toBeInTheDocument(); expect(dirty).toHaveBeenCalledWith(true);
    await user.click(screen.getByText("add-cancel")); await waitFor(() => expect(dirty).toHaveBeenLastCalledWith(false));
    view.rerender(<UnitModelTexturePanel unitRoot={root} formatAdapter={textures} beforeMutate={async () => false} />);
    await user.click(screen.getByTitle("actions.add")); expect(screen.queryByText("add-confirm")).toBeNull();
    expect(textures.applyAddSelections).toHaveBeenCalledOnce();
  });
  it("exports all texture inventory despite the search filter using the GVS reader", async () => {
    const { textures } = adapters(); const user = userEvent.setup(); mocks.open.mockResolvedValue("E:/out");
    render(<UnitModelTexturePanel unitRoot={root} formatAdapter={textures} />); await screen.findByText("body.nutexb");
    await user.type(screen.getByPlaceholderText("labels.searchPlaceholder"), "no-match");
    await user.click(screen.getByTitle("actions.batchExportPng"));
    await waitFor(() => expect(textures.exportPng).toHaveBeenCalledWith(`${root}/textures/body.nutexb`, "E:/out/body.png"));
  });
  it("keeps generated export suffixes from overwriting another texture's original filename", async () => {
    const { textures } = adapters(); const user = userEvent.setup(); mocks.open.mockResolvedValue("E:/out");
    const fixture = await textures.list(); const template = fixture.textures[0];
    fixture.textures = ["a/foo.nutexb", "b/foo.nutexb", "c/FOO_2.nutexb"].map((path, index) => ({
      ...template, id: path, fileIndex: index, index, filename: path.split("/").pop()!, path: `${root}/${path}`,
    }));
    render(<UnitModelTexturePanel unitRoot={root} formatAdapter={textures} />);
    await screen.findAllByText("foo.nutexb"); await user.click(screen.getByTitle("actions.batchExportPng"));
    await waitFor(() => expect(textures.exportPng).toHaveBeenCalledTimes(3));
    expect(textures.exportPng.mock.calls.map((call) => call[1])).toEqual([
      "E:/out/foo.png", "E:/out/foo_2.png", "E:/out/FOO_2_2.png",
    ]);
  });
  it("routes icon add, replace, removal and native ordering with neutral index labels", async () => {
    const { icons } = adapters(); const user = userEvent.setup();
    render(<UnitModelWeaponIconPanel unitRoot={root} formatAdapter={icons} />); await screen.findByText("rifle.nutexb");
    expect(screen.getByText("#0")).toBeInTheDocument(); expect(screen.queryByText("HUD 0")).toBeNull();
    await user.click(screen.getByTitle("actions.addTitle")); await user.click(await screen.findByText("add-confirm"));
    await waitFor(() => expect(icons.applyAddSelections).toHaveBeenCalledOnce());
    await user.click(screen.getAllByTitle("actions.moveDown")[0]); await waitFor(() => expect(icons.reorder).toHaveBeenCalledWith([91, 90]));
    await user.click(screen.getAllByTitle("actions.replace")[0]); await user.click(screen.getByText("replace-confirm"));
    await waitFor(() => expect(icons.replace).toHaveBeenCalledWith({ fileIndex: 90, sourcePath: "E:/in/new.png", ddsFormat: "BC7RgbaUnorm" }));
    await user.click(screen.getAllByTitle("actions.remove")[0]); await waitFor(() => expect(icons.remove).toHaveBeenCalledWith(90));
    expect(mocks.legacyIconAdd).not.toHaveBeenCalled(); expect(mocks.replace).not.toHaveBeenCalled();
  });
  it("keeps the existing EXVS2 inventory and converter when no adapter is supplied", async () => {
    const { textures } = adapters(); const fixture = await textures.list(); const user = userEvent.setup();
    mocks.invoke.mockResolvedValue({ ...fixture, structureJsonPath: "E:/unit_structure.json" });
    render(<UnitModelTexturePanel unitRoot={root} />); await screen.findByText("body.nutexb");
    expect(mocks.invoke).toHaveBeenCalledWith("list_unit_model_textures", expect.any(Object));
    await user.click(screen.getByTitle("actions.replace")); await user.click(screen.getByText("replace-confirm"));
    await waitFor(() => expect(mocks.replace).toHaveBeenCalledWith({ sourcePath: "E:/in/new.png", targetNutexbPath: `${root}/textures/body.nutexb`, ddsFormat: "BC7RgbaUnorm" }));
    expect(mocks.invoke.mock.calls.some(([command]) => String(command).startsWith("gvs_"))).toBe(false);
  });
  it("shows an unsupported stock texture without auto decode while supported textures remain editable", async () => {
    const { textures } = adapters(); const fixture = await textures.list(); const user = userEvent.setup();
    const reason = "Stock HBSS TEX 1.0 is preserved; the GVS codec does not support image conversion.";
    const legacy = { ...fixture.textures[0], id: "legacy", fileIndex: 26, filename: "legacy.nutexb", path: `${root}/textures/26.nutexb`, referencedBy: [], unsupportedReason: reason };
    fixture.textures.push(legacy);
    render(<UnitModelTexturePanel unitRoot={root} formatAdapter={textures} />);
    expect(await screen.findByText(reason)).toBeInTheDocument();
    const row = screen.getByText("legacy.nutexb").closest(".cursor-pointer") as HTMLElement;
    expect(within(row).getByTitle("actions.replace")).toBeDisabled();
    expect(within(row).getByTitle("actions.exportPng")).toBeDisabled();
    expect(within(row).getAllByTitle("actions.preview").every((button) => button.hasAttribute("disabled"))).toBe(true);
    expect(within(row).getByTitle("actions.remove")).toBeEnabled();
    await waitFor(() => expect(ensureSceneTextureThumbnailDataUrl).toHaveBeenCalled());
    expect(vi.mocked(ensureSceneTextureThumbnailDataUrl).mock.calls.some(([path]) => path === legacy.path)).toBe(false);
    const supportedRow = screen.getByText("body.nutexb").closest(".cursor-pointer") as HTMLElement;
    await user.click(within(supportedRow).getByTitle("actions.replace")); await user.click(screen.getByText("replace-confirm"));
    await waitFor(() => expect(textures.replace).toHaveBeenCalledWith({ fileIndex: 25, sourcePath: "E:/in/new.png", ddsFormat: "BC7RgbaUnorm" }));
  });
});
