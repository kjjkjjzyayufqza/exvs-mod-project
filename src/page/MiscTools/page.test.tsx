import { render, screen, within } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { appI18n } from "@/i18n/i18n";
import MiscToolsPage from "./page";

beforeEach(async () => {
  await appI18n.changeLanguage("en-US");
});

it("groups the working tools by what they handle and drops placeholder cards", () => {
  render(<MemoryRouter><MiscToolsPage /></MemoryRouter>);
  const sections = screen.getAllByRole("region");
  expect(sections.map(section => within(section).getByRole("heading", { level: 2 }).textContent))
    .toEqual(["Units", "Textures & materials", "Files & data"]);
  expect(within(sections[0]).getByRole("button", { name: "Open unit 3D export" })).toBeInTheDocument();
  expect(within(sections[0]).getByRole("button", { name: "Open unit images" })).toBeInTheDocument();
  for (const placeholder of ["Open File Browser", "Open Calculator", "Open Color Picker", "Open Dev Console"]) {
    expect(screen.queryByRole("button", { name: placeholder })).toBeNull();
  }
});
