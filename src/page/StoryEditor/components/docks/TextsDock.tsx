import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import type { StoryTextTable } from "../../types/storyModel";
import { languagesOf, textPath, type StoryFiles } from "../../utils/storyDocument";

// Every text key of the pack in every language, side by side: edit in place, add a key to all languages at once,
// remove a key from all of them. A key the chapters still use is caught by the validator.

const KEY_PATTERN = /^\S+$/;

export function TextsDock() {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files) as StoryFiles;
  const [filter, setFilter] = useState("");
  const [newKey, setNewKey] = useState("");
  const languages = languagesOf(files);
  const missing = languages.map(textPath).filter((path) => !files[path]);
  if (missing.length > 0) return <div className="se-dock-empty">{t("texts.missing", { files: missing.join(", ") })}</div>;
  const tables = languages.map((language) => ({ language, path: textPath(language), table: files[textPath(language)].data as StoryTextTable }));
  const keys = [...new Set(tables.flatMap(({ table }) => Object.keys(table.strings)))];
  const needle = filter.trim().toLowerCase();
  const shown = needle
    ? keys.filter((key) => key.toLowerCase().includes(needle) || tables.some(({ table }) => (table.strings[key] ?? "").toLowerCase().includes(needle)))
    : keys;
  const store = useStoryEditorStore.getState;
  const setText = (path: string, key: string, value: string) => {
    store().edit<StoryTextTable>(path, `text:${key}`, (draft) => {
      draft.strings[key] = value;
    });
  };
  const addKey = () => {
    const key = newKey.trim();
    if (!KEY_PATTERN.test(key)) {
      toast.error(t("texts.badKey"));
      return;
    }
    if (keys.includes(key)) {
      toast.error(t("texts.keyExists", { key }));
      return;
    }
    store().editFiles(tables.map(({ path }) => path), (drafts) => {
      for (const draft of Object.values(drafts)) (draft as StoryTextTable).strings[key] = "";
    });
    setNewKey("");
    setFilter(key);
  };
  const removeKey = (key: string) => {
    store().editFiles(tables.map(({ path }) => path), (drafts) => {
      for (const draft of Object.values(drafts)) delete (draft as StoryTextTable).strings[key];
    });
  };
  return (
    <div className="se-texts">
      <div className="se-dock-toolbar">
        <input className="se-input" placeholder={t("texts.filter")} value={filter} onChange={(e) => setFilter(e.target.value)} aria-label={t("texts.filter")} />
        <span className="se-dock-count">{t("texts.count", { shown: shown.length, total: keys.length })}</span>
        <input className="se-input" placeholder={t("texts.newKey")} value={newKey} onChange={(e) => setNewKey(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") addKey(); }} aria-label={t("texts.newKey")} />
        <button type="button" className="se-tool-button" onClick={addKey}><Plus />{t("texts.add")}</button>
      </div>
      <div className="se-table-scroll">
        <table className="se-table">
          <thead>
            <tr>
              <th>{t("texts.key")}</th>
              {tables.map(({ language }) => <th key={language}>{language}</th>)}
              <th aria-label={t("texts.remove")} />
            </tr>
          </thead>
          <tbody>
            {shown.map((key) => (
              <tr key={key}>
                <td className="se-mono">{key}</td>
                {tables.map(({ language, path, table }) => (
                  <td key={language}>
                    <textarea
                      data-i18n-ignore
                      className={`se-input se-cell ${table.strings[key] === undefined || table.strings[key] === "" ? "se-invalid" : ""}`}
                      rows={1} value={table.strings[key] ?? ""} aria-label={`${key} ${language}`}
                      onChange={(e) => setText(path, key, e.target.value)}
                    />
                  </td>
                ))}
                <td>
                  <button type="button" className="se-icon-button" onClick={() => removeKey(key)} title={t("texts.remove")} aria-label={t("texts.remove")}><Trash2 /></button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
