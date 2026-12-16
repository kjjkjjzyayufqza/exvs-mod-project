import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { appI18n } from "@/i18n/i18n";
import SingleFhm2dPage from "./page";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn().mockResolvedValue({}),
  folder: vi.fn().mockResolvedValue({ folder: "out/motion [FOLDER LAYOUT]", count: 2 }),
  config: { getSetting: vi.fn().mockResolvedValue("") },
}));
vi.mock("@/store/configStore", () => ({
  useConfigStore: (select: (state: typeof mocks.config) => unknown) => select(mocks.config),
}));
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...await original<typeof import("@tauri-apps/api/core")>(),
  invoke: mocks.invoke,
}));
vi.mock("@/components/ui/filePathInput", () => ({
  FilePathInput: ({ id, value, onChange }: React.ComponentProps<"input">) => <input id={id} value={value} onChange={onChange} />,
}));
vi.mock("@/utils/fhm2dNameMapping", () => ({
  findFhm2dNameMapping: () => null,
  suggestFhm2dStructureName: () => null,
}));
vi.mock("./nuanmbFolderExport", () => ({ exportNuanmbFolder: mocks.folder }));

it("offers a resettable export type for Motion only and preserves the default extract call", { timeout: 15_000 }, async () => {
  await appI18n.changeLanguage("en-US");
  HTMLElement.prototype.hasPointerCapture ??= () => false;
  HTMLElement.prototype.scrollIntoView ??= () => {};
  const { container } = render(<SingleFhm2dPage />);
  const input = (id: string, value: string) =>
    fireEvent.change(container.querySelector(id)!, { target: { value } });
  const choose = async (id: string, name: string) => {
    fireEvent.keyDown(container.querySelector(id)!, { key: "Enter" });
    fireEvent.click(await screen.findByRole("option", { name }));
  };
  const unpack = () => fireEvent.click(screen.getByRole("button", { name: "Unpack" }));
  const exportType = "#extract-export-type";
  input("#extract-input", "test.fhm2d");
  input("#extract-output", "out");
  input("#extract-structure-name", "motion");
  expect(container.querySelector(exportType)).toBeNull();
  await choose("#extract-format", "Motion");
  expect(container.querySelector(exportType)).toHaveTextContent("Default");
  unpack();
  await waitFor(() => expect(mocks.invoke).toHaveBeenCalledWith("extract_fhm2d_to_folder", {
    sourcePath: "test.fhm2d", outDir: "out/motion", format: "fhm2d_motion",
    listOutputFileName: undefined, writeMetaBin: false,
  }));
  expect(mocks.folder).not.toHaveBeenCalled();
  await choose(exportType, "FOLDER LAYOUT");
  expect(screen.queryByText("Write meta.bin")).toBeNull();
  expect(container.textContent).not.toContain("motion_structure.json");
  unpack();
  await waitFor(() => expect(mocks.folder).toHaveBeenCalledWith("test.fhm2d", "out", "motion"));
  expect(mocks.invoke).toHaveBeenCalledTimes(1);
  await choose("#extract-format", "Sound");
  expect(container.querySelector(exportType)).toBeNull();
  await choose("#extract-format", "Motion");
  expect(container.querySelector(exportType)).toHaveTextContent("Default");
});
