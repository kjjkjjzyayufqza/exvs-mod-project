import { invoke } from "@tauri-apps/api/core";
import { crc32IeeeUint32 } from "@/utils/crc32Ieee";

/** Rust `ConditionKind`: checked against the speaking unit or the partner unit. */
export type ConditionKind = "always" | "unitGroup" | "voiceGroup" | "pair" | "unit" | "voice";

export interface VoiceCondition {
  kind: ConditionKind;
  key: number;
}

/** Who hears a situation line. */
export interface HearFlags {
  own: boolean;
  team: boolean;
  all: boolean;
  target: boolean;
}

export interface SituationCue {
  cueId: number;
  /** Non-zero: the engine queues the cue and reads its deferred-cue value. */
  defer: number;
}

export interface VoiceOrderSituation {
  situationId: number;
  condition: VoiceCondition;
  /** Percent, when the speaking unit is the local player's. */
  playerChance: number;
  /** Percent, for every other unit. */
  otherChance: number;
  param14: number;
  flag18: boolean;
  hear: HearFlags;
  flag2c: boolean;
  cues: SituationCue[];
}

export type Speaker = "unset" | "own" | "partner";

export interface DialogueLine {
  cueId: number;
  param04: number;
  speaker: Speaker;
  param0c: number;
}

export interface VoiceOrderDialogue {
  situationId: number;
  own: VoiceCondition;
  partner: VoiceCondition;
  partnerExtra: VoiceCondition;
  flag1c: boolean;
  lines: DialogueLine[];
}

export interface DeferredCue {
  cueId: number;
  value: number;
  param08: number;
  param0c: number;
}

/** Rust `VoiceOrderTable`: situations, dialogues and deferred cues. */
export interface VoiceOrderTable {
  selfId: number;
  situations: VoiceOrderSituation[];
  dialogues: VoiceOrderDialogue[];
  deferredCues: DeferredCue[];
}

export interface VoiceOrderDocument {
  table: VoiceOrderTable;
  sourcePath: string;
  savePath: string;
  insidePack: boolean;
  innerName: string;
}

export function cueIdFromCueName(name: string): number | null {
  const trimmed = name.trim();
  if (!trimmed) return null;
  return crc32IeeeUint32(trimmed.toUpperCase());
}

export function replaceCueId(cues: SituationCue[], index: number, cueId: number): SituationCue[] {
  return cues.map((row, rowIndex) => (rowIndex === index ? { ...row, cueId } : row));
}

export function appendCue(situation: VoiceOrderSituation): VoiceOrderSituation {
  return { ...situation, cues: [...situation.cues, { cueId: 0, defer: 0 }] };
}

export function removeCue(situation: VoiceOrderSituation, index: number): VoiceOrderSituation {
  return { ...situation, cues: situation.cues.filter((_, rowIndex) => rowIndex !== index) };
}

/** `vo_1001_p01_0_01`: the file stem whose CRC32 is a new voice's `selfId`. */
export function voiceOrderSelfName(stem: string): string {
  return `${stem.trim().toLowerCase()}_01`;
}

export async function parseVoiceOrderTable(filePath: string): Promise<VoiceOrderDocument> {
  return invoke<VoiceOrderDocument>("parse_voice_order_table", { filePath });
}

export async function buildVoiceOrderTable(table: VoiceOrderTable, savePath: string): Promise<VoiceOrderTable> {
  return invoke<VoiceOrderTable>("build_voice_order_table", { dataJson: table, savePath });
}

/** Readable JSON of `table`. Cue ids print as names `bankPath` holds. */
export async function exportVoiceOrderJson(input: {
  table: VoiceOrderTable;
  bankPath: string | null;
  selfName: string | null;
  jsonPath: string;
}): Promise<void> {
  await invoke("export_voice_order_json", {
    dataJson: input.table,
    bankPath: input.bankPath,
    selfName: input.selfName,
    jsonPath: input.jsonPath,
  });
}

/** Read a readable `.vot` JSON. Nothing is written until the table is saved. */
export async function importVoiceOrderJson(jsonPath: string): Promise<VoiceOrderTable> {
  return invoke<VoiceOrderTable>("import_voice_order_json", { jsonPath });
}

/** The built-in template filled with the cues of a `.nus3bank` or its `.fhm2d`. Nothing is written. */
export async function generateVoiceOrderFromBank(bankPath: string, stem: string): Promise<VoiceOrderTable> {
  return invoke<VoiceOrderTable>("generate_voice_order_from_bank", { bankPath, stem });
}
