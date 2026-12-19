import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  Box, Camera, ChevronDown, ChevronRight, Circle, Clapperboard, Copy, Crosshair, Flag, Map as MapIcon, Plus, Route, Settings2, Trash2, User, Zap,
} from "lucide-react";
import { toast } from "sonner";
import {
  ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useStoryEditorStore } from "../store/storyEditorStore";
import { authoredSubject, framingFromEye } from "../sim/directorCamera";
import type { StoryAction, StoryChapter, Vec3 } from "../types/storyModel";
import { chapterContext, languagesOf, problemsOf, textPath, type StoryFiles } from "../utils/storyDocument";
import {
  createActor, createArea, createCutscene, createObjective, createPath, createTrigger, deleteSelection, duplicateSelection, insertAction,
  insertTrack, roundVec,
} from "../utils/storyEditing";
import {
  actionId, actorAltId, actorId, areaId, CHAPTER_SELECTION, cutsceneId, itemOf, objectiveId, parseSelection, pathId, pathPointId,
  trackId, triggerId,
} from "../utils/storySelection";
import { storyViewport } from "../utils/viewportBridge";
import { actionLabel } from "../utils/actionLabel";

// The chapter as a tree: every actor (with its spawn alternatives), area, path (with its points), objective, trigger
// (with its actions), cutscene (with its tracks) and camera shot. A row selects its item; the group headers add items at the scene camera's
// look-at point; the context menu duplicates, deletes or frames an item.

type Row = {
  id: string;
  label: string;
  detail?: string;
  icon: ReactNode;
  tone?: string;
  depth: number;
  /** The row has a place in the scene (double click or the menu frames it). */
  focusable?: boolean;
};

const TEAM_TONE: Record<string, string> = { player: "se-tone-player", enemy: "se-tone-enemy", ally: "se-tone-ally" };

function editChapter(path: string, change: (draft: StoryChapter) => string | null) {
  let next: string | null = null;
  useStoryEditorStore.getState().edit<StoryChapter>(path, null, (draft) => { next = change(draft as StoryChapter); });
  useStoryEditorStore.getState().select(next);
}

function lookPoint(): Vec3 {
  return roundVec(storyViewport().view().target);
}

/** A camera shot framed from the scene camera: on the selected actor, else on the look-at point (`at`). */
function newShot(chapter: StoryChapter, selection: string | null): StoryAction {
  const view = storyViewport().view();
  const actorKey = selection && parseSelection(itemOf(selection)).kind === "actor" ? parseSelection(itemOf(selection)).key : null;
  const action: StoryAction = actorKey ? { op: "camera.shot", actor: actorKey } : { op: "camera.shot", at: { pos: roundVec(view.target) } };
  const subject = authoredSubject(chapter, { ...action, azimuth: 0, distance: 10, height: 0, elevation: 0 });
  if (!subject) throw new Error("the shot has no subject");
  const framing = framingFromEye(subject, view.eye, actorKey ? 12 : 0);
  return { ...action, ...framing, frames: 120 };
}

export function StoryHierarchy() {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const path = useStoryEditorStore((s) => s.chapterPath);
  const selection = useStoryEditorStore((s) => s.selection);
  const problems = useStoryEditorStore((s) => s.problems);
  const [open, setOpen] = useState<Set<string>>(() => new Set(["actors", "areas", "paths", "triggers", "cutscenes", "shots"]));
  if (!path || !files[path]) return <div className="se-empty-pane">{t("hierarchy.noChapter")}</div>;
  const chapter = files[path].data as StoryChapter;
  const ctx = chapterContext(files, chapter);
  const chapterProblems = problemsOf(problems, chapter);
  const problemCount = (key: string) => chapterProblems.filter((problem) => problem.at.includes(` ${key} `) || problem.at.endsWith(` ${key}`)).length;
  const toggle = (group: string) => setOpen((current) => {
    const next = new Set(current);
    if (next.has(group)) next.delete(group);
    else next.add(group);
    return next;
  });

  const create = (group: string) => {
    try {
      switch (group) {
        case "actors": editChapter(path, (draft) => createActor(draft, ctx, lookPoint())); break;
        case "areas": editChapter(path, (draft) => createArea(draft, lookPoint())); break;
        case "paths": editChapter(path, (draft) => createPath(draft, lookPoint())); break;
        case "objectives": editChapter(path, (draft) => createObjective(draft, ctx)); break;
        case "triggers": editChapter(path, (draft) => createTrigger(draft)); break;
        case "cutscenes": editChapter(path, (draft) => createCutscene(draft)); break;
        case "shots": {
          const current = selection ? parseSelection(itemOf(selection)) : null;
          // With a cutscene or one of its tracks selected, the shot becomes a track after it, on the same frame.
          if (current?.kind === "cutscene" || current?.kind === "track") {
            const cutscene = (chapter.cutscenes ?? []).find((entry) => entry.key === current.key);
            if (!cutscene) throw new Error(`unknown cutscene ${current.key}`);
            const after = current.kind === "track" ? current.index : cutscene.tracks.length - 1;
            const frame = cutscene.tracks[after]?.frame ?? 0;
            const shot = newShot(chapter, selection);
            editChapter(path, (draft) => insertTrack(draft, current.key, after, { ...shot, frame }));
            break;
          }
          const triggerKey = current?.kind === "action" || current?.kind === "trigger" ? current.key : chapter.triggers[0]?.key;
          if (!triggerKey) throw new Error(t("hierarchy.needTrigger"));
          const after = current?.kind === "action" ? current.index : -1;
          const shot = newShot(chapter, selection);
          editChapter(path, (draft) => insertAction(draft, triggerKey, after, shot));
          break;
        }
        default: throw new Error(`unknown group ${group}`);
      }
    } catch (error: unknown) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };

  const groups: Array<{ key: string; title: string; icon: ReactNode; rows: Row[] }> = [
    {
      key: "actors", title: t("hierarchy.actors"), icon: <User />,
      rows: chapter.actors.flatMap((actor) => [
        {
          id: actorId(actor.key), label: actor.key, detail: `${actor.unit} · ${actor.deploy}`, icon: <User />,
          tone: TEAM_TONE[actor.team], depth: 1, focusable: true,
        },
        ...(actor.spawn.alternatives ?? []).map((_, index) => ({
          id: actorAltId(actor.key, index), label: t("hierarchy.alternative", { index: index + 1 }), icon: <Circle />,
          tone: TEAM_TONE[actor.team], depth: 2, focusable: true,
        })),
      ]),
    },
    {
      key: "areas", title: t("hierarchy.areas"), icon: <MapIcon />,
      rows: (chapter.areas ?? []).map((area) => ({ id: areaId(area.key), label: area.key, detail: `${area.shape} r${area.radius}`, icon: <MapIcon />, tone: "se-tone-area", depth: 1, focusable: true })),
    },
    {
      key: "paths", title: t("hierarchy.paths"), icon: <Route />,
      rows: (chapter.paths ?? []).flatMap((route) => [
        { id: pathId(route.key), label: route.key, detail: t("hierarchy.points", { count: route.points.length }), icon: <Route />, tone: "se-tone-path", depth: 1, focusable: true },
        ...route.points.map((point, index) => ({ id: pathPointId(route.key, index), label: `${index}`, detail: point.join(", "), icon: <Box />, tone: "se-tone-path", depth: 2, focusable: true })),
      ]),
    },
    {
      key: "objectives", title: t("hierarchy.objectives"), icon: <Flag />,
      rows: chapter.objectives.map((objective) => ({
        id: objectiveId(objective.key), label: objective.key, detail: `${objective.primary ? t("hierarchy.primary") : t("hierarchy.secondary")} · ${objective.goal.type}`, icon: <Flag />, depth: 1,
      })),
    },
    {
      key: "triggers", title: t("hierarchy.triggers"), icon: <Zap />,
      rows: chapter.triggers.flatMap((trigger) => [
        { id: triggerId(trigger.key), label: trigger.key, detail: trigger.when.event, icon: <Zap />, depth: 1 },
        ...(open.has(`trigger:${trigger.key}`)
          ? trigger.do.map((action, index) => ({
            id: actionId(trigger.key, index), label: actionLabel(action), icon: action.op === "camera.shot" ? <Camera /> : <Circle />,
            tone: action.op === "camera.shot" ? "se-tone-camera" : undefined, depth: 2,
          }))
          : []),
      ]),
    },
    {
      key: "cutscenes", title: t("hierarchy.cutscenes"), icon: <Clapperboard />,
      rows: (chapter.cutscenes ?? []).flatMap((cutscene) => [
        { id: cutsceneId(cutscene.key), label: cutscene.key, detail: `${cutscene.end} · ${cutscene.frames}f`, icon: <Clapperboard />, tone: "se-tone-cutscene", depth: 1 },
        ...(open.has(cutsceneId(cutscene.key))
          ? cutscene.tracks.map((track, index) => ({
            id: trackId(cutscene.key, index), label: `${track.frame} ${actionLabel(track)}`, icon: track.op.startsWith("camera.") ? <Camera /> : <Circle />,
            tone: track.op.startsWith("camera.") ? "se-tone-camera" : undefined, depth: 2,
          }))
          : []),
      ]),
    },
    {
      key: "shots", title: t("hierarchy.shots"), icon: <Camera />,
      rows: [
        ...chapter.triggers.flatMap((trigger) => trigger.do.flatMap((action, index) => (action.op === "camera.shot"
          ? [{ id: actionId(trigger.key, index), label: `${trigger.key} #${index}`, detail: action.actor ?? t("hierarchy.place"), icon: <Camera />, tone: "se-tone-camera", depth: 1 }]
          : []))),
        ...(chapter.cutscenes ?? []).flatMap((cutscene) => cutscene.tracks.flatMap((track, index) => (track.op === "camera.shot" || track.op === "camera.path"
          ? [{ id: trackId(cutscene.key, index), label: `${cutscene.key} @${track.frame}`, detail: track.op === "camera.path" ? "path" : track.actor ?? t("hierarchy.place"), icon: <Camera />, tone: "se-tone-camera", depth: 1 }]
          : []))),
      ],
    },
  ];

  const row = (entry: Row) => {
    const selected = selection === entry.id;
    const count = parseSelection(entry.id).kind === "chapter" ? 0 : problemCount(parseSelection(entry.id).key);
    const expandable = parseSelection(entry.id).kind === "trigger" || parseSelection(entry.id).kind === "cutscene";
    const rowOpen = expandable && open.has(entry.id);
    return (
      <ContextMenu key={entry.id}>
        <ContextMenuTrigger asChild>
          <li
            role="treeitem" aria-selected={selected} tabIndex={selected ? 0 : -1}
            className={`se-tree-row ${selected ? "se-selected" : ""} ${entry.tone ?? ""}`}
            style={{ paddingLeft: `${entry.depth * 14 + 6}px` }}
            onClick={() => useStoryEditorStore.getState().select(entry.id)}
            onDoubleClick={() => entry.focusable && storyViewport().focus(entry.id)}
          >
            {expandable ? (
              <button type="button" className="se-twisty" aria-label={rowOpen ? t("hierarchy.collapse") : t("hierarchy.expand")} onClick={(event) => { event.stopPropagation(); toggle(entry.id); }}>
                {rowOpen ? <ChevronDown /> : <ChevronRight />}
              </button>
            ) : <span className="se-twisty" />}
            <span className="se-row-icon">{entry.icon}</span>
            <span className="se-row-label">{entry.label}</span>
            {entry.detail && <span className="se-row-detail">{entry.detail}</span>}
            {count > 0 && <span className="se-badge-problem">{count}</span>}
          </li>
        </ContextMenuTrigger>
        <ContextMenuContent>
          {entry.focusable && <ContextMenuItem onSelect={() => storyViewport().focus(entry.id)}><Crosshair />{t("inspector.focus")}</ContextMenuItem>}
          <ContextMenuItem onSelect={() => editChapter(path, (draft) => duplicateSelection(draft, entry.id))}><Copy />{t("inspector.duplicate")}</ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem onSelect={() => editChapter(path, (draft) => deleteSelection(draft, entry.id))}><Trash2 />{t("inspector.delete")}</ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>
    );
  };

  return (
    <div className="se-hierarchy">
      <ul role="tree" aria-label={t("hierarchy.title")} className="se-tree">
        <li
          role="treeitem" aria-selected={selection === CHAPTER_SELECTION || selection === null}
          className={`se-tree-row se-tree-root ${selection === CHAPTER_SELECTION || selection === null ? "se-selected" : ""}`}
          onClick={() => useStoryEditorStore.getState().select(CHAPTER_SELECTION)}
        >
          <span className="se-row-icon"><Settings2 /></span>
          <span className="se-row-label">{chapter.key}</span>
          <span className="se-row-detail">{chapter.stage.map}</span>
        </li>
        {groups.map((group) => (
          <li key={group.key} role="none" className="se-tree-group">
            <div className="se-group-head">
              <button type="button" className="se-twisty" aria-expanded={open.has(group.key)} aria-label={group.title} onClick={() => toggle(group.key)}>
                {open.has(group.key) ? <ChevronDown /> : <ChevronRight />}
              </button>
              <span className="se-row-icon">{group.icon}</span>
              <span className="se-group-title">{group.title}</span>
              <span className="se-group-count">{group.key === "triggers" ? chapter.triggers.length : group.key === "cutscenes" ? (chapter.cutscenes ?? []).length : group.rows.filter((r) => r.depth === 1).length}</span>
              <button type="button" className="se-group-add" aria-label={t("hierarchy.add", { group: group.title })} title={t("hierarchy.add", { group: group.title })} onClick={() => create(group.key)}>
                <Plus />
              </button>
            </div>
            {open.has(group.key) && <ul role="group">{group.rows.map(row)}</ul>}
          </li>
        ))}
      </ul>
      <datalist id="story-text-keys">
        {Object.keys((files[textPath(languagesOf(files)[0])]?.data as { strings?: Record<string, string> } | undefined)?.strings ?? {}).map((key) => <option key={key} value={key} />)}
      </datalist>
      <datalist id="story-flags">{(ctx.flags ?? []).map((flag) => <option key={flag} value={flag} />)}</datalist>
      <datalist id="story-timers">{(ctx.timers ?? []).map((timer) => <option key={timer} value={timer} />)}</datalist>
      <datalist id="story-pools">{(ctx.pools ?? []).map((pool) => <option key={pool} value={pool} />)}</datalist>
    </div>
  );
}

