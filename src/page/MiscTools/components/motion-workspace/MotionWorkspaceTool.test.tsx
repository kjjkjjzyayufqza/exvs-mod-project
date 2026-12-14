import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { open } from "@tauri-apps/plugin-dialog";
import { appI18n } from "@/i18n/i18n";
import { MotionWorkspaceTool } from "./MotionWorkspaceTool";
import { convert, scan, type Preview } from "./convert";
import { ConversionError } from "./plan";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: vi.fn() }));
vi.mock("./convert", () => ({ scan: vi.fn(), convert: vi.fn() }));

it("previews before writing, invalidates a stale scan, and surfaces destination conflicts", async () => {
  await appI18n.changeLanguage("en-US");
  const plan = { rows: [{ kind: "fbx", from: "clip.fbx", to: "FBX/Animations/Unclassified/clip.fbx" }] } as Preview;
  vi.mocked(scan).mockResolvedValue(plan);
  vi.mocked(open).mockResolvedValueOnce("D:/old").mockResolvedValueOnce("D:/_Reports/1/ImportManifest.json")
    .mockResolvedValueOnce("D:/new");
  vi.mocked(convert).mockRejectedValueOnce(new ConversionError("exists", "D:/new/OB-Motions"))
    .mockResolvedValueOnce("D:/new/Other");
  render(<MotionWorkspaceTool />);
  const button = (name: string) => screen.getByRole("button", { name });
  const click = (name: string) => fireEvent.click(button(name));
  click("Convert legacy files");
  expect(button("Scan and preview")).toBeDisabled();
  click("Legacy FBX folder");
  await screen.findByText("D:/old");
  click("Scan and preview");
  await screen.findByText("clip.fbx");
  expect(button("Create workspace")).toBeDisabled();
  expect(convert).not.toHaveBeenCalled();
  click("Workbench batch");
  await screen.findByText("D:/_Reports/1/ImportManifest.json");
  expect(screen.queryByText("clip.fbx")).not.toBeInTheDocument();
  click("Scan and preview");
  await screen.findByText("clip.fbx");
  expect(scan).toHaveBeenLastCalledWith({ pack: "", folder: "", manifest: "D:/_Reports/1/ImportManifest.json" });
  click("Output folder");
  await waitFor(() => expect(button("Create workspace")).toBeEnabled());
  click("Create workspace");
  expect(await screen.findByRole("alert")).toHaveTextContent("already exists");
  fireEvent.change(screen.getByLabelText("New folder name"), { target: { value: "Other" } });
  click("Create workspace");
  await screen.findByText("Created D:/new/Other");
  expect(convert).toHaveBeenLastCalledWith(plan, "D:/new", "Other", expect.any(Function));
});
