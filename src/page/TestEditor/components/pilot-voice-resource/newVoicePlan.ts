import { invoke } from "@tauri-apps/api/core";
import type { NewVoicePlan } from "../sound-table/soundChainModel";

/** One saved slot row. Its bank pack in dplcache can lend the shared bank sections. */
export type VoiceRowRef = {
  stem: string | null;
  bankPackage: number;
};

export type NewVoiceRequest = {
  audioPath: string;
  dplCacheDir: string;
  stem: string;
  rows: VoiceRowRef[];
};

/** Loose files and structure jsons Save writes for one new voice. */
export type NewVoiceTargets = {
  votPath: string;
  kpkpPath: string;
  votStructurePath: string;
  votHashName: string;
  bankPath: string;
  bankStructurePath: string;
  bankHashName: string;
};

/** Build the bank and `.vot` for a picked `.nus3audio` without writing. */
export async function planNewPilotVoice(request: NewVoiceRequest): Promise<NewVoicePlan> {
  return invoke<NewVoicePlan>("plan_new_pilot_voice", { request });
}

/** Build the voice again and write it. Nothing is written when the build fails. */
export async function writeNewPilotVoice(
  request: NewVoiceRequest,
  targets: NewVoiceTargets,
): Promise<NewVoicePlan> {
  return invoke<NewVoicePlan>("write_new_pilot_voice", { request, targets });
}
