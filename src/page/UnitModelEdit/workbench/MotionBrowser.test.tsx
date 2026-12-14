import { act, fireEvent, render, screen } from "@testing-library/react";
import { useRef } from "react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { createLocalPreviewCollection } from "@/components/ssbh-model-preview/localPreviewCollection";
import { SsbhModelPreviewProvider, useSsbhModelPreview } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { describeParts } from "./parts";
import { MotionBrowser, Transport, type FrameTick } from "./MotionBrowser";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const labels = ["middlehit_weak_gnd_bk", "middlehit_weak_air_fr"];
const clips = labels.map((label, index) => ({
  label, index, source: label, category: "Hit", path: label + ".nuanmb",
}));

function Browser() {
  const listener = useRef<FrameTick | null>(null);
  const p = useSsbhModelPreview();
  const parts = describeParts(p.previewInstances);
  const active = parts.find(part => part.id === p.activePreviewInstanceId);
  return <>
    <button onClick={() => p.loadMemoryPreviewBundles([{
      rootFolder: "models", modlPath: "models/unit_body_normal.numdlb", meshPath: "mesh.numshb",
      skelPath: "body.nusktb", matlPaths: [], modl: { entries: [] }, mesh: { objects: [] },
      skel: null, matl: null, textureRefs: [], resolvedNutexbPaths: [], textureResolve: [],
      warnings: [], sourceKind: "disk",
    }])}>Load</button>
    <MotionBrowser parts={parts} active={active} groups={new Map([[active?.id ?? "", clips]])}
      hidden={new Set()} toggle={vi.fn()} onSelect={vi.fn()} mounts={0} attach={vi.fn()} />
    <Transport listener={listener} />
    <button onClick={() => p.motionClip && listener.current?.(p.motionClip, 17.5)}>Tick</button>
    <output data-testid="state">{[p.motionSelectedNuanmbPath, p.motionSampling, p.motionPlaying, p.motionFrame].join("|")}</output>
  </>;
}

async function setup() {
  const collection = createLocalPreviewCollection();
  const requests: { path: string; finish: (end: number) => void }[] = [];
  vi.mocked(invoke).mockImplementation(async (command, args: any) => {
    if (command === "preview_collection_replace_from_bundles") return collection.replace(args.items);
    if (command === "preview_collection_remove_missing_ids") return collection.removeMissing(args.validIds);
    if (command === "ssbh_nuanmb_manifest") return { filePath: args.path };
    if (command === "ssbh_load_motion_clip") return new Promise(resolve => {
      requests.push({ path: args.request.nuanmbPath, finish: end => resolve({
        finalFrameIndex: end, sampledFrameCount: end + 1,
        frames: Array.from({ length: end + 1 }, () => ({
          boneLocals: [], visibility: [], materialTracks: [], camera: null, lighting: null,
        })),
      }) });
    });
    return null;
  });
  const user = userEvent.setup();
  render(<SsbhModelPreviewProvider workspaceRoot={null}><Browser /></SsbhModelPreviewProvider>);
  await user.click(screen.getByText("Load"));
  await screen.findByText(labels[0]);
  return { user, requests, state: screen.getByTestId("state") };
}

describe("Model studio playback", () => {
  it("keeps a single pending clip on double click and replays the loaded clip from frame zero", async () => {
    const { user, requests, state } = await setup();
    await user.dblClick(screen.getByText(labels[0]));
    expect(requests).toHaveLength(1);
    expect(state).toHaveTextContent(clips[0].path + "|true|false|0");
    await act(async () => requests[0].finish(44));
    expect(state).toHaveTextContent(clips[0].path + "|false|true|0");
    expect(screen.getByText("0 / 44")).toBeInTheDocument();
    await user.click(screen.getByText("Tick"));
    expect(screen.getByText("17 / 44")).toBeInTheDocument();
    await user.dblClick(screen.getByText(labels[0]));
    expect(screen.getByText("0 / 44")).toBeInTheDocument();
    await user.click(screen.getByText("Tick"));
    await user.click(screen.getByRole("button", { name: /pause|暂停/i }));
    expect(state).toHaveTextContent("|false|false|17");
    fireEvent.change(screen.getByRole("slider"), { target: { value: "1" } });
    expect(state).toHaveTextContent("|false|false|1");
    await user.dblClick(screen.getByText(labels[0]));
    expect(state).toHaveTextContent("|false|true|0");
    expect(requests).toHaveLength(1);
  });

  it("plays the newest selection when a previous clip returns late", async () => {
    const { user, requests, state } = await setup();
    await user.click(screen.getByText(labels[0]));
    await user.dblClick(screen.getByText(labels[1]));
    expect(requests.map(r => r.path)).toEqual(clips.map(c => c.path));
    await act(async () => requests[1].finish(19));
    await act(async () => requests[0].finish(44));
    expect(state).toHaveTextContent(clips[1].path + "|false|true|0");
    expect(screen.getByText("0 / 19")).toBeInTheDocument();
  });
});
