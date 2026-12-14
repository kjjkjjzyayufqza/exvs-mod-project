import { parseMotionClipFileName } from "@/components/ssbh-model-preview/components/motionClipPathGroups";

export type Source = "pack" | "folder" | "manifest";
export type Problem = "invalidPack" | "invalidManifest" | "unsafe" | "duplicate" | "empty" | "missing" | "changed" | "exists" | "nested";
export class ConversionError extends Error {
  constructor(readonly code: Problem, readonly detail = "") {
    super(code + (detail ? " " + detail : ""));
  }
}

// Never resolve a path from a structure or report against the process working directory.
export function relativePath(value: string): string {
  if (typeof value !== "string") throw new ConversionError("unsafe");
  const parts = value.replaceAll("\\", "/").replace(/^\.\//, "").split("/");
  for (const part of parts) {
    if (!part || /[. ]$|[<>:"|?*\u0000-\u001f]/.test(part) ||
      /^(?:con|prn|aux|nul|com\d|lpt\d)(?:\.|$)/i.test(part)) {
      throw new ConversionError("unsafe", value);
    }
  }
  return parts.join("/");
}

export function fileName(path: string) {
  return path.replaceAll("\\", "/").split("/").at(-1)!;
}

const categories: [string, RegExp][] = [
  ["Movement/Idle", /^kamae2?$/],
  ["Movement/Run", /^run(?:bgn|start|loop|end)$/],
  ["Movement/BD", /^boost(?:bgn|loop|end)$/],
  ["Movement/Step", /^(?:45)?step(?:bgn|end|barq|zero)$/],
  ["Movement/Jump", /^(?:jump(?:bgn|bstrise|bsttop)|dashjump(?:bgn|rise|top))$/],
  ["Movement/Fall", /^jumpbstfall$/],
  ["Movement/Land", /^land(?:short|long|boost)$/],
  ["Movement", /^dash(?:bgn|loop|end)$/],
  ["Skill/Guard", /^(?:\d+)?(?:ex)?guard(?:[ab]?(?:bgn|loop|end)|hit(?:bk(?:[ab]|orz)?|back))$/],
  ["Skill/UpperBody", /^(?:\d+)?aiming(?:main|sub|grenade|beam|missile|mg|charge)\w*$/],
  ["Hit/Basic", /^(?:upperhit|middlehit|lowerhit|offsetlhit|offsetrhit)$/],
  ["Hit/Knockback", /^(?:knockhit|knockup|pushback|blowloop|pratfall|stomp|wallhit)$/],
  ["Hit/Launch", /^(?:(?:horizon|vertical|slant)(?:hit|loop|fall)|rotatefall|fallloop)$/],
  ["Hit/SpinAndRoll", /^(?:spin(?:hit|loop|fall|down)(?:flp)?|[xyz]roll(?:hit(?:lf|rt)?|loop|down))$/],
  ["Hit/DownAndRecovery", /^(?:down|downhit|bound|glideloop|stabilize|stand)$/],
  ["Hit/StunAndRestraint", /^(?:stunloop|stundown|stunrecover|restricthit|restrictloop|lifthit|liftloop)$/],
  ["Hit/Special", /^(?:20headgrab|45mdmg|attackhitbk|continuihithrzn|continuihitvtcl|dainoji|godstan)$/],
];

// Classification is display/storage policy only. Never use a simplified name to bind an OB entry.
export function classify(name: string) {
  const stem = fileName(name).replace(/\.(nuanmb|fbx)$/i, "").toLowerCase().replace(/_+$/, "");
  const parsed = parseMotionClipFileName(stem);
  const action = parsed.source ? parsed.remainder : stem;
  const match = /(?:^|_)([^_]+)_[^_]+_(?:gnd|air|hov)(?:_(?:fr|bk|lf|rt|up|lw|dn|fra|frb|lt))?$/.exec(action);
  if (match) {
    const folder = categories.find(([, pattern]) => pattern.test(match[1]))?.[0];
    if (folder) return { category: folder, fallback: false };
  }
  if (stem.startsWith("001hito_000common_000common_")) return { category: "Hit/Unclassified", fallback: true };
  // Match the old workbench's full-body default only for a recognizable OB action.
  // The original file name, references and OB binding do not depend on this guess.
  const obAction = match && (parsed.source || /^\d/.test(match[1]) || /_(sht|stk)_/.test(action));
  return { category: obAction ? "Skill/FullBody" : "Unclassified", fallback: true };
}

type PackFile = { fileIndex: number; fileUrl: string; fileType: string; index: number };
type Pack = {
  HashName?: string;
  Magic: number;
  UnkCount: number;
  Fhm2dTotalCount: number;
  SubFileData: PackFile[];
  SubFileStructure: { type: string; fileIndex?: number }[];
};
export type LegacyFbx = {
  path: string; action: string | null; part?: string; owner?: string;
  frameCount?: number; sourceMotionModelId?: number | null;
};
export type Row = {
  kind: "nuanmb" | "fbx";
  from: string;
  to: string;
  category: string;
  fallback: boolean;
  fileIndex?: number;
  references?: number[];
  candidateIndex?: number;
  sourceAction?: string | null;
  frameCount?: number;
  sourceMotionModelId?: number | null;
};

export function readManifest(data: unknown): LegacyFbx[] {
  const source = data as { schema?: string; entries?: (LegacyFbx & {kind: string; status: string})[] };
  if (source?.schema !== "exvs-mod-project-asset-export-v3" || !Array.isArray(source.entries)) {
    throw new ConversionError("invalidManifest");
  }
  return source.entries.filter(e => e?.kind === "fbx" && e.status === "exported").map(e => {
    if (e.action !== null && typeof e.action !== "string") throw new ConversionError("invalidManifest");
    return { path: relativePath(e.path), action: e.action, part: e.part, owner: e.owner,
      frameCount: e.frameCount, sourceMotionModelId: e.sourceMotionModelId };
  });
}

export function planConversion(original: unknown, fbx: LegacyFbx[] = []) {
  const rows: Row[] = [];
  const byName = new Map<string, number[]>();
  const destinations = new Set<string>();
  const sources = new Set<string>();
  function append(row: Row) {
    const key = row.to.toLowerCase();
    const origin = row.kind + "/" + row.from.toLowerCase();
    if (destinations.has(key) || sources.has(origin)) throw new ConversionError("duplicate", row.from);
    destinations.add(key);
    sources.add(origin);
    rows.push(row);
  }

  let structure: Pack | undefined;
  if (original !== undefined) {
    const pack = original as Pack;
    if (!Array.isArray(pack?.SubFileData) || !pack.SubFileData.length ||
        !Array.isArray(pack.SubFileStructure) || !Number.isInteger(pack.Magic) ||
        !Number.isInteger(pack.UnkCount) || pack.Fhm2dTotalCount !== pack.SubFileData.length) {
      throw new ConversionError("invalidPack");
    }
    const refs = new Map<number, number[]>();
    for (const entry of pack.SubFileData) {
      if (!entry || !Number.isSafeInteger(entry.fileIndex) || entry.fileIndex < 0 ||
          !Number.isInteger(entry.index) || typeof entry.fileType !== "string" ||
          !/\.nuanmb$/i.test(entry.fileUrl) || refs.has(entry.fileIndex)) {
        throw new ConversionError("invalidPack", entry?.fileUrl);
      }
      refs.set(entry.fileIndex, []);
      const name = fileName(entry.fileUrl).toLowerCase();
      byName.set(name, [...(byName.get(name) ?? []), entry.fileIndex]);
    }
    pack.SubFileStructure.forEach((entry, position) => {
      if (entry?.type === "Folder" || entry?.type === "EndMark") return;
      const indices = entry?.fileIndex === undefined ? undefined : refs.get(entry.fileIndex);
      if (entry?.type !== "Item" || !indices) throw new ConversionError("invalidPack", String(position));
      indices.push(position);
    });
    // Keep the original tree, unknown fields, ordering and every shared reference intact.
    const files = pack.SubFileData.map(entry => {
      const references = refs.get(entry.fileIndex)!;
      if (!references.length) throw new ConversionError("invalidPack", entry.fileUrl);
      const from = relativePath(entry.fileUrl);
      const name = fileName(from);
      const { category, fallback } = classify(name);
      const disambiguator = byName.get(name.toLowerCase())!.length > 1 ? "/" + entry.fileIndex : "";
      const to = "motion/Animations/" + category + disambiguator + "/" + name;
      append({ kind: "nuanmb", from, to, category, fallback, fileIndex: entry.fileIndex, references });
      return { ...entry, fileUrl: ".\\" + to.replaceAll("/", "\\") };
    });
    structure = { ...pack, SubFileData: files };
  }
  for (const item of fbx) {
    const from = relativePath(item.path);
    if (!/\.fbx$/i.test(from)) throw new ConversionError("invalidManifest", from);
    const { category, fallback } = item.action === null ? { category: "Static", fallback: false } : classify(item.action);
    const candidates = item.action ? byName.get(item.action.toLowerCase() + ".nuanmb") : undefined;
    // Preserve the user's edited filename. An exact match is a hint, never an import.
    const folder = item.part ? relativePath(item.part) : "";
    if (folder.includes("/")) throw new ConversionError("invalidManifest", folder);
    const to = ["FBX", item.owner === "Equipment" ? "Equipment" : "", folder,
      category === "Static" ? "Models" : "Animations/" + category, fileName(from)].filter(Boolean).join("/");
    append({ kind: "fbx", from, to, category, fallback, sourceAction: item.action,
      sourceMotionModelId: item.sourceMotionModelId, frameCount: item.frameCount,
      candidateIndex: candidates?.length === 1 ? candidates[0] : undefined });
  }
  if (!rows.length) throw new ConversionError("empty");
  return { rows, structure };
}
