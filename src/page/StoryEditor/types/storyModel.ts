// Story pack source shapes (`exvs2.story/1`), mirroring src-tauri/src/story_pack/model.rs and model_play.rs
// (camelCase JSON). The Rust validator is the authority on every rule; these types only give the editor typed
// access. Format: docs/story-mode/story-pack-format.md.

export type Vec3 = [number, number, number];
export type HexText = string; // "0x" + 8 hex digits
export type Team = "player" | "enemy" | "ally";
export type UnitRef = "player" | "partner" | number;

export interface StoryStage {
  map: HexText;
  bgm: HexText;
  timeLimitFrames: number;
  parFrames: number;
  openingHoldFrames?: number;
  winDelayFrames?: number;
  /** A lost battle waits this long before its result (a `battle.decided` lose trigger implies 180). */
  loseDelayFrames?: number;
  seed: number;
  partner: "none" | "cpu";
  machine: { rule: "free" } | { rule: "fixed"; unit: number };
  teams: { player: { cost: number }; enemy: { cost: number } };
  partnerLoss?: "free" | "costs";
  partnerPullBack?: number;
  maxAttackers?: number;
}

export interface SpawnEntry {
  style: "stand" | "run" | "flyIn" | "hop" | "flip";
  frames: number;
}

export interface ActorSpawn {
  pos: Vec3;
  facing: number;
  entry: SpawnEntry;
  alternatives?: Vec3[];
  graceFrames?: number;
  telegraph?: boolean;
}

export interface StoryActor {
  key: string;
  unit: UnitRef;
  team: Team;
  pilot?: { name: HexText; show: boolean };
  role: "normal" | "boss" | "protect" | "escort";
  /** `cast`: stands only inside the cutscenes that cast it (never counted, removed when the cutscene ends). */
  deploy: "start" | "trigger" | "cast";
  aiLevel: number;
  spawn: ActorSpawn;
  start?: { hp?: { permille: number } | { value: number }; exPermille?: number; awaken?: "burst" | "endless" };
  revive?: number;
  profile?: string;
  card?: { title: string; text: string };
}

export interface StoryArea {
  key: string;
  shape: "sphere" | "cylinder";
  center: Vec3;
  radius: number;
  height?: number;
  marker?: "capture" | "goal" | "hazard" | "waypoint";
}

export interface StoryPath {
  key: string;
  points: Vec3[];
}

export type Occupant = { actor: string } | { team: Team };

/** A place of `lookAt` / `aimAt` / `at`: exactly one of an actor, a position or an area's centre. */
export interface ShotPlace {
  actor?: string;
  pos?: Vec3;
  area?: string;
}

export interface ShotFraming {
  azimuth: number;
  distance: number;
  height: number;
  elevation: number;
  fov?: number;
  roll?: number;
}

export interface PerformStep {
  keys: string[];
  frames: number;
}

export interface StoryGoal {
  type: string;
  actors?: string[];
  actor?: string;
  team?: Team;
  count?: number;
  frames?: number;
  area?: string;
  flag?: string;
  who?: Occupant;
  escapeCounts?: boolean;
  pause?: { radius: number };
}

export interface StoryObjective {
  key: string;
  caption: string;
  primary: boolean;
  goal: StoryGoal;
  failHint?: string;
  hidden?: boolean;
}

/** A trigger event (tag `event`); the fields present depend on the event. */
export interface StoryEvent {
  event: string;
  frames?: number;
  timer?: string;
  actor?: string;
  permille?: number;
  withinFrames?: number;
  area?: string;
  who?: Occupant;
  team?: Team;
  count?: number;
  flag?: string;
  objective?: string;
  line?: string;
  phase?: string;
  pool?: string;
  // R22
  /** actor.down / actor.destroyed: the actor that dealt the down (its last attacker). */
  by?: string;
  result?: BattleResult;
  cutscene?: string;
  media?: string;
}

/** An extended-victory CPU cue. This event is never a manually supplied scenario hit. */
export interface ActorPerformFinishedEvent extends StoryEvent {
  event: "actor.perform.finished";
  actor: string;
}

/** A trigger condition (tag `is`). */
export interface StoryCondition {
  is: string;
  of?: StoryCondition[] | StoryCondition;
  flag?: string;
  set?: boolean;
  actor?: string;
  alive?: boolean;
  cmp?: "lt" | "le" | "eq" | "ge" | "gt";
  permille?: number;
  team?: Team;
  count?: number;
  frames?: number;
  area?: string;
  who?: Occupant;
  objective?: string;
  state?: string;
  unit?: number;
  variant?: "normal" | "hard" | "ex";
}

/** A trigger action (tag `op`, about 55 kinds); the fields present depend on the op (format doc section 4). */
export interface StoryAction {
  op: string;
  actor?: string;
  actors?: string[];
  target?: string;
  frames?: number;
  line?: string;
  lines?: string[];
  priority?: "story" | "callout" | "bark";
  skipOnRetry?: boolean;
  sfx?: string;
  text?: string;
  speaker?: string;
  bar?: "blue" | "red" | "green";
  objective?: string;
  flag?: string;
  timer?: string;
  phase?: string;
  pool?: string;
  alive?: number;
  path?: string;
  speed?: number;
  invincible?: boolean;
  despawnAs?: "escaped" | "removed";
  mode?: string;
  on?: boolean;
  permille?: number;
  hp?: { permille: number } | { value: number };
  bgm?: HexText;
  fadeMs?: number;
  tag?: HexText;
  change?: "hide" | "show";
  row?: HexText;
  area?: string;
  warnFrames?: number;
  team?: Team;
  cost?: number;
  // camera.shot
  at?: ShotPlace;
  azimuth?: number;
  distance?: number;
  height?: number;
  elevation?: number;
  fov?: number;
  roll?: number;
  orbit?: number;
  to?: ShotFraming;
  lookAt?: ShotPlace;
  blendFrames?: number;
  fixed?: boolean;
  // actor.perform
  aimAt?: ShotPlace;
  turnFrames?: number;
  inputs?: PerformStep[];
  featured?: string[];
  // director mode
  bus?: string;
  db?: number;
  fadeFrames?: number;
  amplitude?: number;
  frequency?: number;
  color?: "black" | "white";
  alpha?: number;
  pos?: Vec3;
  facing?: number;
  // R22: cutscenes and media (format section 4.7)
  cutscene?: string;
  leadIn?: LeadIn;
  layer?: FadeLayer;
  rate?: number;
  effect?: string;
  scale?: number;
  keys?: CameraPathKey[];
  media?: string;
  fit?: MediaFit;
  pan?: ImagePan;
  volume?: number;
}

export type BattleResult = "win" | "lose";
export type Letterbox = "none" | "top" | "bottom" | "both";
export type FadeLayer = "native" | "top";
export type MediaFit = "contain" | "cover";
export type MediaKind = "image" | "movie";

/** `cutscene.play` lead-in: the top layer fades to `color` (per mille `alpha`) over `fadeFrames`. */
export interface LeadIn {
  color: "black" | "white";
  fadeFrames: number;
  alpha?: number;
}

export interface CameraPathKey {
  frame: number;
  pos: Vec3;
  azimuth: number;
  distance: number;
  height: number;
  elevation: number;
  fov?: number;
  roll?: number;
}

export interface PanPose {
  x: number;
  y: number;
  zoom: number;
}

export interface ImagePan {
  from: PanPose;
  to: PanPose;
}

/** One timed action of a cutscene: the action's own fields and its frame on the cutscene's clock. */
export type StoryTrack = StoryAction & { frame: number };

export interface StoryCutscene {
  key: string;
  clock?: "freeze" | "run";
  hud?: "hidden" | "shown";
  /** The 2.35:1 bars on the top layer (default none). */
  letterbox?: Letterbox;
  skip?: "never" | "seen" | "always";
  cast?: string[];
  end: "resume" | "conclude" | "win" | "lose";
  restore?: boolean;
  outFrames?: number;
  frames: number;
  tracks: StoryTrack[];
}

export interface StoryTrigger {
  key: string;
  once?: boolean;
  when: StoryEvent;
  if?: StoryCondition[];
  do: StoryAction[];
}

export interface StoryChapter {
  format: string;
  kind: "chapter";
  key: string;
  id?: string;
  path?: string;
  title: string;
  briefing: string;
  scene: string;
  hook: string;
  tempo: string;
  epilogue?: string;
  stage: StoryStage;
  loadingScreen: unknown;
  actors: StoryActor[];
  areas?: StoryArea[];
  paths?: StoryPath[];
  objectives: StoryObjective[];
  triggers: StoryTrigger[];
  stageEdits?: Array<{ tag: HexText; change: "hide" | "show" }>;
  phases?: Array<{ key: string; objectives: string[]; bgm?: HexText }>;
  variants?: unknown[];
  cutscenes?: StoryCutscene[];
}

export interface StorySeries {
  format: string;
  kind: "series";
  key: string;
  order: number;
  title: string;
  /** series_list entry id whose machine select logo the STORY series card shows. */
  obSeries?: number;
  stories: string[];
}

export interface StoryStory {
  format: string;
  kind: "story";
  key: string;
  title: string;
  synopsis: string;
  chapters: string[];
}

export interface StoryTextTable {
  format: string;
  kind: "text";
  key: string;
  strings: Record<string, string>;
}

export interface VoiceSpeaker {
  key: string;
  name: string;
  pilot?: HexText;
}

export interface VoiceLine {
  key: string;
  kind?: "line" | "sfx";
  speaker?: string;
  text?: string;
  frames: number;
  lastWords?: boolean;
}

export interface StoryVoiceBank {
  format: string;
  kind: "voice";
  key: string;
  audio: string;
  speakers: VoiceSpeaker[];
  lines: VoiceLine[];
}

/** A picture or movie of the media member: the file under the game's story media folder (one for every language, or
 * one per pack language) and the file's own facts. */
export interface StoryMediaItem {
  key: string;
  kind: MediaKind;
  file: string | Record<string, string>;
  width: number;
  height: number;
  /** A movie's length in battle frames (60 a second); 0 for a picture. */
  frames?: number;
  audio?: boolean;
}

export interface StoryMediaBank {
  format: string;
  kind: "media";
  key: string;
  items: StoryMediaItem[];
}

/** `story.json`: the pack's key and its languages. */
export interface StoryPackManifest {
  format: string;
  kind: "pack";
  key: string;
  languages: string[];
}
