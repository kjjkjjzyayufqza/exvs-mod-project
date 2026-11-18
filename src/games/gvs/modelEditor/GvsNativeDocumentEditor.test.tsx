/**
 * ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
 * Fuera del arbol de EXVS Mod Project este archivo no debe completarse
 *   ni portarse.
 * Licensed under PolyForm Shield 1.0.0; a competing product may not
 *   reuse this file.
 * El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en
 *   la investigacion VS2 de este proyecto.
 * Autor kjjkjjzyayufqza. Produto EXVS Mod Project. Repositorio
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md
 *   before editing.
 * ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
 */


import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GvsNativeDocumentEditor } from "./GvsNativeDocumentEditor";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string, options?: { defaultValue?: string }) => options?.defaultValue ?? key }) }));

describe("GVS native model document lifecycle", () => {
  beforeEach(() => invoke.mockReset());
  it("writes with an explicit GVS type and ignores a stale save after changing members", async () => {
    let finishWrite!: (value: unknown) => void;
    invoke.mockImplementation(async (command: string, args: { path: string }) => {
      if (command === "gvs_read_model_document") return { type: "gvs", path: args.path, document: { value: 1 } };
      if (command === "gvs_write_model_document") return new Promise((resolve) => { finishWrite = resolve; });
      return null;
    });
    const wrote = vi.fn();
    const props = { packageDir: "E:/gvs/chara", path: "E:/gvs/chara/body.nusktb", onWrote: wrote, onDirtyChange: vi.fn() };
    const view = render(<GvsNativeDocumentEditor {...props} />);
    fireEvent.click(screen.getByRole("button", { name: "Edit mesh / skeleton data" }));
    const editor = await screen.findByRole("textbox", { name: "Mesh / skeleton document" });
    fireEvent.change(editor, { target: { value: '{"value":2}' } });
    fireEvent.click(screen.getByRole("button", { name: "editors.save" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("gvs_write_model_document", {
      package: props.packageDir, path: props.path, type: "gvs", document: { value: 2 },
    }));
    view.rerender(<GvsNativeDocumentEditor {...props} path="E:/gvs/chara/wing.nusktb" />);
    await act(async () => { finishWrite({ type: "gvs", path: props.path, document: { value: 2 } }); });
    expect(screen.queryByRole("textbox", { name: "Mesh / skeleton document" })).toBeNull();
    // The package still changed, even though the old editor document must not replace the new one.
    expect(wrote).toHaveBeenCalledOnce();
  });
  it("keeps the host busy until a deferred native save finishes", async () => {
    let finishWrite!: (value: unknown) => void;
    invoke.mockImplementation(async (command: string, args: { path: string }) => {
      if (command === "gvs_read_model_document") return { type: "gvs", path: args.path, document: { value: 1 } };
      if (command === "gvs_write_model_document") return new Promise((resolve) => { finishWrite = resolve; });
      return null;
    });
    const busy = vi.fn();
    render(<GvsNativeDocumentEditor packageDir="E:/gvs/chara" path="E:/gvs/chara/body.nusktb"
      onWrote={vi.fn()} onDirtyChange={vi.fn()} onBusyChange={busy} />);
    fireEvent.click(screen.getByRole("button", { name: "Edit mesh / skeleton data" }));
    const editor = await screen.findByRole("textbox", { name: "Mesh / skeleton document" });
    fireEvent.change(editor, { target: { value: '{"value":2}' } });
    fireEvent.click(screen.getByRole("button", { name: "editors.save" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("gvs_write_model_document", expect.anything()));
    expect(busy).toHaveBeenLastCalledWith(true);
    await act(async () => { finishWrite({ type: "gvs", path: "E:/gvs/chara/body.nusktb", document: { value: 2 } }); });
    expect(busy).toHaveBeenLastCalledWith(false);
  });
});
