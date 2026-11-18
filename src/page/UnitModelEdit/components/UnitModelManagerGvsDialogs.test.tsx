import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UnitModelAddFolderModal } from "./UnitModelAddFolderModal";
import { UnitModelModelListRow } from "./UnitModelModelListRow";
import { UnitModelRemoveModelModal } from "./UnitModelRemoveModelModal";

describe("shared GVS model manager dialogs", () => {
  it("shows native blockers and GVS helper ownership before an add can commit", () => {
    const onConfirm = vi.fn();
    render(<UnitModelAddFolderModal type="gvs" open validation={{ sourceDir: "source", modelName: "body", requiredFiles: ["body.numdlb"], textureReferences: [], sourceTexturesFound: [], textureReferencesNotInSource: [], ignoredSourceNuhlpb: false }} duplicateName={false} texturePlan={{ referenced: [], copiedFromSource: [], reusedFromPool: [], missing: [] }} blockers={["MESH channel is not representable in GVS 1.8"]} warnings={[]} busy={false} onConfirm={onConfirm} onCancel={vi.fn()} />);
    expect(screen.getByText("MESH channel is not representable in GVS 1.8")).toBeInTheDocument();
    expect(screen.getByText(/GVS helper members remain independent/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Add model/i })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: /Add model/i }));
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("keeps template creation reachable by button and context menu with a GVS manifest", async () => {
    const onCreateNumatbTemplate = vi.fn();
    render(<ul><UnitModelModelListRow model={{ label: "body", node: { id: "native/body.numdlb", kind: "folder", role: "model-group", label: "body", fileUrl: "native/body.numdlb" }, fileTypes: [".numdlb", ".numatb"] }} modelIndex={0} isSelected={false} busy={null} canMutate structureJsonPath="package/gvs-manifest.json" onCreateNumatbTemplate={onCreateNumatbTemplate} onOpenReplace={vi.fn()} onRequestRemove={vi.fn()} /></ul>);
    fireEvent.click(screen.getByRole("button", { name: /Create NUMATB/i }));
    expect(onCreateNumatbTemplate).toHaveBeenCalledOnce();
    fireEvent.contextMenu(screen.getByText("body"));
    fireEvent.click(await screen.findByRole("menuitem", { name: /NUMATB/i }));
    expect(onCreateNumatbTemplate).toHaveBeenCalledTimes(2);
  });

  it("describes GVS manifest and independent helper ownership on removal", () => {
    render(<UnitModelRemoveModelModal type="gvs" open modelLabel="body" busy={false} onConfirm={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.getByText(/The GVS manifest will be updated/)).toBeInTheDocument();
    expect(screen.queryByText(/package structure JSON will be rewritten/)).not.toBeInTheDocument();
  });
});
