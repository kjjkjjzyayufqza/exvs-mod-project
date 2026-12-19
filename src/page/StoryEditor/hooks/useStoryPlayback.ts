import { useEffect, useMemo, useRef } from "react";
import { readStoryAsset } from "@/services/storyEditor/storyEditorService";
import { useStoryEditorStore } from "../store/storyEditorStore";
import { useStorySettingsStore } from "../store/storySettingsStore";
import { mixLevel, type SimTimeline } from "../sim/simTimeline";

// Preview playback: the play head advances at 60 frames a second times the speed and stops at the timeline's end;
// voice lines and sound cues play from `<WAV folder>\<key>.wav` (the files `story voice-build` encodes) through the
// voice bus, whose gain follows the director's `sound.mix` level of that bus, like the game's pilot-line channel.

const FRAMES_PER_SECOND = 60;
/** A forward step longer than this while playing is a seek, not playback (no cue in between starts). */
const SEEK_JUMP_FRAMES = 30;

/** Advances the play head while `playing` is on. */
export function usePlaybackClock(endFrame: number): void {
  const playing = useStoryEditorStore((s) => s.playing);
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let position = useStoryEditorStore.getState().frame;
    let request = 0;
    const tick = (now: number) => {
      const { frame, speed, seek, setPlaying } = useStoryEditorStore.getState();
      // A seek while playing moves the clock with it.
      if (Math.round(position) !== frame) position = frame;
      position += ((now - last) / 1000) * FRAMES_PER_SECOND * speed;
      last = now;
      if (position >= endFrame) {
        seek(endFrame);
        setPlaying(false);
        return;
      }
      seek(position);
      request = requestAnimationFrame(tick);
    };
    request = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(request);
  }, [playing, endFrame]);
}

interface Cue {
  key: string;
  start: number;
  end: number;
}

function dbToGain(db: number): number {
  return 10 ** (db / 20);
}

function cuesOf(timeline: SimTimeline): Cue[] {
  const lines = timeline.captions.flatMap((caption) => (caption.line ? [{ key: caption.line, start: caption.start, end: caption.end }] : []));
  return [...lines, ...timeline.sounds.map((sound) => ({ key: sound.key, start: sound.start, end: sound.end }))];
}

/** Plays the timeline's voice lines and sound cues while the preview plays. */
export function useStoryAudio(timeline: SimTimeline | null): void {
  const wavFolder = useStorySettingsStore((s) => s.settings.wavFolder);
  // The players restart only when the cues change: an edit elsewhere in the chapter leaves a playing line alone, and
  // the voice bus follows the newest timeline's mix.
  const cues = useMemo(() => (timeline ? cuesOf(timeline) : []), [timeline]);
  const cuesKey = cues.map((cue) => `${cue.key}@${cue.start}-${cue.end}`).join("|");
  const latest = useRef({ timeline, cues });
  useEffect(() => {
    latest.current = { timeline, cues };
  }, [timeline, cues]);
  useEffect(() => {
    if (!wavFolder || cuesKey === "") return;
    const folder = wavFolder.replace(/[\\/]+$/, "");
    const buffers = new Map<string, Promise<AudioBuffer>>();
    const reported = new Set<string>();
    const sources = new Set<AudioBufferSourceNode>();
    let context: AudioContext | null = null;
    let gain: GainNode | null = null;
    let generation = 0;

    const output = (): { context: AudioContext; gain: GainNode } => {
      if (!context || !gain) {
        context = new AudioContext();
        gain = context.createGain();
        gain.connect(context.destination);
      }
      return { context, gain };
    };
    const stopAll = () => {
      generation += 1;
      for (const source of sources) source.stop();
      sources.clear();
    };
    const bufferOf = (key: string, audio: AudioContext) => {
      let buffer = buffers.get(key);
      if (!buffer) {
        buffer = readStoryAsset(`${folder}\\${key}.wav`).then((bytes) => audio.decodeAudioData(bytes));
        buffers.set(key, buffer);
      }
      return buffer;
    };
    const play = (cue: Cue, frame: number, speed: number) => {
      const { context: audio, gain: bus } = output();
      const started = generation;
      bufferOf(cue.key, audio).then((buffer) => {
        if (started !== generation) return;
        const source = audio.createBufferSource();
        source.buffer = buffer;
        source.playbackRate.value = speed;
        source.connect(bus);
        source.onended = () => sources.delete(source);
        sources.add(source);
        source.start(0, Math.max(0, frame - cue.start) / FRAMES_PER_SECOND);
      }).catch((error: unknown) => {
        if (reported.has(cue.key)) return;
        reported.add(cue.key);
        useStoryEditorStore.getState().log("error", `${cue.key}.wav`, [error instanceof Error ? error.message : String(error)]);
      });
    };

    const unsubscribe = useStoryEditorStore.subscribe((state, previous) => {
      if (!state.playing) {
        if (previous.playing) stopAll();
        return;
      }
      const { timeline: now, cues } = latest.current;
      const { gain: bus } = output();
      if (now) bus.gain.value = dbToGain(mixLevel(now, "voice", state.frame));
      // A new speed restarts the players at the play head (a started source keeps its rate otherwise).
      const speedChanged = state.speed !== previous.speed;
      if (!speedChanged && state.frame === previous.frame && previous.playing) return;
      const resumed = speedChanged || !previous.playing || state.frame < previous.frame || state.frame - previous.frame > SEEK_JUMP_FRAMES;
      if (resumed) {
        stopAll();
        for (const cue of cues) if (cue.start <= state.frame && state.frame < cue.end) play(cue, state.frame, state.speed);
        return;
      }
      for (const cue of cues) if (cue.start > previous.frame && cue.start <= state.frame) play(cue, state.frame, state.speed);
    });
    return () => {
      unsubscribe();
      stopAll();
      if (context) void context.close();
    };
  }, [cuesKey, wavFolder]);
}
