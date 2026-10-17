import { describe, expect, it } from "vitest";
import { dirtyCueNames, secondsFromSamples, type PilotVoiceCue } from "./pilotVoiceBankDocument";

function cue(name: string, nSamples: number): PilotVoiceCue {
  return {
    name,
    nSamples,
    loopStart: 0,
    loopEnd: 0,
    loopFlag: 0,
    hasClock: true,
    seconds: nSamples / 48000,
  };
}

describe("pilotVoiceBankDocument", () => {
  it("rounds 47824 samples to one decimal second", () => {
    expect(secondsFromSamples(47824)).toBe("1.0");
  });

  it("marks a row dirty when n_samples differs from the loaded document", () => {
    const loaded = [cue("Alpha", 100), cue("Beta", 200)];
    const current = [cue("Alpha", 300), cue("Beta", 200)];
    expect(dirtyCueNames(current, loaded)).toEqual(["Alpha"]);
  });

  it("marks a row dirty when only a loop field differs", () => {
    const loaded = [cue("Alpha", 100)];
    const current = [{ ...cue("Alpha", 100), loopEnd: 48 }];
    expect(dirtyCueNames(current, loaded)).toEqual(["Alpha"]);
  });
});
