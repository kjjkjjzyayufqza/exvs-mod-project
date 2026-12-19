// Form schema of the story pack source (`exvs2.story/1`): one field list per JSON shape and the four tagged unions
// (event, condition, goal, action). Ported from the retired HTML editor (tools/story-editor/schema.js, 2026-12-08).
// The forms are built from these lists; the Rust validator (src-tauri/src/story_pack) stays the only authority on
// the rules, so a limit here only bounds an input control.

export const MAX_FRAMES = 216000;
export const TEAMS = ["player", "enemy", "ally"];
export const COMPARE = ["lt", "le", "eq", "ge", "gt"];
// Unit ids 500000000..999999999: assist-only (5xx assists, 7xx mission mobs created as 5xx); 1000000000+: GVS ports.
export const ASSIST_UNIT_MIN = 500000000;
export const ASSIST_UNIT_END = 1000000000;
// sound.mix buses (model.rs SoundBus): bgm / se / voice over the player's own volume, the rest mix groups no game
// code sets (muzzle = every unit's firing sounds, hit = impacts, hitMark = hit marks).
export const SOUND_BUSES = ["bgm", "se", "battleSe", "moveSe", "voice", "muzzle", "hit", "hitMark"];

// R22 cutscenes (src-tauri/src/story_pack/model_cutscene.rs): the cutscene's own clock and the limits of its actions.
export const CUTSCENE_MAX_FRAMES = 36000;
export const CUTSCENE_FADE_MAX_FRAMES = 600;
export const CUTSCENE_OUT_FRAMES_DEFAULT = 30;
export const CAMERA_PATH_MAX_FRAMES = 1800;
export const MEDIA_FADE_MAX_FRAMES = 120;
export const SCENE_EFFECT_PREFIX = "eff_story_fx_";

export type UnionName = "event" | "condition" | "goal" | "action" | "track";
export type FieldType =
  | "int" | "hex" | "str" | "key" | "text" | "bool" | "enum" | "list" | "object" | "union" | "vec3" | "unit"
  | "machine" | "amount" | "occupant" | "place" | "step" | "actor" | "area" | "path" | "objective" | "phase"
  | "speaker" | "line" | "sfx" | "flag" | "timer" | "pool" | "cutscene" | "media" | "effect";

/** One field of a JSON shape: `k` its name (absent for list items), `t` its editor, `opt` optional with `def`. */
export interface FieldSpec {
  k?: string;
  t: FieldType;
  opt?: boolean;
  def?: unknown;
  min?: number;
  max?: number;
  options?: string[];
  fields?: FieldSpec[];
  of?: FieldSpec;
  union?: UnionName;
  kinds?: string[];
  pattern?: string;
  /** A list of trigger actions (the action picker adds items). */
  actions?: boolean;
  /** A list of cutscene tracks (the track picker adds items after the last one). */
  tracks?: boolean;
}

export interface UnionSpec {
  tag: string;
  variants: Record<string, FieldSpec[]>;
}

const frames = (k: string, min = 1, max = MAX_FRAMES): FieldSpec => ({ k, t: "int", min, max });
const permille = (k: string, min = 1, max = 1000): FieldSpec => ({ k, t: "int", min, max });
const ref = (k: string, t: FieldType, extra: Partial<FieldSpec> = {}): FieldSpec => ({ k, t, ...extra });

const FADE_LAYERS = ["native", "top"];
const MEDIA_FITS = ["contain", "cover"];
// One key of a camera.path: a place and the framing around it, as a camera.shot at a place.
const PATH_KEY: FieldSpec[] = [
  frames("frame", 0, CAMERA_PATH_MAX_FRAMES),
  { k: "pos", t: "vec3" },
  { k: "azimuth", t: "int", min: -180, max: 180 },
  { k: "distance", t: "int", min: 10, max: 3000 },
  { k: "height", t: "int", min: -600, max: 600 },
  { k: "elevation", t: "int", min: -80, max: 80 },
  { k: "fov", t: "int", min: 10, max: 90, opt: true, def: 40 },
  { k: "roll", t: "int", min: -45, max: 45, opt: true, def: 0 },
];
// One end of a picture's slow pan: the centre offset (per mille of the screen) and the zoom.
const PAN_POSE: FieldSpec[] = [
  { k: "x", t: "int", min: -500, max: 500 },
  { k: "y", t: "int", min: -500, max: 500 },
  { k: "zoom", t: "int", min: 1000, max: 3000 },
];

export const SCHEMA = {
  stage: [
    { k: "map", t: "hex" },
    { k: "bgm", t: "hex" },
    frames("timeLimitFrames"),
    frames("parFrames"),
    { k: "openingHoldFrames", t: "int", min: 0, max: 600, opt: true, def: 90 },
    { k: "winDelayFrames", t: "int", min: 180, max: 900, opt: true, def: 180 },
    { k: "loseDelayFrames", t: "int", min: 180, max: 900, opt: true, def: 180 },
    { k: "seed", t: "int", min: 0, max: 4294967295 },
    { k: "partner", t: "enum", options: ["none", "cpu"] },
    { k: "machine", t: "machine" },
    { k: "teams", t: "object", fields: [
      { k: "player", t: "object", fields: [{ k: "cost", t: "int", min: 1, max: 100000 }] },
      { k: "enemy", t: "object", fields: [{ k: "cost", t: "int", min: 0, max: 100000 }] },
    ] },
    { k: "partnerLoss", t: "enum", options: ["free", "costs"], opt: true, def: "free" },
    { k: "partnerPullBack", t: "int", min: 1, max: 999, opt: true, def: 300 },
    { k: "maxAttackers", t: "int", min: 1, max: 8, opt: true, def: 2 },
  ],

  loadingScreen: [
    { k: "code", t: "str", pattern: "^[A-DF]-([1-9]|[1-9][0-9])$" },
    { k: "class", t: "enum", options: ["standard", "target", "boss"] },
    { k: "bosses", t: "list", max: 2, of: { t: "object", fields: [ref("actor", "actor"), { k: "pilotName", t: "bool" }] } },
    { k: "enemies", t: "list", max: 3, of: { t: "object", fields: [ref("actor", "actor"), { k: "pilotName", t: "bool" }] } },
  ],

  actor: [
    { k: "key", t: "key" },
    { k: "unit", t: "unit" },
    { k: "team", t: "enum", options: TEAMS },
    { k: "role", t: "enum", options: ["normal", "boss", "protect", "escort"] },
    { k: "deploy", t: "enum", options: ["start", "trigger", "cast"] },
    { k: "aiLevel", t: "int", min: 0, max: 9 },
    { k: "spawn", t: "object", fields: [
      { k: "pos", t: "vec3" },
      { k: "facing", t: "int", min: 0, max: 359 },
      { k: "entry", t: "object", fields: [
        { k: "style", t: "enum", options: ["stand", "run", "flyIn", "hop", "flip"] },
        frames("frames", 1, 600),
      ] },
      { k: "alternatives", t: "list", max: 8, of: { t: "vec3" }, opt: true, def: [] },
      { k: "graceFrames", t: "int", min: 0, max: 600, opt: true, def: 45 },
      { k: "telegraph", t: "bool", opt: true, def: true },
    ] },
    { k: "pilot", t: "object", opt: true, def: { name: "0x00000000", show: true }, fields: [{ k: "name", t: "hex" }, { k: "show", t: "bool" }] },
    { k: "start", t: "object", opt: true, def: {}, fields: [
      { k: "hp", t: "amount", opt: true, def: { permille: 1000 } },
      { k: "exPermille", t: "int", min: 0, max: 1000, opt: true, def: 0 },
      { k: "awaken", t: "enum", options: ["burst", "endless"], opt: true, def: "burst" },
    ] },
    { k: "revive", t: "int", min: 0, max: 99, opt: true, def: 0 },
    { k: "profile", t: "text", opt: true, def: "" },
    { k: "card", t: "object", opt: true, def: { title: "", text: "" }, fields: [{ k: "title", t: "text" }, { k: "text", t: "text" }] },
  ],

  area: [
    { k: "key", t: "key" },
    { k: "shape", t: "enum", options: ["sphere", "cylinder"] },
    { k: "center", t: "vec3" },
    { k: "radius", t: "int", min: 1, max: 3000 },
    { k: "height", t: "int", min: 0, max: 3000, opt: true, def: 0 },
    { k: "marker", t: "enum", options: ["capture", "goal", "hazard", "waypoint"], opt: true, def: "goal" },
  ],

  path: [
    { k: "key", t: "key" },
    { k: "points", t: "list", of: { t: "vec3" } },
  ],

  objective: [
    { k: "key", t: "key" },
    { k: "caption", t: "text" },
    { k: "primary", t: "bool" },
    { k: "goal", t: "union", union: "goal" },
    { k: "failHint", t: "text", opt: true, def: "" },
    { k: "hidden", t: "bool", opt: true, def: false },
  ],

  trigger: [
    { k: "key", t: "key" },
    { k: "once", t: "bool", opt: true, def: true },
    { k: "when", t: "union", union: "event" },
    { k: "if", t: "list", of: { t: "union", union: "condition" }, opt: true, def: [] },
    { k: "do", t: "list", of: { t: "union", union: "action" }, actions: true },
  ],

  phase: [
    { k: "key", t: "key" },
    { k: "objectives", t: "list", of: { t: "objective" } },
    { k: "bgm", t: "hex", opt: true, def: "0x00000000" },
  ],

  variant: [
    { k: "key", t: "enum", options: ["hard", "ex"] },
    { k: "unlock", t: "enum", options: ["clear", "rankS"] },
    { k: "aiLevelDelta", t: "int", min: 0, max: 9, opt: true, def: 1 },
    { k: "timeLimitFrames", t: "int", min: 1, max: MAX_FRAMES, opt: true, def: 10800 },
    { k: "flags", t: "list", of: { t: "flag" }, opt: true, def: [] },
  ],

  stageEdit: [
    { k: "tag", t: "hex" },
    { k: "change", t: "enum", options: ["hide", "show"] },
  ],

  speaker: [
    { k: "key", t: "key" },
    { k: "name", t: "text" },
    { k: "pilot", t: "hex", opt: true, def: "0x00000000" },
  ],

  cutscene: [
    { k: "key", t: "key" },
    { k: "end", t: "enum", options: ["resume", "conclude", "win", "lose"] },
    frames("frames", 1, CUTSCENE_MAX_FRAMES),
    { k: "clock", t: "enum", options: ["freeze", "run"], opt: true, def: "freeze" },
    { k: "hud", t: "enum", options: ["hidden", "shown"], opt: true, def: "hidden" },
    { k: "letterbox", t: "enum", options: ["none", "top", "bottom", "both"], opt: true, def: "both" },
    { k: "skip", t: "enum", options: ["never", "seen", "always"], opt: true, def: "seen" },
    { k: "cast", t: "list", of: { t: "actor" }, opt: true, def: [] },
    { k: "restore", t: "bool", opt: true, def: true },
    { k: "outFrames", t: "int", min: 0, max: CUTSCENE_FADE_MAX_FRAMES, opt: true, def: CUTSCENE_OUT_FRAMES_DEFAULT },
    { k: "tracks", t: "list", of: { t: "union", union: "track" }, tracks: true },
  ],

  voiceLine: [
    { k: "key", t: "key" },
    { k: "kind", t: "enum", options: ["line", "sfx"], opt: true, def: "line" },
    { k: "speaker", t: "speaker", opt: true, def: "" },
    { k: "text", t: "text", opt: true, def: "" },
    frames("frames", 1, 3600),
    { k: "lastWords", t: "bool", opt: true, def: true },
  ],
} satisfies Record<string, FieldSpec[]>;

// Tagged unions: tag field name, then one field list per tag value.
export const UNIONS: Record<UnionName, UnionSpec> = {
  event: { tag: "event", variants: {
    "stage.start": [],
    "battle.intro": [],
    "battle.go": [],
    "time.at": [frames("frames")],
    "time.every": [frames("frames")],
    "timer.done": [ref("timer", "timer")],
    "actor.spawned": [ref("actor", "actor")],
    "actor.perform.finished": [ref("actor", "actor")],
    "actor.hpBelow": [ref("actor", "actor"), permille("permille")],
    "actor.destroyed": [ref("actor", "actor"), ref("by", "actor", { opt: true })],
    "actor.escaped": [ref("actor", "actor")],
    "actor.damaged": [ref("actor", "actor"), permille("permille"), frames("withinFrames")],
    "area.entered": [ref("area", "area"), { k: "who", t: "occupant" }],
    "area.left": [ref("area", "area"), { k: "who", t: "occupant" }],
    "area.held": [ref("area", "area"), { k: "team", t: "enum", options: TEAMS }, frames("frames")],
    "team.countBelow": [{ k: "team", t: "enum", options: TEAMS }, { k: "count", t: "int", min: 1, max: 99 }],
    "flag.set": [ref("flag", "flag")],
    "objective.completed": [ref("objective", "objective")],
    "objective.failed": [ref("objective", "objective")],
    "voice.finished": [ref("line", "line")],
    "phase.begun": [ref("phase", "phase")],
    "pool.empty": [ref("pool", "pool")],
    // R22
    "actor.down": [ref("actor", "actor"), ref("by", "actor", { opt: true })],
    "battle.decided": [{ k: "result", t: "enum", options: ["win", "lose"] }],
    "cutscene.finished": [ref("cutscene", "cutscene")],
    "media.finished": [ref("media", "media")],
  } },

  condition: { tag: "is", variants: {
    all: [{ k: "of", t: "list", of: { t: "union", union: "condition" } }],
    any: [{ k: "of", t: "list", of: { t: "union", union: "condition" } }],
    not: [{ k: "of", t: "union", union: "condition" }],
    flag: [ref("flag", "flag"), { k: "set", t: "bool" }],
    "actor.alive": [ref("actor", "actor"), { k: "alive", t: "bool" }],
    "actor.hp": [ref("actor", "actor"), { k: "cmp", t: "enum", options: COMPARE }, permille("permille", 0)],
    "team.alive": [{ k: "team", t: "enum", options: TEAMS }, { k: "cmp", t: "enum", options: COMPARE }, { k: "count", t: "int", min: 0, max: 99 }],
    time: [{ k: "cmp", t: "enum", options: COMPARE }, frames("frames", 0)],
    "area.contains": [ref("area", "area"), { k: "who", t: "occupant" }],
    "objective.state": [ref("objective", "objective"), { k: "state", t: "enum", options: ["hidden", "active", "completed", "failed"] }],
    "player.unit": [{ k: "unit", t: "int", min: 1, max: 4294967295 }],
    variant: [{ k: "variant", t: "enum", options: ["normal", "hard", "ex"] }],
  } },

  goal: { tag: "type", variants: {
    destroy: [{ k: "actors", t: "list", of: { t: "actor" } }],
    destroyCount: [{ k: "team", t: "enum", options: TEAMS }, { k: "count", t: "int", min: 1, max: 99 }],
    survive: [frames("frames")],
    protect: [{ k: "actors", t: "list", of: { t: "actor" } }],
    escort: [ref("actor", "actor"), ref("area", "area"), { k: "pause", t: "object", opt: true, def: { radius: 300 }, fields: [{ k: "radius", t: "int", min: 1, max: 3000 }] }],
    capture: [ref("area", "area"), { k: "team", t: "enum", options: TEAMS }, frames("frames")],
    boss: [ref("actor", "actor"), { k: "escapeCounts", t: "bool" }],
    reach: [ref("area", "area"), { k: "who", t: "occupant" }],
    pursuit: [ref("actor", "actor")],
    flag: [ref("flag", "flag")],
    timeUnder: [frames("frames")],
    noDamage: [ref("actor", "actor")],
  } },

  action: { tag: "op", variants: {
    "actor.spawn": [ref("actor", "actor")],
    "actor.despawn": [ref("actor", "actor")],
    "actor.setHp": [ref("actor", "actor"), { k: "hp", t: "amount" }],
    "actor.setEx": [ref("actor", "actor"), permille("permille", 0)],
    "actor.addHp": [ref("actor", "actor"), { k: "permille", t: "int", min: -1000, max: 1000 }],
    "actor.addEx": [ref("actor", "actor"), { k: "permille", t: "int", min: -1000, max: 1000 }],
    "actor.awaken": [ref("actor", "actor"), { k: "mode", t: "enum", options: ["burst", "endless"] }],
    "actor.endAwaken": [ref("actor", "actor")],
    "actor.setInvincible": [ref("actor", "actor"), { k: "on", t: "bool" }],
    "actor.retreat": [ref("actor", "actor"), ref("path", "path"), { k: "invincible", t: "bool" }, { k: "despawnAs", t: "enum", options: ["escaped", "removed"] }, { k: "speed", t: "int", min: 30, max: 600, opt: true, def: 360 }],
    "actor.moveTo": [ref("actor", "actor"), ref("path", "path"), { k: "speed", t: "int", min: 30, max: 600, opt: true, def: 360 }],
    "actor.setAi": [ref("actor", "actor"), { k: "mode", t: "enum", options: ["hold", "normal"] }, ref("target", "actor", { opt: true, def: "" })],
    "actor.perform": [ref("actor", "actor"), ref("target", "actor", { opt: true, def: "" }), { k: "aimAt", t: "place", kinds: ["pos", "area"], opt: true, def: { pos: [0, 0, 0] } }, { k: "turnFrames", t: "int", min: 0, max: 120, opt: true, def: 45 }, { k: "inputs", t: "list", max: 32, of: { t: "step" } }],
    "actor.kill": [ref("actor", "actor")],
    "actor.finish": [ref("actor", "actor")],
    "wave.spawn": [{ k: "actors", t: "list", of: { t: "actor" } }],
    "objective.show": [ref("objective", "objective")],
    "objective.complete": [ref("objective", "objective")],
    "objective.fail": [ref("objective", "objective")],
    "flag.set": [ref("flag", "flag")],
    "flag.clear": [ref("flag", "flag")],
    "timer.start": [ref("timer", "timer"), frames("frames")],
    "timer.stop": [ref("timer", "timer")],
    wait: [frames("frames")],
    "bgm.play": [{ k: "bgm", t: "hex" }, { k: "fadeMs", t: "int", min: 0, max: 10000 }],
    "voice.play": [ref("line", "line"), ref("actor", "actor", { opt: true, def: "" }), { k: "priority", t: "enum", options: ["story", "callout", "bark"], opt: true, def: "story" }, { k: "skipOnRetry", t: "bool", opt: true, def: true }],
    "voice.pool": [{ k: "lines", t: "list", of: { t: "line" } }, ref("actor", "actor", { opt: true, def: "" }), { k: "priority", t: "enum", options: ["story", "callout", "bark"], opt: true, def: "story" }],
    "sfx.play": [ref("sfx", "sfx")],
    warning: [{ k: "text", t: "text" }, { k: "bgm", t: "hex", opt: true, def: "0x00000000" }],
    "message.show": [{ k: "text", t: "text" }, { k: "bar", t: "enum", options: ["blue", "red", "green"] }],
    "stage.part": [{ k: "tag", t: "hex" }, { k: "change", t: "enum", options: ["hide", "show"] }],
    "effect.spawn": [ref("actor", "actor"), { k: "row", t: "hex" }, { k: "at", t: "place", kinds: ["pos", "area", "actor"] }],
    "team.setCost": [{ k: "team", t: "enum", options: TEAMS }, { k: "cost", t: "int", min: 0, max: 100000 }],
    "phase.begin": [ref("phase", "phase")],
    "pool.start": [ref("pool", "pool"), { k: "actors", t: "list", of: { t: "actor" } }, { k: "alive", t: "int", min: 1, max: 6 }],
    "pool.stop": [ref("pool", "pool")],
    "hazard.strike": [ref("area", "area"), ref("actor", "actor"), { k: "row", t: "hex" }, frames("warnFrames", 60)],
    "area.mark": [ref("area", "area"), { k: "on", t: "bool" }],
    "battle.win": [],
    "battle.lose": [],
    "battle.countdown": [],
    "battle.start": [],
    "stage.hold": [frames("frames", 1, 600), { k: "featured", t: "list", of: { t: "actor" } }],
    "stage.release": [],
    "camera.shot": [
      ref("actor", "actor", { opt: true, def: "" }),
      { k: "at", t: "place", kinds: ["pos", "area"], opt: true, def: { pos: [0, 0, 0] } },
      { k: "azimuth", t: "int", min: -180, max: 180 },
      { k: "distance", t: "int", min: 10, max: 3000 },
      { k: "height", t: "int", min: -600, max: 600 },
      { k: "elevation", t: "int", min: -80, max: 80 },
      { k: "fov", t: "int", min: 10, max: 90, opt: true, def: 40 },
      { k: "roll", t: "int", min: -45, max: 45, opt: true, def: 8 },
      frames("frames", 1, 600),
      { k: "orbit", t: "int", min: -180, max: 180, opt: true, def: 10 },
      { k: "to", t: "object", opt: true, def: { azimuth: 0, distance: 300, height: 40, elevation: 5 }, fields: [
        { k: "azimuth", t: "int", min: -180, max: 180 },
        { k: "distance", t: "int", min: 10, max: 3000 },
        { k: "height", t: "int", min: -600, max: 600 },
        { k: "elevation", t: "int", min: -80, max: 80 },
        { k: "fov", t: "int", min: 10, max: 90, opt: true, def: 30 },
        { k: "roll", t: "int", min: -45, max: 45, opt: true, def: 0 },
      ] },
      { k: "lookAt", t: "place", kinds: ["actor", "pos", "area"], opt: true, def: { pos: [0, 0, 0] } },
      { k: "blendFrames", t: "int", min: 0, max: 60, opt: true, def: 10 },
      { k: "fixed", t: "bool", opt: true, def: true },
    ],
    "camera.release": [],
    // Director mode (R18).
    "sound.mix": [
      { k: "bus", t: "enum", options: SOUND_BUSES },
      { k: "db", t: "int", min: -90, max: 12 },
      { k: "fadeFrames", t: "int", min: 0, max: 600, opt: true, def: 10 },
      { k: "frames", t: "int", min: 0, max: MAX_FRAMES, opt: true, def: 120 },
    ],
    "sound.reset": [
      { k: "bus", t: "enum", options: SOUND_BUSES, opt: true, def: "bgm" },
      { k: "fadeFrames", t: "int", min: 0, max: 600, opt: true, def: 30 },
    ],
    "camera.shake": [
      { k: "amplitude", t: "int", min: 1, max: 60 },
      frames("frames", 1, 600),
      { k: "frequency", t: "int", min: 2, max: 30, opt: true, def: 12 },
    ],
    "screen.fade": [
      { k: "color", t: "enum", options: ["black", "white"] },
      { k: "alpha", t: "int", min: 1, max: 1000, opt: true, def: 1000 },
      frames("frames", 1, 600),
      { k: "layer", t: "enum", options: FADE_LAYERS, opt: true, def: "top" },
    ],
    "screen.fadeIn": [frames("frames", 1, 600), { k: "layer", t: "enum", options: FADE_LAYERS, opt: true, def: "top" }],
    "caption.show": [{ k: "text", t: "text" }, { k: "speaker", t: "text", opt: true, def: "" }, frames("frames", 1, 600)],
    "actor.place": [ref("actor", "actor"), { k: "pos", t: "vec3" }, { k: "facing", t: "int", min: 0, max: 359 }],
    // Cutscenes and media (R22).
    "cutscene.play": [
      ref("cutscene", "cutscene"),
      { k: "leadIn", t: "object", opt: true, def: { color: "black", fadeFrames: 60 }, fields: [
        { k: "color", t: "enum", options: ["black", "white"] },
        { k: "fadeFrames", t: "int", min: 0, max: CUTSCENE_FADE_MAX_FRAMES },
        { k: "alpha", t: "int", min: 1, max: 1000, opt: true, def: 1000 },
      ] },
    ],
    "hud.hide": [],
    "hud.show": [],
    "actor.visible": [ref("actor", "actor"), { k: "on", t: "bool" }],
    "time.scale": [{ k: "rate", t: "int", min: 100, max: 999 }, frames("frames", 1, 600)],
    "effect.play": [
      ref("effect", "effect"),
      { k: "at", t: "place", kinds: ["pos", "area", "actor"] },
      { k: "scale", t: "int", min: 100, max: 10000, opt: true, def: 1000 },
    ],
    "camera.path": [
      { k: "keys", t: "list", max: 16, of: { t: "object", fields: PATH_KEY } },
      { k: "lookAt", t: "place", kinds: ["actor", "pos", "area"], opt: true, def: { pos: [0, 0, 0] } },
      { k: "blendFrames", t: "int", min: 0, max: 60, opt: true, def: 10 },
    ],
    "media.image": [
      ref("media", "media"),
      frames("frames", 1, CUTSCENE_MAX_FRAMES),
      { k: "fit", t: "enum", options: MEDIA_FITS, opt: true, def: "contain" },
      { k: "fadeFrames", t: "int", min: 0, max: MEDIA_FADE_MAX_FRAMES, opt: true, def: 20 },
      { k: "pan", t: "object", opt: true, def: { from: { x: 0, y: 0, zoom: 1000 }, to: { x: 0, y: 0, zoom: 1150 } }, fields: [
        { k: "from", t: "object", fields: PAN_POSE },
        { k: "to", t: "object", fields: PAN_POSE },
      ] },
    ],
    "media.movie": [
      ref("media", "media"),
      { k: "fit", t: "enum", options: MEDIA_FITS, opt: true, def: "contain" },
      { k: "volume", t: "int", min: 0, max: 1000, opt: true, def: 1000 },
    ],
    "media.clear": [{ k: "fadeFrames", t: "int", min: 0, max: MEDIA_FADE_MAX_FRAMES, opt: true, def: 20 }],
  } },
  track: { tag: "op", variants: {} },
};

// What a cutscene track may run (validate_cutscene.rs track_allowed): the scene's camera, units, lines, sounds,
// effects and media. Rules (objectives, phases, pools, timers, holds, waits, results) stay in triggers.
export const TRACK_OPS = [
  "camera.shot", "camera.release", "camera.path", "camera.shake", "actor.spawn", "actor.despawn", "actor.place",
  "actor.perform", "actor.kill", "actor.finish", "actor.visible", "actor.setInvincible", "actor.setHp", "actor.setAi",
  "effect.spawn",
  "effect.play", "voice.play", "sfx.play", "caption.show", "sound.mix", "sound.reset", "screen.fade", "screen.fadeIn",
  "time.scale", "media.image", "media.movie", "media.clear", "flag.set", "flag.clear", "bgm.play",
] as const;
// A track is its action with the frame it starts on (the cutscene's clock) first.
UNIONS.track.variants = Object.fromEntries(TRACK_OPS.map((op) => {
  const fields = UNIONS.action.variants[op];
  if (!fields) throw new Error(`track op ${op} is not an action`);
  return [op, [frames("frame", 0, CUTSCENE_MAX_FRAMES), ...fields]];
}));
// Ops only a cutscene track runs: the trigger action picker leaves them out.
export const TRACK_ONLY_OPS = new Set(["media.image", "media.movie", "media.clear"]);

// What may run in a `battle.intro` trigger (before GO); actor.perform may run there too after battle.start.
export const INTRO_ACTIONS = new Set([
  "camera.shot", "camera.release", "voice.play", "voice.pool", "sfx.play", "wait", "flag.set", "flag.clear",
  "battle.countdown", "battle.start", "sound.mix", "sound.reset", "camera.shake", "screen.fade", "screen.fadeIn",
  "caption.show", "actor.place", "cutscene.play",
]);
// battle.countdown comes at most this many frames (the waits before it in its intro trigger) after the intro begins.
export const INTRO_COUNTDOWN_MAX_FRAMES = 1800;
export const PERFORM_KEYS = ["forward", "back", "left", "right", "shoot", "melee", "jump", "search"];

// actor.perform move presets: input steps of the CPU buttons (A shoot, B melee, C jump; sub = A+B, special shot =
// A+C, special melee = B+C, burst = A+B+C), each followed by a release long enough for the move to start.
export const MOVE_PRESETS: Record<string, Array<{ keys: string[]; frames: number }>> = {
  "main shot": [{ keys: ["shoot"], frames: 10 }, { keys: [], frames: 30 }],
  "sub shot (A+B)": [{ keys: ["shoot", "melee"], frames: 10 }, { keys: [], frames: 40 }],
  "special shot (A+C)": [{ keys: ["shoot", "jump"], frames: 10 }, { keys: [], frames: 40 }],
  "special melee (B+C)": [{ keys: ["melee", "jump"], frames: 10 }, { keys: [], frames: 50 }],
  "melee, 3 hits": [
    { keys: ["melee"], frames: 8 }, { keys: [], frames: 16 }, { keys: ["melee"], frames: 8 }, { keys: [], frames: 16 },
    { keys: ["melee"], frames: 8 }, { keys: [], frames: 30 },
  ],
  "forward melee": [{ keys: ["forward", "melee"], frames: 8 }, { keys: [], frames: 40 }],
  jump: [{ keys: ["jump"], frames: 20 }, { keys: [], frames: 10 }],
  "burst (A+B+C)": [{ keys: ["shoot", "melee", "jump"], frames: 10 }, { keys: [], frames: 60 }],
  "wait 30": [{ keys: [], frames: 30 }],
};

export function isAssistUnit(unit: unknown): boolean {
  return typeof unit === "number" && unit >= ASSIST_UNIT_MIN && unit < ASSIST_UNIT_END;
}

/** Keys a chapter offers to reference fields (actors, areas, ...), for new values and pickers. */
export interface SchemaContext {
  actors?: string[];
  areas?: string[];
  paths?: string[];
  objectives?: string[];
  phases?: string[];
  lines?: string[];
  sfx?: string[];
  speakers?: string[];
  flags?: string[];
  timers?: string[];
  pools?: string[];
  cutscenes?: string[];
  media?: string[];
}

/** A new value for one field: its default, else the type's empty value. */
export function defaultFor(spec: FieldSpec, ctx?: SchemaContext): unknown {
  if (spec.def !== undefined) return structuredClone(spec.def);
  switch (spec.t) {
    // 0 when the range holds it, else the bound nearest to 0.
    case "int": return Math.min(Math.max(0, spec.min ?? 0), spec.max ?? Infinity);
    case "hex": return "0x00000000";
    case "bool": return false;
    case "enum": return requireOptions(spec)[0];
    case "vec3": return [0, 0, 0];
    case "list": return [];
    case "object": return newObject(requireFields(spec), ctx);
    case "union": {
      const name = requireUnion(spec);
      return newUnionItem(name, Object.keys(UNIONS[name].variants)[0], ctx);
    }
    case "unit": return "player";
    case "machine": return { rule: "free" };
    case "amount": return { permille: 1000 };
    case "occupant": return { team: "player" };
    case "place": return { pos: [0, 0, 0] };
    case "step": return { keys: [], frames: 10 };
    case "actor": return ctx?.actors?.[0] ?? "";
    case "area": return ctx?.areas?.[0] ?? "";
    case "path": return ctx?.paths?.[0] ?? "";
    case "objective": return ctx?.objectives?.[0] ?? "";
    case "cutscene": return ctx?.cutscenes?.[0] ?? "";
    case "media": return ctx?.media?.[0] ?? "";
    case "effect": return `${SCENE_EFFECT_PREFIX}name`;
    case "line": return ctx?.lines?.[0] ?? "";
    case "sfx": return ctx?.sfx?.[0] ?? "";
    case "str": case "key": case "text": case "phase": case "speaker": case "flag": case "timer": case "pool":
      return "";
  }
}

export function newObject(fields: FieldSpec[], ctx?: SchemaContext): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const field of fields) {
    if (!field.opt && field.k) out[field.k] = defaultFor(field, ctx);
  }
  return out;
}

export function newUnionItem(unionName: UnionName, tagValue: string, ctx?: SchemaContext): Record<string, unknown> {
  const union = UNIONS[unionName];
  const fields = union.variants[tagValue];
  if (!fields) throw new Error(`unknown ${unionName} ${union.tag} ${tagValue}`);
  return { [union.tag]: tagValue, ...newObject(fields, ctx) };
}

/** The field list of one union item, from its tag. */
export function unionFields(unionName: UnionName, item: Record<string, unknown>): FieldSpec[] {
  const union = UNIONS[unionName];
  const tag = item[union.tag];
  const fields = typeof tag === "string" ? union.variants[tag] : undefined;
  if (!fields) throw new Error(`unknown ${unionName} ${union.tag} ${JSON.stringify(tag)}`);
  return fields;
}

export function requireFields(spec: FieldSpec): FieldSpec[] {
  if (!spec.fields) throw new Error(`field ${spec.k ?? "(item)"} of type ${spec.t} has no fields`);
  return spec.fields;
}

export function requireOptions(spec: FieldSpec): string[] {
  if (!spec.options?.length) throw new Error(`field ${spec.k ?? "(item)"} of type ${spec.t} has no options`);
  return spec.options;
}

export function requireUnion(spec: FieldSpec): UnionName {
  if (!spec.union) throw new Error(`field ${spec.k ?? "(item)"} of type ${spec.t} names no union`);
  return spec.union;
}

export function requireItem(spec: FieldSpec): FieldSpec {
  if (!spec.of) throw new Error(`list field ${spec.k ?? "(item)"} has no item type`);
  return spec.of;
}
