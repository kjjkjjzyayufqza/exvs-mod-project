import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, RotateCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import { formatPackageHash, type CueMatch, type NewVoicePlan } from "../sound-table/soundChainModel";

export type NewVoiceStatus =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "error"; message: string };

const tactileClass = "transition-[transform,background-color] duration-150 ease-out active:scale-[0.98]";

function fileNameOf(path: string): string {
  return path.replace(/\\/g, "/").split("/").filter(Boolean).at(-1) ?? path;
}

function CountTile({
  label,
  file,
  count,
  total,
  caption,
  note,
  warning,
}: {
  label: string;
  file: string;
  count: number;
  total?: number;
  caption: string;
  note?: string;
  warning?: string;
}) {
  return (
    <div className="min-w-0 rounded-lg bg-background/70 p-3">
      <div className="text-xs font-medium">{label}</div>
      <div className="truncate font-mono text-[11px] tabular-nums text-muted-foreground" title={file}>
        {file}
      </div>
      <div className="mt-2 text-lg font-semibold leading-none tabular-nums">
        {count}
        {total === undefined ? null : (
          <span className="text-xs font-normal text-muted-foreground"> / {total}</span>
        )}
      </div>
      <div className="mt-1 text-[11px] text-muted-foreground text-pretty">{caption}</div>
      {note ? <div className="mt-1 font-mono text-[11px] tabular-nums text-muted-foreground break-all">{note}</div> : null}
      {warning ? (
        <p className="mt-1 text-[11px] font-medium text-amber-700 text-pretty dark:text-amber-400">{warning}</p>
      ) : null}
    </div>
  );
}

function PlanList({ title, children }: { title: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <Collapsible open={open} onOpenChange={setOpen}>
      <CollapsibleTrigger asChild>
        <Button type="button" variant="ghost" size="sm" className={cn("h-10 px-2 text-xs", tactileClass)}>
          <ChevronDown className={cn("h-4 w-4 transition-transform duration-150", open && "rotate-180")} />
          {title}
        </Button>
      </CollapsibleTrigger>
      <CollapsibleContent className="pt-1">
        <div className="max-h-72 divide-y divide-border/60 overflow-auto rounded-lg bg-background/70">{children}</div>
      </CollapsibleContent>
    </Collapsible>
  );
}

function CueChip({ name }: { name: string }) {
  return <span className="rounded-md bg-muted px-1.5 py-0.5 font-mono text-[11px] break-all">{name}</span>;
}

function copiedFromKey(copiedFrom: CueMatch | null): string {
  if (copiedFrom === "name") return "pilotVoice.copiedName";
  if (copiedFrom === "suffix") return "pilotVoice.copiedSuffix";
  return "pilotVoice.copiedCommon";
}

function PlanResult({ plan, audioPath }: { plan: NewVoicePlan; audioPath: string }) {
  const { t } = useTranslation("test-lists");
  const playing = plan.vot.situations.filter((situation) => situation.cues.length > 0).length;
  const baseName = plan.bankBase.stem ?? formatPackageHash(plan.bankBase.bankPackage);
  return (
    <div className="space-y-3">
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
        <CountTile
          label={t("soundChain.audio")}
          file={fileNameOf(audioPath)}
          count={plan.bank.cues.length}
          caption={t("pilotVoice.planAudioCaption")}
          note={plan.audioCuePrefix ? t("pilotVoice.planPrefix", { prefix: plan.audioCuePrefix }) : undefined}
        />
        <CountTile
          label={t("soundChain.voiceBank")}
          file={`${plan.bank.name}.nus3bank`}
          count={plan.bank.cues.length}
          caption={t("pilotVoice.planBankCaption")}
          note={t("pilotVoice.planBankNote", {
            id: formatPackageHash(plan.bank.id),
            count: plan.bank.clockCueCount,
          })}
        />
        <CountTile
          label={t("soundChain.vot")}
          file="0.vot + 1.bin"
          count={playing}
          total={plan.vot.situations.length}
          caption={t("pilotVoice.planVotCaption")}
          note={t("pilotVoice.planVotNote", { count: plan.vot.cueRefs })}
        />
      </div>
      <p className="text-xs font-medium text-pretty">
        {t("pilotVoice.planTemplate", { voices: plan.vot.templateVoices, base: baseName })}
      </p>
      {plan.bank.at9CueCount > 0 ? (
        <p className="text-xs font-medium text-amber-700 text-pretty dark:text-amber-400">
          {t("pilotVoiceBank.at9Note")}
        </p>
      ) : null}
      {plan.unusedAudioCues.length > 0 ? (
        <p className="text-xs text-muted-foreground text-pretty">
          {t("pilotVoice.planUnused", { count: plan.unusedAudioCues.length })}
        </p>
      ) : null}
      <div className="flex flex-col">
        <PlanList title={t("pilotVoice.planSituations", { count: plan.vot.situations.length })}>
          {plan.vot.situations.map((situation, index) => (
            <div key={index} className="grid grid-cols-1 gap-1 px-3 py-2 sm:grid-cols-[6.5rem_1fr] sm:gap-2">
              <span className="font-mono text-[11px] tabular-nums text-muted-foreground">
                {formatPackageHash(situation.situationId)}
              </span>
              <div className="flex min-w-0 flex-wrap gap-1">
                {situation.cues.length === 0 ? (
                  <span className="text-[11px] text-muted-foreground">{t("pilotVoice.planNoCues")}</span>
                ) : (
                  situation.cues.map((name) => <CueChip key={name} name={name} />)
                )}
              </div>
            </div>
          ))}
        </PlanList>
        <PlanList title={t("pilotVoice.planBankCues", { count: plan.bank.cues.length })}>
          {plan.bank.cues.map((cue) => (
            <div key={cue.name} className="grid grid-cols-[1fr_auto] items-center gap-2 px-3 py-1.5">
              <span className="min-w-0 truncate font-mono text-[11px]" title={cue.name}>
                {cue.name}
              </span>
              <span className="flex items-center gap-2 text-[11px] tabular-nums text-muted-foreground">
                {cue.seconds === null ? t("pilotVoice.planNoLength") : t("pilotVoice.planSeconds", { seconds: cue.seconds.toFixed(2) })}
                <span className="rounded-md bg-muted px-1.5 py-0.5">{t(copiedFromKey(cue.copiedFrom))}</span>
              </span>
            </div>
          ))}
        </PlanList>
        {plan.unusedAudioCues.length > 0 ? (
          <PlanList title={t("pilotVoice.planNotPlayed", { count: plan.unusedAudioCues.length })}>
            <div className="space-y-1 px-3 py-2">
              <div className="text-[11px] font-medium text-muted-foreground">{t("pilotVoice.planUnusedList")}</div>
              <div className="flex flex-wrap gap-1">
                {plan.unusedAudioCues.map((name) => (
                  <CueChip key={name} name={name} />
                ))}
              </div>
            </div>
          </PlanList>
        ) : null}
      </div>
    </div>
  );
}

/** What Save generates for a new voice: the bank from the picked audio, the `.vot` from its source voice. */
export function NewVoicePanel({
  plan,
  status,
  audioPath,
  disabled,
  onRetry,
}: {
  plan: NewVoicePlan | null;
  status: NewVoiceStatus;
  audioPath: string;
  disabled: boolean;
  onRetry: () => void;
}) {
  const { t } = useTranslation("test-lists");
  return (
    <section className="space-y-3 rounded-lg bg-muted/30 p-3" aria-label={t("pilotVoice.generated")}>
      <div className="space-y-1">
        <div className="text-xs font-medium">{t("pilotVoice.generated")}</div>
        <p className="text-xs text-muted-foreground text-pretty">{t("pilotVoice.generatedHint")}</p>
      </div>
      {status.kind === "loading" ? (
        <div className="space-y-2" aria-busy="true">
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <Skeleton className="h-28 rounded-lg" />
            <Skeleton className="h-28 rounded-lg" />
            <Skeleton className="h-28 rounded-lg" />
          </div>
          <p className="text-xs text-muted-foreground">{t("pilotVoice.planLoading")}</p>
        </div>
      ) : status.kind === "error" ? (
        <div className="space-y-2">
          <p role="alert" className="text-xs font-medium text-destructive text-pretty break-all">
            {t("pilotVoice.planFailed", { message: status.message })}
          </p>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={disabled}
            onClick={onRetry}
            className={cn("h-10", tactileClass)}
          >
            <RotateCw className="h-4 w-4" />
            {t("pilotVoice.planRetry")}
          </Button>
        </div>
      ) : plan ? (
        <PlanResult plan={plan} audioPath={audioPath} />
      ) : null}
    </section>
  );
}
