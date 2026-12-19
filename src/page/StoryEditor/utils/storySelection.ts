// Selection ids shared by the hierarchy, the inspector and the viewport. Chapter-local keys are [a-z0-9_], so `:` and
// `#` never occur inside a key:
//   chapter
//   actor:<key>            actor:<key>#alt:<i>         (a spawn alternative)
//   area:<key>
//   path:<key>             path:<key>#point:<i>
//   objective:<key>
//   trigger:<key>
//   action:<trigger>:<i>   action:<trigger>:<i>#<part> (part: to, aimAt, lookAt, at, pos)
//   cutscene:<key>
//   track:<cutscene>:<i>   track:<cutscene>:<i>#<part> (as an action's)

export type SelectionKind = "chapter" | "actor" | "area" | "path" | "objective" | "trigger" | "action" | "cutscene" | "track";
export type ActionPart = "to" | "aimAt" | "lookAt" | "at" | "pos";

export interface ParsedSelection {
  kind: SelectionKind;
  key: string;
  /** action: its index in the trigger's `do`; track: its index in the cutscene's `tracks`. */
  index: number;
  /** A handle inside the item: an alternative / path point index, or an action's place. */
  part: string | null;
  partIndex: number;
}

const KINDS: readonly SelectionKind[] = ["chapter", "actor", "area", "path", "objective", "trigger", "action", "cutscene", "track"];
const INDEXED: ReadonlySet<SelectionKind> = new Set(["action", "track"]);

export const CHAPTER_SELECTION = "chapter";
export const actorId = (key: string) => `actor:${key}`;
export const actorAltId = (key: string, index: number) => `actor:${key}#alt:${index}`;
export const areaId = (key: string) => `area:${key}`;
export const pathId = (key: string) => `path:${key}`;
export const pathPointId = (key: string, index: number) => `path:${key}#point:${index}`;
export const objectiveId = (key: string) => `objective:${key}`;
export const triggerId = (key: string) => `trigger:${key}`;
export const actionId = (trigger: string, index: number) => `action:${trigger}:${index}`;
export const actionPartId = (trigger: string, index: number, part: ActionPart) => `action:${trigger}:${index}#${part}`;
export const cutsceneId = (key: string) => `cutscene:${key}`;
export const trackId = (cutscene: string, index: number) => `track:${cutscene}:${index}`;
export const trackPartId = (cutscene: string, index: number, part: ActionPart) => `track:${cutscene}:${index}#${part}`;

export function parseSelection(id: string): ParsedSelection {
  if (id === CHAPTER_SELECTION) return { kind: "chapter", key: "", index: -1, part: null, partIndex: -1 };
  const [head, partText] = id.split("#", 2) as [string, string | undefined];
  const [kindText, key, indexText] = head.split(":");
  const kind = KINDS.find((candidate) => candidate === kindText);
  if (!kind || !key) throw new Error(`not a selection id: ${id}`);
  const index = INDEXED.has(kind) ? Number(indexText) : -1;
  if (INDEXED.has(kind) && !Number.isInteger(index)) throw new Error(`not an ${kind} selection id: ${id}`);
  let part: string | null = null;
  let partIndex = -1;
  if (partText) {
    const [name, at] = partText.split(":");
    part = name;
    partIndex = at === undefined ? -1 : Number(at);
  }
  return { kind, key, index, part, partIndex };
}

/** The item a handle belongs to (the inspector shows the item). */
export function itemOf(id: string): string {
  return id.split("#", 1)[0];
}
