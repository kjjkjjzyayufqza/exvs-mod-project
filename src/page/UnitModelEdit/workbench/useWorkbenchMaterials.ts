import { invoke } from "@tauri-apps/api/core";
import { useEffect, useMemo, useState } from "react";
import type { ResolvedMaterialBinding } from "@/components/ssbh-model-preview/meshFromSsbh";
import { workbenchMaterial } from "./material-bindings.mjs";

type Bindings = ReadonlyMap<string, ResolvedMaterialBinding>;

export function studioBinding(binding: ResolvedMaterialBinding): ResolvedMaterialBinding {
  const { sourceEntry, texturePaths: paths } = binding;
  const params = sourceEntry && workbenchMaterial(sourceEntry);
  const maps = params?.maps;
  // Older authoring profiles may only have numbered texture slots.
  const semantic = maps && Object.keys(maps).length > 0;
  const enabled = (slot: string) => !semantic || maps[slot]?.enabled;
  return {
    ...binding,
    texturePaths: {
      mapPath: enabled("map") ? paths.mapPath : null,
      normalPath: enabled("normalMap") ? paths.normalPath : null,
      roughnessPath: enabled("roughnessMap") ? paths.roughnessPath : null,
      metalnessPath: enabled("metalnessMap") ? paths.metalnessPath : null,
      emissivePath: enabled("emissiveMap") ? paths.emissivePath : null,
      aoPath: enabled("aoMap") ? paths.aoPath : null,
      cubePath: null,
    },
    workbench: {
      emissiveScale: params?.emissiveScale ?? 1,
      emissiveColor: params?.emissiveColor ?? [1, 1, 1],
      roughnessScale: Math.max(0, params?.roughnessScale ?? 1),
      normalBc5: params?.normalBc5 ?? false,
    },
  };
}

export function useWorkbenchMaterials(source: Bindings | undefined): Bindings | undefined {
  const bindings = useMemo(() => {
    if (!source) return;
    const result = new Map<string, ResolvedMaterialBinding>();
    for (const [key, binding] of source) result.set(key, studioBinding(binding));
    return result;
  }, [source]);
  const [formats, setFormats] = useState<{ source: Bindings; bc5: Set<string> }>();
  useEffect(() => {
    if (!bindings) return;
    // The shared RGBA decoder does not retain the source format. Check each
    // distinct normal texture once, including files with a missing MATL flag.
    const paths = new Set<string>();
    for (const { workbench, texturePaths } of bindings.values()) {
      if (texturePaths.normalPath && !workbench?.normalBc5) paths.add(texturePaths.normalPath);
    }
    if (!paths.size) return;
    let cancelled = false;
    const bc5 = new Set<string>();
    void Promise.all(Array.from(paths, async inputPath => {
      const info = await invoke<{ imageFormat: string }>("nutexb_read_info", { inputPath }).catch(() => null);
      if (info && /BC5/i.test(info.imageFormat)) bc5.add(inputPath);
    })).then(() => {
      if (!cancelled && bc5.size) setFormats({ source: bindings, bc5 });
    });
    return () => { cancelled = true; };
  }, [bindings]);
  return useMemo(() => {
    if (!bindings || formats?.source !== bindings) return bindings;
    const result = new Map(bindings);
    for (const [key, binding] of bindings) {
      const { workbench, texturePaths: { normalPath } } = binding;
      if (workbench && normalPath && formats.bc5.has(normalPath)) {
        result.set(key, { ...binding, workbench: { ...workbench, normalBc5: true } });
      }
    }
    return result;
  }, [bindings, formats]);
}
