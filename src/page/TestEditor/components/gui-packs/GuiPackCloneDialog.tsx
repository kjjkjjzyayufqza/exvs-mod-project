import { useMemo, useState } from "react";
import { CopyPlus } from "lucide-react";
import { useTranslation } from "react-i18next";

import { AppRndModalShell } from "@/components/AppRndModalShell";
import { Fhm2dNameField } from "@/components/fhm2d-metadata";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { cloneGuiPackForConsumer } from "@/services/guiPacks/guiPackApi";
import { defaultCloneStructureName, formatDplid, guiPackDisplayName } from "@/services/guiPacks/guiPackModel";
import type { ClonedGuiPackResult, GuiPackContext } from "@/services/guiPacks/guiPackTypes";
import { sanitizeFhm2dStructureName } from "@/utils/fhm2dStructureMetadata";
import { GuiPackSourceBadge } from "./GuiPackCell";
import { GuiPackFolderTarget } from "./GuiPackViewParts";
import { useGuiPackFolderPlan } from "./useGuiPackFolderPlan";
import { useGuiPackCandidates } from "./useGuiPackCandidates";
import { useGuiPackStatuses } from "./useGuiPackStatuses";

const CLONE_DIMENSIONS = { width: 560, height: 600, minWidth: 440, minHeight: 440 };

type GuiPackCloneDialogProps = {
  donorDplid: number;
  /** Table and row the clone is for, e.g. `hud-list|0x437D0FBF`. */
  consumerKey: string;
  context: GuiPackContext;
  onClose: () => void;
  onCloned: (result: ClonedGuiPackResult) => void;
};

export function GuiPackCloneDialog({ donorDplid, consumerKey, context, onClose, onCloned }: GuiPackCloneDialogProps) {
  const { t } = useTranslation("test-gui-packs");
  const { candidates, workspacePacks, isLoading } = useGuiPackCandidates(context.workspaceRoot);
  const { statuses } = useGuiPackStatuses(context, [donorDplid]);
  const donorStatus = statuses.get(donorDplid);
  const donorCandidate = candidates.find((candidate) => candidate.dplid === donorDplid);
  const donorName = donorCandidate?.name ?? guiPackDisplayName(donorDplid, donorStatus);
  const occupiedNames = useMemo(() => new Set(workspacePacks.map((pack) => pack.name)), [workspacePacks]);
  const [nameDraft, setNameDraft] = useState<string | null>(null);
  const [packagePathDraft, setPackagePathDraft] = useState<string | null>(null);
  const [isCloning, setIsCloning] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const name = nameDraft ?? defaultCloneStructureName(sanitizeFhm2dStructureName(donorName), occupiedNames);
  const packagePath = packagePathDraft ?? donorCandidate?.packagePath ?? "";
  const donorUsable = donorStatus !== undefined && donorStatus.source !== "missing" && donorStatus.source !== "empty";
  const folderPlan = useGuiPackFolderPlan(context.workspaceRoot, packagePath, name, "clone");
  const folderFree = folderPlan.plan !== null && !folderPlan.plan.exists && !folderPlan.isChecking;
  const canClone = !isLoading && !isCloning && donorUsable && folderFree;

  const handleClone = async () => {
    setIsCloning(true);
    setError(null);
    try {
      const result = await cloneGuiPackForConsumer({
        dplCachePath: context.dplCachePath,
        workspaceRoot: context.workspaceRoot,
        obModPath: context.obModPath,
        donorHash: donorDplid,
        consumerKey,
        structureName: name,
        packagePath: packagePath.trim(),
      });
      onCloned(result);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setIsCloning(false);
    }
  };

  return (
    <AppRndModalShell
      titleId="gui-pack-clone-title"
      title={t("clone.title")}
      subtitle={t("clone.subtitle")}
      headerIcon={<CopyPlus className="h-5 w-5 text-primary" />}
      dimensions={CLONE_DIMENSIONS}
      storageKey="app.rnd-size.gui-pack-clone"
      onClose={onClose}
      closeDisabled={isCloning}
      footer={
        <div className="flex items-center justify-end gap-2 px-4 py-3">
          <Button size="sm" variant="outline" disabled={isCloning} onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button size="sm" disabled={!canClone} onClick={() => void handleClone()}>
            {isCloning ? t("clone.cloning") : t("clone.clone")}
          </Button>
        </div>
      }
    >
      <div className="min-h-0 flex-1 space-y-4 overflow-y-auto p-4">
        <div className="space-y-1 rounded-md border bg-muted/20 p-3 text-xs">
          <div className="text-muted-foreground">{t("clone.donor")}</div>
          <div className="flex min-w-0 items-center gap-2">
            <span className="truncate font-medium" data-i18n-ignore="">
              {donorName}
            </span>
            <span className="font-mono text-muted-foreground" data-i18n-ignore="">
              {formatDplid(donorDplid)}
            </span>
            <GuiPackSourceBadge status={donorStatus} />
          </div>
          <div className="text-muted-foreground">
            {t("clone.consumer")}{" "}
            <span className="font-mono text-foreground" data-i18n-ignore="">
              {consumerKey}
            </span>
          </div>
        </div>
        <Fhm2dNameField
          id="gui-pack-clone-name"
          label={t("clone.name")}
          value={name}
          onChange={setNameDraft}
          sourceNameOrPath={formatDplid(donorDplid)}
          routePrefix="009gui"
          description={t("clone.nameHint")}
        />
        <div className="space-y-1.5">
          <Label htmlFor="gui-pack-clone-package">{t("clone.packagePath")}</Label>
          <p className="text-xs text-muted-foreground">{t("clone.packagePathHint")}</p>
          <Input
            id="gui-pack-clone-package"
            value={packagePath}
            placeholder="009gui/flash/ingamehud/custom/hud_000"
            data-i18n-ignore=""
            onChange={(event) => setPackagePathDraft(event.target.value)}
          />
        </div>
        <GuiPackFolderTarget {...folderPlan} />
        <p className="text-xs text-muted-foreground">{t("clone.afterClone")}</p>
        {error ? (
          <div className="whitespace-pre-wrap break-all text-xs text-destructive" data-i18n-ignore="">
            {error}
          </div>
        ) : null}
      </div>
    </AppRndModalShell>
  );
}
