import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { I18nextProvider } from "react-i18next";
import { appI18n } from "@/i18n/i18n";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

import ConfigPage from "./page";

describe("configuration path groups", () => {
  beforeEach(async () => {
    await appI18n.changeLanguage("en-US");
  });

  it("shows VS2, GVS, and MBON path groups", () => {
    render(
      <I18nextProvider i18n={appI18n}>
        <ConfigPage />
      </I18nextProvider>,
    );
    expect(screen.getByRole("group", { name: "VS2 · Over Boost" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "GVS" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "MBON" })).toBeInTheDocument();
    expect(screen.getByLabelText("OB mod directory")).toBeInTheDocument();
    expect(screen.getAllByLabelText("Mod folder")).toHaveLength(2);
    expect(screen.getAllByText(/GundamV\\mod/).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/archives\/XX\/HASH\.bin/).length).toBeGreaterThan(0);
  });
});
