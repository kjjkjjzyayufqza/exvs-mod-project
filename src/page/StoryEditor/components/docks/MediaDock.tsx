import { useState } from "react";
import { useTranslation } from "react-i18next";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Check, Eye, Plus, ScanSearch, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { probeStoryMedia, type StoryMediaProbe } from "@/services/storyEditor/storyEditorService";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { useStorySettingsStore } from "../../store/storySettingsStore";
import type { MediaKind, StoryMediaBank, StoryMediaItem } from "../../types/storyModel";
import { languagesOf, manifestOf, mediaBank, mediaFileOf, mediaFilePath, MEDIA_PATH, type StoryFiles } from "../../utils/storyDocument";
import { uniqueKey } from "../../utils/storyEditing";

// The media member (format section 4.7): the pictures and movies the cutscenes show. Files live under the media
// folder (settings), the source of the game's data/x64/800etcetera/movie/story/. A probe reads each file as the game's
// loader takes it (MP4 faststart H.264 + AAC 48 kHz stereo, PNG / JPEG) and its facts can be written into the item,
// as `fhm2d_tool story media --write` does; the preview plays the file in the language the captions show.

type ProbeResult = { probe: StoryMediaProbe } | { error: string };

/** The files of an item, one per language or one for all (language null). */
function itemFiles(item: StoryMediaItem): Array<{ language: string | null; file: string }> {
  return typeof item.file === "string"
    ? [{ language: null, file: item.file }]
    : Object.entries(item.file).map(([language, file]) => ({ language, file }));
}

const resultKey = (key: string, language: string | null) => `${key}|${language ?? ""}`;

/** The facts the item records from its files' probes: every file the same size and sound, the longest length. */
function factsOf(item: StoryMediaItem, results: Map<string, ProbeResult>): StoryMediaProbe {
  const probes = itemFiles(item).map(({ language, file }) => {
    const result = results.get(resultKey(item.key, language));
    if (!result) throw new Error(`media ${item.key}: ${file} was not probed`);
    if ("error" in result) throw new Error(`media ${item.key}: ${result.error}`);
    return result.probe;
  });
  const [first, ...others] = probes;
  if (!first) throw new Error(`media ${item.key} names no file`);
  if (others.some((probe) => probe.width !== first.width || probe.height !== first.height || probe.audio !== first.audio)) {
    throw new Error(`media ${item.key}: the language files differ in size or sound`);
  }
  return { ...first, frames: Math.max(...probes.map((probe) => probe.frames)) };
}

function sameFacts(item: StoryMediaItem, facts: StoryMediaProbe): boolean {
  return item.width === facts.width && item.height === facts.height && (item.frames ?? 0) === facts.frames && (item.audio ?? false) === facts.audio;
}

function Preview({ item, folder, language }: { item: StoryMediaItem; folder: string; language: string }) {
  const { t } = useTranslation("story-editor");
  let src: string;
  try {
    src = convertFileSrc(mediaFilePath(folder, mediaFileOf(item, language)));
  } catch (error: unknown) {
    return <div className="se-dock-empty">{error instanceof Error ? error.message : String(error)}</div>;
  }
  return (
    <figure className="se-media-preview">
      {item.kind === "image"
        ? <img src={src} alt={item.key} />
        : <video key={src} src={src} controls preload="metadata" />}
      <figcaption className="se-mono">{t("media.previewOf", { key: item.key, language })}</figcaption>
    </figure>
  );
}

export function MediaDock() {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const folder = useStorySettingsStore((s) => s.settings.mediaFolder);
  const bank = mediaBank(files);
  const languages = languagesOf(files);
  const language = useStoryEditorStore((s) => s.captionLanguage) ?? languages[0];
  const [results, setResults] = useState<Map<string, ProbeResult>>(new Map());
  const [probing, setProbing] = useState(false);
  const [previewKey, setPreviewKey] = useState<string | null>(null);

  if (!bank) {
    return (
      <div className="se-dock-empty">
        <p>{t("media.none")}</p>
        <button
          type="button" className="se-tool-button"
          onClick={() => useStoryEditorStore.getState().addFile(MEDIA_PATH, { format: manifestOf(files).format, kind: "media", key: "media", items: [] })}
        >
          <Plus />{t("media.create")}
        </button>
      </div>
    );
  }

  const edit = (field: string, recipe: (draft: StoryMediaBank) => void) =>
    useStoryEditorStore.getState().edit<StoryMediaBank>(MEDIA_PATH, `media:${field}`, (draft) => recipe(draft as StoryMediaBank));
  const add = (kind: MediaKind) => edit("add", (draft) => {
    const key = uniqueKey(kind === "image" ? "still" : "movie", draft.items.map((item) => item.key));
    draft.items.push({ key, kind, file: `${key}.${kind === "image" ? "png" : "mp4"}`, width: 0, height: 0, ...(kind === "movie" ? { frames: 0 } : {}) });
  });
  const setPerLanguage = (row: number, on: boolean) => edit(`${row}:file`, (draft) => {
    const item = draft.items[row];
    const first = typeof item.file === "string" ? item.file : Object.values(item.file)[0] ?? "";
    item.file = on ? Object.fromEntries(languages.map((code) => [code, first])) : first;
  });
  const probeAll = async () => {
    if (!folder) {
      toast.error(t("media.noFolder"));
      return;
    }
    setProbing(true);
    const next = new Map<string, ProbeResult>();
    for (const item of bank.items) {
      for (const { language: code, file } of itemFiles(item)) {
        try {
          next.set(resultKey(item.key, code), { probe: await probeStoryMedia(mediaFilePath(folder, file), item.kind) });
        } catch (error: unknown) {
          next.set(resultKey(item.key, code), { error: error instanceof Error ? error.message : String(error) });
        }
      }
    }
    setResults(next);
    setProbing(false);
  };
  const applyFacts = (row: number) => {
    try {
      const facts = factsOf(bank.items[row], results);
      edit(`${row}:facts`, (draft) => {
        const item = draft.items[row];
        item.width = facts.width;
        item.height = facts.height;
        if (item.kind === "movie") {
          item.frames = facts.frames;
          item.audio = facts.audio;
        }
      });
    } catch (error: unknown) {
      toast.error(error instanceof Error ? error.message : String(error));
    }
  };
  const preview = bank.items.find((item) => item.key === previewKey) ?? null;

  return (
    <div className="se-media">
      <header className="se-dock-toolbar">
        <span className="se-mono se-path" title={folder}>{folder || t("media.noFolder")}</span>
        <button type="button" className="se-tool-button" disabled={probing || bank.items.length === 0} onClick={() => void probeAll()}>
          <ScanSearch />{probing ? t("media.probing") : t("media.probe")}
        </button>
        <button type="button" className="se-tool-button" onClick={() => add("image")}><Plus />{t("media.addImage")}</button>
        <button type="button" className="se-tool-button" onClick={() => add("movie")}><Plus />{t("media.addMovie")}</button>
      </header>
      <div className="se-media-body">
        <div className="se-table-scroll">
          <table className="se-table">
            <thead>
              <tr>
                <th>{t("media.key")}</th><th>{t("media.kind")}</th><th>{t("media.file")}</th><th>{t("media.facts")}</th>
                <th>{t("media.probeResult")}</th><th aria-label={t("media.tools")} />
              </tr>
            </thead>
            <tbody>
              {bank.items.map((item, row) => {
                const perLanguage = typeof item.file !== "string";
                let probed: { facts: StoryMediaProbe | null; error: string | null } = { facts: null, error: null };
                const tried = itemFiles(item).some(({ language: code }) => results.has(resultKey(item.key, code)));
                if (tried) {
                  try {
                    probed = { facts: factsOf(item, results), error: null };
                  } catch (error: unknown) {
                    probed = { facts: null, error: error instanceof Error ? error.message : String(error) };
                  }
                }
                return (
                  <tr key={row} className={previewKey === item.key ? "se-row-active" : undefined}>
                    <td><input className="se-input se-mono" value={item.key} onChange={(e) => edit(`${row}:key`, (d) => { d.items[row].key = e.target.value; })} aria-label={t("media.key")} /></td>
                    <td>
                      <select className="se-select" data-i18n-ignore value={item.kind} onChange={(e) => edit(`${row}:kind`, (d) => { d.items[row].kind = e.target.value as MediaKind; })} aria-label={t("media.kind")}>
                        <option value="image">image</option>
                        <option value="movie">movie</option>
                      </select>
                    </td>
                    <td>
                      {typeof item.file === "string" ? (
                        <input className="se-input se-mono" value={item.file} onChange={(e) => edit(`${row}:file`, (d) => { d.items[row].file = e.target.value; })} aria-label={t("media.file")} />
                      ) : (
                        Object.entries(item.file).map(([code, file]) => (
                          <label key={code} className="se-media-language">
                            <span className="se-mono">{code}</span>
                            <input
                              className="se-input se-mono" value={file} aria-label={t("media.fileIn", { language: code })}
                              onChange={(e) => edit(`${row}:file:${code}`, (d) => { (d.items[row].file as Record<string, string>)[code] = e.target.value; })}
                            />
                          </label>
                        ))
                      )}
                      <label className="se-media-toggle">
                        <input type="checkbox" checked={perLanguage} onChange={(e) => setPerLanguage(row, e.target.checked)} />
                        {t("media.perLanguage")}
                      </label>
                    </td>
                    <td className="se-mono" data-i18n-ignore>
                      {item.width}×{item.height}{item.kind === "movie" ? ` · ${item.frames ?? 0} f${item.audio ? " · AAC" : ""}` : ""}
                    </td>
                    <td className="se-mono" data-i18n-ignore>
                      {probed.error && <span className="se-media-error">{probed.error}</span>}
                      {probed.facts && (
                        <span className={sameFacts(item, probed.facts) ? "se-media-ok" : "se-media-differs"}>
                          {probed.facts.width}×{probed.facts.height}{item.kind === "movie" ? ` · ${probed.facts.frames} f${probed.facts.audio ? " · AAC" : ""}` : ""}
                        </span>
                      )}
                    </td>
                    <td className="se-row-tools">
                      <button type="button" className="se-icon-button" disabled={!folder} onClick={() => setPreviewKey(item.key)} title={t("media.preview")} aria-label={t("media.preview")}><Eye /></button>
                      <button type="button" className="se-icon-button" disabled={!probed.facts || sameFacts(item, probed.facts)} onClick={() => applyFacts(row)} title={t("media.applyFacts")} aria-label={t("media.applyFacts")}><Check /></button>
                      <button type="button" className="se-icon-button" onClick={() => edit(`${row}:remove`, (d) => { d.items.splice(row, 1); })} title={t("media.remove")} aria-label={t("media.remove")}><Trash2 /></button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          {bank.items.length === 0 && <div className="se-dock-empty">{t("media.empty")}</div>}
        </div>
        {preview && folder && <Preview item={preview} folder={folder} language={language} />}
      </div>
    </div>
  );
}
