// Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce projet.
// Upphovsperson kjjkjjzyayufqza. Produkt EXVS Mod Project. Kalla
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
// Ne jamais remplacer ni supprimer les noms d'auteur de cet avis.

import { join, tempDir } from "@tauri-apps/api/path";
import { mkdir, remove } from "@tauri-apps/plugin-fs";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { stageUnitModelStaticMesh } from "@/page/UnitModelEdit/utils/unitModelModelService";
import { createNumatbTemplateFromPaths } from "@/page/UnitModelEdit/utils/unitModelNumatbTemplateService";
import type { UnitModelManagerFormatAdapter, UnitModelManagerMutationSummary } from "@/page/UnitModelEdit/utils/unitModelManagerFormatAdapter";
import { gvsApi } from "../api";
import type { GvsUnitModelInventory, GvsUnitModelModdingPreview, GvsUnitModelModdingRequest, GvsUnitModelModdingResult } from "./gvsUnitModelModdingTypes";

const keyFor = (request: GvsUnitModelModdingRequest) => JSON.stringify(request);
const textureKey = (value: string) => (value.replace(/\\/g, "/").split("/").pop() ?? value).toLowerCase().replace(/(?:\.nutexb)+$/, "");
const texturePathKey = (value: string) => value.trim().replace(/\\/g, "/").replace(/^\/\/\?\//, "").toLowerCase().replace(/(?:\.nutexb)+$/, "");

/** A label is only a UI key. Every write addresses a manifest NUMDLB path. */
export function createGvsModelManagerAdapter({ packageDir, inventory }: {
  packageDir: string;
  inventory: GvsUnitModelInventory;
}): UnitModelManagerFormatAdapter {
  const names = new Map<string, number>();
  for (const model of inventory.models) names.set(model.name, (names.get(model.name) ?? 0) + 1);
  const labels = new Map(inventory.models.map((model) => [names.get(model.name) === 1 ? model.name : model.modelPath, model]));
  const modelTextures = inventory.textures.filter((texture) => texture.role === "textures");
  const absoluteTexturePath = (path: string) => `${packageDir.replace(/[\\/]+$/, "")}/${path.replace(/\\/g, "/")}`;
  const texturePaths = new Map<string, Set<string>>();
  const textureRoleNames = new Map<string, Set<string>>();
  const textureNames = new Map<string, Set<string>>();
  const textureBasenames = new Map<string, Set<string>>();
  const addAlias = (aliases: Map<string, Set<string>>, alias: string, source: string) => {
    const key = texturePathKey(alias);
    const sources = aliases.get(key) ?? new Set<string>();
    sources.add(source);
    aliases.set(key, sources);
  };
  for (const texture of modelTextures) {
    const source = texturePathKey(absoluteTexturePath(texture.path));
    addAlias(texturePaths, texture.path, source);
    addAlias(texturePaths, absoluteTexturePath(texture.path), source);
    const path = texture.path.replace(/\\/g, "/");
    const parent = path.slice(0, path.lastIndexOf("/"));
    if (parent) addAlias(textureRoleNames, `${parent}/${texture.name}`, source);
    const role = path.split("/").find((segment) => /^textures(?:_\d+)?$/i.test(segment));
    if (role) {
      addAlias(textureRoleNames, `${role}/${texture.name}`, source);
      addAlias(textureRoleNames, `${role}/${textureKey(path)}`, source);
    }
    addAlias(textureNames, texture.name, source);
    addAlias(textureBasenames, textureKey(texture.path), source);
  }
  const resolvesTexture = (reference: string) => {
    let key = texturePathKey(reference).replace(/^(?:\.{1,2}\/)+/, "");
    const gamePath = /^\/002chara\/(?:[a-z0-9_-]+\/)*(textures(?:_\d+)?)\/([^/]+)$/.exec(key);
    if (gamePath) key = `${gamePath[1]}/${gamePath[2]}`;
    const sharedPath = /^share\/(textures(?:_\d+)?\/[^/]+)$/.exec(key);
    if (sharedPath) key = sharedPath[1];
    const matches = key.includes("/")
      ? texturePaths.get(key) ?? textureRoleNames.get(key)
      : textureNames.get(key) ?? textureBasenames.get(key);
    return matches?.size === 1;
  };
  const reviewed = new Map<string, GvsUnitModelModdingPreview>();
  const target = (label: string) => {
    const model = labels.get(label);
    if (!model) throw new Error(`GVS model no longer exists: ${label}`);
    return model;
  };
  const preview = async (request: GvsUnitModelModdingRequest) => {
    const result = await gvsApi.previewUnitModelModding(packageDir, request);
    reviewed.set(keyFor(request), result);
    return result;
  };
  const apply = async (request: GvsUnitModelModdingRequest): Promise<UnitModelManagerMutationSummary> => {
    const scan = reviewed.get(keyFor(request));
    if (!scan) throw new Error("Review the GVS model preview before applying this change.");
    if (scan.blockers.length) throw new Error(scan.blockers.join("\n"));
    const result: GvsUnitModelModdingResult = await gvsApi.applyUnitModelModding(packageDir, request, scan.fingerprint);
    reviewed.clear();
    return { modelCount: result.models.length, totalFiles: result.totalFiles, removedFiles: result.removedPaths };
  };
  const replaceRequest = (label: string, sourceDir: string, scope: "modelFolder" | "numshbOnly"): GvsUnitModelModdingRequest => ({ kind: "modelReplace", targetModelPath: target(label).modelPath, sourceDir, scope });

  const adapter: UnitModelManagerFormatAdapter = {
    type: "gvs",
    documentPath: inventory.manifestPath,
    textureOptions: {
      entries: modelTextures.map((texture) => ({
        id: texture.path,
        filename: textureNames.get(texturePathKey(texture.name))?.size === 1
          ? `${texture.name.replace(/(?:\.nutexb)+$/i, "")}.nutexb`
          : texture.path.replace(/\\/g, "/"),
        status: "existing",
        scope: "model",
        infoCategory: null,
        format: texture.format,
        width: texture.width,
        height: texture.height,
        sizeBytes: texture.byteLength,
        referencedBy: texture.referencedBy,
        thumbnailDataUrl: null,
        nutexbPath: absoluteTexturePath(texture.path),
        sourceImagePath: null,
      })),
      recentEntryIds: [],
      preserveTexturePaths: true,
      validateReferences: async ({ references }) => ({
        unresolvedReferences: references.filter((reference) => !resolvesTexture(reference)),
      }),
    },
    models: [...labels].map(([label, model]) => {
      const paths = [model.modelPath, model.meshPath, model.skeletonPath, ...model.materialPaths, model.jnttblPath, model.nuhlpbPath].filter((path): path is string => Boolean(path));
      return {
        label,
        node: { id: model.modelPath, kind: "folder", role: "model-group", label, fileUrl: model.modelPath, children: paths.map((path) => ({ id: path, kind: "item", label: path.split("/").pop() ?? path, fileUrl: path, fileType: `.${path.split(".").pop()}` })) },
        fileTypes: [...new Set(paths.map((path) => `.${path.split(".").pop()}`))],
      };
    }),
    async validateSourceFolder(sourceDir) {
      const result = await preview({ kind: "modelAdd", sourceDir });
      if (!result.source) throw new Error(result.blockers.join("\n") || "GVS source model could not be inspected.");
      const sourceNames = new Set(result.source.sourceTexturesFound.map(textureKey));
      const poolNames = new Set([
        ...inventory.textureNames,
        ...inventory.textures.flatMap((texture) => [texture.name, texture.path]),
      ].map(textureKey));
      const referenced = result.source.textureReferences;
      return { validation: result.source, texturePlan: { referenced, reusedFromPool: referenced.filter((name) => poolNames.has(textureKey(name))), copiedFromSource: referenced.filter((name) => !poolNames.has(textureKey(name)) && sourceNames.has(textureKey(name))), missing: referenced.filter((name) => !poolNames.has(textureKey(name)) && !sourceNames.has(textureKey(name))) }, warnings: result.warnings, blockers: result.blockers };
    },
    addModel: (sourceDir) => apply({ kind: "modelAdd", sourceDir }),
    async removeModel(label) {
      const request: GvsUnitModelModdingRequest = { kind: "modelRemove", targetModelPath: target(label).modelPath };
      await preview(request);
      return apply(request);
    },
    async previewReplacement(label, sourceDir) {
      const result = await preview(replaceRequest(label, sourceDir, "modelFolder"));
      if (!result.fullPreview) throw new Error(result.blockers.join("\n") || "GVS full-model compatibility report is unavailable.");
      return { ...result.fullPreview, blockers: [...new Set([...result.fullPreview.blockers, ...result.blockers])], warnings: [...new Set([...result.fullPreview.warnings, ...result.warnings])] };
    },
    async previewNumshbReplacement(label, sourceDir) {
      const result = await preview(replaceRequest(label, sourceDir, "numshbOnly"));
      if (!result.numshbPreview) throw new Error(result.blockers.join("\n") || "GVS mesh compatibility report is unavailable.");
      return { ...result.numshbPreview, blockers: [...new Set([...result.numshbPreview.blockers, ...result.blockers])], warnings: [...new Set([...result.numshbPreview.warnings, ...result.warnings])] };
    },
    replaceModel: (label, sourceDir) => apply(replaceRequest(label, sourceDir, "modelFolder")),
    replaceNumshb: (label, sourceDir) => apply(replaceRequest(label, sourceDir, "numshbOnly")),
    stageStaticMesh: (options, onProgress) => stageUnitModelStaticMesh({
      modelRoot: packageDir,
      ...options,
      modelType: "gvs",
      config: { ...options.config, ssbhConfig: options.config.ssbhConfig ? { ...options.config.ssbhConfig, writeJnttbl: true } : null },
    }, onProgress),
    async importStaticMesh(options, onProgress) {
      const outputDir = await join(await tempDir(), "gvs-unit-model-import", crypto.randomUUID());
      try {
        await mkdir(outputDir, { recursive: true });
        await adapter.stageStaticMesh({ ...options, outputDir }, onProgress);
        const request: GvsUnitModelModdingRequest = { kind: "modelAdd", sourceDir: outputDir };
        await preview(request);
        onProgress({ kind: "status", phase: "write", label: "Committing validated GVS model resources..." });
        const result = await apply(request);
        onProgress({ kind: "complete" });
        return result;
      } finally {
        try { await remove(outputDir, { recursive: true }); } catch { /* Temporary output cleanup is best effort. */ }
      }
    },
    async revealModel(model) { await revealItemInDir(await join(packageDir, target(model.label).modelPath)); },
    async createNumatbTemplate(model) {
      const entry = target(model.label);
      if (!entry.mayaMaterialPath || !entry.nustMaterialPath) throw new Error("Both real Maya and Nust material profiles are required to create a GVS template.");
      const [maya, nust] = await Promise.all([join(packageDir, entry.mayaMaterialPath), join(packageDir, entry.nustMaterialPath)]);
      return createNumatbTemplateFromPaths({ paths: { maya, nust }, templateName: model.label });
    },
  };
  return adapter;
}
