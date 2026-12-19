import type { CameraView } from "../sim/directorCamera";

// The scene viewport registers these while it is mounted, so the inspector, the hierarchy and the shortcuts can ask
// for its camera, pilot it to a shot's framing and frame a point.

export interface StoryViewportApi {
  /** The scene camera now: eye, look-at point (the orbit target) and vertical field of view. */
  view: () => CameraView;
  /** Moves the scene camera to a view (pilot / look through a shot). */
  pilot: (view: CameraView) => void;
  /** Frames a selection where the scene shows it (a unit where it stands) from the current direction; false when the
   * selection has no place in the scene. */
  focus: (id: string) => boolean;
}

let api: StoryViewportApi | null = null;

export function registerStoryViewport(next: StoryViewportApi | null): void {
  api = next;
}

export function storyViewportMounted(): boolean {
  return api !== null;
}

export function storyViewport(): StoryViewportApi {
  if (!api) throw new Error("the Story Editor viewport is not mounted");
  return api;
}
