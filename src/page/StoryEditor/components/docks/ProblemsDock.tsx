import { useTranslation } from "react-i18next";
import { AlertTriangle, CheckCircle2, Loader2 } from "lucide-react";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { chapterPathByKey, type StoryFiles } from "../../utils/storyDocument";
import { CHAPTER_SELECTION } from "../../utils/storySelection";

// The Rust validator's problems on the unsaved tree. A problem inside a chapter opens that chapter and selects the
// actor / objective / trigger it names (an area problem names its area in the message).

const CHAPTER_AT = /^chapter (\S+)(?: (actor|objective|trigger) (\S+))?/;
const AREA_MESSAGE = /^area (\S+):/;

function targetOf(at: string, message: string): { chapter: string; selection: string } | null {
  const match = CHAPTER_AT.exec(at);
  if (!match) return null;
  if (match[2]) return { chapter: match[1], selection: `${match[2]}:${match[3]}` };
  const area = AREA_MESSAGE.exec(message);
  return { chapter: match[1], selection: area ? `area:${area[1]}` : CHAPTER_SELECTION };
}

export function ProblemsDock() {
  const { t } = useTranslation("story-editor");
  const problems = useStoryEditorStore((s) => s.problems);
  const validating = useStoryEditorStore((s) => s.validating);
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const chapters = chapterPathByKey(files);
  const go = (at: string, message: string) => {
    const target = targetOf(at, message);
    const path = target ? chapters.get(target.chapter) : undefined;
    if (!target || !path) return;
    const store = useStoryEditorStore.getState();
    if (store.chapterPath !== path) store.openChapter(path);
    store.select(target.selection);
  };
  return (
    <div className="se-dock-list" role="list">
      <div className="se-dock-status">
        {validating ? <Loader2 className="se-spin" /> : problems.length === 0 ? <CheckCircle2 className="se-ok" /> : <AlertTriangle className="se-bad" />}
        {validating ? t("problems.validating") : t("problems.count", { count: problems.length })}
      </div>
      {problems.map((problem, index) => {
        const target = targetOf(problem.at, problem.message);
        const reachable = target !== null && chapters.has(target.chapter);
        return (
          <button key={index} type="button" role="listitem" className="se-problem-row" disabled={!reachable} onClick={() => go(problem.at, problem.message)}>
            <span className="se-problem-at">{problem.at}</span>
            <span className="se-problem-message">{problem.message}</span>
          </button>
        );
      })}
    </div>
  );
}
