import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { stat } from "@tauri-apps/plugin-fs";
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
import type { Motion } from "./library";

vi.mock("./useUnitLibrary", () => ({ useUnitLibrary: vi.fn() }));
vi.mock("./useRecognition", () => ({ useRecognition: vi.fn() }));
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
const select = vi.fn(), play = vi.fn();
const root = "D:/Space/002chara/ModelA";
const settings = useConfigStore.getState();
const save = vi.fn(async (_key: string, _value: unknown) => {});

function Studio() {
  const studio = useModelStudio({ root, structureJson: null, structureModelNames: [], structurePath: null,
    load: vi.fn(), onWorkspace: vi.fn() });
  // Mirrors the MiscTools Unit 3D export window: units left, unit motions and export right.
  return <>
    {studio.units}
    {studio.unitMotions}
    {studio.dialog}
  </>;
}

beforeEach(async () => {
  await appI18n.changeLanguage("en-US");
  vi.clearAllMocks();
  vi.mocked(useUnitLibrary).mockReturnValue({
    library: { units, workspaceRoot: "D:/Space" }, loaded: { root, unit: units[0], clips },
    select, loading: false, problem: "", refresh: vi.fn(), cancel: vi.fn(),
  } as unknown as LibraryState);
  vi.spyOn(context, "useSsbhModelPreview").mockReturnValue({
    previewInstances: parts.map(p => p.instance), activePreviewInstanceId: parts[0].id,
    motionStatesByInstanceId: new Map(), modelAttachments: [], loadWorkspaceMotionPath: play,
    materialProfileIdByInstanceId: {}, setActivePreviewInstanceId: vi.fn(),
    textureSlotLoadEnabled: {}, setAllTextureSlotsLoadEnabled: vi.fn(),
    motionRootLocked: false, setMotionRootLocked: vi.fn(), showSkeleton: false, setShowSkeleton: vi.fn(),
  } as unknown as ReturnType<typeof context.useSsbhModelPreview>);
  vi.mocked(useRecognition).mockReturnValue({ parts, forms: previewForms(parts), scanning: false,
    groups: new Map([[parts[0].id, clips.slice(0, 2)], [parts[1].id, [clips[2]]]]) });
  useConfigStore.setState({ store: { get: async () => undefined } as unknown as typeof settings.store, setSetting: save });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useConfigStore.setState(settings);
  setBlender51PathOverride(null);
});

describe("unit 3D export", () => {
  it("opens a unit from the unit list", async () => {
    const user = userEvent.setup();
    render(<Studio />);
    expect(screen.queryByRole("tab")).toBeNull();
    await user.click(screen.getByText("Beta"));
    expect(select).toHaveBeenCalledWith(units[1]);
  });

  it("keeps model, motion and playback choices independent and exports only the checked ones", async () => {
    const user = userEvent.setup();
    render(<Studio />);
    await user.click(screen.getByLabelText("Select pack00 for export"));
    await user.click(screen.getByLabelText("Select walk for export"));
    expect(play).not.toHaveBeenCalled();
    await user.click(screen.getByText("jump"));
    expect(play).toHaveBeenCalledWith("jump.nuanmb");
    await user.click(screen.getByRole("button", { name: /Export selected · 2/ }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByText(/Body_walk\.fbx/)).toBeInTheDocument();
    expect(dialog.getByText(/Part_pack00\.fbx/)).toBeInTheDocument();
    expect(dialog.queryByText(/jump\.fbx|Body\.fbx|\.png/)).toBeNull();
    const type = dialog.getByLabelText("Export Type");
    expect(type).toHaveValue("standard");
    await user.selectOptions(type, "folder-layout");
    expect(dialog.getByRole("option", { name: "FOLDER LAYOUT" })).toBeInTheDocument();
    expect(dialog.queryByText(/Create assembled Blender preview|DDS fallback/)).toBeNull();
    expect(dialog.getByText(/Body_walk\.fbx/)).toBeInTheDocument();
    expect(dialog.getByText(/Part_pack00\.fbx/)).toBeInTheDocument();
    expect(select).not.toHaveBeenCalled();
  });

  it("asks for the workspace and OB cache only when one of them is missing", async () => {
    useConfigStore.setState({ testEditorFolder: "D:/Space", obDplCachePath: "D:/Cache" });
    render(<Studio />);
    await screen.findByText("Path settings");
    expect(screen.queryByText("Set up paths")).toBeNull();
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
