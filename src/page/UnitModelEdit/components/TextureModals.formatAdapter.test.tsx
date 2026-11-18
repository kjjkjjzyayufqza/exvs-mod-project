import type { ReactNode } from "react";
import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TextureManagerEntry } from "@/page/SceneEdit/store/sceneTextureManagerStore";
import { TexturePreviewModal } from "@/page/SceneEdit/components/TexturePreviewModal";
import { TextureReplaceModal } from "@/page/SceneEdit/components/TextureReplaceModal";

const invoke = vi.hoisted(() => vi.fn(async () => "BC1RgbaUnorm"));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock("@/components/AppRndModalShell", () => ({ AppRndModalShell: ({ children }: { children: ReactNode }) => <div>{children}</div> }));
vi.mock("@/page/SceneEdit/components/TextureFormatSelect", () => ({ TextureFormatSelect: ({ value }: { value: string }) => <div>{value}</div> }));
vi.mock("@/page/SceneEdit/utils/sceneTextureThumbnail", () => ({ extractRgbaFromTextureData: () => null, lookupSceneTextureData: () => null, resolveSceneTexturePreviewDataUrl: vi.fn(async () => "data:image/png;base64,AQID") }));

const entry: TextureManagerEntry = { id: "gvs", filename: "body.nutexb", status: "existing", scope: "model", infoCategory: null,
  format: "BC1RgbaUnorm", width: 64, height: 64, sizeBytes: 100, referencedBy: [], thumbnailDataUrl: null, nutexbPath: "E:/gvs/body.nutexb", sourceImagePath: null };
beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);
describe("shared texture dialog codec routing", () => {
  it("uses a supplied GVS format reader in both existing modals", async () => {
    const detectFormat = vi.fn(async () => "BC1RgbaUnorm");
    render(<><TexturePreviewModal entry={entry} textureDataMap={new Map()} decodeContext={{ sourceKind: "disk", sessionId: null, maxDimension: null }} onClose={() => undefined} detectFormat={detectFormat} />
      <TextureReplaceModal entry={entry} onClose={() => undefined} onConfirm={() => undefined} detectFormat={detectFormat} /></>);
    await waitFor(() => expect(detectFormat).toHaveBeenCalledTimes(2));
    expect(invoke).not.toHaveBeenCalled();
  });
  it("preserves default EXVS2 format detection", async () => {
    render(<TextureReplaceModal entry={entry} onClose={() => undefined} onConfirm={() => undefined} />);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("card_icon_detect_dds_format", { nutexbPath: entry.nutexbPath }));
  });
});
