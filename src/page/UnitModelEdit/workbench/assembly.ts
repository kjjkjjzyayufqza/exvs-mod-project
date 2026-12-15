import type { PreviewModelAttachment } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { Task } from "./exporter";
import type { Form } from "./forms";
import type { Motion } from "./library";
import { resolveLinks, type Choices } from "./linkage";
import type { Part } from "./parts";

export type AssemblySource = {
  form: Form;
  choices: Choices;
  manual: readonly PreviewModelAttachment[];
};
type Mount = { parent: number; hostBone: string; guestBone: string; path: string };
export type Assembly = { form: string; body: string; mounts: Mount[] };

// The preview can only reference files in this batch. An unchecked companion
// uses the checked static part, never an unrelated take or an extra export.
export function assemblyFor(source: AssemblySource, parts: Part[], groups: Map<string, Motion[]>,
  tasks: Task[], host: Task): Assembly {
  const { form, choices, manual } = source;
  const rows = resolveLinks(form, parts, groups, host.clip, choices, manual);
  const indices = new Map([[form.body.id, 0]]);
  const mounts: Mount[] = [];
  for (const parentIsBody of [true, false]) {
    for (const { active, part, link, repeats, companion } of rows) {
      if (!active || !link || (link.parentInstanceId === form.body.id) !== parentIsBody) continue;
      const parent = indices.get(link.parentInstanceId);
      if (parent === undefined) continue;
      const files = tasks.filter(t => t.part?.id === part.id);
      const child = files.find(t => t.clip?.path === companion?.path) ?? files.find(t => !t.clip);
      if (!child) continue;
      for (const socket of [link, ...repeats]) {
        indices.set(socket.childInstanceId, mounts.length + 1);
        mounts.push({ parent, hostBone: socket.parentBoneName, guestBone: socket.childBoneName, path: child.path });
      }
    }
  }
  return { form: form.name, body: host.path, mounts };
}
