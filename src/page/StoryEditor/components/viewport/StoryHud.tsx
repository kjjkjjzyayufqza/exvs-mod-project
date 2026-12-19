import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Film } from "lucide-react";
import { readStoryAsset } from "@/services/storyEditor/storyEditorService";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { useStorySettingsStore } from "../../store/storySettingsStore";
import {
  battleClock, cutsceneAt, fadeState, hudHiddenAt, letterboxAt, mediaAt, mixLevel, type SimMedia, type SimTimeline,
} from "../../sim/simTimeline";
import { smoothstep } from "../../sim/directorCamera";
import { SOUND_BUSES } from "../../schema/storySchema";
import type { StoryChapter } from "../../types/storyModel";
import { languagesOf, mediaFileOf, mediaFilePath, mediaItems, speakerName, textOf, type StoryFiles } from "../../utils/storyDocument";

// The battle HUD the director shows, over the viewport while Preview plays with the director's camera: the clock,
// READY / GO, the hold, the mission board, an info bar, a warning, the line caption on the partner plate (where the
// game shows it today), the screen fader and the sound mix. The plates are the game's own pictures from the UI-kit
// parts folder (settings); without it the plates are drawn plain.
// Over it the DLL's media layer (R22): a cutscene's letterbox bars, its picture (fade and pan) or movie, the top
// fader, and the captions that a hidden HUD moves onto the layer (drawn above the top fader, as the game does).

const GO_LABEL_FRAMES = 45;
// The letterbox bars at full height: a 2.35:1 picture inside 16:9.
const LETTERBOX_BAR = (1 - 16 / 9 / 2.35) / 2;
const FPS = 60;
const PART_DIR = "0xF537C45B_battle_message";
const PART_FILES = {
  caption: "message_partner_centre.png",
  blue: "infobar_blue.png",
  red: "infobar_red.png",
  green: "infobar_green.png",
} as const;

type PartUrls = Partial<Record<keyof typeof PART_FILES, string>>;

function joinPath(folder: string, ...parts: string[]): string {
  return [folder.replace(/[\\/]+$/, ""), ...parts].join("\\");
}

function useUiParts(folder: string): { urls: PartUrls; error: string | null } {
  const [state, setState] = useState<{ urls: PartUrls; error: string | null }>({ urls: {}, error: null });
  useEffect(() => {
    if (!folder) {
      setState({ urls: {}, error: null });
      return;
    }
    let cancelled = false;
    const created: string[] = [];
    (async () => {
      const urls: PartUrls = {};
      for (const [name, file] of Object.entries(PART_FILES) as Array<[keyof typeof PART_FILES, string]>) {
        const bytes = await readStoryAsset(joinPath(folder, PART_DIR, file));
        // After the cleanup ran, no URL is made (nothing would revoke it).
        if (cancelled) return;
        const url = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
        created.push(url);
        urls[name] = url;
      }
      if (!cancelled) setState({ urls, error: null });
    })().catch((error: unknown) => {
      if (!cancelled) setState({ urls: {}, error: error instanceof Error ? error.message : String(error) });
    });
    return () => {
      cancelled = true;
      for (const url of created) URL.revokeObjectURL(url);
    };
  }, [folder]);
  return state;
}

function clockText(frames: number): string {
  const seconds = Math.floor(frames / FPS);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** The picture (its fade and slow pan) or the movie block on the media layer. */
function MediaLayer({ shown, frame, src }: { shown: SimMedia; frame: number; src: string | null }) {
  const elapsed = frame - shown.start;
  if (shown.kind === "movie") {
    return (
      <div className="se-hud-movie">
        <Film />
        <b className="se-mono">{shown.key}</b>
        <span className="se-mono">{clockText(elapsed)} / {clockText(shown.end - shown.start)}</span>
      </div>
    );
  }
  const fade = shown.fadeFrames > 0 ? Math.min(1, elapsed / shown.fadeFrames, (shown.end - frame) / shown.fadeFrames) : 1;
  const pan = shown.pan;
  const u = pan ? smoothstep(elapsed / Math.max(1, shown.end - shown.start)) : 0;
  const pose = pan
    ? { x: pan.from.x + (pan.to.x - pan.from.x) * u, y: pan.from.y + (pan.to.y - pan.from.y) * u, zoom: pan.from.zoom + (pan.to.zoom - pan.from.zoom) * u }
    : { x: 0, y: 0, zoom: 1000 };
  const transform = `translate(${-pose.x / 10}%, ${-pose.y / 10}%) scale(${pose.zoom / 1000})`;
  return (
    <div className="se-hud-media" style={{ opacity: Math.max(0, fade) }}>
      {src
        ? <img src={src} alt="" style={{ objectFit: shown.fit === "cover" ? "cover" : "contain", transform }} />
        : <div className="se-hud-movie"><b className="se-mono">{shown.key}</b></div>}
    </div>
  );
}

export function StoryHud({ chapter, timeline }: { chapter: StoryChapter; timeline: SimTimeline }) {
  const { t } = useTranslation("story-editor");
  const frame = useStoryEditorStore((s) => s.frame);
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const language = useStoryEditorStore((s) => s.captionLanguage) ?? languagesOf(files)[0];
  const partsFolder = useStorySettingsStore((s) => s.settings.uiPartsFolder);
  const mediaFolder = useStorySettingsStore((s) => s.settings.mediaFolder);
  const { urls, error } = useUiParts(partsFolder);
  const text = (key: string | undefined) => textOf(files, language, key) ?? key ?? "";
  const go = timeline.goFrame;
  const clock = battleClock(timeline, frame);
  const hidden = hudHiddenAt(timeline, frame);
  const scene = cutsceneAt(timeline, frame);
  const shown = mediaAt(timeline, frame);
  const shownItem = shown ? mediaItems(files).get(shown.key) : undefined;
  const shownSrc = shownItem && shown?.kind === "image" && mediaFolder ? convertFileSrc(mediaFilePath(mediaFolder, mediaFileOf(shownItem, language))) : null;
  const bars = letterboxAt(timeline, frame);
  const top = fadeState(timeline, frame, "top");
  const slow = timeline.timeScales.find((span) => span.start <= frame && frame < span.end);
  const limit = chapter.stage.timeLimitFrames;
  const ready = timeline.readyFrame;
  const readyLabel = ready === null || frame < ready ? "" : go === null || frame < go ? t("hud.ready") : frame - go < GO_LABEL_FRAMES ? t("hud.go") : "";
  const holding = timeline.holds.some((hold) => hold.start <= frame && frame < hold.end);
  const caption = [...timeline.captions].reverse().find((entry) => entry.start <= frame && frame < entry.end);
  const message = [...timeline.messages].reverse().find((entry) => entry.start <= frame && frame < entry.end);
  const warning = timeline.warnings.find((entry) => entry.start <= frame && frame < entry.end);
  const fade = fadeState(timeline, frame);
  const mixed = SOUND_BUSES.map((bus) => [bus, Math.round(mixLevel(timeline, bus, frame))] as const).filter(([, db]) => db !== 0);
  const active = [...timeline.objectives].filter(([, states]) => [...states].reverse().find((s) => s.frame <= frame)?.state === "active").map(([key]) => key);
  const objective = chapter.objectives.find((entry) => active.includes(entry.key) && entry.primary);
  const captionText = caption
    ? caption.caption
      ? `${caption.speakerText ? `${text(caption.speakerText)}：` : ""}${text(caption.text)}`
      : `${speakerName(files, language, caption.speaker)}：${text(caption.text)}`
    : "";
  // A hidden HUD in a cutscene moves the captions onto the media layer (the native plate is part of the HUD).
  const layerCaption = hidden && scene !== null;
  return (
    <div className="se-hud" aria-hidden="true">
      {!hidden && (
        <>
          <div className="se-hud-clock">{clock === null ? "--" : (Math.max(0, limit - clock) / 60).toFixed(1)}</div>
          {readyLabel && <div className="se-hud-ready">{readyLabel}</div>}
          {holding && <div className="se-hud-hold">{t("hud.hold")}</div>}
          {objective && <div className="se-hud-board">{text(objective.caption)}</div>}
          {message && (
            <div className="se-hud-info" data-bar={message.bar} style={urls[message.bar] ? { backgroundImage: `url(${urls[message.bar]})` } : undefined}>
              {text(message.text)}
            </div>
          )}
          {warning && <div className="se-hud-warning"><b>{t("hud.warning")}</b>{text(warning.text)}</div>}
          {caption && (
            <div className={`se-hud-caption ${urls.caption ? "se-plate" : "se-plain"}`} style={urls.caption ? { backgroundImage: `url(${urls.caption})` } : undefined}>
              {captionText}
            </div>
          )}
        </>
      )}
      <div className="se-hud-fade" style={{ background: fade.color === "white" ? "#fff" : "#000", opacity: fade.alpha }} />
      {bars.level > 0 && bars.top && <div className="se-hud-bar se-hud-bar-top" style={{ height: `${bars.level * LETTERBOX_BAR * 100}%` }} />}
      {bars.level > 0 && bars.bottom && <div className="se-hud-bar se-hud-bar-bottom" style={{ height: `${bars.level * LETTERBOX_BAR * 100}%` }} />}
      {shown && <MediaLayer shown={shown} frame={frame} src={shownSrc} />}
      <div className="se-hud-fade" style={{ background: top.color === "white" ? "#fff" : "#000", opacity: top.alpha }} />
      {layerCaption && caption && <div className="se-hud-layer-caption">{captionText}</div>}
      {scene && <div className="se-hud-scene se-mono">{t("hud.cutscene", { key: scene.key })}{slow ? ` · ${slow.rate}‰` : ""}</div>}
      {mixed.length > 0 && <div className="se-hud-mix">{mixed.map(([bus, db]) => `${bus} ${db > 0 ? "+" : ""}${db} dB`).join(" · ")}</div>}
      {error && <div className="se-hud-note">{t("hud.partsError", { error })}</div>}
    </div>
  );
}
