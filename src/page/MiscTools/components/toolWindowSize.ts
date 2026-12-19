/** Share of the app window a large MiscTools floating window opens at. */
export const TOOL_WINDOW_FRACTION = 0.9;

/** Floating window size for a large MiscTools tool: 90% of the app window, never below the given minimum. */
export function toolWindowDimensions(minWidth: number, minHeight: number) {
  return {
    width: Math.max(minWidth, Math.round(window.innerWidth * TOOL_WINDOW_FRACTION)),
    height: Math.max(minHeight, Math.round(window.innerHeight * TOOL_WINDOW_FRACTION)),
    minWidth,
    minHeight,
  };
}
