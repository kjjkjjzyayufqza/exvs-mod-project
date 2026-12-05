import { memo, useId, useMemo } from "react";
import { useTranslation, type UseTranslationResponse } from "react-i18next";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import type {
  UnitModelJointMappingPlan,
  UnitModelJointMappingRow,
} from "../utils/unitModelModelService";

type JointIdError = "invalid" | "duplicate" | "reserved";
type JointMappingEdits = Readonly<Record<number, string>>;

function formatJointId(hashId: number): string {
  return `0x${hashId.toString(16).toUpperCase().padStart(8, "0")}`;
}

function parseJointId(text: string): number | null {
  const hex = text.trim().replace(/^0x/i, "");
  return /^[0-9a-f]{1,8}$/i.test(hex) ? Number.parseInt(hex, 16) : null;
}

export function validateUnitModelJointMapping(plan: UnitModelJointMappingPlan, edits: JointMappingEdits) {
  const reservedIds = new Set(plan.reservedIds);
  const assignedRows = new Map<number, number>();
  const errors = new Map<number, JointIdError>();
  const rows = plan.rows.map(({ boneName, hashId: originalId, inherited }, index) => {
    if (inherited) return { boneName, hashId: originalId };

    const text = edits[index];
    const hashId = text === undefined ? originalId : parseJointId(text);
    if (hashId === null || hashId === 0) {
      errors.set(index, "invalid");
      return { boneName, hashId: originalId };
    }

    if (reservedIds.has(hashId)) {
      errors.set(index, "reserved");
    } else {
      const otherRow = assignedRows.get(hashId);
      if (otherRow === undefined) {
        assignedRows.set(hashId, index);
      } else {
        errors.set(otherRow, "duplicate");
        errors.set(index, "duplicate");
      }
    }
    return { boneName, hashId };
  });

  return { rows: errors.size === 0 ? rows : null, errors };
}

interface UnitModelJointMappingEditorProps {
  plan: UnitModelJointMappingPlan;
  edits: JointMappingEdits;
  onEdit: (rowIndex: number, text: string) => void;
}

interface JointMappingRowProps {
  row: UnitModelJointMappingRow;
  index: number;
  edit?: string;
  error?: JointIdError;
  onEdit: UnitModelJointMappingEditorProps["onEdit"];
  t: UseTranslationResponse<"unit-inspector-manager", undefined>["t"];
}

const JointMappingRow = memo(function JointMappingRow({ row, index, edit, error, onEdit, t }: JointMappingRowProps) {
  const errorId = useId();
  return (
    <tr className="border-b border-border/60 last:border-0">
      <th scope="row" className="px-2 py-2 align-top font-medium text-foreground sm:px-3">
        <span className="block break-all">{row.boneName}</span>
        <span className="mt-0.5 block text-xs font-normal text-muted-foreground">
          {t(row.inherited ? "manager.jointMapping.inherited" : "manager.jointMapping.new")}
        </span>
      </th>
      <td className="px-2 py-2 align-top sm:px-3">
        {row.inherited ? (
          <code className="inline-block px-2 py-1.5 font-mono text-xs tabular-nums text-muted-foreground">
            {formatJointId(row.hashId)}
          </code>
        ) : (
          <>
            <Input
              className={cn(
                "h-8 max-w-40 border-yellow-600 bg-background px-2 font-mono text-xs tabular-nums transition-none dark:border-yellow-400",
                error && "aria-invalid:ring-1 aria-invalid:ring-destructive focus-visible:ring-2 focus-visible:ring-ring",
              )}
              value={edit ?? formatJointId(row.hashId)}
              onChange={(event) => onEdit(index, event.currentTarget.value)}
              aria-label={t("manager.jointMapping.field", { bone: row.boneName })}
              aria-invalid={!!error}
              aria-describedby={error ? errorId : undefined}
              required
              autoComplete="off"
              spellCheck={false}
            />
            {error && (
              <p id={errorId} className="mt-1 text-xs text-destructive">
                {t(`manager.jointMapping.errors.${error}`)}
              </p>
            )}
          </>
        )}
      </td>
    </tr>
  );
});

export function UnitModelJointMappingEditor({ plan, edits, onEdit }: UnitModelJointMappingEditorProps) {
  const { t } = useTranslation("unit-inspector-manager");
  const { errors } = useMemo(() => validateUnitModelJointMapping(plan, edits), [plan, edits]);

  if (plan.rows.length === 0) {
    return <p className="py-3 text-sm text-muted-foreground">{t("manager.jointMapping.empty")}</p>;
  }

  return (
    <div className="min-w-0 space-y-3">
      <p className="text-sm text-muted-foreground">{t("manager.jointMapping.help")}</p>
      <table className="w-full table-fixed border-collapse text-left text-sm">
        <caption className="sr-only">{t("manager.jointMapping.caption")}</caption>
        <thead className="border-y border-border bg-muted/50 text-xs text-muted-foreground">
          <tr>
            <th scope="col" className="w-3/5 px-2 py-2 font-medium sm:px-3">{t("manager.jointMapping.bone")}</th>
            <th scope="col" className="px-2 py-2 font-medium sm:px-3">{t("manager.jointMapping.hash")}</th>
          </tr>
        </thead>
        <tbody>
          {plan.rows.map((row, index) => (
            <JointMappingRow
              key={index}
              row={row}
              index={index}
              edit={edits[index]}
              error={errors.get(index)}
              onEdit={onEdit}
              t={t}
            />
          ))}
        </tbody>
      </table>
    </div>
  );
}
