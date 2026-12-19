// The story director's camera math (EXVS2-POC game/FollowCamera.cpp aim() and StoryStaging AimShot): a shot orbits its
// subject at yaw = facing + azimuth, eye = look + distance * (cos e * sin yaw, sin e, cos e * cos yaw), look = the
// subject + height; `to` eases with smoothstep, `orbit` turns the azimuth, `lookAt` points the view elsewhere,
// `blendFrames` blends from the battle camera, `roll` turns the up vector about the view axis. framingFromEye is the
// inverse "set from view". Ported from the retired HTML editor (tools/story-editor/preview.js, 2026-12-08).
// camera.path (R22) runs its place and framing through its keys on a Catmull-Rom curve (StoryStaging PathFraming).
import type { CameraPathKey, ShotFraming, ShotPlace, StoryAction, StoryChapter, Vec3 } from "../types/storyModel";
import { sampleActor, shakeOffset, type SimCamera, type SimTimeline } from "./simTimeline";

export const DIRECTOR = {
  FPS: 60,
  FOV: 45,
  // A stand-in for the battle's follow camera: behind the player's unit.
  BATTLE_VIEW: { azimuth: 180, distance: 150, height: 30, elevation: 8 },
  // A stand-in for the native READY intro camera (not simulated): a slow orbit over the field.
  INTRO_ORBIT: { radius: 760, height: 380, degreesPerSecond: 6 },
  // camera.shot limits (model_play.rs): distance, height, elevation, fov.
  DISTANCE_MIN: 10,
  DISTANCE_MAX: 3000,
  HEIGHT_MAX: 600,
  ELEVATION_MAX: 80,
  FOV_MIN: 10,
  FOV_MAX: 90,
} as const;

export interface CameraView {
  eye: Vec3;
  target: Vec3;
  fov: number;
  /** Degrees about the view axis (positive turns the picture clockwise). */
  roll: number;
}

export interface ShotSubject {
  pos: Vec3;
  facing: number;
}

interface Framing {
  azimuth: number;
  distance: number;
  height: number;
  elevation: number;
}

const DEG = Math.PI / 180;

export function smoothstep(t: number): number {
  const x = Math.min(1, Math.max(0, t));
  return x * x * (3 - 2 * x);
}

export function aimView(subject: ShotSubject, view: Framing): CameraView {
  const yaw = (subject.facing + view.azimuth) * DEG;
  const elevation = view.elevation * DEG;
  const look: Vec3 = [subject.pos[0], subject.pos[1] + view.height, subject.pos[2]];
  const flat = view.distance * Math.cos(elevation);
  return {
    eye: [look[0] + flat * Math.sin(yaw), look[1] + view.distance * Math.sin(elevation), look[2] + flat * Math.cos(yaw)],
    target: look,
    fov: DIRECTOR.FOV,
    roll: 0,
  };
}

/** The framing whose eye stands at `eye` around `subject`, looking at the subject + `height` (set from view). */
export function framingFromEye(subject: ShotSubject, eye: Vec3, height: number): Framing {
  const clampedHeight = Math.round(Math.max(-DIRECTOR.HEIGHT_MAX, Math.min(DIRECTOR.HEIGHT_MAX, height)));
  const look: Vec3 = [subject.pos[0], subject.pos[1] + clampedHeight, subject.pos[2]];
  const offset: Vec3 = [eye[0] - look[0], eye[1] - look[1], eye[2] - look[2]];
  const length = Math.hypot(offset[0], offset[1], offset[2]);
  if (length === 0) throw new Error("the view stands on the shot's look-at point: move the camera away from it");
  const elevation = Math.asin(offset[1] / length) / DEG;
  const yaw = Math.atan2(offset[0], offset[2]) / DEG;
  return {
    azimuth: Math.round((((yaw - subject.facing + 540) % 360) + 360) % 360 - 180),
    distance: Math.round(Math.max(DIRECTOR.DISTANCE_MIN, Math.min(DIRECTOR.DISTANCE_MAX, length))),
    height: clampedHeight,
    elevation: Math.round(Math.max(-DIRECTOR.ELEVATION_MAX, Math.min(DIRECTOR.ELEVATION_MAX, elevation))),
  };
}

export function mixView(a: CameraView, b: CameraView, t: number): CameraView {
  const lerp = (x: Vec3, y: Vec3): Vec3 => [x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t];
  return { eye: lerp(a.eye, b.eye), target: lerp(a.target, b.target), fov: a.fov + (b.fov - a.fov) * t, roll: a.roll + (b.roll - a.roll) * t };
}

/** The world up vector turned about the view axis (eye -> target) by `degrees` (FollowCamera roll_up, Rodrigues). */
export function rolledUp(eye: Vec3, target: Vec3, degrees: number): Vec3 {
  if (!degrees) return [0, 1, 0];
  const axis: Vec3 = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
  const length = Math.hypot(axis[0], axis[1], axis[2]);
  if (length === 0) return [0, 1, 0];
  const k: Vec3 = [axis[0] / length, axis[1] / length, axis[2] / length];
  const angle = degrees * DEG;
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  const v: Vec3 = [0, 1, 0];
  const dot = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
  const cross: Vec3 = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
  return [0, 1, 2].map((i) => v[i] * c + cross[i] * s + k[i] * dot * (1 - c)) as Vec3;
}

/** Where a place is at a frame: a position, an area's centre, or an actor's simulated position. */
export function placePosition(chapter: StoryChapter, timeline: SimTimeline | null, place: ShotPlace, frame: number): Vec3 | null {
  if (place.pos) return [...place.pos];
  if (place.area) return [...((chapter.areas ?? []).find((area) => area.key === place.area)?.center ?? [0, 0, 0])] as Vec3;
  if (!place.actor || !timeline) return null;
  const actor = timeline.actors.find((a) => a.key === place.actor);
  return actor ? sampleActor(actor, frame)?.pos ?? null : null;
}

function catmullRom(p0: number, p1: number, p2: number, p3: number, t: number): number {
  const t2 = t * t;
  const t3 = t2 * t;
  return 0.5 * (2 * p1 + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (3 * p1 - p0 - 3 * p2 + p3) * t3);
}

/** A camera.path at a frame of its own: the place and the framing between the keys around it. */
export function pathFraming(keys: CameraPathKey[], frame: number): { pos: Vec3; framing: Framing; fov: number | null; roll: number } {
  if (keys.length < 2) throw new Error("camera.path needs two keys or more");
  let k = 0;
  while (k + 2 < keys.length && frame >= keys[k + 1].frame) k += 1;
  const a = keys[k];
  const b = keys[k + 1];
  const before = keys[k > 0 ? k - 1 : k];
  const after = keys[k + 2 < keys.length ? k + 2 : k + 1];
  const t = Math.min(1, Math.max(0, (frame - a.frame) / Math.max(1, b.frame - a.frame)));
  const mix = (read: (key: CameraPathKey) => number) => catmullRom(read(before), read(a), read(b), read(after), t);
  return {
    pos: [mix((key) => key.pos[0]), mix((key) => key.pos[1]), mix((key) => key.pos[2])],
    framing: {
      azimuth: mix((key) => key.azimuth),
      distance: Math.max(DIRECTOR.DISTANCE_MIN, mix((key) => key.distance)),
      height: mix((key) => key.height),
      elevation: mix((key) => key.elevation),
    },
    fov: a.fov !== undefined ? mix((key) => key.fov ?? DIRECTOR.FOV) : null,
    roll: mix((key) => key.roll ?? 0),
  };
}

/** A shot's subject at a frame: its unit (a fixed shot keeps its first frame's place and facing) or its place
 * (`at`, the azimuth counting from the map's +Z axis; a camera.path's place runs through its keys). */
export function shotSubject(chapter: StoryChapter, timeline: SimTimeline, shot: SimCamera, frame: number): ShotSubject | null {
  const action = shot.action;
  if (action.op === "camera.path") return { pos: pathFraming(action.keys ?? [], frame - shot.start).pos, facing: 0 };
  if (action.at) {
    const pos = placePosition(chapter, timeline, action.at, frame);
    return pos ? { pos, facing: 0 } : null;
  }
  const actor = timeline.actors.find((a) => a.key === action.actor);
  const sample = actor ? sampleActor(actor, action.fixed ? shot.start : frame) : null;
  return sample ? { pos: sample.pos, facing: sample.facing } : null;
}

/** The subject a shot has in the edited chapter (no simulation): its actor's spawn, or its place. */
export function authoredSubject(chapter: StoryChapter, action: StoryAction): ShotSubject | null {
  if (action.at) {
    const pos = placePosition(chapter, null, action.at, 0);
    return pos ? { pos, facing: 0 } : null;
  }
  const actor = (chapter.actors ?? []).find((a) => a.key === action.actor);
  return actor ? { pos: [...actor.spawn.pos], facing: actor.spawn.facing } : null;
}

export function shotFraming(action: StoryAction, end: boolean): Framing {
  const base: Framing = {
    azimuth: action.azimuth ?? 0, distance: action.distance ?? DIRECTOR.DISTANCE_MIN,
    height: action.height ?? 0, elevation: action.elevation ?? 0,
  };
  const to: ShotFraming | undefined = action.to;
  return end && to ? { azimuth: to.azimuth, distance: to.distance, height: to.height, elevation: to.elevation } : base;
}

function battleView(timeline: SimTimeline, frame: number): CameraView {
  const player = timeline.actors.find((a) => a.unit === "player");
  const sample = player ? sampleActor(player, frame) : null;
  return sample
    ? aimView({ pos: sample.pos, facing: sample.facing }, DIRECTOR.BATTLE_VIEW)
    : { eye: [0, 400, 800], target: [0, 0, 0], fov: DIRECTOR.FOV, roll: 0 };
}

function introView(frame: number): CameraView {
  const orbit = DIRECTOR.INTRO_ORBIT;
  const angle = (frame / DIRECTOR.FPS) * orbit.degreesPerSecond * DEG;
  return { eye: [Math.sin(angle) * orbit.radius, orbit.height, Math.cos(angle) * orbit.radius], target: [0, 0, 0], fov: DIRECTOR.FOV, roll: 0 };
}

function pathView(chapter: StoryChapter, timeline: SimTimeline, shot: SimCamera, frame: number, battle: CameraView, subject: ShotSubject): DirectorFrame {
  const action = shot.action;
  const path = pathFraming(action.keys ?? [], frame - shot.start);
  const view = aimView(subject, path.framing);
  if (action.lookAt) {
    const point = placePosition(chapter, timeline, action.lookAt, frame);
    if (point) view.target = [point[0], point[1] + path.framing.height, point[2]];
  }
  view.fov = path.fov ?? DIRECTOR.FOV;
  view.roll = path.roll;
  const blend = action.blendFrames ?? 0;
  const weight = blend > 0 ? smoothstep(Math.min((frame - shot.start) / blend, (shot.end - frame) / blend)) : 1;
  return { view: mixView(battle, view, weight), what: `camera.path through ${(action.keys ?? []).length} keys`, shot };
}

export interface DirectorFrame {
  view: CameraView;
  /** What drives the view (for the viewport's note). */
  what: string;
  shot: SimCamera | null;
}

/** The view the director shows at a frame, with the shake on top. */
export function directorView(chapter: StoryChapter, timeline: SimTimeline, frame: number): DirectorFrame {
  const beforeGo = timeline.goFrame === null || frame < timeline.goFrame;
  const phase = timeline.readyFrame === null || frame < timeline.readyFrame ? "intro hold" : "READY";
  const base: DirectorFrame = beforeGo
    ? { view: introView(frame), what: `${phase} (native camera, not simulated)`, shot: null }
    : { view: battleView(timeline, frame), what: "battle camera (stand-in: behind the player)", shot: null };
  const shot = [...timeline.cameras].reverse().find((camera) => camera.start <= frame && frame < camera.end) ?? null;
  const shaken = (frameView: DirectorFrame): DirectorFrame => {
    const offset = shakeOffset(timeline, frame);
    const add = (v: Vec3): Vec3 => [v[0] + offset[0], v[1] + offset[1], v[2] + offset[2]];
    return { ...frameView, view: { ...frameView.view, eye: add(frameView.view.eye), target: add(frameView.view.target) } };
  };
  if (!shot) return shaken(base);
  const subject = shotSubject(chapter, timeline, shot, frame);
  if (!subject) return shaken(base);
  const action = shot.action;
  if (action.op === "camera.path") return shaken(pathView(chapter, timeline, shot, frame, base.view, subject));
  const frames = Math.max(1, action.frames ?? 1);
  const ease = action.to ? smoothstep((frame - shot.start) / frames) : 0;
  const start = shotFraming(action, false);
  const finish = shotFraming(action, true);
  const pick = (field: keyof Framing) => start[field] + (finish[field] - start[field]) * ease;
  const view = aimView(subject, {
    azimuth: pick("azimuth") + (action.orbit ?? 0) * ((frame - shot.start) / DIRECTOR.FPS),
    distance: pick("distance"), height: pick("height"), elevation: pick("elevation"),
  });
  if (action.lookAt) {
    const point = placePosition(chapter, timeline, action.lookAt, frame);
    if (point) view.target = [point[0], point[1] + pick("height"), point[2]];
  }
  const fov = action.fov ?? DIRECTOR.FOV;
  view.fov = fov + (action.to?.fov !== undefined ? (action.to.fov - fov) * ease : 0);
  const roll = action.roll ?? 0;
  view.roll = roll + (action.to?.roll !== undefined ? (action.to.roll - roll) * ease : 0);
  const blend = action.blendFrames ?? 0;
  const weight = blend > 0 ? smoothstep(Math.min((frame - shot.start) / blend, (shot.end - frame) / blend)) : 1;
  const subjectName = action.at ? `place ${action.at.area ?? JSON.stringify(action.at.pos)}` : action.actor;
  const traits = [action.orbit ? "orbit" : "", action.to ? "to" : "", action.lookAt ? "lookAt" : "", action.fixed ? "fixed" : "", view.roll ? "roll" : ""].filter(Boolean).join(" ");
  return shaken({ view: mixView(base.view, view, weight), what: `camera.shot on ${subjectName}${traits ? ` ${traits}` : ""}`, shot });
}
