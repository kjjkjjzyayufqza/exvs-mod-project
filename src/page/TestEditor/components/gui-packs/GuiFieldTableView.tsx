import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { RefreshCw, Save } from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { cn } from "@/lib/utils";
import { readGuiTable, writeGuiTable } from "@/services/guiPacks/guiPackApi";
import {
  cellEditsFromDraft,
  consumerKey,
  draftKey,
  formatDplid,
  guiPackDisplayName,
  matchesRowQuery,
} from "@/services/guiPacks/guiPackModel";
import type {
  ClonedGuiPackResult,
  GuiPackFieldSpec,
  GuiPackStatus,
  GuiTableDocument,
} from "@/services/guiPacks/guiPackTypes";
import {
  resolveWorkspaceContent,
  workspacePackIdentityFromResolved,
  type ResolvedWorkspaceContentPack,
} from "@/services/testEditorWorkspace/contentCatalog";
import { promptAndMigrateWorkspaceContentIfNeeded } from "@/services/testEditorWorkspace/contentMigration";
import type { TestEditorWorkspaceDocument, WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import { useConfigStore } from "@/store/configStore";
import { CatalogPackToolbarButtons } from "../workspace-layout/CatalogPackToolbarButtons";
import { GuiPackCell } from "./GuiPackCell";
import { GuiPackCloneDialog } from "./GuiPackCloneDialog";
import { GuiPackPickerDialog } from "./GuiPackPickerDialog";
import { GuiPackTexturesDialog } from "./GuiPackTexturesDialog";
import {
  GuiPackContextNotice,
  GuiPackEmptyState,
  GuiPackThumbSizeControl,
  GuiTableNotReady,
  GuiTableRepackButton,
  useCatalogPackLabels,
} from "./GuiPackViewParts";
import { guiPackColumnMinRem, guiPackRowHeight } from "./guiPackThumbSettings";
import {
  buildGuiPackContext,
  COLLECTION_TABLE_IDS,
  GUI_TABLE_CONTENT_IDS,
  GUI_TABLE_PREVIEW_FILE_INDEXES,
  guiPackIdentity,
  guiTableRowViews,
  HUD_SKIN_TABLE_IDS,
  requestExtractedPackRepack,
  type GuiTableId,
  type GuiTableRowView,
} from "./guiPackViewModel";
import { useGuiPackStatuses } from "./useGuiPackStatuses";


export type GuiFieldTableVariant = "hud-skins" | "collections";

const TABLE_IDS: Record<GuiFieldTableVariant, readonly GuiTableId[]> = {
  "hud-skins": HUD_SKIN_TABLE_IDS,
  collections: COLLECTION_TABLE_IDS,
};

type GuiFieldTableViewProps = {
  variant: GuiFieldTableVariant;
  folderPath: string;
  isActive: boolean;
  onUnsavedChanges?: (hasChanges: boolean) => void;
  onPackMutated?: (pack: WorkspacePackIdentity) => void;
  onRequestFhm2dRepack?: (pack: WorkspacePackIdentity) => void;
  workspaceDocument: TestEditorWorkspaceDocument;
};

type LoadState =
  | { status: "idle" | "loading" }
  | { status: "error"; message: string; canInit: boolean }
  | { status: "ready"; pack: ResolvedWorkspaceContentPack; writable: boolean; document: GuiTableDocument };

type ActiveDialog =
  | { kind: "repoint"; rowId: number; field: GuiPackFieldSpec; dplid: number }
  | { kind: "clone"; rowId: number; field: GuiPackFieldSpec; dplid: number }
  | { kind: "textures"; dplid: number }
  | null;

function rowSearchValues(row: GuiTableRowView): Array<string | number | null> {
  return [
    row.number,
    formatDplid(row.rowId),
    row.label,
    ...row.packs.flatMap((pack) => [formatDplid(pack.dplid), guiPackDisplayName(pack.dplid)]),
  ];
}

function isRowChanged(row: GuiTableRowView): boolean {
  return row.enabledChanged || row.packs.some((pack) => pack.changed);
}

/** Grid columns: number, row id, name (when shown), one per pack field, enabled. */
function gridColumns(
  packCount: number,
  showLabel: boolean,
  hasEnabled: boolean,
  thumbSize: number,
): { gridTemplateColumns: string; minWidth: string } {
  const packMinRem = guiPackColumnMinRem(thumbSize);
  const columns: Array<{ template: string; minRem: number }> = [
    { template: "4.5rem", minRem: 4.5 },
    { template: "7rem", minRem: 7 },
    ...(showLabel ? [{ template: "minmax(7rem,0.6fr)", minRem: 7 }] : []),
    ...Array.from({ length: packCount }, () => ({ template: `minmax(${packMinRem}rem,1.4fr)`, minRem: packMinRem })),
    ...(hasEnabled ? [{ template: "4.5rem", minRem: 4.5 }] : []),
  ];
  const rowPaddingRem = 1;
  return {
    gridTemplateColumns: columns.map((column) => column.template).join(" "),
    minWidth: `${columns.reduce((sum, column) => sum + column.minRem, rowPaddingRem)}rem`,
  };
}

type GuiFieldTableRowProps = {
  row: GuiTableRowView;
  top: number;
  height: number;
  gridTemplateColumns: string;
  statuses: ReadonlyMap<number, GuiPackStatus>;
  showLabel: boolean;
  thumbSize: number;
  enabledField: number | null;
  editBlocked: boolean;
  onSetCell: (rowId: number, fieldHash: number, value: number) => void;
  onOpenDialog: (dialog: ActiveDialog) => void;
  onRequestFhm2dRepack?: (pack: WorkspacePackIdentity) => void;
};

function GuiFieldTableRow({
  row,
  top,
  height,
  gridTemplateColumns,
  statuses,
  showLabel,
  thumbSize,
  enabledField,
  editBlocked,
  onSetCell,
  onOpenDialog,
  onRequestFhm2dRepack,
}: GuiFieldTableRowProps) {
  const { t } = useTranslation("test-gui-packs");
  return (
    <div
      className={cn("absolute left-0 top-0 grid w-full items-center border-b px-2", isRowChanged(row) && "bg-amber-500/5")}
      style={{ height, transform: `translateY(${top}px)`, gridTemplateColumns }}
    >
      <span className="font-mono text-xs" data-i18n-ignore="">
        {row.number}
      </span>
      <span className="font-mono text-[10px] text-muted-foreground" data-i18n-ignore="">
        {formatDplid(row.rowId)}
      </span>
      {showLabel ? (
        <span className="truncate pr-2 text-xs" title={row.label ?? undefined} data-i18n-ignore="">
          {row.label}
        </span>
      ) : null}
      {row.packs.map((pack) => {
        const target = { rowId: row.rowId, field: pack.field, dplid: pack.dplid };
        return (
          <GuiPackCell
            key={pack.field.hash}
            dplid={pack.dplid}
            status={statuses.get(pack.dplid)}
            requiredType={pack.field.requiredType}
            allowZero={pack.field.allowZero}
            changed={pack.changed}
            thumbSize={thumbSize}
            editDisabled={editBlocked}
            onRepoint={() => onOpenDialog({ kind: "repoint", ...target })}
            onClone={() => onOpenDialog({ kind: "clone", ...target })}
            onOpenTextures={() => onOpenDialog({ kind: "textures", dplid: pack.dplid })}
            onRepack={requestExtractedPackRepack(statuses.get(pack.dplid), onRequestFhm2dRepack)}
          />
        );
      })}
      {enabledField !== null ? (
        <div className={cn("flex justify-center", row.enabledChanged && "rounded bg-amber-500/10 py-1")}>
          <Checkbox
            checked={row.enabled === true}
            disabled={editBlocked || (row.enabledLocked && row.enabled === true)}
            aria-label={t("fieldTable.enabledFor", { number: row.number })}
            title={row.enabledLocked ? t("fieldTable.defaultRowLocked") : undefined}
            onCheckedChange={(checked) => onSetCell(row.rowId, enabledField, checked === true ? 1 : 0)}
          />
        </div>
      ) : null}
    </div>
  );
}

export default function GuiFieldTableView({
  variant,
  folderPath,
  isActive,
  onUnsavedChanges,
  onPackMutated,
  onRequestFhm2dRepack,
  workspaceDocument,
}: GuiFieldTableViewProps) {
  const { t } = useTranslation("test-gui-packs");
  const tableIds = TABLE_IDS[variant];
  const obDplCachePath = useConfigStore((state) => state.obDplCachePath);
  const obModPath = useConfigStore((state) => state.obModPath);
  const thumbSize = useConfigStore((state) => state.guiPackThumbSize);
  const rowHeight = guiPackRowHeight(thumbSize);
  const contextResult = useMemo(
    () => buildGuiPackContext(folderPath, obDplCachePath, obModPath),
    [folderPath, obDplCachePath, obModPath],
  );
  const context = contextResult.ok ? contextResult.context : null;
  const catalogPackLabels = useCatalogPackLabels();
  const [tableId, setTableId] = useState<GuiTableId>(tableIds[0]);
  const [loadState, setLoadState] = useState<LoadState>({ status: "idle" });
  const [draft, setDraft] = useState<Record<string, number>>({});
  const [query, setQuery] = useState("");
  const [changedOnly, setChangedOnly] = useState(false);
  const [dialog, setDialog] = useState<ActiveDialog>(null);
  const [isSaving, setIsSaving] = useState(false);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const hasChangesRef = useRef(false);
  const deferredQuery = useDeferredValue(query);
  const contentId = GUI_TABLE_CONTENT_IDS[tableId];
  const previewFileIndexes = GUI_TABLE_PREVIEW_FILE_INDEXES[tableId];

  const document = loadState.status === "ready" ? loadState.document : null;
  const edits = useMemo(() => (document ? cellEditsFromDraft(document, draft) : []), [document, draft]);
  const hasChanges = edits.length > 0;
  hasChangesRef.current = hasChanges;

  const rowsResult = useMemo((): { rows: GuiTableRowView[]; error: string | null } => {
    if (!document) return { rows: [], error: null };
    try {
      return { rows: guiTableRowViews(document, draft), error: null };
    } catch (reason) {
      return { rows: [], error: reason instanceof Error ? reason.message : String(reason) };
    }
  }, [document, draft]);
  const rows = rowsResult.rows;
  // Tables without a name field (hud_list) or with only empty names get no Name column.
  const showLabel = useMemo(() => rows.some((row) => row.label), [rows]);
  const filteredRows = useMemo(
    () =>
      rows.filter(
        (row) => (!changedOnly || isRowChanged(row)) && matchesRowQuery(deferredQuery, rowSearchValues(row)),
      ),
    [changedOnly, deferredQuery, rows],
  );

  const virtualizer = useVirtualizer({
    count: filteredRows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 6,
  });
  useEffect(() => {
    virtualizer.measure();
  }, [rowHeight, virtualizer]);
  const virtualItems = virtualizer.getVirtualItems();
  const { statuses, error: statusError, invalidate } = useGuiPackStatuses(
    context,
    virtualItems.flatMap((item) => filteredRows[item.index].packs.map((pack) => pack.dplid)),
    previewFileIndexes,
  );

  const setCell = useCallback(
    (rowId: number, fieldHash: number, value: number) => {
      if (!document) return;
      const next = { ...draft, [draftKey(rowId, fieldHash)]: value >>> 0 };
      setDraft(next);
      onUnsavedChanges?.(cellEditsFromDraft(document, next).length > 0);
    },
    [document, draft, onUnsavedChanges],
  );

  const load = useCallback(async () => {
    if (!folderPath) {
      setLoadState({ status: "error", message: t("common.setWorkspace"), canInit: false });
      return;
    }
    setLoadState({ status: "loading" });
    setDraft({});
    onUnsavedChanges?.(false);
    try {
      const content = await promptAndMigrateWorkspaceContentIfNeeded(
        await resolveWorkspaceContent(folderPath, workspaceDocument, contentId),
      );
      if (!content.existing) {
        setLoadState({
          status: "error",
          message: t("common.notInitialized", { hash: content.descriptor.hashHex }),
          canInit: true,
        });
        return;
      }
      const loaded = await readGuiTable(tableId, content.existing.structureJsonPath);
      setLoadState({ status: "ready", pack: content.existing, writable: content.writable, document: loaded });
    } catch (reason) {
      setLoadState({
        status: "error",
        message: reason instanceof Error ? reason.message : String(reason),
        canInit: false,
      });
    }
  }, [contentId, folderPath, onUnsavedChanges, t, tableId, workspaceDocument]);

  useEffect(() => {
    if (!isActive || hasChangesRef.current) return;
    void load();
  }, [isActive, load]);

  const handleSave = async () => {
    if (loadState.status !== "ready" || !context) return;
    if (!loadState.writable) {
      toast.error(t("common.legacyReadOnly"));
      return;
    }
    setIsSaving(true);
    try {
      const saved = await writeGuiTable({
        tableId,
        structureJsonPath: loadState.pack.structureJsonPath,
        edits,
        context,
      });
      setLoadState({ ...loadState, document: saved });
      setDraft({});
      onUnsavedChanges?.(false);
      onPackMutated?.(workspacePackIdentityFromResolved(loadState.pack, "configured"));
      toast.success(t("fieldTable.saved", { count: edits.length }));
    } catch (reason) {
      toast.error(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setIsSaving(false);
    }
  };

  const handleCloned = (rowId: number, field: GuiPackFieldSpec, result: ClonedGuiPackResult) => {
    setDialog(null);
    invalidate([result.newHash]);
    setCell(rowId, field.hash, result.newHash);
    onPackMutated?.(guiPackIdentity({ structureJsonPath: result.structureJsonPath, folderPath: result.outputPath }));
    toast.success(t("clone.cloned", { name: result.structureName, hash: result.newFileName }));
  };

  if (!isActive) {
    return <div className="h-full w-full" />;
  }

  const title = t(`fieldTable.title.${variant}`);
  const isSwitchBlocked = hasChanges || isSaving;
  const tableSelector =
    tableIds.length > 1 ? (
      <span title={isSwitchBlocked ? t("fieldTable.switchBlocked") : undefined}>
        <Select value={tableId} disabled={isSwitchBlocked} onValueChange={(value) => setTableId(value as GuiTableId)}>
          <SelectTrigger className="h-8 w-[16rem]" aria-label={t("fieldTable.table")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {tableIds.map((id) => (
              <SelectItem key={id} value={id}>
                {t(`tables.${id}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </span>
    ) : null;
  const initButtons = (
    <CatalogPackToolbarButtons
      contentId={contentId}
      folderPath={folderPath}
      workspaceDocument={workspaceDocument}
      dplCachePath={obDplCachePath ?? ""}
      reload={load}
      showRename={false}
      labels={catalogPackLabels}
    />
  );

  if (loadState.status !== "ready") {
    return (
      <GuiTableNotReady title={title} state={loadState} onReload={() => void load()} initAction={initButtons}>
        {tableSelector}
      </GuiTableNotReady>
    );
  }

  const { spec } = loadState.document;
  const hasEnabled = spec.enabledField !== null;
  const { gridTemplateColumns, minWidth } = gridColumns(spec.packFields.length, showLabel, hasEnabled, thumbSize);
  const isFiltered = query.trim() !== "" || changedOnly;
  const editBlocked = !context || !loadState.writable || isSaving;

  return (
    <Card className="flex h-full flex-col rounded-none border-none bg-transparent shadow-none">
      <CardHeader className="p-0 pb-3">
        <div className="workspace-pane-header">
          <div className="workspace-pane-identity">
            <CardTitle>{title}</CardTitle>
            <div className="workspace-path-line" data-i18n-ignore="">
              {loadState.document.filePath}
            </div>
            <div className="mt-1 flex gap-3 text-xs text-muted-foreground">
              <span>{t("fieldTable.summaryRows", { count: rows.length })}</span>
              {isFiltered ? <span>{t("fieldTable.summaryShown", { count: filteredRows.length })}</span> : null}
              {edits.length > 0 ? (
                <span className="text-amber-700 dark:text-amber-400">
                  {t("fieldTable.summaryChanged", { count: edits.length })}
                </span>
              ) : null}
            </div>
            <GuiPackContextNotice result={contextResult} />
            {statusError ? <div className="mt-1 text-xs text-destructive" data-i18n-ignore="">{statusError}</div> : null}
          </div>
          <div className="workspace-pane-actions">
            {tableSelector}
            <Button size="sm" variant="outline" disabled={isSaving} onClick={() => void load()}>
              <RefreshCw className="mr-1.5 h-4 w-4" />
              {t("common.reload")}
            </Button>
            {initButtons}
            <GuiTableRepackButton
              blockedReason={
                !loadState.writable
                  ? t("common.legacyReadOnly")
                  : hasChanges
                    ? t("common.repackTableUnsaved")
                    : null
              }
              busy={isSaving}
              onRepack={() =>
                onRequestFhm2dRepack?.(workspacePackIdentityFromResolved(loadState.pack, "configured"))
              }
            />
            <Button size="sm" disabled={editBlocked || !hasChanges} onClick={() => void handleSave()}>
              <Save className="mr-1.5 h-4 w-4" />
              {isSaving ? t("common.saving") : t("common.save")}
            </Button>
          </div>
        </div>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2 p-0">
        <p className="text-xs text-muted-foreground">{t(`fieldTable.hint.${variant}`)}</p>
        <div className="flex flex-wrap items-center gap-3">
          <Input
            value={query}
            placeholder={t("fieldTable.searchPlaceholder")}
            onChange={(event) => setQuery(event.target.value)}
            className="h-8 max-w-sm"
          />
          <div className="flex items-center gap-2">
            <Checkbox
              id={`gui-field-table-changed-${variant}`}
              checked={changedOnly}
              onCheckedChange={(checked) => setChangedOnly(checked === true)}
            />
            <Label htmlFor={`gui-field-table-changed-${variant}`} className="text-xs">
              {t("fieldTable.changedOnly")}
            </Label>
          </div>
          <div className="ml-auto">
            <GuiPackThumbSizeControl />
          </div>
        </div>
        {rowsResult.error ? (
          <GuiPackEmptyState tone="error" title={t("common.loadFailed")} body={rowsResult.error} />
        ) : null}
        {!rowsResult.error && filteredRows.length === 0 ? (
          <GuiPackEmptyState
            title={isFiltered ? t("fieldTable.noMatch") : t("fieldTable.empty")}
            action={
              isFiltered ? (
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    setQuery("");
                    setChangedOnly(false);
                  }}
                >
                  {t("fieldTable.clearFilter")}
                </Button>
              ) : undefined
            }
          />
        ) : null}
        {/* Header and rows share one horizontal scroller so the columns stay aligned in a narrow pane. */}
        <div className={cn("min-h-0 flex-1 overflow-x-auto", filteredRows.length === 0 && "hidden")}>
          <div className="flex h-full flex-col" style={{ minWidth }}>
            <div
              className="grid border-b px-2 pb-1 text-[11px] font-medium text-muted-foreground"
              style={{ gridTemplateColumns }}
            >
              <span>{t("fieldTable.number")}</span>
              <span>{t("fieldTable.rowId")}</span>
              {showLabel ? <span>{t("fieldTable.label")}</span> : null}
              {spec.packFields.map((field) => (
                <span key={field.hash} data-i18n-ignore="">
                  {field.label} ({field.requiredType})
                </span>
              ))}
              {hasEnabled ? <span>{t("fieldTable.enabled")}</span> : null}
            </div>
            <div ref={scrollRef} className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden">
              <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
                {virtualItems.map((item) => {
                  const row = filteredRows[item.index];
                  return (
                    <GuiFieldTableRow
                      key={row.rowId}
                      row={row}
                      top={item.start}
                      height={item.size}
                      gridTemplateColumns={gridTemplateColumns}
                      statuses={statuses}
                      showLabel={showLabel}
                      thumbSize={thumbSize}
                      enabledField={spec.enabledField}
                      editBlocked={editBlocked}
                      onSetCell={setCell}
                      onOpenDialog={setDialog}
                      onRequestFhm2dRepack={onRequestFhm2dRepack}
                    />
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      </CardContent>

      {context && dialog?.kind === "repoint" ? (
        <GuiPackPickerDialog
          title={t("picker.titleFor", { field: dialog.field.label })}
          requiredType={dialog.field.requiredType}
          previewFileIndexes={previewFileIndexes}
          allowZero={dialog.field.allowZero}
          currentDplid={dialog.dplid}
          context={context}
          onClose={() => setDialog(null)}
          onPick={(dplid) => {
            setCell(dialog.rowId, dialog.field.hash, dplid);
            setDialog(null);
          }}
        />
      ) : null}
      {context && dialog?.kind === "clone" ? (
        <GuiPackCloneDialog
          donorDplid={dialog.dplid}
          consumerKey={consumerKey(spec.id, dialog.rowId)}
          context={context}
          onClose={() => setDialog(null)}
          onCloned={(result) => handleCloned(dialog.rowId, dialog.field, result)}
        />
      ) : null}
      {context && dialog?.kind === "textures" ? (
        <GuiPackTexturesDialog
          dplid={dialog.dplid}
          context={context}
          onClose={() => setDialog(null)}
          onPackMutated={onPackMutated}
          onRequestFhm2dRepack={onRequestFhm2dRepack}
          onPackExtracted={(dplid) => invalidate([dplid])}
        />
      ) : null}
    </Card>
  );
}
