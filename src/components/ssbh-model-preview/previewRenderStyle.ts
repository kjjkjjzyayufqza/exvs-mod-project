/** Physical PBR preview vs stylized look inspired by cortiz2894/stylized-components (bloom + warm lights). */
/**
 * "anime" is the hand-tuned cel shading that predates the renderer port.
 * "exvs2" is the reconstructed Over Boost deferred pipeline.
 */
export type PreviewRenderStyle = "standard" | "anime" | "exvs2";

/** Deferred EXVS2 pipeline — default for Unit Model Editor and Scene Editor viewports. */
export const DEFAULT_EDITOR_PREVIEW_RENDER_STYLE: PreviewRenderStyle = "exvs2";
