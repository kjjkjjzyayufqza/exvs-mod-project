import { describe, expect, it } from "vitest";
import type { StoryChapter, StoryCutscene, StoryMediaItem, StoryTrigger } from "../types/storyModel";
import { pathFraming } from "./directorCamera";
import { manualEvents, SIM, simulate } from "./simulate";
import {
  battleClock, fadeState, hiddenAt, hudHiddenAt, letterboxAt, mediaAt, sampleActor, type ScenarioItem, type SimTimeline,
} from "./simTimeline";

// Black-box runs of the chapter preview with R22 cutscenes: the frames the game's StoryCutscene runtime gives
// (lead-in, cast standing, the movie stopping the cutscene's clock, the fade back), the battle clock that stands
// still, the queued triggers, the deferred loss and the result a battle.decided cutscene holds.

const MEDIA = new Map<string, StoryMediaItem>([
  ["still", { key: "still", kind: "image", file: "lab/still.png", width: 1920, height: 1080 }],
  ["film", { key: "film", kind: "movie", file: "lab/movie.mp4", width: 1920, height: 1080, frames: 240, audio: true }],
]);

const LEAD = 120;
const SCENE_FRAMES = 300;
const OUT = 25;

function chapter(cutscenes: StoryCutscene[], triggers: StoryTrigger[], extra: Partial<StoryChapter["stage"]> = {}): StoryChapter {
  return {
    format: "exvs2.story/1", kind: "chapter", key: "test.sim.ch01", title: "t", briefing: "b", scene: "s", hook: "h", tempo: "duel",
    stage: {
      map: "0xFE67F4F9", bgm: "0xB5C4E41E", timeLimitFrames: 5400, parFrames: 3600, seed: 1, partner: "none",
      machine: { rule: "free" }, teams: { player: { cost: 3000 }, enemy: { cost: 0 } }, ...extra,
    },
    loadingScreen: {},
    actors: [
      { key: "player", unit: "player", team: "player", role: "normal", deploy: "start", aiLevel: 5, spawn: { pos: [0, 0, -300], facing: 0, entry: { style: "stand", frames: 1 } } },
      { key: "target", unit: 1008001, team: "enemy", role: "normal", deploy: "start", aiLevel: 1, spawn: { pos: [0, 0, 80], facing: 180, entry: { style: "stand", frames: 1 } } },
      { key: "other", unit: 1008001, team: "enemy", role: "normal", deploy: "start", aiLevel: 1, spawn: { pos: [200, 0, 80], facing: 180, entry: { style: "stand", frames: 1 } } },
      { key: "extra", unit: 1008001, team: "enemy", role: "normal", deploy: "cast", aiLevel: 0, spawn: { pos: [40, 0, 160], facing: 180, entry: { style: "stand", frames: 1 } } },
    ],
    objectives: [{ key: "clear", caption: "c", primary: true, goal: { type: "destroy", actors: ["target", "other"] } }],
    triggers,
    cutscenes,
  };
}

const sceneOf = (overrides: Partial<StoryCutscene>): StoryCutscene => ({
  key: "kill_scene", end: "resume", letterbox: "both", outFrames: OUT, frames: SCENE_FRAMES, cast: ["extra"],
  tracks: [
    { frame: 0, op: "screen.fadeIn", layer: "top", frames: 20 },
    { frame: 0, op: "media.image", media: "still", frames: 100, fadeFrames: 10 },
    { frame: 100, op: "media.movie", media: "film" },
    { frame: 110, op: "camera.path", keys: [
      { frame: 0, pos: [0, 0, 0], azimuth: 30, distance: 60, height: 20, elevation: 6 },
      { frame: 60, pos: [0, 0, 100], azimuth: 90, distance: 120, height: 30, elevation: 10 },
    ] },
    { frame: 150, op: "actor.kill", actor: "extra" },
  ],
  ...overrides,
});

const killTrigger: StoryTrigger = {
  key: "on_kill", when: { event: "actor.down", actor: "target" },
  do: [{ op: "wait", frames: 60 }, { op: "cutscene.play", cutscene: "kill_scene", leadIn: { color: "black", fadeFrames: LEAD } }],
};

function run(chapterDef: StoryChapter, scenario: ScenarioItem[]): SimTimeline {
  return simulate(chapterDef, new Map(), { scenario, surface: null, media: MEDIA });
}

function goFrame(timeline: SimTimeline): number {
  if (timeline.goFrame === null) throw new Error("no GO");
  return timeline.goFrame;
}

describe("cutscene preview (R22)", () => {
  const killAt = 400;
  const timeline = run(chapter([sceneOf({})], [killTrigger, { key: "tick", when: { event: "time.at", frames: 700 }, do: [{ op: "flag.set", flag: "ticked" }] }]),
    [{ frame: killAt, event: { event: "actor.destroyed", actor: "target" } }]);
  const scene = timeline.cutscenes[0];

  it("runs the lead-in, stands the cast, then starts its own clock", () => {
    expect(scene.start).toBe(killAt + 60);
    expect(scene.zero).toBe(scene.start + LEAD + SIM.APPEAR_STAND_FRAMES);
  });

  it("lets a movie stop the cutscene's clock for its length", () => {
    const zero = scene.zero ?? NaN;
    expect(scene.movies).toEqual([{ start: zero + 100, frames: 240 }]);
    expect(scene.exit).toBe(zero + SCENE_FRAMES + 240);
    // A track after the movie starts once the movie has played.
    const path = timeline.cameras.find((shot) => shot.action.op === "camera.path");
    expect(path?.start).toBe(zero + 110 + 240);
    expect(mediaAt(timeline, zero + 50)?.key).toBe("still");
    expect(mediaAt(timeline, zero + 100 + 120)?.kind).toBe("movie");
  });

  it("covers the screen on the top layer and fades back over outFrames", () => {
    const exit = scene.exit ?? NaN;
    expect(fadeState(timeline, scene.start + LEAD, "top").alpha).toBe(1);
    expect(fadeState(timeline, scene.start + LEAD, "native").alpha).toBe(0);
    expect(hudHiddenAt(timeline, scene.start + LEAD)).toBe(true);
    expect(hudHiddenAt(timeline, exit)).toBe(false);
    expect(letterboxAt(timeline, scene.start + LEAD + 40)).toEqual({ level: 1, top: true, bottom: true });
    expect(scene.done).toBe(exit);
  });

  it("freezes the battle clock and queues the clock's triggers until the end", () => {
    const exit = scene.exit ?? NaN;
    // The clock stands from the cutscene's first frame to its last one.
    expect(battleClock(timeline, exit - 1)).toBe(battleClock(timeline, scene.start));
    expect(battleClock(timeline, exit)).toBe((battleClock(timeline, scene.start) ?? NaN) + 1);
    // time.at 700 would have come during the cutscene: it comes 700 clock frames after GO instead (the clock stood
    // from the frame after the cutscene began to the frame before its end).
    const ticked = timeline.log.find((entry) => entry.text === "trigger tick");
    expect(ticked?.frame).toBe(goFrame(timeline) + 700 + (exit - scene.start - 1));
  });

  it("removes the cast and puts the battle units back where they stood", () => {
    const extra = timeline.actors.find((actor) => actor.key === "extra");
    if (!extra) throw new Error("no cast actor");
    expect(sampleActor(extra, (scene.zero ?? NaN) + 10)?.state).toBe("standing");
    // Its track shot it down (after the movie pushed the track by 240 frames).
    expect(sampleActor(extra, (scene.zero ?? NaN) + 150 + 240)?.state).toBe("destroyed");
    const spared = run(chapter([sceneOf({ tracks: [] })], [killTrigger]), [{ frame: killAt, event: { event: "actor.destroyed", actor: "target" } }]);
    const sparedRun = spared.cutscenes[0];
    const sparedExtra = spared.actors.find((actor) => actor.key === "extra");
    if (!sparedExtra) throw new Error("no cast actor");
    expect(sampleActor(sparedExtra, (sparedRun.exit ?? NaN) + 1)).toBeNull();
    const player = spared.actors.find((actor) => actor.key === "player");
    if (!player) throw new Error("no player");
    expect(sampleActor(player, (sparedRun.exit ?? NaN) + 1)?.pos).toEqual(sampleActor(player, sparedRun.start)?.pos);
    // The cast kill counts nothing: the objective still waits for `other`.
    expect(timeline.objectives.get("clear")?.some((state) => state.state === "completed")).toBeFalsy();
  });

  it("camera.path passes through its keys", () => {
    const keys = sceneOf({}).tracks[3].keys ?? [];
    const atKey = pathFraming(keys, 60);
    expect(atKey.pos).toEqual([0, 0, 100]);
    expect(atKey.framing).toEqual({ azimuth: 90, distance: 120, height: 30, elevation: 10 });
  });
});

describe("decided results (R22)", () => {
  it("holds a won battle's result until a battle.decided cutscene concludes", () => {
    const ending = sceneOf({ key: "ending", end: "conclude", cast: [], tracks: [{ frame: 0, op: "media.movie", media: "film" }], frames: 30 });
    const timeline = run(chapter([ending], [{ key: "won", when: { event: "battle.decided", result: "win" }, do: [{ op: "cutscene.play", cutscene: "ending" }] }]), [
      { frame: 300, event: { event: "actor.destroyed", actor: "target" } },
      { frame: 320, event: { event: "actor.destroyed", actor: "other" } },
    ]);
    const run0 = timeline.cutscenes[0];
    expect(run0.start).toBe(320);
    expect(run0.exit).toBe(320 + 30 + 240);
    // No top fade was up at the end: the result comes the frame after.
    expect(timeline.result?.frame).toBe((run0.done ?? NaN) + 1);
    expect(timeline.result?.result).toContain("win");
  });

  it("defers a loss and lets a defeat cutscene end the battle after its fade", () => {
    const defeat = sceneOf({ key: "defeat", end: "conclude", cast: [], frames: 60, tracks: [{ frame: 0, op: "screen.fade", layer: "top", color: "black", frames: 30 }] });
    const timeline = run(chapter([defeat], [{ key: "lost", when: { event: "battle.decided", result: "lose" }, do: [{ op: "cutscene.play", cutscene: "defeat" }] }]), [
      { frame: 500, event: { event: "battle.decided", result: "lose" } },
    ]);
    const run0 = timeline.cutscenes[0];
    expect(run0.start).toBe(500);
    // The top layer was black at the end: the end waits for the fade back, then one frame.
    expect(run0.done).toBe((run0.exit ?? NaN) + SIM.CUTSCENE_END_FADE_FRAMES);
    expect(timeline.result?.frame).toBe((run0.done ?? NaN) + 1);
    expect(timeline.result?.result).toBe("loss (scenario)");
  });

  it("defers a plain loss by loseDelayFrames", () => {
    const timeline = run(chapter([], [], { loseDelayFrames: 240 }), [{ frame: 500, event: { event: "battle.decided", result: "lose" } }]);
    expect(timeline.result?.frame).toBe(740);
  });

  it("hides a unit for its cutscene and draws it again at the end", () => {
    const hiding = sceneOf({ cast: [], tracks: [{ frame: 10, op: "actor.visible", actor: "player", on: false }] });
    const timeline = run(chapter([hiding], [killTrigger]), [{ frame: 400, event: { event: "actor.destroyed", actor: "target" } }]);
    const scene = timeline.cutscenes[0];
    const player = timeline.actors.find((actor) => actor.key === "player");
    if (!player) throw new Error("no player");
    expect(player.hidden).toEqual([{ start: (scene.zero ?? NaN) + 10, end: scene.exit, scene: true }]);
    expect(hiddenAt(player, (scene.exit ?? NaN) - 1)).toBe(true);
    expect(hiddenAt(player, scene.exit ?? NaN)).toBe(false);
  });

  it("matches a down's by only when the scenario names that attacker", () => {
    const byPlayer: StoryTrigger = { key: "by_player", when: { event: "actor.destroyed", actor: "target", by: "player" }, do: [{ op: "flag.set", flag: "shot" }] };
    const nobody = run(chapter([], [byPlayer]), [{ frame: 400, event: { event: "actor.destroyed", actor: "target" } }]);
    expect(nobody.log.some((entry) => entry.text === "trigger by_player")).toBe(false);
    const player = run(chapter([], [byPlayer]), [{ frame: 400, event: { event: "actor.destroyed", actor: "target", by: "player" } }]);
    expect(player.log.some((entry) => entry.text === "trigger by_player")).toBe(true);
    expect(manualEvents(chapter([], [byPlayer]))).toContainEqual({ event: "actor.destroyed", actor: "target", by: "player" });
  });
});
