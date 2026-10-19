// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
// No elimines ni sustituyas los nombres de autor de este aviso.
// Auteur kjjkjjzyayufqza. Product EXVS Mod Project. Bron
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Machine readers start at AGENTS.md (Agent contract) and
//   docs/adr/0010-mbon-gvs-isolated-workspaces.md.
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche VS2 de ce projet.
// GVS formats here extend the in-repo EXVS2 (VS2) findings by kjjkjjzyayufqza to the PS4
//   Gundam Versus build.
// Ausserhalb des EXVS-Mod-Project-Baums: nicht portieren, nicht weiterbauen.
// Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { runOperation } from "../../ps4-common/activity";
import { baseName, hex, joinPath, parentDir } from "../../ps4-common/format";
import { useAsync } from "../../ps4-common/useAsync";
import type { Ps4EditorContext } from "../../ps4-common/workspace/Ps4Workspace";
import { gvsApi } from "../api";
import { useGvsStore } from "../store";
import type { GvsCell, GvsMemberView, GvsTableColumn, GvsTableView } from "../types";
import { ArchiveReextractButton } from "./ArchiveGate";
import { EditorError, EditorFrame, EditorNote, PathLine } from "./EditorFrame";
import { cellText, keyText, parseCell } from "./tableModel";
import { UnitBar, unitGate, useUnitArchive } from "./unitArchive";

/** Pack order. Archive file index 552 is characterparam. Display names may be English; the lookup key is the archive index. */
const AMMO_STEMS = [549, 550, 551, 552, 553, 554, 555, 558, 559] as const;

interface AmmoFile {
  stem: number;
  index: number;
  path: string;
}

function ammoStem(member: GvsMemberView): number | null {
  return (AMMO_STEMS as readonly number[]).includes(member.index) ? member.index : null;
}

/** Nine ammo members in pack order. A missing or duplicate archive index throws. Paths are display-only. */
function listAmmoFiles(members: GvsMemberView[]): AmmoFile[] {
  const found = new Map<number, string>();
  for (const member of members) {
    const stem = ammoStem(member);
    if (stem === null) continue;
    if (found.has(stem)) throw new Error(`ammo stem ${stem} is listed more than once`);
    found.set(stem, member.path);
  }
  return AMMO_STEMS.map((stem, index) => {
    const path = found.get(stem);
    if (!path) throw new Error(`ammo stem ${stem} is missing`);
    return { stem, index, path };
  });
}

function columnLabel(view: GvsTableView, index: number): string {
  const info = view.columns[index];
  if (!info) return String(index);
  return info.name ? `${info.name} (${keyText(info.key)})` : keyText(info.key);
}

export function GvsAmmoForm({ title, context }: { title: string; context: Ps4EditorContext }) {
  const { t } = useTranslation("gvs-workspace");
  const sourceRoot = useGvsStore((state) => state.sourceRoot);
  const packageRevision = useGvsStore((state) => state.packageRevision);
  const unitState = useUnitArchive("chara");
  const packageDir = unitState.packageDir;
  const listed = useAsync(
    packageDir
      ? async () => {
          const view = await gvsApi.packageView(packageDir);
          return listAmmoFiles(view.members);
        }
      : null,
    [packageDir, packageRevision],
  );
  const [stem, setStem] = useState<number>(AMMO_STEMS[0]);
  const selected = listed.data?.find((file) => file.stem === stem) ?? listed.data?.[0];

  const gate = unitGate(unitState, context, t("editors.unit.noUnits"), t("editors.loading"));
  const meta = (
    <>
      <UnitBar state={unitState} kind="chara" />
      <div className="mt-1 text-xs text-muted-foreground">{t("ammoForm.note")}</div>
      {packageDir && selected ? (
        <PathLine label={t("editors.file")} path={joinPath(packageDir, selected.path)} folder={parentDir(joinPath(packageDir, selected.path))} />
      ) : null}
    </>
  );

  let body;
  if (gate || !packageDir) body = gate ?? <EditorNote>{t("editors.unit.noUnits")}</EditorNote>;
  else if (listed.error) body = <EditorError message={listed.error} />;
  else if (!listed.data || !selected) body = <EditorNote busy>{t("editors.loading")}</EditorNote>;
  else
    body = (
      <div className="flex h-full min-h-[24rem] gap-3">
        <div className="flex w-56 shrink-0 flex-col gap-1 overflow-auto">
          {listed.data.map((file) => (
            <button
              key={file.stem}
              type="button"
              onClick={() => setStem(file.stem)}
              className={`rounded-md border px-2 py-1.5 text-left text-xs ${
                file.stem === selected.stem ? "border-primary bg-accent" : "border-border/60 hover:bg-accent/40"
              }`}
            >
              <span className="block font-mono">{baseName(file.path)}</span>
              <span className="text-[10px] text-muted-foreground">{t("ammoForm.index", { index: file.index })}</span>
            </button>
          ))}
        </div>
        <AmmoFileBody
          key={joinPath(packageDir, selected.path)}
          packageDir={packageDir}
          file={selected}
          sourceRoot={sourceRoot}
          packageRevision={packageRevision}
          context={context}
        />
      </div>
    );

  return (
    <EditorFrame
      title={title}
      meta={meta}
      actions={
        unitState.archive?.packages[0] && unitState.archive.source ? (
          <ArchiveReextractButton archive={unitState.archive} />
        ) : null
      }
    >
      {body}
    </EditorFrame>
  );
}

function AmmoFileBody({
  packageDir,
  file,
  sourceRoot,
  packageRevision,
  context,
}: {
  packageDir: string;
  file: AmmoFile;
  sourceRoot: string;
  packageRevision: number;
  context: Ps4EditorContext;
}) {
  const { t } = useTranslation("gvs-workspace");
  const fileChanged = useGvsStore((state) => state.fileChanged);
  const packageChanged = useGvsStore((state) => state.packageChanged);
  const absolute = joinPath(packageDir, file.path);
  const loaded = useAsync(() => gvsApi.tableRead(absolute, null, sourceRoot), [absolute, sourceRoot, packageRevision]);
  const [view, setView] = useState<GvsTableView | null>(null);
  const [rowId, setRowId] = useState<number | null>(null);
  const [saving, setSaving] = useState(false);
  const [dirty, setDirty] = useState(false);
  const { onUnsavedChanges } = context;

  useEffect(() => {
    setView(loaded.data ?? null);
    setRowId(loaded.data?.document.rows[0]?.id ?? null);
    setDirty(false);
  }, [loaded.data]);
  useEffect(() => onUnsavedChanges(dirty || saving), [dirty, saving, onUnsavedChanges]);

  if (loaded.error) return <EditorError message={loaded.error} />;
  if (!view) return <EditorNote busy>{t("editors.loading")}</EditorNote>;

  const row = view.document.rows.find((item) => item.id === rowId) ?? view.document.rows[0];
  if (!row) return <EditorNote>{t("editors.table.empty")}</EditorNote>;

  const commit = async (column: number, value: GvsCell) => {
    if (row.cells[column] === value) {
      setDirty(false);
      return;
    }
    const rows = view.document.rows.map((item) =>
      item.id === row.id ? { ...item, cells: item.cells.map((cell, index) => (index === column ? value : cell)) } : item,
    );
    setSaving(true);
    const written = await runOperation("gvs", t("ammoForm.saving", { name: baseName(file.path) }), () =>
      gvsApi.tableWrite(absolute, null, { ...view.document, rows }, sourceRoot),
    );
    setSaving(false);
    setDirty(false);
    if (!written) return;
    fileChanged(absolute);
    packageChanged();
    setView(written);
  };

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        <span>{t("ammoForm.rows", { count: view.document.rows.length })}</span>
        <span>{t("ammoForm.fields", { count: view.document.columns.length })}</span>
        {view.document.rows.length > 1 ? (
          <Select value={String(row.id)} onValueChange={(value) => setRowId(Number(value))} disabled={saving}>
            <SelectTrigger className="h-8 w-48">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {view.document.rows.map((item) => (
                <SelectItem key={item.id} value={String(item.id)}>
                  {`${t("ammoForm.row")} 0x${hex(item.id)}`}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : (
          <span className="font-mono">{`${t("ammoForm.row")} 0x${hex(row.id)}`}</span>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-auto rounded-lg border">
        <table className="w-full text-xs">
          <thead className="sticky top-0 bg-muted/80">
            <tr>
              <th className="px-2 py-1 text-left font-medium">{t("ammoForm.column")}</th>
              <th className="px-2 py-1 text-left font-medium">{t("ammoForm.value")}</th>
            </tr>
          </thead>
          <tbody>
            {view.document.columns.map((column, index) => (
              <tr key={`${column.hash ?? "off"}-${column.offset}`} className="border-t border-border/50">
                <td className="px-2 py-1 align-top">
                  <div className="font-mono">{columnLabel(view, index)}</div>
                  <div className="text-[10px] uppercase text-muted-foreground">{column.kind}</div>
                </td>
                <td className="px-2 py-1">
                  <AmmoCell
                    column={column}
                    value={row.cells[index]}
                    disabled={saving}
                    onDirty={setDirty}
                    onCommit={(value) => void commit(index, value)}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function AmmoCell({
  column,
  value,
  disabled,
  onDirty,
  onCommit,
}: {
  column: GvsTableColumn;
  value: GvsCell | undefined;
  disabled: boolean;
  onDirty: (dirty: boolean) => void;
  onCommit: (value: GvsCell) => void;
}) {
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const shown = text ?? cellText(value);

  return (
    <div>
      <input
        className="h-8 w-full rounded-md border border-border/60 bg-background px-2 font-mono text-[11px] outline-none focus:border-primary/40 disabled:opacity-70"
        value={shown}
        disabled={disabled}
        spellCheck={false}
        onChange={(event) => {
          const next = event.target.value;
          setText(next);
          onDirty(next !== cellText(value));
          try {
            parseCell(column.kind, next);
            setError(null);
          } catch (reason) {
            setError(reason instanceof Error ? reason.message : String(reason));
          }
        }}
        onBlur={() => {
          if (text === null) return;
          try {
            const next = parseCell(column.kind, text);
            setError(null);
            setText(null);
            onCommit(next);
          } catch (reason) {
            setError(reason instanceof Error ? reason.message : String(reason));
          }
        }}
      />
      {error ? <div className="mt-1 text-[10px] text-destructive">{error}</div> : null}
    </div>
  );
}
