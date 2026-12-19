import { useState } from "react";
import { useTranslation } from "react-i18next";
import { BookOpen, FilePlus2, Layers } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { newStoryChapter, openStorySource } from "@/services/storyEditor/storyEditorService";
import { changedPaths, useStoryEditorStore } from "../store/storyEditorStore";
import { chapterPathByKey, languagesOf, seriesList, storyMap, textOf, type StoryFiles } from "../utils/storyDocument";
import type { StoryChapter } from "../types/storyModel";

// Series -> stories -> chapters of the open source tree; a chapter opens in the workspace. A new chapter is written by
// the story pack template (story_pack::new_chapter) into the saved tree, so unsaved changes are saved first.

const TEMPOS = ["blitz", "standard", "siege", "duel", "escort", "pursuit", "prologue"];

function NewChapterDialog({ open, onOpenChange, stories }: { open: boolean; onOpenChange: (open: boolean) => void; stories: string[] }) {
  const { t } = useTranslation("story-editor");
  const [key, setKey] = useState("");
  const [story, setStory] = useState(stories[0] ?? "");
  const [tempo, setTempo] = useState("standard");
  const [busy, setBusy] = useState(false);
  const keyOk = /^[a-z0-9._]+$/.test(key);
  const create = async () => {
    const state = useStoryEditorStore.getState();
    if (!state.root) return;
    if (changedPaths(state.files).length) {
      toast.error(t("story.saveFirst"));
      return;
    }
    setBusy(true);
    try {
      const report = await newStoryChapter(state.root, key, story, tempo);
      state.log("success", t("story.created", { chapter: report.chapter }), [report.file, t("story.textsAdded", { count: report.textsAdded })]);
      state.load(await openStorySource(state.root));
      useStoryEditorStore.getState().openChapter(`chapters/${report.chapter}.json`);
      onOpenChange(false);
    } catch (error: unknown) {
      const message = error instanceof Error ? error.message : String(error);
      state.log("error", t("story.newChapter"), [message]);
      toast.error(message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="se-dialog">
        <DialogHeader><DialogTitle>{t("story.newChapter")}</DialogTitle></DialogHeader>
        <div className="se-dialog-form">
          <label>{t("story.chapterKey")}
            <input data-i18n-ignore className={`se-input ${key && !keyOk ? "se-invalid" : ""}`} value={key} placeholder="age.flit.ch02" onChange={(event) => setKey(event.target.value)} />
          </label>
          <label>{t("story.story")}
            <select className="se-input" value={story} onChange={(event) => setStory(event.target.value)}>
              {stories.map((entry) => <option key={entry} value={entry}>{entry}</option>)}
            </select>
          </label>
          <label>{t("story.tempo")}
            <select className="se-input" value={tempo} onChange={(event) => setTempo(event.target.value)}>
              {TEMPOS.map((entry) => <option key={entry} value={entry}>{entry}</option>)}
            </select>
          </label>
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>{t("common.cancel")}</Button>
          <Button disabled={busy || !keyOk || !story} onClick={create}>{t("story.create")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export function StoryNavigator() {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const chapterPath = useStoryEditorStore((s) => s.chapterPath);
  const [dialog, setDialog] = useState(false);
  if (!files["story.json"]) return <div className="se-empty-pane">{t("story.empty")}</div>;
  const language = languagesOf(files)[0];
  const stories = storyMap(files);
  const chapters = chapterPathByKey(files);
  return (
    <div className="se-navigator">
      <div className="se-nav-tools">
        <Button size="sm" variant="ghost" onClick={() => setDialog(true)}><FilePlus2 />{t("story.newChapter")}</Button>
      </div>
      {seriesList(files).map((series) => (
        <section key={series.key} className="se-nav-series">
          <h3><Layers />{textOf(files, language, series.title) ?? series.key}</h3>
          {series.stories.map((storyKey) => {
            const story = stories.get(storyKey);
            return (
              <div key={storyKey} className="se-nav-story">
                <h4><BookOpen />{(story && textOf(files, language, story.title)) ?? storyKey}</h4>
                <ol>
                  {(story?.chapters ?? []).map((chapterKey, index) => {
                    const path = chapters.get(chapterKey);
                    const chapter = path ? (files[path].data as StoryChapter) : null;
                    return (
                      <li key={chapterKey}>
                        <button
                          type="button" disabled={!path}
                          className={`se-nav-chapter ${path === chapterPath ? "se-selected" : ""}`}
                          onClick={() => path && useStoryEditorStore.getState().openChapter(path)}
                        >
                          <span className="se-nav-index">{String(index + 1).padStart(2, "0")}</span>
                          <span className="se-nav-name">{(chapter && textOf(files, language, chapter.title)) ?? chapterKey}</span>
                          <span className="se-row-detail">{path ? chapterKey : t("story.missing")}</span>
                        </button>
                      </li>
                    );
                  })}
                </ol>
              </div>
            );
          })}
        </section>
      ))}
      {dialog && <NewChapterDialog open={dialog} onOpenChange={setDialog} stories={[...stories.keys()]} />}
    </div>
  );
}
