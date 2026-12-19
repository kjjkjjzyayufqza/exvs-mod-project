import type { ComponentType, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  Clapperboard, Eye, FolderOpen, ListChecks, Magnet, MousePointer2, Move3D, Package, Pencil, Redo2, RotateCcw, RotateCw,
  Save, Scaling, Settings, Undo2, Video,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { CopyInfoToAiButton } from "@/components/CopyInfoToAiButton";
import { cn } from "@/lib/utils";
import { useStoryEditorStore, type StoryTool } from "../store/storyEditorStore";
import { buildStoryAiPayload } from "../utils/aiBridge";

// The editor's one toolbar, in the Scene Editor toolbar's rhythm (MapToolbar): 24 px ghost controls with tooltips,
// segmented groups for modes, separators between groups. Files, history, the transform tool (Q / W / E / R) with
// snapping, Edit / Preview, the scene or the director's camera, the render style, and the pack commands.

/** Same 24 px square as every Scene Editor toolbar control, with a tactile press. */
const TOOLBAR_ICON =
  "h-6 w-6 rounded-sm transition-[background-color,color,box-shadow,transform] duration-150 ease-out active:translate-y-px";
const TOOLBAR_TEXT = "h-6 gap-1 px-2 text-[10px]";
const SEGMENT = "flex h-6 items-center gap-1 px-2 text-[10px] font-medium transition-colors";
const SEGMENT_ON = "bg-primary/90 text-primary-foreground";
const SEGMENT_OFF = "text-muted-foreground hover:bg-accent/50 hover:text-foreground";
const SNAP_INPUT =
  "h-6 w-11 rounded-sm border border-border/50 bg-muted/20 px-1 text-right font-mono text-[10px] tabular-nums outline-none transition-colors focus:border-primary/40 focus:bg-background focus:ring-1 focus:ring-primary/20 disabled:opacity-50";

const TOOLS: Array<{ tool: StoryTool; icon: ComponentType<{ className?: string }>; key: string }> = [
  { tool: "select", icon: MousePointer2, key: "Q" },
  { tool: "move", icon: Move3D, key: "W" },
  { tool: "rotate", icon: RotateCw, key: "E" },
  { tool: "scale", icon: Scaling, key: "R" },
];

function Tip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  );
}

function IconButton({ label, active, disabled, onClick, children }: {
  label: string; active?: boolean; disabled?: boolean; onClick: () => void; children: ReactNode;
}) {
  return (
    <Tip label={label}>
      <Button
        variant={active ? "secondary" : "ghost"} size="icon" className={TOOLBAR_ICON}
        aria-label={label} aria-pressed={active} disabled={disabled} onClick={onClick}
      >
        {children}
      </Button>
    </Tip>
  );
}

function Segmented<T extends string>({ label, value, options, onPick }: {
  label: string;
  value: T;
  options: Array<{ value: T; label: string; icon?: ComponentType<{ className?: string }>; tip?: string; kbd?: string }>;
  onPick: (value: T) => void;
}) {
  return (
    <div className="flex items-center overflow-hidden rounded-sm border border-border/60" role="group" aria-label={label}>
      {options.map((option) => {
        const Icon = option.icon;
        return (
          <Tip key={option.value} label={option.tip ?? option.label}>
            <button
              type="button" className={cn(SEGMENT, value === option.value ? SEGMENT_ON : SEGMENT_OFF)}
              aria-pressed={value === option.value} aria-label={option.tip ?? option.label} onClick={() => onPick(option.value)}
            >
              {Icon && <Icon className="h-3 w-3" />}
              <span className="hidden sm:inline">{option.label}</span>
              {option.kbd && <kbd className="ml-0.5 font-mono text-[8px] opacity-60">{option.kbd}</kbd>}
            </button>
          </Tip>
        );
      })}
    </div>
  );
}

function GroupSeparator() {
  return <Separator orientation="vertical" className="mx-0.5 h-4" />;
}

export interface StoryToolbarProps {
  busy: boolean;
  dirtyCount: number;
  onOpen: () => void;
  onReload: () => void;
  onSave: () => void;
  onLint: () => void;
  onPack: () => void;
  onSettings: () => void;
}

export function StoryToolbar({ busy, dirtyCount, onOpen, onReload, onSave, onLint, onPack, onSettings }: StoryToolbarProps) {
  const { t } = useTranslation("story-editor");
  const root = useStoryEditorStore((s) => s.root);
  const canUndo = useStoryEditorStore((s) => s.undoSteps.length > 0);
  const canRedo = useStoryEditorStore((s) => s.redoSteps.length > 0);
  const tool = useStoryEditorStore((s) => s.tool);
  const snapOn = useStoryEditorStore((s) => s.snapOn);
  const snapMove = useStoryEditorStore((s) => s.snapMove);
  const snapRotate = useStoryEditorStore((s) => s.snapRotate);
  const mode = useStoryEditorStore((s) => s.mode);
  const cameraView = useStoryEditorStore((s) => s.cameraView);
  const renderStyle = useStoryEditorStore((s) => s.renderStyle);
  const store = useStoryEditorStore.getState;
  const open = root !== null;
  return (
    <div className="flex shrink-0 items-center gap-1 overflow-x-auto border-b bg-muted/20 px-1.5 py-0.5" role="toolbar" aria-label={t("toolbar.label")}>
      <Tip label={t("toolbar.openTitle")}>
        <Button variant="ghost" size="sm" className={TOOLBAR_TEXT} disabled={busy} onClick={onOpen}>
          <FolderOpen className="h-3.5 w-3.5" />
          <span className="hidden sm:inline">{t("toolbar.open")}</span>
        </Button>
      </Tip>
      <IconButton label={t("toolbar.reload")} disabled={busy || !open} onClick={onReload}><RotateCcw className="h-3.5 w-3.5" /></IconButton>
      <Tip label={t("toolbar.saveShortcut")}>
        <Button variant="ghost" size="icon" className={cn(TOOLBAR_ICON, "relative")} disabled={busy || dirtyCount === 0} onClick={onSave} aria-label={t("toolbar.save")}>
          <Save className="h-3.5 w-3.5" />
          {dirtyCount > 0 && (
            <span className="absolute -right-0.5 -top-0.5 flex h-1.5 w-1.5">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-yellow-400 opacity-75" />
              <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-yellow-500" />
            </span>
          )}
        </Button>
      </Tip>
      <IconButton label={t("toolbar.undoShortcut")} disabled={!canUndo} onClick={() => store().undo()}><Undo2 className="h-3.5 w-3.5" /></IconButton>
      <IconButton label={t("toolbar.redoShortcut")} disabled={!canRedo} onClick={() => store().redo()}><Redo2 className="h-3.5 w-3.5" /></IconButton>

      <GroupSeparator />
      <Segmented
        label={t("toolbar.tools")} value={tool} onPick={(next) => store().setTool(next)}
        options={TOOLS.map((entry) => ({ value: entry.tool, label: t(`toolbar.tool.${entry.tool}`), icon: entry.icon, kbd: entry.key, tip: `${t(`toolbar.tool.${entry.tool}`)} (${entry.key})` }))}
      />
      <IconButton label={t("toolbar.snap")} active={snapOn} onClick={() => store().setSnap({ snapOn: !snapOn })}><Magnet className="h-3.5 w-3.5" /></IconButton>
      <Tip label={t("toolbar.snapMove")}>
        <input
          className={SNAP_INPUT} type="number" min={1} value={snapMove} disabled={!snapOn} aria-label={t("toolbar.snapMove")}
          onChange={(e) => store().setSnap({ snapMove: Math.max(1, Math.round(Number(e.target.value))) })}
        />
      </Tip>
      <Tip label={t("toolbar.snapRotate")}>
        <input
          className={SNAP_INPUT} type="number" min={1} max={90} value={snapRotate} disabled={!snapOn} aria-label={t("toolbar.snapRotate")}
          onChange={(e) => store().setSnap({ snapRotate: Math.min(90, Math.max(1, Math.round(Number(e.target.value)))) })}
        />
      </Tip>

      <GroupSeparator />
      <Segmented
        label={t("toolbar.mode")} value={mode} onPick={(next) => store().setMode(next)}
        options={[{ value: "edit", label: t("toolbar.edit"), icon: Pencil }, { value: "preview", label: t("toolbar.preview"), icon: Eye }]}
      />
      <Segmented
        label={t("toolbar.camera")} value={cameraView} onPick={(next) => store().setCameraView(next)}
        options={[
          { value: "scene", label: t("toolbar.sceneCamera"), icon: Video, tip: t("toolbar.sceneCameraTip") },
          { value: "director", label: t("toolbar.directorCamera"), icon: Clapperboard, tip: t("toolbar.directorCameraTip") },
        ]}
      />
      <Segmented
        label={t("toolbar.render")} value={renderStyle} onPick={(next) => store().setRenderStyle(next)}
        options={[{ value: "standard", label: t("toolbar.standard") }, { value: "exvs2", label: t("toolbar.exvs2") }]}
      />

      <div className="ml-auto flex shrink-0 items-center gap-1">
        <span className="max-w-[18rem] truncate font-mono text-[10px] text-muted-foreground" title={root ?? undefined}>{root ?? t("toolbar.noSource")}</span>
        {open && <CopyInfoToAiButton buildPayload={buildStoryAiPayload} label={t("toolbar.copyForAi")} variant="ghost" className={TOOLBAR_TEXT} />}
        <GroupSeparator />
        <Tip label={t("toolbar.lint")}>
          <Button variant="ghost" size="sm" className={TOOLBAR_TEXT} disabled={busy || !open} onClick={onLint}>
            <ListChecks className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">{t("toolbar.lint")}</span>
          </Button>
        </Tip>
        <Tip label={t("toolbar.packTitle")}>
          <Button variant="ghost" size="sm" className={TOOLBAR_TEXT} disabled={busy || !open} onClick={onPack}>
            <Package className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">{t("toolbar.pack")}</span>
          </Button>
        </Tip>
        <IconButton label={t("toolbar.settings")} onClick={onSettings}><Settings className="h-3.5 w-3.5" /></IconButton>
      </div>
    </div>
  );
}
