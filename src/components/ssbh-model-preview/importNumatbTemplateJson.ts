import { open } from "@tauri-apps/plugin-dialog";
import { readTextFile } from "@tauri-apps/plugin-fs";
import { toast } from "sonner";
import { parseNumatbProfilesJsonText } from "./copyNumatbProfilesJson";
import { useDaeSsbhSessionStore } from "./store/daeSsbhSessionStore";

/** Loads one Maya + Nust + numdlb template JSON into the convert/replace session. */
export async function importNumatbTemplateJsonFile(): Promise<boolean> {
  try {
    const selected = await open({
      directory: false,
      multiple: false,
      filters: [{ name: "JSON", extensions: ["json"] }],
      title: "Import Maya, Nust, and numdlb template JSON",
    });
    if (typeof selected !== "string" || !selected.trim()) {
      return false;
    }
    const raw = await readTextFile(selected.trim());
    const payload = parseNumatbProfilesJsonText(raw);
    useDaeSsbhSessionStore.getState().applyImportedNumatbTemplate({
      mayaFile: payload.mayaProfile,
      nustFile: payload.nustProfile,
      mirrorTexturePathsAcrossProfiles: payload.mirrorTexturePathsAcrossProfiles,
      numdlbEntries: payload.numdlbMaterialMappings,
    });
    const mappingCount = payload.numdlbMaterialMappings?.length ?? 0;
    const numdlbNote = mappingCount > 0 ? ` and ${mappingCount} numdlb mapping${mappingCount === 1 ? "" : "s"}` : "";
    toast.success(
      payload.modelName
        ? `Imported template for "${payload.modelName}"${numdlbNote}`
        : `Imported NUMATB template${numdlbNote}`,
    );
    return true;
  } catch (error) {
    toast.error(String(error));
    return false;
  }
}
