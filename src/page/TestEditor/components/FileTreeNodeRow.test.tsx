import type { NodeApi, NodeRendererProps } from "react-arborist";
import { render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { DEFAULT_TEST_EDITOR_WORKSPACE } from "@/services/testEditorWorkspace/defaults";
import type { TestTreeNode } from "../types";
import { FileTreeNodeRow, type FileTreeNodeRowContext } from "./FileTreeNodeRow";

const folder: TestTreeNode = { id: "E:/ws/001stage", name: "001stage", path: "E:/ws/001stage", isDir: true, children: [] };

const ctx: FileTreeNodeRowContext = {
  currentJsonPath: null,
  jsonPathHighlightSet: new Set(),
  hasUnsavedChanges: false,
  currentDir: undefined,
  workspaceDocument: DEFAULT_TEST_EDITOR_WORKSPACE,
  dirtyPackKeys: new Set(),
  starredPathSet: new Set(),
  structureJsonPathKeys: new Set(),
  onToggleStar: vi.fn(),
  onUserSelectInTree: vi.fn(),
  openRepackDialogForNode: vi.fn(),
  handleOpenNodePath: vi.fn(),
  handleOpenNodeFolder: vi.fn(),
};

/**
 * Like react-arborist: the node keeps no state of its own and its getters read
 * the tree, while the tree hands out a new instance whenever that state changes.
 */
function createTree() {
  const state = { isSelected: false, isOpen: false };
  const nodeInstance = (): NodeApi<TestTreeNode> =>
    ({
      id: folder.id,
      data: folder,
      level: 0,
      get isSelected() {
        return state.isSelected;
      },
      get isOpen() {
        return state.isOpen;
      },
      get isFocused() {
        return false;
      },
      get isDragging() {
        return false;
      },
      toggle: vi.fn(),
      select: vi.fn(),
    }) as unknown as NodeApi<TestTreeNode>;
  return { state, nodeInstance };
}

const style = {};
const tree = {} as NodeRendererProps<TestTreeNode>["tree"];

it("redraws the selected and opened state when react-arborist hands a new node instance", () => {
  const { state, nodeInstance } = createTree();
  const { rerender } = render(<FileTreeNodeRow node={nodeInstance()} tree={tree} style={style} ctx={ctx} />);
  expect(screen.getByTitle(folder.name).className).not.toContain("bg-primary/10");
  expect(screen.getByRole("button", { name: "Expand" })).toBeInTheDocument();

  state.isSelected = true;
  state.isOpen = true;
  rerender(<FileTreeNodeRow node={nodeInstance()} tree={tree} style={style} ctx={ctx} />);

  expect(screen.getByTitle(folder.name).className).toContain("bg-primary/10");
  expect(screen.getByRole("button", { name: "Collapse" })).toBeInTheDocument();
});
