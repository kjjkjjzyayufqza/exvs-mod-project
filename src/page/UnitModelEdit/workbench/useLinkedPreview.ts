import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { MotionClip } from "@/components/ssbh-model-preview/motionPreviewTypes";
import type { PreviewInstanceMotionState, PreviewModelAttachment } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import type { Form } from "./forms";
import type { Motion } from "./library";
import { unique, type Part } from "./parts";
import { resolveLinks, type Choices } from "./linkage";

const defaults: Choices = {};

export function useLinkedPreview(form: Form | undefined, parts: Part[], groups: Map<string, Motion[]>,
  state: PreviewInstanceMotionState | undefined, manual: readonly PreviewModelAttachment[], activeId: string | null) {
  const [byForm, setByForm] = useState<Record<string, Choices>>({});
  const key = form?.id ?? "";
  const choices = byForm[key] ?? defaults;
  const root = form?.body.instance.bundle.rootFolder;
  useEffect(() => { setByForm({}); }, [root]);
  const update = (id: string, change: Choices[string]) => setByForm(prev => ({
    ...prev, [key]: { ...prev[key], [id]: { ...prev[key]?.[id], ...change } },
  }));
  const reset = () => setByForm(prev => ({ ...prev, [key]: defaults }));
  const path = state?.poseEnabled && state.clip ? state.selectedNuanmbPath : null;
  const clip = useMemo(() => form && path ? unique(groups.get(form.body.id)?.filter(c => c.path === path) ?? []) : undefined,
    [form, groups, path]);
  const rows = useMemo(() => form ? resolveLinks(form, parts, groups, clip, choices, manual) : [],
    [form, groups, parts, clip, choices, manual]);
  const hidden = useMemo(() => {
    const visible = new Set(rows.filter(r => r.active || (!r.link && r.setting.visible)).map(r => r.part.id));
    if (form && choices[form.body.id]?.visible !== false) visible.add(form.body.id);
    return new Set(parts.filter(p => !visible.has(p.id)).map(p => p.id));
  }, [choices, form, parts, rows]);
  const requests = useMemo(() => rows.flatMap(row => {
    if (!row.active || !row.companion || !row.link || row.part.id === activeId) return [];
    const bundle = row.part.instance.bundle;
    return [{ id: row.part.id, end: row.companion.tracks!.end, count: row.part.bones.length,
      request: { skelPath: bundle.skelPath, nuanmbPath: row.companion.path, matlPath: bundle.matlPaths?.[0] ?? null } }];
  }), [rows, activeId]);
  const [result, setResult] = useState<{ requests: typeof requests; clips: Map<string, MotionClip> }>();
  useEffect(() => {
    if (!requests.length) { setResult(undefined); return; }
    let cancelled = false;
    const clips = new Map<string, MotionClip>();
    void Promise.all(requests.map(async ({ id, request, end, count }) => {
      try {
        const data = await invoke<MotionClip>("ssbh_load_motion_clip", { request });
        if (data.finalFrameIndex === end && data.frames.length && data.frames.every(f => f.boneLocals.length === count)) {
          clips.set(id, data);
        }
      } catch { /* An unreadable guest falls back to rigid following. */ }
    })).then(() => { if (!cancelled) setResult({ requests, clips }); });
    return () => { cancelled = true; };
  }, [requests]);
  const loaded = result?.requests === requests ? result.clips : undefined;
  const attachments = useMemo(() => rows.flatMap(row => row.active && row.link ?
    [row.link, ...row.repeats].map(m => ({
      ...m, companion: loaded?.get(row.part.id), clockId: form?.body.id,
      drawSourceId: m.childInstanceId !== row.part.id ? row.part.id : undefined,
    })) : []).sort((a, b) => Number(b.parentInstanceId === form?.body.id) - Number(a.parentInstanceId === form?.body.id)),
  [form, rows, loaded]);
  return { rows, attachments, hidden, update, reset, choices, clip, pending: !!requests.length && !loaded,
    failures: loaded ? requests.filter(r => !loaded.has(r.id)).map(r => r.id) : [] };
}
