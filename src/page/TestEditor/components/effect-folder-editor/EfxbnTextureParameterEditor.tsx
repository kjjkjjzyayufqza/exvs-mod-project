import { useTranslation } from "react-i18next";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { EfxbnNumberInput } from "./EfxbnNumberInput";
import { setEfxbnTextureParameterField, type EfxbnDocument } from "./efxbnDocument";
import { EFXBN_TEXTURE_FIELDS, readEfxbnTextureField, type EfxbnTextureField } from "./efxbnTextureSchema";

export function EfxbnTextureParameterEditor({
  document, parameterIndex, disabled, onChange, onError,
}: {
  document: EfxbnDocument;
  parameterIndex: number;
  disabled?: boolean;
  onChange: (next: EfxbnDocument) => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("test-effect-folder");
  const parameter = document.summary.modelControls[parameterIndex];
  if (!parameter) return null;
  const commit = (field: EfxbnTextureField, value: number) => {
    try {
      onChange(setEfxbnTextureParameterField(document, parameterIndex, field, value));
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <details className="pt-1 text-[10px]">
      <summary className="cursor-pointer text-muted-foreground">{t("block.parameterSettings")}</summary>
      <div className="space-y-1 pt-2">
        {EFXBN_TEXTURE_FIELDS.map((field) => {
          const value = readEfxbnTextureField(parameter, field);
          const label = t(`textureFields.${field.key}`, { defaultValue: field.label });
          const fieldLabel = field.component === undefined ? label : `${label} ${field.component + 1}`;
          return (
            <label key={`${field.key}.${field.component ?? "scalar"}`}
              className="grid grid-cols-[minmax(0,1fr)_100px] items-center gap-2"
              title={`SEfxTextureParameter +0x${field.offset.toString(16).toUpperCase()}`}>
              <span className="truncate">{fieldLabel}</span>
              {field.options ? (
                <Select value={String(value)} disabled={disabled}
                  onValueChange={(next) => commit(field, Number(next))}>
                  <SelectTrigger aria-label={fieldLabel} className="h-6 px-1 text-[10px]"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    {!field.options[value] && <SelectItem value={String(value)}>{String(value)}</SelectItem>}
                    {field.options.map((option, index) => (
                      <SelectItem key={index} value={String(index)} className="text-[10px]" data-i18n-ignore="">
                        {t(`textureOptions.${field.key}.${index}`, { defaultValue: option })}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              ) : (
                <EfxbnNumberInput value={value} integral={field.integral ?? false} disabled={disabled}
                  ariaLabel={fieldLabel} onCommit={(next) => commit(field, next)} />
              )}
            </label>
          );
        })}
      </div>
    </details>
  );
}
