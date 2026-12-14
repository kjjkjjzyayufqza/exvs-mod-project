import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import {
  AudioLines, Box, Braces, ChevronLeft, ChevronRight, Copy, Cuboid, FilePenLine,
  Film, SearchX, SlidersHorizontal, Sparkles, UserRound,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { CHARACTER_ASSET_ROUTE_BY_FIELD } from "@/services/testEditorWorkspace/defaults";
import { resolveExistingFhm2dPack } from "@/services/testEditorWorkspace/paths";
import type { TestEditorWorkspaceDocument } from "@/services/testEditorWorkspace/types";
import { MotionWorkspaceTool } from "@/page/MiscTools/components/motion-workspace/MotionWorkspaceTool";
import { findFhm2dNameMapping } from "@/utils/fhm2dNameMapping";
import { int32ToHashHex } from "./assetRef";
import { characterLabel } from "./characterCatalog";
import type { CharacterIdTableRowRef } from "./characterIdTableSearch";

const fields = [
  ["Model", Box, "text-sky-600 dark:text-sky-300"],
  ["Motion", Film, "text-teal-600 dark:text-teal-300"],
  ["Effect", Sparkles, "text-amber-600 dark:text-amber-300"],
  ["Sound", AudioLines, "text-violet-600 dark:text-violet-300"],
  ["Param", SlidersHorizontal, "text-rose-600 dark:text-rose-300"],
  ["Msc", Braces, "text-indigo-600 dark:text-indigo-300"],
] as const;

interface Props {
  workspaceRoot: string;
  workspaceDocument: TestEditorWorkspaceDocument;
  rows: CharacterIdTableRowRef[];
  position: number;
  onNavigate: (position: number) => void;
  onEdit: (idx: number) => void;
}

export function CharacterResourcePreview({ rows, position, onNavigate, onEdit, workspaceRoot, workspaceDocument }: Props) {
  const { t, i18n } = useTranslation("ob-workspace");
  const item = rows[position];
  if (!item) {
    return <div className="m-auto flex flex-col items-center gap-2 p-6 text-sm text-muted-foreground">
      <SearchX className="size-6" />{t("noMatches")}
    </div>;
  }
  const { row, idx } = item;
  const label = characterLabel(row.CharacterId, i18n.language.startsWith("zh"));
  const referenceCount = fields.filter(([field]) => row[field] !== 0).length;
  async function resolveMotionPack() {
    const pack = await resolveExistingFhm2dPack(workspaceRoot, workspaceDocument, "unit.motion", int32ToHashHex(row.Motion));
    // For duplicate layouts let the user choose the actual source explicitly.
    if (pack.duplicateLayout) return undefined;
    return pack.existing?.structureJsonPath;
  }

  async function copyHash(hash: string) {
    try {
      await writeText(hash);
      toast.success(t("copied"));
    } catch {
      toast.error(t("copyFailed"));
    }
  }

  return (
    <section aria-label={t("preview")} className="min-w-0">
      <div className="border-b bg-gradient-to-r from-sky-500/10 to-transparent p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">{t("preview")}</h3>
          <div className="flex items-center gap-2 text-xs tabular-nums text-muted-foreground">
            <Button variant="outline" size="icon" className="size-7" disabled={!position}
              onClick={() => onNavigate(position - 1)} aria-label={t("prev")}><ChevronLeft /></Button>
            {position + 1} / {rows.length}
            <Button variant="outline" size="icon" className="size-7" disabled={position + 1 >= rows.length}
              onClick={() => onNavigate(position + 1)} aria-label={t("next")}><ChevronRight /></Button>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-4">
          <div className="grid size-14 place-items-center rounded-xl border border-sky-500/25 bg-sky-500/10 text-sky-700 dark:text-sky-300">
            <Cuboid className="size-8" strokeWidth={1.5} />
          </div>
          <div className="min-w-0 flex-1 basis-44">
            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
              <h2 className="break-words text-xl font-semibold">{label?.name || t("untitled")}</h2>
              <span className="font-mono text-sm text-muted-foreground">ID {row.CharacterId}</span>
            </div>
            <div className="mt-1 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted-foreground">
              {label?.original && label.original !== label.name && <span>{label.original}</span>}
              {label?.pilot && <span className="inline-flex items-center gap-1" title={t("pilot")}>
                <UserRound className="size-3.5" />{label.pilot}
              </span>}
            </div>
          </div>
          <Button size="sm" className="bg-sky-700 text-white hover:bg-sky-600" onClick={() => onEdit(idx)}>
            <FilePenLine />{t("inspect")}
          </Button>
        </div>
      </div>
      <div className="px-5 py-4">
        <div className="mb-3 flex items-center gap-2 text-sm font-semibold">
          {t("references")}<span className="text-xs font-normal text-muted-foreground">{referenceCount} / {fields.length}</span>
        </div>
        <div className="divide-y rounded-lg border">
          {fields.map(([key, Icon, color]) => {
            const hash = int32ToHashHex(row[key]);
            const routeId = CHARACTER_ASSET_ROUTE_BY_FIELD[key];
            const entry = row[key] ? findFhm2dNameMapping(hash, { routeId }) : null;
            const name = entry && (!entry.routeId || entry.routeId === routeId) ? entry.name : null;
            return <div key={key} className="flex flex-wrap items-center gap-x-3 gap-y-1 px-3 py-3 hover:bg-muted/40">
              <div className="flex w-24 items-center gap-2 text-sm font-medium">
                <Icon className={"size-4 shrink-0 " + color} />{t(key.toLowerCase())}
              </div>
              {row[key] ? <>
                <span className="min-w-0 flex-1 basis-28 truncate text-xs text-muted-foreground" title={name ?? undefined}>
                  {name || t("noReference")}
                </span>
                <button type="button" className="ml-auto inline-flex items-center gap-2 rounded px-1.5 py-1 font-mono text-xs hover:bg-accent"
                  aria-label={t("copyHash") + " " + hash} title={t("copyHash")} onClick={() => void copyHash(hash)}>
                  {hash}<Copy className="size-3.5 text-muted-foreground" />
                </button>
              </> : <span className="py-1 text-xs text-muted-foreground">{t("empty")}</span>}
            </div>;
          })}
        </div>
        {row.Motion !== 0 && <div className="mt-5 flex flex-wrap items-center justify-between gap-3 border-t pt-4">
          <div className="min-w-0 flex-1 basis-52">
            <h3 className="text-sm font-semibold">{t("motionWorkspace")}</h3>
            <p className="mt-1 text-xs leading-relaxed text-muted-foreground">{t("motionHint")}</p>
          </div>
          <MotionWorkspaceTool key={row.Motion} compact resolvePack={resolveMotionPack} />
        </div>}
      </div>
    </section>
  );
}
