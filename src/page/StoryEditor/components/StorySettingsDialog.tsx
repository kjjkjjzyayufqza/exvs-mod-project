import { useTranslation } from "react-i18next";
import { FolderOpen, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { pickPath } from "@/lib/dialogPathMemory";
import { useStorySettingsStore, type StoryEditorSettings } from "../store/storySettingsStore";

// The Story Editor's paths (kept in the app config under "storyEditor"): the pack output, the WAV folder voice
// lines are heard from, the UI-kit parts folder the preview HUD draws its plates from, the media folder the cutscenes'
// pictures and movies come from, and the stage pack folder chosen for each map hash.

// The story source folder is not here: it is the folder opened last (toolbar Open), forgotten when it is gone.
type PathField = "packOutput" | "wavFolder" | "uiPartsFolder" | "mediaFolder";

// Folders all: `story pack` writes <key>/, <key>_structure.json and 0x<pack id>.fhm2d into the pack output.
const FIELDS: PathField[] = ["packOutput", "wavFolder", "uiPartsFolder", "mediaFolder"];

export function StorySettingsDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation("story-editor");
  const settings = useStorySettingsStore((s) => s.settings);
  const save = (patch: Partial<StoryEditorSettings>) => {
    useStorySettingsStore.getState().update(patch).catch((error: unknown) => toast.error(error instanceof Error ? error.message : String(error)));
  };
  const pick = async (field: PathField) => {
    const picked = await pickPath({ key: `story-editor-${field}`, kind: "folder", title: t(`settings.${field}`) });
    if (picked) save({ [field]: picked });
  };
  const pickStage = async (hash: string) => {
    const picked = await pickPath({ key: "story-editor-stage-folder", kind: "folder", title: t("viewport.pickStageTitle", { map: hash }) });
    if (picked) save({ stageFolders: { ...settings.stageFolders, [hash]: picked } });
  };
  const removeStage = (hash: string) => {
    const next = { ...settings.stageFolders };
    delete next[hash];
    save({ stageFolders: next });
  };
  const stages = Object.entries(settings.stageFolders).sort(([a], [b]) => a.localeCompare(b));
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="se-dialog se-settings">
        <DialogHeader>
          <DialogTitle>{t("settings.title")}</DialogTitle>
          <DialogDescription>{t("settings.description")}</DialogDescription>
        </DialogHeader>
        <div className="se-settings-grid">
          {FIELDS.map((field) => (
            <div key={field} className="se-settings-row">
              <label htmlFor={`se-setting-${field}`}>{t(`settings.${field}`)}</label>
              <input id={`se-setting-${field}`} className="se-input se-mono" value={settings[field]} onChange={(e) => save({ [field]: e.target.value })} spellCheck={false} />
              <button type="button" className="se-icon-button" onClick={() => void pick(field)} aria-label={t("settings.browse")} title={t("settings.browse")}><FolderOpen /></button>
            </div>
          ))}
        </div>
        <h3 className="se-settings-heading">{t("settings.stageFolders")}</h3>
        {stages.length === 0 && <p className="se-dock-empty">{t("settings.noStages")}</p>}
        <div className="se-settings-grid">
          {stages.map(([hash, folder]) => (
            <div key={hash} className="se-settings-row">
              <span className="se-mono">{hash}</span>
              <span className="se-mono se-path" title={folder}>{folder}</span>
              <span className="se-row-tools">
                <button type="button" className="se-icon-button" onClick={() => void pickStage(hash)} aria-label={t("settings.browse")} title={t("settings.browse")}><FolderOpen /></button>
                <button type="button" className="se-icon-button" onClick={() => removeStage(hash)} aria-label={t("settings.remove")} title={t("settings.remove")}><Trash2 /></button>
              </span>
            </div>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
