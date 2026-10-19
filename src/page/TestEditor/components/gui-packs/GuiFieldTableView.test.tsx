import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GuiPackStatus, GuiTableDocument } from "@/services/guiPacks/guiPackTypes";
import { DEFAULT_TEST_EDITOR_WORKSPACE } from "@/services/testEditorWorkspace/defaults";
import GuiFieldTableView from "./GuiFieldTableView";
import { HUD_LIST_DEFAULT_ROW } from "./guiPackViewModel";

const NUMBER_FIELD = 0x1111d441;
const PACK_FIELD = 0x338558b9;
const ENABLED_FIELD = 0xfe2e83d0;
const STRUCTURE_JSON = "D:/ws/012list/hud_list_structure.json";

vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 56,
    measure: () => {},
    getVirtualItems: () =>
      Array.from({ length: Math.min(count, 10) }, (_, index) => ({ index, key: index, size: 56, start: index * 56 })),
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
    routeId: "list.hud",
    prefix: "012list",
    routeRootPath: "D:/ws/012list",
    hashHex: "0x54440854",
    folderPath: "D:/ws/012list/hud_list",
    structureJsonPath: "D:/ws/012list/hud_list_structure.json",
    packKey: "hud_list",
    filePath: null,
  };
  return {
    resolveWorkspaceContent: async () => ({
      descriptor: { hashHex: "0x54440854" },
      configured: pack,
      existing: pack,
      sourceLayout: "configured",
      writable: true,
      duplicateLayout: false,
    }),
    workspacePackIdentityFromResolved: () => ({ packKey: "hud_list" }),
  };
});

vi.mock("../workspace-layout/CatalogPackToolbarButtons", () => ({
  CatalogPackToolbarButtons: () => null,
}));

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

function hudList(enabledOfSkin7: number): GuiTableDocument {
  return {
    spec: {
      id: "hud-list",
      packHash: 0x54440854,
      fileIndex: 0,
      numberField: NUMBER_FIELD,
      enabledField: ENABLED_FIELD,
      labelField: null,
      packFields: [{ hash: PACK_FIELD, label: "dpl_id", requiredType: 1000, allowZero: false }],
    },
    filePath: "D:/ws/012list/hud_list/hud_list.bin",
    table: {
      fileSize: 0,
      rowSize: 12,
      columns: [
        { hash: NUMBER_FIELD, offset: 0, flags: 0, kind: 1 },
        { hash: PACK_FIELD, offset: 4, flags: 0, kind: 1 },
        { hash: ENABLED_FIELD, offset: 8, flags: 0, kind: 1 },
      ],
      rows: [
        { rowId: 0x20, cells: [7, 0xaaaa0001, enabledOfSkin7], texts: [null, null, null] },
        { rowId: HUD_LIST_DEFAULT_ROW, cells: [0, 0x61bf1fd2, 1], texts: [null, null, null] },
      ],
    },
  };
}

function status(dplid: number): GuiPackStatus {
  return {
    dplid,
    source: "dplcache",
    typeField: 1000,
    fileCount: 3,
    name: null,
    folderPath: null,
    structureJsonPath: null,
    fhm2dPath: null,
    previewNutexbPath: null,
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
      case "read_gui_table":
        return hudList(1);
      case "resolve_gui_packs":
        return (args.dplids as number[]).map(status);
      case "write_gui_table":
        return hudList(0);
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });
});

function renderView() {
  const onUnsavedChanges = vi.fn();
  render(
    <GuiFieldTableView
      variant="hud-skins"
      folderPath="D:/ws"
      isActive
      onUnsavedChanges={onUnsavedChanges}
      workspaceDocument={DEFAULT_TEST_EDITOR_WORKSPACE}
    />,
  );
  return onUnsavedChanges;
}

describe("GuiFieldTableView (battle HUD skins)", () => {
  it("locks the default skin on and saves an enabled-flag change", async () => {
    const user = userEvent.setup();
    const onUnsavedChanges = renderView();
    const defaultSkin = await screen.findByRole("checkbox", { name: "Enabled for number 0" });
    const skin7 = screen.getByRole("checkbox", { name: "Enabled for number 7" });
    expect(defaultSkin).toBeDisabled();
    await waitFor(() => expect(skin7).toBeEnabled());

    await user.click(skin7);
    expect(onUnsavedChanges).toHaveBeenLastCalledWith(true);
    expect(screen.getByText("1 changed cells")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("write_gui_table", {
        tableId: "hud-list",
        structureJsonPath: STRUCTURE_JSON,
        edits: [{ rowId: 0x20, fieldHash: ENABLED_FIELD, value: 0 }],
        context: { workspaceRoot: "D:/ws", dplCachePath: "D:/dpl", obModPath: null },
      }),
    );
    await waitFor(() => expect(onUnsavedChanges).toHaveBeenLastCalledWith(false));
  });

  it("repacks hud_list on its own and waits for unsaved skin edits", async () => {
    const user = userEvent.setup();
    const onRequestFhm2dRepack = vi.fn();
    render(
      <GuiFieldTableView
        variant="hud-skins"
        folderPath="D:/ws"
        isActive
        onRequestFhm2dRepack={onRequestFhm2dRepack}
        workspaceDocument={DEFAULT_TEST_EDITOR_WORKSPACE}
      />,
    );
    const skin7 = await screen.findByRole("checkbox", { name: "Enabled for number 7" });
    await user.click(screen.getByRole("button", { name: "Repack table" }));
    expect(onRequestFhm2dRepack).toHaveBeenCalledWith({ packKey: "hud_list" });

    await waitFor(() => expect(skin7).toBeEnabled());
    await user.click(skin7);
    expect(screen.getByRole("button", { name: "Repack table" })).toBeDisabled();
  });

  it("shows an empty state for a filter with no match and clears it", async () => {
    const user = userEvent.setup();
    renderView();
    await screen.findByRole("checkbox", { name: "Enabled for number 7" });

    await user.type(screen.getByPlaceholderText("Search number, row id, name or pack"), "no such pack");
    expect(await screen.findByText("No row matches the filter.")).toBeInTheDocument();
    expect(screen.getByText("0 shown")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Clear filter" }));
    expect(await screen.findByRole("checkbox", { name: "Enabled for number 7" })).toBeInTheDocument();
    expect(screen.queryByText("No row matches the filter.")).not.toBeInTheDocument();
  });
});
