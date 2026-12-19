import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Clapperboard, FolderOpen } from "lucide-react";
import { toast } from "sonner";
import {
  AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter,
  AlertDialogHeader, AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { TooltipProvider } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { useIsKeepAliveRouteActive } from "@/layout/KeepAliveContext";
import { useNavigationGuardRegistration } from "@/layout/NavigationGuardContext";
import { pickPath } from "@/lib/dialogPathMemory";
import { changedPaths, useStoryEditorStore, type StoryBottomTab, type StoryLeftTab } from "./store/storyEditorStore";
import { useStorySettingsStore } from "./store/storySettingsStore";
import { useStoryValidation } from "./hooks/useStoryValidation";
import { useOpenChapter, useStoryTimeline } from "./hooks/useStoryTimeline";
import { useChapterStage } from "./hooks/useStoryStage";
import { useStoryShortcuts } from "./hooks/useStoryShortcuts";
import { usePlaybackClock, useStoryAudio } from "./hooks/useStoryPlayback";
import { useStorySourceSync } from "./hooks/useStorySourceSync";
import { storySourceExists } from "@/services/storyEditor/storyEditorService";
import { installStoryAiBridge, setAiSurface, setAiTimeline } from "./utils/aiBridge";
import { errorText, lintSource, openSource, overwriteAll, packSource, reloadSource, saveAll, SaveConflictError } from "./utils/storyCommands";
import { StoryToolbar } from "./components/StoryToolbar";
import { StoryHierarchy } from "./components/StoryHierarchy";
import { StoryNavigator } from "./components/StoryNavigator";
import { StoryInspector } from "./components/inspector/StoryInspector";
import { StoryViewport } from "./components/viewport/StoryViewport";
import { StorySequencer } from "./components/StorySequencer";
import { StorySettingsDialog } from "./components/StorySettingsDialog";
import { ProblemsDock } from "./components/docks/ProblemsDock";
import { ConsoleDock } from "./components/docks/ConsoleDock";
import { TextsDock } from "./components/docks/TextsDock";
import { VoiceDock } from "./components/docks/VoiceDock";
import { MediaDock } from "./components/docks/MediaDock";
import "./story-editor.css";

// The Story Editor: story chapters staged on the real stage. Hierarchy | viewport | inspector over a bottom dock
// (sequencer, problems, console, texts, voice bank, media). Everything edits the in-memory source tree; Save writes the
// changed member files with a per-file conflict check, Pack saves and packs.

const ROUTE = "/StoryEditor";
const LEFT_TABS: StoryLeftTab[] = ["hierarchy", "story"];
const BOTTOM_TABS: StoryBottomTab[] = ["sequencer", "problems", "console", "texts", "voice", "media"];

// The Scene Editor's panel chrome (SceneEdit page: hierarchy tabs and resize handles), so both editors read alike.
const DOCK_TABS_LIST = "shrink-0 h-8 w-full gap-0 rounded-none border-b bg-muted/30 p-0";
const DOCK_TAB_TRIGGER =
  "h-8 rounded-none border-b-2 border-transparent px-2 text-[11px] font-medium text-muted-foreground transition-colors hover:bg-accent/40 hover:text-foreground data-[state=active]:border-primary data-[state=active]:bg-background data-[state=active]:font-semibold data-[state=active]:text-foreground data-[state=active]:shadow-none";
const COLUMN_HANDLE = "relative z-30 w-1.5 shrink-0 bg-border/20 hover:bg-primary/25";
const ROW_HANDLE = "relative z-30 shrink-0 bg-border/20 hover:bg-primary/25 [&[aria-orientation=horizontal]]:h-1.5";

function DockTabs<T extends string>({ tabs, active, onPick, label, badge, fill }: {
  tabs: T[]; active: T; onPick: (tab: T) => void; label: (tab: T) => string; badge?: (tab: T) => ReactNode; fill: boolean;
}) {
  return (
    <Tabs value={active} onValueChange={(value) => onPick(value as T)}>
      <TabsList className={cn(DOCK_TABS_LIST, fill ? "grid" : "flex justify-start")} style={fill ? { gridTemplateColumns: `repeat(${tabs.length}, minmax(0, 1fr))` } : undefined}>
        {tabs.map((tab) => (
          <TabsTrigger key={tab} value={tab} className={cn(DOCK_TAB_TRIGGER, !fill && "flex-none px-3")}>
            {label(tab)}
            {badge?.(tab)}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

export default function StoryEditorPage() {
  const { t } = useTranslation("story-editor");
  const active = useIsKeepAliveRouteActive(ROUTE);
  const root = useStoryEditorStore((s) => s.root);
  const dirtyCount = useStoryEditorStore((s) => changedPaths(s.files).length);
  const problemCount = useStoryEditorStore((s) => s.problems.length);
  const leftTab = useStoryEditorStore((s) => s.leftTab);
  const bottomTab = useStoryEditorStore((s) => s.bottomTab);
  const chapterPath = useStoryEditorStore((s) => s.chapterPath);
  const chapter = useOpenChapter();
  // The stage loads here: the simulation lands the units on it as the viewport does.
  const chapterStage = useChapterStage(chapter);
  const { timeline, error } = useStoryTimeline(chapterStage.ground);
  const [busy, setBusy] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [pendingDiscard, setPendingDiscard] = useState<(() => void) | null>(null);
  const [conflict, setConflict] = useState<string[] | null>(null);
  const [forgotten, setForgotten] = useState<string | null>(null);
  useStoryValidation();
  // Files written by another tool or an agent come in by themselves; the page is reachable as window.__storyEditor.
  useStorySourceSync(root);
  useEffect(() => installStoryAiBridge(), []);
  useEffect(() => setAiTimeline(timeline), [timeline]);
  useEffect(() => setAiSurface(chapterStage.ground), [chapterStage.ground]);
  // Playback runs here, not in the sequencer, so it goes on while another dock tab is shown.
  usePlaybackClock(timeline ? timeline.endFrame : 0);
  useStoryAudio(timeline);
  useEffect(() => {
    if (!active) useStoryEditorStore.getState().setPlaying(false);
  }, [active]);

  // One command at a time: a second Ctrl+S during a save would send the shas the first one is replacing.
  const running = useRef(false);
  const run = useCallback(async (title: string, task: () => Promise<void>) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await task();
    } catch (error: unknown) {
      const text = errorText(error);
      toast.error(text);
      useStoryEditorStore.getState().log("error", title, [text]);
    } finally {
      running.current = false;
      setBusy(false);
    }
  }, []);

  // The folder opened last is opened again; one that is gone (or no longer a story source) is forgotten.
  useEffect(() => {
    void run(t("toolbar.open"), async () => {
      const remembered = (await useStorySettingsStore.getState().load()).sourceRoot;
      if (!remembered || useStoryEditorStore.getState().root) return;
      if (await storySourceExists(remembered)) {
        await openSource(remembered);
        return;
      }
      await useStorySettingsStore.getState().update({ sourceRoot: "" });
      useStoryEditorStore.getState().log("info", t("sync.gone", { root: remembered }));
      setForgotten(remembered);
    });
  }, [run, t]);

  const unlessDirty = (proceed: () => void) => {
    if (dirtyCount > 0) setPendingDiscard(() => proceed);
    else proceed();
  };
  const open = async () => {
    const folder = await pickPath({ key: "story-editor-source", kind: "folder", title: t("toolbar.openTitle") });
    if (folder) unlessDirty(() => void run(t("toolbar.open"), async () => {
      await openSource(folder);
      setForgotten(null);
    }));
  };
  const reload = () => unlessDirty(() => void run(t("toolbar.reload"), async () => { await reloadSource(); }));
  const save = useCallback(() => void run(t("toolbar.save"), async () => {
    try {
      const count = await saveAll();
      toast.success(count > 0 ? t("toast.saved", { count }) : t("toast.nothingToSave"));
    } catch (error: unknown) {
      if (!(error instanceof SaveConflictError)) throw error;
      setConflict(error.paths);
    }
  }), [run, t]);
  const overwrite = () => void run(t("toolbar.save"), async () => {
    const count = await overwriteAll();
    toast.success(t("toast.saved", { count }));
  });
  const lint = () => void run(t("toolbar.lint"), async () => {
    const report = await lintSource();
    useStoryEditorStore.getState().setBottomTab("console");
    toast.success(t("toast.linted", { count: report.warnings.length }));
  });
  const pack = () => {
    if (!useStorySettingsStore.getState().settings.packOutput) {
      toast.error(t("toast.noPackOutput"));
      setSettingsOpen(true);
      return;
    }
    void run(t("toolbar.pack"), async () => {
      try {
        const report = await packSource();
        toast.success(t("toast.packed", { file: report.fhm2d }));
      } catch (error: unknown) {
        if (!(error instanceof SaveConflictError)) throw error;
        setConflict(error.paths);
      }
    });
  };
  useStoryShortcuts(active && root !== null, save);

  const navigationGuard = useMemo(() => (dirtyCount > 0
    ? { title: t("discard.title"), description: t("discard.leaveDescription"), stayLabel: t("discard.stay"), discardLabel: t("discard.leave") }
    : null), [dirtyCount, t]);
  useNavigationGuardRegistration(navigationGuard);

  const store = useStoryEditorStore.getState;
  const toolbar = (
    <StoryToolbar
      busy={busy} dirtyCount={dirtyCount} onOpen={() => void open()} onReload={reload} onSave={save}
      onLint={lint} onPack={pack} onSettings={() => setSettingsOpen(true)}
    />
  );
  const dialogs = (
    <>
      <StorySettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
      <AlertDialog open={pendingDiscard !== null} onOpenChange={(next) => { if (!next) setPendingDiscard(null); }}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("discard.title")}</AlertDialogTitle>
            <AlertDialogDescription>{t("discard.description", { count: dirtyCount })}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("discard.stay")}</AlertDialogCancel>
            <AlertDialogAction onClick={() => { const proceed = pendingDiscard; setPendingDiscard(null); proceed?.(); }}>{t("discard.confirm")}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <AlertDialog open={conflict !== null} onOpenChange={(next) => { if (!next) setConflict(null); }}>
        <AlertDialogContent className="se-dialog">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("conflict.title")}</AlertDialogTitle>
            <AlertDialogDescription>{t("conflict.description")}</AlertDialogDescription>
          </AlertDialogHeader>
          <ul className="se-conflict-list">{(conflict ?? []).map((path) => <li key={path} className="se-mono">{path}</li>)}</ul>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("conflict.cancel")}</AlertDialogCancel>
            <AlertDialogAction onClick={() => { setConflict(null); reload(); }}>{t("conflict.reload")}</AlertDialogAction>
            <AlertDialogAction onClick={() => { setConflict(null); overwrite(); }}>{t("conflict.overwrite")}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );

  if (!root) {
    return (
      <TooltipProvider>
        <div className="se-page">
          {toolbar}
          <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 p-6 text-muted-foreground">
            <div className="flex h-12 w-12 items-center justify-center rounded-full bg-muted/50">
              <Clapperboard className="h-5 w-5 opacity-40" />
            </div>
            <div className="max-w-md space-y-1 text-center">
              <p className="text-xs font-medium text-foreground">{t("empty.title")}</p>
              <p className="text-[10px] leading-relaxed opacity-70 [text-wrap:pretty]">{t("empty.description")}</p>
              {forgotten && <p className="break-all font-mono text-[10px] text-amber-500">{t("sync.gone", { root: forgotten })}</p>}
            </div>
            <Button size="sm" className="h-7 gap-1.5 px-3 text-[11px]" disabled={busy} onClick={() => void open()}>
              <FolderOpen className="h-3.5 w-3.5" />
              {t("empty.open")}
            </Button>
            <p className="text-[10px] opacity-60">{t("empty.hint")}</p>
          </div>
          {dialogs}
        </div>
      </TooltipProvider>
    );
  }

  const bottom: Record<StoryBottomTab, ReactNode> = {
    sequencer: <StorySequencer chapter={chapter} timeline={timeline} error={error} />,
    problems: <ProblemsDock />,
    console: <ConsoleDock />,
    texts: <TextsDock />,
    voice: <VoiceDock />,
    media: <MediaDock />,
  };
  return (
    <TooltipProvider>
      <div className="se-page">
        {toolbar}
        <ResizablePanelGroup id="story-editor-rows" orientation="vertical" className="min-h-0 min-w-0 flex-1">
          <ResizablePanel id="story-editor-top" defaultSize="68%" minSize="30%" className="min-h-0">
            <ResizablePanelGroup id="story-editor-columns" orientation="horizontal" className="min-h-0 min-w-0">
              <ResizablePanel id="story-editor-left" defaultSize="18%" minSize="10%" maxSize="40%" className="min-w-0">
                <div className="flex h-full min-w-0 flex-col overflow-hidden border-r">
                  <DockTabs tabs={LEFT_TABS} active={leftTab} fill onPick={(tab) => store().setLeftTab(tab)} label={(tab) => t(`dock.${tab}`)} />
                  <div className="se-dock-body">{leftTab === "hierarchy" ? <StoryHierarchy key={chapterPath} /> : <StoryNavigator />}</div>
                </div>
              </ResizablePanel>
              <ResizableHandle withHandle className={COLUMN_HANDLE} />
              <ResizablePanel id="story-editor-viewport" defaultSize="58%" minSize="25%" className="relative z-0 min-w-0">
                <StoryViewport chapter={chapter} path={chapterPath} timeline={timeline} chapterStage={chapterStage} />
              </ResizablePanel>
              <ResizableHandle withHandle className={COLUMN_HANDLE} />
              <ResizablePanel id="story-editor-inspector" defaultSize="24%" minSize="14%" maxSize="45%" className="relative z-20 min-w-0">
                <div className="flex h-full min-w-0 flex-col overflow-hidden border-l">
                  <div className="se-dock-body"><StoryInspector timeline={timeline} /></div>
                </div>
              </ResizablePanel>
            </ResizablePanelGroup>
          </ResizablePanel>
          <ResizableHandle withHandle className={ROW_HANDLE} />
          <ResizablePanel id="story-editor-bottom" defaultSize="32%" minSize="12%" className="min-h-0">
            <div className="flex h-full min-h-0 flex-col overflow-hidden border-t">
              <DockTabs
                tabs={BOTTOM_TABS} active={bottomTab} fill={false} onPick={(tab) => store().setBottomTab(tab)} label={(tab) => t(`dock.${tab}`)}
                badge={(tab) => (tab === "problems" && problemCount > 0
                  ? <span className="ml-1 rounded-sm bg-destructive/15 px-1 font-mono text-[9px] leading-4 text-destructive">{problemCount}</span>
                  : null)}
              />
              <div className="se-dock-body">{bottom[bottomTab]}</div>
            </div>
          </ResizablePanel>
        </ResizablePanelGroup>
        {dialogs}
      </div>
    </TooltipProvider>
  );
}
