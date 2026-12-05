import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import { FilePenLine, Loader2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import type { UnitModelStructureTree } from "../utils/unitModelStructureTree";

interface UnitModelControlNameRepairButtonProps {
  structureJsonPath: string;
  tree: UnitModelStructureTree;
  controlEditorsOpen: boolean;
  busy: boolean;
  onBusyChange: (busy: boolean) => void;
  onRepaired: () => void;
}

interface RepairInspection {
  fileCount: number;
}

interface RepairResult extends RepairInspection {
  backupDirectory: string;
}

export function UnitModelControlNameRepairButton({
  structureJsonPath,
  tree,
  controlEditorsOpen,
  busy,
  onBusyChange,
  onRepaired,
}: UnitModelControlNameRepairButtonProps) {
  const { t } = useTranslation("unit-source-tree");
  const scope = useMemo(() => ({ structureJsonPath, tree }), [structureJsonPath, tree]);
  const activeScope = useRef<typeof scope | null>(null);
  const [inspection, setInspection] = useState<(RepairInspection & { scope: typeof scope }) | null>(null);
  const editorsOpen = useRef(controlEditorsOpen);
  editorsOpen.current = controlEditorsOpen;

  useEffect(() => {
    activeScope.current = scope;
    void invoke<RepairInspection>("inspect_unit_model_control_repair", { structureJsonPath }).then((result) => {
      if (activeScope.current === scope) setInspection({ scope, fileCount: result.fileCount });
    }).catch(() => {
      if (activeScope.current === scope) setInspection(null);
    });
    return () => { activeScope.current = null; };
  }, [scope, structureJsonPath]);

  if (inspection?.scope !== scope || !(inspection.fileCount > 0)) return null;

  async function repair() {
    if (busy || editorsOpen.current || !inspection) return;
    onBusyChange(true);
    try {
      const approved = await confirm(t("tree.repairControlsConfirm", { count: inspection.fileCount }), {
        title: t("tree.repairControls"),
        kind: "warning",
      });
      if (!approved || activeScope.current !== scope || editorsOpen.current) return;

      const result = await invoke<RepairResult>("repair_unit_model_control_names", { structureJsonPath });
      if (activeScope.current?.structureJsonPath === structureJsonPath) {
        setInspection(null);
        onRepaired();
      }
      if (result.fileCount > 0) {
        toast.success(t("tree.repairControlsComplete", { count: result.fileCount }), {
          description: t("tree.repairControlsBackup", { backupDirectory: result.backupDirectory }),
        });
      }
    } catch (error) {
      toast.error(t("tree.repairControlsFailed"), { description: String(error) });
    } finally {
      onBusyChange(false);
    }
  }

  const title = t(controlEditorsOpen ? "tree.repairControlsCloseEditors" : "tree.repairControlsTitle");
  return (
    <Button
      type="button"
      variant="outline"
      size="sm"
      className="h-7 gap-1 px-2 text-[11px]"
      disabled={controlEditorsOpen || busy}
      title={title}
      onClick={() => void repair()}
    >
      {busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <FilePenLine className="h-3.5 w-3.5" />}
      {t("tree.repairControls")}
    </Button>
  );
}
