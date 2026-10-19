import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GuiPackStatus } from "@/services/guiPacks/guiPackTypes";
import { DEFAULT_TEST_EDITOR_WORKSPACE } from "@/services/testEditorWorkspace/defaults";
import HudIdTableView from "./HudIdTableView";

const MACHINE_SELECT_TYPE = 0x6e50ae75;
const ABSENT_TYPE = 0x2e7f0a80;
const MACHINE_SELECT_PACK = 0xb13a12ef;
const ABSENT_PACK = 0x12345678;
const NEW_PACK = 0xc0ffee00;
const STRUCTURE_JSON = "D:/ws/009gui/hudidtable_structure.json";

vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 56,
    measure: () => {},
    getVirtualItems: () =>
      Array.from({ length: Math.min(count, 5) }, (_, index) => ({ index, key: index, size: 56, start: index * 56 })),
  }),
}));

vi.mock("@/store/configStore", () => ({
  useConfigStore: (select: (state: Record<string, unknown>) => unknown) =>
    select({ obDplCachePath: "D:/dpl", obModPath: "", guiPackThumbSize: 96, setGuiPackThumbSize: async () => {} }),
}));

vi.mock("@/services/testEditorWorkspace/contentMigration", () => ({
  promptAndMigrateWorkspaceContentIfNeeded: async <T,>(content: T) => content,
}));

vi.mock("@/services/testEditorWorkspace/contentCatalog", () => {
  const pack = {
    routeId: "gui.hud-index",
    prefix: "009gui",
    routeRootPath: "D:/ws/009gui",
    hashHex: "0x1BC41B9E",
    folderPath: "D:/ws/009gui/hudidtable",
    structureJsonPath: "D:/ws/009gui/hudidtable_structure.json",
    packKey: "hudidtable",
    filePath: null,
  };
  return {
    resolveWorkspaceContent: async () => ({
      descriptor: { hashHex: "0x1BC41B9E" },
      configured: pack,
      existing: pack,
      sourceLayout: "configured",
      writable: true,
      duplicateLayout: false,
    }),
    workspacePackIdentityFromResolved: () => ({ packKey: "hudidtable" }),
  };
});

vi.mock("../workspace-layout/CatalogPackToolbarButtons", () => ({
  CatalogPackToolbarButtons: () => null,
}));

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

function status(dplid: number): GuiPackStatus {
  const missing = dplid === ABSENT_PACK;
  return {
    dplid,
    source: missing ? "missing" : "dplcache",
    typeField: missing ? null : 1000,
    fileCount: missing ? null : 3,
    name: null,
    folderPath: null,
    structureJsonPath: null,
    fhm2dPath: null,
    previewNutexbPath: null,
  };
}

function hudTable(machineSelectPack: number) {
  return {
    filePath: "D:/ws/009gui/hudidtable/0.bin",
    table: {
      fileSize: 48,
      recordSize: 4,
      rows: [
        { key: MACHINE_SELECT_TYPE, words: [machineSelectPack] },
        { key: ABSENT_TYPE, words: [ABSENT_PACK] },
      ],
    },
  };
}

beforeEach(() => {
  // The thumbnail size slider (Radix) observes its size; jsdom has no ResizeObserver.
  vi.stubGlobal("ResizeObserver", class {
    observe() {}
    unobserve() {}
    disconnect() {}
  });
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (command: string, args: Record<string, unknown>) => {
    switch (command) {
      case "read_hud_id_table":
        return hudTable(MACHINE_SELECT_PACK);
      case "resolve_gui_packs":
        return (args.dplids as number[]).map(status);
      case "list_workspace_gui_packs":
        return [];
      case "write_hud_id_table":
        return hudTable(NEW_PACK);
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });
});

function renderView(onUnsavedChanges = vi.fn()) {
  render(
    <HudIdTableView
      folderPath="D:/ws"
      isActive
      onUnsavedChanges={onUnsavedChanges}
      workspaceDocument={DEFAULT_TEST_EDITOR_WORKSPACE}
    />,
  );
  return onUnsavedChanges;
}

function rowOf(signedId: string): HTMLElement {
  const cell = screen.getByText(signedId);
  return cell.closest(".grid") as HTMLElement;
}

describe("HudIdTableView", () => {
  it("keeps rows of packs absent in OB read-only", async () => {
    renderView();
    expect(await screen.findByText("1850781301")).toBeInTheDocument();
    const absentRow = rowOf(String(ABSENT_TYPE | 0));
    await waitFor(() => expect(within(absentRow).getByText("Pack absent in OB; read-only")).toBeInTheDocument());
    expect(within(absentRow).getByRole("button", { name: "Repoint to another pack" })).toBeDisabled();
    expect(within(rowOf("1850781301")).getByRole("button", { name: "Repoint to another pack" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });

  it("repoints a HUD type by double-clicking a pack and saves exactly that edit", async () => {
    // The floating window layer sets pointer-events inline; jsdom does not apply the Tailwind class that re-enables it.
    const user = userEvent.setup({ pointerEventsCheck: 0 });
    const onUnsavedChanges = renderView();
    await screen.findByText("1850781301");
    await waitFor(() =>
      expect(within(rowOf("1850781301")).getByRole("button", { name: "Repoint to another pack" })).toBeEnabled(),
    );

    await user.click(within(rowOf("1850781301")).getByRole("button", { name: "Repoint to another pack" }));
    await user.type(await screen.findByPlaceholderText("Search by name, hex id or package path"), "C0FFEE00");
    const typed = await screen.findByText("0xC0FFEE00", { selector: "span" });
    await waitFor(() => expect(within(typed.closest("button")!).getByText(/dplcache/)).toBeInTheDocument());
    await user.dblClick(typed.closest("button")!);

    await waitFor(() => expect(onUnsavedChanges).toHaveBeenLastCalledWith(true));
    expect(screen.getByText("2 HUD types · 1 changed")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Repack table" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("write_hud_id_table", {
        structureJsonPath: STRUCTURE_JSON,
        edits: [{ key: MACHINE_SELECT_TYPE, dplid: NEW_PACK }],
        context: { workspaceRoot: "D:/ws", dplCachePath: "D:/dpl", obModPath: null },
      }),
    );
    await waitFor(() => expect(onUnsavedChanges).toHaveBeenLastCalledWith(false));
    expect(screen.getByText("2 HUD types · 0 changed")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Repack table" })).toBeEnabled();
  });

  it("filters rows by HUD type id search", async () => {
    const user = userEvent.setup();
    renderView();
    await screen.findByText("1850781301");
    expect(screen.getByText(String(ABSENT_TYPE | 0))).toBeInTheDocument();

    await user.type(screen.getByPlaceholderText("Search HUD type id or pack"), String(ABSENT_TYPE | 0));
    expect(screen.queryByText("1850781301")).not.toBeInTheDocument();
    expect(screen.getByText(String(ABSENT_TYPE | 0))).toBeInTheDocument();
    expect(screen.getByText("1 shown")).toBeInTheDocument();
  });

  it("repacks the index pack and one extracted screen pack", async () => {
    const user = userEvent.setup();
    const onRequestFhm2dRepack = vi.fn();
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown>) => {
      switch (command) {
        case "read_hud_id_table":
          return hudTable(MACHINE_SELECT_PACK);
        case "resolve_gui_packs":
          return (args.dplids as number[]).map((dplid) =>
            dplid === MACHINE_SELECT_PACK
              ? {
                  ...status(dplid),
                  source: "workspace" as const,
                  folderPath: "D:/ws/009gui/ms_screen",
                  structureJsonPath: "D:/ws/009gui/ms_screen_structure.json",
                }
              : status(dplid),
          );
        case "list_workspace_gui_packs":
          return [];
        default:
          throw new Error(`unexpected command ${command}`);
      }
    });
    render(
      <HudIdTableView
        folderPath="D:/ws"
        isActive
        onRequestFhm2dRepack={onRequestFhm2dRepack}
        workspaceDocument={DEFAULT_TEST_EDITOR_WORKSPACE}
      />,
    );

    await screen.findByText("1850781301");
    await user.click(screen.getByRole("button", { name: "Repack table" }));
    expect(onRequestFhm2dRepack).toHaveBeenCalledWith({ packKey: "hudidtable" });

    await user.click(await screen.findByRole("button", { name: "Repack this pack" }));
    expect(onRequestFhm2dRepack).toHaveBeenLastCalledWith(
      expect.objectContaining({
        prefix: "009gui",
        hashFolderName: "ms_screen",
        folderPath: "D:/ws/009gui/ms_screen",
        structureJsonPath: "D:/ws/009gui/ms_screen_structure.json",
      }),
    );
    expect(within(rowOf(String(ABSENT_TYPE | 0))).queryByRole("button", { name: "Repack this pack" })).toBeNull();
  });
});
