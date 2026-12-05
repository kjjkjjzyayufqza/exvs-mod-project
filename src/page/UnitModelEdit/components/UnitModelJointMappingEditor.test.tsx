import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { beforeAll, describe, expect, it } from "vitest";
import { appI18n } from "@/i18n/i18n";
import {
  UnitModelJointMappingEditor,
  validateUnitModelJointMapping,
} from "./UnitModelJointMappingEditor";

const plan = {
  rows: [
    { boneName: "toe", hashId: 0x20, inherited: true },
    { boneName: "toe", hashId: 0x44, inherited: true },
    { boneName: "new_fin", hashId: 2, inherited: false },
    { boneName: "new_tail", hashId: 3, inherited: false },
  ],
  reservedIds: [1, 0x20, 0x44],
};

beforeAll(async () => { await appI18n.changeLanguage("en-US"); });

describe("validateUnitModelJointMapping", () => {
  it("keeps inherited aliases and accepts an unsigned hexadecimal edit", () => {
    const result = validateUnitModelJointMapping(plan, { 0: "FE", 2: "0XFFFFFFFF" });
    expect(result.rows).toEqual([
      { boneName: "toe", hashId: 0x20 },
      { boneName: "toe", hashId: 0x44 },
      { boneName: "new_fin", hashId: 0xffffffff },
      { boneName: "new_tail", hashId: 3 },
    ]);
  });

  it("rejects an ID from a removed bone", () => {
    const result = validateUnitModelJointMapping(plan, { 2: "01" });
    expect(result.rows).toBeNull();
    expect(result.errors.get(2)).toBe("reserved");
  });

  it("marks both new bones that use the same numeric ID", () => {
    const result = validateUnitModelJointMapping(plan, { 2: "0x00000003" });
    expect(result.rows).toBeNull();
    expect(result.errors).toEqual(new Map([[2, "duplicate"], [3, "duplicate"]]));
  });

  it.each(["", "0x", "0x100000000", "00000000", "-1", "bad!"])("rejects invalid new IDs (%j)", (text) => {
    const result = validateUnitModelJointMapping(plan, { 2: text });
    expect(result.rows).toBeNull();
    expect(result.errors.get(2)).toBe("invalid");
  });
});

describe("UnitModelJointMappingEditor", () => {
  it("shows inherited aliases and identifies newly assigned fields with text and yellow borders", () => {
    render(<UnitModelJointMappingEditor plan={plan} edits={{}} onEdit={() => {}} />);
    expect(screen.getByText("0x00000020")).toBeVisible();
    expect(screen.getByText("0x00000044")).toBeVisible();
    expect(screen.getAllByRole("textbox")).toHaveLength(2);
    expect(screen.getAllByText("New ID")).toHaveLength(2);
    expect(screen.getByRole("textbox", { name: "Joint ID for new_fin" }))
      .toHaveClass("border-yellow-600");
  });

  it("describes a conflicting field and clears the error after correction", () => {
    function Editor() {
      const [edits, setEdits] = useState<Record<number, string>>({});
      return <UnitModelJointMappingEditor plan={plan} edits={edits} onEdit={(i, v) => setEdits({ ...edits, [i]: v })} />;
    }
    render(<Editor />);
    const field = screen.getByRole("textbox", { name: "Joint ID for new_fin" });
    fireEvent.change(field, { target: { value: "01" } });
    expect(field).toBeInvalid();
    expect(field).toHaveAccessibleDescription("This ID is reserved by the original JNTTBL.");
    fireEvent.change(field, { target: { value: "04" } });
    expect(field).toBeValid();
    expect(field).toHaveValue("04");
  });
});
