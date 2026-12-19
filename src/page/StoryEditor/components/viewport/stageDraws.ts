import * as THREE from "three";
import {
  buildDrawListFromBundle,
  buildMatlLookup,
  buildTextureRefToPathMap,
  resolveMaterialBinding,
  type ResolvedMaterialBinding,
} from "@/components/ssbh-model-preview/meshFromSsbh";
import type { BuiltMeshDraw, SsbhModelPreviewBundle } from "@/components/ssbh-model-preview/types";
import type { StageModelInstance } from "../../hooks/useStoryStage";

// A stage model's draws (geometry with its BVH, and the material binding), built once per bundle: an object folder
// drawn at several placements shares one set of geometries, and the stage surface sampler reads the same ones.

const DEG2RAD = Math.PI / 180;

/** A placement's rotation: degrees X / Y / Z, applied X first, then Y, then Z (three.js order ZYX). */
export function placementRotation(instance: StageModelInstance): THREE.Euler {
  return new THREE.Euler(instance.rotationDeg[0] * DEG2RAD, instance.rotationDeg[1] * DEG2RAD, instance.rotationDeg[2] * DEG2RAD, "ZYX");
}

export interface DrawWithBinding {
  draw: BuiltMeshDraw;
  binding: ResolvedMaterialBinding;
}

const drawCache = new WeakMap<SsbhModelPreviewBundle, DrawWithBinding[]>();

function buildDraws(bundle: SsbhModelPreviewBundle): DrawWithBinding[] {
  if (!bundle.modl || !bundle.mesh) return [];
  const draws = buildDrawListFromBundle(
    bundle.modl as Parameters<typeof buildDrawListFromBundle>[0],
    bundle.mesh as Parameters<typeof buildDrawListFromBundle>[1],
    (bundle.skel ?? undefined) as Parameters<typeof buildDrawListFromBundle>[2],
  );
  const matl = buildMatlLookup(bundle.matl as Parameters<typeof buildMatlLookup>[0]);
  const refs = buildTextureRefToPathMap(bundle);
  return draws.map((draw) => ({ draw, binding: resolveMaterialBinding(draw.materialLabel, matl, refs) }));
}

export function drawsOf(bundle: SsbhModelPreviewBundle): DrawWithBinding[] {
  const cached = drawCache.get(bundle);
  if (cached) return cached;
  const built = buildDraws(bundle);
  drawCache.set(bundle, built);
  return built;
}

/** Releases a bundle's draw geometries (built for this page only; R3F does not dispose a geometry passed as a prop). */
export function releaseDraws(bundle: SsbhModelPreviewBundle): void {
  const draws = drawCache.get(bundle);
  if (!draws) return;
  for (const { draw } of draws) draw.geometry.dispose();
  drawCache.delete(bundle);
}
