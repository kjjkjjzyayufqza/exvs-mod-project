import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { openPath } from "@tauri-apps/plugin-opener";
import { appI18n } from "@/i18n/i18n";
import { DEFAULT_TEST_EDITOR_WORKSPACE } from "@/services/testEditorWorkspace/defaults";
import { getAssetRefInfo, type AssetRefInfo } from "./assetRef";
import { CharacterResourceOpener } from "./CharacterResourceOpener";
import type { ResourceField } from "./characterResourceNavigation";

vi.mock("./assetRef", () => ({ getAssetRefInfo: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: vi.fn() }));
vi.mock("@tauri-apps/plugin-fs", () => ({
  exists: async () => true,
  readDir: async () => [{ name: "speedparam.bin", isFile: true }, { name: "other.txt", isFile: true }],
}));
vi.mock("@tauri-apps/api/path", () => ({ join: async (...paths: string[]) => paths.join("/") }));
vi.mock("@/services/testEditorWorkspace/workspaceContentExtract", () => ({
  characterParamFileNameForKind: (id: string) => id + ".bin",
}));

const pack = { folderPath: "D:/ws/Custom", structureJsonPath: "D:/ws/Custom_structure.json" };
const asset = { workspacePack: { existing: pack, duplicateLayout: false } } as AssetRefInfo;
const props = (field: ResourceField) => ({
  request: { field, characterId: 5001001, name: "V2", value: 1 },
  workspaceDocument: DEFAULT_TEST_EDITOR_WORKSPACE, workspaceRoot: "D:/ws", obDplCachePath: "", obModPath: "",
  onOpen: vi.fn(), onClose: vi.fn(),
});

beforeEach(async () => {
  vi.clearAllMocks();
  vi.mocked(getAssetRefInfo).mockResolvedValue(asset);
  await appI18n.changeLanguage("zh-CN");
});

it.each(["Model", "Motion", "Effect", "Msc"] as const)("opens the resolved %s pack without manual path selection", async field => {
  const p = props(field);
  render(<CharacterResourceOpener {...p} />);
  await waitFor(() => expect(p.onOpen).toHaveBeenCalledWith({ field, characterId: 5001001, name: "V2", pack }));
  expect(p.onClose).toHaveBeenCalledTimes(1);
});

it("opens the exact sound directory", async () => {
  const p = props("Sound");
  render(<CharacterResourceOpener {...p} />);
  await waitFor(() => expect(openPath).toHaveBeenCalledWith(pack.folderPath));
  expect(p.onOpen).not.toHaveBeenCalled();
});

it("limits the parameter choices to supported files present in this unit", async () => {
  const p = props("Param");
  render(<CharacterResourceOpener {...p} />);
  fireEvent.click(await screen.findByText("speedparam.bin"));
  expect(screen.queryByText("other.txt")).toBeNull();
  expect(p.onOpen).toHaveBeenCalledWith(expect.objectContaining({
    paramFile: { path: "D:/ws/Custom/speedparam.bin", kind: "speedparam" },
  }));
});

it("reports a pack that is not in the workspace without offering an extraction", async () => {
  vi.mocked(getAssetRefInfo).mockResolvedValue({ workspacePack: { existing: null }, sourceExists: true } as AssetRefInfo);
  const p = props("Motion");
  render(<CharacterResourceOpener {...p} />);
  expect(await screen.findByRole("alert")).toHaveTextContent(appI18n.t("notInWorkspace", { ns: "ob-workspace" }));
  expect(screen.queryByRole("button", { name: /extract|解包|提取/i })).toBeNull();
  expect(p.onOpen).not.toHaveBeenCalled();
});

it("names the opened pack by its plaintext workspace folder", async () => {
  const p = props("Param");
  render(<CharacterResourceOpener {...p} />);
  expect(await screen.findByText("Custom")).toBeVisible();
  expect(screen.queryByText(/0x[0-9a-f]{8}/i)).toBeNull();
});

it("won't choose between duplicate layouts or follow a late request", async () => {
  let release!: (value: AssetRefInfo) => void;
  vi.mocked(getAssetRefInfo).mockReturnValueOnce(new Promise(resolve => { release = resolve; }))
    .mockResolvedValueOnce({ workspacePack: { existing: pack, duplicateLayout: true } } as AssetRefInfo);
  const p = props("Model");
  const { rerender } = render(<CharacterResourceOpener {...p} />);
  rerender(<CharacterResourceOpener {...p} request={{ ...p.request, value: 2 }} />);
  expect(await screen.findByRole("alert")).toHaveTextContent("两套");
  await act(async () => release(asset));
  expect(p.onOpen).not.toHaveBeenCalled();
});
