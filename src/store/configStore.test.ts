import { Store } from "@tauri-apps/plugin-store";
import { expect, it, vi } from "vitest";
import { useConfigStore } from "./configStore";

vi.mock("@tauri-apps/plugin-store", () => ({ Store: { load: vi.fn() } }));

it("loads startup settings from one store snapshot", async () => {
  const settings = new Map<string, unknown>([
    ["testEditorFolder", "E:/workspace"],
    ["sidebarOpen", false],
    ["appLocale", "zh-CN"],
  ]);
  const store = {
    get: vi.fn(async (key: string) => settings.get(key)),
    entries: vi.fn(async () => [...settings]),
    set: vi.fn(async () => {}),
    save: vi.fn(async () => {}),
  };
  vi.mocked(Store.load).mockResolvedValue(store as unknown as Store);

  await useConfigStore.getState().initStore();

  expect(store.entries).toHaveBeenCalledTimes(1);
  expect(store.get).not.toHaveBeenCalled();
  expect(useConfigStore.getState()).toMatchObject({
    testEditorFolder: "E:/workspace",
    extractOutputPath: "",
    sidebarOpen: false,
    locale: "zh-CN",
  });
});
