import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { GuiPackStatus } from "@/services/guiPacks/guiPackTypes";
import { GuiPackCell } from "./GuiPackCell";

function status(overrides: Partial<GuiPackStatus>): GuiPackStatus {
  return {
    dplid: 0x61bf1fd2,
    source: "dplcache",
    typeField: 1000,
    fileCount: 3,
    name: null,
    folderPath: null,
    structureJsonPath: null,
    fhm2dPath: "D:/dpl/0x61BF1FD2.fhm2d",
    previewNutexbPath: null,
    ...overrides,
  };
}

function renderCell(props: Partial<Parameters<typeof GuiPackCell>[0]> = {}) {
  const handlers = { onRepoint: vi.fn(), onClone: vi.fn(), onOpenTextures: vi.fn() };
  render(
    <GuiPackCell
      dplid={0x61bf1fd2}
      status={status({})}
      requiredType={1000}
      allowZero={false}
      changed={false}
      thumbSize={96}
      {...handlers}
      {...props}
    />,
  );
  return handlers;
}

describe("GuiPackCell", () => {
  it("shows the pack id and source and runs the row actions", async () => {
    const user = userEvent.setup();
    const handlers = renderCell();
    expect(screen.getByText("0x61BF1FD2")).toBeInTheDocument();
    expect(screen.getByText(/dplcache/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Repoint to another pack" }));
    await user.click(screen.getByRole("button", { name: "Clone and repoint" }));
    await user.click(screen.getByRole("button", { name: "Edit textures" }));
    expect(handlers.onRepoint).toHaveBeenCalledOnce();
    expect(handlers.onClone).toHaveBeenCalledOnce();
    expect(handlers.onOpenTextures).toHaveBeenCalledOnce();
  });

  it("explains a pack of the wrong type", () => {
    renderCell({ status: status({ typeField: 31 }) });
    expect(screen.getByText("Wrong pack type; this column needs type 1000.")).toBeInTheDocument();
  });

  it("offers only repoint for a missing pack", () => {
    renderCell({ status: status({ source: "missing", typeField: null }) });
    expect(screen.getByRole("button", { name: "Repoint to another pack" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Clone and repoint" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Edit textures" })).toBeDisabled();
  });

  it("marks an empty stub pack and has no textures to open", () => {
    renderCell({ status: status({ fileCount: 0 }) });
    expect(screen.getByText("Empty pack: it lists no files")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit textures" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Repoint to another pack" })).toBeEnabled();
  });

  it("locks repoint and clone on a read-only row but keeps textures", () => {
    renderCell({ editDisabled: true });
    expect(screen.getByRole("button", { name: "Repoint to another pack" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Clone and repoint" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Edit textures" })).toBeEnabled();
  });

  it("shows an empty slot when zero is allowed", () => {
    renderCell({ dplid: 0, status: status({ dplid: 0, source: "empty", typeField: null }), allowZero: true });
    expect(screen.getByText("No pack")).toBeInTheDocument();
    expect(screen.queryByText(/not allowed/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit textures" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Repack this pack" })).not.toBeInTheDocument();
  });

  it("repacks an extracted workspace pack from the row", async () => {
    const user = userEvent.setup();
    const onRepack = vi.fn();
    renderCell({
      onRepack,
      status: status({
        source: "workspace",
        folderPath: "D:/ws/009gui/hud_000",
        structureJsonPath: "D:/ws/009gui/hud_000_structure.json",
      }),
    });
    await user.click(screen.getByRole("button", { name: "Repack this pack" }));
    expect(onRepack).toHaveBeenCalledOnce();
  });
});
