import { invoke } from "@tauri-apps/api/core";

export interface PilotVoiceCue {
  name: string;
  nSamples: number;
  loopStart: number;
  loopEnd: number;
  loopFlag: number;
  hasClock: boolean;
  seconds: number;
}

export interface PilotVoiceBankDocument {
  cues: PilotVoiceCue[];
}

export interface BankRebuild {
  document: PilotVoiceBankDocument;
  plan: { clockCueCount: number; at9CueCount: number };
  /** Audio track names the old TONE list did not have. */
  added: string[];
  /** Old TONE names the audio does not have. */
  removed: string[];
}

export interface SampleEdit {
  name: string;
  nSamples: number;
  loopStart: number;
  loopEnd: number;
  loopFlag: number;
}

export function secondsFromSamples(nSamples: number): string {
  return (nSamples / 48000).toFixed(1);
}

function sameClock(left: PilotVoiceCue, right: PilotVoiceCue): boolean {
  return (
    left.nSamples === right.nSamples &&
    left.loopStart === right.loopStart &&
    left.loopEnd === right.loopEnd &&
    left.loopFlag === right.loopFlag
  );
}

export function dirtyCueNames(current: PilotVoiceCue[], loaded: PilotVoiceCue[]): string[] {
  const loadedByName = new Map(loaded.map((cue) => [cue.name, cue]));
  return current
    .filter((cue) => {
      const previous = loadedByName.get(cue.name);
      return previous === undefined || !sameClock(cue, previous);
    })
    .map((cue) => cue.name);
}

export async function parsePilotVoiceBank(filePath: string): Promise<PilotVoiceBankDocument> {
  return invoke<PilotVoiceBankDocument>("parse_pilot_voice_bank", { filePath });
}

export async function applyPilotVoiceBankSamples(
  filePath: string,
  edits: SampleEdit[],
): Promise<PilotVoiceBankDocument> {
  return invoke<PilotVoiceBankDocument>("apply_pilot_voice_bank_samples", { filePath, edits });
}

/** Rebuilds the bank's TONE list from the audio track list and writes the bank. */
export async function rebuildPilotVoiceBankFromAudio(
  bankPath: string,
  audioPath: string,
): Promise<BankRebuild> {
  return invoke<BankRebuild>("rebuild_pilot_voice_bank_from_audio", { bankPath, audioPath });
}
