/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { confirm } from "@tauri-apps/plugin-dialog";
import { Loader2, RefreshCw, RotateCcw, Save } from "lucide-react";
import { Button } from "@/components/ui/button";
import { FILE_TYPE_LABELS } from "@/models/commandTable";
import { TypedParamDataPanel } from "@/page/TestEditor/components/param-editor/TypedParamDataPanel";
import type { TypedParamFile } from "@/page/TestEditor/components/param-editor/typedParamTypes";
import { SsbhEditorModalWindowShell } from "@/components/ssbh-model-preview/SsbhEditorModalWindowShell";
import { gvsApi } from "../api";
import { selectedRowAfterGvsSave } from "./typedParamSelection";

export type GvsParamOpenRequest = { nonce: number; index: number };

type ParamSession = {
  id: string;
  path: string;
  kind: string;
  loading: boolean;
  saving: boolean;
  error: string | null;
  base: TypedParamFile | null;
  draft: TypedParamFile | null;
  selected: number;
  dirty: boolean;
  z: number;
};

function fileName(path: string): string {
  return path.replace(/\\/g, "/").split("/").pop() || path;
}

/** GVS parameter tables open in the same resizable modal VS2 uses. Click focuses an open table. */
export function GvsParamModals({
  packageDir, request, onDirtyChange, onWrote, onError,
}: {
  packageDir: string;
  request: GvsParamOpenRequest | null;
  onDirtyChange: (dirty: boolean) => void;
  onWrote: () => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const [sessions, setSessions] = useState<ParamSession[]>([]);
  const sessionsRef = useRef(sessions);
  sessionsRef.current = sessions;
  const zRef = useRef(1);
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;

  useEffect(() => {
    onDirtyChange(sessions.some((session) => session.dirty));
  }, [onDirtyChange, sessions]);

  useEffect(() => {
    if (!request || !packageDir) return;
    let cancelled = false;
    void (async () => {
      const tables = await gvsApi.paramTables(packageDir);
      const table = tables.find((item) => item.index === request.index);
      if (!table) throw new Error(t("modelEditor.paramTableMissing"));
      if (cancelled) return;
      const existing = sessionsRef.current.find((session) => session.path === table.path);
      if (existing) {
        setSessions((prev) => prev.map((session) => session.id === existing.id ? { ...session, z: ++zRef.current } : session));
        return;
      }
      const id = crypto.randomUUID();
      const opened: ParamSession = {
        id, path: table.path, kind: table.kind, loading: true, saving: false, error: null,
        base: null, draft: null, selected: 0, dirty: false, z: ++zRef.current,
      };
      setSessions((prev) => [...prev, opened]);
      try {
        const data = await gvsApi.readTypedParam(packageDir, table.path, table.kind);
        if (cancelled) return;
        setSessions((prev) => prev.map((session) => session.id === id ? { ...session, loading: false, base: data, draft: data } : session));
      } catch (reason) {
        const message = reason instanceof Error ? reason.message : String(reason);
        if (!cancelled) {
          setSessions((prev) => prev.map((session) => session.id === id ? { ...session, loading: false, error: message } : session));
          onErrorRef.current(message);
        }
      }
    })().catch((reason: unknown) => {
      if (!cancelled) onErrorRef.current(reason instanceof Error ? reason.message : String(reason));
    });
    return () => { cancelled = true; };
  }, [packageDir, request, t]);

  async function close(id: string) {
    const session = sessionsRef.current.find((item) => item.id === id);
    if (session?.dirty && !(await confirm(t("modelEditor.unsavedDescription"), { title: t("modelEditor.unsavedTitle"), kind: "warning" }))) return;
    setSessions((prev) => prev.filter((item) => item.id !== id));
  }

  async function reload(id: string) {
    const session = sessionsRef.current.find((item) => item.id === id);
    if (!session || session.dirty || session.saving) return;
    setSessions((prev) => prev.map((item) => item.id === id ? { ...item, loading: true, error: null } : item));
    try {
      const data = await gvsApi.readTypedParam(packageDir, session.path, session.kind);
      setSessions((prev) => prev.map((item) => item.id === id ? { ...item, loading: false, base: data, draft: data, selected: 0, dirty: false } : item));
    } catch (reason) {
      const message = reason instanceof Error ? reason.message : String(reason);
      setSessions((prev) => prev.map((item) => item.id === id ? { ...item, loading: false, error: message } : item));
      onError(message);
    }
  }

  async function save(id: string) {
    const session = sessionsRef.current.find((item) => item.id === id);
    if (!session?.draft || session.saving) return;
    const draft = session.draft;
    setSessions((prev) => prev.map((item) => item.id === id ? { ...item, saving: true } : item));
    try {
      const data = await gvsApi.writeTypedParam(packageDir, session.path, session.kind, draft);
      const selected = selectedRowAfterGvsSave(draft, data, session.selected);
      setSessions((prev) => prev.map((item) => item.id === id ? { ...item, saving: false, base: data, draft: data, selected, dirty: false } : item));
      onWrote();
    } catch (reason) {
      setSessions((prev) => prev.map((item) => item.id === id ? { ...item, saving: false } : item));
      onError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  return <>
    {sessions.map((session, cascadeIndex) => {
      const title = fileName(session.path);
      const subtitle = FILE_TYPE_LABELS[session.kind] ?? session.kind;
      return <SsbhEditorModalWindowShell key={session.id} kind="vernier" cascadeIndex={cascadeIndex} zIndex={session.z}
        titleId={`gvs-param-${session.id}`} title={session.dirty ? `• ${title}` : title} subtitle={subtitle}
        headerIcon={<Save className="h-4 w-4 text-primary" />} onActivate={() => setSessions((prev) => prev.map((item) => item.id === session.id ? { ...item, z: ++zRef.current } : item))}
        onClose={() => void close(session.id)} closeDisabled={session.saving}
        footer={!session.loading && !session.error && session.draft ? <div className="flex flex-wrap items-center justify-end gap-2 border-t px-4 py-3">
          <Button type="button" size="sm" variant="outline" disabled={session.saving || session.dirty} onClick={() => void reload(session.id)}><RefreshCw className="h-3.5 w-3.5" />{t("modelEditor.reload")}</Button>
          <Button type="button" size="sm" variant="outline" disabled={session.saving || !session.dirty} onClick={() => setSessions((prev) => prev.map((item) => item.id === session.id && item.base ? { ...item, draft: item.base, dirty: false } : item))}><RotateCcw className="h-3.5 w-3.5" />{t("modelEditor.discard")}</Button>
          <Button type="button" size="sm" data-testid="gvs-save-typed-param" disabled={session.saving || !session.dirty} onClick={() => void save(session.id)}>{session.saving ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Save className="h-3.5 w-3.5" />}{t("modelEditor.saveTypedParam")}</Button>
        </div> : null}>
        {session.loading ? <p className="px-5 py-4 text-sm text-muted-foreground">{t("modelEditor.working")}</p>
          : session.error ? <p className="px-5 py-4 text-sm text-destructive">{session.error}</p>
          : session.draft ? <div className="min-h-0 flex-1 p-3" inert={session.saving}><TypedParamDataPanel fileType={session.kind} data={session.draft} selectedEntryIndex={session.selected}
            onSelectEntry={(selected) => { if (!session.saving) setSessions((prev) => prev.map((item) => item.id === session.id ? { ...item, selected } : item)); }}
            onChange={(data) => { if (!session.saving) setSessions((prev) => prev.map((item) => item.id === session.id ? { ...item, draft: data, dirty: true } : item)); }}
            workspaceDefaultPath={packageDir} sourceFilePath={session.path} /></div>
          : null}
      </SsbhEditorModalWindowShell>;
    })}
  </>;
}
