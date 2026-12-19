import { act, render, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { createLocalPreviewCollection } from "./localPreviewCollection";
import { SsbhModelPreviewProvider, useSsbhModelPreview } from "./SsbhModelPreviewContext";
import type { SsbhModelPreviewBundle } from "./types";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("sonner", () => ({ toast: { error: vi.fn(), success: vi.fn(), message: vi.fn(), warning: vi.fn() } }));

const bundle = (name: string): SsbhModelPreviewBundle => ({
  rootFolder: "models", modlPath: "models/" + name + ".numdlb", meshPath: name + ".numshb",
  skelPath: name + ".nusktb", matlPaths: [], modl: { entries: [] }, mesh: { objects: [] },
  skel: null, matl: null, textureRefs: [], resolvedNutexbPaths: [], textureResolve: [],
  warnings: [], sourceKind: "disk",
} as unknown as SsbhModelPreviewBundle);

let preview: ReturnType<typeof useSsbhModelPreview>;
function Probe() {
  preview = useSsbhModelPreview();
  return null;
}

beforeEach(() => {
  vi.clearAllMocks();
  const collection = createLocalPreviewCollection();
  let ids: string[] = [];
  // Mirrors preview_collection_state.rs: set_active / toggle on an id the collection no longer holds is an error.
  vi.mocked(invoke).mockImplementation(async (command, args: any) => {
    if (command === "preview_collection_replace_from_bundles") {
      ids = args.items.map((item: { id: string }) => item.id);
      return collection.replace(args.items);
    }
    if (command === "preview_collection_remove_missing_ids") return collection.removeMissing(args.validIds);
    if (command === "preview_collection_set_active" || command === "preview_collection_toggle_item_visibility") {
      if (!ids.includes(args.id)) throw "Preview collection item not found: " + args.id;
      return command === "preview_collection_set_active" ? collection.active(args.id) : collection.visibility(args.id);
    }
    return null;
  });
});

it("drops selection and visibility requests for instances of a scene that was replaced", async () => {
  render(<SsbhModelPreviewProvider workspaceRoot={null}><Probe /></SsbhModelPreviewProvider>);
  await act(async () => preview.loadMemoryPreviewBundles([bundle("zz_body_normal"), bundle("zz_corefighter")]));
  await waitFor(() => expect(preview.previewInstances).toHaveLength(2));
  const stale = preview.previewInstances[1].id;
  await act(async () => preview.loadMemoryPreviewBundles([bundle("rozen_body_normal")]));
  await waitFor(() => expect(preview.previewInstances.map(i => i.id)).not.toContain(stale));
  vi.mocked(invoke).mockClear();
  await act(async () => {
    preview.setActivePreviewInstanceId(stale);
    preview.setPreviewInstanceVisible(stale, false);
  });
  expect(vi.mocked(invoke).mock.calls.filter(([command]) => String(command).startsWith("preview_collection_"))).toEqual([]);
  expect(toast.error).not.toHaveBeenCalled();
});
