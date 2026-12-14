import { useThree } from "@react-three/fiber";
import { useLayoutEffect } from "react";
import {
  ACESFilmicToneMapping,
  CanvasTexture,
  Color,
  EquirectangularReflectionMapping,
  PMREMGenerator,
  ShaderChunk,
  SRGBColorSpace,
  type WebGLRenderTarget,
} from "three";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";

// The workbench uses separate single-channel textures, not glTF's packed ORM.
export function workbenchFragmentShader(fragment: string, normalBc5: boolean): string {
  const pbr = fragment
    .replace("#include <roughnessmap_fragment>", ShaderChunk.roughnessmap_fragment
      .replace("texelRoughness.g", "texelRoughness.r"))
    .replace("#include <metalnessmap_fragment>", ShaderChunk.metalnessmap_fragment
      .replace("texelMetalness.b", "texelMetalness.r"));
  if (!normalBc5) return pbr;
  return pbr.replace("#include <normal_fragment_maps>", ShaderChunk.normal_fragment_maps
    .replace(/(vec3 mapN = [^;]+;)/, "$1\nmapN.z = sqrt(max(1.0 - dot(mapN.xy, mapN.xy), 0.0));"));
}

function studioBackdrop() {
  const canvas = document.createElement("canvas");
  canvas.width = 1024;
  canvas.height = 512;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  const gradient = ctx.createLinearGradient(0, 0, 0, canvas.height);
  gradient.addColorStop(0, "#29384b");
  gradient.addColorStop(0.49, "#536478");
  gradient.addColorStop(1, "#303948");
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  texture.mapping = EquirectangularReflectionMapping;
  return texture;
}

export function WorkbenchLighting() {
  const gl = useThree(s => s.gl);
  const scene = useThree(s => s.scene);
  const invalidate = useThree(s => s.invalidate);
  useLayoutEffect(() => {
    const { environment, environmentIntensity } = scene;
    const toneMapping = gl.toneMapping;
    const sky = studioBackdrop();
    gl.toneMapping = ACESFilmicToneMapping;
    scene.background = sky ?? new Color("#536478");
    const generator = new PMREMGenerator(gl);
    const room = new RoomEnvironment();
    let reflection: WebGLRenderTarget | undefined;
    try {
      reflection = generator.fromScene(room, 0.04);
      scene.environment = reflection.texture;
      scene.environmentIntensity = 0.6;
    } catch (error) {
      console.warn("Studio reflections unavailable", error);
    } finally {
      room.dispose();
      generator.dispose();
    }
    invalidate();
    return () => {
      gl.toneMapping = toneMapping;
      scene.environment = environment;
      scene.environmentIntensity = environmentIntensity;
      if (scene.background === sky || !sky) scene.background = null;
      sky?.dispose();
      reflection?.dispose();
      invalidate();
    };
  }, [gl, scene, invalidate]);
  return <>
    <hemisphereLight args={[0xdce9ff, 0x526070, 1]} />
    <directionalLight color={0xffffff} intensity={2} position={[20, 40, 30]} />
  </>;
}
