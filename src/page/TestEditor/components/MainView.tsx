import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Tabs } from "@/components/ui/tabs";
import { ArrowLeft } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";
import { toast } from "sonner";
import { useNavigationGuard } from "@/layout/NavigationGuardContext";
import { useIsKeepAliveRouteActive } from "@/layout/KeepAliveContext";
import { UNIT_MODEL_EDIT_ROUTE_URL } from "@/page/UnitModelEdit/constants";
import { resourceTabs, type OpenResource, type ResourceTarget } from "./character-id-table/characterResourceNavigation";
import { packFolderName } from "./character-id-table/assetName";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { WorkspaceNavigation } from "./main-view/WorkspaceNavigation";
import CharacterIdTableView from "./CharacterIdTableView";
import CharacterCostView from "./CharacterCostView";
import StrikerTableView from "./StrikerTableView";
import CharacterListView from "./CharacterListView";
import SeriesListView from "./SeriesListView";
import NaviListView from "./NaviListView";
import CardIconListView from "./CardIconListView";
import StageIconListView from "./StageIconListView";
import StageListView from "./StageListView";
import HudIdTableView from "./gui-packs/HudIdTableView";
import GuiFieldTableView from "./gui-packs/GuiFieldTableView";
import GuiImagesView from "./gui-packs/GuiImagesView";
import GuiFontsView from "./gui-packs/GuiFontsView";
import { TriadRouteView } from "./triad-route/TriadRouteView";
import MscWorkspaceView from "./msc-editor/MscWorkspaceView";
import ParamEditorView from "./param-editor/ParamEditorView";
import { BulletEditorView } from "./param-editors/bullet-editor/BulletEditorView";
import { ArmsEditorView } from "./param-editors/arms-editor/ArmsEditorView";
import { SpeedEditorView } from "./param-editors/speed-editor/SpeedEditorView";
import { CharacterEditorView } from "./param-editors/character-editor/CharacterEditorView";
import { GrapEditorView } from "./param-editors/grap-editor/GrapEditorView";
import { DepictionEditorView } from "./param-editors/depiction-editor/DepictionEditorView";
import { HitGroupEditorView } from "./param-editors/hitgroup-editor/HitGroupEditorView";
import { InteractionEditorView } from "./param-editors/interaction-editor/InteractionEditorView";
import EffectFolderEditorView from "./effect-folder-editor/EffectFolderEditorView";
import { resolveEffectPackFromStructureJson } from "./effect-folder-editor/effectFolderEditorUtils";
import MotionFolderEditorView from "./motion-folder-editor/MotionFolderEditorView";
import { resolveMotionPackFromStructureJson } from "./motion-folder-editor/motionFolderEditorUtils";
import RawPathIdView from "./raw-path-id/RawPathIdView";
import PilotVoiceResourceView from "./pilot-voice-resource/PilotVoiceResourceView";
import PilotVoiceBankView from "./pilot-voice-bank/PilotVoiceBankView";
import VoiceOrderTableView from "./voice-order-table/VoiceOrderTableView";
import BgmTableView from "./bgm-table/BgmTableView";
import BgmListView from "./bgm-list/BgmListView";
import BgmBankView from "./bgm-bank/BgmBankView";
import type { SoundFocus } from "./sound-table/soundChainModel";
import CameraTableView from "./camera-table/CameraTableView";
import type { TestEditorWorkspaceDocument, WorkspacePackIdentity } from "@/services/testEditorWorkspace/types";
import { shouldAutoActivateMscWorkspaceTab } from "../utils/mscWorkspaceUtils";
import { MAIN_VIEW_INITIAL_TAB, shouldKeepMainViewTabMounted } from "./main-view/mainViewTabGroups";

type StageTab = {
  name: string;
  value: string;
  content?: React.ReactNode;
  render?: (props: MainViewProps) => React.ReactNode;
};

interface MainViewProps {
  onOpenResource?: OpenResource;
  resourceTarget?: ResourceTarget;
  jsonFilePath?: string | null;
  folderPath?: string | null;
  /** Folder path for MSC Workspace when the tree selection is a folder (or file parent) that contains .bscex/.cscex/.dscex files. */
  mscWorkspaceFolderPath?: string | null;
  onMscWorkspaceFolderChange?: (path: string | null) => void;
  /** Open a folder in MSC Workspace and switch to that tab. */
  onActivateMscWorkspace?: (path: string) => void;
  onUnsavedChanges?: (hasChanges: boolean) => void;
  onRevealTreeFolder?: (path: string) => void;
  workspaceDocument: TestEditorWorkspaceDocument;
  workspaceRouteRoots: Record<string, string>;
  modFolderPath?: string;
  onPackMutated?: (pack: WorkspacePackIdentity) => void;
  /** Clears a pack's "changed" marker once it has been repacked. */
  onPackRepacked?: (packKey: string) => void;
  onRequestFhm2dRepack?: (pack: WorkspacePackIdentity) => void;
  onOpenAsEffectProject?: (filePath: string) => void;
}

const tabs: StageTab[] = [
  {
    name: "Character ID Table",
    value: "character-id-table",
    render: (props: MainViewProps) => (
      <CharacterIdTableView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Character Cost",
    value: "character-cost",
    render: (props: MainViewProps) => (
      <CharacterCostView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Striker Table",
    value: "striker-table",
    render: (props: MainViewProps) => (
      <StrikerTableView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Character list",
    value: "character-list",
    render: (props: MainViewProps) => (
      <CharacterListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Series List",
    value: "series-list",
    render: (props: MainViewProps) => (
      <SeriesListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Navi List",
    value: "navi-list",
    render: (props: MainViewProps) => (
      <NaviListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Voice file path",
    value: "raw-path-id",
    render: (props: MainViewProps) => (
      <RawPathIdView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Voice slot",
    value: "pilot-voice-resource",
    render: (props: MainViewProps) => (
      <PilotVoiceResourceView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Voice order table",
    value: "voice-order-table",
    render: (props: MainViewProps) => (
      <VoiceOrderTableView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Pilot Voice Bank",
    value: "pilot-voice-bank",
    render: (props: MainViewProps) => (
      <PilotVoiceBankView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "BGM table",
    value: "bgm-table",
    render: (props: MainViewProps) => (
      <BgmTableView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "BGM list",
    value: "bgm-list",
    render: (props: MainViewProps) => (
      <BgmListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "BGM bank",
    value: "bgm-bank",
    render: (props: MainViewProps) => (
      <BgmBankView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Card Icon List",
    value: "card-icon-list",
    render: (props: MainViewProps) => (
      <CardIconListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Stage Icon List",
    value: "stage-icon-list",
    render: (props: MainViewProps) => (
      <StageIconListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Stage List",
    value: "stage-list",
    render: (props: MainViewProps) => (
      <StageListView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "HUD Index",
    value: "gui-hud-index",
    render: (props: MainViewProps) => (
      <HudIdTableView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "Battle HUD Skins",
    value: "gui-hud-skins",
    render: (props: MainViewProps) => (
      <GuiFieldTableView
        variant="hud-skins"
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "GUI Collections",
    value: "gui-collections",
    render: (props: MainViewProps) => (
      <GuiFieldTableView
        variant="collections"
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
        workspaceDocument={props.workspaceDocument}
      />
    ),
  },
  {
    name: "GUI Images",
    value: "gui-images",
    render: (props: MainViewProps) => (
      <GuiImagesView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
      />
    ),
  },
  {
    name: "GUI Fonts",
    value: "gui-fonts",
    render: (props: MainViewProps) => (
      <GuiFontsView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        workspaceDocument={props.workspaceDocument}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
      />
    ),
  },
  {
    name: "Triad Route Editor",
    value: "triad-route",
    render: (props: MainViewProps) => (
      <TriadRouteView
        folderPath={props.folderPath ?? ""}
        workspaceDocument={props.workspaceDocument}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
        onPackRepacked={props.onPackRepacked}
        onRevealTreeFolder={props.onRevealTreeFolder}
        onOpenMscFolder={props.onActivateMscWorkspace}
        modFolderPath={props.modFolderPath}
      />
    ),
  },
  {
    name: "MSC Workspace",
    value: "msc-workspace",
    render: (props: MainViewProps) => (
      <MscWorkspaceView
        workspaceRoot={props.folderPath ?? ""}
        mscFolderPath={props.mscWorkspaceFolderPath ?? null}
        onMscFolderChange={props.onMscWorkspaceFolderChange}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["msc.workspace"]}
        modFolderPath={props.modFolderPath}
        paramRouteRoot={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Param Editor",
    value: "param-editor",
    render: (props: MainViewProps) => (
      <ParamEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Bullet Editor (outdated)",
    value: "bullet-editor",
    render: (props: MainViewProps) => (
      <BulletEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Arms Editor (outdated)",
    value: "arms-editor",
    render: (props: MainViewProps) => (
      <ArmsEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Speed Editor (outdated)",
    value: "speed-editor",
    render: (props: MainViewProps) => (
      <SpeedEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Character Editor (outdated)",
    value: "character-editor",
    render: (props: MainViewProps) => (
      <CharacterEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Grap Editor (outdated)",
    value: "grap-editor",
    render: (props: MainViewProps) => (
      <GrapEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Depiction Editor (outdated)",
    value: "depiction-editor",
    render: (props: MainViewProps) => (
      <DepictionEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "HitGroup Editor (outdated)",
    value: "hitgroup-editor",
    render: (props: MainViewProps) => (
      <HitGroupEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Interaction Editor (outdated)",
    value: "interaction-editor",
    render: (props: MainViewProps) => (
      <InteractionEditorView
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
      />
    ),
  },
  {
    name: "Effect Folder",
    value: "effect-folder",
    render: (props: MainViewProps) => (
      <EffectFolderEditorView
        workspaceRoot={props.folderPath ?? ""}
        structureJsonPath={props.jsonFilePath ?? null}
        workspaceDocument={props.workspaceDocument}
        isActive={false}
        onPackMutated={props.onPackMutated}
        onRequestFhm2dRepack={props.onRequestFhm2dRepack}
        onOpenAsEffectProject={props.onOpenAsEffectProject}
      />
    ),
  },
  {
    name: "Motion Folder",
    value: "motion-folder",
    render: (props: MainViewProps) => (
      <MotionFolderEditorView
        workspaceRoot={props.folderPath ?? ""}
        structureJsonPath={props.jsonFilePath ?? null}
        workspaceDocument={props.workspaceDocument}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        onPackMutated={props.onPackMutated}
      />
    ),
  },
  {
    name: "Camera",
    value: "camera-table",
    render: (props: MainViewProps) => (
      <CameraTableView
        folderPath={props.folderPath ?? ""}
        isActive={false}
        onUnsavedChanges={props.onUnsavedChanges}
        workspaceDocument={props.workspaceDocument}
        modFolderPath={props.modFolderPath}
      />
    ),
  },
];

const MainView = ({
  jsonFilePath,
  folderPath,
  mscWorkspaceFolderPath,
  onMscWorkspaceFolderChange,
  onUnsavedChanges,
  onRevealTreeFolder,
  workspaceDocument,
  workspaceRouteRoots,
  modFolderPath,
  onPackMutated,
  onRequestFhm2dRepack,
  onOpenAsEffectProject,
}: MainViewProps) => {
  const initialTab = tabs[0]?.value ?? MAIN_VIEW_INITIAL_TAB;
  const [activeTab, setActiveTab] = useState<string>(initialTab);
  const { t: w } = useTranslation("ob-workspace");
  const navigate = useNavigate();
  const { requestNavigation } = useNavigationGuard();
  const foreground = useIsKeepAliveRouteActive("/");
  const [resourceTarget, setResourceTarget] = useState<ResourceTarget>();
  useEffect(() => { setResourceTarget(undefined); }, [folderPath, jsonFilePath]);
  const effectPackForSelection = useMemo(
    () =>
      resolveEffectPackFromStructureJson(
        folderPath ?? "",
        jsonFilePath ?? null,
        workspaceDocument,
      ),
    [folderPath, jsonFilePath, workspaceDocument],
  );
  const motionPackForSelection = useMemo(
    () =>
      resolveMotionPackFromStructureJson(
        folderPath ?? "",
        jsonFilePath ?? null,
        workspaceDocument,
      ),
    [folderPath, jsonFilePath, workspaceDocument],
  );
  const [visitedTabs, setVisitedTabs] = useState<Set<string>>(() => new Set([initialTab]));
  const [pendingCharacterIdTableSelection, setPendingCharacterIdTableSelection] = useState<number | null>(null);
  const [characterIdTableHasUnsaved, setCharacterIdTableHasUnsaved] = useState(false);
  const [characterCostHasUnsaved, setCharacterCostHasUnsaved] = useState(false);
  const [strikerTableHasUnsaved, setStrikerTableHasUnsaved] = useState(false);
  const [characterListHasUnsaved, setCharacterListHasUnsaved] = useState(false);
  const [seriesListHasUnsaved, setSeriesListHasUnsaved] = useState(false);
  const [naviListHasUnsaved, setNaviListHasUnsaved] = useState(false);
  const [pendingNaviUniqueId, setPendingNaviUniqueId] = useState<number | null>(null);
  const [soundFocus, setSoundFocus] = useState<SoundFocus | null>(null);
  const [rawPathIdHasUnsaved, setRawPathIdHasUnsaved] = useState(false);
  const [pilotVoiceResourceHasUnsaved, setPilotVoiceResourceHasUnsaved] = useState(false);
  const [pilotVoiceBankHasUnsaved, setPilotVoiceBankHasUnsaved] = useState(false);
  const [voiceOrderTableHasUnsaved, setVoiceOrderTableHasUnsaved] = useState(false);
  const [bgmTableHasUnsaved, setBgmTableHasUnsaved] = useState(false);
  const [bgmListHasUnsaved, setBgmListHasUnsaved] = useState(false);
  const [stageListHasUnsaved, setStageListHasUnsaved] = useState(false);
  const [stageIconListHasUnsaved, setStageIconListHasUnsaved] = useState(false);
  const [guiHudIndexHasUnsaved, setGuiHudIndexHasUnsaved] = useState(false);
  const [guiHudSkinsHasUnsaved, setGuiHudSkinsHasUnsaved] = useState(false);
  const [guiCollectionsHasUnsaved, setGuiCollectionsHasUnsaved] = useState(false);
  const [mscWorkspaceHasUnsaved, setMscWorkspaceHasUnsaved] = useState(false);
  const [motionFolderHasUnsaved, setMotionFolderHasUnsaved] = useState(false);
  const [cameraTableHasUnsaved, setCameraTableHasUnsaved] = useState(false);
  const lastAutoActivatedMscFolderRef = useRef<string | null>(null);

  useEffect(() => {
    if (!effectPackForSelection) return;
    setActiveTab("effect-folder");
    setVisitedTabs((prev) => {
      if (prev.has("effect-folder")) return prev;
      const next = new Set(prev);
      next.add("effect-folder");
      return next;
    });
  }, [effectPackForSelection?.structureJsonPath]);

  useEffect(() => {
    if (!motionPackForSelection) return;
    setActiveTab("motion-folder");
    setVisitedTabs((prev) => {
      if (prev.has("motion-folder")) return prev;
      const next = new Set(prev);
      next.add("motion-folder");
      return next;
    });
  }, [motionPackForSelection?.structureJsonPath]);

  useEffect(() => {
    if (!mscWorkspaceFolderPath) {
      lastAutoActivatedMscFolderRef.current = null;
      return;
    }
    if (
      !shouldAutoActivateMscWorkspaceTab({
        activeTab,
        mscWorkspaceFolderPath,
        lastAutoActivatedFolderPath: lastAutoActivatedMscFolderRef.current,
      })
    ) {
      return;
    }

    lastAutoActivatedMscFolderRef.current = mscWorkspaceFolderPath;
    setActiveTab("msc-workspace");
    setVisitedTabs((prev) => {
      if (prev.has("msc-workspace")) return prev;
      const next = new Set(prev);
      next.add("msc-workspace");
      return next;
    });
  }, [activeTab, mscWorkspaceFolderPath]);

  const handleCharacterIdTableUnsaved = useCallback((hasChanges: boolean) => {
    setCharacterIdTableHasUnsaved(hasChanges);
  }, []);

  const handleCharacterCostUnsaved = useCallback((hasChanges: boolean) => {
    setCharacterCostHasUnsaved(hasChanges);
  }, []);

  const handleStrikerTableUnsaved = useCallback((hasChanges: boolean) => {
    setStrikerTableHasUnsaved(hasChanges);
  }, []);

  const handleCharacterListUnsaved = useCallback((hasChanges: boolean) => {
    setCharacterListHasUnsaved(hasChanges);
  }, []);

  const handleSeriesListUnsaved = useCallback((hasChanges: boolean) => {
    setSeriesListHasUnsaved(hasChanges);
  }, []);

  const handleNaviListUnsaved = useCallback((hasChanges: boolean) => {
    setNaviListHasUnsaved(hasChanges);
  }, []);

  const handleRawPathIdUnsaved = useCallback((hasChanges: boolean) => {
    setRawPathIdHasUnsaved(hasChanges);
  }, []);

  const handlePilotVoiceResourceUnsaved = useCallback((hasChanges: boolean) => {
    setPilotVoiceResourceHasUnsaved(hasChanges);
  }, []);
  const handlePilotVoiceBankUnsaved = useCallback((hasChanges: boolean) => {
    setPilotVoiceBankHasUnsaved(hasChanges);
  }, []);
  const handleVoiceOrderTableUnsaved = useCallback((hasChanges: boolean) => {
    setVoiceOrderTableHasUnsaved(hasChanges);
  }, []);
  const handleBgmTableUnsaved = useCallback((hasChanges: boolean) => {
    setBgmTableHasUnsaved(hasChanges);
  }, []);
  const handleBgmListUnsaved = useCallback((hasChanges: boolean) => {
    setBgmListHasUnsaved(hasChanges);
  }, []);

  const handleStageListUnsaved = useCallback((hasChanges: boolean) => {
    setStageListHasUnsaved(hasChanges);
  }, []);

  const handleStageIconListUnsaved = useCallback((hasChanges: boolean) => {
    setStageIconListHasUnsaved(hasChanges);
  }, []);

  const handleGuiHudIndexUnsaved = useCallback((hasChanges: boolean) => {
    setGuiHudIndexHasUnsaved(hasChanges);
  }, []);

  const handleGuiHudSkinsUnsaved = useCallback((hasChanges: boolean) => {
    setGuiHudSkinsHasUnsaved(hasChanges);
  }, []);

  const handleGuiCollectionsUnsaved = useCallback((hasChanges: boolean) => {
    setGuiCollectionsHasUnsaved(hasChanges);
  }, []);

  const handleMscWorkspaceUnsaved = useCallback((hasChanges: boolean) => {
    setMscWorkspaceHasUnsaved(hasChanges);
  }, []);

  const handleMotionFolderUnsaved = useCallback((hasChanges: boolean) => {
    setMotionFolderHasUnsaved(hasChanges);
  }, []);

  const handleCameraTableUnsaved = useCallback((hasChanges: boolean) => {
    setCameraTableHasUnsaved(hasChanges);
  }, []);

  const [paramEditorHasUnsaved, setParamEditorHasUnsaved] = useState(false);
  const handleParamEditorUnsaved = useCallback((hasChanges: boolean) => {
    setParamEditorHasUnsaved(hasChanges);
  }, []);
  const unsavedTabMap = useMemo<Record<string, boolean>>(
    () => ({
      "character-id-table": characterIdTableHasUnsaved,
      "character-cost": characterCostHasUnsaved,
      "striker-table": strikerTableHasUnsaved,
      "character-list": characterListHasUnsaved,
      "series-list": seriesListHasUnsaved,
      "navi-list": naviListHasUnsaved,
      "raw-path-id": rawPathIdHasUnsaved,
      "pilot-voice-resource": pilotVoiceResourceHasUnsaved,
      "pilot-voice-bank": pilotVoiceBankHasUnsaved,
      "voice-order-table": voiceOrderTableHasUnsaved,
      "bgm-table": bgmTableHasUnsaved,
      "bgm-list": bgmListHasUnsaved,
      "card-icon-list": stageIconListHasUnsaved,
      "stage-icon-list": stageIconListHasUnsaved,
      "stage-list": stageListHasUnsaved,
      "gui-hud-index": guiHudIndexHasUnsaved,
      "gui-hud-skins": guiHudSkinsHasUnsaved,
      "gui-collections": guiCollectionsHasUnsaved,
      "msc-workspace": mscWorkspaceHasUnsaved,
      "motion-folder": motionFolderHasUnsaved,
      "camera-table": cameraTableHasUnsaved,
      "param-editor": paramEditorHasUnsaved,
    }),
    [
      characterIdTableHasUnsaved,
      characterCostHasUnsaved,
      strikerTableHasUnsaved,
      characterListHasUnsaved,
      seriesListHasUnsaved,
      naviListHasUnsaved,
      rawPathIdHasUnsaved,
      pilotVoiceResourceHasUnsaved,
      pilotVoiceBankHasUnsaved,
      voiceOrderTableHasUnsaved,
      bgmTableHasUnsaved,
      bgmListHasUnsaved,
      stageIconListHasUnsaved,
      stageListHasUnsaved,
      guiHudIndexHasUnsaved,
      guiHudSkinsHasUnsaved,
      guiCollectionsHasUnsaved,
      mscWorkspaceHasUnsaved,
      motionFolderHasUnsaved,
      cameraTableHasUnsaved,
      paramEditorHasUnsaved,
    ],
  );

  const handleJumpToCharacterIdTable = useCallback((characterId: number) => {
    setPendingCharacterIdTableSelection(characterId);
    setActiveTab("character-id-table");
    setVisitedTabs((prev) => {
      if (prev.has("character-id-table")) return prev;
      const next = new Set(prev);
      next.add("character-id-table");
      return next;
    });
  }, []);

  const handleConsumePendingCharacterIdTableSelection = useCallback(() => {
    setPendingCharacterIdTableSelection(null);
  }, []);

  const handleJumpToNaviList = useCallback((uniqueId: number) => {
    setPendingNaviUniqueId(uniqueId);
    setActiveTab("navi-list");
    setVisitedTabs((prev) => {
      if (prev.has("navi-list")) return prev;
      const next = new Set(prev);
      next.add("navi-list");
      return next;
    });
  }, []);

  const handleConsumePendingNaviSelection = useCallback(() => {
    setPendingNaviUniqueId(null);
  }, []);

  const openSoundFocus = useCallback((focus: SoundFocus) => {
    setSoundFocus(focus);
    setActiveTab(focus.tab);
    setVisitedTabs((prev) => {
      if (prev.has(focus.tab)) return prev;
      const next = new Set(prev);
      next.add(focus.tab);
      return next;
    });
  }, []);

  const consumeSoundFocus = useCallback(() => {
    setSoundFocus(null);
  }, []);

  const resolvedTabs = useMemo<StageTab[]>(() => {
    return tabs.map((tab) => {
      if (tab.value === "character-id-table") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <CharacterIdTableView
              folderPath={props.folderPath ?? ""}
              isActive={foreground && activeTab === "character-id-table"}
              onOpenResource={props.onOpenResource}
              onUnsavedChanges={handleCharacterIdTableUnsaved}
              onRevealTreeFolder={props.onRevealTreeFolder}
              pendingSelectCharacterId={pendingCharacterIdTableSelection}
              onConsumePendingSelect={handleConsumePendingCharacterIdTableSelection}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "character-cost") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <CharacterCostView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "character-cost"}
              onUnsavedChanges={handleCharacterCostUnsaved}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "striker-table") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <StrikerTableView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "striker-table"}
              onUnsavedChanges={handleStrikerTableUnsaved}
              onPackMutated={props.onPackMutated}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "character-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <CharacterListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "character-list"}
              onUnsavedChanges={handleCharacterListUnsaved}
              onJumpToCharacterIdTable={handleJumpToCharacterIdTable}
              onJumpToNaviList={handleJumpToNaviList}
              onOpenSoundFocus={openSoundFocus}
              onPackMutated={props.onPackMutated}
              onRevealTreeFolder={props.onRevealTreeFolder}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "series-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <SeriesListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "series-list"}
              onUnsavedChanges={handleSeriesListUnsaved}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "navi-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <NaviListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "navi-list"}
              onUnsavedChanges={handleNaviListUnsaved}
              onPackMutated={props.onPackMutated}
              pendingSelectUniqueId={pendingNaviUniqueId}
              onConsumePendingSelect={handleConsumePendingNaviSelection}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "raw-path-id") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <RawPathIdView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "raw-path-id"}
              onUnsavedChanges={handleRawPathIdUnsaved}
              onPackMutated={props.onPackMutated}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "pilot-voice-resource") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <PilotVoiceResourceView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "pilot-voice-resource"}
              onUnsavedChanges={handlePilotVoiceResourceUnsaved}
              onPackMutated={props.onPackMutated}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "voice-order-table") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <VoiceOrderTableView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "voice-order-table"}
              onUnsavedChanges={handleVoiceOrderTableUnsaved}
              onPackMutated={props.onPackMutated}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "pilot-voice-bank") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <PilotVoiceBankView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "pilot-voice-bank"}
              onUnsavedChanges={handlePilotVoiceBankUnsaved}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "bgm-table") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <BgmTableView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "bgm-table"}
              onUnsavedChanges={handleBgmTableUnsaved}
              onPackMutated={props.onPackMutated}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "bgm-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <BgmListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "bgm-list"}
              onUnsavedChanges={handleBgmListUnsaved}
              onPackMutated={props.onPackMutated}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "bgm-bank") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <BgmBankView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "bgm-bank"}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
              workspaceDocument={props.workspaceDocument}
              soundFocus={soundFocus}
              onConsumeSoundFocus={consumeSoundFocus}
              onOpenSoundFocus={openSoundFocus}
            />
          ),
        };
      }

      if (tab.value === "card-icon-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <CardIconListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "card-icon-list"}
              onUnsavedChanges={props.onUnsavedChanges}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "stage-icon-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <StageIconListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "stage-icon-list"}
              onUnsavedChanges={handleStageIconListUnsaved}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "stage-list") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <StageListView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "stage-list"}
              onUnsavedChanges={handleStageListUnsaved}
              onRevealTreeFolder={props.onRevealTreeFolder}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "gui-hud-index") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <HudIdTableView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "gui-hud-index"}
              onUnsavedChanges={handleGuiHudIndexUnsaved}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "gui-hud-skins") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <GuiFieldTableView
              variant="hud-skins"
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "gui-hud-skins"}
              onUnsavedChanges={handleGuiHudSkinsUnsaved}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "gui-collections") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <GuiFieldTableView
              variant="collections"
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "gui-collections"}
              onUnsavedChanges={handleGuiCollectionsUnsaved}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
              workspaceDocument={props.workspaceDocument}
            />
          ),
        };
      }

      if (tab.value === "gui-images") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <GuiImagesView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "gui-images"}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
            />
          ),
        };
      }

      if (tab.value === "gui-fonts") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <GuiFontsView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "gui-fonts"}
              workspaceDocument={props.workspaceDocument}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
            />
          ),
        };
      }

      if (tab.value === "msc-workspace") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <MscWorkspaceView
              workspaceRoot={props.folderPath ?? ""}
              mscFolderPath={props.mscWorkspaceFolderPath ?? null}
              onMscFolderChange={props.onMscWorkspaceFolderChange}
              isActive={activeTab === "msc-workspace"}
              onUnsavedChanges={handleMscWorkspaceUnsaved}
              workspaceDefaultPath={props.workspaceRouteRoots["msc.workspace"]}
              modFolderPath={props.modFolderPath}
              paramRouteRoot={props.workspaceRouteRoots["unit.param"]}
            />
          ),
        };
      }

      if (tab.value === "param-editor") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <ParamEditorView
              onUnsavedChanges={handleParamEditorUnsaved}
              requestedFile={props.resourceTarget?.paramFile}
              workspaceDefaultPath={props.workspaceRouteRoots["unit.param"]}
            />
          ),
        };
      }

      if (tab.value === "effect-folder") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <EffectFolderEditorView
              workspaceRoot={props.folderPath ?? ""}
              linkedFolder={props.resourceTarget?.field === "Effect" ? props.resourceTarget.pack.folderPath : undefined}
              structureJsonPath={props.jsonFilePath ?? null}
              workspaceDocument={props.workspaceDocument}
              isActive={activeTab === "effect-folder"}
              onPackMutated={props.onPackMutated}
              onRequestFhm2dRepack={props.onRequestFhm2dRepack}
              onOpenAsEffectProject={props.onOpenAsEffectProject}
            />
          ),
        };
      }

      if (tab.value === "motion-folder") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <MotionFolderEditorView
              workspaceRoot={props.folderPath ?? ""}
              linkedFolder={props.resourceTarget?.field === "Motion" ? props.resourceTarget.pack.folderPath : undefined}
              structureJsonPath={props.jsonFilePath ?? null}
              workspaceDocument={props.workspaceDocument}
              isActive={activeTab === "motion-folder"}
              onUnsavedChanges={handleMotionFolderUnsaved}
              onPackMutated={props.onPackMutated}
            />
          ),
        };
      }

      if (tab.value === "camera-table") {
        return {
          ...tab,
          render: (props: MainViewProps) => (
            <CameraTableView
              folderPath={props.folderPath ?? ""}
              isActive={activeTab === "camera-table"}
              onUnsavedChanges={handleCameraTableUnsaved}
              workspaceDocument={props.workspaceDocument}
              modFolderPath={props.modFolderPath}
            />
          ),
        };
      }

      return tab;
    });
  }, [
    activeTab,
    foreground,
    handleCharacterIdTableUnsaved,
    handleCharacterCostUnsaved,
    handleStrikerTableUnsaved,
    handleCharacterListUnsaved,
    handleConsumePendingCharacterIdTableSelection,
    handleJumpToCharacterIdTable,
    handleJumpToNaviList,
    handleConsumePendingNaviSelection,
    handleNaviListUnsaved,
    handleSeriesListUnsaved,
    handleRawPathIdUnsaved,
    handlePilotVoiceResourceUnsaved,
    handlePilotVoiceBankUnsaved,
    handleVoiceOrderTableUnsaved,
    voiceOrderTableHasUnsaved,
    handleBgmTableUnsaved,
    handleStageIconListUnsaved,
    handleStageListUnsaved,
    handleGuiHudIndexUnsaved,
    handleGuiHudSkinsUnsaved,
    handleGuiCollectionsUnsaved,
    handleMscWorkspaceUnsaved,
    handleMotionFolderUnsaved,
    handleCameraTableUnsaved,
    handleParamEditorUnsaved,
    mscWorkspaceFolderPath,
    onMscWorkspaceFolderChange,
    pendingCharacterIdTableSelection,
    pendingNaviUniqueId,
    soundFocus,
    openSoundFocus,
    consumeSoundFocus,
  ]);

  const activateMscWorkspace = useCallback((path: string) => {
    lastAutoActivatedMscFolderRef.current = path;
    onMscWorkspaceFolderChange?.(path);
    setActiveTab("msc-workspace");
    setVisitedTabs((prev) => {
      if (prev.has("msc-workspace")) return prev;
      const next = new Set(prev);
      next.add("msc-workspace");
      return next;
    });
  }, [onMscWorkspaceFolderChange]);

  const handleTabChange = useCallback((value: string) => {
    setActiveTab(value);
    setVisitedTabs((prev) => {
      if (prev.has(value)) return prev;
      const next = new Set(prev);
      next.add(value);
      return next;
    });
  }, []);

  const openResource: OpenResource = target => {
    if (!foreground || activeTab !== "character-id-table") return;
    const { field, pack, name, characterId } = target;
    if (field === "Model") {
      requestNavigation(() => navigate(UNIT_MODEL_EDIT_ROUTE_URL, {
        state: { fromCharacter: { root: pack.folderPath, name, characterId, workspaceRoot: folderPath } },
      }));
      return;
    }
    if (field === "Sound") return;
    const tab = resourceTabs[field];
    if (unsavedTabMap[tab]) {
      toast.warning(w("pendingEdits", { editor: w("tabs." + tab) }), {
        action: { label: w("viewDraft"), onClick: () => handleTabChange(tab) },
      });
      return;
    }
    setResourceTarget(target);
    if (field === "Msc") activateMscWorkspace(pack.folderPath);
    else handleTabChange(tab);
  };
  const linked = resourceTarget && resourceTarget.field !== "Model" && resourceTarget.field !== "Sound" &&
    activeTab === resourceTabs[resourceTarget.field] ? resourceTarget : undefined;

  const renderTabPanel = (tab: StageTab) => {
    const props: MainViewProps = {
      onOpenResource: openResource,
      resourceTarget,
      jsonFilePath,
      folderPath,
      mscWorkspaceFolderPath,
      onMscWorkspaceFolderChange,
      onActivateMscWorkspace: activateMscWorkspace,
      onUnsavedChanges,
      onRevealTreeFolder,
      workspaceDocument,
      workspaceRouteRoots,
      modFolderPath,
      onPackMutated,
      onRequestFhm2dRepack,
      onOpenAsEffectProject,
    };
    if (tab.render) return tab.render(props);
    return tab.content ?? null;
  };

  return (
    <div className="flex h-full w-full min-h-0 min-w-0 bg-background">
      <Tabs value={activeTab} onValueChange={handleTabChange} className="flex h-full w-full min-h-0 min-w-0 flex-col rounded-none p-0 m-0">
        <WorkspaceNavigation activeTab={activeTab} unsavedTabMap={unsavedTabMap} onSelect={handleTabChange}
          onOpenPage={url => requestNavigation(() => navigate(url))} />
        <div key="resource-origin" hidden={!linked}>
        {linked && <div className="flex shrink-0 items-center gap-3 border-b bg-muted/40 px-4 py-1.5 text-xs">
          <Button type="button" variant="ghost" size="sm" className="h-7 shrink-0 gap-1.5 px-2 text-xs"
            onClick={() => handleTabChange("character-id-table")}>
            <ArrowLeft className="size-4" />{w("returnToUnit", { name: linked.name })}
          </Button>
          <span className="truncate text-muted-foreground" title={linked.pack.folderPath}>
            {w("openedFrom")} · ID {linked.characterId} · <span className="font-mono">{packFolderName(linked.pack.folderPath)}</span>
          </span>
        </div>}
        </div>
        <div key="workspace-panels" className="relative flex min-h-0 min-w-0 flex-1 flex-col">
          {resolvedTabs.map((tab) => {
            if (!visitedTabs.has(tab.value)) return null;
            const isActive = activeTab === tab.value;
            const shouldKeepMounted = shouldKeepMainViewTabMounted(
              tab.value,
              isActive,
              Boolean(unsavedTabMap[tab.value]),
            );
            if (!shouldKeepMounted) {
              return null;
            }
            return (
              <div
                key={tab.value}
                role="tabpanel"
                id={`mainview-panel-${tab.value}`}
                aria-labelledby={`mainview-tab-${tab.value}`}
                className={cn(
                  "flex min-h-0 min-w-0 flex-col overflow-hidden",
                  isActive
                    ? "relative z-10 h-full w-full flex-1"
                    : "pointer-events-none invisible absolute inset-0 z-0",
                  tab.value === "camera-table" ? "p-0" : "px-4 py-4",
                )}
                aria-hidden={!isActive}
                {...(!isActive ? { inert: true } : {})}
              >
                <div className="workspace-tab-body">{renderTabPanel(tab)}</div>
              </div>
            );
          })}
        </div>
      </Tabs>
    </div>
  );
};

export default MainView;
