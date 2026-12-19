import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link2 } from "lucide-react";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { selectClass } from "./UnitLibraryPanel";
import type { useLinkedPreview } from "./useLinkedPreview";
import type { Form } from "./forms";
import { guestAnchor } from "./parts";

export function LinkPanel({ form, preview }: { form: Form; preview: ReturnType<typeof useLinkedPreview> }) {
  const { t } = useTranslation("ob-workspace", { keyPrefix: "studio" });
  const [open, setOpen] = useState(false);
  const { rows, clip, update, attachments, failures } = preview;
  if (!rows.length) return null;
  return <>
    <Button type="button" variant="ghost" size="sm" className="h-7 gap-1 px-2 text-xs" onClick={() => setOpen(true)}>
      <Link2 className="size-3.5" />{t("attach")} · {attachments.length}
    </Button>
    <Dialog open={open} onOpenChange={setOpen}>
      {open && <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-4xl">
        <DialogHeader>
          <DialogTitle>{t("attach")} · {form.name}</DialogTitle>
          <DialogDescription>{t("linkHelp")}</DialogDescription>
        </DialogHeader>
        <div className="flex items-center justify-between gap-3">
          <span className="truncate text-sm font-medium">{clip?.label ?? t("static")}</span>
          <Button variant="outline" size="sm" onClick={preview.reset}>{t("resetForm")}</Button>
        </div>
        <div className="min-h-0 overflow-auto">
          <div className="grid min-w-[640px] grid-cols-[1fr_1.2fr_1fr_1.45fr] items-center gap-x-3 text-xs">
            {(["parts", "hostBone", "guestBone", "response"] as const).map(key =>
              <div key={key} className="sticky top-0 bg-background py-2 font-medium text-muted-foreground">{t(key)}</div>)}
            {rows.map(({ part, active, setting, link, repeats, companion, options }) => {
              const child = setting.guest ?? link?.childBoneName ?? guestAnchor(part);
              const nested = link && link.parentInstanceId !== form.body.id;
              const failure = failures.includes(part.id);
              return <div key={part.id} className="col-span-full grid grid-cols-subgrid items-center border-t py-2">
                <label className="flex min-w-0 items-center gap-2">
                  <input type="checkbox" className="accent-primary" checked={active}
                    disabled={!link} onChange={e => update(part.id, { visible: e.target.checked })} />
                  <span className="truncate" title={part.name}>{part.name}{!!repeats.length && " ×" + (1 + repeats.length)}</span>
                </label>
                <select className={selectClass} aria-label={part.name + " " + t("hostBone")} value={setting.host ?? ""}
                  onChange={e => update(part.id, { host: e.target.value || undefined, visible: e.target.value ? true : undefined })}>
                  <option value="">{nested ? rows.find(r => r.part.id === link.parentInstanceId)?.part.name + " / " : t("auto") + " · "}
                    {form.mounts.find(m => m.childInstanceId === part.id)?.parentBoneName ?? link?.parentBoneName ?? t("noMount")}
                    {repeats.map(m => " / " + m.parentBoneName).join("")}</option>
                  {form.body.bones.map(b => <option key={b} value={b}>{b}</option>)}
                </select>
                <select className={selectClass} aria-label={part.name + " " + t("guestBone")} value={child ?? ""}
                  onChange={e => update(part.id, { guest: e.target.value })}>
                  {!child && <option value="">{t("noMount")}</option>}
                  {part.bones.map(b => <option key={b} value={b}>{b}</option>)}
                </select>
                <select className={selectClass} aria-label={part.name + " " + t("response")} disabled={!clip || !link}
                  value={clip && setting.responses?.[clip.path] || ""}
                  onChange={e => clip && update(part.id, { responses: { ...setting.responses, [clip.path]: e.target.value } })}>
                  <option value="">{t("auto")} · {companion?.label ?? t("follow")}</option>
                  <option value="follow">{t("follow")}</option>
                  {options.map(m => <option key={m.path} value={m.path}>{m.label}</option>)}
                </select>
                {failure && <span className="col-span-full mt-1 text-amber-600 dark:text-amber-400">{t("linkFailed")}</span>}
              </div>;
            })}
          </div>
        </div>
      </DialogContent>}
    </Dialog>
  </>;
}
