import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AudioLines, Boxes, ChevronDown, CodeXml, Flag, Map, PanelsTopLeft, Search, SlidersHorizontal, Users } from "lucide-react";
import { TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { cn } from "@/lib/utils";
import { filterMainViewTabsForNav, groupMainViewTabs, MAIN_VIEW_TAB_META } from "./mainViewTabGroups";
import { useMainViewTabNavCollapsed } from "./useMainViewTabNavCollapsed";

const icons = { pack: Boxes, character: Users, sound: AudioLines, stage: Map, gui: PanelsTopLeft, mission: Flag, msc: CodeXml, param: SlidersHorizontal };
const tabs = filterMainViewTabsForNav(MAIN_VIEW_TAB_META);
const groups = groupMainViewTabs(tabs);

type Props = {
  activeTab: string;
  unsavedTabMap: Record<string, boolean>;
  onSelect: (key: string) => void;
};

export function WorkspaceNavigation({ activeTab, unsavedTabMap, onSelect }: Props) {
  const { t } = useTranslation("ob-workspace");
  const active = MAIN_VIEW_TAB_META.find(tab => tab.value === activeTab);
  const current = groups.find(group => group.id === active?.group) ?? groups[0];
  const last = useRef<Record<string, string>>({});
  const { collapsed, setCollapsed, toggleCollapsed } = useMainViewTabNavCollapsed();
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const strip = useRef<HTMLElement>(null);
  useEffect(() => {
    if (active && !active.navHidden) last.current[active.group] = active.value;
    strip.current?.querySelectorAll<HTMLElement>('[aria-pressed="true"],[data-state="active"]').forEach(el =>
      el.scrollIntoView?.({ block: "nearest", inline: "nearest" }));
  }, [active, collapsed]);

  const label = (value: string) => t("tabs." + value);
  const groupName = (id: string) => t("groups." + id);
  const dirty = <span className="size-1.5 shrink-0 rounded-full bg-amber-500" role="img" aria-label={t("dirty")} />;
  const matches = tabs.filter(tab =>
    [label(tab.value), groupName(tab.group), tab.name, tab.shortName, tab.value].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
  function select(key: string) {
    setSearchOpen(false);
    setQuery("");
    onSelect(key);
  }

  return (
    <nav ref={strip} className="shrink-0 border-b bg-card" aria-label={t("editors")}>
      <div className="flex items-center gap-2 px-3 py-2">
        <div className="custom-scrollbar-thin flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
          {groups.map(group => {
            const Icon = icons[group.id];
            const selected = group.id === current.id;
            return <button key={group.id} type="button" aria-pressed={selected}
              className={cn("inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md px-3 text-[13px] font-medium transition-colors",
                selected ? "bg-sky-500/15 text-sky-700 dark:text-sky-300" : "text-muted-foreground hover:bg-muted hover:text-foreground")}
              onClick={() => {
                if (collapsed) setCollapsed(false);
                if (!selected || active?.navHidden) onSelect(last.current[group.id] || group.tabs[0].value);
              }}>
              <Icon className="size-4" />{groupName(group.id)}
              {selected && collapsed && active && <span className="text-xs">/ {label(active.value)}</span>}
              {group.tabs.some(tab => unsavedTabMap[tab.value]) && dirty}
            </button>;
          })}
        </div>
        <Popover open={searchOpen} onOpenChange={open => { setSearchOpen(open); setQuery(""); }}>
          <PopoverTrigger asChild>
            <button className="inline-flex h-8 shrink-0 items-center gap-2 rounded-md border bg-background/60 px-2.5 text-xs text-muted-foreground hover:text-foreground"
              aria-label={t("find")}><Search className="size-4" /><span className="hidden xl:inline">{t("find")}</span></button>
          </PopoverTrigger>
          <PopoverContent align="end" className="w-80 p-1.5">
            <input className="h-9 w-full border-b px-2 text-sm outline-none" placeholder={t("search")}
              value={query} onChange={e => setQuery(e.target.value)}
              onKeyDown={e => {
                if (e.key === "Enter" && !e.nativeEvent.isComposing && matches[0]) select(matches[0].value);
              }} />
            <div className="max-h-[45vh] overflow-auto pt-1">
              {!matches.length && <p className="p-4 text-center text-sm text-muted-foreground">{t("none")}</p>}
              {matches.map(tab => <button key={tab.value} type="button" onClick={() => select(tab.value)}
                className={cn("flex w-full items-center gap-2 rounded px-2 py-2 text-sm hover:bg-accent",
                  activeTab === tab.value && "bg-sky-500/10")}>
                <span className="w-16 text-left text-xs text-muted-foreground">{groupName(tab.group)}</span>
                {label(tab.value)}{unsavedTabMap[tab.value] && dirty}
              </button>)}
            </div>
          </PopoverContent>
        </Popover>
        <button aria-expanded={!collapsed} aria-label={t(collapsed ? "expand" : "collapse")}
          title={t(collapsed ? "expand" : "collapse")} onClick={toggleCollapsed}
          className="grid size-8 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-muted">
          <ChevronDown className={cn("size-4", !collapsed && "rotate-180")} />
        </button>
      </div>
      <TabsList aria-label={groupName(current.id)} className={cn("custom-scrollbar-thin flex h-auto w-full justify-start gap-1 overflow-x-auto rounded-none bg-transparent px-3 py-0", collapsed && "hidden")}>
        {current.tabs.map(tab => <TabsTrigger key={tab.value} id={"mainview-tab-" + tab.value} aria-controls={"mainview-panel-" + tab.value} value={tab.value}
          title={tab.name} className="h-9 shrink-0 gap-2 rounded-none border-b-2 border-transparent px-3 text-[13px] text-muted-foreground hover:text-foreground data-[state=active]:border-sky-500 data-[state=active]:bg-transparent data-[state=active]:text-foreground data-[state=active]:shadow-none">
          {label(tab.value)}{unsavedTabMap[tab.value] && dirty}
        </TabsTrigger>)}
      </TabsList>
    </nav>
  );
}
