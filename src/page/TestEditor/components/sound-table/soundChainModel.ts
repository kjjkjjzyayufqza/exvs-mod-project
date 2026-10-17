import { crc32IeeeUint32 } from "@/utils/crc32Ieee";

/** Vanilla pilot-voice rows share this dummy waveform pack. */
export const DUMMY_VOICE_PACKAGE = 0x147bc38e;

export const BGM_WORKSPACE_GROUP = 6;

export type SoundChainTab =
  | "raw-path-id"
  | "pilot-voice-resource"
  | "pilot-voice-bank"
  | "voice-order-table"
  | "bgm-table"
  | "bgm-list"
  | "bgm-bank";

export type SoundFocus = {
  tab: SoundChainTab;
  voiceStem?: string;
  voiceKey?: number;
  cueHash?: number;
  /** Absolute path of the `.vot` pack, when the chain already found it. */
  filePath?: string;
};

export type VoiceChainStepId = "slot" | "vot" | "path" | "audio" | "voiceBank";
export type BgmChainStepId = "bgm" | "hud" | "bank" | "audio";

export type VoicePackageField = "votPackage" | "dummyPackage" | "bankPackage";

export type VoiceSlotLink = {
  found: boolean;
  voiceStem: string;
  voiceKey: number;
  streamPathId: number;
  votPackage: number;
  dummyPackage: number;
  bankPackage: number;
  missingPackages: VoicePackageField[];
};

export type VoicePathLink = {
  found: boolean;
  key: string;
  source: string;
};

export type VoiceChainSnapshot = {
  fromSavedFile: true;
  stem: string;
  stemValid: boolean;
  slotTableMissing: boolean;
  pathTableMissing: boolean;
  slot: VoiceSlotLink;
  path: VoicePathLink;
  audioRelative: string;
  audioAbsolute: string;
  audioExists: boolean | null;
  /** `dplcache/0xXXXXXXXX.fhm2d` for this row's votPackage. Empty when the id is 0. */
  votPackPath: string;
  votPackExists: boolean | null;
  bankFilePath: string | null;
  bankPackage: number;
};

export type VotStepStatus =
  | { kind: "needPackage" }
  | { kind: "tableMissing" }
  | { kind: "unregistered" }
  | { kind: "fileMissing" }
  | { kind: "packFile"; fileName: string }
  | { kind: "hash"; hash: number };

export function votStepStatus(input: {
  previewPackage?: number;
  slotTableMissing?: boolean;
  slotFound?: boolean;
  votPackage?: number;
  votPackExists?: boolean | null;
  votPackPath?: string;
}): VotStepStatus {
  if (input.previewPackage !== undefined) {
    return input.previewPackage === 0
      ? { kind: "needPackage" }
      : { kind: "hash", hash: input.previewPackage >>> 0 };
  }
  if (input.slotTableMissing) return { kind: "tableMissing" };
  if (!input.slotFound) return { kind: "unregistered" };
  const votPackage = (input.votPackage ?? 0) >>> 0;
  if (votPackage === 0) return { kind: "needPackage" };
  if (input.votPackExists === false) return { kind: "fileMissing" };
  const fileName = (input.votPackPath ?? "").replace(/\\/g, "/").split("/").filter(Boolean).at(-1);
  if (input.votPackExists === true && fileName) return { kind: "packFile", fileName };
  return { kind: "hash", hash: votPackage };
}

export function voiceChainTabForStep(step: Exclude<VoiceChainStepId, "audio">): SoundChainTab {
  switch (step) {
    case "slot":
      return "pilot-voice-resource";
    case "vot":
      return "voice-order-table";
    case "path":
      return "raw-path-id";
    case "voiceBank":
      return "pilot-voice-bank";
  }
}

export type BgmRowLink = {
  found: boolean;
  cueName: string;
  entryId: number;
  bankGroup: number;
  cueLabelCrc: number;
};

export type BgmChainSnapshot = {
  fromSavedFile: true;
  cueHash: number;
  bgmTableMissing: boolean;
  hudTableMissing: boolean;
  bgm: BgmRowLink;
  hudCount: number;
  hudTitles: string[];
  groupInWorkspace: boolean;
  bankFilePath: string | null;
  audioRelative: string;
  audioAbsolute: string;
  audioExists: boolean | null;
};

/** OB stems `VO_1000_P01_0` and GVS port stems `GVS_01_P01_0`. Rust `parse_voice_stem`. */
const VOICE_STEM = String.raw`(?:VO_\d{4}_[PN]\d{2}_\d|GVS_\d{2}_P\d{2}_\d)`;

const VOICE_PATH_KEY = new RegExp(`^STREAMPATH_ST_(${VOICE_STEM})$`, "i");

export function pilotVoiceStemFromPathKey(key: string): string | null {
  const match = VOICE_PATH_KEY.exec(key.trim());
  return match ? match[1].toUpperCase() : null;
}

export function voicePathKeyForStem(stem: string): string {
  return `STREAMPATH_ST_${stem.trim().toUpperCase()}`;
}

export function missingVoicePackages(record: {
  votPackage: number;
  dummyPackage: number;
  bankPackage: number;
}): VoicePackageField[] {
  const missing: VoicePackageField[] = [];
  if ((record.votPackage >>> 0) === 0) missing.push("votPackage");
  if ((record.dummyPackage >>> 0) === 0) missing.push("dummyPackage");
  if ((record.bankPackage >>> 0) === 0) missing.push("bankPackage");
  return missing;
}

let voiceStemByKey: Map<number, string> | null = null;

function buildVoiceStemMap(): Map<number, string> {
  const map = new Map<number, string>();
  const works: number[] = [];
  for (let work = 0; work < 200; work += 1) works.push(work);
  works.push(900);
  for (let work = 1000; work <= 2113; work += 1) works.push(work);
  for (const work of works) {
    const workText = String(work).padStart(4, "0");
    for (const kind of ["P", "N"] as const) {
      for (let slot = 0; slot < 80; slot += 1) {
        const slotText = String(slot).padStart(2, "0");
        for (let variant = 0; variant < 10; variant += 1) {
          const stem = `VO_${workText}_${kind}${slotText}_${variant}`;
          map.set(crc32IeeeUint32(stem), stem);
        }
      }
    }
  }
  for (let series = 0; series < 100; series += 1) {
    const seriesText = String(series).padStart(2, "0");
    for (let pilot = 0; pilot < 100; pilot += 1) {
      const pilotText = String(pilot).padStart(2, "0");
      for (let variant = 0; variant < 10; variant += 1) {
        const stem = `GVS_${seriesText}_P${pilotText}_${variant}`;
        map.set(crc32IeeeUint32(stem), stem);
      }
    }
  }
  return map;
}

/** A stem, or a stem plus a game suffix such as `_01_ST_01`. */
const VOICE_FILE_NAME = new RegExp(`^(${VOICE_STEM})(?:_[A-Za-z0-9_]+)?$`, "i");

/** How a cue of the picked audio was found in the source voice. Rust `CueMatch`. */
export type CueMatch = "name" | "suffix";

export type NewVoiceBankCue = {
  name: string;
  /** Null only when the copied record has no clock and the track length is unreadable. */
  seconds: number | null;
  /** Source record the TONE fields came from. Null is the bank's common layout. */
  copiedFrom: CueMatch | null;
};

export type NewVoiceSituation = {
  situationId: number;
  /** Audio cue names this situation plays. */
  cues: string[];
};

/**
 * Rust `NewVoicePlan`: the bank and `.vot` Save writes for a picked
 * `.nus3audio`. The bank lists every audio cue; the `.vot` is the built-in
 * template with the audio cues of the same suffix; the lip sync is empty.
 */
export type NewVoicePlan = {
  stem: string;
  audioCuePrefix: string;
  /** The vanilla bank that lends the shared sections and the TONE layout. */
  bankBase: {
    stem: string | null;
    bankPackage: number;
  };
  bank: {
    name: string;
    id: number;
    clockCueCount: number;
    /** PS4 ATRAC9 tracks; the game decodes them only through libatrac9.dll. */
    at9CueCount: number;
    cues: NewVoiceBankCue[];
  };
  vot: {
    templateVoices: number;
    situations: NewVoiceSituation[];
    cueRefs: number;
  };
  unusedAudioCues: string[];
};

export type VoiceDraft = {
  stem: string;
  sourceAudioPath: string;
  voiceKey: number;
  streamPathId: number;
  source: string;
  bankPackage: number;
  votPackage: number;
  dummyPackage: number;
  saved: boolean;
  /** What Save writes. Null until the plan is built from the picked audio. */
  plan: NewVoicePlan | null;
};

export function voiceKeyForStem(stem: string): number {
  return crc32IeeeUint32(stem.trim().toUpperCase());
}

export function streamPathIdForStem(stem: string): number {
  return crc32IeeeUint32(voicePathKeyForStem(stem));
}

/** `{STEM}_01_ST_01`: the generated bank's name, as vanilla banks name themselves. */
export function voiceBankName(stem: string): string {
  return `${stem.trim().toUpperCase()}_01_ST_01`;
}

/** Chosen pack id `CRC32("{STEM}_01_ST_01_bank")`. Not a restored vanilla package id. */
export function bankPackageForStem(stem: string): number {
  return crc32IeeeUint32(`${voiceBankName(stem)}_bank`);
}

/** Chosen pack id `CRC32("{STEM}_vot")`. Not a restored vanilla package id. */
export function votPackageForStem(stem: string): number {
  return crc32IeeeUint32(`${stem.trim().toUpperCase()}_vot`);
}

export function formatPackageHash(value: number): string {
  return `0x${(value >>> 0).toString(16).toUpperCase().padStart(8, "0")}`;
}

function joinPackPath(root: string, ...parts: string[]): string {
  const separator = root.includes("\\") ? "\\" : "/";
  const trimmed = root.trim().replace(/[\\/]+$/g, "");
  return [trimmed, ...parts.filter(Boolean)].join(separator);
}

export type PlannedVoicePack = {
  hashHex: string;
  packageId: number;
  folderPath: string;
  filePath: string;
  structurePath: string;
  innerName: string;
  prefix: string;
  routeId: "unit.sound" | "unit.waveform";
};

/** One extracted vot pack: `090sound/vot/0xHASH/0.vot` and the sibling structure json. */
export function planVoiceOrderWorkspace(workspaceRoot: string, packageId: number): PlannedVoicePack {
  const id = packageId >>> 0;
  const hashHex = formatPackageHash(id);
  const folderPath = joinPackPath(workspaceRoot, "090sound", "vot", hashHex);
  return {
    hashHex,
    packageId: id,
    folderPath,
    filePath: joinPackPath(folderPath, "0.vot"),
    structurePath: joinPackPath(workspaceRoot, "090sound", "vot", `${hashHex}_structure.json`),
    innerName: "0.vot",
    prefix: "090sound/vot",
    routeId: "unit.sound",
  };
}

/** New-voice vot pack uses the same folder as an extracted vanilla vot. */
export function planNewVoiceOrderPack(workspaceRoot: string, stem: string): PlannedVoicePack {
  return planVoiceOrderWorkspace(workspaceRoot, votPackageForStem(stem));
}

/** File 1 of a vot pack, its `KPKP` lip-sync table, as the sound unpack names it. */
export function voiceLipSyncPath(plan: PlannedVoicePack): string {
  return joinPackPath(plan.folderPath, "1.bin");
}

/** One new bank pack: `091waveform/voice/pilot/0xHASH/{name}.nus3bank` and the sibling structure json. */
export function planVoiceBankWorkspace(workspaceRoot: string, packageId: number): PlannedVoicePack {
  const id = packageId >>> 0;
  const hashHex = formatPackageHash(id);
  const folderPath = joinPackPath(workspaceRoot, "091waveform", "voice", "pilot", hashHex);
  return {
    hashHex,
    packageId: id,
    folderPath,
    filePath: folderPath,
    structurePath: joinPackPath(workspaceRoot, "091waveform", "voice", "pilot", `${hashHex}_structure.json`),
    innerName: "",
    prefix: "091waveform/voice/pilot",
    routeId: "unit.waveform",
  };
}

/**
 * New-voice bank folder is the plaintext stem, like an unpacked vanilla bank.
 * `hashHex` is `bankPackageForStem` and is written as structure `HashName`.
 */
export function planNewVoiceBankPack(workspaceRoot: string, stem: string): PlannedVoicePack {
  const upper = stem.trim().toUpperCase();
  const packageId = bankPackageForStem(upper);
  const hashHex = formatPackageHash(packageId);
  const innerName = `${voiceBankName(upper)}.nus3bank`;
  const folderPath = joinPackPath(workspaceRoot, "091waveform", "voice", "pilot", upper);
  return {
    hashHex,
    packageId,
    folderPath,
    filePath: joinPackPath(folderPath, innerName),
    structurePath: joinPackPath(workspaceRoot, "091waveform", "voice", "pilot", `${upper}_structure.json`),
    innerName,
    prefix: "091waveform/voice/pilot",
    routeId: "unit.waveform",
  };
}

/** Stream source of a stem: `vo_<work>/` for OB stems, `gvs_<series>/` for GVS port stems. */
export function pilotVoiceSourceForStem(stem: string): string {
  const upper = stem.trim().toUpperCase();
  const folder = upper.startsWith("GVS_") ? `gvs_${upper.slice(4, 6)}` : `vo_${upper.slice(3, 7)}`;
  return `091waveform/voice/pilot/${folder}/${upper}_01_ST_01.nus3audio`;
}

/** True when the file name contains a voice stem. A longer game name is allowed. */
export function audioFileNameOk(fileName: string): boolean {
  return audioFileStem(fileName) !== null;
}

/**
 * Voice stem inside a picked `.nus3audio`.
 * `VO_1001_P01_0.nus3audio` and `VO_1001_P01_0_01_ST_01.nus3audio` both yield `VO_1001_P01_0`.
 */
export function audioFileStem(fileName: string): string | null {
  const base = fileName.replace(/\\/g, "/").split("/").pop() ?? "";
  const match = /^(.*)\.nus3audio$/i.exec(base);
  if (!match) return null;
  const stem = VOICE_FILE_NAME.exec(match[1]);
  if (!stem) return null;
  return stem[1].toUpperCase();
}

export function createVoiceDraft(stem: string, sourceAudioPath: string): VoiceDraft {
  const normalized = stem.trim().toUpperCase();
  return {
    stem: normalized,
    sourceAudioPath,
    voiceKey: voiceKeyForStem(normalized),
    streamPathId: streamPathIdForStem(normalized),
    source: pilotVoiceSourceForStem(normalized),
    bankPackage: bankPackageForStem(normalized),
    votPackage: votPackageForStem(normalized),
    dummyPackage: DUMMY_VOICE_PACKAGE,
    saved: false,
    plan: null,
  };
}

/** Packs a successful Slot save may mark dirty. Character list is never included. */
export function voiceSaveRepackHashes(wrotePath: boolean, extra: string[] = []): string[] {
  const hashes = ["0x8C428AF2"];
  if (wrotePath) hashes.push("0x264D1CA7");
  for (const hash of extra) {
    const normalized = hash.trim().toUpperCase();
    if (!normalized) continue;
    if (hashes.some((item) => item.toUpperCase() === normalized)) continue;
    hashes.push(normalized.startsWith("0X") ? `0x${normalized.slice(2)}` : normalized);
  }
  return hashes;
}

/** Reverse of CRC32(stem) for work 0..199, 900, 1000..2113, and the GVS port stems. */
export function voiceStemForKey(voiceKey: number): string | null {
  const key = voiceKey >>> 0;
  if (key === 0) return null;
  if (!voiceStemByKey) voiceStemByKey = buildVoiceStemMap();
  return voiceStemByKey.get(key) ?? null;
}
