import { Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Canvas, useThree } from "@react-three/fiber";
import { invoke } from "@tauri-apps/api/core";
import * as THREE from "three";
import type { OrbitControls as OrbitControlsType } from "three-stdlib";
import { FolderOpen, Library, Loader2 } from "lucide-react";
import { toast } from "sonner";
import { StageOrbitControls } from "@/components/viewport/StageOrbitControls";
import { ExvsRenderer } from "@/components/exvs-renderer";
import { DEFAULT_PREVIEW_3D_BACKGROUND } from "@/components/ssbh-model-preview/SsbhModelPreviewContext";
import { useIsKeepAliveRouteActive } from "@/layout/KeepAliveContext";
import { pickPath } from "@/lib/dialogPathMemory";
import { buildMapLibraryRows, extractMapPack, findRowByMapHash, resolveMapWorkspace } from "@/services/mapLibrary/mapLibraryService";
import { trimmedConfigPath, useConfigStore } from "@/store/configStore";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { mapHashKey, useStorySettingsStore } from "../../store/storySettingsStore";
import type { ChapterStage } from "../../hooks/useStoryStage";
import { entryEnd } from "../../sim/simulate";
import type { SimTimeline, StageSurface } from "../../sim/simTimeline";
import type { StoryChapter } from "../../types/storyModel";
import { selectionScenePoint } from "../../utils/storyEditing";
import { registerStoryViewport } from "../../utils/viewportBridge";
import { StageMeshes } from "./StageMeshes";
import { StoryObjects } from "./StoryObjects";
import { DirectorCamera, FrameInvalidator, PreviewEffects } from "./PreviewRig";
import { StoryHud } from "./StoryHud";

// The scene view of the open chapter: the real stage (the extracted stage pack folder chosen for the chapter's map
// hash), the chapter's objects with the gizmo, and in Preview the director's camera with the battle HUD. The scene
// camera behaves like Unreal's (right drag orbits, middle drag pans, Alt + left drag orbits, right drag + WASD flies).

const ROUTE = "/StoryEditor";
/** `story lint` warns past this distance from the centre in x or z (the field's wall may stand in front of it). */
const LINT_FIELD_HALF = 480;
// The Scene Editor viewport's neutral grid (MapViewport's Blender-like cell / section colours).
const GRID_CELL_COLOR = 0x464646;
const GRID_SECTION_COLOR = 0x545454;
const LINT_LINE_COLOR = 0x8a8a8a;

/** What the viewport frames a selection in: the open chapter and the ground its units stand on. */
interface FocusScene {
  chapter: StoryChapter | null;
  surface: StageSurface | null;
}

function ViewportBridge({ controlsRef, sceneRef }: {
  controlsRef: React.RefObject<OrbitControlsType | null>; sceneRef: React.RefObject<FocusScene>;
}) {
  const camera = useThree((s) => s.camera) as THREE.PerspectiveCamera;
  const invalidate = useThree((s) => s.invalidate);
  useEffect(() => {
    registerStoryViewport({
      view: () => {
        const target = controlsRef.current?.target ?? new THREE.Vector3();
        return { eye: [camera.position.x, camera.position.y, camera.position.z], target: [target.x, target.y, target.z], fov: camera.fov, roll: 0 };
      },
      pilot: (view) => {
        const controls = controlsRef.current;
        if (!controls) throw new Error("the scene camera has no controls");
        camera.position.set(view.eye[0], view.eye[1], view.eye[2]);
        controls.target.set(view.target[0], view.target[1], view.target[2]);
        camera.fov = view.fov;
        camera.updateProjectionMatrix();
        controls.update();
        invalidate();
      },
      focus: (id: string) => {
        const { chapter, surface } = sceneRef.current;
        const point = chapter ? selectionScenePoint(chapter, id, surface) : null;
        if (!point) return false;
        const controls = controlsRef.current;
        if (!controls) throw new Error("the scene camera has no controls");
        const offset = camera.position.clone().sub(controls.target);
        const distance = Math.max(80, Math.min(offset.length(), 400));
        offset.setLength(distance);
        controls.target.set(point[0], point[1] + 10, point[2]);
        camera.position.copy(controls.target).add(offset);
        controls.update();
        invalidate();
        return true;
      },
    });
    return () => registerStoryViewport(null);
  }, [camera, controlsRef, sceneRef, invalidate]);
  return null;
}

function FieldGuides() {
  const objects = useMemo(() => {
    const grid = new THREE.GridHelper(2000, 40, GRID_SECTION_COLOR, GRID_CELL_COLOR);
    grid.position.y = 0.2;
    const lint = new THREE.LineSegments(
      new THREE.EdgesGeometry(new THREE.PlaneGeometry(LINT_FIELD_HALF * 2, LINT_FIELD_HALF * 2)),
      new THREE.LineDashedMaterial({ color: LINT_LINE_COLOR, dashSize: 12, gapSize: 8 }),
    );
    lint.rotation.x = -Math.PI / 2;
    lint.position.y = 0.4;
    lint.computeLineDistances();
    for (const object of [grid, lint]) object.raycast = () => undefined;
    return [grid, lint];
  }, []);
  useEffect(() => () => {
    for (const object of objects) {
      object.geometry.dispose();
      const material = object.material as THREE.Material | THREE.Material[];
      for (const entry of Array.isArray(material) ? material : [material]) entry.dispose();
    }
  }, [objects]);
  return <>{objects.map((object, index) => <primitive key={index} object={object} />)}</>;
}

function StageFolderBanner({ map }: { map: string }) {
  const { t } = useTranslation("story-editor");
  const [busy, setBusy] = useState(false);
  const workspaceRoot = useConfigStore((s) => trimmedConfigPath(s.testEditorFolder));
  const dplCache = useConfigStore((s) => trimmedConfigPath(s.obDplCachePath));
  const remember = async (folder: string) => {
    const { settings, update } = useStorySettingsStore.getState();
    await update({ stageFolders: { ...settings.stageFolders, [mapHashKey(map)]: folder } });
  };
  const pick = async () => {
    const folder = await pickPath({ key: "story-editor-stage-folder", kind: "folder", title: t("viewport.pickStageTitle", { map }) });
    if (folder) await remember(folder);
  };
  const fromLibrary = async () => {
    setBusy(true);
    try {
      const workspace = await resolveMapWorkspace(workspaceRoot);
      const list = await invoke<{ entries: Parameters<typeof buildMapLibraryRows>[0]["entries"] }>("parse_typed_param_file", { path: workspace.stageListPath, paramType: "stagelist" });
      const rows = await buildMapLibraryRows({ entries: list.entries, dplCacheDir: dplCache, libraryRoot: workspace.libraryRoot });
      const row = findRowByMapHash(rows, Number.parseInt(map.slice(2), 16));
      if (!row) throw new Error(t("viewport.notInLibrary", { map }));
      if (!row.extracted) await extractMapPack(row);
      await remember(row.extractedPath);
    } catch (error: unknown) {
      toast.error(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="se-viewport-banner">
      <span>{t("viewport.noStage", { map })}</span>
      <button type="button" className="se-tool-button" onClick={() => void pick()}><FolderOpen />{t("viewport.pickStage")}</button>
      <button type="button" className="se-tool-button" disabled={busy || !workspaceRoot} onClick={() => void fromLibrary()}><Library />{t("viewport.fromLibrary")}</button>
    </div>
  );
}

/** Units the stage has no surface under once it is in (they would hang where they are let go). */
function groundProblems(chapter: StoryChapter | null, surface: StageSurface | null, describe: (actor: string, x: number, z: number) => string): string[] {
  if (!chapter || !surface) return [];
  const out: string[] = [];
  for (const actor of chapter.actors) {
    for (const pos of [actor.spawn.pos, ...(actor.spawn.alternatives ?? [])]) {
      const end = entryEnd(actor, pos);
      if (surface.groundUnder(end[0], end[2], end[1]) === null) out.push(describe(actor.key, Math.round(end[0]), Math.round(end[2])));
    }
  }
  return out;
}

export function StoryViewport({ chapter, path, timeline, chapterStage }: {
  chapter: StoryChapter | null; path: string | null; timeline: SimTimeline | null; chapterStage: ChapterStage;
}) {
  const { t } = useTranslation("story-editor");
  const active = useIsKeepAliveRouteActive(ROUTE);
  const mode = useStoryEditorStore((s) => s.mode);
  const cameraView = useStoryEditorStore((s) => s.cameraView);
  const renderStyle = useStoryEditorStore((s) => s.renderStyle);
  const { packFolder, stage, ground } = chapterStage;
  const controlsRef = useRef<OrbitControlsType | null>(null);
  const rightMouseDownRef = useRef(false);
  const sceneRef = useRef<FocusScene>({ chapter, surface: ground });
  useEffect(() => {
    sceneRef.current = { chapter, surface: ground };
  }, [chapter, ground]);
  const [stageProblems, setStageProblems] = useState<string[]>([]);
  const preview = mode === "preview";
  const directing = preview && cameraView === "director" && timeline !== null;
  const onTextureProblems = useCallback((problems: string[]) => setStageProblems(problems), []);
  const unsupported = useMemo(
    () => groundProblems(chapter, ground, (actor, x, z) => t("viewport.noGround", { actor, x, z })),
    [chapter, ground, t],
  );
  const problems = [...stage.problems, ...stageProblems, ...unsupported];
  const handleMissed = (event: MouseEvent) => {
    if (event.button === 0 && !preview) useStoryEditorStore.getState().select("chapter");
  };
  return (
    <div className={`se-viewport ${directing ? "se-directing" : ""}`}>
      <Canvas
        frameloop={active ? "demand" : "never"}
        camera={{ fov: 45, near: 1, far: 20000, position: [0, 700, 900] }}
        gl={{ antialias: true, logarithmicDepthBuffer: true }}
        raycaster={{ params: { Line: { threshold: 3 }, Points: { threshold: 1 }, Mesh: {}, LOD: {}, Sprite: {} } }}
        onPointerMissed={handleMissed}
      >
        <color attach="background" args={[DEFAULT_PREVIEW_3D_BACKGROUND]} />
        <hemisphereLight args={["#e8f0ff", "#3a3020", 1.4]} />
        <directionalLight position={[300, 800, 200]} intensity={1.6} />
        <StageOrbitControls controlsRef={controlsRef} rightMouseDownRef={rightMouseDownRef} />
        <ViewportBridge controlsRef={controlsRef} sceneRef={sceneRef} />
        <FrameInvalidator />
        <FieldGuides />
        <Suspense fallback={null}>
          {stage.instances.length > 0 && <StageMeshes instances={stage.instances} onProblems={onTextureProblems} />}
        </Suspense>
        {chapter && path && <StoryObjects chapter={chapter} path={path} timeline={timeline} surface={ground} preview={preview} showHelpers={!directing} />}
        {preview && timeline && <PreviewEffects timeline={timeline} />}
        {directing && chapter && timeline && <DirectorCamera chapter={chapter} timeline={timeline} />}
        {renderStyle === "exvs2" && <ExvsRenderer onUnsupported={(error) => toast.error(error.message)} />}
      </Canvas>
      {directing && chapter && timeline && <StoryHud chapter={chapter} timeline={timeline} />}
      {chapter && !packFolder && <StageFolderBanner map={chapter.stage.map} />}
      {stage.status === "loading" && (
        <div className="se-viewport-progress"><Loader2 className="se-spin" />{t("viewport.loadingStage", { loaded: stage.loaded, total: stage.total })}</div>
      )}
      {problems.length > 0 && (
        <details className="se-viewport-problems">
          <summary>{t("viewport.stageProblems", { count: problems.length })}</summary>
          <ul>{problems.map((problem, index) => <li key={index}>{problem}</li>)}</ul>
        </details>
      )}
      {!chapter && <div className="se-viewport-empty">{t("viewport.empty")}</div>}
      {chapter && preview && cameraView === "director" && !timeline && <div className="se-viewport-empty">{t("viewport.noTimeline")}</div>}
    </div>
  );
}
