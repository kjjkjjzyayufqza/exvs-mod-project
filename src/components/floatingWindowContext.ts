import { createContext } from "react";

/**
 * True inside a floating Rnd window (AppRndModalShell / SceneEditRndModalShell). Floating windows sit on
 * --z-modal-nested, above page dialogs (--z-modal), so a dialog opened from inside one must rise to
 * --z-popover-elevated or it opens behind the window that launched it.
 */
export const InsideFloatingWindow = createContext(false);
