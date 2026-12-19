import { describe, expect, it } from "vitest";
import { keepReadyWhileReloading } from "./reloadState";

type LoadState = { status: "idle" } | { status: "loading" } | { status: "error"; message: string } | { status: "ready"; filePath: string; rows: number[] };

const loading: LoadState = { status: "loading" };
const sameFile = (path: string) => (ready: Extract<LoadState, { status: "ready" }>) => ready.filePath === path;

describe("keepReadyWhileReloading", () => {
  it("keeps the shown table while the same file is read again", () => {
    const ready: LoadState = { status: "ready", filePath: "E:/ws/serieslist.bin", rows: [1, 2] };
    expect(keepReadyWhileReloading<LoadState>(ready, sameFile("E:/ws/serieslist.bin"), loading)).toBe(ready);
  });

  it("switches to loading for another file, a first load or after an error", () => {
    const ready: LoadState = { status: "ready", filePath: "E:/ws/serieslist.bin", rows: [1] };
    expect(keepReadyWhileReloading<LoadState>(ready, sameFile("E:/other/serieslist.bin"), loading)).toBe(loading);
    expect(keepReadyWhileReloading<LoadState>({ status: "idle" }, sameFile("E:/ws/serieslist.bin"), loading)).toBe(loading);
    expect(keepReadyWhileReloading<LoadState>({ status: "error", message: "missing" }, sameFile("E:/ws/serieslist.bin"), loading)).toBe(loading);
  });
});
