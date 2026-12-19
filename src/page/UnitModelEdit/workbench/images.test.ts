import { beforeEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listGuiPackMembers, resolveGuiPacks } from "@/services/guiPacks/guiPackApi";
import type { GuiPackStatus } from "@/services/guiPacks/guiPackTypes";
import { listImages } from "./images";
import type { Library, Unit } from "./library";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@/services/guiPacks/guiPackApi", () => ({
  resolveGuiPacks: vi.fn(), listGuiPackMembers: vi.fn(), exportNutexbPng: vi.fn(),
}));
vi.mock("@/page/TestEditor/components/character-list/guiPackExtract", () => ({ extractWorkspaceGuiPack: vi.fn() }));
vi.mock("../utils/unitModelWeaponIconService", () => ({
  listUnitModelWeaponIcons: async () => ({ icons: [{ exists: true, filename: "icon_a.nutexb", path: "D:/ws/unit/icon_a.nutexb" }] }),
}));
vi.mock("../utils/unitModelRepackService", () => ({ inferUnitModelStructurePath: (folder: string) => folder + "_structure.json" }));

// 0xB02EC9EA is "ms_crs_001_001_001" in fhm2d-name-map.generated.json (route 009gui).
const mappedHash = 0xB02EC9EA;
const unpackedHash = 0x11111111;
const library = { workspaceRoot: "D:/ws", obDplCachePath: "D:/ob", obModPath: "" } as Library;
const unit = { id: 1, record: { msMsL: mappedHash, vsPL: unpackedHash } } as unknown as Unit;
const pack = (dplid: number, extra: Partial<GuiPackStatus>): GuiPackStatus => ({
  dplid, source: "dplcache", typeField: null, fileCount: 1, name: null, folderPath: null,
  structureJsonPath: null, fhm2dPath: null, previewNutexbPath: null, ...extra,
});

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(resolveGuiPacks).mockResolvedValue([
    pack(mappedHash, { fhm2dPath: "D:/ob/0xB02EC9EA.fhm2d" }),
    pack(unpackedHash, { source: "workspace", folderPath: "D:/ws/009gui/vs_pl_001", structureJsonPath: "D:/ws/009gui/vs_pl_001_structure.json" }),
  ]);
  vi.mocked(listGuiPackMembers).mockResolvedValue({ typeField: 0, members: [
    { fileIndex: 0, filePath: "D:/ws/009gui/vs_pl_001/vs_pl_001.nutexb", fileName: "vs_pl_001.nutexb", kind: "nutexb", byteLen: 1, texture: null },
    { fileIndex: 1, filePath: "D:/ws/009gui/vs_pl_001/readme.bin", fileName: "readme.bin", kind: "other", byteLen: 1, texture: null },
  ] });
});

it("reads unpacked packs through their structure JSON and names pictures by plaintext file names", async () => {
  const { images } = await listImages("D:/ws/unit", library, unit);
  expect(listGuiPackMembers).toHaveBeenCalledWith("D:/ws/009gui/vs_pl_001_structure.json");
  expect(images.map(image => [image.category, image.name, image.file, image.fields])).toEqual([
    // Icons have no character-list field; their file name is already the picture name.
    ["Icons", "icon_a", "D:/ws/unit/icon_a.nutexb", []],
    ["Pilot", "vs_pl_001", "D:/ws/009gui/vs_pl_001/vs_pl_001.nutexb", ["vsPL"]],
  ]);
});

it("lists a pack that is not unpacked by its name-map name and never opens the hash archive", async () => {
  const { pending } = await listImages("D:/ws/unit", library, unit);
  expect(pending).toEqual([expect.objectContaining({
    hash: mappedHash, category: "Unit", fields: ["msMsL"], available: true,
    structureName: "ms_crs_001_001_001", packagePath: "009gui/image/ms/ms_crs/ms_crs_001_001_001",
  })]);
  expect(invoke).not.toHaveBeenCalled();
});
