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

function TestWorkspace({ onOpenPage = vi.fn() }: { onOpenPage?: (url: string) => void }) {
  const [active, setActive] = useState("character-id-table");
  return <Tabs value={active} onValueChange={setActive}>
    <WorkspaceNavigation activeTab={active} onSelect={setActive} onOpenPage={onOpenPage} unsavedTabMap={{ "bgm-bank": true }} />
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

it("finds the same standalone tools as the OB sidebar, without switching games", async () => {
  await appI18n.changeLanguage("zh-CN");
  const open = vi.fn();
  render(<TestWorkspace onOpenPage={open} />);
  fireEvent.click(screen.getByRole("button", { name: "查找编辑器" }));
  const input = await screen.findByPlaceholderText("搜索编辑器或分类");
  expect(screen.getByText("左侧栏页面")).toBeVisible();
  expect(screen.getByText("工作区编辑器")).toBeVisible();
  expect(screen.getByRole("button", { name: "实用工具" })).toBeVisible();
  fireEvent.change(input, { target: { value: "Model" } });
  expect(screen.queryByText(/GVS/)).toBeNull();
  expect(screen.getByRole("button", { name: "机体模型编辑器" })).toBeVisible();
  fireEvent.keyDown(input, { key: "Enter", isComposing: true });
  expect(open).not.toHaveBeenCalled();
  fireEvent.change(input, { target: { value: "模型" } });
  fireEvent.keyDown(input, { key: "Enter" });
  expect(open).toHaveBeenCalledWith("/UnitModelEdit");
  expect(screen.getByRole("tab", { name: "角色 ID" })).toHaveAttribute("aria-selected", "true");
});

it("offers relevant sidebar shortcuts separately from the selected workspace tab", async () => {
  await appI18n.changeLanguage("zh-CN");
  const open = vi.fn();
  render(<TestWorkspace onOpenPage={open} />);
  for (const [group, label, route] of [
    ["资源包", "单个 FHM2D", "/SingleFhm2d"],
    ["资源包", "机体模型编辑器", "/UnitModelEdit"],
    ["资源包", "资源索引", "/ResourceRegistry"],
    ["场景", "场景编辑器", "/SceneEdit"],
    ["任务", "任务节点编辑器", "/MissionNodeEditor"],
  ]) {
    fireEvent.click(screen.getByRole("button", { name: group }));
    fireEvent.click(screen.getByRole("button", { name: label }));
    expect(open).toHaveBeenLastCalledWith(route);
    expect(screen.getByRole("button", { name: group })).toHaveAttribute("aria-pressed", "true");
  }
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
