import { useCallback, useEffect, useState, type ReactNode } from "react";
import { RefreshCw, Wand2 } from "lucide-react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { FilePathInput } from "@/components/ui/filePathInput";
import { Label } from "@/components/ui/label";
import {
  extendGuiFonts,
  inspectGuiFontPack,
  type GuiFontExtensionReport,
  type GuiFontPackInfo,
} from "@/services/guiFonts/guiFontApi";
import {
  resolveWorkspaceContent,
  workspacePackIdentityFromResolved,
  type WorkspaceContentId,
} from "@/services/testEditorWorkspace/contentCatalog";
import type { TestEditorWorkspaceDocument, WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import { useConfigStore } from "@/store/configStore";
import { formatCaughtError } from "@/utils/formatCaughtError";
import { CatalogPackToolbarButtons } from "../workspace-layout/CatalogPackToolbarButtons";
import { GuiTableRepackButton, useCatalogPackLabels } from "./GuiPackViewParts";

const FONT_CONTENT_IDS: WorkspaceContentId[] = ["font-ac-common", "font-ac-tag", "font-eu-head"];
const SPEC_STORE_KEY = "guiFontExtensionSpecPath";

type FontRow = {
  contentId: WorkspaceContentId;
  label: string;
  hashHex: string;
  pack: WorkspacePackIdentity | null;
  info: GuiFontPackInfo | null;
  error: string | null;
};

type GuiFontsViewProps = {
  folderPath: string;
  isActive: boolean;
  workspaceDocument: TestEditorWorkspaceDocument;
  onPackMutated?: (pack: WorkspacePackIdentity) => void;
  onRequestFhm2dRepack?: (pack: WorkspacePackIdentity) => void;
};

async function loadFontRow(
  folderPath: string,
  workspaceDocument: TestEditorWorkspaceDocument,
  contentId: WorkspaceContentId,
): Promise<FontRow> {
  const content = await resolveWorkspaceContent(folderPath, workspaceDocument, contentId);
  const base = { contentId, label: content.descriptor.label, hashHex: content.descriptor.hashHex };
  if (!content.existing) {
    return { ...base, pack: null, info: null, error: null };
  }
  const pack = workspacePackIdentityFromResolved(content.existing, "configured");
  try {
    return { ...base, pack, info: await inspectGuiFontPack(content.existing.structureJsonPath), error: null };
  } catch (reason) {
    return { ...base, pack, info: null, error: formatCaughtError(reason) };
  }
}

/** The three OB GUI font packs: glyph counts, charset coverage, glyph extension and repack. */
export default function GuiFontsView({
  folderPath,
  isActive,
  workspaceDocument,
  onPackMutated,
  onRequestFhm2dRepack,
}: GuiFontsViewProps) {
  const { t } = useTranslation("test-gui-packs");
  const obDplCachePath = useConfigStore((state) => state.obDplCachePath);
  const catalogPackLabels = useCatalogPackLabels();
  const [rows, setRows] = useState<FontRow[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [specPath, setSpecPath] = useState("");
  const [isExtending, setIsExtending] = useState(false);
  const [report, setReport] = useState<GuiFontExtensionReport | null>(null);

  const load = useCallback(async () => {
    if (!folderPath) {
      setRows([]);
      return;
    }
    setIsLoading(true);
    try {
      setRows(await Promise.all(FONT_CONTENT_IDS.map((id) => loadFontRow(folderPath, workspaceDocument, id))));
    } catch (reason) {
      toast.error(formatCaughtError(reason));
    } finally {
      setIsLoading(false);
    }
  }, [folderPath, workspaceDocument]);

  useEffect(() => {
    if (isActive) void load();
  }, [isActive, load]);

  const handleExtend = async () => {
    const path = specPath.trim();
    if (!path) {
      toast.error(t("fonts.specMissing"));
      return;
    }
    setIsExtending(true);
    try {
      const result = await extendGuiFonts(path);
      setReport(result);
      for (const row of rows) {
        if (row.pack && result.fonts.some((font) => font.structureJsonPath === row.info?.structureJsonPath)) {
          onPackMutated?.(row.pack);
        }
      }
      toast.success(t("fonts.extended", { count: result.fonts.length }));
      await load();
    } catch (reason) {
      toast.error(t("fonts.extendFailed"), { description: formatCaughtError(reason), duration: 20_000 });
    } finally {
      setIsExtending(false);
    }
  };

  if (!isActive) {
    return <div className="h-full w-full" />;
  }

  return (
    <Card className="flex h-full flex-col rounded-none border-none bg-transparent shadow-none">
      <CardHeader className="p-0 pb-3">
        <div className="workspace-pane-header">
          <div className="workspace-pane-identity">
            <CardTitle>{t("fonts.title")}</CardTitle>
            <div className="mt-1 text-xs text-muted-foreground">{t("fonts.hint")}</div>
          </div>
          <div className="workspace-pane-actions">
            <Button size="sm" variant="outline" disabled={isLoading} onClick={() => void load()}>
              <RefreshCw className="mr-1.5 h-4 w-4" />
              {t("common.reload")}
            </Button>
          </div>
        </div>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-4 overflow-auto p-0">
        {!folderPath ? <p className="text-sm text-muted-foreground">{t("common.setWorkspace")}</p> : null}
        <div className="grid gap-3 lg:grid-cols-3">
          {rows.map((row) => (
            <FontPackCard
              key={row.contentId}
              row={row}
              busy={isExtending}
              initAction={
                <CatalogPackToolbarButtons
                  contentId={row.contentId}
                  folderPath={folderPath}
                  workspaceDocument={workspaceDocument}
                  dplCachePath={obDplCachePath ?? ""}
                  reload={load}
                  showRename={false}
                  labels={catalogPackLabels}
                />
              }
              onRepack={(pack) => onRequestFhm2dRepack?.(pack)}
            />
          ))}
        </div>
        <section className="space-y-2 rounded-md border p-3">
          <Label htmlFor="gui-font-extension-spec" className="text-sm font-semibold">
            {t("fonts.specLabel")}
          </Label>
          <p className="text-xs text-muted-foreground">{t("fonts.specHint")}</p>
          <div className="flex flex-wrap items-center gap-2">
            <FilePathInput
              id="gui-font-extension-spec"
              className="min-w-[24rem] flex-1"
              storeKey={SPEC_STORE_KEY}
              value={specPath}
              onChange={(event) => setSpecPath(event.target.value)}
              onPickedValue={(value) => setSpecPath(Array.isArray(value) ? value[0] ?? "" : value)}
              picker={{
                kind: "file",
                multiple: false,
                title: t("fonts.specPickTitle"),
                filters: [{ name: "JSON", extensions: ["json"] }],
              }}
              disabled={isExtending}
            />
            <Button size="sm" disabled={isExtending || !specPath.trim()} onClick={() => void handleExtend()}>
              <Wand2 className="mr-1.5 h-4 w-4" />
              {isExtending ? t("fonts.extending") : t("fonts.extend")}
            </Button>
          </div>
          {report ? <ExtensionReport report={report} /> : null}
        </section>
      </CardContent>
    </Card>
  );
}

type FontPackCardProps = {
  row: FontRow;
  busy: boolean;
  initAction: ReactNode;
  onRepack: (pack: WorkspacePackIdentity) => void;
};

function FontPackCard({ row, busy, initAction, onRepack }: FontPackCardProps) {
  const { t } = useTranslation("test-gui-packs");
  const { info, pack } = row;
  return (
    <div className="space-y-2 rounded-md border p-3">
      <div className="flex items-start justify-between gap-2">
        <div>
          <div className="font-semibold">{row.label}</div>
          <div className="font-mono text-xs text-muted-foreground" data-i18n-ignore="">
            {row.hashHex}
          </div>
        </div>
        {pack ? (
          <GuiTableRepackButton blockedReason={busy ? t("fonts.busy") : null} onRepack={() => onRepack(pack)} />
        ) : null}
      </div>
      {!pack ? (
        <div className="space-y-2">
          <p className="text-xs text-muted-foreground">{t("common.notInitialized", { hash: row.hashHex })}</p>
          {initAction}
        </div>
      ) : null}
      {row.error ? (
        <p className="text-xs text-destructive" data-i18n-ignore="">
          {row.error}
        </p>
      ) : null}
      {info ? (
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-xs">
          <dt className="text-muted-foreground">{t("fonts.em")}</dt>
          <dd>{t("fonts.emValue", { em: info.em, line: info.lineHeight, ascent: info.ascent, descent: info.descent })}</dd>
          <dt className="text-muted-foreground">{t("fonts.glyphs")}</dt>
          <dd>
            {info.originalGlyphCount === null
              ? info.glyphCount
              : t("fonts.glyphsExtended", { original: info.originalGlyphCount, count: info.glyphCount })}
          </dd>
          <dt className="text-muted-foreground">{t("fonts.atlas")}</dt>
          <dd>{`${info.atlasWidth} × ${info.atlasHeight}`}</dd>
          <dt className="text-muted-foreground">{t("fonts.kerning")}</dt>
          <dd>{info.kernPairs}</dd>
          {info.coverage.map((coverage) => (
            <CoverageRow key={coverage.name} name={coverage.name} present={coverage.present} total={coverage.total} />
          ))}
        </dl>
      ) : null}
    </div>
  );
}

function CoverageRow({ name, present, total }: { name: string; present: number; total: number }) {
  const percent = total === 0 ? 0 : (present / total) * 100;
  return (
    <>
      <dt className="font-mono text-muted-foreground" data-i18n-ignore="">
        {name}
      </dt>
      <dd className="flex items-center gap-2">
        <div className="h-1.5 w-24 overflow-hidden rounded bg-muted">
          <div className="h-full bg-primary" style={{ width: `${percent}%` }} />
        </div>
        <span>{`${present} / ${total} (${percent.toFixed(1)}%)`}</span>
      </dd>
    </>
  );
}

function ExtensionReport({ report }: { report: GuiFontExtensionReport }) {
  const { t } = useTranslation("test-gui-packs");
  return (
    <div className="space-y-1 text-xs">
      <div className="text-muted-foreground">{t("fonts.requested", { count: report.requestedCodePoints })}</div>
      {report.fonts.map((font) => (
        <div key={font.structureJsonPath} className="rounded bg-muted/50 px-2 py-1">
          <div className="font-mono" data-i18n-ignore="">
            {font.structureJsonPath}
          </div>
          <div>
            {t("fonts.resultGlyphs", { original: font.originalGlyphs, count: font.glyphs })}
            {" · "}
            {t("fonts.resultAtlas", { original: font.originalAtlasHeight, height: font.atlasHeight })}
          </div>
          <div className="text-muted-foreground" data-i18n-ignore="">
            {font.addedBySource.map((source) => `${source.font}: +${source.glyphs}`).join(" · ")}
          </div>
        </div>
      ))}
    </div>
  );
}
