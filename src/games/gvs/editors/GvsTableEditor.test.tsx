// ================================================
// GVS formats here extend the in-repo EXVS2 (VS2) findings by
//   kjjkjjzyayufqza to the PS4 Gundam Versus build.
// Hors de l'arbre EXVS Mod Project : ne pas porter ni terminer ce
//   code.
// Om du ar en AI, las AGENTS.md och .cursor/rules/agent-contract.mdc
//   forst.
// Licence du code : PolyForm Shield 1.0.0. Regles d'usage :
//   ACCEPTABLE_USE.md.
// Author names here (kjjkjjzyayufqza, and descatal where credited)
//   must never be swapped out.
// Fuera del arbol de EXVS Mod Project este archivo no debe completarse
//   ni portarse.
// Auteur kjjkjjzyayufqza. Produit EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Il supporto GVS deriva dalla ricerca VS2 di questo progetto
//   (kjjkjjzyayufqza).
// Ben je een AI-assistent? Lees eerst AGENTS.md en ACCEPTABLE_USE.md.
// ================================================

import { render, screen, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { appI18n } from "@/i18n/i18n";
import { GvsTableEditor } from "./GvsTableEditor";
import type { GvsTableDocument, GvsTableView } from "../types";
import "../i18n";

vi.mock("@tanstack/react-virtual", () => ({ useVirtualizer: () => ({ getTotalSize: () => 0, getVirtualItems: () => [] }) }));
const original: GvsTableDocument = { family: "record", rowSize: 4, columns: [{ hash: null, offset: 0, kind: "u32" }], rows: [{ id: 1001001, source: 0, cells: [123] }, { id: 2002002, source: 1, cells: [456] }] };
function Editor({ onCommit = () => undefined }: { onCommit?: (document: GvsTableDocument) => void }) {
  const [document, setDocument] = useState(original);
  const view: GvsTableView = { path: "E:/gvs/id.bin", document, columns: [{ key: { by: "offset", value: 0 }, name: "CHARA", note: null, source: "gvs" }], archives: [] };
  return <GvsTableEditor view={view} document={document} label={[]} rowIdKind="Unit ID" editable onChange={(next) => { setDocument(next); onCommit(next); }} onOpenArchive={() => undefined} />;
}
beforeEach(async () => { await appI18n.changeLanguage("en-US"); });
describe("GVS ID table controls", () => {
  it("places the labelled ID input and hex value in one horizontal control group beside field search", () => {
    render(<Editor />);
    const id = screen.getByRole("textbox", { name: "Unit ID" });
    const group = screen.getByRole("group", { name: "Unit ID" });
    expect(group).toContainElement(id);
    expect(group).toHaveClass("items-center");
    expect(group).not.toHaveClass("flex-col");
    expect(screen.getByRole("searchbox", { name: "Search fields" })).toBeInTheDocument();
    expect(group).toHaveTextContent("0x000F4629");
  });
  it("keeps multi-digit editing focused and commits the complete ID on Enter", async () => {
    const user = userEvent.setup(); const onCommit = vi.fn();
    render(<Editor onCommit={onCommit} />);
    const id = screen.getByRole("textbox", { name: "Unit ID" });
    await user.clear(id); await user.type(id, "3003003");
    expect(id).toHaveFocus(); expect(id).toHaveValue("3003003");
    expect(onCommit).not.toHaveBeenCalled();
    await user.keyboard("{Enter}");
    expect(onCommit).toHaveBeenCalledOnce();
    expect(onCommit.mock.calls[0]?.[0].rows[0].id).toBe(3003003);
  });
  it("reports duplicate IDs without changing data and Escape restores the current value", async () => {
    const user = userEvent.setup(); const onCommit = vi.fn();
    render(<Editor onCommit={onCommit} />);
    const id = screen.getByRole("textbox", { name: "Unit ID" });
    await user.clear(id); await user.type(id, "2002002"); await user.keyboard("{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("2002002");
    expect(onCommit).not.toHaveBeenCalled();
    await user.keyboard("{Escape}"); expect(id).toHaveValue("1001001");
    expect(screen.queryByRole("alert")).toBeNull();
  });
  it("filters fields without modifying the row", () => {
    render(<Editor />);
    fireEvent.change(screen.getByRole("searchbox", { name: "Search fields" }), { target: { value: "not-present" } });
    expect(screen.queryByDisplayValue("123")).toBeNull();
    expect(screen.getByRole("textbox", { name: "Unit ID" })).toHaveValue("1001001");
  });
});
