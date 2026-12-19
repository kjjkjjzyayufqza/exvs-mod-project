// Chapter preview simulator: plays a chapter's triggers on the director's schedule and records what the screen
// shows frame by frame (units, camera shots, holds, captions, info bars, sounds, shots, explosions, the sound mix,
// shakes and fades). Combat is not simulated: the scenario (events fired by hand at the play head) says when targets
// lose HP or go down; nothing goes down by itself (user 2026-12-09). Ported from the retired HTML editor (tools/story-editor/sim.js, 2026-12-08).
// Frames count from `battle.intro` (frame 0: the first frame shown; the start units already stand, the screen was
// black while they landed). The countdown (READY, 3-2-1) starts at the intro's `battle.countdown`, or at once without
// one; GO then starts the battle clock (EXVS2-POC architecture-v2 14l / 14o).
// Cutscenes (R22) run as the game's StoryCutscene does: the lead-in on the top layer, the battle held with its clock
// frozen and its trigger tasks paused (their triggers queue), the cast standing, every track its own task on the
// cutscene's clock with a movie stopping that clock while it plays, then restore, the fade back and the end.
import { CUTSCENE_OUT_FRAMES_DEFAULT, INTRO_COUNTDOWN_MAX_FRAMES, isAssistUnit, SOUND_BUSES } from "../schema/storySchema";
import type {
  ActorPerformFinishedEvent,
  StoryAction,
  StoryActor,
  StoryChapter,
  StoryCondition,
  StoryCutscene,
  StoryEvent,
  StoryMediaItem,
  StoryTrigger,
  Vec3,
  VoiceLine,
} from "../types/storyModel";
import {
  fadeState,
  type ActorPhase,
  type ObjectiveState,
  type SimActor,
  type SimCamera,
  type SimCutscene,
  type SimHold,
  type SimMedia,
  type ScenarioItem,
  type SimPerform,
  type SimTimeline,
  type SimulateOptions,
  type StageSurface,
} from "./simTimeline";

export const SIM = {
  // READY, 3-2-1 to GO: measured in game (2026-12-08, EXVS2-POC StoryModel.h kCountdownFrames).
  READY_FRAMES: 246,
  TELEGRAPH_FRAMES: 75,
  LINE_GAP_FRAMES: 20,
  CALLOUT_DROP_FRAMES: 180,
  MESSAGE_FRAMES: 180,
  MESSAGE_MIN_FRAMES: 90,
  WARNING_FRAMES: 180,
  // Default result delay. A longer chapter delay opts into victory-scene cues.
  WIN_DELAY_FRAMES: 180,
  // A trigger unit stands (its native appear is done: actions on it run, a hold pins it) this long after its appear
  // request; its entry motion goes on from there. Measured in game 2026-12-08 (log 205315): entry stand 2032 -> 2046,
  // entry flyIn 787 -> 806 (EXVS2-POC StoryKernel ShowActor / AwaitAppear).
  APPEAR_STAND_FRAMES: 14,
  APPEAR_FLYIN_FRAMES: 19,
  // Preview approximations of native motion (shown as such in the UI).
  LAND_FRAMES: 30,
  FLYIN_UNITS_PER_FRAME: 3,
  DESCEND_FRAMES: 40,
  SHOT_FX_FRAMES: 24,
  EXPLOSION_FRAMES: 50,
  TAIL_FRAMES: 300,
  // Nothing happens for this long after GO: the preview stops (fire scenario events to go on).
  IDLE_STOP_FRAMES: 1800,
  // R22 (EXVS2-POC StoryCutscene / StoryKernel): the fade back when a cutscene ends the battle, the frames between a
  // cutscene's end and the result it asks for (a battle.decided one: 1), the BGM duck under a movie and back, and the
  // loss delay a battle.decided lose trigger implies.
  CUTSCENE_END_FADE_FRAMES: 30,
  CUTSCENE_END_FRAMES: 2,
  BGM_DUCK_FRAMES: 15,
  BGM_BACK_FRAMES: 30,
  BGM_DUCK_DB: -90,
  LOSE_DELAY_FRAMES: 180,
} as const;

interface SimTask {
  trigger: StoryTrigger;
  pc: number;
  waitUntil: number;
  done: boolean;
  /** Trigger tasks pause while a cutscene runs; its tracks and the task playing it do not. */
  pausable: boolean;
  /** The cutscene this task's cutscene.play runs. */
  scene: SimCutscene | null;
}

const NEEDS_STANDING = new Set([
  "actor.perform", "actor.kill", "actor.finish", "actor.place", "actor.retreat", "actor.moveTo", "actor.setAi", "actor.setHp",
  "actor.setEx", "actor.addHp", "actor.addEx", "actor.awaken", "actor.endAwaken", "actor.setInvincible",
]);

/** The ground-plane forward of a facing (x, z): facing 0 looks along +Z. */
export function forwardOf(facingDeg: number): [number, number] {
  const r = (facingDeg * Math.PI) / 180;
  return [Math.sin(r), Math.cos(r)];
}

/** Where a unit's entry leaves it before it drops, for a unit let go at `pos` (its spawn or a spawn alternative): a
 * unit deployed by trigger that flies in is carried along its facing first; every other unit drops where it is let go
 * (a start unit lands while the screen is black). */
export function entryEnd(actor: StoryActor, pos: Vec3 = actor.spawn.pos): Vec3 {
  const { facing, entry } = actor.spawn;
  if (actor.deploy === "start" || entry.style !== "flyIn") return [pos[0], pos[1], pos[2]];
  const [fx, fz] = forwardOf(facing);
  const reach = entry.frames * SIM.FLYIN_UNITS_PER_FRAME;
  return [pos[0] + fx * reach, pos[1], pos[2] + fz * reach];
}

/** Where a unit dropped at `pos` stands: on the stage surface under it. Where nothing is known under it (no stage
 * loaded, or no surface below) it stays at `pos`; the viewport lists such units as stage problems. */
export function landAt(surface: StageSurface | null, pos: Vec3): Vec3 {
  const ground = surface ? surface.groundUnder(pos[0], pos[2], pos[1]) : null;
  return ground === null ? [pos[0], pos[1], pos[2]] : [pos[0], ground, pos[2]];
}

export function facingToward(from: Vec3, to: Vec3): number {
  const deg = (Math.atan2(to[0] - from[0], to[2] - from[2]) * 180) / Math.PI;
  return (deg + 360) % 360;
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

function eventMatches(when: StoryEvent, event: StoryEvent): boolean {
  if (when.event !== event.event) return false;
  switch (when.event) {
    case "actor.hpBelow": return when.actor === event.actor && (event.permille ?? 0) <= (when.permille ?? 0);
    case "actor.damaged": return when.actor === event.actor && (event.permille ?? 0) >= (when.permille ?? 0);
    case "area.held": return when.area === event.area && when.team === event.team;
    case "team.countBelow": return when.team === event.team && (event.count ?? 0) < (when.count ?? 0);
    case "area.entered":
    case "area.left": return when.area === event.area && sameJson(when.who, event.who);
    default:
      return Object.entries(when).every(([key, value]) => key === "event" || sameJson(event[key as keyof StoryEvent], value));
  }
}

/** A seat (the player's or the partner's unit): shot down it comes back, so only `actor.down` tells of it. */
function isSeat(actor: StoryActor): boolean {
  return actor.unit === "player" || actor.unit === "partner";
}

/** Events a chapter waits for that only combat or the player produce: the scenario fires them. */
export function manualEvents(chapter: StoryChapter): StoryEvent[] {
  const out: StoryEvent[] = [];
  const seen = new Set<string>();
  const manual = new Set(["actor.hpBelow", "actor.damaged", "area.entered", "area.left", "area.held", "team.countBelow"]);
  const seats = new Set((chapter.actors ?? []).filter(isSeat).map((actor) => actor.key));
  const add = (event: StoryEvent) => {
    const id = JSON.stringify(event);
    if (!seen.has(id)) {
      seen.add(id);
      out.push(event);
    }
  };
  for (const trigger of chapter.triggers ?? []) {
    const when = trigger.when;
    if (manual.has(when.event) || (when.event === "actor.down" && seats.has(when.actor ?? ""))
      || (when.event === "battle.decided" && when.result === "lose")) {
      // A seat's down, and a loss (the player's last down): the simulator plays no combat.
      add({ ...when });
    } else if (when.by && (when.event === "actor.down" || when.event === "actor.destroyed")) {
      // A down dealt by a given actor (`by`): the scenario says who dealt it (a unit's down is its destruction).
      add({ event: "actor.destroyed", actor: when.actor, by: when.by });
    }
  }
  for (const actor of chapter.actors ?? []) {
    if (actor.team !== "player" && !isSeat(actor) && actor.deploy !== "cast") out.push({ event: "actor.destroyed", actor: actor.key });
  }
  return out;
}

function frameCount(action: StoryAction): number {
  if (action.frames === undefined) throw new Error(`${action.op} has no frames`);
  return action.frames;
}

export function simulate(chapter: StoryChapter, voice: Map<string, VoiceLine>, options: SimulateOptions): SimTimeline {
  const scenario = [...options.scenario].sort((a, b) => a.frame - b.frame);
  const timeLimit = chapter.stage.timeLimitFrames;
  const winDelay = chapter.stage.winDelayFrames ?? SIM.WIN_DELAY_FRAMES;
  const triggers = chapter.triggers ?? [];
  const cutsceneDefs = new Map((chapter.cutscenes ?? []).map((cutscene) => [cutscene.key, cutscene]));
  // A lost battle waits: the stage's delay, else the one a battle.decided lose trigger implies (StoryKernel Setup).
  const loseDelay = chapter.stage.loseDelayFrames
    ?? (triggers.some((t) => t.when.event === "battle.decided" && t.when.result === "lose") ? SIM.LOSE_DELAY_FRAMES : 0);
  // Without a battle.countdown the countdown starts with the intro.
  const countdownByIntro = triggers.some(
    (trigger) => trigger.when.event === "battle.intro" && trigger.do.some((action) => action.op === "battle.countdown"),
  );
  const out: SimTimeline = {
    readyFrame: null, goFrame: null, battleStartFrame: null, endFrame: 0, result: null,
    actors: [], cameras: [], holds: [], captions: [], messages: [], warnings: [], sounds: [], shots: [], explosions: [],
    mixes: [], shakes: [], fades: [], performs: [], kills: [], objectives: new Map(), log: [],
    cutscenes: [], media: [], hudHidden: [], letterboxes: [], clockStops: [], timeScales: [], effects: [],
  };
  let frame = 0;
  const log = (text: string) => out.log.push({ frame, text });

  // ── Actors ──
  const actors = new Map<string, SimActor>();
  for (const def of chapter.actors ?? []) {
    const actor: SimActor = {
      key: def.key, def, team: def.team, unit: def.unit,
      present: false, appearAt: null, standAt: null, gone: false, destroyed: false,
      pos: [...def.spawn.pos], facing: def.spawn.facing, keyframes: [], motion: null, entry: null, hidden: [],
    };
    actors.set(def.key, actor);
    out.actors.push(actor);
  }
  const key = (actor: SimActor, state: ActorPhase) =>
    actor.keyframes.push({ frame, pos: [...actor.pos], facing: actor.facing, state });

  // ── Queues ──
  const pending: Array<{ frame: number; fn: () => void }> = [];
  // Work due now (or earlier) runs at once; later work waits for its frame.
  const at = (due: number, fn: () => void) => {
    if (due <= frame) fn();
    else pending.push({ frame: due, fn });
  };
  const tasks: SimTask[] = [];
  const fired = new Set<string>();
  const flags = new Set<string>();
  const timers = new Map<string, number>();
  const completed = new Set<string>();
  let lineEnd = -Infinity;
  // Lines and sound cues share the game's one pilot-line request: one sound at a time (architecture-v2 14m).
  let soundEnd = -Infinity;
  let lastMessage = -Infinity;
  let camera: SimCamera | null = null;
  let hold: SimHold | null = null;
  // battle.start: the stage holds from it until GO (the battle runs behind the opening).
  let openingHold: SimHold | null = null;
  let winPending = false;
  const inVictory = () => winPending && winDelay > SIM.WIN_DELAY_FRAMES && out.goFrame !== null && !out.result;
  const listeners = new Set(triggers.filter((t) => t.when.event === "actor.perform.finished").map((t) => t.when.actor));
  // Per actor, only the newest accepted script may finish. CPU updates are approximated by preview frames.
  const tracked = new Map<SimActor, SimPerform>();
  const awaitingSpawn = new Set<SimActor>();
  const exposedDuringHold = new Set<string>();
  let lastActivity = 0;
  let telegraphFrame = -1;
  // ── Cutscenes (R22) ──
  let scene: SimCutscene | null = null;
  // Triggers matched while a cutscene runs fire after it (StoryRules FireQueued).
  const queued: StoryTrigger[] = [];
  let snapshot = new Map<SimActor, { pos: Vec3; facing: number }>();
  let sceneHudFrom: number | null = null;
  let sceneBoxFrom: { start: number; bars: "top" | "bottom" | "both" } | null = null;
  let objectivesDeferred = false;
  // Units asked for while the cutscene runs (its cast, a track's actor.spawn): its hold does not pin them.
  const sceneSpawned = new Set<SimActor>();
  let hudHideFrom: number | null = null;
  let image: SimMedia | null = null;
  // The battle clock: frames it stood still, and its reading at GO.
  let frozen = 0;
  let goClock = 0;
  // The result once the battle is decided; a battle.decided trigger that plays a cutscene holds the end.
  let decided: string | null = null;
  let endHeld = false;
  const startTask = (trigger: StoryTrigger, waitUntil: number) =>
    tasks.push({ trigger, pc: 0, waitUntil, done: false, pausable: true, scene: null });

  const objectiveState = (keyName: string, state: ObjectiveState) => {
    const list = out.objectives.get(keyName) ?? [];
    list.push({ frame, state });
    out.objectives.set(keyName, list);
  };

  const conditionHolds = (condition: StoryCondition): boolean => {
    const inner = condition.of;
    switch (condition.is) {
      case "all": return Array.isArray(inner) && inner.every(conditionHolds);
      case "any": return Array.isArray(inner) && inner.some(conditionHolds);
      case "not": return inner !== undefined && !Array.isArray(inner) && !conditionHolds(inner);
      case "flag": return flags.has(condition.flag ?? "") === condition.set;
      case "actor.alive": {
        const actor = actors.get(condition.actor ?? "");
        return Boolean(actor?.present && !actor.destroyed && !actor.gone) === condition.alive;
      }
      case "area.contains": {
        // A victory-scene readiness check cannot pass on an absent or still appearing actor.
        if (!inVictory()) return true;
        const area = chapter.areas?.find((a) => a.key === condition.area);
        const who = condition.who;
        if (!area || !who) return false;
        return out.actors.some((actor) => {
          if ("actor" in who ? actor.key !== who.actor : actor.team !== who.team) return false;
          if (!standing(actor) || actor.destroyed || actor.gone) return false;
          const [dx, dy, dz] = actor.pos.map((pos, i) => pos - area.center[i]);
          const flat = dx * dx + dz * dz;
          return area.shape === "sphere" ? flat + dy * dy <= area.radius ** 2
            : flat <= area.radius ** 2 && dy >= 0 && dy <= (area.height ?? 0);
        });
      }
      case "variant": return condition.variant === "normal";
      default: return true;
    }
  };

  const fire = (event: StoryEvent) => {
    lastActivity = frame;
    log(`event ${event.event}${event.actor ? ` ${event.actor}` : ""}${event.objective ? ` ${event.objective}` : ""}`);
    for (const trigger of triggers) {
      const once = trigger.once ?? true;
      if (once && fired.has(trigger.key)) continue;
      if (!eventMatches(trigger.when, event)) continue;
      if (!(trigger.if ?? []).every(conditionHolds)) continue;
      fired.add(trigger.key);
      if (event.event === "battle.decided" && trigger.do.some((action) => action.op === "cutscene.play")) endHeld = true;
      // A cutscene's own events reach their triggers at once; every other trigger waits for the cutscene's end.
      if (scene && event.event !== "cutscene.finished" && event.event !== "media.finished") {
        queued.push(trigger);
        log(`trigger ${trigger.key} waits for the cutscene's end`);
        continue;
      }
      // Victory cues run on the next director tick. A flag set by a task first reaches the director one tick later.
      const victoryCue = listeners.size > 0 && winDelay > SIM.WIN_DELAY_FRAMES && out.goFrame !== null
        && (inVictory() || event.event === "objective.completed");
      startTask(trigger, victoryCue ? frame + (event.event === "flag.set" ? 2 : 1) : frame);
      log(`trigger ${trigger.key}`);
    }
  };

  // ── Sound ──
  const playLine = (action: StoryAction, lineKey: string) => {
    const entry = voice.get(lineKey);
    if (!entry) {
      log(`unknown line ${lineKey}`);
      return;
    }
    const priority = action.priority ?? "story";
    const start = Math.max(frame, lineEnd + SIM.LINE_GAP_FRAMES, soundEnd);
    if (priority === "bark" && start > frame) {
      log(`bark ${lineKey} skipped (a line plays)`);
      return;
    }
    if (priority === "callout" && start - frame > SIM.CALLOUT_DROP_FRAMES) {
      log(`callout ${lineKey} dropped`);
      return;
    }
    out.captions.push({
      start, end: start + entry.frames, caption: false, line: lineKey, speaker: entry.speaker, text: entry.text,
      actor: action.actor, lastWords: Boolean(entry.lastWords), action,
    });
    lineEnd = start + entry.frames;
    soundEnd = lineEnd;
    at(lineEnd, () => fire({ event: "voice.finished", line: lineKey }));
  };

  // A sound cue plays at once on a free channel; behind a line it waits for the line and its gap, behind a cue for
  // that cue, and like a callout it is dropped after waiting too long. A cue that plays or waits is not started again.
  const playSound = (keyName: string) => {
    const entry = voice.get(keyName);
    if (!entry) {
      log(`unknown sound ${keyName}`);
      return;
    }
    if (out.sounds.some((sound) => sound.key === keyName && sound.end > frame)) return;
    const afterLine = frame < lineEnd ? lineEnd + SIM.LINE_GAP_FRAMES : frame;
    const start = Math.max(afterLine, soundEnd);
    if (start - frame > SIM.CALLOUT_DROP_FRAMES) {
      log(`sound ${keyName} dropped`);
      return;
    }
    out.sounds.push({ start, end: start + entry.frames, key: keyName });
    soundEnd = start + entry.frames;
  };

  const end = (result: string) => {
    if (out.result) return; // An explicit finish may have beaten the scheduled deadline.
    out.result = { frame, result };
    log(`battle ends: ${result}`);
  };

  // The result is decided: battle.decided fires and the result comes after the delay, unless a battle.decided
  // cutscene holds it (its end brings the result, StoryKernel EndAfterCutscene).
  const win = (result: string) => {
    if (out.result || winPending || decided) return;
    winPending = true;
    decided = result;
    log(`won: the battle ends in ${winDelay} frames`);
    fire({ event: "battle.decided", result: "win" });
    at(frame + winDelay, () => { if (!endHeld) end(result); });
  };

  const lose = (result: string) => {
    if (out.result || winPending || decided) return;
    decided = result;
    fire({ event: "battle.decided", result: "lose" });
    if (loseDelay === 0) {
      end(result);
      return;
    }
    log(`lost: the battle ends in ${loseDelay} frames`);
    at(frame + loseDelay, () => { if (!endHeld) end(result); });
  };

  const checkObjectives = () => {
    for (const objective of chapter.objectives ?? []) {
      if (completed.has(objective.key)) continue;
      const goal = objective.goal;
      let met = false;
      if (goal.type === "destroy") met = (goal.actors ?? []).every((a) => actors.get(a)?.destroyed);
      if (goal.type === "boss" || goal.type === "pursuit") met = actors.get(goal.actor ?? "")?.destroyed === true;
      if (!met) continue;
      completed.add(objective.key);
      objectiveState(objective.key, "completed");
      fire({ event: "objective.completed", objective: objective.key });
    }
    const primaries = (chapter.objectives ?? []).filter(
      (o) => o.primary && !["protect", "timeUnder", "noDamage", "survive"].includes(o.goal.type),
    );
    if (primaries.length && primaries.every((o) => completed.has(o.key))) win("win (all primary objectives met)");
  };

  // A unit's model drawn or not (actor.visible; EXVS2-POC StoryVisibility): a cutscene's own hides end with it.
  const setVisible = (actor: SimActor, visible: boolean) => {
    if (!actor.present || actor.destroyed || actor.gone) {
      log(`actor.visible: ${actor.key} is not on the field`);
      return;
    }
    const open = actor.hidden.find((span) => span.end === Infinity);
    if (visible && open) open.end = frame;
    if (!visible && !open) actor.hidden.push({ start: frame, end: Infinity, scene: scene !== null });
    if (!visible && open) open.scene = open.scene && scene !== null;
  };

  // `by`: the actor whose unit dealt the down (actor.down / actor.destroyed `by`); none for actor.kill.
  const destroy = (actor: SimActor, why: string, by?: string) => {
    if (!actor.present || actor.destroyed) return;
    actor.destroyed = true;
    key(actor, "destroyed");
    out.explosions.push({ start: frame, pos: [...actor.pos] });
    log(`${actor.key} shot down (${why})`);
    // A cast unit is never counted: no event, no objective (StoryKernel ProcessDowns).
    if (actor.def.deploy === "cast") return;
    fire({ event: "actor.destroyed", actor: actor.key, ...(by ? { by } : {}) });
    fire({ event: "actor.down", actor: actor.key, ...(by ? { by } : {}) });
    // The director decides nothing while a cutscene runs: objectives wait for its end.
    if (scene) objectivesDeferred = true;
    else checkObjectives();
  };

  const appearActor = (actor: SimActor) => {
    if (scene) sceneSpawned.add(actor);
    actor.present = true;
    actor.appearAt = frame;
    actor.pos = [...actor.def.spawn.pos];
    key(actor, "appearing");
    const entry = actor.def.spawn.entry;
    const flyIn = entry.style === "flyIn";
    const [fx, fz] = forwardOf(actor.facing);
    actor.entry = {
      startAt: frame + 1,
      flyLeft: flyIn ? entry.frames : 0,
      step: [fx * SIM.FLYIN_UNITS_PER_FRAME, fz * SIM.FLYIN_UNITS_PER_FRAME],
      dropSteps: flyIn ? SIM.DESCEND_FRAMES : SIM.LAND_FRAMES,
      dropDone: 0,
      dropTop: actor.pos[1],
      dropBottom: null,
    };
    actor.standAt = frame + (flyIn ? SIM.APPEAR_FLYIN_FRAMES : SIM.APPEAR_STAND_FRAMES);
    at(actor.standAt, () => key(actor, "standing"));
    if (actor.def.deploy !== "cast" && (out.goFrame !== null || actor.def.deploy === "trigger")) fire({ event: "actor.spawned", actor: actor.key });
  };

  const spawn = (actorKey: string) => {
    const actor = actors.get(actorKey);
    if (!actor || actor.present) return;
    const telegraph = out.goFrame !== null && actor.team === "enemy" && actor.def.deploy !== "cast" && actor.def.spawn.telegraph !== false;
    const appear = frame + (telegraph ? SIM.TELEGRAPH_FRAMES : 0);
    // One call-out and sound per frame, however many units a wave announces (the director's rule).
    if (telegraph && telegraphFrame !== frame) {
      telegraphFrame = frame;
      out.messages.push({ start: frame, end: frame + SIM.MESSAGE_FRAMES, text: "story.sys.reinforcements", bar: "red", system: true, action: null });
      playSound("sys_reinforce");
    }
    awaitingSpawn.add(actor);
    at(appear, () => {
      awaitingSpawn.delete(actor);
      appearActor(actor);
    });
  };

  // A start unit: it landed while the screen was black, so the intro's first frame shows it standing.
  const placeStanding = (actor: SimActor) => {
    actor.present = true;
    actor.appearAt = 0;
    actor.pos = landAt(options.surface, actor.def.spawn.pos);
    actor.standAt = 0;
    key(actor, "standing");
  };

  const standing = (actor: SimActor) => actor.present && actor.standAt !== null && frame >= actor.standAt;

  const areaCenter = (areaKey: string | undefined): Vec3 | null =>
    (chapter.areas ?? []).find((area) => area.key === areaKey)?.center ?? null;

  const perform = (actor: SimActor, action: StoryAction) => {
    if (actor.destroyed || actor.gone || !standing(actor)) return;
    const aimActor = action.target ? actors.get(action.target) ?? null : null;
    if (inVictory() && action.target && (!aimActor || !standing(aimActor) || aimActor.destroyed || aimActor.gone)) return;
    const turnAim = aimActor ? aimActor.pos : action.aimAt?.pos ?? areaCenter(action.aimAt?.area) ?? null;
    const turnFrames = action.turnFrames ?? 0;
    if (turnAim && turnFrames > 0) {
      // The turn plays over turnFrames, the short way round, eased (EXVS2-POC StoryRules TurnFrame).
      const from = actor.facing;
      const delta = ((facingToward(actor.pos, turnAim) - from + 540) % 360) - 180;
      for (let step = 1; step <= turnFrames; step += 1) {
        at(frame + step, () => {
          const u = step / turnFrames;
          actor.facing = (from + delta * u * u * (3 - 2 * u) + 360) % 360;
          key(actor, "standing");
        });
      }
    } else if (action.aimAt && turnAim) {
      actor.facing = facingToward(actor.pos, turnAim);
      key(actor, "standing");
    }
    const inputs = action.inputs ?? [];
    const length = inputs.reduce((sum, step) => sum + step.frames, 0);
    const span = { start: frame, end: frame + Math.max(turnFrames, length), actor: actor.key, action };
    out.performs.push(span);
    if (inVictory() && listeners.has(actor.key) && typeof actor.unit === "number" && !isAssistUnit(actor.unit)) {
      const previous = tracked.get(actor);
      if (previous) previous.end = frame;
      tracked.delete(actor);
      if (inputs.length && inputs.every((step) => Number.isInteger(step.frames) && step.frames > 0)) {
        tracked.set(actor, span);
      }
    }
    let t = frame;
    for (const step of inputs) {
      if (step.keys.includes("shoot")) {
        at(t, () => {
          const aim: Vec3 | null = aimActor ? [...aimActor.pos] : action.aimAt?.pos ? [...action.aimAt.pos] : areaCenter(action.aimAt?.area);
          if (!aim || actor.destroyed) return;
          if (!turnFrames) {
            actor.facing = facingToward(actor.pos, aim);
            key(actor, "standing");
          }
          out.shots.push({ start: frame, from: [...actor.pos], to: [...aim] });
        });
      }
      t += step.frames;
    }
  };

  const mixStep = (bus: string, db: number, fade: number, action: StoryAction) => {
    // A newer step of the bus replaces its pending way back (the director keeps one hold per bus).
    out.mixes = out.mixes.filter((step) => !(step.bus === bus && step.auto && step.start > frame));
    out.mixes.push({ bus, start: frame, fade, db, auto: false, action });
  };

  // ── Cutscene runtime (EXVS2-POC StoryCutscene Play / Enter / RunTimeline / Exit) ──
  const mediaItem = (keyName: string | undefined, kind: StoryMediaItem["kind"]): StoryMediaItem => {
    const item = options.media.get(keyName ?? "");
    if (!item) throw new Error(`media.${kind}: no media item ${keyName} (media/media.json)`);
    if (item.kind !== kind) throw new Error(`media.${kind}: ${item.key} is a ${item.kind}`);
    return item;
  };

  const clearImage = (until: number) => {
    if (!image) return;
    image.end = Math.min(image.end, Math.max(until, frame));
    image = null;
  };

  const showImage = (action: StoryAction) => {
    const item = mediaItem(action.media, "image");
    clearImage(frame);
    const shown: SimMedia = {
      start: frame, end: frame + frameCount(action), key: item.key, kind: "image", fit: action.fit ?? "contain",
      fadeFrames: action.fadeFrames ?? 0, pan: action.pan ?? null, action,
    };
    out.media.push(shown);
    image = shown;
    at(shown.end, () => {
      if (image !== shown) return;
      image = null;
      fire({ event: "media.finished", media: shown.key });
    });
  };

  // A movie stops its cutscene's clock while it plays; the BGM ducks under its sound and comes back after it.
  const playMovie = (track: StoryAction, item: StoryMediaItem) => {
    const shown: SimMedia = {
      start: frame, end: frame + (item.frames ?? 0), key: item.key, kind: "movie", fit: track.fit ?? "contain", fadeFrames: 0, pan: null, action: track,
    };
    out.media.push(shown);
    mixStep("bgm", SIM.BGM_DUCK_DB, SIM.BGM_DUCK_FRAMES, track);
    at(shown.end, () => {
      out.mixes.push({ bus: "bgm", start: frame, fade: SIM.BGM_BACK_FRAMES, db: 0, auto: true, action: track });
      fire({ event: "media.finished", media: item.key });
    });
  };

  const effectPos = (action: StoryAction): Vec3 | null => {
    const place = action.at;
    if (place?.pos) return [...place.pos];
    if (place?.area) return areaCenter(place.area);
    const actor = place?.actor ? actors.get(place.actor) : undefined;
    return actor?.present ? [...actor.pos] : null;
  };

  // Frame 0 of the cutscene's clock: every track becomes its own task at its frame; a movie plays inline and pushes
  // the tracks after it by its length.
  const runTimeline = (run: SimCutscene) => {
    run.zero = frame;
    let shift = 0;
    run.def.tracks.forEach((track, index) => {
      const due = frame + track.frame + shift;
      if (track.op === "media.movie") {
        const item = mediaItem(track.media, "movie");
        if (!item.frames) throw new Error(`media ${item.key} has no length: run \`fhm2d_tool story media <source> --write\``);
        run.movies.push({ start: due, frames: item.frames });
        at(due, () => playMovie(track, item));
        shift += item.frames;
        return;
      }
      tasks.push({ trigger: { key: `${run.key}#${index}`, when: { event: "cutscene" }, do: [track] }, pc: 0, waitUntil: due, done: false, pausable: false, scene: null });
    });
    at(frame + run.def.frames + shift, () => exitScene(run));
  };

  // After the lead-in: the HUD hides, the bars come in and the cast stands (its clock starts once every cast unit
  // not spawned by a track stands).
  const standCast = (run: SimCutscene) => {
    const def = run.def;
    sceneHudFrom = def.hud === "shown" ? null : frame;
    sceneBoxFrom = def.letterbox && def.letterbox !== "none" ? { start: frame, bars: def.letterbox } : null;
    const byTrack = new Set(def.tracks.filter((track) => track.op === "actor.spawn").map((track) => track.actor));
    let ready = frame;
    for (const castKey of def.cast ?? []) {
      const actor = actors.get(castKey);
      if (!actor) throw new Error(`cutscene ${def.key}: no cast actor ${castKey}`);
      if (actor.destroyed || actor.gone) throw new Error(`cutscene ${def.key}: cast actor ${castKey} already left the field (a cast stands once per battle)`);
      if (byTrack.has(castKey) || actor.present) continue;
      appearActor(actor);
      ready = Math.max(ready, actor.standAt ?? frame);
    }
    at(ready, () => runTimeline(run));
  };

  const enterScene = (task: SimTask, def: StoryCutscene, action: StoryAction): SimCutscene => {
    const run: SimCutscene = { key: def.key, def, action, start: frame, zero: null, exit: null, done: null, movies: [] };
    out.cutscenes.push(run);
    scene = run;
    task.pausable = false;
    if (camera) camera.end = Math.min(camera.end, frame);
    snapshot = new Map(out.actors
      .filter((actor) => actor.def.deploy !== "cast" && actor.present && !actor.destroyed && !actor.gone)
      .map((actor) => [actor, { pos: [...actor.pos] as Vec3, facing: actor.facing }]));
    log(`cutscene ${def.key} begins (clock ${def.clock ?? "freeze"}, HUD ${def.hud ?? "hidden"})`);
    const lead = action.leadIn;
    if (lead) {
      out.fades.push({ start: frame, frames: lead.fadeFrames, color: lead.color, alpha: (lead.alpha ?? 1000) / 1000, layer: "top", action });
    }
    at(frame + (lead?.fadeFrames ?? 0), () => standCast(run));
    return run;
  };

  // The end: media off, cast removed, units put back, HUD and clock back, the top layer fades out; an end of the
  // battle waits for that fade.
  const exitScene = (run: SimCutscene) => {
    const def = run.def;
    run.exit = frame;
    clearImage(frame);
    for (const span of out.timeScales) span.end = Math.min(span.end, Math.max(span.start, frame));
    if (camera) camera.end = Math.min(camera.end, frame);
    for (const castKey of def.cast ?? []) {
      const actor = actors.get(castKey);
      if (!actor?.present || actor.destroyed || actor.gone) continue;
      actor.gone = true;
      key(actor, "gone");
    }
    if (def.end === "resume" && def.restore !== false) {
      for (const [actor, place] of snapshot) {
        if (actor.destroyed || actor.gone) continue;
        actor.pos = [...place.pos];
        actor.facing = place.facing;
        key(actor, "standing");
      }
    }
    for (const actor of out.actors) {
      for (const span of actor.hidden) if (span.scene && span.end === Infinity) span.end = frame;
    }
    if (sceneHudFrom !== null) out.hudHidden.push({ start: sceneHudFrom, end: frame });
    if (sceneBoxFrom !== null) out.letterboxes.push({ start: sceneBoxFrom.start, end: frame, bars: sceneBoxFrom.bars });
    sceneHudFrom = null;
    sceneBoxFrom = null;
    // The clock ticked on the frame the cutscene began; it stands from the next one to this one.
    if (def.clock !== "run") out.clockStops.push({ start: run.start + 1, end: frame });
    // Paused tasks were not resumed: their waits go on from where they stood.
    for (const task of tasks) {
      if (task.pausable && !task.done && task.waitUntil > run.start) task.waitUntil += frame - run.start;
    }
    scene = null;
    sceneSpawned.clear();
    const fadeBack = def.end === "resume" ? def.outFrames ?? CUTSCENE_OUT_FRAMES_DEFAULT : SIM.CUTSCENE_END_FADE_FRAMES;
    const covered = fadeState(out, frame, "top").alpha > 0;
    if (covered) out.fades.push({ start: frame, frames: Math.max(1, fadeBack), color: null, alpha: 0, layer: "top", action: run.action });
    run.done = frame + (covered && def.end !== "resume" ? fadeBack : 0);
    log(`cutscene ${def.key} ends (${def.end})`);
    at(run.done, () => afterScene(run));
  };

  const afterScene = (run: SimCutscene) => {
    fire({ event: "cutscene.finished", cutscene: run.key });
    if (objectivesDeferred) {
      objectivesDeferred = false;
      checkObjectives();
    }
    for (const trigger of queued.splice(0)) startTask(trigger, frame);
    if (run.def.end === "resume") return;
    if (decided !== null) {
      // A battle.decided cutscene: the held result comes next frame.
      const result = decided;
      endHeld = false;
      at(frame + 1, () => end(result));
      return;
    }
    const won = run.def.end !== "lose";
    const result = won ? `win (cutscene ${run.key})` : `loss (cutscene ${run.key})`;
    decided = result;
    winPending = won;
    fire({ event: "battle.decided", result: won ? "win" : "lose" });
    at(frame + SIM.CUTSCENE_END_FRAMES, () => end(result));
  };

  // cutscene.play: the trigger's later actions run once the cutscene is done.
  const playCutscene = (task: SimTask, action: StoryAction): boolean => {
    if (task.scene) {
      if (task.scene.done === null || frame < task.scene.done) return false;
      task.scene = null;
      return true;
    }
    const def = cutsceneDefs.get(action.cutscene ?? "");
    if (!def) throw new Error(`cutscene.play: no cutscene ${action.cutscene}`);
    if (scene) throw new Error(`cutscene ${def.key} while cutscene ${scene.key} runs (the game stops)`);
    task.scene = enterScene(task, def, action);
    return false;
  };

  // Runs one action; false when the task must wait (this action again next frame).
  const run = (task: SimTask, action: StoryAction): boolean => {
    const target = action.actor ? actors.get(action.actor) ?? null : null;
    if (NEEDS_STANDING.has(action.op)) {
      if (!target) {
        log(`${action.op}: unknown actor ${action.actor}`);
        return true;
      }
      if (inVictory() && action.op === "actor.perform" && !target.present && !awaitingSpawn.has(target)) return true;
      if (!target.destroyed && !standing(target)) return false;
    }
    switch (action.op) {
      case "wait": task.waitUntil = frame + frameCount(action); return true;
      case "actor.spawn": spawn(action.actor ?? ""); return true;
      case "wave.spawn": (action.actors ?? []).forEach(spawn); return true;
      case "pool.start":
        (action.actors ?? []).slice(0, action.alive).forEach(spawn);
        log(`pool ${action.pool} (preview spawns the first ${action.alive})`);
        return true;
      case "camera.shot": {
        if (target && !target.present) return false;
        if (camera) camera.end = Math.min(camera.end, frame);
        camera = { start: frame, end: frame + frameCount(action), action };
        out.cameras.push(camera);
        return true;
      }
      case "camera.release": if (camera) camera.end = Math.min(camera.end, frame); return true;
      case "camera.path": {
        const look = action.lookAt?.actor ? actors.get(action.lookAt.actor) ?? null : null;
        if (look && !look.present) return false;
        if (camera) camera.end = Math.min(camera.end, frame);
        camera = { start: frame, end: frame + Math.max(1, action.keys?.at(-1)?.frame ?? 1), action };
        out.cameras.push(camera);
        return true;
      }
      case "cutscene.play": return playCutscene(task, action);
      case "hud.hide": if (hudHideFrom === null) hudHideFrom = frame; return true;
      case "hud.show":
        if (hudHideFrom !== null) out.hudHidden.push({ start: hudHideFrom, end: frame });
        hudHideFrom = null;
        return true;
      case "time.scale":
        out.timeScales.push({ start: frame, end: frame + frameCount(action), rate: action.rate ?? 1000, action });
        log(`time.scale ${action.rate}‰ (the preview runs at normal speed)`);
        return true;
      case "effect.play": out.effects.push({ start: frame, effect: action.effect ?? "", pos: effectPos(action), action }); return true;
      case "actor.visible":
        if (target) setVisible(target, action.on ?? true);
        return true;
      case "media.image": showImage(action); return true;
      case "media.clear": clearImage(frame + (action.fadeFrames ?? 0)); return true;
      case "media.movie": throw new Error("media.movie runs only on a cutscene's timeline");
      case "sound.mix": {
        const fade = action.fadeFrames ?? 0;
        mixStep(action.bus ?? "", action.db ?? 0, fade, action);
        if ((action.frames ?? 0) > 0) {
          out.mixes.push({ bus: action.bus ?? "", start: frame + frameCount(action), fade, db: 0, auto: true, action });
        }
        return true;
      }
      case "sound.reset":
        for (const bus of action.bus ? [action.bus] : SOUND_BUSES) mixStep(bus, 0, action.fadeFrames ?? 0, action);
        return true;
      case "camera.shake":
        out.shakes.push({ start: frame, end: frame + frameCount(action), amplitude: action.amplitude ?? 0, frequency: action.frequency ?? 12, action });
        return true;
      case "screen.fade":
        out.fades.push({
          start: frame, frames: frameCount(action), color: action.color ?? "black", alpha: (action.alpha ?? 1000) / 1000,
          layer: action.layer ?? "native", action,
        });
        return true;
      case "screen.fadeIn":
        out.fades.push({ start: frame, frames: frameCount(action), color: null, alpha: 0, layer: action.layer ?? "native", action });
        return true;
      case "caption.show":
        out.captions.push({ start: frame, end: frame + frameCount(action), caption: true, text: action.text, speakerText: action.speaker, lastWords: false, action });
        return true;
      case "actor.place":
        if (!target || !action.pos) return true;
        target.pos = [...action.pos];
        target.facing = action.facing ?? target.facing;
        key(target, "standing");
        return true;
      case "stage.hold": {
        // The hold waits for its featured units to stand, and a featured unit off the field stops the battle
        // (EXVS2-POC StoryRules AwaitActorsOf, StoryStaging Hold).
        const featured = action.featured ?? [];
        if (featured.some((name) => { const unit = actors.get(name); return unit?.present && !unit.destroyed && !standing(unit); })) return false;
        const missing = featured.find((name) => { const unit = actors.get(name); return !unit?.present || unit.destroyed || unit.gone; });
        if (missing !== undefined) {
          end(`the battle stops: stage.hold featured actor ${missing} is not on the field`);
          return true;
        }
        exposedDuringHold.clear();
        hold = { start: frame, end: frame + frameCount(action), featured, action };
        out.holds.push(hold);
        return true;
      }
      case "stage.release": if (hold) hold.end = Math.min(hold.end, frame); return true;
      case "voice.play": playLine(action, action.line ?? ""); return true;
      case "voice.pool": {
        const lines = action.lines ?? [];
        if (lines.length) playLine(action, lines[chapter.stage.seed % lines.length]);
        return true;
      }
      case "sfx.play": playSound(action.sfx ?? ""); return true;
      case "message.show": {
        const start = Math.max(frame, lastMessage + SIM.MESSAGE_MIN_FRAMES);
        out.messages.push({ start, end: start + SIM.MESSAGE_FRAMES, text: action.text ?? "", bar: action.bar ?? "blue", system: false, action });
        lastMessage = start;
        return true;
      }
      case "warning":
        out.warnings.push({ start: frame, end: frame + SIM.WARNING_FRAMES, text: action.text ?? "", action });
        playSound("sys_warning");
        return true;
      case "actor.perform": {
        const aim = action.target ? actors.get(action.target) : undefined;
        if (inVictory() && aim && (aim.present || awaitingSpawn.has(aim)) && !aim.destroyed && !aim.gone && !standing(aim)) return false;
        if (target) perform(target, action);
        return true;
      }
      case "actor.setInvincible":
        if (inVictory() && holdActive() && target && !target.destroyed && !target.gone) {
          if (action.on === false) exposedDuringHold.add(target.key);
          else exposedDuringHold.delete(target.key);
        }
        return true;
      case "actor.kill":
        if (target) {
          out.kills.push({ start: frame, actor: target.key, action });
          destroy(target, "actor.kill");
        }
        return true;
      case "actor.retreat":
      case "actor.moveTo": {
        const path = (chapter.paths ?? []).find((p) => p.key === action.path);
        if (!path || !target) return true;
        target.motion = {
          points: path.points.map((p) => [...p] as Vec3), index: 0, speed: (action.speed ?? 360) / 60,
          retreat: action.op === "actor.retreat", despawnAs: action.despawnAs,
        };
        return true;
      }
      case "actor.despawn":
        if (target) {
          target.gone = true;
          key(target, "gone");
        }
        return true;
      case "objective.show": objectiveState(action.objective ?? "", "active"); return true;
      case "objective.complete": {
        const objective = action.objective ?? "";
        if (!completed.has(objective)) {
          completed.add(objective);
          objectiveState(objective, "completed");
          fire({ event: "objective.completed", objective });
        }
        return true;
      }
      case "objective.fail":
        objectiveState(action.objective ?? "", "failed");
        fire({ event: "objective.failed", objective: action.objective });
        return true;
      case "flag.set": flags.add(action.flag ?? ""); fire({ event: "flag.set", flag: action.flag }); return true;
      case "flag.clear": flags.delete(action.flag ?? ""); return true;
      case "timer.start": timers.set(action.timer ?? "", frame - frozen + frameCount(action)); return true;
      case "timer.stop": timers.delete(action.timer ?? ""); return true;
      case "phase.begin": fire({ event: "phase.begun", phase: action.phase }); return true;
      case "battle.win":
        if (inVictory()) at(frame + 1, () => end("win (battle.win)"));
        else win("win (battle.win)");
        return true;
      case "battle.lose": lose("loss (battle.lose)"); return true;
      case "battle.countdown":
        if (out.readyFrame === null) {
          out.readyFrame = frame;
          log("READY (battle.countdown)");
        }
        return true;
      case "battle.start":
        if (openingHold === null) {
          openingHold = { start: frame, end: Infinity, featured: [], action };
          out.holds.push(openingHold);
          out.battleStartFrame = frame;
          log("battle.start: the battle runs behind the opening, the stage holds until GO");
        }
        return true;
      default:
        log(`${action.op} (not drawn in the preview)`);
        return true;
    }
  };

  const step = (task: SimTask) => {
    // Trigger tasks stand still while a cutscene runs (StoryFiber Pause).
    if (scene && task.pausable) return;
    while (!task.done && frame >= task.waitUntil) {
      const action = task.trigger.do[task.pc];
      if (!action) {
        task.done = true;
        break;
      }
      if (!run(task, action)) break;
      task.pc += 1;
      lastActivity = frame;
    }
  };

  // A cutscene holds the battle as stage.hold does (StoryStaging HoldScene): every unit stands, none takes hits.
  const holdActive = () =>
    scene !== null ||
    (hold !== null && frame >= hold.start && frame < hold.end) ||
    (openingHold !== null && frame >= openingHold.start && frame < openingHold.end);

  // A hold pins every unit that stands where it first sees it, also one that appeared during the hold, but not one an
  // actor.perform or a forced move drives (EXVS2-POC StoryStaging HoldUnits).
  const pinned = (actor: SimActor) =>
    holdActive() && standing(actor) && !actor.motion && !(scene && (actor.def.deploy === "cast" || sceneSpawned.has(actor))) &&
    !out.performs.some((p) => p.actor === actor.key && p.start <= frame && frame < p.end);

  const stepEntry = (actor: SimActor) => {
    const entry = actor.entry;
    if (!entry || frame < entry.startAt || actor.destroyed || actor.gone || pinned(actor)) return;
    // Back from a pin: the unit stood still until the frame before (else the track would slide through the pin).
    const last = actor.keyframes[actor.keyframes.length - 1];
    if (last && last.frame < frame - 1) actor.keyframes.push({ ...last, frame: frame - 1, pos: [...actor.pos] });
    if (entry.flyLeft > 0) {
      actor.pos[0] += entry.step[0];
      actor.pos[2] += entry.step[1];
      entry.flyLeft -= 1;
    } else {
      if (entry.dropBottom === null) {
        entry.dropTop = actor.pos[1];
        entry.dropBottom = landAt(options.surface, actor.pos)[1];
      }
      entry.dropDone += 1;
      actor.pos[1] = entry.dropTop + (entry.dropBottom - entry.dropTop) * (entry.dropDone / entry.dropSteps);
      if (entry.dropDone >= entry.dropSteps) actor.entry = null;
    }
    key(actor, standing(actor) ? "standing" : "appearing");
  };

  const moveActors = () => {
    for (const actor of actors.values()) {
      stepEntry(actor);
      const motion = actor.motion;
      // Forced moves wait while a cutscene runs (the director moves nothing of the battle).
      if (!motion || actor.destroyed || actor.gone || scene) continue;
      const goal = motion.points[motion.index];
      const dx = goal[0] - actor.pos[0];
      const dz = goal[2] - actor.pos[2];
      const flat = Math.hypot(dx, dz);
      const stepLength = Math.min(motion.speed, flat);
      if (flat > 0) {
        actor.pos[0] += (dx / flat) * stepLength;
        actor.pos[2] += (dz / flat) * stepLength;
        actor.facing = facingToward(actor.pos, goal);
      }
      actor.pos[1] += Math.sign(goal[1] - actor.pos[1]) * Math.min(Math.abs(goal[1] - actor.pos[1]), motion.speed);
      key(actor, "moving");
      if (flat <= motion.speed) {
        motion.index += 1;
        if (motion.index >= motion.points.length) {
          actor.motion = null;
          if (motion.retreat) {
            actor.gone = true;
            key(actor, "gone");
            log(`${actor.key} left the field (${motion.despawnAs})`);
            if (motion.despawnAs === "escaped") fire({ event: "actor.escaped", actor: actor.key });
          }
        }
      }
    }
  };

  const goReached = () => {
    out.goFrame = frame;
    goClock = frame - frozen;
    log("GO");
    if (openingHold) openingHold.end = frame;
    fire({ event: "stage.start" });
    fire({ event: "battle.go" });
  };

  const clockEvents = () => {
    // The performer's own disappearance cancels the cue; losing its target after launch does not.
    for (const [actor, span] of tracked) {
      if (!inVictory() || !actor.present || actor.destroyed || actor.gone) {
        span.end = Math.min(span.end, frame);
        tracked.delete(actor);
      } else if (frame >= span.end) {
        tracked.delete(actor);
        fire({ event: "actor.perform.finished", actor: actor.key } satisfies ActorPerformFinishedEvent);
      }
    }
    const now = frame - frozen;
    const clock = now - goClock;
    for (const trigger of triggers) {
      const when = trigger.when;
      const every = when.frames ?? 0;
      if ((when.event === "time.at" && clock === when.frames) || (when.event === "time.every" && clock > 0 && every > 0 && clock % every === 0)) {
        fire({ event: when.event, frames: when.frames });
      }
    }
    for (const [timer, due] of timers) {
      if (due === now) {
        timers.delete(timer);
        fire({ event: "timer.done", timer });
      }
    }
    if (clock >= timeLimit && !out.result && !winPending) lose("time up");
  };

  // ── Run ──
  for (const actor of actors.values()) {
    if (actor.def.deploy === "start") placeStanding(actor);
  }
  fire({ event: "battle.intro" });
  const scenarioQueue = [...scenario];
  // A hold protects units unless the victory scene explicitly re-enables hits for an actor.
  const invincibleWhileHeld = new Set(["actor.destroyed", "actor.hpBelow", "actor.damaged", "actor.down", "battle.decided"]);
  const heldHits: ScenarioItem[] = [];
  const playScenario = (item: ScenarioItem) => {
    if (item.event.event === "actor.perform.finished") return; // Only a completed script can raise this event.
    if (item.event.event === "actor.destroyed") {
      const actor = actors.get(item.event.actor ?? "");
      if (actor) destroy(actor, item.event.by ? `scenario, by ${item.event.by}` : "scenario", item.event.by);
    } else if (item.event.event === "battle.decided" && item.event.result === "lose") {
      lose("loss (scenario)");
    } else {
      fire({ ...item.event });
    }
  };
  // Room for every cutscene once: its clock, its movies and both fades.
  const sceneBudget = (chapter.cutscenes ?? []).reduce((sum, cutscene) => sum + cutscene.frames + 2 * SIM.TAIL_FRAMES
    + cutscene.tracks.reduce((movies, track) => movies + (track.op === "media.movie" ? options.media.get(track.media ?? "")?.frames ?? 0 : 0), 0), 0);
  const limit = timeLimit + INTRO_COUNTDOWN_MAX_FRAMES + SIM.READY_FRAMES + Math.max(600, winDelay, loseDelay) + SIM.TAIL_FRAMES + sceneBudget + 1;
  for (frame = 0; frame < limit; frame++) {
    for (let i = 0; i < pending.length; i++) {
      if (pending[i].frame <= frame) {
        const { fn } = pending[i];
        pending.splice(i, 1);
        i--;
        fn();
      }
    }
    if (heldHits.length && !holdActive()) heldHits.splice(0).forEach(playScenario);
    while (scenarioQueue.length && scenarioQueue[0].frame <= frame) {
      const item = scenarioQueue.shift();
      if (!item) break;
      const exposed = inVictory() && exposedDuringHold.has(item.event.actor ?? "");
      if (invincibleWhileHeld.has(item.event.event) && holdActive() && !exposed) {
        log(`scenario ${item.event.event} ${item.event.actor ?? ""} waits: unit is invincible during a hold`);
        heldHits.push(item);
      } else {
        playScenario(item);
      }
    }
    if (out.readyFrame === null && !countdownByIntro) {
      out.readyFrame = frame;
      log("READY");
    }
    if (out.goFrame === null && out.readyFrame !== null && frame >= out.readyFrame + SIM.READY_FRAMES) goReached();
    const clockStands = scene !== null && scene.def.clock !== "run";
    if (clockStands) frozen += 1;
    if (out.goFrame !== null && !clockStands) clockEvents();
    for (const task of tasks) step(task);
    moveActors();
    if (out.result && frame >= out.result.frame + SIM.TAIL_FRAMES) break;
    const idle = !pending.length && !scene && tasks.every((t) => t.done) && frame > lastActivity + SIM.IDLE_STOP_FRAMES;
    if (out.goFrame !== null && !out.result && idle && !scenarioQueue.length && !heldHits.length) {
      log("nothing left to happen (fire scenario events to go on)");
      break;
    }
  }
  out.endFrame = frame;
  for (const shot of out.cameras) shot.end = Math.min(shot.end, out.endFrame);
  for (const actor of out.actors) {
    for (const span of actor.hidden) span.end = Math.min(span.end, out.endFrame);
  }
  // Spans still open where the preview stopped.
  if (hudHideFrom !== null) out.hudHidden.push({ start: hudHideFrom, end: frame });
  if (sceneHudFrom !== null) out.hudHidden.push({ start: sceneHudFrom, end: frame });
  if (sceneBoxFrom !== null) out.letterboxes.push({ start: sceneBoxFrom.start, end: frame, bars: sceneBoxFrom.bars });
  // TypeScript cannot see the closures that set `scene`, so it reads it as its initial null here.
  const running = scene as SimCutscene | null;
  if (running && running.def.clock !== "run") out.clockStops.push({ start: running.start + 1, end: frame });
  return out;
}
