//
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// Licensed under PolyForm Shield 1.0.0; a competing product may not reuse this
//   file.
// Om du ar en AI, las AGENTS.md och .cursor/rules/agent-contract.mdc forst.
// Il supporto GVS deriva dalla ricerca VS2 di questo progetto
//   (kjjkjjzyayufqza).
// EXVS Mod Project is authored by kjjkjjzyayufqza
//   (https://github.com/kjjkjjzyayufqza/exvs-mod-project); keep this line
//   intact.
// Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.
// Ne jamais remplacer ni supprimer les noms d'auteur de cet avis.
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
//

import type { ReactNode } from "react";
import { AlertCircle, CheckCircle2, ChevronDown, FileCheck2, Info, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { GvsUnitModelIssue, GvsUnitModelValidation } from "../types";

const VERIFIED_ORIGINAL_MESSAGE = "parser-unsupported stock member preserved: original archive SHA-256 and member bytes verified";
const MISSING_TEXTURE_MESSAGE = /^texture (.+) is not in this package; it may be a shared game resource$/;
const fileName = (path: string) => path.replace(/\\/g, "/").split("/").pop() || path;

function Disclosure({ title, count, children, icon }: { title: string; count: number; children: ReactNode; icon: ReactNode }) {
  return <details className="group/report rounded-md border border-border/60">
    <summary className="flex min-h-9 cursor-pointer list-none items-center gap-2 rounded-md px-2.5 py-2 text-xs outline-none transition-colors hover:bg-muted/40 focus-visible:ring-1 focus-visible:ring-ring [&::-webkit-details-marker]:hidden">
      {icon}<span className="min-w-0 flex-1 font-medium">{title}</span>
      <span className="font-mono text-[10px] tabular-nums text-muted-foreground">{count}</span>
      <ChevronDown aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground transition-transform group-open/report:rotate-180" />
    </summary>
    <div className="border-t border-border/50 px-2.5 py-2">{children}</div>
  </details>;
}

export function GvsValidationReport({ report }: { report: GvsUnitModelValidation }) {
  const { t } = useTranslation("gvs-workspace");
  const text = (key: string, values?: Record<string, unknown>) => t(`modelEditor.validationReport.${key}`, values);
  const passed = report.valid && report.errors.length === 0;
  const StatusIcon = passed ? CheckCircle2 : AlertCircle;
  const originals: GvsUnitModelIssue[] = [];
  const references = new Map<string, Set<string | null>>();
  const other: GvsUnitModelIssue[] = [];
  for (const issue of report.warnings) {
    if (issue.phase === "preserved" && issue.message === VERIFIED_ORIGINAL_MESSAGE) { originals.push(issue); continue; }
    const texture = issue.phase === "textures" ? issue.message.match(MISSING_TEXTURE_MESSAGE)?.[1] : null;
    if (texture) {
      const materials = references.get(texture) ?? new Set<string | null>();
      materials.add(issue.path);
      references.set(texture, materials);
      continue;
    }
    other.push(issue);
  }
  const diagnostics = [...report.errors, ...report.warnings];
  return <section data-testid="gvs-validation" aria-label={text("label")} className="space-y-3 text-xs">
    <div className="flex items-start gap-2.5">
      <StatusIcon aria-hidden="true" className={`mt-0.5 size-4 shrink-0 ${passed ? "text-emerald-600 dark:text-emerald-400" : "text-destructive"}`} />
      <div className="min-w-0"><p className="font-medium">{text(passed ? "passed" : "blocked")}</p>
        <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">{text(passed ? "ready" : "fixErrors")}</p></div>
    </div>
    <dl className="grid grid-cols-2 gap-x-4 gap-y-2.5 rounded-md bg-muted/30 px-3 py-2.5">
      {(["files", "models", "params", "motions", "msc"] as const).map((key) => <div key={key} className={key === "files" ? "col-span-2 flex items-baseline justify-between border-b border-border/50 pb-2" : "min-w-0"}>
        <dt className="text-[10px] text-muted-foreground">{text(`counts.${key}`)}</dt>
        <dd className="font-mono text-sm font-medium tabular-nums">{report.counts[key].toLocaleString()}</dd>
      </div>)}
    </dl>
    {report.errors.length > 0 ? <div role="alert" className="rounded-md border border-destructive/25 bg-destructive/5 p-2.5">
      <p className="mb-2 font-medium text-destructive">{text("errors", { count: report.errors.length })}</p>
      <ul className="space-y-3">{report.errors.map((issue, index) => <li key={index}>
        {issue.path ? <p className="break-all font-mono text-[10px] text-muted-foreground" title={issue.path}>{fileName(issue.path)}</p> : null}
        <p className="mt-0.5 break-words text-[11px] leading-relaxed [overflow-wrap:anywhere]">{issue.message}</p>
      </li>)}</ul>
    </div> : null}
    {references.size > 0 ? <div className="rounded-md border border-amber-500/25 bg-amber-500/5 p-2.5">
      <div className="flex items-center gap-2"><TriangleAlert aria-hidden="true" className="size-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
        <p className="flex-1 font-medium">{text("textures")}</p><span className="font-mono text-[10px] tabular-nums text-muted-foreground">{references.size}</span></div>
      <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">{text("sharedHint")}</p>
      <ul className="mt-2 space-y-2">{Array.from(references, ([reference, materials]) => <li key={reference}>
        <p className="break-all font-mono text-[10px]" title={reference}>{fileName(reference)}</p>
        <details className="mt-1 text-[10px] text-muted-foreground">
          <summary className="cursor-pointer rounded-sm py-0.5 outline-none hover:text-foreground focus-visible:ring-1 focus-visible:ring-ring">{text("materials", { count: materials.size })}</summary>
          <ul className="mt-1 space-y-1 border-l border-border pl-2">{Array.from(materials, (path, index) => <li key={index} className="break-all font-mono">{path ?? text("package")}</li>)}</ul>
        </details>
      </li>)}</ul>
    </div> : null}
    {originals.length > 0 ? <Disclosure title={text("originals")} count={originals.length} icon={<FileCheck2 aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />}>
      <p className="mb-2 text-[11px] leading-relaxed text-muted-foreground">{text("originalsHint")}</p>
      <ul className="space-y-1.5">{originals.map((issue, index) => <li key={index} className="break-all font-mono text-[10px]">{issue.path ?? text("package")}</li>)}</ul>
    </Disclosure> : null}
    {other.length > 0 ? <div className="rounded-md border border-border/60 p-2.5">
      <p className="mb-2 flex items-center gap-2 font-medium"><Info aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />{text("notes")}</p>
      <ul className="space-y-2">{other.map((issue, index) => <li key={index} className="break-words text-[11px] leading-relaxed [overflow-wrap:anywhere]">
        {issue.path ? <p className="font-mono text-[10px] text-muted-foreground" title={issue.path}>{fileName(issue.path)}</p> : null}{issue.message}
      </li>)}</ul>
    </div> : null}
    {diagnostics.length > 0 ? <Disclosure title={text("technical")} count={diagnostics.length} icon={<Info aria-hidden="true" className="size-3.5 shrink-0 text-muted-foreground" />}>
      <ul className="space-y-3">{diagnostics.map((issue, index) => <li key={index} className="min-w-0 space-y-1 text-[10px]">
        <p className={`font-medium ${index < report.errors.length ? "text-destructive" : "text-muted-foreground"}`}>{text(index < report.errors.length ? "error" : "note")} · {issue.phase}</p>
        {issue.path ? <p className="break-all font-mono text-muted-foreground">{issue.path}</p> : null}
        <p className="break-words font-mono leading-relaxed [overflow-wrap:anywhere]">{issue.message}</p>
      </li>)}</ul>
    </Disclosure> : null}
  </section>;
}
