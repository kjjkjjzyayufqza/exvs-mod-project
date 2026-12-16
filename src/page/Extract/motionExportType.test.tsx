import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { appI18n } from "@/i18n/i18n";
import SingleFhm2dPage from "./page";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn().mockResolvedValue({}),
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

it("extracts Motion through the original path and meta option with no classified export", async () => {
  await appI18n.changeLanguage("en-US");
  HTMLElement.prototype.hasPointerCapture ??= () => false;
  HTMLElement.prototype.scrollIntoView ??= () => {};
  const { container } = render(<SingleFhm2dPage />);
  const input = (id: string, value: string) =>
    fireEvent.change(container.querySelector(id)!, { target: { value } });
  input("#extract-input", "test.fhm2d");
  input("#extract-output", "out");
  input("#extract-structure-name", "motion");
  fireEvent.keyDown(screen.getByLabelText("Asset format"), { key: "Enter" });
  fireEvent.click(await screen.findByRole("option", { name: "Motion" }));
  expect(screen.queryByText("Export Type")).toBeNull();
  expect(screen.queryByText("FOLDER LAYOUT")).toBeNull();
  expect(container.textContent).toContain("motion_structure.json");
  fireEvent.click(screen.getByRole("checkbox", { name: /Write meta.bin/ }));
  fireEvent.click(screen.getByRole("button", { name: "Unpack" }));
  await waitFor(() => expect(mocks.invoke).toHaveBeenCalledWith("extract_fhm2d_to_folder", {
    sourcePath: "test.fhm2d", outDir: "out/motion", format: "fhm2d_motion",
    listOutputFileName: undefined, writeMetaBin: true,
  }));
});
