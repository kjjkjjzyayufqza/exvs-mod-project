import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { SsbhModelPreviewInstance } from "@/components/ssbh-model-preview/types";
import type { PreviewInstanceMotionState } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { MotionClip } from "@/components/ssbh-model-preview/motionPreviewTypes";
import { sampleLinkedMotion } from "@/components/ssbh-model-preview/motionPlaybackMath";
import { listClips, type Motion } from "./library";
import { previewForms } from "./forms";
import { describeParts, groupClips, pairedMotion, suggestMounts } from "./parts";
import { resolveLinks } from "./linkage";
import { assemblyFor } from "./assembly";
import { scanTracks } from "./useRecognition";
import { useLinkedPreview } from "./useLinkedPreview";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const rig = (id: string, ...names: string[]) => ({
  id, displayLabel: "demo_" + id, modlPath: id + ".numdlb",
  bundle: { skelPath: id + ".nusktb", skel: { bones: names.map(name => ({ name })) } },
} as SsbhModelPreviewInstance);
const parts = describeParts([
  rig("body_wave", "GBL_RT", "WING", "ATH_BRIFLE"),
  rig("body_normal", "GBL_RT", "ATAMA", "TE_R", "ATH_TE_R", "ATH_SHEILD"),
  rig("wep_brifle00", "GBL_RT", "STICK", "ATH_CARTRIDGE"),
  rig("wep_bsaber00", "GBL_RT", "STICK"),
  rig("wep_shield00", "GBL_RT"),
  rig("wep_cartridge00", "GBL_RT", "STICK"),
]);
parts[1].modelIds = [17];
const [normal, wave] = previewForms(parts);
const motion = (label: string, names: string[], bundleKey?: number): Motion => ({
  index: 0, path: label, label, source: (label.startsWith("bsaber") ? "400stick_" : "001hito_") + label,
  category: "", tracks: { names, end: 1 }, bundleKey,
});
const body = motion("striker", ["scene|root:ATAMA", "TE_R", "stage:LightChr"], 0);
const guest = motion("bsaber00_other", ["STICK"], 0);
const groups = groupClips(parts, [body, guest]);
const frame = (x: number) => ({ boneLocals: [0, 1].map(i => ({
  translation: [x, i, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1],
})), camera: null, lighting: null, visibility: [], materialTracks: [] });
const clip = { finalFrameIndex: 1, frames: [frame(0), frame(8)] } as unknown as MotionClip;

describe("form-specific OB motions", () => {
  it("uses the compatible skeleton even when an item names a different shell slot", () => {
    const transform = { ...motion("transform", ["WING"]), modelId: 17 };
    const bad = motion("twice", ["TE_R", "rig:TE_R"]);
    const unreadable = { ...bad, path: "bad", tracks: null };
    const result = groupClips(parts, [body, transform, bad, unreadable]);
    expect(normal.name).toBe("normal");
    expect(result.get(normal.body.id)).toEqual([body]);
    expect(result.get(wave.body.id)).toEqual([transform]);
    expect(result.get("")).toEqual([bad, unreadable]);
  });
  it("preserves nested bundle keys, zero indices and little-endian slot IDs after directory conversion", () => {
    const clips = listClips({ SubFileData: [0, 1, 2].map(fileIndex => ({ fileIndex, fileUrl: "./pack/other/" + fileIndex + ".nuanmb" })),
      SubFileStructure: [{ type: "Folder", unk1: "11000000" }, { type: "Item", fileIndex: 0, unk2: "11223344" },
        { type: "Folder", unk1: "00000000" }, { type: "Item", fileIndex: 1 },
        { type: "EndMark", endMarkCount: 2 }, { type: "Item", fileIndex: 2 }] }, "D:/pack_structure.json");
    expect(clips[0]).toMatchObject({ modelId: 0x44332211, bundleKey: 0 });
    expect(clips[1].bundleKey).toBe(0);
    expect(clips[2].bundleKey).toBeUndefined();
  });
  it("scans a shared path once, leaves errors unbound and stops cancelled work", async () => {
    const call = vi.mocked(invoke).mockReset().mockResolvedValueOnce({
      groupSummaries: [{ groupType: "Transform", nodes: [{ name: "ATAMA" }] }], finalFrameIndex: 3,
    }).mockRejectedValueOnce(new Error("broken"));
    const result = await scanTracks([body, body, guest], () => false);
    expect(result[1].tracks).toEqual({ names: ["ATAMA"], end: 3 });
    expect(result[2].tracks).toBeNull();
    await scanTracks([body], () => true);
    expect(call).toHaveBeenCalledTimes(2);
  });
});

describe("linked equipment preview", () => {
  it("keeps shared and ambiguous sockets distinct and avoids guessed left/right assignments", () => {
    const test = describeParts([rig("body_main", "ATH_PACK_L", "ATH_PACK_R"), rig("wep_pack00", "GRIP")]);
    expect(suggestMounts(test[0], test)).toEqual([]);
    test[1].bones.push("ATH_PACK_R");
    expect(suggestMounts(test[0], test)[0].parentBoneName).toBe("ATH_PACK_R");
  });
  it("pairs only equal length, unique channels, preferring bundle identity over suffixes", () => {
    expect(pairedMotion(body, [body], [guest])).toBe(guest);
    expect(pairedMotion(body, [body], [{ ...guest, bundleKey: 1, label: "striker" }])).toBeUndefined();
    expect(pairedMotion(body, [body], [guest, guest])).toBeUndefined();
    expect(pairedMotion(body, [body, body], [guest])).toBeUndefined();
    expect(pairedMotion(body, [body], [{ ...guest, tracks: { names: [], end: 2 } }])).toBeUndefined();
    const a = motion("move", ["ATAMA"]), b = motion("bsaber00_move", ["STICK"]);
    expect(pairedMotion(a, [a], [b])).toBe(b);
  });
  it("switches hand contents with the active action, supports nested sockets and manual follow", () => {
    const idle = resolveLinks(normal, parts, groups, undefined, {}, []).filter(r => r.active);
    expect(idle.map(r => r.part.name)).toEqual(["brifle00", "shield00", "cartridge00"]);
    expect(idle[2].link?.parentInstanceId).toBe(parts[2].id);
    const linked = resolveLinks(normal, parts, groups, body, {}, []).filter(r => r.active);
    expect(linked.map(r => r.part.name)).toEqual(["bsaber00", "shield00"]);
    expect(linked[0].companion?.path).toBe(guest.path);
    const changed = resolveLinks(normal, parts, groups, body,
      { wep_bsaber00: { visible: true, responses: { striker: "follow" } } }, []);
    expect(changed.find(r => r.part.name === "bsaber00")?.companion).toBeUndefined();
  });
  it("assembles only exported parts, preferring the linked motion and following nested mounts", () => {
    const source = { form: normal, manual: [], choices: {} };
    const host = { part: parts[1], path: "body.fbx", clip: body };
    const item = { part: parts[3], path: "static.fbx" };
    const response = { part: parts[3], path: "response.fbx", clip: guest };
    const assembly = (tasks: typeof item[]) => assemblyFor(source, parts, groups, tasks, host).mounts;
    expect(assembly([item, response])).toMatchObject([{ parent: 0, path: "response.fbx" }]);
    expect(assembly([item])).toMatchObject([{ parent: 0, path: "static.fbx" }]);
    expect(assembly([])).toHaveLength(0);
    const nested = [{ part: parts[2], path: "main.fbx" }, { part: parts[5], path: "child.fbx" }];
    expect(assemblyFor(source, parts, groups, nested, { path: "static.fbx", part: parts[1] }).mounts)
      .toMatchObject([{ parent: 0, path: "main.fbx" }, { parent: 1, path: "child.fbx" }]);
  });
  it("uses the live, paused or scrubbed frame without starting an independent clock", () => {
    const x = (playing: boolean, scrubbing: boolean) =>
      sampleLinkedMotion(clip, { frame: 1, playing, loop: false }, 0.25, scrubbing).boneLocals[0].translation[0];
    expect(x(true, false)).toBeCloseTo(2);
    expect(x(false, false)).toBe(8);
    expect(x(false, true)).toBeCloseTo(2);
  });
  it("loads a paired clip once, retains it while seeking and removes it on static pose", async () => {
    const call = vi.mocked(invoke).mockReset().mockResolvedValueOnce(clip);
    const saved: [] = [];
    const { rerender, result } = renderHook(({ frame, poseEnabled }) => useLinkedPreview(normal, parts, groups,
      { selectedNuanmbPath: body.path, clip, poseEnabled, frame } as PreviewInstanceMotionState, saved, normal.body.id),
      { initialProps: { frame: 0, poseEnabled: true } });
    await waitFor(() => expect(result.current.attachments.find(a => a.childInstanceId === "wep_bsaber00")?.companion).toBe(clip));
    rerender({ frame: 1, poseEnabled: true });
    expect(call).toHaveBeenCalledTimes(1);
    rerender({ frame: 0, poseEnabled: false });
    expect(result.current.attachments.every(a => !a.companion)).toBe(true);
    expect(result.current.hidden.has("wep_bsaber00")).toBe(true);
  });
  it("drops late companion loads after a form switch and falls back on errors", async () => {
    let complete!: (clip: MotionClip) => void;
    vi.mocked(invoke).mockReset().mockReturnValueOnce(new Promise<MotionClip>(r => { complete = r; }))
      .mockRejectedValueOnce(new Error("missing"));
    const state = { selectedNuanmbPath: body.path, clip, poseEnabled: true } as PreviewInstanceMotionState;
    const saved: [] = [];
    const { rerender, result } = renderHook((form) => useLinkedPreview(form, parts, groups,
      form === normal ? state : undefined, saved, form.body.id), { initialProps: normal });
    expect(result.current.pending).toBe(true);
    rerender(wave);
    await act(async () => { complete(clip); });
    expect(result.current.attachments.every(m => !m.companion && m.parentInstanceId !== normal.body.id)).toBe(true);
    rerender(normal);
    await waitFor(() => expect(result.current.failures).toEqual(["wep_bsaber00"]));
    expect(result.current.attachments.some(m => m.childInstanceId === "wep_bsaber00")).toBe(true);
  });
});
