import type { StoryAction } from "../types/storyModel";

/** A one-line summary of a trigger action for the hierarchy and the sequencer. */
export function actionLabel(action: StoryAction): string {
  switch (action.op) {
    case "wait": return `wait ${action.frames}`;
    case "voice.play": return `voice ${action.line}${action.actor ? ` (${action.actor})` : ""}`;
    case "voice.pool": return `voice pool ${(action.lines ?? []).length}`;
    case "camera.shot": {
      const subject = action.actor ?? `place ${action.at?.area ?? JSON.stringify(action.at?.pos)}`;
      const traits = [action.orbit ? "orbit" : "", action.to ? "to" : "", action.lookAt ? "lookAt" : "", action.fixed ? "fixed" : "", action.roll ? "roll" : ""].filter(Boolean);
      return `camera ${subject} ${action.frames}f${traits.length ? ` ${traits.join(" ")}` : ""}`;
    }
    case "sound.mix": return `mix ${action.bus} ${(action.db ?? 0) > 0 ? "+" : ""}${action.db} dB${action.frames ? ` / ${action.frames}f` : ""}`;
    case "sound.reset": return `mix reset ${action.bus ?? "all"}`;
    case "camera.shake": return `shake ${action.amplitude}`;
    case "screen.fade": return `fade ${action.color} ${action.alpha ?? 1000}‰`;
    case "screen.fadeIn": return `fade in ${action.frames}f`;
    case "caption.show": return `caption ${action.text}`;
    case "actor.perform": return `perform ${action.actor}${action.target ? ` → ${action.target}` : ""}`;
    case "stage.hold": return `hold ${action.frames}f`;
    case "message.show": return `message ${action.text}`;
    case "sfx.play": return `sfx ${action.sfx}`;
    default: {
      const subject = action.actor ?? action.actors?.join(",") ?? action.objective ?? action.flag ?? action.timer ?? action.text ?? action.phase ?? action.pool ?? "";
      return `${action.op}${subject ? ` ${subject}` : ""}`;
    }
  }
}
