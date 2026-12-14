import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { Tabs } from "@/components/ui/tabs";
import { appI18n } from "@/i18n/i18n";
import { WorkspaceNavigation } from "./WorkspaceNavigation";

vi.mock("./mainViewTabNavSettings", () => ({
  getMainViewTabNavCollapsed: async () => false,
  rememberMainViewTabNavCollapsed: vi.fn(),
}));

function TestWorkspace() {
  const [active, setActive] = useState("character-id-table");
  return <Tabs value={active} onValueChange={setActive}>
    <WorkspaceNavigation activeTab={active} onSelect={setActive} unsavedTabMap={{ "bgm-bank": true }} />
  </Tabs>;
}

it("displays one category, remembers its active editor and marks other groups with pending edits", async () => {
  await appI18n.changeLanguage("zh-CN");
  render(<TestWorkspace />);
  expect(screen.getAllByRole("tab")).toHaveLength(6);
  expect(screen.getByRole("button", { name: /音频/ })).toHaveTextContent("音频");
  expect(screen.getByRole("img", { name: "有未保存的更改" })).toBeVisible();
  fireEvent.mouseDown(screen.getByRole("tab", { name: "援护" }), { button: 0 });
  expect(screen.getByRole("tab", { name: "援护" })).toHaveAttribute("aria-selected", "true");
  fireEvent.click(screen.getByRole("button", { name: "资源包" }));
  expect(screen.queryByRole("tab", { name: "援护" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "角色" }));
  expect(screen.getByRole("tab", { name: "援护" })).toHaveAttribute("aria-selected", "true");
});

it("finds the original English title across categories while respecting IME composition", async () => {
  await appI18n.changeLanguage("zh-CN");
  render(<TestWorkspace />);
  fireEvent.click(screen.getByRole("button", { name: "查找编辑器" }));
  const input = await screen.findByPlaceholderText("搜索编辑器或分类");
  fireEvent.change(input, { target: { value: "Motion Folder" } });
  fireEvent.keyDown(input, { key: "Enter", isComposing: true });
  expect(input).toBeVisible();
  fireEvent.keyDown(input, { key: "Enter" });
  expect(screen.getByRole("tab", { name: "动作" })).toHaveAttribute("aria-selected", "true");
});
