import { newObject, newUnionItem, SCHEMA, type SchemaContext } from "../schema/storySchema";
import { authoredSubject } from "../sim/directorCamera";
import { entryEnd, landAt } from "../sim/simulate";
import type { StageSurface } from "../sim/simTimeline";
import type { StoryAction, StoryActor, StoryArea, StoryChapter, StoryCutscene, StoryPath, StoryTrack, Vec3 } from "../types/storyModel";
import {
  actionId, actorAltId, actorId, areaId, cutsceneId, objectiveId, parseSelection, pathId, pathPointId, trackId, triggerId,
} from "./storySelection";

// Edits of a chapter draft (inside the store's immer recipe): the value at a location, and create / duplicate /
// delete of the items the hierarchy and the viewport select.

export type Location = Array<string | number>;
type Container = Record<string | number, unknown>;

export function getIn(root: unknown, location: Location): unknown {
  let value: unknown = root;
  for (const step of location) {
    if (value === null || typeof value !== "object") throw new Error(`no value at ${location.join(".")}`);
    value = (value as Container)[step];
  }
  return value;
}

export function setIn(root: unknown, location: Location, value: unknown): void {
  if (!location.length) throw new Error("cannot replace the document root");
  const parent = getIn(root, location.slice(0, -1));
  if (parent === null || typeof parent !== "object") throw new Error(`no container at ${location.slice(0, -1).join(".")}`);
  (parent as Container)[location[location.length - 1]] = value;
}

export function deleteIn(root: unknown, location: Location): void {
  const parent = getIn(root, location.slice(0, -1));
  const last = location[location.length - 1];
  if (Array.isArray(parent) && typeof last === "number") parent.splice(last, 1);
  else delete (parent as Container)[last];
}

/** A key not used yet: `base`, else `base_2`, `base_3`, ... */
export function uniqueKey(base: string, taken: Iterable<string>): string {
  const used = new Set(taken);
  if (!used.has(base)) return base;
  for (let n = 2; ; n++) {
    const candidate = `${base}_${n}`;
    if (!used.has(candidate)) return candidate;
  }
}

const round = (value: number) => Math.round(value);
export const roundVec = (v: Vec3): Vec3 => [round(v[0]), round(v[1]), round(v[2])];

export function newActor(chapter: StoryChapter, ctx: SchemaContext, pos: Vec3): { key: string; actor: Record<string, unknown> } {
  const key = uniqueKey("enemy", (chapter.actors ?? []).map((a) => a.key));
  const actor = newObject(SCHEMA.actor, ctx);
  const template = (chapter.actors ?? []).find((a) => a.team === "enemy" && typeof a.unit === "number");
  actor.key = key;
  actor.team = "enemy";
  actor.deploy = "trigger";
  actor.unit = template?.unit ?? 1001001;
  actor.aiLevel = template?.aiLevel ?? 5;
  actor.spawn = { pos: roundVec(pos), facing: 0, entry: { style: "flyIn", frames: 60 } };
  return { key, actor };
}

export function createActor(chapter: StoryChapter, ctx: SchemaContext, pos: Vec3): string {
  const { key, actor } = newActor(chapter, ctx, pos);
  chapter.actors.push(actor as unknown as StoryChapter["actors"][number]);
  return actorId(key);
}

export function createArea(chapter: StoryChapter, pos: Vec3): string {
  const key = uniqueKey("area", (chapter.areas ?? []).map((a) => a.key));
  chapter.areas = [...(chapter.areas ?? []), { key, shape: "cylinder", center: roundVec(pos), radius: 100, height: 300 }];
  return areaId(key);
}

export function createPath(chapter: StoryChapter, pos: Vec3): string {
  const key = uniqueKey("path", (chapter.paths ?? []).map((p) => p.key));
  const start = roundVec(pos);
  chapter.paths = [...(chapter.paths ?? []), { key, points: [start, [start[0], start[1], start[2] - 100]] }];
  return pathId(key);
}

export function createObjective(chapter: StoryChapter, ctx: SchemaContext): string {
  const key = uniqueKey("objective", chapter.objectives.map((o) => o.key));
  const objective = newObject(SCHEMA.objective, ctx);
  objective.key = key;
  chapter.objectives.push(objective as unknown as StoryChapter["objectives"][number]);
  return objectiveId(key);
}

export function createTrigger(chapter: StoryChapter): string {
  const key = uniqueKey("trigger", chapter.triggers.map((t) => t.key));
  chapter.triggers.push({ key, when: { event: "battle.go" }, do: [{ op: "wait", frames: 60 }] });
  return triggerId(key);
}

/** Inserts an action after `afterIndex` (-1: at the end) of a trigger; returns its selection id. */
export function insertAction(chapter: StoryChapter, triggerKey: string, afterIndex: number, action: StoryAction): string {
  const trigger = chapter.triggers.find((t) => t.key === triggerKey);
  if (!trigger) throw new Error(`unknown trigger ${triggerKey}`);
  const index = afterIndex < 0 ? trigger.do.length : afterIndex + 1;
  trigger.do.splice(index, 0, action);
  return actionId(triggerKey, index);
}

export function createCutscene(chapter: StoryChapter): string {
  const key = uniqueKey("cutscene", (chapter.cutscenes ?? []).map((c) => c.key));
  const cutscene: StoryCutscene = {
    key, end: "resume", letterbox: "both", frames: 300,
    tracks: [{ frame: 0, op: "screen.fadeIn", frames: 20, layer: "top" }],
  };
  chapter.cutscenes = [...(chapter.cutscenes ?? []), cutscene];
  return cutsceneId(key);
}

/** Inserts a track after `afterIndex` (-1: at the end) of a cutscene; returns its selection id. */
export function insertTrack(chapter: StoryChapter, cutsceneKey: string, afterIndex: number, track: StoryTrack): string {
  const cutscene = (chapter.cutscenes ?? []).find((c) => c.key === cutsceneKey);
  if (!cutscene) throw new Error(`unknown cutscene ${cutsceneKey}`);
  const index = afterIndex < 0 ? cutscene.tracks.length : afterIndex + 1;
  cutscene.tracks.splice(index, 0, track);
  return trackId(cutsceneKey, index);
}

export function newAction(op: string, ctx: SchemaContext): StoryAction {
  return newUnionItem("action", op, ctx) as unknown as StoryAction;
}

function keyed<T extends { key: string }>(list: T[] | undefined, key: string, what: string): number {
  const index = (list ?? []).findIndex((item) => item.key === key);
  if (index < 0) throw new Error(`unknown ${what} ${key}`);
  return index;
}

/** Removes the selected item; returns the selection to show afterwards. */
export function deleteSelection(chapter: StoryChapter, id: string): string | null {
  const sel = parseSelection(id);
  switch (sel.kind) {
    case "chapter": return id;
    case "actor": {
      const index = keyed(chapter.actors, sel.key, "actor");
      if (sel.part === "alt") {
        chapter.actors[index].spawn.alternatives?.splice(sel.partIndex, 1);
        return actorId(sel.key);
      }
      chapter.actors.splice(index, 1);
      return null;
    }
    case "area": chapter.areas?.splice(keyed(chapter.areas, sel.key, "area"), 1); return null;
    case "path": {
      const index = keyed(chapter.paths, sel.key, "path");
      const path = chapter.paths?.[index];
      if (path && sel.part === "point") {
        if (path.points.length <= 1) throw new Error(`path ${sel.key} keeps at least one point`);
        path.points.splice(sel.partIndex, 1);
        return pathId(sel.key);
      }
      chapter.paths?.splice(index, 1);
      return null;
    }
    case "objective": chapter.objectives.splice(keyed(chapter.objectives, sel.key, "objective"), 1); return null;
    case "trigger": chapter.triggers.splice(keyed(chapter.triggers, sel.key, "trigger"), 1); return null;
    case "action": {
      const trigger = chapter.triggers[keyed(chapter.triggers, sel.key, "trigger")];
      trigger.do.splice(sel.index, 1);
      return triggerId(sel.key);
    }
    case "cutscene": chapter.cutscenes?.splice(keyed(chapter.cutscenes, sel.key, "cutscene"), 1); return null;
    case "track": {
      const cutscene = (chapter.cutscenes ?? [])[keyed(chapter.cutscenes, sel.key, "cutscene")];
      cutscene.tracks.splice(sel.index, 1);
      return cutsceneId(sel.key);
    }
  }
}

/** Copies the selected item next to it (a new key where the item has one); returns the copy's selection. */
export function duplicateSelection(chapter: StoryChapter, id: string): string | null {
  const sel = parseSelection(id);
  const copyKeyed = <T extends { key: string }>(list: T[], key: string, what: string): string => {
    const index = keyed(list, key, what);
    const copy = structuredClone(list[index]);
    copy.key = uniqueKey(key, list.map((item) => item.key));
    list.splice(index + 1, 0, copy);
    return copy.key;
  };
  switch (sel.kind) {
    case "chapter": return null;
    case "actor": {
      const actor = chapter.actors[keyed(chapter.actors, sel.key, "actor")];
      if (sel.part === "alt") {
        const alternatives = actor.spawn.alternatives ?? [];
        alternatives.splice(sel.partIndex + 1, 0, [...alternatives[sel.partIndex]] as Vec3);
        return actorAltId(sel.key, sel.partIndex + 1);
      }
      return actorId(copyKeyed(chapter.actors, sel.key, "actor"));
    }
    case "area": return areaId(copyKeyed(chapter.areas ?? [], sel.key, "area"));
    case "path": {
      const path = (chapter.paths ?? [])[keyed(chapter.paths, sel.key, "path")];
      if (sel.part === "point") {
        path.points.splice(sel.partIndex + 1, 0, [...path.points[sel.partIndex]] as Vec3);
        return pathPointId(sel.key, sel.partIndex + 1);
      }
      return pathId(copyKeyed(chapter.paths ?? [], sel.key, "path"));
    }
    case "objective": return objectiveId(copyKeyed(chapter.objectives, sel.key, "objective"));
    case "trigger": return triggerId(copyKeyed(chapter.triggers, sel.key, "trigger"));
    case "action": {
      const trigger = chapter.triggers[keyed(chapter.triggers, sel.key, "trigger")];
      trigger.do.splice(sel.index + 1, 0, structuredClone(trigger.do[sel.index]));
      return actionId(sel.key, sel.index + 1);
    }
    case "cutscene": return cutsceneId(copyKeyed(chapter.cutscenes ?? [], sel.key, "cutscene"));
    case "track": {
      const cutscene = (chapter.cutscenes ?? [])[keyed(chapter.cutscenes, sel.key, "cutscene")];
      cutscene.tracks.splice(sel.index + 1, 0, structuredClone(cutscene.tracks[sel.index]));
      return trackId(sel.key, sel.index + 1);
    }
  }
}

/** The JSON location (inside the chapter file) of the item a selection names. */
export function selectionLocation(chapter: StoryChapter, id: string): Location {
  const sel = parseSelection(id);
  switch (sel.kind) {
    case "chapter": return [];
    case "actor": return ["actors", keyed(chapter.actors, sel.key, "actor")];
    case "area": return ["areas", keyed(chapter.areas, sel.key, "area")];
    case "path": return ["paths", keyed(chapter.paths, sel.key, "path")];
    case "objective": return ["objectives", keyed(chapter.objectives, sel.key, "objective")];
    case "trigger": return ["triggers", keyed(chapter.triggers, sel.key, "trigger")];
    case "action": return ["triggers", keyed(chapter.triggers, sel.key, "trigger"), "do", sel.index];
    case "cutscene": return ["cutscenes", keyed(chapter.cutscenes, sel.key, "cutscene")];
    case "track": return ["cutscenes", keyed(chapter.cutscenes, sel.key, "cutscene"), "tracks", sel.index];
  }
}

/** Whether a selection still names an item of the chapter (after an undo, a rename, a delete). */
export function selectionExists(chapter: StoryChapter, id: string): boolean {
  try {
    const sel = parseSelection(id);
    if (sel.kind === "chapter") return true;
    const value = getIn(chapter, selectionLocation(chapter, id));
    return value !== undefined;
  } catch {
    return false;
  }
}

/** The point the scene camera frames for a selection (F): where the selected thing stands; null for items with no
 * place (the chapter, objectives, triggers, actions that place nothing). */
export function selectionAnchor(chapter: StoryChapter, id: string): Vec3 | null {
  const sel = parseSelection(id);
  if (sel.kind === "chapter" || sel.kind === "objective" || sel.kind === "trigger" || sel.kind === "cutscene") return null;
  const value = getIn(chapter, selectionLocation(chapter, id));
  switch (sel.kind) {
    case "actor": {
      const actor = value as StoryActor;
      return sel.part === "alt" ? actor.spawn.alternatives?.[sel.partIndex] ?? null : actor.spawn.pos;
    }
    case "area":
      return (value as StoryArea).center;
    case "path": {
      const path = value as StoryPath;
      return path.points[sel.part === "point" ? sel.partIndex : 0] ?? null;
    }
    case "action":
    case "track": {
      const action = value as StoryAction;
      if (sel.part === "aimAt" || sel.part === "lookAt" || sel.part === "at") return action[sel.part]?.pos ?? null;
      if (sel.part === "pos") return action.pos ?? null;
      return authoredSubject(chapter, action)?.pos ?? null;
    }
  }
}

/** Where a selection shows in the scene: a unit (or a spawn alternative) where it lands on the stage, anything else at
 * its anchor; null for items with no place. */
export function selectionScenePoint(chapter: StoryChapter, id: string, surface: StageSurface | null): Vec3 | null {
  const anchor = selectionAnchor(chapter, id);
  if (!anchor || parseSelection(id).kind !== "actor") return anchor;
  const actor = getIn(chapter, selectionLocation(chapter, id)) as StoryActor;
  return landAt(surface, entryEnd(actor, anchor));
}
