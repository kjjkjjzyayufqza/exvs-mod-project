import { useEffect } from "react";
import { validateStorySource } from "@/services/storyEditor/storyEditorService";
import { useStoryEditorStore } from "../store/storyEditorStore";
import { memberTexts } from "../utils/storyDocument";

// The Rust story pack validator on the editor's buffers, a short while after the last change.
const VALIDATE_DELAY_MS = 400;

export function useStoryValidation(): void {
  const root = useStoryEditorStore((s) => s.root);
  const revision = useStoryEditorStore((s) => s.revision);
  useEffect(() => {
    if (!root) return;
    let cancelled = false;
    const { setValidating, setProblems, log } = useStoryEditorStore.getState();
    setValidating(true);
    const timer = window.setTimeout(() => {
      validateStorySource(root, memberTexts(useStoryEditorStore.getState().files))
        .then((problems) => {
          if (!cancelled) setProblems(problems, false);
        })
        .catch((error: unknown) => {
          if (cancelled) return;
          const message = error instanceof Error ? error.message : String(error);
          setProblems([{ at: "", message }], false);
          log("error", "validate", [message]);
        });
    }, VALIDATE_DELAY_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [root, revision]);
}
