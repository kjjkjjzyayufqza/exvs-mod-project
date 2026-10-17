import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GuiPackStatus } from "@/services/guiPacks/guiPackTypes";
import { GuiPackCandidateList } from "./GuiPackCandidateList";
import type { GuiPackCandidate } from "./guiPackViewModel";

const VISIBLE_ROWS = 3;

vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 56,
    measure: () => {},
    getVirtualItems: () =>
      Array.from({ length: Math.min(count, VISIBLE_ROWS) }, (_, index) => ({
        index,
        key: index,
        size: 56,
        start: index * 56,
      })),
  }),
}));

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const context = { workspaceRoot: "D:/ws", dplCachePath: "D:/dpl", obModPath: null };

function candidate(dplid: number): GuiPackCandidate {
  return { dplid, name: `pack_${dplid}`, packagePath: null, inWorkspace: false, previewNutexbPath: null };
}

function packStatus(dplid: number): GuiPackStatus {
  return {
    dplid,
    source: "dplcache",
    typeField: dplid === 2 ? 31 : 1000,
    fileCount: 3,
    name: null,
    folderPath: null,
    structureJsonPath: null,
    fhm2dPath: null,
    previewNutexbPath: null,
  };
}

describe("GuiPackCandidateList", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (command: string, args: { dplids: number[] }) => {
      if (command !== "resolve_gui_packs") throw new Error(`unexpected command ${command}`);
      return args.dplids.map(packStatus);
    });
  });

  it("resolves pack statuses only for the rows on screen", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(
      <GuiPackCandidateList
        candidates={Array.from({ length: 50 }, (_, index) => candidate(index + 1))}
        context={context}
        selectedDplid={null}
        requiredType={1000}
        onSelect={onSelect}
      />,
    );

    await waitFor(() => expect(invokeMock).toHaveBeenCalledTimes(1));
    expect(invokeMock.mock.calls[0][1].dplids.sort()).toEqual([1, 2, 3]);
    expect(await screen.findByText("Wrong pack type; this column needs type 1000.")).toBeInTheDocument();
    expect(screen.queryByText("pack_4")).not.toBeInTheDocument();

    await user.click(screen.getByText("pack_3"));
    expect(onSelect).toHaveBeenCalledWith(expect.objectContaining({ dplid: 3 }));
  });

  it("says when nothing matches", () => {
    render(
      <GuiPackCandidateList candidates={[]} context={context} selectedDplid={null} onSelect={() => {}} />,
    );
    expect(screen.getByText("No pack matches.")).toBeInTheDocument();
    expect(invokeMock).not.toHaveBeenCalled();
  });
});
