import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { RefreshCw, Save } from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { listGuiPackMembers, readHudIdTable, writeHudIdTable } from "@/services/guiPacks/guiPackApi";
import {
  consumerKey,
  formatDplid,
  guiPackDisplayName,
  hudEditsFromDraft,
  matchesRowQuery,
} from "@/services/guiPacks/guiPackModel";
import {
  GUI_TYPE_LMB,
  type ClonedGuiPackResult,
  type GuiPackStatus,
  type HudIdTableDocument,
} from "@/services/guiPacks/guiPackTypes";
import {
  resolveWorkspaceContent,
  workspacePackIdentityFromResolved,
  type ResolvedWorkspaceContentPack,
} from "@/services/testEditorWorkspace/contentCatalog";
import { promptAndMigrateWorkspaceContentIfNeeded } from "@/services/testEditorWorkspace/contentMigration";
import type { TestEditorWorkspaceDocument, WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import { useConfigStore } from "@/store/configStore";
import { cn } from "@/lib/utils";
import { CatalogPackToolbarButtons } from "../workspace-layout/CatalogPackToolbarButtons";
import { GuiPackCell } from "./GuiPackCell";
import { GuiPackCloneDialog } from "./GuiPackCloneDialog";
import { GuiPackPickerDialog } from "./GuiPackPickerDialog";
import { GuiPackTexturesDialog } from "./GuiPackTexturesDialog";
import {
  buildGuiPackContext,
  guiPackIdentity,
  hudIdRowViews,
  requestExtractedPackRepack,
  type HudIdRowView,
} from "./guiPackViewModel";
import {
  GuiPackContextNotice,
  GuiPackEmptyState,
  GuiPackThumbSizeControl,
  GuiTableNotReady,
  GuiTableRepackButton,
  useCatalogPackLabels,
} from "./GuiPackViewParts";
import { guiPackColumnMinRem } from "./guiPackThumbSettings";
import { useGuiPackStatuses } from "./useGuiPackStatuses";

const HUD_ID_TABLE_CONSUMER = "hudidtable";

function hudIdRowSearchValues(row: HudIdRowView, status: GuiPackStatus | undefined): Array<string | number | null> {
  return [
    row.signed,
    row.hex,
    formatDplid(row.key),
    formatDplid(row.dplid),
    guiPackDisplayName(row.dplid, status),
    status?.folderPath ?? null,
    status?.structureJsonPath ?? null,
  ];
}

type HudIdTableViewProps = {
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
  | { status: "ready"; pack: ResolvedWorkspaceContentPack; writable: boolean; document: HudIdTableDocument };

type MemberCounts = { textures: number; lmb: number };

type ActiveDialog =
  | { kind: "repoint"; key: number; dplid: number }
  | { kind: "clone"; key: number; dplid: number }
  | { kind: "textures"; dplid: number }
  | null;

export default function HudIdTableView({
  folderPath,
  isActive,
  onUnsavedChanges,
  onPackMutated,
  onRequestFhm2dRepack,
  workspaceDocument,
}: HudIdTableViewProps) {
  const { t } = useTranslation("test-gui-packs");
  const obDplCachePath = useConfigStore((state) => state.obDplCachePath);
  const obModPath = useConfigStore((state) => state.obModPath);
  const thumbSize = useConfigStore((state) => state.guiPackThumbSize);
  const gridTemplateColumns = `10rem minmax(${Math.max(18, guiPackColumnMinRem(thumbSize))}rem,1fr) 8rem`;
  const contextResult = useMemo(
    () => buildGuiPackContext(folderPath, obDplCachePath, obModPath),
    [folderPath, obDplCachePath, obModPath],
  );
  const context = contextResult.ok ? contextResult.context : null;
  const catalogPackLabels = useCatalogPackLabels();
  const [loadState, setLoadState] = useState<LoadState>({ status: "idle" });
  const [draft, setDraft] = useState<Record<number, number>>({});
  const [query, setQuery] = useState("");
  const [changedOnly, setChangedOnly] = useState(false);
  const deferredQuery = useDeferredValue(query);
  const [dialog, setDialog] = useState<ActiveDialog>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [memberCounts, setMemberCounts] = useState<Record<string, MemberCounts | "error">>({});
  const hasChangesRef = useRef(false);

  const document = loadState.status === "ready" ? loadState.document : null;
  const edits = useMemo(() => (document ? hudEditsFromDraft(document, draft) : []), [document, draft]);
  const hasChanges = edits.length > 0;
  hasChangesRef.current = hasChanges;

  const packIds = useMemo(() => {
    if (!document) return [];
    return [...document.table.rows.map((row) => row.words[0] ?? 0), ...Object.values(draft)];
  }, [document, draft]);
  const { statuses, error: statusError, invalidate } = useGuiPackStatuses(context, packIds);
  const rows = useMemo(
    () => (document ? hudIdRowViews(document, draft, statuses) : []),
    [document, draft, statuses],
  );
  const filteredRows = useMemo(
    () =>
      rows.filter(
        (row) =>
          (!changedOnly || row.changed) &&
          matchesRowQuery(deferredQuery, hudIdRowSearchValues(row, statuses.get(row.dplid))),
      ),
    [changedOnly, deferredQuery, rows, statuses],
  );
  const isFiltered = query.trim().length > 0 || changedOnly;

  const updateDraft = useCallback(
    (key: number, dplid: number) => {
      if (!document) return;
      const next = { ...draft, [key]: dplid };
      setDraft(next);
      onUnsavedChanges?.(hudEditsFromDraft(document, next).length > 0);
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
        await resolveWorkspaceContent(folderPath, workspaceDocument, "hud-id-table"),
      );
      if (!content.existing) {
        setLoadState({ status: "error", message: t("common.notInitialized", { hash: content.descriptor.hashHex }), canInit: true });
        return;
      }
      const loaded = await readHudIdTable(content.existing.structureJsonPath);
      setLoadState({ status: "ready", pack: content.existing, writable: content.writable, document: loaded });
    } catch (reason) {
      setLoadState({
        status: "error",
        message: reason instanceof Error ? reason.message : String(reason),
        canInit: false,
      });
    }
  }, [folderPath, onUnsavedChanges, t, workspaceDocument]);

  useEffect(() => {
    if (!isActive || hasChangesRef.current) return;
    void load();
  }, [isActive, load]);

  // Texture / LMB member counts of the packs already extracted to the workspace.
  useEffect(() => {
    const pending = [...statuses.values()].filter(
      (status) => status.source === "workspace" && status.structureJsonPath && !memberCounts[status.structureJsonPath],
    );
    if (pending.length === 0) return;
    let cancelled = false;
    void (async () => {
      const counted: Record<string, MemberCounts | "error"> = {};
      for (const status of pending) {
        const path = status.structureJsonPath as string;
        try {
          const { members } = await listGuiPackMembers(path);
          counted[path] = {
            textures: members.filter((member) => member.kind === "nutexb").length,
            lmb: members.filter((member) => member.kind === "lmb").length,
          };
        } catch (reason) {
          counted[path] = "error";
          toast.error(reason instanceof Error ? reason.message : String(reason));
        }
        if (cancelled) return;
      }
      setMemberCounts((previous) => ({ ...previous, ...counted }));
    })();
    return () => {
      cancelled = true;
    };
  }, [memberCounts, statuses]);

  const handleSave = async () => {
    if (loadState.status !== "ready" || !context) return;
    if (!loadState.writable) {
      toast.error(t("common.legacyReadOnly"));
      return;
    }
    setIsSaving(true);
    try {
      const saved = await writeHudIdTable({
        structureJsonPath: loadState.pack.structureJsonPath,
        edits,
        context,
      });
      setLoadState({ ...loadState, document: saved });
      setDraft({});
      onUnsavedChanges?.(false);
      onPackMutated?.(workspacePackIdentityFromResolved(loadState.pack, "configured"));
      toast.success(t("hudIndex.saved", { count: edits.length }));
    } catch (reason) {
      toast.error(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setIsSaving(false);
    }
  };

  const handleCloned = (key: number, result: ClonedGuiPackResult) => {
    setDialog(null);
    invalidate([result.newHash]);
    updateDraft(key, result.newHash);
    onPackMutated?.(guiPackIdentity({ structureJsonPath: result.structureJsonPath, folderPath: result.outputPath }));
    toast.success(t("clone.cloned", { name: result.structureName, hash: result.newFileName }));
  };

  if (!isActive) {
    return <div className="h-full w-full" />;
  }

  const initButtons = (
    <CatalogPackToolbarButtons
      contentId="hud-id-table"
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
      <GuiTableNotReady
        title={t("hudIndex.title")}
        state={loadState}
        onReload={() => void load()}
        initAction={initButtons}
      />
    );
  }

  const editBlocked = !context || !loadState.writable || isSaving;

  return (
    <Card className="flex h-full flex-col rounded-none border-none bg-transparent shadow-none">
      <CardHeader className="p-0 pb-4">
        <div className="workspace-pane-header">
          <div className="workspace-pane-identity">
            <CardTitle>{t("hudIndex.title")}</CardTitle>
            <div className="workspace-path-line" data-i18n-ignore="">
              {loadState.document.filePath}
            </div>
            <div className="mt-1 flex flex-wrap gap-3 text-xs text-muted-foreground">
              <span>{t("hudIndex.summary", { count: rows.length, changed: edits.length })}</span>
              {isFiltered ? <span>{t("fieldTable.summaryShown", { count: filteredRows.length })}</span> : null}
            </div>
            <GuiPackContextNotice result={contextResult} />
            {statusError ? <div className="mt-1 text-xs text-destructive" data-i18n-ignore="">{statusError}</div> : null}
          </div>
          <div className="workspace-pane-actions">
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
      <CardContent className="min-h-0 flex-1 overflow-y-auto p-0">
        <p className="max-w-[65ch] text-xs text-muted-foreground">{t("hudIndex.hint")}</p>
        <div className="mb-2 flex flex-wrap items-center gap-3">
          <Input
            value={query}
            placeholder={t("hudIndex.searchPlaceholder")}
            onChange={(event) => setQuery(event.target.value)}
            className="h-8 max-w-sm"
          />
          <div className="flex items-center gap-2">
            <Checkbox
              id="gui-hud-index-changed-only"
              checked={changedOnly}
              onCheckedChange={(checked) => setChangedOnly(checked === true)}
            />
            <Label htmlFor="gui-hud-index-changed-only" className="text-xs">
              {t("fieldTable.changedOnly")}
            </Label>
          </div>
          <div className="ml-auto">
            <GuiPackThumbSizeControl />
          </div>
        </div>
        {filteredRows.length === 0 ? (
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
        ) : (
          <>
        <div
          className="grid border-b px-2 pb-1 text-[11px] font-medium text-muted-foreground"
          style={{ gridTemplateColumns }}
        >
          <span>{t("hudIndex.hudType")}</span>
          <span>{t("hudIndex.pack")}</span>
          <span>{t("hudIndex.members")}</span>
        </div>
        {filteredRows.map((row) => {
          const status = statuses.get(row.dplid);
          const counts = status?.structureJsonPath ? memberCounts[status.structureJsonPath] : undefined;
          return (
            <div
              key={row.key}
              className={cn("grid items-center border-b px-2 py-1", row.readOnly && "bg-muted/30")}
              style={{ gridTemplateColumns }}
            >
              <div className="font-mono text-xs" data-i18n-ignore="">
                <div>{row.signed}</div>
                <div className="text-[10px] text-muted-foreground">{row.hex}</div>
                {row.readOnly ? (
                  <div className="font-sans text-[10px] text-muted-foreground">{t("hudIndex.readOnly")}</div>
                ) : null}
              </div>
              <GuiPackCell
                dplid={row.dplid}
                status={status}
                requiredType={GUI_TYPE_LMB}
                allowZero={false}
                changed={row.changed}
                thumbSize={thumbSize}
                editDisabled={editBlocked || row.readOnly}
                onRepoint={() => setDialog({ kind: "repoint", key: row.key, dplid: row.dplid })}
                onClone={() => setDialog({ kind: "clone", key: row.key, dplid: row.dplid })}
                onOpenTextures={() => setDialog({ kind: "textures", dplid: row.dplid })}
                onRepack={requestExtractedPackRepack(status, onRequestFhm2dRepack)}
              />
              <div className="text-xs text-muted-foreground">
                {counts && counts !== "error"
                  ? t("hudIndex.memberCounts", { textures: counts.textures, lmb: counts.lmb })
                  : null}
              </div>
            </div>
          );
        })}
          </>
        )}
      </CardContent>

      {context && dialog?.kind === "repoint" ? (
        <GuiPackPickerDialog
          title={t("picker.title")}
          requiredType={GUI_TYPE_LMB}
          allowZero={false}
          currentDplid={dialog.dplid}
          context={context}
          onClose={() => setDialog(null)}
          onPick={(dplid) => {
            updateDraft(dialog.key, dplid);
            setDialog(null);
          }}
        />
      ) : null}
      {context && dialog?.kind === "clone" ? (
        <GuiPackCloneDialog
          donorDplid={dialog.dplid}
          consumerKey={consumerKey(HUD_ID_TABLE_CONSUMER, dialog.key)}
          context={context}
          onClose={() => setDialog(null)}
          onCloned={(result) => handleCloned(dialog.key, result)}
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
