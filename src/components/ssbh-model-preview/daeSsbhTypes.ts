import type { SsbhDaeAnalysisReport, SsbhDaeConvertStats, SsbhDaeUpAxis } from "./ssbhDaeIoService";
import type { MatlDataJson, MatlEntryJson } from "./types";

export type { MatlDataJson, MatlEntryJson } from "./types";

export type DaeImportKind = "dae" | "fbx";
export type NumatbProfileKind = "maya" | "nust";

export type NumatbVector4Value = {
  x: number;
  y: number;
  z: number;
  w: number;
};

export type NumatbColor4Value = {
  r: number;
  g: number;
  b: number;
  a: number;
};

export type NumatbBlendStateValue = {
  source_color: string;
  color_operation: string;
  destination_color: string;
  source_alpha: string;
  alpha_operation: string;
  destination_alpha: string;
  /** Rust MatlData uses bool; 0/1 may appear in legacy JSON until `ensureMatlEntrySerdeFields` runs. */
  alpha_sample_to_coverage: boolean | number;
  unk8?: number;
  unk9?: number;
  unk10?: number;
};

export type NumatbRasterizerStateValue = {
  fill_mode: string;
  cull_mode: string;
  depth_bias: number;
  unk4?: number;
  unk5?: number;
  unk6?: number;
};

export type NumatbUvTransformValue = {
  scale_u: number;
  scale_v: number;
  rotation: number;
  translate_u: number;
  translate_v: number;
};

export type NumatbSamplerValue = {
  wraps: string;
  wrapt: string;
  wrapr: string;
  min_filter: string;
  mag_filter: string;
  texture_filtering_type?: string;
  border_color: NumatbColor4Value;
  unk11?: number;
  unk12?: number;
  lod_bias: number;
  max_anisotropy: string;
};

export type NumatbAttributeData = {
  Boolean?: number;
  Float?: number;
  Float1?: number;
  String?: string;
  String1?: string;
  Vector4?: NumatbVector4Value;
  Unk7?: NumatbColor4Value;
  Sampler?: NumatbSamplerValue;
  BlendState?: NumatbBlendStateValue;
  RasterizerState?: NumatbRasterizerStateValue;
  UvTransform?: NumatbUvTransformValue;
  Type4?: number[];
};

export type NumatbAttributeDataKind =
  | "Boolean"
  | "Float"
  | "Float1"
  | "String"
  | "String1"
  | "Vector4"
  | "Unk7"
  | "Sampler"
  | "BlendState"
  | "RasterizerState"
  | "UvTransform"
  | "Type4";

export type NumatbAttribute = {
  param_id: string;
  param: {
    data: NumatbAttributeData;
  };
};

/** Legacy flat list shape (ssbh_lib JSON). Migrated to MatlDataJson at load time. */
export type NumatbMaterialEntry = {
  material_label: string;
  shader_label: string;
  attributes: NumatbAttribute[];
};

export type NumdlbMappingRow = {
  meshObjectName: string;
  meshObjectSubindex: number;
  materialLabel: string;
};

export type NumatbTemplateDefinition = {
  id: string;
  name: string;
  description: string;
  sourceFileName: string | null;
  updatedAt: string;
  mayaFile: MatlDataJson;
  nustFile: MatlDataJson;
  /** Mesh bindings saved with the template. Omitted on older library entries. */
  numdlbEntries?: NumdlbMappingRow[];
};

export type NumatbTemplateLibrary = {
  version: number;
  templates: NumatbTemplateDefinition[];
};

export type DaeSsbhConvertResultFiles = {
  numdlbPath?: string;
  numshbPath?: string;
  nusktbPath?: string;
  numatbPath?: string;
  mayaNumatbPath?: string;
  nustNumatbPath?: string;
};

export type DaeSsbhConvertExtendedResult = {
  ok: boolean;
  files: DaeSsbhConvertResultFiles;
  stats: SsbhDaeConvertStats;
  logPath: string | null;
};

export type DaeSsbhSessionState = {
  sessionVersion: number;
  importKind: DaeImportKind;
  sourcePath: string | null;
  /** Tracks which source+geometry set the current material profiles belong to. */
  loadedAnalysisKey: string | null;
  analysis: SsbhDaeAnalysisReport | null;
  includeGeometryNames: string[];
  outputDir: string | null;
  outputBaseName: string;
  scaleFactorText: string;
  upAxis: SsbhDaeUpAxis;
  flipUv: boolean;
  writeLog: boolean;
  writeNumdlb: boolean;
  writeNumshb: boolean;
  writeNusktb: boolean;
  writeNumatb: boolean;
  writeMayaProfile: boolean;
  /** When true, editing a texture path on Maya or Nust updates the same param on the other profile (matched by material label + param id). */
  mirrorTexturePathsAcrossProfiles: boolean;
  numdlbEntries: NumdlbMappingRow[];
  selectedTemplateId: string | null;
  /** Increments whenever the numatb profiles are replaced as a whole. */
  numatbProfileReplacementRevision: number;
  mayaFile: MatlDataJson;
  nustFile: MatlDataJson;
  lastResult: DaeSsbhConvertExtendedResult | null;
};

export function createEmptyNumatbFile(): MatlDataJson {
  return {
    major_version: 1,
    minor_version: 6,
    entries: [],
  };
}

export function cloneNumatbFile(file: MatlDataJson): MatlDataJson {
  return JSON.parse(JSON.stringify(file)) as MatlDataJson;
}

export function getNumatbEntries(file: MatlDataJson): MatlEntryJson[] {
  return file.entries;
}

/** Rust `MatlData` JSON uses `bool`; session/UI may store 0/1 from legacy flat attributes. */
function coerceMatlJsonBool(value: unknown): boolean {
  if (typeof value === "boolean") {
    return value;
  }
  if (typeof value === "number" && Number.isFinite(value)) {
    return value !== 0;
  }
  throw new Error(`MatlData JSON bool field must be boolean or a finite number (0/1), got ${typeof value}`);
}

function coerceFiniteNumber(value: unknown, field: string): number {
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  throw new Error(`MatlData JSON ${field} must be a finite number, got ${typeof value}`);
}

/**
 * ssbh_data MatlData expects Vector4/Color4 as a JSON sequence of 4 f32 values.
 * UI/fixtures often store `{x,y,z,w}` or `{r,g,b,a}` maps — convert before write.
 */
export function coerceMatlJsonVec4(value: unknown): [number, number, number, number] {
  if (Array.isArray(value)) {
    if (value.length !== 4) {
      throw new Error(`MatlData JSON vec4 array must have length 4, got ${value.length}`);
    }
    return [
      coerceFiniteNumber(value[0], "vec4[0]"),
      coerceFiniteNumber(value[1], "vec4[1]"),
      coerceFiniteNumber(value[2], "vec4[2]"),
      coerceFiniteNumber(value[3], "vec4[3]"),
    ];
  }
  if (value && typeof value === "object") {
    const o = value as Record<string, unknown>;
    if ("x" in o || "y" in o || "z" in o || "w" in o) {
      return [
        coerceFiniteNumber(o.x, "vec4.x"),
        coerceFiniteNumber(o.y, "vec4.y"),
        coerceFiniteNumber(o.z, "vec4.z"),
        coerceFiniteNumber(o.w, "vec4.w"),
      ];
    }
    if ("r" in o || "g" in o || "b" in o || "a" in o) {
      return [
        coerceFiniteNumber(o.r, "vec4.r"),
        coerceFiniteNumber(o.g, "vec4.g"),
        coerceFiniteNumber(o.b, "vec4.b"),
        coerceFiniteNumber(o.a, "vec4.a"),
      ];
    }
  }
  throw new Error(
    `MatlData JSON vec4 must be [f32;4] or {x,y,z,w}/{r,g,b,a}, got ${typeof value}`,
  );
}

/**
 * Rust `MatlEntryData` serde requires several Vec fields to be present (no `default` on blend_states, floats, etc.).
 * Merge partial UI/session JSON into a shape that round-trips to `MatlData::write_to_file`.
 */
export function ensureMatlEntrySerdeFields(entry: MatlEntryJson): MatlEntryJson {
  const blend_states = (entry.blend_states ?? []).map((row) => {
    const data = row.data;
    if (!data || typeof data !== "object") {
      return row;
    }
    const d = data as Record<string, unknown>;
    if (!("alpha_sample_to_coverage" in d)) {
      return row;
    }
    return {
      ...row,
      data: {
        ...d,
        alpha_sample_to_coverage: coerceMatlJsonBool(d.alpha_sample_to_coverage),
      },
    };
  });

  const booleans = (entry.booleans ?? []).map((row) => ({
    ...row,
    data: coerceMatlJsonBool((row as { data: unknown }).data),
  }));

  const vectors = (entry.vectors ?? []).map((row) => ({
    ...row,
    data: coerceMatlJsonVec4((row as { data: unknown }).data),
  }));

  const colors = (entry.colors ?? []).map((row) => ({
    ...row,
    data: coerceMatlJsonVec4((row as { data: unknown }).data),
  }));

  const samplers = (entry.samplers ?? []).map((row) => {
    const data = row.data;
    if (!data || typeof data !== "object") {
      return row;
    }
    const d = data as Record<string, unknown>;
    if (!("border_color" in d)) {
      return row;
    }
    return {
      ...row,
      data: {
        ...d,
        border_color: coerceMatlJsonVec4(d.border_color),
      },
    };
  });

  return {
    material_label: entry.material_label,
    shader_label: entry.shader_label,
    blend_states,
    floats: entry.floats ?? [],
    float1s: entry.float1s ?? [],
    booleans,
    vectors,
    colors,
    rasterizer_states: entry.rasterizer_states ?? [],
    samplers,
    textures: entry.textures ?? [],
    textures2: entry.textures2 ?? [],
    texture_arrays: entry.texture_arrays ?? [],
    type4_v16: entry.type4_v16 ?? [],
    type4_v15: entry.type4_v15 ?? [],
    uv_transforms: entry.uv_transforms ?? [],
  };
}

export function ensureMatlDataSerdeFields(file: MatlDataJson): MatlDataJson {
  return {
    major_version: file.major_version ?? 1,
    minor_version: file.minor_version ?? 6,
    entries: file.entries.map(ensureMatlEntrySerdeFields),
  };
}

export function getNumatbAttributeKind(data: NumatbAttributeData): NumatbAttributeDataKind {
  if (data.Boolean !== undefined) return "Boolean";
  if (data.Float !== undefined) return "Float";
  if (data.Float1 !== undefined) return "Float1";
  if (data.String !== undefined) return "String";
  if (data.String1 !== undefined) return "String1";
  if (data.Vector4 !== undefined) return "Vector4";
  if (data.Unk7 !== undefined) return "Unk7";
  if (data.Sampler !== undefined) return "Sampler";
  if (data.BlendState !== undefined) return "BlendState";
  if (data.RasterizerState !== undefined) return "RasterizerState";
  if (data.UvTransform !== undefined) return "UvTransform";
  if (data.Type4 !== undefined) return "Type4";
  throw new Error("Unsupported numatb attribute data shape");
}

export function createEmptyMaterialEntry(materialLabel: string, profile: NumatbProfileKind): MatlEntryJson {
  return ensureMatlEntrySerdeFields({
    material_label: materialLabel,
    shader_label: profile === "nust" ? "vsngCharaBasic" : "",
    textures: [],
  });
}

export function uniqueMaterialLabels(rows: NumdlbMappingRow[]): string[] {
  const seen = new Set<string>();
  const labels: string[] = [];
  for (const row of rows) {
    const label = row.materialLabel.trim();
    if (!label || seen.has(label)) continue;
    seen.add(label);
    labels.push(label);
  }
  return labels;
}
