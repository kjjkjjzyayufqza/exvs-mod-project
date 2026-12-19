import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowUpRight, AudioLines, Boxes, ChevronDown, CodeXml, Flag, Map as MapIcon, PanelsTopLeft, Search, SlidersHorizontal, Users,
} from "lucide-react";
import { RouterItems } from "@/router/router";
import { Button } from "@/components/ui/button";
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { cn } from "@/lib/utils";
import { filterMainViewTabsForNav, groupMainViewTabs, MAIN_VIEW_TAB_META, type MainViewTabGroupId } from "./mainViewTabGroups";
import { useMainViewTabNavCollapsed } from "./useMainViewTabNavCollapsed";

const groupIcons: Record<MainViewTabGroupId, typeof Boxes> = {
  pack: Boxes, character: Users, sound: AudioLines, stage: MapIcon, gui: PanelsTopLeft, mission: Flag, msc: CodeXml, param: SlidersHorizontal,
};
const navTabs = filterMainViewTabsForNav(MAIN_VIEW_TAB_META);
const groups = groupMainViewTabs(navTabs);
const pages = RouterItems.filter(item => item.url !== "/" && !item.game);
/** Standalone sidebar pages that work on the same packs as a workspace group. */
const relatedGroup: Record<string, MainViewTabGroupId> = {
  "/SingleFhm2d": "pack",
  "/UnitModelEdit": "pack",
  "/ResourceRegistry": "pack",
  "/SceneEdit": "stage",
  "/MissionNodeEditor": "mission",
};

type Props = {
  activeTab: string;
  unsavedTabMap: Record<string, boolean>;
  onSelect: (key: string) => void;
  onOpenPage: (url: string) => void;
};

/**
 * EXVS2 workspace navigation: one row of editor groups, the selected group's editors below it,
 * a command search over every editor and sidebar page, and shortcuts to related pages.
 * Labels use the short English names from mainViewTabGroups in every locale.
 */
export function WorkspaceNavigation({ activeTab, unsavedTabMap, onSelect, onOpenPage }: Props) {
  const { t } = useTranslation("ob-workspace");
  const active = MAIN_VIEW_TAB_META.find(tab => tab.value === activeTab);
  const current = groups.find(group => group.id === active?.group) ?? groups[0];
  const lastTabByGroup = useRef<Partial<Record<MainViewTabGroupId, string>>>({});
  const { collapsed, setCollapsed, toggleCollapsed } = useMainViewTabNavCollapsed();
  const [searchOpen, setSearchOpen] = useState(false);
  const strip = useRef<HTMLElement>(null);
  useEffect(() => {
    if (active && !active.navHidden) lastTabByGroup.current[active.group] = active.value;
    strip.current?.querySelectorAll<HTMLElement>('[data-state="on"],[data-state="active"]').forEach(el =>
      el.scrollIntoView?.({ block: "nearest", inline: "nearest" }));
  }, [active, collapsed]);

  const pageLabel = (item: typeof pages[number]) => t("sidebar." + item.url.slice(1), { defaultValue: item.title });
  const dirty = <span className="size-1.5 shrink-0 rounded-full bg-amber-500" role="img" aria-label={t("dirty")} />;
  const shortcuts = pages.filter(page => relatedGroup[page.url] === current.id);

  function selectGroup(id: string) {
    if (collapsed) setCollapsed(false);
    // Clicking the selected group again only expands the editor row.
    const group = groups.find(item => item.id === id);
    if (!group || (group.id === current.id && !active?.navHidden)) return;
    onSelect(lastTabByGroup.current[group.id] || group.tabs[0].value);
  }
  function pick(action: () => void) {
    setSearchOpen(false);
    action();
  }

  return (
    <nav ref={strip} className="shrink-0 border-b bg-card/50" aria-label={t("editors")}>
      <div className="flex items-center gap-2 px-3 py-2">
        <ToggleGroup type="single" value={current.id} onValueChange={selectGroup} aria-label={t("editors")}
          className="custom-scrollbar-thin min-w-0 flex-1 justify-start overflow-x-auto">
          {groups.map(group => {
            const Icon = groupIcons[group.id];
            return (
              <ToggleGroupItem key={group.id} value={group.id} size="sm" aria-label={group.label}
                className="shrink-0 gap-1.5 px-3 text-[13px] text-muted-foreground hover:bg-muted/60 hover:text-foreground data-[state=on]:bg-primary/10 data-[state=on]:text-primary">
                <Icon />{group.label}
                {group.id === current.id && collapsed && active && <span className="text-xs">/ {active.shortName}</span>}
                {group.tabs.some(tab => unsavedTabMap[tab.value]) && dirty}
              </ToggleGroupItem>
            );
          })}
        </ToggleGroup>
        <Popover open={searchOpen} onOpenChange={setSearchOpen}>
          <PopoverTrigger asChild>
            <Button variant="outline" size="sm" className="h-8 shrink-0 gap-2 px-2.5 text-xs text-muted-foreground" aria-label={t("find")}>
              <Search /><span className="hidden xl:inline">{t("find")}</span>
            </Button>
          </PopoverTrigger>
          <PopoverContent align="end" className="w-80 p-0">
            <Command>
              <CommandInput placeholder={t("search")} />
              <CommandList className="max-h-[45vh]">
                <CommandEmpty>{t("none")}</CommandEmpty>
                <CommandGroup heading={t("sidebarPages")}>
                  {pages.map(page => (
                    <CommandItem key={page.url} value={page.url} keywords={[pageLabel(page), page.title]}
                      onSelect={() => pick(() => onOpenPage(page.url))}>
                      <page.icon className="text-muted-foreground" />{pageLabel(page)}
                      <ArrowUpRight className="ml-auto text-muted-foreground" />
                    </CommandItem>
                  ))}
                </CommandGroup>
                <CommandGroup heading={t("editors")}>
                  {navTabs.map(tab => (
                    <CommandItem key={tab.value} value={tab.value}
                      keywords={[tab.shortName, tab.name, t("tabs." + tab.value), groups.find(group => group.id === tab.group)?.label ?? ""]}
                      onSelect={() => pick(() => onSelect(tab.value))}
                      className={cn(activeTab === tab.value && "text-primary")}>
                      <span className="w-16 shrink-0 text-xs text-muted-foreground">
                        {groups.find(group => group.id === tab.group)?.label}
                      </span>
                      {tab.shortName}{unsavedTabMap[tab.value] && dirty}
                    </CommandItem>
                  ))}
                </CommandGroup>
              </CommandList>
            </Command>
          </PopoverContent>
        </Popover>
        <Button variant="ghost" size="icon" className="size-8 shrink-0 text-muted-foreground" aria-expanded={!collapsed}
          aria-label={t(collapsed ? "expand" : "collapse")} title={t(collapsed ? "expand" : "collapse")} onClick={toggleCollapsed}>
          <ChevronDown className={cn("transition-transform", !collapsed && "rotate-180")} />
        </Button>
      </div>
      <div className={cn("custom-scrollbar-thin flex items-center gap-3 overflow-x-auto px-3", collapsed && "hidden")}>
        <TabsList aria-label={current.label} className="flex h-auto shrink-0 justify-start gap-1 rounded-none bg-transparent p-0">
          {current.tabs.map(tab => (
            <TabsTrigger key={tab.value} id={"mainview-tab-" + tab.value} value={tab.value} title={tab.name}
              className="h-9 shrink-0 gap-2 rounded-none border-b-2 border-transparent px-3 text-[13px] text-muted-foreground hover:text-foreground data-[state=active]:border-primary data-[state=active]:bg-transparent data-[state=active]:text-foreground data-[state=active]:shadow-none">
              {tab.shortName}{unsavedTabMap[tab.value] && dirty}
            </TabsTrigger>
          ))}
        </TabsList>
        {shortcuts.length > 0 && (
          <div role="group" aria-label={t("sidebarPages")} className="flex shrink-0 items-center gap-1 border-l pl-3">
            {shortcuts.map(page => (
              <Button key={page.url} variant="ghost" size="sm" className="h-7 gap-1 px-2 text-xs text-muted-foreground"
                onClick={() => onOpenPage(page.url)}>
                {pageLabel(page)}<ArrowUpRight className="size-3.5" />
              </Button>
            ))}
          </div>
        )}
      </div>
    </nav>
  );
}
