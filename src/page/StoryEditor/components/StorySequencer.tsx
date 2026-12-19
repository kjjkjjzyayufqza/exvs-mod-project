import { useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { ChevronsLeft, ChevronsRight, Flag, Pause, Play, SkipBack, X, Zap, ZoomIn, ZoomOut } from "lucide-react";
import { useStoryEditorStore } from "../store/storyEditorStore";
import { useStorySettingsStore } from "../store/storySettingsStore";
import { manualEvents } from "../sim/simulate";
import type { ScenarioItem, SimTimeline } from "../sim/simTimeline";
import { saveScenario, useScenario } from "../hooks/useStoryTimeline";
import type { StoryAction, StoryChapter, StoryEvent } from "../types/storyModel";
import { cutsceneTracks, languagesOf, speakerName, textOf, triggerActions, type StoryFiles } from "../utils/storyDocument";
import { actionId, cutsceneId, trackId } from "../utils/storySelection";
import { actionLabel } from "../utils/actionLabel";

// The chapter's simulated timeline: transport, START / READY / GO marks and one track per kind of directed thing.
// A block click selects the action (or cutscene track) that made it and moves the play head to its start; a click on
// the ruler seeks (drag to scrub). Combat the simulator cannot produce is fired from the scenario menu at the play head.
// A cutscene opens on its own clock: the view narrows to its run (lead-in to fade back), the ruler counts from its
// frame 0 and a movie shows how long it stops that clock.

const FPS = 60;
const SPEEDS = [0.25, 0.5, 1, 2];
const ZOOM_MIN = 0.25;
const ZOOM_MAX = 8;
const TAIL_FRAMES = 120;
const POINT_PX = 8;

type Tone =
  | "camera" | "hold" | "line" | "sfx" | "caption" | "blue" | "red" | "green" | "warning" | "mix" | "fade" | "shake"
  | "perform" | "kill" | "objective" | "log" | "cutscene" | "lead" | "image" | "movie" | "effect" | "slow";

interface Block {
  id: string;
  start: number;
  end: number;
  label: string;
  tone: Tone;
  action: StoryAction | null;
  /** What a click selects instead of the action (a cutscene's run selects the cutscene). */
  selects?: string;
}

interface Track {
  id: string;
  blocks: Block[];
}

function eventLabel(event: StoryEvent): string {
  const subject = [event.actor, event.by ? `by ${event.by}` : undefined, event.area, event.team, event.permille !== undefined ? `${event.permille}‰` : undefined, event.count]
    .filter((part) => part !== undefined)
    .join(" ");
  return subject ? `${event.event} ${subject}` : event.event;
}

function timecode(frame: number): string {
  const seconds = Math.floor(frame / FPS);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}.${String(frame % FPS).padStart(2, "0")}`;
}

function tracksOf(timeline: SimTimeline, text: (key: string | undefined) => string, speaker: (key: string | undefined) => string): Track[] {
  const span = (id: string, start: number, end: number, label: string, tone: Tone, action: StoryAction | null): Block => ({ id, start, end: Math.max(end, start + 1), label, tone, action });
  return [
    {
      id: "cutscene",
      blocks: timeline.cutscenes.flatMap((run, i) => {
        const zero = run.zero ?? timeline.endFrame;
        const selects = cutsceneId(run.key);
        return [
          ...(zero > run.start ? [{ ...span(`lead${i}`, run.start, zero, `${run.key} lead-in`, "lead", run.action), selects }] : []),
          { ...span(`cutscene${i}`, zero, run.done ?? timeline.endFrame, `${run.key} · ${run.def.end}`, "cutscene", run.action), selects },
        ];
      }),
    },
    { id: "camera", blocks: timeline.cameras.map((c, i) => span(`camera${i}`, c.start, c.end, actionLabel(c.action), "camera", c.action)) },
    {
      id: "media",
      blocks: [
        ...timeline.media.map((m, i) => span(`media${i}`, m.start, m.end, `${m.kind} ${m.key}`, m.kind, m.action)),
        ...timeline.effects.map((e, i) => span(`effect${i}`, e.start, e.start, e.effect, "effect", e.action)),
      ],
    },
    { id: "hold", blocks: timeline.holds.map((h, i) => span(`hold${i}`, h.start, h.end, h.featured.join(", ") || "hold", "hold", h.action)) },
    {
      id: "lines",
      blocks: [
        ...timeline.captions.map((c, i) => span(
          `caption${i}`, c.start, c.end,
          c.caption ? `${c.speakerText ? `${text(c.speakerText)}: ` : ""}${text(c.text)}` : `${speaker(c.speaker)}: ${text(c.text)}`,
          c.caption ? "caption" : "line", c.action,
        )),
        ...timeline.sounds.map((s, i) => span(`sound${i}`, s.start, s.end, s.key, "sfx", null)),
      ],
    },
    {
      id: "info",
      blocks: [
        ...timeline.messages.map((m, i) => span(`message${i}`, m.start, m.end, text(m.text), m.bar, m.action)),
        ...timeline.warnings.map((w, i) => span(`warning${i}`, w.start, w.end, text(w.text), "warning", w.action)),
      ],
    },
    { id: "sound", blocks: timeline.mixes.filter((m) => !m.auto).map((m, i) => span(`mix${i}`, m.start, m.start + m.fade, actionLabel(m.action), "mix", m.action)) },
    {
      id: "screen",
      blocks: [
        ...timeline.fades.map((f, i) => span(`fade${i}`, f.start, f.start + f.frames, `${f.layer === "top" ? "top " : ""}${f.color ? `fade ${f.color}` : "fade in"}`, "fade", f.action)),
        ...timeline.shakes.map((s, i) => span(`shake${i}`, s.start, s.end, actionLabel(s.action), "shake", s.action)),
        ...timeline.timeScales.map((s, i) => span(`slow${i}`, s.start, s.end, `slow ${s.rate}‰`, "slow", s.action)),
      ],
    },
    {
      id: "units",
      blocks: [
        ...timeline.performs.map((p, i) => span(`perform${i}`, p.start, p.end, actionLabel(p.action), "perform", p.action)),
        ...timeline.kills.map((k, i) => span(`kill${i}`, k.start, k.start, `kill ${k.actor}`, "kill", k.action)),
      ],
    },
    {
      id: "objectives",
      blocks: [...timeline.objectives].flatMap(([key, states]) => states.map((s, i) => span(`objective${key}${i}`, s.frame, s.frame, `${key} ${s.state}`, "objective", null))),
    },
    { id: "log", blocks: timeline.log.map((entry, i) => span(`log${i}`, entry.frame, entry.frame, entry.text, "log", null)) },
  ];
}

function Playhead({ zoom, from }: { zoom: number; from: number }) {
  const frame = useStoryEditorStore((s) => s.frame);
  return <div className="se-seq-playhead" style={{ transform: `translateX(${(frame - from) * zoom}px)` }} />;
}

function FrameReadout({ endFrame }: { endFrame: number }) {
  const frame = useStoryEditorStore((s) => s.frame);
  return (
    <span className="se-seq-readout" data-i18n-ignore>
      <b>{timecode(frame)}</b> <span>{frame} f</span> / {timecode(endFrame)}
    </span>
  );
}

function ScenarioControls({ chapter, scenario }: { chapter: StoryChapter; scenario: ScenarioItem[] }) {
  const { t } = useTranslation("story-editor");
  const events = useMemo(() => manualEvents(chapter), [chapter]);
  const [picked, setPicked] = useState(0);
  const fire = () => {
    const event = events[picked];
    if (!event) return;
    const frame = useStoryEditorStore.getState().frame;
    saveScenario(chapter.key, [...scenario, { frame, event }].sort((a, b) => a.frame - b.frame));
  };
  return (
    <span className="se-seq-group">
      <select className="se-select" value={picked} onChange={(e) => setPicked(Number(e.target.value))} aria-label={t("seq.fireEvent")} disabled={events.length === 0}>
        {events.map((event, index) => <option key={index} value={index}>{eventLabel(event)}</option>)}
      </select>
      <button type="button" className="se-tool-button" onClick={fire} disabled={events.length === 0} title={t("seq.fireTitle")}><Zap />{t("seq.fire")}</button>
    </span>
  );
}

/** The part of the timeline the sequencer shows: the whole chapter, or one cutscene's run (its ruler from frame 0). */
interface SeqWindow {
  from: number;
  to: number;
  /** The frame the ruler counts from. */
  origin: number;
}

function CutscenePicker({ chapter }: { chapter: StoryChapter }) {
  const { t } = useTranslation("story-editor");
  const picked = useStoryEditorStore((s) => s.sequencerCutscene);
  const cutscenes = chapter.cutscenes ?? [];
  if (cutscenes.length === 0) return null;
  return (
    <label className="se-seq-group">
      {t("seq.view")}
      <select className="se-select" value={picked ?? ""} onChange={(e) => useStoryEditorStore.getState().setSequencerCutscene(e.target.value || null)}>
        <option value="">{t("seq.viewChapter")}</option>
        {cutscenes.map((cutscene) => <option key={cutscene.key} value={cutscene.key} data-i18n-ignore>{cutscene.key}</option>)}
      </select>
    </label>
  );
}

export function StorySequencer({ chapter, timeline, error }: { chapter: StoryChapter | null; timeline: SimTimeline | null; error: string | null }) {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const playing = useStoryEditorStore((s) => s.playing);
  const speed = useStoryEditorStore((s) => s.speed);
  const sceneKey = useStoryEditorStore((s) => s.sequencerCutscene);
  const languages = languagesOf(files);
  const language = useStoryEditorStore((s) => s.captionLanguage) ?? languages[0];
  const wavFolder = useStorySettingsStore((s) => s.settings.wavFolder);
  const scenario = useScenario(chapter?.key);
  const [zoom, setZoom] = useState(1.5);
  const laneRef = useRef<HTMLDivElement>(null);
  const endFrame = timeline ? timeline.endFrame : 0;
  const goFrame = timeline ? timeline.goFrame : null;

  const actionIds = useMemo(() => {
    const map = new Map<StoryAction, string>();
    if (chapter) {
      for (const { trigger, action, index } of triggerActions(chapter)) map.set(action, actionId(trigger.key, index));
      for (const { cutscene, action, index } of cutsceneTracks(chapter)) map.set(action, trackId(cutscene.key, index));
    }
    return map;
  }, [chapter]);
  const tracks = useMemo(() => {
    if (!timeline) return [];
    const text = (key: string | undefined) => textOf(files, language, key) ?? key ?? "";
    return tracksOf(timeline, text, (key) => speakerName(files, language, key));
  }, [timeline, files, language]);

  const sceneRun = sceneKey && timeline ? timeline.cutscenes.find((run) => run.key === sceneKey) ?? null : null;
  const view: SeqWindow = sceneRun
    ? { from: sceneRun.start, to: sceneRun.done ?? endFrame, origin: sceneRun.zero ?? sceneRun.start }
    : { from: 0, to: endFrame, origin: 0 };
  const store = useStoryEditorStore.getState;
  const frameAt = (clientX: number) => {
    const lane = laneRef.current;
    if (!lane) throw new Error("the sequencer lane is not mounted");
    return Math.min(view.to, Math.max(view.from, view.from + Math.round((clientX - lane.getBoundingClientRect().left) / zoom)));
  };
  const scrub = (event: ReactPointerEvent<HTMLDivElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    store().seek(frameAt(event.clientX));
  };
  const scrubMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.currentTarget.hasPointerCapture(event.pointerId)) store().seek(frameAt(event.clientX));
  };
  const pick = (block: Block) => {
    store().seek(block.start);
    const id = block.selects ?? (block.action ? actionIds.get(block.action) : undefined);
    if (id) store().select(id);
  };
  const step = (frames: number) => store().seek(Math.min(view.to, Math.max(view.from, store().frame + frames)));
  const removeScenario = (item: ScenarioItem) => {
    if (chapter) saveScenario(chapter.key, scenario.filter((entry) => entry !== item));
  };
  const span = view.to - view.from + (sceneRun ? 0 : TAIL_FRAMES);
  const width = span * zoom;
  const x = (frame: number) => (frame - view.from) * zoom;
  const inView = (start: number, end: number) => end >= view.from && start <= view.from + span;
  const marks = timeline
    ? (sceneRun
      ? [
          { id: "leadIn", frame: sceneRun.start },
          { id: "zero", frame: sceneRun.zero },
          { id: "exit", frame: sceneRun.exit },
        ]
      : [
          { id: "start", frame: 0 },
          { id: "ready", frame: timeline.readyFrame },
          { id: "go", frame: timeline.goFrame },
          { id: "battle", frame: timeline.battleStartFrame },
          { id: "result", frame: timeline.result?.frame ?? null },
        ]).filter((mark): mark is { id: string; frame: number } => mark.frame !== null)
    : [];
  // Ruler ticks every second from the origin (a cutscene's frame 0; its lead-in counts back).
  const firstSecond = Math.ceil((view.from - view.origin) / FPS);
  const lastSecond = Math.floor((view.from + span - view.origin) / FPS);
  const ticks = Array.from({ length: Math.max(0, lastSecond - firstSecond + 1) }, (_, i) => firstSecond + i);
  const labelEvery = zoom >= 2 ? 1 : zoom >= 0.75 ? 5 : 10;

  return (
    <div className="se-sequencer">
      <div className="se-seq-transport" role="toolbar" aria-label={t("seq.transport")}>
        <span className="se-seq-group">
          <button type="button" className="se-icon-button" onClick={() => store().seek(0)} title={t("seq.toStart")} aria-label={t("seq.toStart")}><SkipBack /></button>
          <button type="button" className="se-icon-button" onClick={() => step(-FPS)} title={t("seq.back")} aria-label={t("seq.back")}><ChevronsLeft /></button>
          <button type="button" className="se-icon-button se-play" onClick={() => store().setPlaying(!playing)} disabled={!timeline} title={t(playing ? "seq.pause" : "seq.play")} aria-label={t(playing ? "seq.pause" : "seq.play")}>
            {playing ? <Pause /> : <Play />}
          </button>
          <button type="button" className="se-icon-button" onClick={() => step(FPS)} title={t("seq.forward")} aria-label={t("seq.forward")}><ChevronsRight /></button>
          <button type="button" className="se-icon-button" onClick={() => { if (goFrame !== null) store().seek(goFrame); }} disabled={goFrame === null} title={t("seq.toGo")} aria-label={t("seq.toGo")}><Flag /></button>
        </span>
        <FrameReadout endFrame={endFrame} />
        <label className="se-seq-group">
          {t("seq.speed")}
          <select className="se-select" value={speed} onChange={(e) => store().setSpeed(Number(e.target.value))}>
            {SPEEDS.map((value) => <option key={value} value={value}>{value}×</option>)}
          </select>
        </label>
        <label className="se-seq-group">
          {t("seq.language")}
          <select className="se-select" value={language ?? ""} onChange={(e) => store().setCaptionLanguage(e.target.value)} disabled={languages.length === 0}>
            {languages.map((code) => <option key={code} value={code}>{code}</option>)}
          </select>
        </label>
        {chapter && <ScenarioControls chapter={chapter} scenario={scenario} />}
        {chapter && <CutscenePicker chapter={chapter} />}
        <span className="se-seq-group se-seq-end">
          {!wavFolder && <span className="se-seq-note">{t("seq.noWav")}</span>}
          <button type="button" className="se-icon-button" onClick={() => setZoom((z) => Math.max(ZOOM_MIN, z / 1.5))} title={t("seq.zoomOut")} aria-label={t("seq.zoomOut")}><ZoomOut /></button>
          <button type="button" className="se-icon-button" onClick={() => setZoom((z) => Math.min(ZOOM_MAX, z * 1.5))} title={t("seq.zoomIn")} aria-label={t("seq.zoomIn")}><ZoomIn /></button>
        </span>
      </div>
      {error && <div className="se-seq-error">{t("seq.error", { error })}</div>}
      {!chapter && <div className="se-dock-empty">{t("seq.empty")}</div>}
      {chapter && timeline && sceneKey && !sceneRun && <div className="se-seq-error">{t("seq.notPlayed", { key: sceneKey })}</div>}
      {chapter && timeline && (!sceneKey || sceneRun) && (
        <div className="se-seq-body">
          <div className="se-seq-labels">
            <div className="se-seq-ruler-label" />
            {tracks.map((track) => <div key={track.id} className="se-seq-label">{t(`seq.tracks.${track.id}`)}</div>)}
            <div className="se-seq-label">{t("seq.tracks.scenario")}</div>
          </div>
          <div className="se-seq-scroll">
            <div className="se-seq-lanes" ref={laneRef} style={{ width }}>
              <div className="se-seq-ruler" onPointerDown={scrub} onPointerMove={scrubMove}>
                {ticks.map((s) => (
                  <span key={s} className={s % labelEvery === 0 ? "se-tick se-tick-major" : "se-tick"} style={{ left: x(view.origin + s * FPS) }}>
                    {s % labelEvery === 0 ? `${s}s` : ""}
                  </span>
                ))}
                {marks.map((mark) => (
                  <span key={mark.id} className={`se-mark se-mark-${mark.id}`} style={{ left: x(mark.frame) }}>{t(`seq.marks.${mark.id}`)}</span>
                ))}
              </div>
              {tracks.map((track) => (
                <div key={track.id} className="se-seq-lane">
                  {track.blocks.filter((block) => inView(block.start, block.end)).map((block) => (
                    <button
                      key={block.id} type="button" data-i18n-ignore className={`se-block se-tone-${block.tone}`} title={`${timecode(block.start)} ${block.label}`}
                      style={{ left: x(block.start), width: Math.max(POINT_PX, (block.end - block.start) * zoom) }}
                      onClick={() => pick(block)}
                    >
                      {block.label}
                    </button>
                  ))}
                </div>
              ))}
              <div className="se-seq-lane">
                {scenario.filter((item) => inView(item.frame, item.frame)).map((item, index) => (
                  <span key={index} data-i18n-ignore className="se-block se-tone-scenario" style={{ left: x(item.frame) }} title={`${timecode(item.frame)} ${eventLabel(item.event)}`}>
                    <button type="button" className="se-block-text" onClick={() => store().seek(item.frame)}>{eventLabel(item.event)}</button>
                    <button type="button" className="se-block-remove" onClick={() => removeScenario(item)} aria-label={t("seq.removeEvent")}><X /></button>
                  </span>
                ))}
              </div>
              {marks.map((mark) => <div key={mark.id} className={`se-seq-markline se-mark-${mark.id}`} style={{ left: x(mark.frame) }} />)}
              <Playhead zoom={zoom} from={view.from} />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
