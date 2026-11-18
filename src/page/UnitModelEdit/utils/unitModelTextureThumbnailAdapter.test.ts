import { beforeEach, describe, expect, it, vi } from "vitest";
import { clearSceneTextureThumbnailCache, ensureSceneTextureThumbnailDataUrl, resolveSceneTexturePreviewDataUrl } from "@/page/SceneEdit/utils/sceneTextureThumbnail";
const decode = vi.hoisted(() => vi.fn());
vi.mock("@/page/SceneEdit/utils/sceneTextureDecode", () => ({ decodeSceneNutexbRgba: decode }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (path: string) => path }));

beforeEach(() => { vi.clearAllMocks(); clearSceneTextureThumbnailCache(); });
describe("format-owned shared texture previews", () => {
  it("uses and caches the GVS reader for thumbnails and full preview without the EXVS2 decoder", async () => {
    const resolvePreviewDataUrl = vi.fn(async (_path: string, size: number | null) => `data:image/png;base64,${size}`);
    const context = { sourceKind: "disk" as const, sessionId: null, maxDimension: 64, resolvePreviewDataUrl };
    const map = new Map();
    expect(await ensureSceneTextureThumbnailDataUrl("E:/gvs/body.nutexb", map, context)).toBe("data:image/png;base64,64");
    await ensureSceneTextureThumbnailDataUrl("E:/gvs/body.nutexb", map, context);
    expect(await resolveSceneTexturePreviewDataUrl("E:/gvs/body.nutexb", map, context)).toBe("data:image/png;base64,4096");
    expect(resolvePreviewDataUrl).toHaveBeenCalledTimes(2);
    expect(decode).not.toHaveBeenCalled();
  });
  it("preserves the EXVS2 decoder path when no format reader is supplied", async () => {
    decode.mockRejectedValueOnce(new Error("fixture has no image data"));
    const context = { sourceKind: "disk" as const, sessionId: null, maxDimension: 64 };
    expect(await ensureSceneTextureThumbnailDataUrl("E:/vs2/body.nutexb", new Map(), context)).toBeNull();
    expect(decode).toHaveBeenCalledExactlyOnceWith("E:/vs2/body.nutexb", context);
  });
});
