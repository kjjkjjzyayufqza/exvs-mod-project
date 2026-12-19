// The simulated timeline's shapes and the reads of it the editor draws from (the play head's units, clock, HUD,
// fades, sound mix, shake, media, cutscene). sim/simulate.ts writes it.
import type {
  FadeLayer,
  Letterbox,
  ImagePan,
  MediaFit,
  StoryAction,
  StoryActor,
  StoryCutscene,
  StoryEvent,
  StoryMediaItem,
  Team,
  UnitRef,
  Vec3,
} from "../types/storyModel";

export type ActorPhase = "appearing" | "standing" | "moving" | "destroyed" | "gone";

export interface SimKeyframe {
  frame: number;
  pos: Vec3;
  facing: number;
  state: ActorPhase;
}

interface SimMotion {
  points: Vec3[];
  index: number;
  speed: number;
  retreat: boolean;
  despawnAs?: "escaped" | "removed";
}

/** A trigger unit's entry: the fly-in along its facing, then the drop onto the stage, one step a frame; a hold pins a
 * standing unit, so its entry waits for the hold's end. */
interface SimEntry {
  startAt: number;
  flyLeft: number;
  step: [number, number];
  dropSteps: number;
  dropDone: number;
  dropTop: number;
  dropBottom: number | null;
}

export interface SimActor {
  key: string;
  def: StoryActor;
  team: Team;
  unit: UnitRef;
  present: boolean;
  appearAt: number | null;
  standAt: number | null;
  gone: boolean;
  destroyed: boolean;
  pos: Vec3;
  facing: number;
  keyframes: SimKeyframe[];
  motion: SimMotion | null;
  entry: SimEntry | null;
  /** actor.visible off: its model is not drawn (it stays on the field); `scene`: hidden by a cutscene track. */
  hidden: Array<SimSpan & { scene: boolean }>;
}

export interface SimSpan {
  start: number;
  end: number;
}
export interface SimCamera extends SimSpan {
  action: StoryAction;
}
export interface SimHold extends SimSpan {
  featured: string[];
  action: StoryAction | null;
}
export interface SimCaption extends SimSpan {
  /** caption.show (no voice): `line` is absent. */
  caption: boolean;
  line?: string;
  speaker?: string;
  speakerText?: string;
  text?: string;
  actor?: string;
  lastWords: boolean;
  action: StoryAction;
}
export interface SimMessage extends SimSpan {
  text: string;
  bar: "blue" | "red" | "green";
  system: boolean;
  action: StoryAction | null;
}
export interface SimWarning extends SimSpan {
  text: string;
  action: StoryAction;
}
export interface SimSound extends SimSpan {
  key: string;
}
export interface SimShot {
  start: number;
  from: Vec3;
  to: Vec3;
}
export interface SimExplosion {
  start: number;
  pos: Vec3;
}
export interface SimMixStep {
  bus: string;
  start: number;
  fade: number;
  db: number;
  /** The way back to 0 dB a `sound.mix` with frames schedules. */
  auto: boolean;
  action: StoryAction;
}
export interface SimShake extends SimSpan {
  amplitude: number;
  frequency: number;
  action: StoryAction;
}
export interface SimFade {
  start: number;
  frames: number;
  /** null: screen.fadeIn (back to clear in the last colour). */
  color: "black" | "white" | null;
  alpha: number;
  /** native: the battle's scene fader (under the HUD); top: the media layer over everything. */
  layer: FadeLayer;
  action: StoryAction;
}
export interface SimPerform extends SimSpan {
  actor: string;
  action: StoryAction;
}
export interface SimKill {
  start: number;
  actor: string;
  action: StoryAction;
}
export interface SimLogEntry {
  frame: number;
  text: string;
}
/** One run of a cutscene. `zero` is its frame 0 (after the lead-in and its cast standing), `exit` where its clock ran
 * out, `done` where the trigger that played it goes on (after the fade back when the cutscene ends the battle); null
 * while the preview stopped before. */
export interface SimCutscene {
  key: string;
  def: StoryCutscene;
  action: StoryAction;
  start: number;
  zero: number | null;
  exit: number | null;
  done: number | null;
  /** The movies that stopped the cutscene's clock: real frame and length. */
  movies: Array<{ start: number; frames: number }>;
}
export interface SimMedia extends SimSpan {
  key: string;
  kind: "image" | "movie";
  fit: MediaFit;
  fadeFrames: number;
  pan: ImagePan | null;
  action: StoryAction;
}
export interface SimTimeScale extends SimSpan {
  rate: number;
  action: StoryAction;
}
export interface SimEffect {
  start: number;
  effect: string;
  pos: Vec3 | null;
  action: StoryAction;
}
export type ObjectiveState = "active" | "completed" | "failed";

export interface SimTimeline {
  readyFrame: number | null;
  goFrame: number | null;
  battleStartFrame: number | null;
  endFrame: number;
  result: { frame: number; result: string } | null;
  actors: SimActor[];
  cameras: SimCamera[];
  holds: SimHold[];
  captions: SimCaption[];
  messages: SimMessage[];
  warnings: SimWarning[];
  sounds: SimSound[];
  shots: SimShot[];
  explosions: SimExplosion[];
  mixes: SimMixStep[];
  shakes: SimShake[];
  fades: SimFade[];
  performs: SimPerform[];
  kills: SimKill[];
  objectives: Map<string, Array<{ frame: number; state: ObjectiveState }>>;
  log: SimLogEntry[];
  cutscenes: SimCutscene[];
  media: SimMedia[];
  /** The battle HUD is not drawn (a cutscene's hidden HUD, hud.hide). */
  hudHidden: SimSpan[];
  letterboxes: Array<SimSpan & { bars: Exclude<Letterbox, "none"> }>;
  /** The battle clock stands still (a cutscene with clock freeze). */
  clockStops: SimSpan[];
  timeScales: SimTimeScale[];
  effects: SimEffect[];
}

/** An event the scenario fires at a frame (combat and player events the simulator cannot produce). */
export interface ScenarioItem {
  frame: number;
  event: StoryEvent;
}

/** The stage's surfaces: the height a unit let go at (x, fromY, z) lands on, or null when nothing of the stage is
 * under it. */
export interface StageSurface {
  groundUnder(x: number, z: number, fromY: number): number | null;
}

export interface SimulateOptions {
  scenario: ScenarioItem[];
  /** The loaded stage (null: none loaded yet, so units stay at the height they are let go at). */
  surface: StageSurface | null;
  /** The media member's items (a movie's length stops its cutscene's clock). */
  media: Map<string, StoryMediaItem>;
}

/** The battle clock at a frame (frames since GO the clock ran, that frame's own tick included): null before GO. */
export function battleClock(timeline: SimTimeline, frame: number): number | null {
  const go = timeline.goFrame;
  if (go === null || frame < go) return null;
  const stood = timeline.clockStops.reduce((sum, stop) => sum + Math.max(0, Math.min(stop.end, frame + 1) - Math.max(stop.start, go)), 0);
  return frame - go - stood;
}

function spanAt<T extends SimSpan>(list: T[], frame: number): T | null {
  return [...list].reverse().find((entry) => entry.start <= frame && frame < entry.end) ?? null;
}

export function hudHiddenAt(timeline: SimTimeline, frame: number): boolean {
  return spanAt(timeline.hudHidden, frame) !== null;
}

/** The picture or movie on the top layer at a frame. */
export function mediaAt(timeline: SimTimeline, frame: number): SimMedia | null {
  return spanAt(timeline.media, frame);
}

/** The cutscene running at a frame (from its lead-in to its fade back). */
export function cutsceneAt(timeline: SimTimeline, frame: number): SimCutscene | null {
  return timeline.cutscenes.find((run) => run.start <= frame && frame < (run.done ?? timeline.endFrame)) ?? null;
}

/** How far the letterbox bars are in at a frame (0..1; they slide over 20 frames, StoryCutsceneLayer) and which. */
export function letterboxAt(timeline: SimTimeline, frame: number): { level: number; top: boolean; bottom: boolean } {
  const SLIDE = 20;
  let shown = { level: 0, top: false, bottom: false };
  for (const span of timeline.letterboxes) {
    if (frame < span.start) continue;
    const opened = Math.min(1, (Math.min(frame, span.end) - span.start) / SLIDE);
    shown = {
      level: frame < span.end ? opened : Math.max(0, opened - (frame - span.end) / SLIDE),
      top: span.bars === "top" || span.bars === "both",
      bottom: span.bars === "bottom" || span.bars === "both",
    };
  }
  return shown;
}

/** Whether actor.visible hides the unit's model at a frame. */
export function hiddenAt(actor: SimActor, frame: number): boolean {
  return actor.hidden.some((span) => span.start <= frame && frame < span.end);
}

/** Linear sample of an actor's recorded track at a frame: null while it is not on the field. */
export function sampleActor(actor: SimActor, frame: number): SimKeyframe | null {
  const list = actor.keyframes;
  if (!list.length || frame < list[0].frame) return null;
  let lo = 0;
  let hi = list.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (list[mid].frame <= frame) lo = mid;
    else hi = mid - 1;
  }
  const here = list[lo];
  if (here.state === "gone") return null;
  const next = list[lo + 1];
  if (!next || next.frame === here.frame || here.state === "destroyed") return { ...here };
  const t = (frame - here.frame) / (next.frame - here.frame);
  return {
    frame, state: here.state, facing: here.facing,
    pos: [0, 1, 2].map((i) => here.pos[i] + (next.pos[i] - here.pos[i]) * t) as Vec3,
  };
}

/** The director's level of a sound bus at a frame (dB): each step eases linearly from the level at its start
 * (EXVS2-POC StoryDirectorFx Frame). */
export function mixLevel(timeline: SimTimeline, bus: string, frame: number): number {
  let from = 0;
  let to = 0;
  let start = 0;
  let fade = 0;
  const levelAt = (t: number) => (fade > 0 ? from + (to - from) * Math.min(1, (t - start) / fade) : to);
  const steps = timeline.mixes.filter((m) => m.bus === bus && m.start <= frame).sort((a, b) => a.start - b.start);
  for (const step of steps) {
    from = levelAt(step.start);
    to = step.db;
    start = step.start;
    fade = step.fade;
  }
  return levelAt(frame);
}

/** A screen fader at a frame (the battle's own, or the top layer over the HUD): its colour and alpha (0 = clear);
 * each fade eases from the alpha it found. */
export function fadeState(timeline: Pick<SimTimeline, "fades">, frame: number, layer: FadeLayer = "native"): { color: "black" | "white"; alpha: number } {
  let from = 0;
  let to = 0;
  let start = 0;
  let frames = 1;
  let color: "black" | "white" = "black";
  const alphaAt = (t: number) => from + (to - from) * Math.min(1, (t - start) / frames);
  for (const fade of timeline.fades.filter((f) => f.start <= frame && f.layer === layer)) {
    from = alphaAt(fade.start);
    to = fade.alpha;
    start = fade.start;
    frames = Math.max(1, fade.frames);
    if (fade.color) color = fade.color;
  }
  return { color, alpha: alphaAt(frame) };
}

/** The shake offset at a frame (FollowCamera shake_offset: three sines on unrelated rates, fading out linearly). */
export function shakeOffset(timeline: SimTimeline, frame: number): Vec3 {
  const shake = [...timeline.shakes].reverse().find((s) => s.start <= frame && frame < s.end);
  if (!shake) return [0, 0, 0];
  const elapsed = frame - shake.start;
  const strength = shake.amplitude * (1 - elapsed / (shake.end - shake.start));
  const phase = 2 * Math.PI * shake.frequency * (elapsed / 60);
  return [strength * Math.sin(phase), strength * 0.8 * Math.sin(phase * 1.31 + 1.7), strength * Math.sin(phase * 0.87 + 4.1)];
}
