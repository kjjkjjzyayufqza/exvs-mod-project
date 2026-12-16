import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { stat } from "@tauri-apps/plugin-fs";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import { appI18n } from "@/i18n/i18n";
import { useConfigStore } from "@/store/configStore";
import * as context from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { getBlender51PathOverride, setBlender51PathOverride } from "@/components/ssbh-model-preview/motionFbxExportService";
import type { SsbhModelPreviewInstance } from "@/components/ssbh-model-preview/types";
import { useModelStudio } from "./useModelStudio";
import { useUnitLibrary, type LibraryState } from "./useUnitLibrary";
import { useRecognition } from "./useRecognition";
import { describeParts } from "./parts";
import { previewForms } from "./forms";
import { listImages, previewImage } from "./images";
import type { Motion } from "./library";

vi.mock("./useUnitLibrary", () => ({ useUnitLibrary: vi.fn() }));
vi.mock("./useRecognition", () => ({ useRecognition: vi.fn() }));
vi.mock("./images", () => ({ listImages: vi.fn(), previewImage: vi.fn() }));
vi.mock("@tauri-apps/plugin-fs", async original => ({
  ...await original<typeof import("@tauri-apps/plugin-fs")>(), stat: vi.fn(),
}));

const parts = describeParts(["body_normal", "wep_pack00"].map(id => ({
  id, modlPath: id + ".numdlb", displayLabel: "test_" + id,
  bundle: { sourceKind: "disk", skelPath: id + ".nusktb" },
} as SsbhModelPreviewInstance)));
const clips: Motion[] = ["walk", "jump", "fold"].map((label, index) =>
  ({ label, source: label, index, path: label + ".nuanmb", category: "Movement" }));
const units = ["Alpha", "Beta"].map((name, index) => ({
  name, id: index + 1, model: index + 1, motion: 123, pilot: "", series: "", role: "playable",
}));
const images = ["Unit", "Pilot", "Icons"].map((category, i) =>
  ({ name: "img" + i, category, fields: ["field" + i], file: i + ".nutexb" }));
const select = vi.fn(), play = vi.fn();
const root = "D:/Space/002chara/ModelA";
const settings = useConfigStore.getState();
const save = vi.fn(async (_key: string, _value: unknown) => {});

function Studio() {
  const studio = useModelStudio({ root, common: false, editing: false, busy: false, foreground: true,
    structureJson: null, structureModelNames: [], structurePath: null, load: vi.fn(), pickFolder: vi.fn(), onWorkspace: vi.fn() });
  return <Tabs value={studio.mode} onValueChange={studio.switchTab}>
    {studio.header}
    {studio.library}
    <TabsContent value="images">{studio.pictures.viewport}</TabsContent>
    {studio.imageMode ? studio.pictures.panel : studio.motions}
    {studio.dialog}
  </Tabs>;
}

beforeEach(async () => {
  await appI18n.changeLanguage("en-US");
  vi.clearAllMocks();
  vi.mocked(useUnitLibrary).mockReturnValue({
    library: { units, workspaceRoot: "D:/Space" }, loaded: { root, unit: units[0], clips },
    select, loading: false, refresh: vi.fn(),
  } as unknown as LibraryState);
  vi.spyOn(context, "useSsbhModelPreview").mockReturnValue({
    previewInstances: parts.map(p => p.instance), activePreviewInstanceId: parts[0].id,
    motionStatesByInstanceId: new Map(), modelAttachments: [], loadWorkspaceMotionPath: play,
    materialProfileIdByInstanceId: {}, setActivePreviewInstanceId: vi.fn(),
  } as unknown as ReturnType<typeof context.useSsbhModelPreview>);
  vi.mocked(useRecognition).mockReturnValue({ parts, forms: previewForms(parts), scanning: false,
    groups: new Map([[parts[0].id, clips.slice(0, 2)], [parts[1].id, [clips[2]]]]) });
  vi.mocked(listImages).mockResolvedValue({ images, warnings: [] });
  vi.mocked(previewImage).mockImplementation(async item => "data:image/png;base64," + item.name);
  useConfigStore.setState({ store: { get: async () => undefined } as unknown as typeof settings.store, setSetting: save });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useConfigStore.setState(settings);
  setBlender51PathOverride(null);
});

describe("model editor tabs", () => {
  it("browses images in a tab and exports checked images across filters, without opening a model", async () => {
    const user = userEvent.setup();
    render(<Studio />);
    const tabs = screen.getAllByRole("tab");
    expect(tabs.map(tab => tab.textContent)).toEqual(["3D preview & export", "2D images & icons", "Structure & repack"]);
    expect(listImages).not.toHaveBeenCalled();
    await user.click(tabs[1]);
    expect(tabs[1]).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByRole("dialog")).toBeNull();
    await screen.findByAltText("img0");
    await user.click(screen.getByLabelText("Select img0 for export"));
    await user.selectOptions(screen.getByLabelText("All image types"), "Pilot");
    await user.click(screen.getByLabelText("Select filtered images"));
    await user.click(screen.getByRole("button", { name: /Export selected · 2/ }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.queryByLabelText("Export Type")).toBeNull();
    expect(dialog.getByText("Images/Unit/img0.png")).toBeInTheDocument();
    expect(dialog.getByText("Images/Pilot/img1.png")).toBeInTheDocument();
    expect(dialog.queryByText(/img2|\.fbx/)).toBeNull();
    await user.keyboard("{Escape}");
    await user.click(screen.getByText("Beta"));
    await waitFor(() => expect(screen.getByRole("button", { name: /Export selected · 0/ })).toBeDisabled());
    expect(select).not.toHaveBeenCalled();
    expect(listImages).toHaveBeenLastCalledWith(null, expect.anything(), units[1], expect.any(Function));
    await user.click(tabs[0]);
    expect(select).toHaveBeenCalledWith(units[1]);
  });

  it("keeps model, motion and playback choices independent while switching tabs", async () => {
    const user = userEvent.setup();
    render(<Studio />);
    await user.click(screen.getByLabelText("Select pack00 for export"));
    await user.click(screen.getByLabelText("Select walk for export"));
    expect(play).not.toHaveBeenCalled();
    await user.click(screen.getByText("jump"));
    expect(play).toHaveBeenCalledWith("jump.nuanmb");
    await user.click(screen.getByRole("tab", { name: /2D/ }));
    await user.click(screen.getByRole("tab", { name: /3D/ }));
    await user.click(screen.getByRole("button", { name: /Export selected · 2/ }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByText(/Body_walk\.fbx/)).toBeInTheDocument();
    expect(dialog.getByText(/Part_pack00\.fbx/)).toBeInTheDocument();
    expect(dialog.queryByText(/jump\.fbx|Body\.fbx/)).toBeNull();
    const type = dialog.getByLabelText("Export Type");
    expect(type).toHaveValue("standard");
    await user.selectOptions(type, "folder-layout");
    expect(dialog.getByRole("option", { name: "FOLDER LAYOUT" })).toBeInTheDocument();
    expect(dialog.queryByText(/Create assembled Blender preview|DDS fallback/)).toBeNull();
    expect(dialog.getByText(/Body_walk\.fbx/)).toBeInTheDocument();
    expect(dialog.getByText(/Part_pack00\.fbx/)).toBeInTheDocument();
    expect(select).not.toHaveBeenCalled();
  });

  it("validates the setup before any write, allows cancellation and shares saved paths with exports", async () => {
    const user = userEvent.setup();
    vi.mocked(stat).mockImplementation(async path => ({
      isFile: String(path).endsWith(".exe"), isDirectory: !String(path).endsWith(".exe"),
    } as Awaited<ReturnType<typeof stat>>));
    render(<Studio />);
    await user.click(screen.getByText("Set up paths"));
    await user.type(screen.getByRole("textbox", { name: /EXVS2 workspace/ }), "D:/Space");
    await user.type(screen.getByRole("textbox", { name: /Blender executable/ }), "D:/Blender");
    await user.click(screen.getByText("Save paths"));
    expect(await screen.findByRole("alert")).toHaveTextContent("blender.exe");
    expect(save).not.toHaveBeenCalled();
    await user.click(screen.getByText("Cancel"));
    expect(save).not.toHaveBeenCalled();
    await user.click(screen.getByText("Path settings"));
    await user.type(screen.getByRole("textbox", { name: /Default export folder/ }), "D:/Exports");
    await user.type(screen.getByRole("textbox", { name: /Blender executable/ }), "D:/Blender/blender.exe");
    await user.click(screen.getByText("Save paths"));
    await waitFor(() => expect(getBlender51PathOverride()).toBe("D:/Blender/blender.exe"));
    expect(save).toHaveBeenCalledWith("modelStudioExportFolder", "D:/Exports");
    await user.click(screen.getByRole("button", { name: "Export unit" }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByText(/D:\/Exports/)).toBeInTheDocument();
    const type = dialog.getByLabelText("Export Type");
    expect(type).toHaveValue("standard");
    expect(dialog.getByText(/DDS fallback/)).toBeInTheDocument();
    await user.selectOptions(type, "folder-layout");
    expect(dialog.getByText(/\[FBX Export\]/)).toBeInTheDocument();
    expect(dialog.queryByText(/DDS fallback/)).toBeNull();
    await user.selectOptions(type, "standard");
    expect(dialog.getByText(/DDS fallback/)).toBeInTheDocument();
  });
});
