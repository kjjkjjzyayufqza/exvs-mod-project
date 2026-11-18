import type { ReactNode } from "react";
import { ChevronDown, ChevronRight, type LucideIcon } from "lucide-react";
import { cn } from "@/lib/utils";

/** Common row presentation for format-specific Unit Model tree adapters. */
export function unitModelResourceTreeRowClassName(selected: boolean, focused = false): string {
  return cn(
    "group flex h-7 min-w-0 cursor-pointer select-none items-center gap-1.5 rounded-md pr-1.5 transition-colors hover:bg-muted/60",
    selected && "bg-primary/10 text-primary",
    focused && "ring-1 ring-inset ring-ring/60",
  );
}

export function UnitModelResourceTreeLabel({
  folder, open, icon: Icon, label, selected, children,
}: {
  folder: boolean;
  open: boolean;
  icon: LucideIcon;
  label: string;
  selected: boolean;
  children?: ReactNode;
}) {
  return <>
    {folder
      ? open ? <ChevronDown className="h-3.5 w-3.5 shrink-0 text-muted-foreground" aria-hidden /> : <ChevronRight className="h-3.5 w-3.5 shrink-0 text-muted-foreground" aria-hidden />
      : <span className="w-3.5 shrink-0" aria-hidden />}
    <Icon className={cn("h-3.5 w-3.5 shrink-0", selected ? "text-primary" : "text-muted-foreground")} aria-hidden />
    <span className="min-w-0 truncate text-[13px] leading-5">{label}</span>
    {children}
  </>;
}
