import type { SsbhModelPreviewInstance, SkelDataJson } from "@/components/ssbh-model-preview/types";
import { fileName } from "@/page/MiscTools/components/motion-workspace/plan";
import type { Motion } from "./library";

export function describeParts(instances: readonly SsbhModelPreviewInstance[]) {
  const hasBody = instances.some(i => /_body_/i.test(i.displayLabel));
  return instances.map((instance, index) => {
    const stem = instance.displayLabel.replace(/\.numdlb$/i, "");
    const body = hasBody ? /_body_/i.test(stem) : index === 0;
    const name = stem.split(/_(?:body|wep|parts?)_/i).at(-1) || stem;
    const bones = (instance.bundle.skel as SkelDataJson | null)?.bones?.map(bone => bone.name) ?? [];
    return { instance, id: instance.id, body, name, bones };
  });
}

export type Part = ReturnType<typeof describeParts>[number];

// A matching filename alone is insufficient for ambiguous mounts. Keep them manual.
export function suggestMounts(host: Part, parts: Part[]) {
  const anchors = host.bones.filter(name => /^ath_/i.test(name));
  return parts.flatMap(part => {
    if (part.body) return [];
    const shared = anchors.filter(name => part.bones.includes(name));
    const token = part.name.toLowerCase().replace(/00$/, "");
    const candidates = shared.length ? shared : anchors.filter(name =>
      name.toLowerCase().replace(/^ath_/, "").replace(/_[lr]$/, "") === token);
    if (candidates.length !== 1) return [];
    const parentBoneName = candidates[0];
    const childBoneName = shared[0] ?? part.bones.find(name => name.toLowerCase() === token + "_root") ??
      part.bones.find(name => /^(?:stick|grip|backpack_root|gbl_rt)$/i.test(name));
    if (!childBoneName) return [];
    return [{ id: "ob-" + host.id + "-" + part.id, parentInstanceId: host.id, parentBoneName,
      childInstanceId: part.id, childBoneName }];
  });
}

export function groupClips(parts: Part[], clips: Motion[], bodyId: string | undefined) {
  const groups = new Map<string, Motion[]>();
  const body = parts.find(p => p.body && p.id === bodyId) ?? parts.find(p => p.body);
  const equipment = parts.filter(p => !p.body && p.instance.bundle.skelPath);
  for (const clip of clips) {
    let part = body;
    if (/^[4-7]\d{2}[a-z0-9]+_/i.test(fileName(clip.source))) {
      const matches = equipment.filter(p => clip.label.toLowerCase().startsWith(p.name.toLowerCase() + "_"));
      part = matches.length === 1 ? matches[0] : undefined;
    }
    const key = part?.id ?? "";
    const entries = groups.get(key) ?? [];
    entries.push(clip);
    groups.set(key, entries);
  }
  return groups;
}
