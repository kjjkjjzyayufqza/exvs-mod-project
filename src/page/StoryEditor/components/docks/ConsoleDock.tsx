import { useTranslation } from "react-i18next";
import { CheckCircle2, Info, XCircle } from "lucide-react";
import { useStoryEditorStore, type StoryConsoleEntry } from "../../store/storyEditorStore";

// What the editor's commands reported (open, save, validate, lint, pack, new chapter, stage and audio errors),
// newest first.

const ICONS: Record<StoryConsoleEntry["kind"], typeof Info> = { info: Info, success: CheckCircle2, error: XCircle };

export function ConsoleDock() {
  const { t } = useTranslation("story-editor");
  const entries = useStoryEditorStore((s) => s.consoleEntries);
  if (entries.length === 0) return <div className="se-dock-empty">{t("console.empty")}</div>;
  return (
    <div className="se-dock-list" role="log">
      {[...entries].reverse().map((entry) => {
        const Icon = ICONS[entry.kind];
        return (
          <div key={entry.id} className={`se-console-entry se-console-${entry.kind}`}>
            <div className="se-console-head">
              <Icon />
              <time>{new Date(entry.time).toLocaleTimeString()}</time>
              <b>{entry.title}</b>
            </div>
            {entry.lines.length > 0 && <pre className="se-console-lines">{entry.lines.join("\n")}</pre>}
          </div>
        );
      })}
    </div>
  );
}
