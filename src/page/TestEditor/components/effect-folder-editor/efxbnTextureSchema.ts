import type { EfxbnModelControlSummary } from "@/services/effectFolder/effectFolderService";

export type EfxbnTextureFieldKey = Exclude<keyof EfxbnModelControlSummary,
  "index" | "colorMapId" | "colorMapHash" | "reserveArea">;

export type EfxbnTextureField = {
  key: EfxbnTextureFieldKey;
  component?: number;
  label: string;
  offset: number;
  integral?: boolean;
  minimum?: number;
  options?: readonly string[];
};

/** SEfxTextureParameter reflection and the existing native writer, stride 0xb8. */
export const EFXBN_TEXTURE_FIELDS: readonly EfxbnTextureField[] = [
  { key: "inputSourceType", label: "Input source", offset: 0x00, options: ["0", "1", "2"] },
  { key: "addressingMode", label: "Address mode", offset: 0x08,
    options: ["Wrap", "Mirror", "Clamp", "Transparent border", "Mirror once"] },
  { key: "reverseU", label: "Reverse U", offset: 0x0c, options: ["Off", "On", "Random"] },
  { key: "reverseV", label: "Reverse V", offset: 0x10, options: ["Off", "On", "Random"] },
  { key: "textureWidth", label: "Texture width", offset: 0x14, integral: true, minimum: 1 },
  { key: "textureHeight", label: "Texture height", offset: 0x18, integral: true, minimum: 1 },
  { key: "uvPatternType", label: "UV pattern", offset: 0x1c,
    options: ["Static", "Scroll", "Animated atlas", "Random atlas cell"] },
  ...(["uvU", "uvV"] as const).flatMap((key, axis) => [0, 1, 2, 3].map((component) => ({
    key, component, label: `${axis === 0 ? "U" : "V"} corner ${component + 1} (pixels)`,
    offset: 0x20 + axis * 0x10 + component * 4,
  }))),
  { key: "uvScrollSpeed", label: "Face / strip scroll speed", offset: 0x40 },
  { key: "uvScrollLimit", label: "Face / strip scroll limit", offset: 0x44 },
  { key: "uvScrollDirection", label: "Scroll direction (radians)", offset: 0x48 },
  { key: "uvAnimationRandom", label: "Animation random", offset: 0x4c, integral: true, minimum: 0 },
  { key: "uvAnimationFrameNum", label: "Atlas frame count", offset: 0x50, integral: true, minimum: 0 },
  { key: "uvAnimationFrameWidth", label: "Atlas frame width", offset: 0x54, integral: true, minimum: 0 },
  { key: "uvAnimationFrameHeight", label: "Atlas frame height", offset: 0x58, integral: true, minimum: 0 },
  { key: "uvAnimationFrameNumByLine", label: "Atlas columns", offset: 0x5c, integral: true, minimum: 0 },
  { key: "uvAnimationFrameTime", label: "Ticks per atlas frame", offset: 0x60, integral: true, minimum: 0 },
  { key: "uvAnimation3dTexture", label: "3D texture animation", offset: 0x64, integral: true, minimum: 0 },
  { key: "uvScrollModelSpeedU", label: "Model scroll U", offset: 0x68 },
  { key: "uvScrollModelSpeedV", label: "Model scroll V", offset: 0x6c },
  { key: "uvDistortionPowerU", label: "UV distortion U", offset: 0x70 },
  { key: "uvDistortionPowerV", label: "UV distortion V", offset: 0x74 },
  { key: "textureSettingFlags", label: "Texture flags (1 = loop, 2 = random start)",
    offset: 0x78, integral: true, minimum: 0 },
  { key: "uvAnimationStartFrame", label: "Atlas start frame (1-based)", offset: 0x7c, integral: true, minimum: 0 },
  { key: "uvRandomOffsetU", label: "Random offset U", offset: 0x80 },
  { key: "uvRandomOffsetV", label: "Random offset V", offset: 0x84 },
];

export function readEfxbnTextureField(parameter: EfxbnModelControlSummary, field: EfxbnTextureField): number {
  const value = parameter[field.key];
  return field.component === undefined ? value as number : (value as number[])[field.component]!;
}

export function validateEfxbnTextureField(field: EfxbnTextureField, value: number): void {
  if (!EFXBN_TEXTURE_FIELDS.includes(field)) throw new Error("Unknown EFXBN texture field");
  if (!Number.isFinite(value) || !Number.isFinite(Math.fround(value))) {
    throw new Error(`${field.label} must be a finite native value`);
  }
  if ((field.integral || field.options) && (!Number.isInteger(value) || value < 0 || value > 0xffff_ffff)) {
    throw new Error(`${field.label} must be an unsigned 32-bit integer`);
  }
  if (field.options && value >= field.options.length) throw new Error(`${field.label} is out of range`);
  if (field.minimum !== undefined && value < field.minimum) {
    throw new Error(`${field.label} must be at least ${field.minimum}`);
  }
}
