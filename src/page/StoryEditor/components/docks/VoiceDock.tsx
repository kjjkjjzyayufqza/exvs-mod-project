import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Gauge, Play, Plus, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { readStoryAsset } from "@/services/storyEditor/storyEditorService";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { useStorySettingsStore } from "../../store/storySettingsStore";
import type { StoryVoiceBank, VoiceLine } from "../../types/storyModel";
import { languagesOf, textOf, voiceBanks, type StoryFiles } from "../../utils/storyDocument";
import { uniqueKey } from "../../utils/storyEditing";

// The voice bank: its speakers and every line / sound cue with its length in frames. A line's WAV
// (`<WAV folder>\<key>.wav`, what `story voice-build` encodes) can be heard here and its length measured into
// `frames` (the director waits that long for the line).

const FPS = 60;

async function decodeWav(folder: string, key: string, audio: AudioContext): Promise<AudioBuffer> {
  const bytes = await readStoryAsset(`${folder.replace(/[\\/]+$/, "")}\\${key}.wav`);
  return audio.decodeAudioData(bytes);
}

function useAudioContext(): () => AudioContext {
  const context = useRef<AudioContext | null>(null);
  useEffect(() => () => {
    if (context.current) void context.current.close();
  }, []);
  return () => {
    if (!context.current) context.current = new AudioContext();
    return context.current;
  };
}

function BankEditor({ path, bank, index }: { path: string; bank: StoryVoiceBank; index: number }) {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const language = useStoryEditorStore((s) => s.captionLanguage) ?? languagesOf(files)[0];
  const wavFolder = useStorySettingsStore((s) => s.settings.wavFolder);
  const audio = useAudioContext();
  const edit = (field: string, recipe: (draft: StoryVoiceBank) => void) =>
    useStoryEditorStore.getState().edit<StoryVoiceBank>(path, `voice:${index}:${field}`, (draft) => recipe(draft as StoryVoiceBank));
  const setLine = <K extends keyof VoiceLine>(row: number, field: K, value: VoiceLine[K] | undefined) =>
    edit(`${row}:${field}`, (draft) => {
      if (value === undefined || value === "") delete draft.lines[row][field];
      else draft.lines[row][field] = value as VoiceLine[K];
    });
  const withWav = async (key: string, use: (buffer: AudioBuffer, context: AudioContext) => void) => {
    if (!wavFolder) {
      toast.error(t("voice.noWav"));
      return;
    }
    try {
      const context = audio();
      use(await decodeWav(wavFolder, key, context), context);
    } catch (error: unknown) {
      toast.error(t("voice.wavError", { key, error: error instanceof Error ? error.message : String(error) }));
    }
  };
  const play = (key: string) => withWav(key, (buffer, context) => {
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    source.start();
  });
  const measure = (row: number, key: string) => withWav(key, (buffer) => setLine(row, "frames", Math.ceil(buffer.duration * FPS)));
  const addLine = () => edit("add", (draft) => {
    draft.lines.push({ key: uniqueKey(`${bank.key}_line`, draft.lines.map((line) => line.key)), kind: "line", speaker: draft.speakers[0]?.key, text: "", frames: FPS });
  });
  const addSpeaker = () => edit("addSpeaker", (draft) => {
    draft.speakers.push({ key: uniqueKey("speaker", draft.speakers.map((speaker) => speaker.key)), name: "" });
  });
  return (
    <section className="se-voice-bank">
      <header className="se-dock-toolbar">
        <b className="se-mono">{bank.key}</b>
        <span className="se-dock-count">{bank.audio}</span>
        <button type="button" className="se-tool-button" onClick={addSpeaker}><Plus />{t("voice.addSpeaker")}</button>
        <button type="button" className="se-tool-button" onClick={addLine}><Plus />{t("voice.addLine")}</button>
      </header>
      <table className="se-table">
        <thead><tr><th>{t("voice.speaker")}</th><th>{t("voice.nameKey")}</th><th>{t("voice.pilot")}</th><th aria-label={t("voice.remove")} /></tr></thead>
        <tbody>
          {bank.speakers.map((speaker, row) => (
            <tr key={row}>
              <td><input className="se-input se-mono" value={speaker.key} onChange={(e) => edit(`speaker${row}:key`, (d) => { d.speakers[row].key = e.target.value; })} aria-label={t("voice.speaker")} /></td>
              <td>
                <input className="se-input se-mono" list="story-text-keys" value={speaker.name} onChange={(e) => edit(`speaker${row}:name`, (d) => { d.speakers[row].name = e.target.value; })} aria-label={t("voice.nameKey")} />
                <span className="se-preview">{textOf(files, language, speaker.name) ?? ""}</span>
              </td>
              <td><input className="se-input se-mono" value={speaker.pilot ?? ""} onChange={(e) => edit(`speaker${row}:pilot`, (d) => { if (e.target.value) d.speakers[row].pilot = e.target.value; else delete d.speakers[row].pilot; })} aria-label={t("voice.pilot")} /></td>
              <td><button type="button" className="se-icon-button" onClick={() => edit(`speaker${row}:remove`, (d) => { d.speakers.splice(row, 1); })} aria-label={t("voice.remove")}><Trash2 /></button></td>
            </tr>
          ))}
        </tbody>
      </table>
      <table className="se-table">
        <thead>
          <tr>
            <th>{t("voice.key")}</th><th>{t("voice.kind")}</th><th>{t("voice.speaker")}</th><th>{t("voice.text")}</th>
            <th>{t("voice.frames")}</th><th>{t("voice.lastWords")}</th><th aria-label={t("voice.tools")} />
          </tr>
        </thead>
        <tbody>
          {bank.lines.map((line, row) => {
            const sfx = line.kind === "sfx";
            return (
              <tr key={row}>
                <td><input className="se-input se-mono" value={line.key} onChange={(e) => setLine(row, "key", e.target.value)} aria-label={t("voice.key")} /></td>
                <td>
                  <select className="se-select" data-i18n-ignore value={line.kind ?? "line"} onChange={(e) => setLine(row, "kind", e.target.value as VoiceLine["kind"])} aria-label={t("voice.kind")}>
                    <option value="line">line</option>
                    <option value="sfx">sfx</option>
                  </select>
                </td>
                <td>
                  <select className="se-select" value={line.speaker ?? ""} disabled={sfx} onChange={(e) => setLine(row, "speaker", e.target.value)} aria-label={t("voice.speaker")}>
                    <option value="" />
                    {bank.speakers.map((speaker) => <option key={speaker.key} value={speaker.key}>{speaker.key}</option>)}
                  </select>
                </td>
                <td>
                  <input className="se-input se-mono" list="story-text-keys" value={line.text ?? ""} disabled={sfx} onChange={(e) => setLine(row, "text", e.target.value)} aria-label={t("voice.text")} />
                  <span className="se-preview">{textOf(files, language, line.text) ?? ""}</span>
                </td>
                <td><input className="se-input se-input-narrow" type="number" min={1} value={line.frames} onChange={(e) => setLine(row, "frames", Math.max(1, Math.round(Number(e.target.value))))} aria-label={t("voice.frames")} /></td>
                <td><input type="checkbox" checked={line.lastWords === true} disabled={sfx} onChange={(e) => setLine(row, "lastWords", e.target.checked ? true : undefined)} aria-label={t("voice.lastWords")} /></td>
                <td className="se-row-tools">
                  <button type="button" className="se-icon-button" onClick={() => void play(line.key)} title={t("voice.play")} aria-label={t("voice.play")}><Play /></button>
                  <button type="button" className="se-icon-button" onClick={() => void measure(row, line.key)} title={t("voice.measure")} aria-label={t("voice.measure")}><Gauge /></button>
                  <button type="button" className="se-icon-button" onClick={() => edit(`${row}:remove`, (d) => { d.lines.splice(row, 1); })} title={t("voice.remove")} aria-label={t("voice.remove")}><Trash2 /></button>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}

export function VoiceDock() {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const banks = voiceBanks(files);
  if (banks.length === 0) return <div className="se-dock-empty">{t("voice.none")}</div>;
  return (
    <div className="se-voice">
      {banks.map(({ path, bank }, index) => <BankEditor key={path} path={path} bank={bank} index={index} />)}
    </div>
  );
}
