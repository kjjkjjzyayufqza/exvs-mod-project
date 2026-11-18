import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TypedParamDataPanel } from "./TypedParamDataPanel";
import type { TypedParamFile } from "./typedParamTypes";

vi.mock("@tanstack/react-virtual", () => ({ useVirtualizer: ({ count }: { count: number }) => ({
  getTotalSize: () => count * 104,
  getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, key: index, start: index * 104, size: 104 })),
  measureElement: vi.fn(), scrollToIndex: vi.fn(),
}) }));

describe("GVS parameter provenance in the shared editor", () => {
  it("shows editable fields and the entry ID while keeping source provenance internal", () => {
    const data: TypedParamFile = { header: { entrySize: 4 }, fieldSpecs: [{ kind: 1, entryOffset: 0 }], entryIds: [10], entries: [{ entryId: 10, _gvsSourceRow: 7, damage: 80 }], trailingData: [] };
    const { container } = render(<TypedParamDataPanel fileType="armsparam" data={data} selectedEntryIndex={0} onSelectEntry={() => undefined} onChange={() => undefined} />);
    expect(container.textContent).not.toMatch(/_gvsSourceRow|gvs source row/i);
    expect(screen.getByDisplayValue("80")).toBeInTheDocument();
    expect(screen.getByDisplayValue("10")).toBeInTheDocument();
    expect(data.entries[0]?._gvsSourceRow).toBe(7);
  });
  it("creates the first GVS row from native descriptors when the table is empty", () => {
    const onChange = vi.fn();
    const data: TypedParamFile & { gvsEntryTemplate: Record<string, number | null> } = {
      header: { entrySize: 8 }, fieldSpecs: [{ hash: 0x0a215564, kind: 1, entryOffset: 0 }, { hash: 0x11111111, kind: 1, entryOffset: 4 }],
      entryIds: [], entries: [], trailingData: [],
      gvsEntryTemplate: { entryId: 0, _gvsSourceRow: null, nativeFlags: 0, nativeCount: 0 },
    };
    render(<TypedParamDataPanel fileType="effect_project" data={data} selectedEntryIndex={0} onSelectEntry={() => undefined} onChange={onChange} />);
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(onChange).toHaveBeenCalledOnce();
    expect(onChange.mock.calls[0]?.[0].entries).toEqual([{ entryId: 1, _gvsSourceRow: null, nativeFlags: 0, nativeCount: 0 }]);
    expect(data.entries).toHaveLength(0);
  });
});
