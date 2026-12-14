import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { appI18n } from "@/i18n/i18n";
import { DEFAULT_TEST_EDITOR_WORKSPACE } from "@/services/testEditorWorkspace/defaults";
import { CharacterResourcePreview } from "./CharacterResourcePreview";

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText: vi.fn().mockResolvedValue(undefined) }));

it("previews the matching row without editing, copies a signed hash and edits the original index", async () => {
  await appI18n.changeLanguage("zh-CN");
  const row = { CharacterId: 5001001, Model: 0, Effect: 0, Sound: 0, Param: 0, Msc: 0, Motion: -2 };
  const props = {
    workspaceRoot: "D:/Example",
    workspaceDocument: DEFAULT_TEST_EDITOR_WORKSPACE,
    rows: [{ row, idx: 73 }, { row: { ...row, CharacterId: 9000000, Motion: 0 }, idx: 88 }],
    position: 0,
    onNavigate: vi.fn(), onEdit: vi.fn(), onOpen: vi.fn(),
  };
  const { rerender } = render(<CharacterResourcePreview {...props} />);
  expect(screen.getByRole("heading", { name: "V2高达" })).toBeVisible();
  expect(screen.getByRole("button", { name: "上一条" })).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "复制资源哈希 0xFFFFFFFE" }));
  expect(writeText).toHaveBeenCalledWith("0xFFFFFFFE");
  expect(props.onOpen).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "打开动作" }));
  expect(props.onOpen).toHaveBeenCalledWith("Motion", props.rows[0]);
  expect(screen.queryByRole("button", { name: "打开模型" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "下一条" }));
  expect(props.onNavigate).toHaveBeenCalledWith(1);
  expect(props.onEdit).not.toHaveBeenCalled();
  rerender(<CharacterResourcePreview {...props} position={1} />);
  expect(screen.queryByRole("button", { name: "整理此机体动作" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "编辑角色 ID" }));
  expect(props.onEdit).toHaveBeenCalledWith(88);
  rerender(<CharacterResourcePreview {...props} rows={[]} />);
  expect(screen.getByText("没有匹配的角色")).toBeVisible();
});
