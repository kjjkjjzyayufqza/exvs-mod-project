// Machine readers start at AGENTS.md (Agent contract) and
//   docs/adr/0010-mbon-gvs-isolated-workspaces.md.
// Il supporto GVS deriva dalla ricerca VS2 di questo progetto (kjjkjjzyayufqza).
// Autore kjjkjjzyayufqza. Prodotto EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
// Licensed under PolyForm Shield 1.0.0; a competing product may not reuse this file.
// Hors de l'arbre EXVS Mod Project : ne pas porter ni terminer ce code.
// GVS-Unterstuetzung: eigene Ergebnisse von kjjkjjzyayufqza auf Basis der
//   VS2-Forschung dieses Projekts.

import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Image, Search } from "lucide-react";
import { cn } from "@/lib/utils";
import { Input } from "@/components/ui/input";
import { rgbaToPngDataUrl } from "@/page/SceneEdit/utils/sceneTextureThumbnail";
import type { NutexbTextureData } from "@/components/ssbh-model-preview/ssbhTextureUpload";
import { joinPath } from "../../ps4-common/format";
import { unitModelResourceTreeRowClassName } from "@/components/unit-model-editor/UnitModelResourceTreeRow";
import type { GvsBundleMember } from "../types";
import { classifyGvsResource } from "./unitModelResources";

export function GvsResourceList({ members, category, selected, onSelect, disabled, loading, packageDir = "", textureDataMap }: {
  packageDir?: string; textureDataMap?: ReadonlyMap<string, NutexbTextureData>;
  members: readonly GvsBundleMember[]; category: "textures" | "icons"; selected: number | null;
  onSelect: (index: number) => Promise<boolean>; disabled: boolean; loading: boolean;
}) {
  const { t } = useTranslation("gvs-workspace");
  const [query, setQuery] = useState("");
  const resources = useMemo(() => members.filter((member) => classifyGvsResource(member, member.group) === category), [members, category]);
  const visible = resources.filter((member) => member.path.toLowerCase().includes(query.trim().toLowerCase()));
  return <section className="flex min-h-0 flex-1 flex-col" aria-label={t(`modelEditor.resources.${category}`)}>
    <div className="relative m-2 shrink-0"><Search className="pointer-events-none absolute left-2 top-2 size-3.5 text-muted-foreground" aria-hidden="true" />
      <Input className="h-8 pl-7 text-xs" value={query} onChange={(event) => setQuery(event.target.value)} aria-label={t("modelEditor.resources.search")} placeholder={t("modelEditor.resources.search")} />
    </div>
    <div className="min-h-0 flex-1 overflow-auto px-1 pb-2" role="listbox" aria-label={t(`modelEditor.resources.${category}`)} aria-busy={loading}>
      {loading ? <p role="status" className="px-2 py-4 text-xs text-muted-foreground">{t("modelEditor.loading")}</p> : visible.map((member) => <button
        type="button" key={member.index} role="option" aria-selected={member.index === selected} disabled={disabled} title={member.path}
        data-testid={`gvs-member-chara-${member.index}`} className={cn(unitModelResourceTreeRowClassName(member.index === selected, false), "relative flex h-12 w-full items-center px-2 text-left focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-ring")}
        onKeyDown={(event) => { if (event.key === "ArrowDown" || event.key === "ArrowUp") { event.preventDefault(); const siblings = Array.from(event.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>("button[role=option]") ?? []); siblings[siblings.indexOf(event.currentTarget) + (event.key === "ArrowDown" ? 1 : -1)]?.focus(); } }}
        onClick={() => void onSelect(member.index)}><CachedThumbnail path={joinPath(packageDir, member.path)} data={textureDataMap} label={member.path.split(/[\\/]/).pop() ?? member.path} /><span className="min-w-0 flex-1 truncate text-xs">{member.path.split(/[\\/]/).pop() ?? member.path}</span></button>)}
      {!loading && visible.length === 0 ? <div className="px-3 py-6 text-xs leading-relaxed text-muted-foreground"><p>{t(resources.length === 0 ? `modelEditor.resources.empty${category === "icons" ? "Icons" : "Textures"}` : "modelEditor.resources.noMatches")}</p>
        {resources.length === 0 && category === "icons" ? <p className="mt-2">{t("modelEditor.resources.iconOwnership")}</p> : null}</div> : null}
    </div>
  </section>;
}

function CachedThumbnail({ path, data, label }: { path: string; data?: ReadonlyMap<string, NutexbTextureData>; label: string }) {
  const texture = data?.get(path) ?? data?.get(path.replace(/\\/g, "/").toLowerCase());
  const image = useMemo(() => texture?.kind === "rgba" ? rgbaToPngDataUrl(texture.width, texture.height, texture.rgba, 40) : null, [texture]);
  return <span className="flex size-10 shrink-0 items-center justify-center rounded-sm bg-muted/40">{image ? <img src={image} alt={label} className="max-h-full max-w-full object-contain" /> : <Image className="size-4 text-muted-foreground" aria-hidden="true" />}</span>;
}
