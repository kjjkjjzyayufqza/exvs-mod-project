import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { useConfigStore } from "@/store/configStore";
import { loadLibrary, lookup, prepare, readClips } from "./library";
import { useUnitLibrary } from "./useUnitLibrary";

vi.mock("./library", () => ({ loadLibrary: vi.fn(), lookup: vi.fn(), prepare: vi.fn(), readClips: vi.fn() }));

const unit = { id: 3012001, name: "ZZ", pilot: "", series: "", role: "playable", model: 1, motion: 2 };
const library = { units: [unit], workspaceRoot: "D:/ws", workspaceDocument: {}, obDplCachePath: "", obModPath: "" };
const model = { fieldKey: "Model", workspacePack: { existing: { folderPath: "D:/ws/002chara/zz" } }, sourceExists: true };
const motion = { fieldKey: "Motion", workspacePack: { existing: null }, sourceExists: true };
const settings = useConfigStore.getState();

beforeEach(() => {
  vi.clearAllMocks();
  useConfigStore.setState({ store: {} as typeof settings.store });
  vi.mocked(loadLibrary).mockResolvedValue(library as never);
  vi.mocked(lookup).mockImplementation(async (_lib, _unit, withMotion = true) =>
    ({ unit, model, motion: withMotion ? motion : null }) as never);
  vi.mocked(prepare).mockImplementation(async (_lib, asset) => (asset === model ? model.workspacePack.existing : null) as never);
});
afterEach(() => useConfigStore.setState(settings));

it("opens only the model when the host does not play motions", async () => {
  // Like the editor, opening a folder makes it the current root.
  const load = vi.fn(async (path: string) => { rerender({ root: path }); });
  const { result, rerender } = renderHook(({ root }: { root: string | null }) =>
    useUnitLibrary(true, root, undefined, load, false, { motions: false }), { initialProps: { root: null as string | null } });
  await waitFor(() => expect(result.current.library).toBeDefined());
  await act(async () => result.current.select(unit));
  expect(lookup).toHaveBeenCalledWith(library, unit, false);
  expect(load).toHaveBeenCalledWith("D:/ws/002chara/zz");
  expect(prepare).toHaveBeenCalledTimes(1);
  expect(readClips).not.toHaveBeenCalled();
  expect(result.current.selection).toBeUndefined();
  expect(result.current.loaded?.unit).toBe(unit);
});

it("asks to unpack a missing motion pack when the host plays motions", async () => {
  const load = vi.fn(async () => {});
  const { result } = renderHook(() => useUnitLibrary(true, "D:/ws/002chara/zz", undefined, load, false));
  await waitFor(() => expect(result.current.library).toBeDefined());
  await act(async () => result.current.select(unit));
  expect(prepare).toHaveBeenCalledTimes(2);
  expect(result.current.selection?.unit).toBe(unit);
});
