/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { appI18n } from "@/i18n/i18n";
import { KeepAliveProvider } from "@/layout/KeepAliveContext";
import { UNIT_MODEL_EDIT_ROUTE_URL } from "./constants";

vi.hoisted(() => {
  class ResizeObserverStub {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  globalThis.ResizeObserver = ResizeObserverStub as unknown as typeof ResizeObserver;
});

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invokeMock(...args) }));
vi.mock("@tauri-apps/plugin-fs", () => ({
  exists: vi.fn(async () => true),
  readTextFile: vi.fn(async () =>
    JSON.stringify({
      Magic: 10,
      SubFileData: [{ fileIndex: 0, fileType: ".numdlb", fileBaseName: "body", fileUrl: "models/body/body.numdlb" }],
      SubFileStructure: [
        { type: "Folder", unk2: "", unk3: 0, unk5: 0 },
        { type: "Item", fileIndex: 0, unk2: "40000000", unk3: 0, Name: "body" },
        { type: "EndMark", endMarkCount: 1 },
      ],
    }),
  ),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ revealItemInDir: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/plugin-store", () => ({
  Store: {
    load: vi.fn(async () => ({
      get: vi.fn(async () => undefined),
      set: vi.fn(async () => undefined),
      save: vi.fn(async () => undefined),
    })),
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => "E:\\exvs2\\wing"),
  confirm: vi.fn(async () => false),
}));

import UnitModelEdit from "./page";

const CHARA = "E:\\gvs\\002chara\\001gundam";
const EFFECT = "E:\\gvs\\006effect\\001gundam";
const SOUND = "E:\\gvs\\090sound\\001gundam";

const unit = {
  unitId: 1001001,
  modelNumber: "RX-78-2",
  chara: { hash: 0x7c45e54c, hashName: "7C45E54C", relativeDir: "002chara/001gundam", title: "Gundam", packages: [CHARA], source: null },
  effect: { hash: 0x871e708b, hashName: "871E708B", relativeDir: "006effect/001gundam", title: null, packages: [EFFECT], source: null },
  sound: { hash: 0xbc0158d5, hashName: "BC0158D5", relativeDir: "090sound/001gundam", title: null, packages: [SOUND], source: null },
};

const bundle = {
  bundle: {
    members: [
      { index: 0, path: "00/body.numshb", group: "model", paramField: null, motionFrame: null },
      { index: 1, path: "00/body.nutexb", group: "model", paramField: null, motionFrame: null },
      { index: 2, path: "0549.bin", group: "param", paramField: { rowId: 1, column: 0, value: 7 }, motionFrame: null },
      { index: 3, path: "00/idle.nuanmb", group: "motion", paramField: null, motionFrame: 39 },
      { index: 4, path: "0526.shl", group: "other", paramField: null, motionFrame: null },
    ],
    counts: { model: 2, param: 1, motion: 1, other: 1 },
  },
  preview: [{ mesh: "00/body.numshb", name: "body", vertices: 3, texture: "body_diffuse", textureMember: "00/body.nutexb" }],
  features: [{ index: 4, path: "0.bscex", role: "msc", summary: "4 entries" }],
};

function renderEditor() {
  return render(
    <KeepAliveProvider activeMatchedUrl={UNIT_MODEL_EDIT_ROUTE_URL}>
      <UnitModelEdit />
    </KeepAliveProvider>,
  );
}

describe("Unit Model Editor GVS mode", () => {
  beforeEach(async () => {
    await appI18n.changeLanguage("en-US");
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "gvs_units") return [unit];
      if (command === "gvs_model_bundle") return bundle;
      if (command === "analyze_unit_model_folder_migration") {
        return {
          modelRoot: "E:\\exvs2\\wing",
          structureJsonPath: "E:\\exvs2\\wing_structure.json",
          state: "current",
          canMigrate: false,
          reason: null,
          modelCount: 1,
          totalFiles: 1,
          plannedFileMoves: 0,
          plannedFileUrlUpdates: 0,
          warnings: [],
        };
      }
      if (command === "gvs_model_bundle_save_param") return 99;
      if (command === "gvs_model_bundle_write_motion") return 12.5;
      if (command === "gvs_model_bundle_replace_model") return 8;
      if (command === "gvs_model_bundle_replace_other") return 48;
      return null;
    });
  });

  it("opens a three-archive GVS character and writes only the first archive", async () => {
    const user = userEvent.setup();
    renderEditor();
    const fileButton = screen.getByRole("button", { name: /file/i });
    fileButton.focus();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByTestId("open-gvs-character"));
    await user.type(screen.getByLabelText("GVS workspace"), "E:\\gvs-ws");
    await user.click(screen.getByRole("button", { name: "Load character id table" }));
    await user.click(await screen.findByRole("button", { name: /1001001/ }));

    const session = screen.getByTestId("gvs-session");
    expect(session).toHaveAttribute("data-mode", "gvs");
    expect(screen.getByTestId("gvs-archive-chara")).toHaveTextContent("7C45E54C");
    expect(screen.getByTestId("gvs-archive-effect")).toHaveTextContent("871E708B");
    expect(screen.getByTestId("gvs-archive-sound")).toHaveTextContent("BC0158D5");
    expect(screen.getByTestId("gvs-archive-effect")).toHaveAttribute("data-saved", "false");
    expect(screen.getByTestId("gvs-archive-sound")).toHaveAttribute("data-saved", "false");
    expect(screen.getByTestId("gvs-workspace")).toHaveTextContent(CHARA);
    expect(screen.getByTestId("gvs-preview")).toHaveTextContent("body_diffuse");
    expect(screen.getByTestId("gvs-preview")).toHaveTextContent("00/body.nutexb");
    expect(screen.getByLabelText("Write motion clip")).toHaveValue("39");
    expect(screen.queryByRole("tab", { name: "Structure" })).toBeNull();
    expect(screen.queryByRole("tab", { name: "Textures" })).toBeNull();
    expect(screen.queryByRole("tab", { name: "Icons" })).toBeNull();

    await user.clear(screen.getByLabelText("Save param field"));
    await user.type(screen.getByLabelText("Save param field"), "99");
    await user.click(screen.getByTestId("gvs-save-param"));
    await user.clear(screen.getByLabelText("Write motion clip"));
    await user.type(screen.getByLabelText("Write motion clip"), "12.5");
    await user.click(screen.getByTestId("gvs-write-motion"));
    await user.type(screen.getByLabelText("Replace model member"), "E:\\swap.numshb");
    await user.click(screen.getByTestId("gvs-replace-model"));
    expect(screen.getByTestId("gvs-other")).toHaveTextContent("0.bscex");
    expect(screen.getByTestId("gvs-other")).toHaveTextContent("4 entries");
    await user.click(screen.getByRole("button", { name: /0\.bscex/ }));
    await user.type(screen.getByLabelText("Replace other member"), "E:\\swap.bscex");
    await user.click(screen.getByTestId("gvs-replace-other"));

    const packages = invokeMock.mock.calls
      .filter((call) => String(call[0]).startsWith("gvs_model_bundle"))
      .map((call) => (call[1] as { package: string }).package);
    expect(packages.length).toBeGreaterThan(0);
    expect(packages.every((path) => path === CHARA)).toBe(true);
    expect(invokeMock.mock.calls.some((call) => call[0] === "gvs_model_bundle_replace_other")).toBe(true);
    expect(packages).not.toContain(EFFECT);
    expect(packages).not.toContain(SOUND);
    expect(invokeMock).toHaveBeenCalledWith("gvs_units", { workspace: "E:\\gvs-ws", sourceRoot: null });
    expect(invokeMock.mock.calls.some((call) => call[0] === "gvs_extract")).toBe(false);
    expect(invokeMock.mock.calls.some((call) => call[0] === "gvs_repack")).toBe(false);
  });

  it("keeps the EXVS2 structure, texture, and icon path for an EXVS2 unit root", async () => {
    const user = userEvent.setup();
    renderEditor();
    const fileButton = screen.getByRole("button", { name: /file/i });
    fileButton.focus();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByRole("menuitem", { name: "Open model folder" }));
    expect(await screen.findByRole("tab", { name: "Structure" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Textures" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Icons" })).toBeInTheDocument();
    expect(document.body.textContent).toContain("wing");
    expect(screen.queryByTestId("gvs-session")).toBeNull();
  });

  it("extracts the character id table when units reports it missing", async () => {
    const user = userEvent.setup();
    const tableSource = "E:\\game\\archives\\03\\036B9E67.bin";
    let unitsCalls = 0;
    invokeMock.mockImplementation(async (command: string, args: { hashes?: number[] }) => {
      if (command === "gvs_units") {
        unitsCalls += 1;
        if (unitsCalls === 1) {
          throw new Error("extract the Character ID table (800etcetera/characteridtable) to resolve units");
        }
        return [unit];
      }
      if (command === "gvs_locate") {
        expect(args.hashes).toEqual([0x036b9e67]);
        return [
          {
            hash: 0x036b9e67,
            hashName: "036B9E67",
            relativeDir: "800etcetera/characteridtable",
            title: "Character ID Table",
            packages: [],
            source: tableSource,
          },
        ];
      }
      if (command === "gvs_extract") {
        return { packageDir: "E:\\gvs-ws\\800etcetera\\characteridtable", fileCount: 1, folderCount: 0, bytesWritten: 12 };
      }
      if (command === "gvs_model_bundle") return bundle;
      return null;
    });

    renderEditor();
    const fileButton = screen.getByRole("button", { name: /file/i });
    fileButton.focus();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByTestId("open-gvs-character"));
    await user.type(screen.getByLabelText("GVS game folder"), "E:\\game");
    await user.type(screen.getByLabelText("GVS workspace"), "E:\\gvs-ws");
    await user.click(screen.getByRole("button", { name: "Load character id table" }));
    expect(await screen.findByRole("button", { name: /1001001/ })).toBeInTheDocument();

    expect(invokeMock).toHaveBeenCalledWith("gvs_locate", {
      workspace: "E:\\gvs-ws",
      sourceRoot: "E:\\game",
      hashes: [0x036b9e67],
    });
    const extracts = invokeMock.mock.calls.filter((call) => call[0] === "gvs_extract");
    expect(extracts).toEqual([
      ["gvs_extract", { source: tableSource, workspace: "E:\\gvs-ws", overwrite: false, name: null }],
    ]);
    expect(unitsCalls).toBe(2);
    expect(screen.queryByTestId("gvs-session")).toBeNull();
  });

  it("extracts chara, effect, and sound when packages are empty, then opens the chara workspace", async () => {
    const user = userEvent.setup();
    const charaSource = "E:\\game\\archives\\7C\\7C45E54C.bin";
    const effectSource = "E:\\game\\archives\\87\\871E708B.bin";
    const soundSource = "E:\\game\\archives\\BC\\BC0158D5.bin";
    const emptyUnit = {
      ...unit,
      chara: { ...unit.chara, packages: [], source: charaSource },
      effect: { ...unit.effect, packages: [], source: effectSource },
      sound: { ...unit.sound, packages: [], source: soundSource },
    };
    let unitsCalls = 0;
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "gvs_units") {
        unitsCalls += 1;
        return unitsCalls === 1 ? [emptyUnit] : [unit];
      }
      if (command === "gvs_extract") {
        return { packageDir: CHARA, fileCount: 1, folderCount: 0, bytesWritten: 1 };
      }
      if (command === "gvs_model_bundle") return bundle;
      return null;
    });

    renderEditor();
    const fileButton = screen.getByRole("button", { name: /file/i });
    fileButton.focus();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByTestId("open-gvs-character"));
    await user.type(screen.getByLabelText("GVS game folder"), "E:\\game");
    await user.type(screen.getByLabelText("GVS workspace"), "E:\\gvs-ws");
    await user.click(screen.getByRole("button", { name: "Load character id table" }));
    await user.click(await screen.findByRole("button", { name: /1001001/ }));

    expect(await screen.findByTestId("gvs-workspace")).toHaveTextContent(CHARA);
    expect(screen.getByTestId("gvs-archive-effect")).toHaveAttribute("data-saved", "false");
    expect(screen.getByTestId("gvs-archive-sound")).toHaveAttribute("data-saved", "false");
    const extracts = invokeMock.mock.calls.filter((call) => call[0] === "gvs_extract");
    expect(extracts).toEqual([
      ["gvs_extract", { source: charaSource, workspace: "E:\\gvs-ws", overwrite: false, name: null }],
      ["gvs_extract", { source: effectSource, workspace: "E:\\gvs-ws", overwrite: false, name: null }],
      ["gvs_extract", { source: soundSource, workspace: "E:\\gvs-ws", overwrite: false, name: null }],
    ]);
    expect(unitsCalls).toBe(2);
    const bundlePackages = invokeMock.mock.calls
      .filter((call) => String(call[0]).startsWith("gvs_model_bundle"))
      .map((call) => (call[1] as { package: string }).package);
    expect(bundlePackages.length).toBeGreaterThan(0);
    expect(bundlePackages.every((path) => path === CHARA)).toBe(true);
    expect(bundlePackages).not.toContain(EFFECT);
    expect(bundlePackages).not.toContain(SOUND);
    expect(invokeMock.mock.calls.some((call) => call[0] === "gvs_repack")).toBe(false);
  });
});
