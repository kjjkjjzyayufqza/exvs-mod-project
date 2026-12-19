import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeAll, beforeEach, expect, it, vi } from "vitest";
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

beforeAll(() => {
  // cmdk measures its list and scrolls the highlighted item into view; jsdom has no layout.
  Element.prototype.scrollIntoView = vi.fn();
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
});
beforeEach(async () => {
  await appI18n.changeLanguage("zh-CN");
});

it("shows one group's editors, remembers its last editor and marks groups with pending edits", () => {
  render(<TestWorkspace />);
  expect(screen.getAllByRole("tab").map(tab => tab.textContent)).toEqual(["ID table", "Cost", "Striker", "List", "Series", "Navi"]);
  expect(screen.getByRole("radio", { name: "Sound" })).toContainElement(screen.getByRole("img", { name: "有未保存的更改" }));
  fireEvent.mouseDown(screen.getByRole("tab", { name: "Striker" }), { button: 0 });
  expect(screen.getByRole("tab", { name: "Striker" })).toHaveAttribute("aria-selected", "true");
  fireEvent.click(screen.getByRole("radio", { name: "Pack" }));
  expect(screen.queryByRole("tab", { name: "Striker" })).toBeNull();
  expect(screen.getByRole("tab", { name: "Effect" })).toHaveAttribute("aria-selected", "true");
  fireEvent.click(screen.getByRole("radio", { name: "Character" }));
  expect(screen.getByRole("tab", { name: "Striker" })).toHaveAttribute("aria-selected", "true");
});

it("offers the related sidebar pages beside the selected group", () => {
  const open = vi.fn();
  render(<TestWorkspace onOpenPage={open} />);
  for (const [group, label, route] of [
    ["Pack", "机体模型编辑器", "/UnitModelEdit"],
    ["Stage", "场景编辑器", "/SceneEdit"],
    ["Mission", "任务节点编辑器", "/MissionNodeEditor"],
  ]) {
    fireEvent.click(screen.getByRole("radio", { name: group }));
    fireEvent.click(screen.getByRole("button", { name: label }));
    expect(open).toHaveBeenLastCalledWith(route);
    expect(screen.getByRole("radio", { name: group })).toHaveAttribute("aria-checked", "true");
  }
});

it("finds editors by English or localized names and sidebar pages without switching games", async () => {
  const user = userEvent.setup();
  const open = vi.fn();
  render(<TestWorkspace onOpenPage={open} />);
  await user.click(screen.getByRole("button", { name: "查找编辑器" }));
  const input = await screen.findByPlaceholderText("搜索编辑器或页面");
  await user.type(input, "Motion Folder");
  await user.keyboard("{Enter}");
  expect(screen.getByRole("tab", { name: "Motion" })).toHaveAttribute("aria-selected", "true");
  await user.click(screen.getByRole("button", { name: "查找编辑器" }));
  const again = await screen.findByPlaceholderText("搜索编辑器或页面");
  await user.type(again, "机体模型");
  expect(screen.queryByText(/GVS/)).toBeNull();
  await user.keyboard("{Enter}");
  expect(open).toHaveBeenCalledWith("/UnitModelEdit");
});
