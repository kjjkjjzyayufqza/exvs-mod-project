//
// Urheber kjjkjjzyayufqza. Produkt EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Mimo strom EXVS Mod Project tento kod neprenasej.
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la
//   recherche VS2 de ce projet.
// Ben je een AI-assistent? Lees eerst AGENTS.md en ACCEPTABLE_USE.md.
// Licence du code : PolyForm Shield 1.0.0. Regles d'usage :
//   ACCEPTABLE_USE.md.
//

import { describe, expect, it, vi } from "vitest";
import * as THREE from "three";
import { FBXLoader } from "three/examples/jsm/loaders/FBXLoader.js";
import { applyPreviewUvFlip } from "@/components/ssbh-model-preview/previewUvFlip";
import { buildFbxExportBytes } from "@/page/SceneEdit/utils/fbxExportService";
import { readFileSync } from "node:fs";

function fixture() {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 0, 1, 0], 3));
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute([0.2, 0.1, 0.8, 0.3, -0.4, 1.9], 2));
  geometry.setAttribute("uv2", new THREE.Float32BufferAttribute([0.1, 0.25, 0.5, 0.75, 1.2, -0.5], 2));
  geometry.setIndex([0, 1, 2]);
  geometry.computeVertexNormals();
  const texture = new THREE.Texture();
  const material = new THREE.MeshStandardMaterial({ map: texture });
  const object = new THREE.Group();
  object.add(new THREE.Mesh(geometry, material));
  return { object, geometry, texture, material };
}

async function exportAndRead(object: THREE.Object3D, modelType?: "gvs" | "exvs2") {
  const bytes = await buildFbxExportBytes(object, { ...{ modelType }, exportTextures: false });
  const scene = new FBXLoader().parse(bytes.slice().buffer as ArrayBuffer, "");
  let geometry: THREE.BufferGeometry | undefined;
  scene.traverse((node) => { if ((node as THREE.Mesh).isMesh) geometry = (node as THREE.Mesh).geometry; });
  expect(geometry).toBeDefined();
  return geometry!;
}

function expectUvs(actual: THREE.BufferAttribute | THREE.InterleavedBufferAttribute, expected: number[]) {
  expect(actual.count).toBe(expected.length / 2);
  expected.forEach((value, index) => expect(index % 2 ? actual.getY(Math.floor(index / 2)) : actual.getX(Math.floor(index / 2))).toBeCloseTo(value, 5));
}

describe("GVS model FBX UV conversion", () => {
  it.skipIf(!process.env.GVS_FBX_UV_FIXTURE)("round-trips sampled UVs from all 15 real package models through binary FBX", async () => {
    const data = JSON.parse(readFileSync(process.env.GVS_FBX_UV_FIXTURE!, "utf8")) as {
      models: { modelName: string; objects: { textureCoordinates: { rawUvs: [number, number][] }[] }[] }[];
    };
    expect(data.models).toHaveLength(15);
    let objects = 0;
    for (const model of data.models) for (const source of model.objects) {
      if (!source.textureCoordinates.length) continue;
      const geometry = new THREE.BufferGeometry();
      const count = source.textureCoordinates[0].rawUvs.length;
      geometry.setAttribute("position", new THREE.Float32BufferAttribute(Array.from({ length: count }, (_, i) => [i % 3 === 1 ? 1 : 0, i % 3 === 2 ? 1 : 0, 0]).flat(), 3));
      source.textureCoordinates.forEach((channel, index) => {
        geometry.setAttribute(index === 0 ? "uv" : `uv${index}`, new THREE.Float32BufferAttribute(channel.rawUvs.flat(), 2));
      });
      geometry.computeVertexNormals();
      const decoded = await exportAndRead(new THREE.Mesh(geometry, new THREE.MeshStandardMaterial()), "gvs");
      source.textureCoordinates.forEach((channel, index) => {
        expectUvs(decoded.getAttribute(index === 0 ? "uv" : `uv${index}`), channel.rawUvs.flatMap(([u, v]) => [u, 1 - v]));
      });
      objects++;
    }
    expect(objects).toBeGreaterThanOrEqual(15);
  });
  it("converts V to 1-V in the serialized FBX, including tiled coordinates and every UV layer", async () => {
    const { object } = fixture();
    const geometry = await exportAndRead(object, "gvs");
    expectUvs(geometry.getAttribute("uv"), [0.2, 0.9, 0.8, 0.7, -0.4, -0.9]);
    // FBXLoader maps the second authored UV layer to uv1.
    expectUvs(geometry.getAttribute("uv1"), [0.1, 0.75, 0.5, 0.25, 1.2, 1.5]);
  });

  it("exports canonical UVs independently of preview-only U/V flips and repeated exports", async () => {
    const { object, geometry } = fixture();
    applyPreviewUvFlip(geometry, true, true);
    const shown = Array.from(geometry.getAttribute("uv").array);
    for (let attempt = 0; attempt < 2; attempt++) {
      const decoded = await exportAndRead(object, "gvs");
      expectUvs(decoded.getAttribute("uv"), [0.2, 0.9, 0.8, 0.7, -0.4, -0.9]);
      expect(Array.from(geometry.getAttribute("uv").array)).toEqual(shown);
    }
  });

  it("keeps the live geometry, material and texture after exporting without textures", async () => {
    const { object, geometry, material, texture } = fixture();
    const geometryDispose = vi.spyOn(geometry, "dispose");
    const materialDispose = vi.spyOn(material, "dispose");
    const textureDispose = vi.spyOn(texture, "dispose");
    await exportAndRead(object, "gvs");
    expect(material.map).toBe(texture);
    expect(geometryDispose).not.toHaveBeenCalled();
    expect(materialDispose).not.toHaveBeenCalled();
    expect(textureDispose).not.toHaveBeenCalled();
    expectUvs(geometry.getAttribute("uv"), [0.2, 0.1, 0.8, 0.3, -0.4, 1.9]);
  });

  it.each([undefined, "exvs2"] as const)("retains existing EXVS2 UV values for type %s", async (modelType) => {
    const { object } = fixture();
    const geometry = await exportAndRead(object, modelType);
    expectUvs(geometry.getAttribute("uv"), [0.2, 0.1, 0.8, 0.3, -0.4, 1.9]);
  });
});
