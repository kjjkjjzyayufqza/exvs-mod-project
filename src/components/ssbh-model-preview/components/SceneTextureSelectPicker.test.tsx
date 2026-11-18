import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NumatbTextureOptionsProvider } from "../numatbTextureOptionsContext";
import { SceneTextureSelectPicker } from "@/page/SceneEdit/components/SceneTextureSelectPicker";
import {
  useSceneTextureManagerStore,
  type TextureManagerEntry,
} from "@/page/SceneEdit/store/sceneTextureManagerStore";

function makeEntry(
  overrides: Partial<TextureManagerEntry> = {},
): TextureManagerEntry {
  return {
    id: overrides.id ?? "tex-1",
    filename: overrides.filename ?? "stage_wall_alb.nutexb",
    status: overrides.status ?? "existing",
    scope: overrides.scope ?? "model",
    infoCategory: overrides.infoCategory ?? null,
    format: overrides.format ?? "BC7_UNORM",
    width: overrides.width ?? 256,
    height: overrides.height ?? 256,
    sizeBytes: overrides.sizeBytes ?? 1024,
    referencedBy: overrides.referencedBy ?? [],
    thumbnailDataUrl: overrides.thumbnailDataUrl ?? null,
    nutexbPath:
      overrides.nutexbPath ?? `memory://stage/textures/${overrides.filename ?? "stage_wall_alb.nutexb"}`,
    sourceImagePath: overrides.sourceImagePath ?? null,
  };
}

describe("SceneTextureSelectPicker interaction", () => {
  beforeEach(() => act(() => useSceneTextureManagerStore.getState().clear()));
  afterEach(() => act(() => useSceneTextureManagerStore.getState().clear()));

  it("opens all suggestions while preserving the committed relative-path selection", () => {
    useSceneTextureManagerStore.getState().setEntries([
      makeEntry({ id: "body", filename: "body_alb.nutexb" }),
      makeEntry({ id: "normal", filename: "body_nrm.nutexb" }),
    ]);
    render(<SceneTextureSelectPicker value="../../textures/body_alb" paramId="Texture1" onChange={vi.fn()} />);
    fireEvent.focus(screen.getByRole("combobox"));
    expect(screen.getByRole("option", { name: "body_alb" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("option", { name: "body_nrm" })).toBeInTheDocument();
  });

  it("highlights options with arrows and commits the active candidate with Enter", () => {
    const onChange = vi.fn();
    useSceneTextureManagerStore.getState().setEntries([
      makeEntry({ id: "body", filename: "body_alb.nutexb" }),
      makeEntry({ id: "normal", filename: "body_nrm.nutexb" }),
    ]);
    render(<SceneTextureSelectPicker value="" paramId="Texture1" onChange={onChange} />);
    const input = screen.getByRole("combobox");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    let active = screen.getByRole("option", { name: "body_alb" });
    expect(input).toHaveAttribute("aria-activedescendant", active.id);
    expect(active).toHaveAttribute("data-highlighted");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    active = screen.getByRole("option", { name: "body_nrm" });
    expect(input).toHaveAttribute("aria-activedescendant", active.id);
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onChange).toHaveBeenLastCalledWith("body_nrm");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("filters without changing the committed selection and supports pointer highlight", () => {
    const onChange = vi.fn();
    useSceneTextureManagerStore.getState().setEntries([
      makeEntry({ id: "body", filename: "body_alb.nutexb" }),
      makeEntry({ id: "normal", filename: "body_nrm.nutexb" }),
    ]);
    render(<SceneTextureSelectPicker value="../../textures/body_alb" paramId="Texture1" onChange={onChange} />);
    const input = screen.getByRole("combobox");
    fireEvent.focus(input);
    fireEvent.change(input, { target: { value: "nrm" } });
    const normal = screen.getByRole("option", { name: "body_nrm" });
    fireEvent.mouseMove(normal);
    expect(normal).toHaveAttribute("data-highlighted");
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.change(input, { target: { value: "" } });
    expect(screen.getByRole("option", { name: "body_alb" })).toHaveAttribute("aria-selected", "true");
    fireEvent.click(screen.getByRole("option", { name: "body_nrm" }));
    expect(onChange).toHaveBeenLastCalledWith("body_nrm");
  });

  it("keeps the input unobscured and dismisses on outside mouse down", () => {
    render(<><SceneTextureSelectPicker value="" paramId="Texture1" onChange={vi.fn()} /><button>Outside</button></>);
    fireEvent.focus(screen.getByRole("combobox"));
    expect(document.querySelector('div[aria-hidden="true"].inset-0')).toBeNull();
    fireEvent.mouseDown(screen.getByRole("button", { name: "Outside" }));
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("keeps GVS manifest paths distinct and commits the selected path", () => {
    const entries = [
      makeEntry({ id: "a", filename: "textures/3.nutexb" }),
      makeEntry({ id: "b", filename: "textures_2/3.nutexb" }),
    ];
    const onChange = vi.fn();
    render(
      <NumatbTextureOptionsProvider value={{ entries, recentEntryIds: [], preserveTexturePaths: true }}>
        <SceneTextureSelectPicker value={"textures_2\\3.nutexb"} paramId="Texture1" onChange={onChange} />
      </NumatbTextureOptionsProvider>,
    );
    fireEvent.focus(screen.getByRole("combobox"));
    expect(screen.getByRole("option", { name: "textures_2/3" })).toHaveAttribute("aria-selected", "true");
    fireEvent.click(screen.getByRole("option", { name: "textures/3" }));
    expect(onChange).toHaveBeenLastCalledWith("textures/3");
  });

  it.each(["../../textures/body_alb", "../../../share/textures/body_alb", "/002chara/share/textures/body_alb"])("highlights stock GVS alias %s while preserving its editable text", (value) => {
    const entries = [makeEntry({ id: "body", filename: "body_alb.nutexb" })];
    render(
      <NumatbTextureOptionsProvider value={{ entries, recentEntryIds: [], preserveTexturePaths: true }}>
        <SceneTextureSelectPicker value={value} paramId="Texture1" onChange={vi.fn()} />
      </NumatbTextureOptionsProvider>,
    );
    const input = screen.getByRole("combobox") as HTMLInputElement;
    fireEvent.focus(input);
    expect(screen.getByRole("option", { name: "body_alb" })).toHaveAttribute("aria-selected", "true");
    expect(input.value).toBe(value);
    fireEvent.mouseDown(input);
    input.setSelectionRange(0, value.length);
    expect(input.selectionEnd! - input.selectionStart!).toBe(value.length);
    expect(screen.getByRole("listbox")).toBeInTheDocument();
  });

  it("keeps the default EXVS2 basename commit for a typed absolute path", () => {
    const onChange = vi.fn();
    render(<SceneTextureSelectPicker value="" paramId="Texture1" onChange={onChange} />);
    const input = screen.getByRole("combobox");
    fireEvent.change(input, { target: { value: "E:\\model\\textures\\body_alb.nutexb" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onChange).toHaveBeenLastCalledWith("body_alb");
  });

  it("does not inspect every texture for closed pickers", () => {
    const filename = vi.fn(() => "body_alb.nutexb");
    const entry = makeEntry();
    Object.defineProperty(entry, "filename", { get: filename });
    useSceneTextureManagerStore.setState({ entries: [entry] });
    render(<SceneTextureSelectPicker value="" paramId="Texture1" onChange={vi.fn()} />);
    expect(filename).not.toHaveBeenCalled();
    fireEvent.focus(screen.getByRole("combobox"));
    expect(screen.getByRole("option", { name: "body_alb" })).toBeInTheDocument();
  });
});

