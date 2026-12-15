import type { MeshDataJson, SsbhModelPreviewInstance, SkelDataJson } from "@/components/ssbh-model-preview/types";
import type { ShlRecord } from "@/components/ssbh-model-preview/shlIoService";
import type { PreviewModelAttachment } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { fileName } from "@/page/MiscTools/components/motion-workspace/plan";
import type { Motion } from "./library";

export function unique<T>(values: T[]) {
  return values.length === 1 ? values[0] : undefined;
}

export function describeParts(instances: readonly SsbhModelPreviewInstance[], folders: string[] = [], records: ShlRecord[] = []) {
  const rows = instances.map(instance => {
    const stem = instance.displayLabel.replace(/\.numdlb$/i, "");
    const slots = records.filter(r => folders[r.folderIndex]?.toLowerCase() === stem.toLowerCase());
    const name = stem.split(/_(?:body|wep|parts?)_/i).at(-1) || stem;
    const bones = (instance.bundle.skel as SkelDataJson | null)?.bones?.map(bone => bone.name) ?? [];
    const weighted = new Set<string>();
    for (const obj of (instance.bundle.mesh as MeshDataJson | null)?.objects ?? []) {
      if (obj.parent_bone_name) weighted.add(obj.parent_bone_name);
      for (const inf of obj.bone_influences ?? []) if (inf.vertex_weights?.length) weighted.add(inf.bone_name);
    }
    const primary = slots.some(r => r.modelType === 0 && r.folderIndex === 0);
    const body = /(?:^|_)body_/i.test(stem) || slots.some(r => r.modelType === 0 || r.modelType === 5);
    return { instance, id: instance.id, body, name, bones, weighted, primary, modelIds: slots.map(r => r.modelId) };
  });
  if (rows.length && !rows.some(r => r.body)) rows[0].body = true;
  return rows;
}

export type Part = ReturnType<typeof describeParts>[number];

export function mount(host: Part, part: Part, parentBoneName: string, childBoneName: string): PreviewModelAttachment {
  return { id: "ob-" + host.id + "-" + part.id, parentInstanceId: host.id, parentBoneName,
    childInstanceId: part.id, childBoneName };
}

export function guestAnchor(part: Part) {
  const role = part.name.toLowerCase().replace(/00$/, "");
  for (const token of [role + "_root", "backpack_root", "grip", "stick", "gbl_rt"]) {
    const name = unique(part.bones.filter(b => b.toLowerCase() === token));
    if (name) return name;
  }
}

export function suggestMounts(host: Part, parts: Part[]) {
  const anchors = host.bones.filter(name => /^ath_/i.test(name) && !host.weighted.has(name));
  return parts.flatMap(part => {
    if (part.body) return [];
    const shared = anchors.filter(name => part.bones.includes(name) && !part.weighted.has(name));
    const token = part.name.toLowerCase().replace(/00$/, "");
    const candidates = shared.length ? shared : anchors.filter(name => {
      const key = name.toLowerCase().replace(/^ath_/, "").replace(/_[lr]$/, "");
      return key === token || key === part.name.toLowerCase() ||
        (key === "sheild" && token === "shield") || (key === "mlaunc" && token === "mlauncher");
    });
    if (!candidates.length && host.bones.includes("TE_R") && /^(?:brifle|bsaber|mlauncher)$/.test(token)) {
      candidates.push(anchors.includes("ATH_TE_R") ? "ATH_TE_R" : "TE_R");
    }
    const parent = unique(candidates);
    const child = shared.length ? unique(part.bones.filter(b => b === parent)) : guestAnchor(part);
    return parent && child ? [mount(host, part, parent, child)] : [];
  });
}

// Match the native NUANMB loader: exact name first, then an unambiguous
// namespace-free name. Two transforms must never write the same bone.
function rigMatcher(part: Part) {
  const exact = new Map<string, number>(), short = new Map<string, number>();
  const suffix = (name: string) => name.split(/[|:]/).at(-1)!;
  part.bones.forEach((name, i) => {
    exact.set(name, exact.has(name) ? -1 : i);
    short.set(suffix(name), short.has(suffix(name)) ? -1 : i);
  });
  return (tracks: Motion["tracks"]) => {
    if (!tracks) return tracks === undefined;
    const used = new Set<number>();
    for (const name of tracks.names) {
      if (/^(?:gya_camera$|camera_stage$|LightChr$|LightStg)/.test(suffix(name))) continue;
      const index = exact.get(name) ?? short.get(suffix(name));
      if (index === undefined || index < 0 || used.has(index)) return false;
      used.add(index);
    }
    return true;
  };
}

export function groupClips(parts: Part[], clips: Motion[]) {
  const groups = new Map<string, Motion[]>();
  const rigs = new Map(parts.map(p => [p.id, rigMatcher(p)]));
  const bodies = parts.filter(p => p.body);
  const guests = parts.filter(p => !p.body && p.instance.bundle.skelPath);
  const seen = new Map<string, Motion>();
  for (const clip of clips) {
    const file = fileName(clip.source);
    const slots = clip.modelId ? parts.filter(p => p.modelIds.includes(clip.modelId!)) : [];
    const matches = (p: Part) => rigs.get(p.id)!(clip.tracks);
    let targets: Part[] = [];
    if (/^[4-7]\d{2}[a-z0-9]+_/i.test(file) || (slots.length && slots.every(p => !p.body))) {
      const named = guests.filter(p => clip.label.toLowerCase().startsWith(p.name.toLowerCase() + "_"));
      const longest = Math.max(...named.map(p => p.name.length));
      const guest = unique((slots.length ? slots.filter(p => !p.body) : named.filter(p => p.name.length === longest)).filter(matches));
      if (guest) targets = [guest];
    } else {
      const compatible = bodies.filter(matches);
      const target = unique(compatible) ?? unique(compatible.filter(p => slots.includes(p))) ??
        unique(compatible.filter(p => p.name.toLowerCase() === "normal")) ?? unique(compatible.filter(p => p.primary));
      if (/^001hito_000common_000common_\d+_/i.test(file) && !slots.length) targets = compatible;
      else if (target) targets = [target];
    }
    for (const key of targets.length ? targets.map(p => p.id) : [""]) {
      const identity = JSON.stringify([key, clip.path]);
      const other = seen.get(identity);
      if (other) {
        // One file can be referenced by multiple bundles. Keep one visible
        // row and one export task, without guessing which bundle to play.
        if (other.bundleKey !== clip.bundleKey) other.ambiguousBundle = true;
        continue;
      }
      const entry = { ...clip };
      seen.set(identity, entry);
      const entries = groups.get(key) ?? [];
      entries.push(entry);
      groups.set(key, entries);
    }
  }
  return groups;
}

export function pairedMotion(body: Motion, bodyList: Motion[], candidates: Motion[]) {
  const related = (host: Motion, guest: Motion) => {
    if (host.ambiguousBundle || guest.ambiguousBundle || !host.tracks?.end || host.tracks.end !== guest.tracks?.end) return false;
    if (host.bundleKey !== undefined || guest.bundleKey !== undefined) return host.bundleKey === guest.bundleKey;
    const label = guest.label.toLowerCase(), target = host.label.toLowerCase();
    return label === target || label.endsWith("_" + target);
  };
  const guest = unique(candidates.filter(c => related(body, c)));
  if (guest && unique(bodyList.filter(c => related(c, guest)))?.path === body.path) return guest;
}
