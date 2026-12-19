import { useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { useThree } from "@react-three/fiber";
import * as THREE from "three";
import type { ResolvedMaterialBinding, ResolvedTextureSampling } from "@/components/ssbh-model-preview/meshFromSsbh";
import type { SsbhModelPreviewBundle } from "@/components/ssbh-model-preview/types";
import { ensureNutexbPngCache } from "@/services/storyEditor/storyStageService";
import type { StageModelInstance } from "../../hooks/useStoryStage";
import { drawsOf, placementRotation, releaseDraws } from "./stageDraws";

// The stage's models in the Story Editor's standard look: lit with their base colour texture (the PNG cache of the
// nutexb the material binds), the sky unlit. The stage is scenery here: it never takes the pointer (the story objects
// are picked on their own layer).

const PNG_CHUNK = 8;
/** Joins texture paths into one key (a character no Windows path holds). */
const PATH_SEPARATOR = "|";
function wrapping(mode: ResolvedTextureSampling["wrapS"]): THREE.Wrapping {
  switch (mode) {
    case "Repeat": return THREE.RepeatWrapping;
    case "MirroredRepeat": return THREE.MirroredRepeatWrapping;
    case "ClampToBorder":
    case "ClampToEdge": return THREE.ClampToEdgeWrapping;
  }
}

/** Base colour textures by nutexb path (`pathsKey`: the paths joined by PATH_SEPARATOR), loaded from the PNG cache a few at a time.
 * The stage streams in chunks, so the wanted set grows: only paths not loaded yet are fetched, and a texture no longer
 * wanted is released. */
function useStageTextures(pathsKey: string): { textures: Map<string, THREE.Texture>; problems: string[] } {
  const invalidate = useThree((s) => s.invalidate);
  const cache = useRef(new Map<string, THREE.Texture>());
  const failures = useRef(new Map<string, string>());
  const [textures, setTextures] = useState<Map<string, THREE.Texture>>(() => new Map());
  const [problems, setProblems] = useState<string[]>([]);
  useEffect(() => {
    const wanted = new Set(pathsKey ? pathsKey.split(PATH_SEPARATOR) : []);
    for (const [path, texture] of cache.current) {
      if (wanted.has(path)) continue;
      texture.dispose();
      cache.current.delete(path);
    }
    for (const path of [...failures.current.keys()]) if (!wanted.has(path)) failures.current.delete(path);
    const missing = [...wanted].filter((path) => !cache.current.has(path) && !failures.current.has(path));
    const publish = () => {
      setTextures(new Map(cache.current));
      setProblems([...failures.current].map(([path, error]) => `${path}: ${error}`));
    };
    publish();
    let cancelled = false;
    const loader = new THREE.TextureLoader();
    (async () => {
      for (let offset = 0; offset < missing.length; offset += PNG_CHUNK) {
        const chunk = missing.slice(offset, offset + PNG_CHUNK);
        try {
          const entries = await ensureNutexbPngCache(chunk);
          if (cancelled) return;
          for (const entry of entries) {
            if (entry.error) {
              failures.current.set(entry.nutexbPath, entry.error);
              continue;
            }
            const texture = loader.load(convertFileSrc(entry.pngPath), () => invalidate());
            // Nutexb pixels are uploaded with flipY false (MapViewport's rule for the same PNG cache).
            texture.flipY = false;
            texture.colorSpace = THREE.SRGBColorSpace;
            cache.current.set(entry.nutexbPath, texture);
          }
        } catch (error: unknown) {
          if (cancelled) return;
          const message = error instanceof Error ? error.message : String(error);
          for (const path of chunk) failures.current.set(path, message);
        }
        publish();
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [pathsKey, invalidate]);
  useEffect(() => {
    const owned = cache.current;
    return () => {
      for (const texture of owned.values()) texture.dispose();
      owned.clear();
    };
  }, []);
  return { textures, problems };
}

function StageMaterial({ binding, texture, sky }: { binding: ResolvedMaterialBinding; texture: THREE.Texture | undefined; sky: boolean }) {
  const material = useMemo(() => {
    const transparent = binding.renderHints.isTransparent;
    if (texture) {
      const wrapS = wrapping(binding.sampling.map.wrapS);
      const wrapT = wrapping(binding.sampling.map.wrapT);
      if (texture.wrapS !== wrapS || texture.wrapT !== wrapT) {
        texture.wrapS = wrapS;
        texture.wrapT = wrapT;
        // A texture already uploaded takes new sampling only when uploaded again.
        if (texture.image) texture.needsUpdate = true;
      }
    }
    const common = { map: texture ?? null, transparent, alphaTest: transparent ? 0.02 : 0, depthWrite: !transparent };
    return sky
      ? new THREE.MeshBasicMaterial({ ...common, color: texture ? 0xffffff : 0x6b8fb8 })
      : new THREE.MeshStandardMaterial({ ...common, color: texture ? 0xffffff : 0x8a8f86, roughness: 0.85, metalness: 0 });
  }, [binding, texture, sky]);
  useEffect(() => () => material.dispose(), [material]);
  return <primitive object={material} attach="material" />;
}

function StageModel({ instance, textures }: { instance: StageModelInstance; textures: Map<string, THREE.Texture> }) {
  const draws = useMemo(() => drawsOf(instance.bundle), [instance.bundle]);
  const rotation = useMemo(() => placementRotation(instance), [instance]);
  return (
    <group position={instance.position} rotation={rotation} scale={instance.scale}>
      {draws.map(({ draw, binding }) => (
        <mesh key={draw.key} geometry={draw.geometry} raycast={() => undefined} renderOrder={instance.sky ? -1 : 0}>
          <StageMaterial binding={binding} texture={binding.texturePaths.mapPath ? textures.get(binding.texturePaths.mapPath) : undefined} sky={instance.sky} />
        </mesh>
      ))}
    </group>
  );
}

export function StageMeshes({ instances, onProblems }: { instances: StageModelInstance[]; onProblems: (problems: string[]) => void }) {
  // A string key: the instance list grows with every streamed chunk, the texture set much less often.
  const pathsKey = useMemo(() => {
    const unique = new Set<string>();
    for (const instance of instances) {
      for (const { binding } of drawsOf(instance.bundle)) {
        if (binding.texturePaths.mapPath) unique.add(binding.texturePaths.mapPath);
      }
    }
    return [...unique].sort().join(PATH_SEPARATOR);
  }, [instances]);
  const { textures, problems } = useStageTextures(pathsKey);
  useEffect(() => onProblems(problems), [problems, onProblems]);
  useEffect(() => () => onProblems([]), [onProblems]);
  // Geometries of bundles that left the stage (another stage folder) are released, and all of them on unmount.
  const owned = useRef(new Set<SsbhModelPreviewBundle>());
  useEffect(() => {
    const current = new Set(instances.map((instance) => instance.bundle));
    for (const bundle of owned.current) {
      if (current.has(bundle)) continue;
      releaseDraws(bundle);
      owned.current.delete(bundle);
    }
    for (const bundle of current) owned.current.add(bundle);
  }, [instances]);
  useEffect(() => {
    const bundles = owned.current;
    return () => {
      for (const bundle of bundles) releaseDraws(bundle);
      bundles.clear();
    };
  }, []);
  return (
    <group name="stage">
      {instances.map((instance) => <StageModel key={instance.key} instance={instance} textures={textures} />)}
    </group>
  );
}
