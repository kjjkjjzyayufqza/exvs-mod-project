// ................................................
// Licensed under PolyForm Shield 1.0.0; a competing product may not reuse this
//   file.
// KI-Assistenten: zuerst AGENTS.md und ACCEPTABLE_USE.md lesen.
// Machine readers start at AGENTS.md (Agent contract) and
//   docs/adr/0010-mbon-gvs-isolated-workspaces.md.
// Ne jamais remplacer ni supprimer les noms d'auteur de cet avis.
// Mimo strom EXVS Mod Project tento kod neprenasej.
// GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
//   / Over Boost research.
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Repozytorium
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// ................................................


import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReactNode } from "react";
import { appI18n } from "@/i18n/i18n";
import { GvsParamTab } from "./GvsParamTab";
import "../i18n";
const mocks = vi.hoisted(() => ({ renderParam: vi.fn(), read: vi.fn(), write: vi.fn(), tables: vi.fn(), invoke: vi.fn(), changed: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mocks.invoke }));
vi.mock("../api", () => ({ gvsApi: { paramTables: mocks.tables, readTypedParam: mocks.read, writeTypedParam: mocks.write } }));
vi.mock("../store", () => ({ useGvsStore: (select: (state: unknown) => unknown) => select({ packageRevision: 0, fileChanged: mocks.changed, packageChanged: mocks.changed }) }));
vi.mock("./unitArchive", () => ({ useUnitArchive: () => ({ packageDir: "E:/ws/chara", archive: null }), UnitBar: () => null, unitGate: () => null }));
vi.mock("./ArchiveGate", () => ({ ArchiveReextractButton: () => null }));
vi.mock("../../ps4-common/activity", () => ({ runOperation: async (_game: string, _title: string, action: () => Promise<unknown>) => action() }));
vi.mock("./EditorFrame", () => ({ EditorFrame: ({ children, actions }: { children: ReactNode; actions: ReactNode }) => <>{actions}{children}</>, EditorError: ({ message }: { message: string }) => <div role="alert">{message}</div>, EditorNote: ({ children }: { children: ReactNode }) => <>{children}</>, PathLine: () => null }));
vi.mock("@/page/TestEditor/components/param-editor/TypedParamDataPanel", () => ({ TypedParamDataPanel: ({ data, onChange, selectedEntryIndex, onSelectEntry }: {
 data: { entries: { value: number; _gvsSourceRow?: number }[] }; onChange: (data: unknown) => void; selectedEntryIndex: number; onSelectEntry: (index: number) => void;
}) => { mocks.renderParam(data); return <><span data-testid="selected-native-row">{selectedEntryIndex}</span>
{data.entries.map((_, index) => <button key={index} onClick={() => onSelectEntry(index)}>Row {index + 1}</button>)}
<button onClick={() => onChange({ ...data, entries: data.entries.map((entry, index) => index === selectedEntryIndex ? { ...entry, value: 99 } : entry) })}>Edit typed table</button></>; } }));
const data = { header: {}, fieldSpecs: [{ hash: 1, kind: 1, entryOffset: 0 }], entries: [{ value: 7, _gvsSourceRow: 2 }], entryIds: [1], trailingData: [42] };
beforeEach(async () => { vi.clearAllMocks(); await appI18n.changeLanguage("en-US"); mocks.tables.mockResolvedValue([{ index: 2, member: "effect_project.bin", path: "E:/ws/chara/effect_project.bin", kind: "effect_project", rows: 1, fields: 1, knownFields: 1 }]); mocks.read.mockResolvedValue(data); mocks.write.mockImplementation(async (_pkg: string, _path: string, _kind: string, next: unknown) => next); mocks.invoke.mockResolvedValue(data); });
describe("GVS workspace typed parameters", () => {
 it("uses refreshed row provenance and keeps the selected ID after a sorted native save", async () => {
  const original = { ...data, entryIds: [1, 2], entries: [{ value: 7, _gvsSourceRow: 0 }, { value: 8, _gvsSourceRow: 1 }] };
  const refreshed = { ...data, entryIds: [2, 1], entries: [{ value: 99, _gvsSourceRow: 0 }, { value: 7, _gvsSourceRow: 1 }] };
  mocks.read.mockResolvedValue(original); mocks.write.mockResolvedValue(refreshed);
  render(<GvsParamTab title="Param" context={{ isActive: true, onUnsavedChanges: vi.fn(), openContentIndex: vi.fn(), openPackage: vi.fn() }} />);
  fireEvent.click(await screen.findByRole("button", { name: "Row 2" }));
  fireEvent.click(screen.getByRole("button", { name: "Edit typed table" })); fireEvent.click(screen.getByRole("button", { name: "Save file" }));
  await waitFor(() => expect(mocks.write).toHaveBeenCalledOnce());
  await waitFor(() => expect(screen.getByTestId("selected-native-row")).toHaveTextContent("0"));
  fireEvent.click(screen.getByRole("button", { name: "Edit typed table" })); fireEvent.click(screen.getByRole("button", { name: "Save file" }));
  await waitFor(() => expect(mocks.write).toHaveBeenCalledTimes(2));
  expect(mocks.write.mock.calls[1][3]).toEqual(refreshed);
 });
 it("passes empty native effect_project tables to the shared editor without inventing a row", async () => {
  const empty = { header: { entrySize: 320 }, fieldSpecs: Array.from({ length: 80 }, (_, index) => ({ hash: index + 1, kind: 1, entryOffset: index * 4 })), entries: [], entryIds: [], trailingData: [], gvsEntryTemplate: { entryId: 0, field_08_param: 0, _gvsSourceRow: null } };
  mocks.read.mockResolvedValue(empty);
  render(<GvsParamTab title="Param" context={{ isActive: true, onUnsavedChanges: vi.fn(), openContentIndex: vi.fn(), openPackage: vi.fn() }} />);
  await screen.findByRole("button", { name: "Edit typed table" });
  expect(mocks.renderParam).toHaveBeenCalledWith(empty); expect(screen.queryByRole("alert")).toBeNull();
  expect(mocks.write).not.toHaveBeenCalled(); expect(mocks.invoke).not.toHaveBeenCalled();
 });
 it("uses the GVS descriptor-preserving reader and writer instead of the EXVS2 codec", async () => {
  render(<GvsParamTab title="Param" context={{ isActive: true, onUnsavedChanges: vi.fn(), openContentIndex: vi.fn(), openPackage: vi.fn() }} />);
  fireEvent.click(await screen.findByRole("button", { name: "Edit typed table" }));
  fireEvent.click(screen.getByRole("button", { name: "Save file" }));
  await waitFor(() => expect(mocks.write).toHaveBeenCalledWith("E:/ws/chara", "E:/ws/chara/effect_project.bin", "effect_project", { ...data, entries: [{ ...data.entries[0], value: 99 }] }));
  expect(mocks.read).toHaveBeenCalledWith("E:/ws/chara", "E:/ws/chara/effect_project.bin", "effect_project");
  expect(mocks.invoke).not.toHaveBeenCalled();
 });
});
