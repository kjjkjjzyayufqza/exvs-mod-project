import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { UnitModelStructureTreeView } from "./UnitModelStructureTreeView";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm: vi.fn() }));
vi.mock("sonner", () => ({ toast: { success: vi.fn(), warning: vi.fn(), error: vi.fn() } }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, values?: { backupDirectory?: string }) =>
      values?.backupDirectory ? `${key} ${values.backupDirectory}` : key,
  }),
}));

const modelRoot = "E:\\exvs2\\wing";
const structureJsonPath = `${modelRoot}_structure.json`;
const alias = "vernier_table_wing.bin";

function manifest(...filenames: string[]) {
  return {
    Magic: 10,
    SubFileData: filenames.map((name, index) => ({
      fileIndex: index,
      fileType: ".bin",
      fileBaseName: name,
      fileUrl: `.\\wing\\${name}`,
    })),
    SubFileStructure: [
      { type: "Folder", unk2: "", unk3: 0, unk5: 0 },
      ...filenames.map((Name, fileIndex) => ({ type: "Item", fileIndex, unk2: "40000000", unk3: 0, Name })),
      { type: "EndMark", endMarkCount: 1 },
    ],
  };
}

async function renderTree(filenames: string[], controlEditorsOpen = false) {
  const openEditor = vi.fn();
  const onMutated = vi.fn();
  let view!: ReturnType<typeof render>;
  await act(async () => {
    view = render(
      <TooltipProvider>
        <UnitModelStructureTreeView
          structureJson={manifest(...filenames)}
          structureJsonPath={structureJsonPath}
          modelRoot={modelRoot}
          onOpenEditor={openEditor}
          onMutated={onMutated}
          controlEditorsOpen={controlEditorsOpen}
        />
      </TooltipProvider>,
    );
  });
  return { openEditor, onMutated, unmount: view.unmount };
}

describe("Unit model control editors", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it.each(["effect_project_wing.bin", "shell_wing.shl", "63.bin"])(
    "opens verified Vernier member %s and suppresses the stale alias",
    async (name) => {
      const filePath = `${modelRoot}\\${name}`;
      vi.mocked(invoke).mockResolvedValue([filePath.toUpperCase().replaceAll("\\", "/")]);
      const { openEditor } = await renderTree([alias, name]);
      fireEvent.click(screen.getByText(name));
      fireEvent.click(screen.getByText(alias));

      expect(invoke).toHaveBeenCalledWith("list_unit_model_vernier_files", { unitRoot: modelRoot });
      expect(openEditor.mock.calls).toEqual([[filePath, "vernier"]]);
    },
  );

  it("keeps the named editor when the only verified table is absent from the manifest", async () => {
    vi.mocked(invoke).mockResolvedValue([`${modelRoot}\\backup.bin`]);
    const { openEditor } = await renderTree([alias]);
    fireEvent.click(screen.getByText(alias));

    expect(openEditor.mock.calls).toEqual([[`${modelRoot}\\${alias}`, "vernier"]]);
  });

  it("waits for root discovery before opening a possible legacy alias", async () => {
    const actual = "shell_wing.shl";
    const filePath = `${modelRoot}\\${actual}`;
    let finishDiscovery!: (paths: string[]) => void;
    vi.mocked(invoke).mockReturnValue(new Promise<string[]>((resolve) => {
      finishDiscovery = resolve;
    }));
    const { openEditor } = await renderTree([alias, actual]);
    fireEvent.click(screen.getByText(alias));
    fireEvent.click(screen.getByText(actual));
    expect(openEditor).not.toHaveBeenCalled();

    await act(async () => finishDiscovery([filePath]));
    fireEvent.click(screen.getByText(actual));
    expect(openEditor.mock.calls).toEqual([[filePath, "vernier"]]);
  });

  it("falls back to the named editor after discovery fails", async () => {
    vi.mocked(invoke).mockRejectedValue(new Error("directory unavailable"));
    const { openEditor } = await renderTree([alias]);
    fireEvent.click(screen.getByText(alias));
    expect(openEditor.mock.calls).toEqual([[`${modelRoot}\\${alias}`, "vernier"]]);
  });

  it("shows a pointer only for expandable folders and editor entries", async () => {
    vi.mocked(invoke).mockResolvedValue([]);
    const unsupported = "characterid_wing.bin";
    const { openEditor } = await renderTree([alias, unsupported]);
    const folder = screen.getByRole("button", { name: /Package root/ });
    const editor = screen.getByRole("button", { name: /vernier_table_wing/ });
    const otherFile = screen.getByRole("button", { name: /characterid_wing/ });

    expect(folder).toHaveClass("cursor-pointer");
    expect(editor).toHaveClass("cursor-pointer");
    expect(otherFile).not.toHaveClass("cursor-pointer");
    expect(otherFile.parentElement).not.toHaveClass("cursor-pointer");
    fireEvent.click(otherFile);
    expect(openEditor).not.toHaveBeenCalled();

    fireEvent.click(folder);
    expect(screen.queryByRole("button", { name: /characterid_wing/ })).toBeNull();
  });

  it("repairs only the loaded package after confirmation and reports its backup", async () => {
    const backupDirectory = `${modelRoot}\\backup-ControlNames`;
    vi.mocked(invoke).mockImplementation(async (command) => {
      if (command === "inspect_unit_model_control_repair") return { fileCount: 3 };
      if (command === "repair_unit_model_control_names") return { fileCount: 3, backupDirectory };
      return [];
    });
    vi.mocked(confirm).mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    const { onMutated } = await renderTree([alias]);

    expect(screen.queryByRole("button", { name: "tree.autoFix" })).toBeNull();
    expect(invoke).toHaveBeenCalledWith("inspect_unit_model_control_repair", { structureJsonPath });
    expect(invoke).not.toHaveBeenCalledWith("repair_unit_model_control_names", expect.anything());

    await act(async () => fireEvent.click(screen.getByRole("button", { name: "tree.repairControls" })));
    expect(invoke).not.toHaveBeenCalledWith("repair_unit_model_control_names", expect.anything());

    await act(async () => fireEvent.click(screen.getByRole("button", { name: "tree.repairControls" })));
    expect(invoke).toHaveBeenCalledWith("repair_unit_model_control_names", { structureJsonPath });
    expect(onMutated).toHaveBeenCalledTimes(1);
    expect(toast.success).toHaveBeenCalledWith("tree.repairControlsComplete", {
      description: `tree.repairControlsBackup ${backupDirectory}`,
    });
    expect(screen.queryByRole("button", { name: "tree.repairControls" })).toBeNull();
  });

  it("blocks name repair while a control editor is open", async () => {
    vi.mocked(invoke).mockImplementation(async (command) => (
      command === "inspect_unit_model_control_repair" ? { fileCount: 3 } : []
    ));
    await renderTree([alias], true);

    expect(screen.getByRole("button", { name: "tree.repairControls" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "tree.repairControls" })).toHaveAttribute(
      "title", "tree.repairControlsCloseEditors",
    );
    expect(confirm).not.toHaveBeenCalled();
  });

  it("blocks nested member editors until a pending repair finishes", async () => {
    type RepairResult = { fileCount: number; backupDirectory: string };
    let finishRepair!: (result: RepairResult) => void;
    const pendingRepair = new Promise<RepairResult>((resolve) => { finishRepair = resolve; });
    vi.mocked(invoke).mockImplementation(async (command) => {
      if (command === "inspect_unit_model_control_repair") return { fileCount: 3 };
      if (command === "repair_unit_model_control_names") return pendingRepair;
      return [];
    });
    vi.mocked(confirm).mockResolvedValue(true);
    const member = "models\\shell_wing.shl";
    const { openEditor } = await renderTree([member]);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "tree.repairControls" })));
    expect(invoke).toHaveBeenCalledWith("repair_unit_model_control_names", { structureJsonPath });
    fireEvent.click(screen.getByText(member));
    await act(async () => finishRepair({ fileCount: 3, backupDirectory: `${modelRoot}\\backup` }));

    expect(openEditor).not.toHaveBeenCalled();
  });

  it("ignores approval after the inspected structure is unloaded", async () => {
    vi.mocked(invoke).mockImplementation(async (command) => (
      command === "inspect_unit_model_control_repair" ? { fileCount: 3 } : []
    ));
    let approve!: (accepted: boolean) => void;
    vi.mocked(confirm).mockReturnValue(new Promise<boolean>((resolve) => { approve = resolve; }));
    const { onMutated, unmount } = await renderTree([alias]);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "tree.repairControls" })));

    unmount();
    await act(async () => approve(true));
    expect(invoke).not.toHaveBeenCalledWith("repair_unit_model_control_names", expect.anything());
    expect(onMutated).not.toHaveBeenCalled();
  });

  it("keeps the repair action available after a backend error", async () => {
    vi.mocked(invoke).mockImplementation(async (command) => {
      if (command === "inspect_unit_model_control_repair") return { fileCount: 3 };
      if (command === "repair_unit_model_control_names") throw new Error("destination conflict");
      return [];
    });
    vi.mocked(confirm).mockResolvedValue(true);
    const { onMutated } = await renderTree([alias]);
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "tree.repairControls" })));

    expect(toast.error).toHaveBeenCalledWith("tree.repairControlsFailed", {
      description: "Error: destination conflict",
    });
    expect(onMutated).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "tree.repairControls" })).toBeEnabled();
  });
});
