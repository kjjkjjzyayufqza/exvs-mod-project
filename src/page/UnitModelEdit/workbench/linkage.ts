import type { PreviewModelAttachment } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { Form } from "./forms";
import type { Motion } from "./library";
import { guestAnchor, mount, pairedMotion, unique, type Part } from "./parts";

export type Override = { host?: string; guest?: string; visible?: boolean; responses?: Record<string, string> };
export type Choices = Record<string, Override>;
export type LinkRow = {
  part: Part; link?: PreviewModelAttachment; repeats: PreviewModelAttachment[]; companion?: Motion; active: boolean;
  options: Motion[]; setting: Override; priority: number;
};

export function resolveLinks(form: Form, parts: Part[], groups: Map<string, Motion[]>, clip: Motion | undefined,
  choices: Choices, manual: readonly PreviewModelAttachment[]) {
  const host = form.body;
  const rows: LinkRow[] = parts.filter(p => !p.body).map(part => {
    const setting = choices[part.id] ?? {};
    const saved = manual.find(m => m.parentInstanceId === host.id && m.childInstanceId === part.id);
    const matches = form.mounts.filter(m => m.childInstanceId === part.id);
    const auto = saved ?? matches[0];
    const parent = setting.host ?? auto?.parentBoneName;
    const child = setting.guest ?? auto?.childBoneName ?? guestAnchor(part);
    const link = parent && child && host.bones.includes(parent) && part.bones.includes(child)
      ? mount(host, part, parent, child) : undefined;
    const options = (groups.get(part.id) ?? []).filter(m => clip?.tracks?.end && m.tracks?.end === clip.tracks.end);
    const response = clip && setting.responses?.[clip.path];
    const companion = !clip ? undefined : response
      ? options.find(m => m.path === response)
      : pairedMotion(clip, groups.get(host.id) ?? [], options);
    // A hand can hold one default item. An authored bundle takes precedence
    // over that default, but never over an explicit user mount.
    const hand = parent === "ATH_TE_R" || parent === "TE_R";
    const priority = setting.visible || setting.host || saved || response ? 4 : companion ? 3 :
      hand && /^brifle00$/i.test(part.name) ? 2 : hand && /^(bsaber|mlauncher)00$/i.test(part.name) ? 0 : 1;
    const repeats = saved || setting.host || !link ? [] : matches.slice(1).map((m, i) => ({
      ...m, id: m.id + "/" + i, childBoneName: link.childBoneName, childInstanceId: part.id + "/" + i,
    }));
    return { part, setting, link, repeats, companion, options, priority, active: false };
  });
  const eligible = rows.filter(row => row.link && row.setting.visible !== false && row.priority > 0);
  for (const row of eligible) {
    const sameSlot = eligible.filter(other => other.link!.parentBoneName === row.link!.parentBoneName);
    row.active = (form.id !== host.id && !row.setting.host) ||
      unique(sameSlot.filter(other => other.priority >= row.priority)) === row;
  }
  // Some small parts (e.g. a cartridge) mount on a mounted part. Only follow
  // one unambiguous second-level socket, after resolving the body's slots.
  const direct = rows.filter(row => row.active);
  for (const row of rows) {
    if (row.link || row.setting.host !== undefined || row.setting.visible === false || form.id !== host.id) continue;
    const token = "ATH_" + row.part.name.replace(/00$/, "").toUpperCase();
    const socket = unique(direct.filter(r => r.part.bones.includes(token) && !r.part.weighted.has(token)));
    const bone = row.setting.guest ?? guestAnchor(row.part);
    if (socket && bone) {
      row.link = mount(socket.part, row.part, token, bone);
      row.active = true;
    }
  }
  return rows;
}
