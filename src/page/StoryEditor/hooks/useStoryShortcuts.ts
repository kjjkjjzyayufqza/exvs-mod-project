import { useEffect } from "react";
import { toast } from "sonner";
import { useStoryEditorStore, type StoryTool } from "../store/storyEditorStore";
import type { StoryChapter } from "../types/storyModel";
import { deleteSelection, duplicateSelection } from "../utils/storyEditing";
import { storyViewport } from "../utils/viewportBridge";

// The editor's keys while its route is shown: Q / W / E / R tools, F frame the selection, Delete, Ctrl+D duplicate,
// Space play / pause, Esc clear the selection, Ctrl+S save, Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) undo / redo. Keys typed
// into a field stay with the field (Ctrl+S still saves); letter keys do nothing while the right mouse button flies
// the scene camera (W A S D Q E move it then).

const TOOL_KEYS: Record<string, StoryTool> = { q: "select", w: "move", e: "rotate", r: "scale" };

function typingInto(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}

function editSelection(change: (draft: StoryChapter, id: string) => string | null): void {
  const store = useStoryEditorStore.getState();
  const { chapterPath, selection } = store;
  if (!chapterPath || !selection || selection === "chapter") return;
  let next: string | null = null;
  store.edit<StoryChapter>(chapterPath, null, (draft) => {
    next = change(draft as StoryChapter, selection);
  });
  store.select(next);
}

function focusSelection(): void {
  const { chapterPath, selection } = useStoryEditorStore.getState();
  // A selection with no place in the scene (the chapter, an objective, a trigger) has nothing to frame.
  if (chapterPath && selection) storyViewport().focus(selection);
}

export function useStoryShortcuts(active: boolean, onSave: () => void): void {
  useEffect(() => {
    if (!active) return;
    let flying = false;
    const onPointerDown = (event: PointerEvent) => {
      if (event.button === 2) flying = true;
    };
    const onPointerUp = (event: PointerEvent) => {
      if (event.button === 2) flying = false;
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || (event.target instanceof HTMLElement && event.target.closest("[role=dialog],[role=alertdialog]"))) return;
      const key = event.key.toLowerCase();
      const ctrl = event.ctrlKey || event.metaKey;
      if (ctrl && key === "s") {
        event.preventDefault();
        onSave();
        return;
      }
      if (typingInto(event.target)) return;
      const store = useStoryEditorStore.getState();
      try {
        if (ctrl) {
          if (key === "z" && !event.shiftKey) store.undo();
          else if (key === "y" || (key === "z" && event.shiftKey)) store.redo();
          else if (key === "d") editSelection(duplicateSelection);
          else return;
          event.preventDefault();
          return;
        }
        if (event.altKey || flying) return;
        if (TOOL_KEYS[key]) store.setTool(TOOL_KEYS[key]);
        else if (key === "f") focusSelection();
        else if (event.key === "Delete") editSelection(deleteSelection);
        else if (event.key === " ") store.setPlaying(!store.playing);
        else if (event.key === "Escape") store.select(null);
        else return;
        event.preventDefault();
      } catch (error: unknown) {
        toast.error(error instanceof Error ? error.message : String(error));
      }
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("pointerup", onPointerUp, true);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("pointerup", onPointerUp, true);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [active, onSave]);
}
