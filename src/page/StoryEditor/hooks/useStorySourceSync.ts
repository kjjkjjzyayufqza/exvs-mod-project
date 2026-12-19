import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { toast } from "sonner";
import {
  readStoryMembers, storySourceExists, unwatchStorySource, watchStorySource,
  STORY_SOURCE_CHANGED_EVENT, STORY_WATCH_ERROR_EVENT, type StorySourceChanged,
} from "@/services/storyEditor/storyEditorService";
import { changedPaths, useStoryEditorStore } from "../store/storyEditorStore";
import { useStorySettingsStore } from "../store/storySettingsStore";
import { errorText } from "../utils/storyCommands";

// Keeps the open page and the source folder in step: what another tool or an agent writes into the folder comes into
// the page by itself (a file the page holds unsaved edits of is kept and reported; the next save asks). The page's
// own saves come back as the same text and only confirm the sha. A source folder that disappears is forgotten (the
// page closes it when nothing is unsaved).

const HEADER_FILE = "story.json";

export function useStorySourceSync(root: string | null): void {
  const { t } = useTranslation("story-editor");
  const translate = useRef(t);
  useEffect(() => {
    translate.current = t;
  }, [t]);

  useEffect(() => {
    if (!root) return;
    let disposed = false;
    const unlisten: UnlistenFn[] = [];
    const report = (title: string, error: unknown) => {
      const text = errorText(error);
      useStoryEditorStore.getState().log("error", title, [text]);
      toast.error(text);
    };

    const sourceGone = async () => {
      if (await storySourceExists(root)) return false;
      const store = useStoryEditorStore.getState();
      await useStorySettingsStore.getState().update({ sourceRoot: "" });
      const dirty = changedPaths(store.files);
      if (dirty.length > 0) {
        store.log("error", translate.current("sync.goneDirty", { root }), dirty);
        toast.error(translate.current("sync.goneDirty", { root }));
        return true;
      }
      store.unload();
      store.log("info", translate.current("sync.gone", { root }));
      toast.warning(translate.current("sync.gone", { root }));
      return true;
    };

    const take = async (paths: string[]) => {
      if (paths.includes(HEADER_FILE) && (await sourceGone())) return;
      const disk = await readStoryMembers(root, paths);
      if (disposed || useStoryEditorStore.getState().root !== root) return;
      const store = useStoryEditorStore.getState();
      const result = store.applyDisk(disk);
      const say = translate.current;
      if (result.taken.length > 0) {
        store.log("info", say("sync.taken", { count: result.taken.length }), result.taken);
        toast.info(say("sync.taken", { count: result.taken.length }), { id: "story-sync-taken" });
      }
      if (result.kept.length > 0) {
        store.log("error", say("sync.kept", { count: result.kept.length }), result.kept);
        toast.warning(say("sync.kept", { count: result.kept.length }), { id: "story-sync-kept" });
      }
      if (result.invalid.length > 0) {
        store.log("error", say("sync.invalid", { count: result.invalid.length }), result.invalid.map((entry) => `${entry.path}: ${entry.error}`));
      }
    };

    // A listener or the watch that arrives after the cleanup ran is ended at once.
    const keep = (stop: UnlistenFn) => {
      if (disposed) stop();
      else unlisten.push(stop);
    };
    (async () => {
      keep(await listen<StorySourceChanged>(STORY_SOURCE_CHANGED_EVENT, (event) => {
        if (event.payload.root !== root) return;
        take(event.payload.paths).catch((error: unknown) => report(translate.current("sync.failed"), error));
      }));
      keep(await listen<string>(STORY_WATCH_ERROR_EVENT, (event) => report(translate.current("sync.watchError"), event.payload)));
      if (disposed) return;
      await watchStorySource(root);
      if (disposed) await unwatchStorySource(root);
    })().catch((error: unknown) => report(translate.current("sync.watchError"), error));

    return () => {
      disposed = true;
      for (const stop of unlisten.splice(0)) stop();
      unwatchStorySource(root).catch((error: unknown) => report(translate.current("sync.watchError"), error));
    };
  }, [root]);
}
