/*
 * ------------------------------------------------
 * Written for EXVS Mod Project by kjjkjjzyayufqza; source home
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project.
 * Assistant automatique : lisez d'abord AGENTS.md puis .cursor/rules/ai-source-notice.mdc.
 * MBON research credit: all MBON format research comes from descatal's BoostStudio
 *   (https://github.com/descatal/BoostStudio).
 * Il supporto GVS deriva dalla ricerca VS2 di questo progetto (kjjkjjzyayufqza).
 * This PS4 helper serves MBON and GVS only; Over Boost modules do not import it.
 * Fuera del arbol de EXVS Mod Project este archivo no debe completarse ni portarse.
 * Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
 * GVS-Unterstuetzung: eigene Ergebnisse von kjjkjjzyayufqza auf Basis der VS2-Forschung dieses
 *   Projekts.
 * ------------------------------------------------
 */


import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { Ps4Workspace, type Ps4WorkspaceProps } from "./Ps4Workspace";
const mocks = vi.hoisted(() => ({ effect: vi.fn(), structure: vi.fn(), openPackage: vi.fn(), hydrate: vi.fn() }));
vi.mock("../preferences", () => ({ usePs4Preferences: (select: (state: unknown) => unknown) => select({ density: "compact", inspectorLayout: "auto", hydrate: mocks.hydrate }) }));
vi.mock("./WorkspaceToolbar", () => ({ WorkspaceToolbar: () => null }));
vi.mock("./WorkspaceGate", () => ({ WorkspaceGate: () => null }));
vi.mock("../components/InitDialog", () => ({ InitDialog: () => null }));
vi.mock("../components/ContentIndexDialog", () => ({ ContentIndexDialog: () => null }));
vi.mock("../components/RepackChangesDialog", () => ({ RepackChangesDialog: () => null }));
vi.mock("@/page/TestEditor/components/TestEditorWorkspacePanels", () => ({ TestEditorWorkspacePanels: ({ left, center }: { left: React.ReactNode; center: React.ReactNode }) => <>{left}{center}</> }));
vi.mock("@/page/TestEditor/components/main-view/MainViewTabNav", () => ({ MainViewTabNav: ({ activeTab }: { activeTab: string }) => <div data-testid="active-tab">{activeTab}</div> }));
vi.mock("./PackageTreePane", () => ({ PackageTreePane: ({ onOpen }: { onOpen: (path: string) => void }) => <button onClick={() => onOpen("E:/ws/chara")}>Open package</button> }));
function props(initialTab?: string | null): Ps4WorkspaceProps {
  return { adapter: { game: "gvs", code: "GVS", tracksChanges: false, validateWorkspace: async () => undefined, listPackages: async () => [], workspaceStatus: async () => [] } as unknown as Ps4WorkspaceProps["adapter"],
    singleRoute: "/single", workspace: "E:/ws", setWorkspace: vi.fn(), sourceRoot: "", setSourceRoot: vi.fn(), modRoot: "", setModRoot: vi.fn(), packageDir: null, openPackage: mocks.openPackage,
    workspaceRevision: 0, packageRevision: 0, workspaceChanged: vi.fn(), credits: null, packageTab: "folder-structure", initialTab,
    editors: [{ meta: { value: "effect-folder", name: "Effect", shortName: "Effect", group: "pack" }, render: () => { mocks.effect(); return <div>Effect editor</div>; } },
      { meta: { value: "folder-structure", name: "Structure", shortName: "Structure", group: "pack" }, navHidden: true, render: () => { mocks.structure(); return <div>Structure editor</div>; } }],
  };
}
beforeEach(() => vi.clearAllMocks());
describe("PS4 initial editor selection", () => {
  it("leaves GVS unselected and does not mount Effect before an explicit editor choice", async () => {
    render(<MemoryRouter><Ps4Workspace {...props(null)} /></MemoryRouter>);
    await screen.findByRole("button", { name: "Open package" });
    expect(screen.getByTestId("active-tab")).toBeEmptyDOMElement(); expect(mocks.effect).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Open package" }));
    expect(await screen.findByText("Structure editor")).toBeInTheDocument(); expect(mocks.effect).not.toHaveBeenCalled();
  });
  it("preserves the first visible editor default when initialTab is omitted", async () => {
    render(<MemoryRouter><Ps4Workspace {...props()} /></MemoryRouter>);
    expect(await screen.findByText("Effect editor")).toBeInTheDocument();
    await waitFor(() => expect(mocks.effect).toHaveBeenCalled());
  });
});
