import { describe, expect, it } from "vitest";
import { crc32IeeeUint32 } from "@/utils/crc32Ieee";
import {
  appendCue,
  cueIdFromCueName,
  removeCue,
  replaceCueId,
  voiceOrderSelfName,
  type SituationCue,
  type VoiceOrderSituation,
} from "./voiceOrderTableDocument";

const cues: SituationCue[] = [
  { cueId: 1, defer: 0 },
  { cueId: 2, defer: 4 },
];

function situation(): VoiceOrderSituation {
  return {
    situationId: 0x4c9a9d5b,
    condition: { kind: "always", key: 0 },
    playerChance: 60,
    otherChance: 30,
    param14: 700,
    flag18: false,
    hear: { own: true, team: false, all: false, target: true },
    flag2c: true,
    cues,
  };
}

describe("voice order cue edits", () => {
  it("hashes a typed cue name in uppercase", () => {
    expect(cueIdFromCueName("  vo_01_p01_chara_select_01  ")).toBe(0xca143fc8);
    expect(cueIdFromCueName("  vo_01_p01_chara_select_01  ")).toBe(
      crc32IeeeUint32("VO_01_P01_CHARA_SELECT_01"),
    );
    expect(cueIdFromCueName("   ")).toBeNull();
  });

  it("replaces one cue id and keeps its defer", () => {
    expect(replaceCueId(cues, 1, 0xca143fc8)).toEqual([
      { cueId: 1, defer: 0 },
      { cueId: 0xca143fc8, defer: 4 },
    ]);
  });

  it("appends an empty cue and can remove it", () => {
    const added = appendCue(situation());
    expect(added.cues).toEqual([...cues, { cueId: 0, defer: 0 }]);
    expect(added.situationId).toBe(situation().situationId);
    expect(removeCue(added, 2).cues).toEqual(cues);
  });

  it("names a new voice's vot after its stem", () => {
    expect(voiceOrderSelfName("VO_1001_P01_0")).toBe("vo_1001_p01_0_01");
  });
});
