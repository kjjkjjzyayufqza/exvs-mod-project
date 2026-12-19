import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { appI18n } from "@/i18n/i18n";
import { useConfigStore } from "@/store/configStore";
import { listImages, previewImage } from "@/page/UnitModelEdit/workbench/images";
import { useLibrary, type LibraryData } from "@/page/UnitModelEdit/workbench/useUnitLibrary";
import { UnitImagesTool } from "./UnitImagesTool";

vi.mock("@/components/AppRndModalShell", () => ({
  AppRndModalShell: ({ title, children }: { title: string; children: ReactNode }) =>
    <section aria-label={title}>{children}</section>,
}));
vi.mock("@/layout/NavigationGuardContext", () => ({ useNavigationGuard: () => ({ requestNavigation: vi.fn() }) }));
vi.mock("@/page/UnitModelEdit/workbench/useUnitLibrary", () => ({ useLibrary: vi.fn() }));
vi.mock("@/page/UnitModelEdit/workbench/images", () => ({ listImages: vi.fn(), previewImage: vi.fn(), extractPendingPack: vi.fn() }));

const units = ["Alpha", "Beta"].map((name, index) => ({
  name, id: index + 1, model: index + 1, motion: 123, pilot: "", series: "", role: "playable",
}));
const images = ["Unit", "Pilot", "Icons"].map((category, i) =>
  ({ name: "img" + i, category, fields: ["field" + i], file: i + ".nutexb" }));
const library = { units, workspaceRoot: "D:/Space" };
const settings = useConfigStore.getState();

beforeEach(async () => {
  await appI18n.changeLanguage("en-US");
  vi.clearAllMocks();
  vi.mocked(useLibrary).mockReturnValue({ library, loading: false, problem: "", refresh: vi.fn() } as unknown as LibraryData);
  vi.mocked(listImages).mockResolvedValue({ images, pending: [], warnings: [] });
  vi.mocked(previewImage).mockImplementation(async item => "data:image/png;base64," + item.name);
  useConfigStore.setState({ store: { get: async () => undefined } as unknown as typeof settings.store });
});
afterEach(() => {
  cleanup();
  useConfigStore.setState(settings);
});

it("browses a unit's pictures and exports only the checked ones, without a model editor", async () => {
  const user = userEvent.setup();
  render(<MemoryRouter><UnitImagesTool /></MemoryRouter>);
  await user.click(screen.getByRole("button", { name: "Open unit images" }));
  expect(listImages).not.toHaveBeenCalled();
  await user.click(screen.getByText("Alpha"));
  expect(listImages).toHaveBeenLastCalledWith(null, library, units[0], expect.any(Function));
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
  expect(listImages).toHaveBeenLastCalledWith(null, library, units[1], expect.any(Function));
});
