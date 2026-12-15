import type { PreviewModelAttachment } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { JnttblEntryRow } from "@/components/ssbh-model-preview/jnttblIoService";
import { mount, suggestMounts, unique, type Part } from "./parts";

// V2 loadout branches from the local OB source. Resolve each record against
// the current SHL model IDs and the body JNTT table at open time.
type Slot = [number, number];
const rifle: Slot = [3226117891, 0x19];
const assaultWeapons: Slot[] = [[1723864998, 0x19], [1394472308, 0x18]];
const forearms: Slot[] = [[4230749567, 0xaccfa565], [1696943301, 0x56c09806]];
const assault: Slot[] = [
  [4260263752, 0xad0dcf52], [1692870386, 0x5702f231], ...forearms,
  [4184017914, 0xa980b3e0], [1617582656, 0x538f8e83],
  [1812168274, 0xfb4e9c67], [4111085544, 0x6247cddd], [1221017057, 0xe2bd42ae],
];
const buster: Slot[] = [
  [3601049666, 0x7cd9d70d], [4289251601, 0xaf4b710b], [1721866411, 0x55444c68],
  ...forearms, [2798214349, 0x0cb32382], [732103810, 0xfb4e9c67], [2997507384, 0x6247cddd],
];
const loadouts: [string, string, Slot[]][] = [
  ['v2', 'V2', [rifle]],
  ['v2a', 'V2A', [...assaultWeapons, ...assault]],
  ['v2b', 'V2B', [rifle, ...buster]],
  ['v2ab', 'V2AB', [...assaultWeapons, ...assault, ...buster]],
];

export type Form = { id: string; name: string; body: Part; mounts: PreviewModelAttachment[] };

export function previewForms(parts: Part[], unitId?: number, joints: JnttblEntryRow[] = []): Form[] {
  const bodies = parts.filter(p => p.body).sort((a, b) =>
    Number(b.primary) - Number(a.primary) || Number(b.name === "normal") - Number(a.name === "normal"));
  return bodies.flatMap(body => {
    if (unitId === 5001001 && body.modelIds.includes(886733001)) {
      const profiles = loadouts.map(([id, name, slots]) => {
        const mounts = new Map<string, PreviewModelAttachment>();
        for (const [model, hash] of slots) {
          const child = unique(parts.filter(p => !p.body && p.modelIds.includes(model)));
          const joint = unique(joints.filter(j => j.hashId === hash));
          const bone = joint && body.bones[joint.boneIndex];
          if (!child || !bone || !unique(child.bones.filter(b => b === "STICK")) ||
            !unique(body.bones.filter(b => b === bone))) return undefined;
          mounts.set(child.id + "/" + bone, mount(body, child, bone, "STICK"));
        }
        return { id: body.id + "/" + id, name, body, mounts: [...mounts.values()] };
      });
      if (profiles.every((f): f is Form => !!f)) return profiles;
    }
    return [{ id: body.id, name: body.name, body, mounts: suggestMounts(body, parts) }];
  });
}
