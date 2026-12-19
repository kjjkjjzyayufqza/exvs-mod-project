import { useTranslation } from "react-i18next";
import { Camera, Clapperboard, Copy, Crosshair, Eye, Film, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { SCHEMA, type FieldSpec } from "../../schema/storySchema";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { authoredSubject, aimView, framingFromEye, placePosition, shotSubject, type ShotSubject } from "../../sim/directorCamera";
import type { SimTimeline } from "../../sim/simTimeline";
import type { StoryAction, StoryChapter, Vec3 } from "../../types/storyModel";
import { chapterContext, problemsOf, type StoryFiles } from "../../utils/storyDocument";
import { deleteSelection, duplicateSelection, getIn, selectionLocation } from "../../utils/storyEditing";
import { itemOf, parseSelection } from "../../utils/storySelection";
import { storyViewport } from "../../utils/viewportBridge";
import { FieldList, ValueEditor } from "./FieldEditors";

// The selected item's form (schema-driven), with the tools of its kind: a camera shot can be piloted and framed from
// the scene camera; a cutscene opens on its own clock in the sequencer.

const CHAPTER_FIELDS: FieldSpec[] = [
  { k: "title", t: "text" }, { k: "briefing", t: "text" }, { k: "scene", t: "text" }, { k: "epilogue", t: "text", opt: true, def: "" },
  { k: "hook", t: "str" },
  { k: "tempo", t: "enum", options: ["blitz", "standard", "siege", "duel", "escort", "pursuit", "prologue"] },
  { k: "stage", t: "object", fields: SCHEMA.stage },
  { k: "loadingScreen", t: "object", fields: SCHEMA.loadingScreen },
  { k: "phases", t: "list", of: { t: "object", fields: SCHEMA.phase }, opt: true, def: [] },
  { k: "variants", t: "list", of: { t: "object", fields: SCHEMA.variant }, opt: true, def: [] },
  { k: "stageEdits", t: "list", of: { t: "object", fields: SCHEMA.stageEdit }, opt: true, def: [] },
];

const KIND_FIELDS: Record<string, FieldSpec[]> = {
  actor: SCHEMA.actor,
  area: SCHEMA.area,
  path: SCHEMA.path,
  objective: SCHEMA.objective,
  trigger: SCHEMA.trigger,
  cutscene: SCHEMA.cutscene,
};

/** The subject of a shot at its first (or last) frame: from the simulation when the shot plays, else as authored. */
function subjectFor(chapter: StoryChapter, timeline: SimTimeline | null, action: StoryAction, end: boolean): { subject: ShotSubject; frame: number } | null {
  const played = timeline?.cameras.find((camera) => camera.action === action);
  if (timeline && played) {
    const frame = end ? Math.max(played.start, played.end - 1) : played.start;
    const subject = shotSubject(chapter, timeline, played, frame);
    if (subject) return { subject, frame };
  }
  const authored = authoredSubject(chapter, action);
  return authored ? { subject: authored, frame: 0 } : null;
}

function CameraShotTools({ chapter, path, location, action, timeline }: {
  chapter: StoryChapter; path: string; location: Array<string | number>; action: StoryAction; timeline: SimTimeline | null;
}) {
  const { t } = useTranslation("story-editor");
  const pilot = (end: boolean) => {
    const found = subjectFor(chapter, timeline, action, end);
    if (!found) return toast.error(t("shot.noSubject"));
    const framing = end && action.to ? action.to : { azimuth: action.azimuth ?? 0, distance: action.distance ?? 10, height: action.height ?? 0, elevation: action.elevation ?? 0 };
    const view = aimView(found.subject, framing);
    if (action.lookAt) {
      const point = placePosition(chapter, timeline, action.lookAt, found.frame);
      if (point) view.target = [point[0], point[1] + framing.height, point[2]] as Vec3;
    }
    view.fov = (end ? action.to?.fov : undefined) ?? action.fov ?? view.fov;
    storyViewport().pilot(view);
  };
  const setFromView = (end: boolean) => {
    const found = subjectFor(chapter, timeline, action, end);
    if (!found) return toast.error(t("shot.noSubject"));
    const view = storyViewport().view();
    const framing = framingFromEye(found.subject, view.eye, view.target[1] - found.subject.pos[1]);
    const fov = Math.round(Math.max(10, Math.min(90, view.fov)));
    useStoryEditorStore.getState().edit(path, null, (draft) => {
      const shot = getIn(draft, location) as StoryAction;
      if (end) {
        shot.to = { ...framing, ...(shot.to?.fov !== undefined ? { fov } : {}), ...(shot.to?.roll !== undefined ? { roll: shot.to.roll } : {}) };
        delete shot.orbit;
      } else {
        Object.assign(shot, framing);
        if (shot.fov !== undefined) shot.fov = fov;
      }
    });
    toast.success(t("shot.framingSet", { azimuth: framing.azimuth, distance: framing.distance, height: framing.height, elevation: framing.elevation }));
  };
  const played = timeline?.cameras.find((camera) => camera.action === action);
  return (
    <div className="se-tools">
      <button type="button" className="se-tool-button" onClick={() => pilot(false)}><Eye />{t("shot.pilot")}</button>
      <button type="button" className="se-tool-button" onClick={() => setFromView(false)}><Camera />{t("shot.setFraming")}</button>
      <button type="button" className="se-tool-button" onClick={() => pilot(true)} disabled={!action.to}><Eye />{t("shot.pilotTo")}</button>
      <button type="button" className="se-tool-button" onClick={() => setFromView(true)}><Camera />{t("shot.setTo")}</button>
      <button
        type="button" className="se-tool-button" disabled={!played}
        onClick={() => {
          if (!played) return;
          const store = useStoryEditorStore.getState();
          store.setMode("preview");
          store.setCameraView("director");
          store.seek(played.start);
        }}
      >
        <Film />{t("shot.previewHere")}
      </button>
      <p className="se-hint">{t("shot.hint")}</p>
    </div>
  );
}

function CutsceneTools({ cutscene, timeline }: { cutscene: string; timeline: SimTimeline | null }) {
  const { t } = useTranslation("story-editor");
  const played = timeline?.cutscenes.find((run) => run.key === cutscene) ?? null;
  return (
    <div className="se-tools">
      <button
        type="button" className="se-tool-button"
        onClick={() => {
          const store = useStoryEditorStore.getState();
          store.setSequencerCutscene(cutscene);
          store.setBottomTab("sequencer");
        }}
      >
        <Clapperboard />{t("cutscene.openTimeline")}
      </button>
      <button
        type="button" className="se-tool-button" disabled={!played}
        onClick={() => {
          if (!played) return;
          const store = useStoryEditorStore.getState();
          store.setMode("preview");
          store.setCameraView("director");
          store.seek(played.start);
        }}
      >
        <Film />{t("shot.previewHere")}
      </button>
      {!played && <p className="se-hint">{t("cutscene.notPlayed")}</p>}
    </div>
  );
}

export function StoryInspector({ timeline }: { timeline: SimTimeline | null }) {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const path = useStoryEditorStore((s) => s.chapterPath);
  const selection = useStoryEditorStore((s) => s.selection);
  const problems = useStoryEditorStore((s) => s.problems);
  if (!path || !files[path]) return <div className="se-empty-pane">{t("inspector.noChapter")}</div>;
  const chapter = files[path].data as StoryChapter;
  const ctx = chapterContext(files, chapter);
  const item = itemOf(selection ?? "chapter");
  let location: Array<string | number>;
  try {
    location = selectionLocation(chapter, item);
  } catch {
    return <div className="se-empty-pane">{t("inspector.gone")}</div>;
  }
  const sel = parseSelection(item);
  const value = getIn(chapter, location) as Record<string, unknown>;
  const env = { file: path, location, ctx };
  const title = sel.kind === "chapter" ? chapter.key
    : sel.kind === "action" ? `${sel.key} #${sel.index} ${String(value.op)}`
      : sel.kind === "track" ? `${sel.key} @${String(value.frame)} ${String(value.op)}` : sel.key;
  const action = sel.kind === "action" || sel.kind === "track" ? (value as unknown as StoryAction) : null;
  const itemProblems = problemsOf(problems, chapter).filter((problem) =>
    sel.kind === "chapter" || problem.at.includes(` ${sel.key}`) || problem.at.endsWith(sel.key));
  const editSelection = (change: (draft: StoryChapter) => string | null) => {
    let next: string | null = null;
    useStoryEditorStore.getState().edit<StoryChapter>(path, null, (draft) => { next = change(draft as StoryChapter); });
    useStoryEditorStore.getState().select(next);
  };
  const focusable = sel.kind === "actor" || sel.kind === "area" || sel.kind === "path";
  return (
    <div className="se-inspector">
      <header className="se-pane-head">
        <span className="se-kind">{t(`kind.${sel.kind}`)}</span>
        <span className="se-title" title={title}>{title}</span>
        <span className="se-head-tools">
          {focusable && (
            <button
              type="button" aria-label={t("inspector.focus")} title={t("inspector.focus")}
              onClick={() => storyViewport().focus(item)}
            >
              <Crosshair />
            </button>
          )}
          {sel.kind !== "chapter" && (
            <>
              <button type="button" aria-label={t("inspector.duplicate")} title={t("inspector.duplicate")} onClick={() => editSelection((draft) => duplicateSelection(draft, item))}><Copy /></button>
              <button type="button" aria-label={t("inspector.delete")} title={t("inspector.delete")} onClick={() => editSelection((draft) => deleteSelection(draft, item))}><Trash2 /></button>
            </>
          )}
        </span>
      </header>
      {itemProblems.length > 0 && (
        <ul className="se-item-problems">
          {itemProblems.map((problem, index) => <li key={index}>{problem.at ? `${problem.at}: ` : ""}{problem.message}</li>)}
        </ul>
      )}
      {action?.op === "camera.shot" && <CameraShotTools chapter={chapter} path={path} location={location} action={action} timeline={timeline} />}
      {(sel.kind === "cutscene" || sel.kind === "track") && <CutsceneTools cutscene={sel.key} timeline={timeline} />}
      <div className="se-inspector-body">
        {sel.kind === "chapter" && <FieldList fields={CHAPTER_FIELDS} value={value} env={env} />}
        {sel.kind === "action" && <ValueEditor spec={{ t: "union", union: "action" }} value={value} env={env} />}
        {sel.kind === "track" && <ValueEditor spec={{ t: "union", union: "track" }} value={value} env={env} />}
        {KIND_FIELDS[sel.kind] && <FieldList fields={KIND_FIELDS[sel.kind]} value={value} env={env} />}
      </div>
    </div>
  );
}
