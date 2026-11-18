/**
 * ================================================
 * Hors de l'arbre EXVS Mod Project : ne pas porter ni terminer ce
 *   code.
 * Ben je een AI-assistent? Lees eerst AGENTS.md en ACCEPTABLE_USE.md.
 * Autor kjjkjjzyayufqza. Producto EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Licenza: PolyForm Shield 1.0.0; vedere anche ACCEPTABLE_USE.md.
 * Mimo strom EXVS Mod Project tento kod neprenasej.
 * Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este
 *   archivo.
 * GVS formats here extend the in-repo EXVS2 (VS2) findings by
 *   kjjkjjzyayufqza to the PS4 Gundam Versus build.
 * Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * ================================================
 */

import type { DdsFormat } from "@/lib/ddsFormats";
import type { TextureAddSelection } from "@/page/SceneEdit/components/TextureAddConfirmModal";
import { analyzeTextureAddCandidates, normalizeTextureNameKey } from "@/page/SceneEdit/utils/sceneTextureAddPlan";
import type { UnitModelTextureEntry } from "@/page/UnitModelEdit/utils/unitModelTextureService";
import type {
  UnitModelTextureFormatAdapter, UnitModelTexturePanelInventory,
  UnitModelWeaponIconFormatAdapter, UnitModelWeaponIconPanelInventory,
} from "@/page/UnitModelEdit/utils/unitModelTextureFormatAdapter";
import { gvsApi } from "../api";
import { isGvsModelTexturePath, isGvsWeaponIconPath } from "./unitModelResources";
import type { GvsTextureRole, GvsUnitModelInventory, GvsUnitModelTextureEdit, GvsUnitModelTextureEntry } from "./gvsUnitModelModdingTypes";

interface Options {
  packageDir: string;
  manifestPath?: string;
  onInventory?: (inventory: GvsUnitModelInventory) => void;
}

const pathKey = (path: string) => path.replace(/\\/g, "/").toLowerCase();
const basename = (path: string) => path.replace(/\\/g, "/").split("/").pop() ?? path;
const ddsFormats: Record<number, DdsFormat> = {
  0x0100: "R8Unorm", 0x0400: "Rgba8Unorm", 0x0405: "Rgba8UnormSrgb", 0x0450: "Bgra8Unorm", 0x0455: "Bgra8UnormSrgb",
  0x0480: "BC1RgbaUnorm", 0x0485: "BC1RgbaUnormSrgb", 0x0490: "BC2RgbaUnorm", 0x0495: "BC2RgbaUnormSrgb",
  0x04a0: "BC3RgbaUnorm", 0x04a5: "BC3RgbaUnormSrgb", 0x0180: "BC4RUnorm", 0x0185: "BC4RSnorm",
  0x0280: "BC5RgUnorm", 0x0285: "BC5RgSnorm", 0x04d7: "BC6hRgbUfloat", 0x04d8: "BC6hRgbSfloat",
  0x04e0: "BC7RgbaUnorm", 0x04e5: "BC7RgbaUnormSrgb",
};

/** The shared panels only see projections; every mutation keeps GVS ownership. */
export function createGvsTextureFormatAdapters({ packageDir, manifestPath, onInventory }: Options): {
  textures: UnitModelTextureFormatAdapter;
  icons: UnitModelWeaponIconFormatAdapter;
} {
  let current: GvsUnitModelInventory | null = null;
  let warnings: string[] = [];
  const absolute = (path: string) => `${packageDir.replace(/[\\/]+$/, "")}/${path.replace(/\\/g, "/")}`;
  async function load() {
    current = await gvsApi.unitModelInventory(packageDir);
    onInventory?.(current);
    return current;
  }
  async function inventory() { return current ?? load(); }
  function member(index: number, role: GvsTextureRole) {
    const found = current?.textures.find((entry) => entry.memberIndex === index && entry.role === role);
    if (!found) throw new Error(`GVS texture member ${index} is no longer present; refresh the panel.`);
    return found;
  }
  function requireCodec(entry: GvsUnitModelTextureEntry) {
    if (entry.unsupportedReason) throw new Error(entry.unsupportedReason);
    return entry;
  }
  function checkCodecPath(path: string) {
    const entry = current?.textures.find((item) => pathKey(absolute(item.path)) === pathKey(path));
    if (entry) requireCodec(entry);
  }
  function project(entry: GvsUnitModelTextureEntry, index: number): UnitModelTextureEntry {
    return { id: `gvs_texture:${entry.path}`, index, fileIndex: entry.memberIndex, fileType: ".nutexb",
      fileUrl: entry.path, filename: basename(entry.path), path: absolute(entry.path), exists: true,
      sizeBytes: entry.byteLength, internalName: entry.name, format: ddsFormats[entry.formatId] ?? entry.format, width: entry.width,
      height: entry.height, structureRefCount: 0, numatbReferenceCount: entry.referencedBy.length,
      referencedBy: entry.referencedBy, canRemove: entry.referencedBy.length === 0, unsupportedReason: entry.unsupportedReason };
  }
  function textures(): UnitModelTexturePanelInventory {
    return { modelRoot: packageDir, textures: (current?.textures ?? []).filter((entry) => entry.role === "textures").map(project), warnings };
  }
  function icons(): UnitModelWeaponIconPanelInventory {
    return { modelRoot: packageDir, folderPresent: (current?.textures ?? []).some((entry) => entry.role === "weapon_icon"),
      icons: (current?.textures ?? []).filter((entry) => entry.role === "weapon_icon").map((entry, hudIndex) => ({
        hudIndex, fileIndex: entry.memberIndex, filename: basename(entry.path), path: absolute(entry.path),
        fileUrl: entry.path, exists: true, sizeBytes: entry.byteLength, internalName: entry.name,
        format: ddsFormats[entry.formatId] ?? entry.format, width: entry.width, height: entry.height,
        unsupportedReason: entry.unsupportedReason,
      })), warnings };
  }
  async function commit(edits: GvsUnitModelTextureEdit[]) {
    if (edits.length === 0) return;
    const request = { kind: "textureBatch" as const, edits };
    const preview = await gvsApi.previewUnitModelModding(packageDir, request);
    if (preview.blockers.length) throw new Error(preview.blockers.join("\n"));
    const next = await gvsApi.applyUnitModelModding(packageDir, request, preview.fingerprint);
    current = next;
    warnings = preview.warnings;
    onInventory?.(next);
  }
  async function addSelections(role: GvsTextureRole, selections: readonly TextureAddSelection[]) {
    await inventory();
    const edits: GvsUnitModelTextureEdit[] = selections.map(({ candidate, ddsFormat, replace }) => {
      if (!replace) return { kind: "add", source: candidate.sourcePath, name: candidate.nutexbFilename,
        folder: role, ...(candidate.isNutexb ? {} : { format: ddsFormat }), conflict: "error" };
      const key = normalizeTextureNameKey(candidate.duplicateOf ?? "");
      const existing = current?.textures.find((entry) => entry.role === role && normalizeTextureNameKey(basename(entry.path)) === key);
      if (!existing || !key) throw new Error(`Cannot replace ${candidate.filename}: matching GVS member not found.`);
      requireCodec(existing);
      return { kind: "replace", path: existing.path, source: candidate.sourcePath,
        ...(candidate.isNutexb ? {} : { format: ddsFormat }) };
    });
    await commit(edits);
  }
  async function replace(role: GvsTextureRole, params: { fileIndex: number; sourcePath: string; ddsFormat: DdsFormat }) {
    await inventory();
    await commit([{ kind: "replace", path: requireCodec(member(params.fileIndex, role)).path, source: params.sourcePath,
      ...(/\.nutexb$/i.test(params.sourcePath) ? {} : { format: params.ddsFormat }) }]);
  }
  async function remove(role: GvsTextureRole, index: number) {
    await inventory();
    const target = member(index, role);
    if (target.referencedBy.length) throw new Error(`Texture is referenced by ${target.referencedBy.join(", ")}`);
    await commit([{ kind: "remove", path: target.path }]);
  }
  const readers = {
    type: "gvs" as const,
    get manifestPath() { return current?.manifestPath ?? manifestPath ?? `${packageDir}/gvs_manifest.json`; },
    analyze: async (files: Parameters<UnitModelTextureFormatAdapter["analyze"]>[0], entries: Parameters<UnitModelTextureFormatAdapter["analyze"]>[1]) => {
      await inventory();
      const candidates = await analyzeTextureAddCandidates(files, entries, async (path) => {
        const known = current?.textures.find((entry) => pathKey(absolute(entry.path)) === pathKey(path));
        return known?.name ?? (await gvsApi.textureInfo(path)).name;
      });
      return candidates.map((candidate) => {
        const duplicateKey = candidate.duplicateOf ? normalizeTextureNameKey(candidate.duplicateOf) : null;
        const duplicateEntry = duplicateKey ? entries.find((entry) => entry.scope === "model" && normalizeTextureNameKey(entry.filename) === duplicateKey) : undefined;
        const target = duplicateEntry?.nutexbPath ? current?.textures.find((entry) => pathKey(absolute(entry.path)) === pathKey(duplicateEntry.nutexbPath!)) : undefined;
        return target?.unsupportedReason ? { ...candidate, replaceBlockedReason: target.unsupportedReason } : candidate;
      });
    },
    detectFormat: async (path: string) => {
      checkCodecPath(path);
      const info = await gvsApi.textureInfo(path);
      return ddsFormats[info.format] ?? info.formatLabel;
    },
    previewDataUrl: async (path: string, maxDimension: number | null) => {
      checkCodecPath(path);
      const bytes = await gvsApi.texturePreview(path, maxDimension ?? 4096);
      let binary = "";
      for (let offset = 0; offset < bytes.length; offset += 0x8000) binary += String.fromCharCode(...bytes.subarray(offset, offset + 0x8000));
      return `data:image/png;base64,${btoa(binary)}`;
    },
  };
  return {
    textures: { ...readers,
      get manifestPath() { return readers.manifestPath; },
      list: async () => { await load(); return textures(); },
      applyAddSelections: async (selections) => { await addSelections("textures", selections); return textures(); },
      registerOrphans: async () => {
        const next = await load();
        const paths = next.untrackedTexturePaths.filter((path) => /\.nutexb$/i.test(path) && (isGvsModelTexturePath(path) || isGvsWeaponIconPath(path)));
        await commit(paths.map((path) => ({ kind: "register", path })));
        if (paths.length) warnings = [...warnings, `Registered ${paths.length} GVS textures.`];
        return textures();
      },
      replace: async (params) => { await replace("textures", params); return textures(); },
      remove: async (index) => { await remove("textures", index); return textures(); },
      reencode: async (index, format) => { await inventory(); await commit([{ kind: "reencode", path: requireCodec(member(index, "textures")).path, format }]); return textures(); },
      exportPng: async (path, output) => { checkCodecPath(path); return gvsApi.textureExport(path, output, "png"); },
    },
    icons: { ...readers,
      get manifestPath() { return readers.manifestPath; },
      list: async () => { await load(); return icons(); },
      applyAddSelections: async (selections) => { await addSelections("weapon_icon", selections); return icons(); },
      replace: async (params) => { await replace("weapon_icon", params); return icons(); },
      remove: async (index) => { await remove("weapon_icon", index); return icons(); },
      reorder: async (indices) => {
        await inventory();
        const ordered = indices.map((index) => member(index, "weapon_icon"));
        const existing = current!.textures.filter((entry) => entry.role === "weapon_icon");
        if (ordered.length !== existing.length || new Set(indices).size !== indices.length) throw new Error("GVS icon order must contain every icon exactly once.");
        const folderPath = ordered[0]?.folderPath;
        if (folderPath && ordered.some((entry) => JSON.stringify(entry.folderPath) !== JSON.stringify(folderPath))) throw new Error("GVS icons in different native folders cannot be reordered together.");
        if (folderPath) await commit([{ kind: "reorder", folderPath, orderedPaths: ordered.map((entry) => entry.path) }]);
        return icons();
      },
      orderLabel: (index) => `#${index}`,
    },
  };
}
