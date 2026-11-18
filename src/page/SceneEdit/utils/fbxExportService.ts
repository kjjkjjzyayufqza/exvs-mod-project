import * as THREE from "three";
import { FBXExporter, collectTextures } from "@comfyorg/fbx-exporter-three";
import { invoke } from "@tauri-apps/api/core";
import { copyFile, writeFile } from "@tauri-apps/plugin-fs";
import { getPreviewUvBase } from "@/components/ssbh-model-preview/previewUvFlip";

export type ModelExportUpAxis = "y_up" | "z_up";

export interface FbxExportOptions {
  outputDir?: string;
  exportTextures?: boolean;
  upAxis?: ModelExportUpAxis;
  textureState?: FbxTextureNameState;
  /** GVS stores texture V in the opposite direction to FBX. */
  modelType?: "exvs2" | "gvs";
  /** Original material references, including maps disabled in the viewport. */
  sourceTextures?: readonly FbxSourceTexture[];
  textureExporter?: (source: string, output: string, format: "png" | "dds") => Promise<unknown>;
}

export interface FbxSourceTexture {
  sourcePath: string;
  exportDds?: boolean;
  preserveOriginal?: boolean;
}

interface ExportedTextureRef {
  sourcePath: string;
  relativePath: string;
  ddsRelativePath?: string;
}

export interface FbxTextureNameState {
  usedNames: Set<string>;
  sourceToRelative: Map<string, string>;
  sourceToDdsRelative?: Map<string, string>;
}

const TEXTURE_SLOT_KEYS = [
  "map",
  "normalMap",
  "roughnessMap",
  "metalnessMap",
  "emissiveMap",
  "aoMap",
  "alphaMap",
  "specularMap",
  "bumpMap",
  "displacementMap",
  "envMap",
] as const;

function sanitizeExportName(value: string): string {
  const cleaned = value.trim().replace(/[\\/:*?"<>|]/g, "_");
  return cleaned || "export";
}

function normalizePathKey(value: string): string {
  return value.trim().replace(/\\/g, "/").toLowerCase();
}

function fileStem(value: string): string {
  const name = value.replace(/\\/g, "/").split("/").filter(Boolean).pop() ?? value;
  const idx = name.lastIndexOf(".");
  return idx > 0 ? name.slice(0, idx) : name;
}

function fileExtension(value: string): string {
  const name = value.replace(/\\/g, "/").split("/").filter(Boolean).pop() ?? value;
  const idx = name.lastIndexOf(".");
  return idx >= 0 ? name.slice(idx + 1).toLowerCase() : "";
}

function nextUniqueExportName(baseName: string, usedNames: Set<string>): string {
  let candidate = sanitizeExportName(baseName);
  if (!usedNames.has(candidate.toLowerCase())) {
    usedNames.add(candidate.toLowerCase());
    return candidate;
  }
  const extIdx = candidate.lastIndexOf(".");
  const stem = extIdx > 0 ? candidate.slice(0, extIdx) : candidate;
  const ext = extIdx > 0 ? candidate.slice(extIdx) : "";
  let index = 1;
  do {
    candidate = `${stem}_${index}${ext}`;
    index += 1;
  } while (usedNames.has(candidate.toLowerCase()));
  usedNames.add(candidate.toLowerCase());
  return candidate;
}

function materialArray(material: THREE.Material | THREE.Material[] | undefined): THREE.Material[] {
  if (!material) return [];
  return Array.isArray(material) ? material : [material];
}

function materialTextures(material: THREE.Material): THREE.Texture[] {
  return Object.values(material).filter((value): value is THREE.Texture => Boolean(value?.isTexture));
}

function textureSourcePath(texture: THREE.Texture | null): string | null {
  const data = texture?.userData as { sceneTexturePath?: unknown; sourcePath?: unknown } | undefined;
  const value = typeof data?.sceneTexturePath === "string"
    ? data.sceneTexturePath
    : typeof data?.sourcePath === "string"
      ? data.sourcePath
      : null;
  return value?.trim() || null;
}

async function exportTextureReference(
  sourcePath: string,
  outputDir: string,
  state: FbxTextureNameState,
  options?: FbxExportOptions,
  source?: FbxSourceTexture,
): Promise<ExportedTextureRef> {
  const sourceKey = normalizePathKey(sourcePath);
  const cached = state.sourceToRelative.get(sourceKey);
  const cachedDds = state.sourceToDdsRelative?.get(sourceKey);
  if (cached && (!source?.exportDds || cachedDds)) return { sourcePath, relativePath: cached, ddsRelativePath: cachedDds };

  const ext = fileExtension(sourcePath);
  const relativePath = cached ?? nextUniqueExportName(
    ext === "nutexb" && !source?.preserveOriginal ? `${fileStem(sourcePath)}.png` : (sourcePath.replace(/\\/g, "/").split("/").pop() ?? "texture"),
    state.usedNames,
  );
  const outputPath = `${outputDir.replace(/[/\\]+$/, "")}/${relativePath}`;
  let ddsRelativePath = cachedDds;
  try {
    if (!cached && ext === "nutexb" && !source?.preserveOriginal) {
      if (options?.textureExporter) await options.textureExporter(sourcePath, outputPath, "png");
      else await invoke("nutexb_export_png", { inputPath: sourcePath, outputPath });
    } else if (!cached) {
      await copyFile(sourcePath, outputPath);
    }
    if (source?.exportDds && !source.preserveOriginal && !cachedDds) {
      ddsRelativePath = nextUniqueExportName(`${fileStem(relativePath)}.dds`, state.usedNames);
      const ddsOutput = `${outputDir.replace(/[/\\]+$/, "")}/${ddsRelativePath}`;
      if (options?.textureExporter) await options.textureExporter(sourcePath, ddsOutput, "dds");
      else await invoke("nutexb_export_dds", { inputPath: sourcePath, outputPath: ddsOutput });
      (state.sourceToDdsRelative ??= new Map()).set(sourceKey, ddsRelativePath);
    }
  } catch (error) {
    if (!cached) state.usedNames.delete(relativePath.toLowerCase());
    if (ddsRelativePath && !cachedDds) state.usedNames.delete(ddsRelativePath.toLowerCase());
    throw error;
  }
  state.sourceToRelative.set(sourceKey, relativePath);
  return { sourcePath, relativePath, ddsRelativePath };
}

function resolveFbxExportPreset(upAxis: ModelExportUpAxis): "threejs" | "unreal" {
  return upAxis === "z_up" ? "unreal" : "threejs";
}

function stripMaterialTextures(object: THREE.Object3D): void {
  object.traverse((child) => {
    const mesh = child as THREE.Mesh;
    if (!mesh.isMesh) return;
    for (const material of materialArray(mesh.material)) {
      const typed = material as THREE.Material & Record<string, THREE.Texture | null | undefined>;
      for (const slot of TEXTURE_SLOT_KEYS) {
        if (slot in typed) {
          typed[slot] = null;
        }
      }
    }
  });
}

async function prepareTexturesForFbxExport(
  object: THREE.Object3D,
  outputDir: string,
  textureState: FbxTextureNameState,
  options?: FbxExportOptions,
): Promise<void> {
  // Export serialized references first: preview flags and shader simplification
  // must not discard source textures such as packed masks or unused maps.
  for (const source of options?.sourceTextures ?? []) {
    await exportTextureReference(source.sourcePath, outputDir, textureState, options, source);
  }
  const texturePromises = new Map<THREE.Texture, Promise<string | null>>();

  const resolveRelativePath = async (texture: THREE.Texture): Promise<string | null> => {
    let promise = texturePromises.get(texture);
    if (!promise) {
      promise = (async () => {
        const sourcePath = textureSourcePath(texture);
        if (!sourcePath) return null;
        const ref = await exportTextureReference(sourcePath, outputDir, textureState, options);
        return (texture as THREE.CubeTexture).isCubeTexture && ref.ddsRelativePath ? ref.ddsRelativePath : ref.relativePath;
      })();
      texturePromises.set(texture, promise);
    }
    return promise;
  };

  const textures = new Set<THREE.Texture>();
  object.traverse((child) => {
    const mesh = child as THREE.Mesh;
    if (!mesh.isMesh) return;
    for (const material of materialArray(mesh.material)) {
      for (const texture of materialTextures(material)) textures.add(texture);
    }
  });

  for (const texture of textures) {
    const relativePath = await resolveRelativePath(texture);
    if (!relativePath) continue;
    (texture.userData as Record<string, unknown>).fbxExportRelativePath = relativePath;
  }
}

type CollectedTexture = { texUid: bigint; fileName?: string; texture: THREE.Texture };
type CollectedScene = {
  materials: Map<THREE.Material, { uid: bigint }>;
  textures?: { textures: Map<THREE.Texture, CollectedTexture> };
  uids: unknown;
  templates: unknown;
  connections: [string, bigint, bigint, string?][];
};

/** The upstream Phong collector omits the two MeshStandard PBR texture slots. */
function collectPbrTextureBindings(scene: CollectedScene): void {
  if (!scene.textures) return;
  for (const [material, entry] of scene.materials) {
    for (const [slot, property] of [["roughnessMap", "Maya|TEX_roughness_map"], ["metalnessMap", "Maya|TEX_metallic_map"]] as const) {
      const texture = (material as THREE.MeshStandardMaterial)[slot];
      if (!texture?.isTexture) continue;
      const existing = scene.textures.textures.get(texture);
      if (existing) {
        scene.connections.push(["OP", existing.texUid, entry.uid, property]);
        continue;
      }
      const connections: CollectedScene["connections"] = [];
      const plan = collectTextures({ materials: new Map([[{ map: texture }, entry]]), uids: scene.uids, templates: scene.templates, connections }) as { textures: Map<THREE.Texture, CollectedTexture> };
      for (const [key, value] of plan.textures) scene.textures.textures.set(key, value);
      for (const connection of connections) {
        if (connection[0] === "OP") connection[3] = property;
        scene.connections.push(connection);
      }
    }
  }
}

function disposeClonedExportRoot(exportRoot: THREE.Object3D): void {
  exportRoot.traverse((child) => {
    const mesh = child as THREE.Mesh;
    if (!mesh.isMesh) return;
    mesh.geometry?.dispose?.();
    for (const material of materialArray(mesh.material)) {
      material.dispose?.();
    }
  });
}

function cloneFbxExportRoot(object: THREE.Object3D, modelType: FbxExportOptions["modelType"]): THREE.Object3D {
  const sourceMeshes: THREE.Mesh[] = [];
  object.traverse((node) => { if ((node as THREE.Mesh).isMesh) sourceMeshes.push(node as THREE.Mesh); });
  const root = object.clone(true);
  const textures = new Map<THREE.Texture, THREE.Texture>();
  let meshIndex = 0;
  root.traverse((node) => {
    const mesh = node as THREE.Mesh;
    if (!mesh.isMesh) return;
    const source = sourceMeshes[meshIndex++];
    mesh.geometry = source.geometry.clone();
    // Object3D.clone shares resources. Export must own everything it mutates or disposes.
    const cloneMaterial = (material: THREE.Material) => {
      const cloned = material.clone() as THREE.Material & Record<string, unknown>;
      for (const [key, value] of Object.entries(cloned)) {
        if (!(value instanceof THREE.Texture)) continue;
        let texture = textures.get(value);
        if (!texture) { texture = value.clone(); textures.set(value, texture); }
        cloned[key] = texture;
      }
      return cloned;
    };
    mesh.material = Array.isArray(source.material) ? source.material.map(cloneMaterial) : cloneMaterial(source.material);
    if (modelType !== "gvs") return;
    for (const channel of ["uv", "uv1", "uv2", "uv3"]) {
      const uv = mesh.geometry.getAttribute(channel);
      if (!uv) continue;
      const original = source.geometry.getAttribute(channel);
      const base = getPreviewUvBase(source.geometry, channel);
      const validBase = base && base.length === original.count * 2;
      for (let i = 0; i < uv.count; i++) {
        uv.setXY(i, validBase ? base[i * 2] : original.getX(i), 1 - (validBase ? base[i * 2 + 1] : original.getY(i)));
      }
      uv.needsUpdate = true;
    }
  });
  return root;
}

export async function buildFbxExportBytes(
  object: THREE.Object3D,
  options?: FbxExportOptions,
): Promise<Uint8Array> {
  const exportTextures = options?.exportTextures ?? false;
  const upAxis = options?.upAxis ?? "y_up";
  const outputDir = options?.outputDir ?? "";
  const textureState = options?.textureState ?? {
    usedNames: new Set<string>(),
    sourceToRelative: new Map<string, string>(),
  };

  object.updateMatrixWorld(true);
  const exportRoot = cloneFbxExportRoot(object, options?.modelType);

  const exporter = new FBXExporter();
  if (exportTextures) {
    exporter.register((sceneData) => {
      collectPbrTextureBindings(sceneData as CollectedScene);
      const textureEntries = sceneData.textures?.textures as
        | Map<THREE.Texture, { fileName?: string; texture?: THREE.Texture }>
        | undefined;
      if (!textureEntries) return;
      for (const [, entry] of textureEntries) {
        const relativePath = (entry.texture?.userData as { fbxExportRelativePath?: unknown })
          .fbxExportRelativePath;
        if (typeof relativePath === "string" && relativePath.length > 0) {
          entry.fileName = relativePath;
        }
      }
    });
  }

  try {
    if (exportTextures && outputDir.trim().length > 0) {
      await prepareTexturesForFbxExport(exportRoot, outputDir, textureState, options);
    } else if (!exportTextures) {
      stripMaterialTextures(exportRoot);
    }
    const bytes = await exporter.parseAsync(exportRoot, {
      preset: resolveFbxExportPreset(upAxis),
      embedTextures: false,
      includeAnimations: false,
      creator: "EXVS2 Model Editor",
    });
    if (bytes.byteLength === 0) {
      throw new Error("FBX export found no mesh geometry");
    }
    return bytes;
  } finally {
    disposeClonedExportRoot(exportRoot);
  }
}

export async function buildFbxExportContent(
  object: THREE.Object3D,
  options?: FbxExportOptions,
): Promise<Uint8Array> {
  return buildFbxExportBytes(object, options);
}

export async function writeObjectAsFBX(
  object: THREE.Object3D,
  filePath: string,
  options?: FbxExportOptions,
): Promise<string> {
  const outputDir = options?.outputDir ?? filePath.replace(/[/\\][^/\\]*$/, "");
  const textureState = options?.textureState ?? {
    usedNames: new Set<string>(),
    sourceToRelative: new Map<string, string>(),
  };
  const bytes = await buildFbxExportBytes(object, {
    outputDir,
    exportTextures: options?.exportTextures ?? false,
    upAxis: options?.upAxis ?? "y_up",
    textureState,
    modelType: options?.modelType,
    sourceTextures: options?.sourceTextures,
    textureExporter: options?.textureExporter,
  });
  await writeFile(filePath, bytes);
  return filePath;
}

export { sanitizeExportName };
