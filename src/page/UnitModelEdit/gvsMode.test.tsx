/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { appI18n } from "@/i18n/i18n";
import { KeepAliveProvider } from "@/layout/KeepAliveContext";
import { NavigationGuardProvider } from "@/layout/NavigationGuardContext";
import { MemoryRouter } from "react-router-dom";
import { UNIT_MODEL_EDIT_ROUTE_URL } from "./constants";

vi.hoisted(() => {
  class ResizeObserverStub {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  globalThis.ResizeObserver = ResizeObserverStub as unknown as typeof ResizeObserver;
});

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invokeMock(...args) }));
vi.mock("@tauri-apps/plugin-fs", () => ({
  exists: vi.fn(async () => true),
  readTextFile: vi.fn(async () =>
    JSON.stringify({
      Magic: 10,
      SubFileData: [{ fileIndex: 0, fileType: ".numdlb", fileBaseName: "body", fileUrl: "models/body/body.numdlb" }],
      SubFileStructure: [
        { type: "Folder", unk2: "", unk3: 0, unk5: 0 },
        { type: "Item", fileIndex: 0, unk2: "40000000", unk3: 0, Name: "body" },
        { type: "EndMark", endMarkCount: 1 },
      ],
    }),
  ),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ revealItemInDir: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/plugin-store", () => ({
  Store: {
    load: vi.fn(async () => ({
      entries: vi.fn(async () => []),
      get: vi.fn(async () => undefined),
      set: vi.fn(async () => undefined),
      save: vi.fn(async () => undefined),
    })),
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => "E:\\exvs2\\wing"),
  confirm: vi.fn(async () => false),
}));

import UnitModelEdit from "./page";

function renderEditor() {
  return render(<MemoryRouter initialEntries={[UNIT_MODEL_EDIT_ROUTE_URL]}>
    <NavigationGuardProvider>
      <KeepAliveProvider activeMatchedUrl={UNIT_MODEL_EDIT_ROUTE_URL}><UnitModelEdit /></KeepAliveProvider>
    </NavigationGuardProvider>
  </MemoryRouter>);
}
async function openStructure() {
  const tab = screen.getByRole("tab", { name: "Structure & repack" });
  await waitFor(() => expect(tab).toBeEnabled());
  // JSDOM puts both resize handles at (0, 0) and consumes pointerdown.
  // Exercise the same primary mouse event that activates a Radix tab.
  fireEvent.mouseDown(tab, { button: 0 });
  expect(tab).toHaveAttribute("aria-selected", "true");
}
describe("EXVS2 model editor format isolation", () => {
  beforeEach(async () => {
    await appI18n.changeLanguage("en-US");
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "analyze_fhm2d_structure_migration") return { needsMigration: false };
      if (command === "analyze_unit_model_folder_migration") return { modelRoot: "E:\\exvs2\\wing", state: "current", canMigrate: false, warnings: [] };
      return null;
    });
  });
  it("keeps the EXVS2 structure, texture, and icon path for an EXVS2 unit root", async () => {
    const user = userEvent.setup();
    renderEditor();
    await openStructure();
    const fileButton = screen.getByRole("button", { name: /file/i });
    fileButton.focus();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByRole("menuitem", { name: "Open model folder" }));
    expect(await screen.findByRole("tab", { name: "Structure" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Textures" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Icons" })).toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: /Package root/ }));
    expect(await screen.findAllByText("body")).not.toHaveLength(0);
    expect(document.body.textContent).toContain("wing");
    expect(screen.queryByTestId("gvs-session")).toBeNull();
  });
  it("has no GVS entry and never dispatches GVS commands", async () => {
    const user = userEvent.setup();
    renderEditor();
    expect(screen.getByRole("tab", { name: "3D preview & export" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("button", { name: "Export unit" })).toBeDisabled();
    await openStructure();
    await user.click(screen.getByRole("button", { name: /file/i }));
    expect(screen.queryByTestId("open-gvs-character")).toBeNull();
    expect(invokeMock.mock.calls.some((call) => String(call[0]).startsWith("gvs_"))).toBe(false);
  });
});
