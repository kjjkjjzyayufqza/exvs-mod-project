import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useFrame, useThree, type ThreeEvent } from "@react-three/fiber";
import * as THREE from "three";
import { toast } from "sonner";
import { SceneTransformControls } from "@/page/SceneEdit/components/SceneTransformControls";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { aimView, authoredSubject, framingFromEye, placePosition, shotFraming, shotSubject, type ShotSubject } from "../../sim/directorCamera";
import { entryEnd, landAt } from "../../sim/simulate";
import { hiddenAt, sampleActor, type SimTimeline, type StageSurface } from "../../sim/simTimeline";
import type { ShotPlace, StoryAction, StoryActor, StoryArea, StoryChapter, StoryPath, Vec3 } from "../../types/storyModel";
import { getIn, selectionAnchor, selectionLocation, selectionScenePoint } from "../../utils/storyEditing";
import {
  actionId, actionPartId, actorAltId, actorId, areaId, parseSelection, pathId, pathPointId, trackId, trackPartId, type ActionPart,
} from "../../utils/storySelection";
import {
  COLOURS, createCameraIcon, createDummy, createFacingWedge, createLabel, createRing, disposeObject, DUMMY_HEIGHT, TEAM_COLOURS,
} from "./storyMarkers";

// The chapter's objects in the scene. A click selects (a press that moved more than a few pixels is an orbit or a
// gizmo drag, not a click); the selected object carries the gizmo: move x / y / z, rotate a unit's facing, scale an
// area's radius (x / z) and height (y). Gizmo drags write through the store, one undo step per drag. In Preview the
// units follow the simulation.
// A unit stands where it lands, as the intro's first frame shows it: its spawn point is where the game lets it go
// (official rows about 200 over the ground), and it drops onto the stage below while the screen is black. Selected,
// it shows that point and the way down. Its gizmo sits on the standing unit: x / z move it, y raises where it is let go.

const CLICK_SLOP_PX = 4;
const GIZMO_TOAST = "story-gizmo";
const DEG = Math.PI / 180;
const FORWARD = new THREE.Vector3(0, 0, 1);
const _forward = new THREE.Vector3();

/** An object's facing in degrees [0, 360) from its forward (+Z) on the ground: Euler y alone flips past 90 degrees. */
function facingOf(object: THREE.Object3D): number {
  _forward.copy(FORWARD).applyQuaternion(object.quaternion);
  const degrees = Math.atan2(_forward.x, _forward.z) / DEG;
  return ((degrees % 360) + 360) % 360;
}

type Owned<T extends THREE.Object3D> = { object: T };

/** A three.js object built once per key and released when it changes. */
function useOwned<T extends THREE.Object3D>(build: () => T, deps: unknown[]): Owned<T> {
  // The factory is rebuilt only when its inputs change.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const object = useMemo(build, deps);
  useEffect(() => () => disposeObject(object), [object]);
  return { object };
}

function select(event: ThreeEvent<MouseEvent>, id: string) {
  if (event.delta > CLICK_SLOP_PX) return;
  event.stopPropagation();
  useStoryEditorStore.getState().select(id);
}

/** Registers an object as the gizmo target of an id. */
type Register = (id: string, object: THREE.Object3D | null) => void;

function Label({ text, colour, height }: { text: string; colour: string; height: number }) {
  const { object } = useOwned(() => createLabel(text, colour), [text, colour]);
  return <primitive object={object} position={[0, height, 0]} />;
}

/** Within this distance a unit stands where it is let go: no way down to show. */
const DROP_MIN = 0.5;

/** Where a unit is let go (`from`), where its entry carries it (`via`, a fly-in) and the way down to where it stands. */
function DropGuide({ from, via, to, colour }: { from: Vec3; via: Vec3; to: Vec3; colour: number }) {
  const marker = useOwned(() => {
    const mesh = new THREE.Mesh(new THREE.OctahedronGeometry(3), new THREE.MeshBasicMaterial({ color: colour, wireframe: true }));
    mesh.raycast = () => undefined;
    return mesh;
  }, [colour]);
  const carried = via[0] !== from[0] || via[2] !== from[2];
  if (!carried && Math.abs(from[1] - to[1]) < DROP_MIN) return null;
  return (
    <>
      <primitive object={marker.object} position={from} />
      {carried && <SegmentLine from={from} to={via} colour={colour} dashed />}
      <SegmentLine from={via} to={to} colour={colour} dashed />
    </>
  );
}

function ActorNode({ actor, selection, register, timeline, surface, preview, showHelpers }: {
  actor: StoryActor; selection: string | null; register: Register; timeline: SimTimeline | null; surface: StageSurface | null;
  preview: boolean; showHelpers: boolean;
}) {
  const id = actorId(actor.key);
  const selected = selection === id;
  const colour = TEAM_COLOURS[actor.team] ?? 0xcccccc;
  const css = `#${colour.toString(16).padStart(6, "0")}`;
  const dummy = useOwned(() => createDummy(colour, actor.deploy === "trigger"), [colour, actor.deploy]);
  const wedge = useOwned(() => createFacingWedge(colour), [colour]);
  const ring = useOwned(() => createRing(selected ? COLOURS.selection : colour, 9, 11), [colour, selected]);
  const group = useRef<THREE.Group>(null);
  const simActor = timeline?.actors.find((entry) => entry.key === actor.key) ?? null;
  const via = entryEnd(actor);
  const stands = landAt(surface, via);
  const [x, y, z] = stands;
  const facing = actor.spawn.facing;
  const editing = !preview && showHelpers;
  // Preview moves the unit by hand; back in Edit it stands where it lands again (props alone are not applied twice).
  useEffect(() => {
    const node = group.current;
    if (preview || !node) return;
    node.position.set(x, y, z);
    node.rotation.set(0, facing * DEG, 0);
    node.visible = true;
  }, [preview, x, y, z, facing]);
  useFrame(() => {
    const node = group.current;
    if (!node) return;
    if (!preview || !simActor) {
      node.visible = true;
      return;
    }
    const frame = useStoryEditorStore.getState().frame;
    const sample = sampleActor(simActor, frame);
    node.visible = Boolean(sample) && sample?.state !== "destroyed" && !hiddenAt(simActor, frame);
    if (sample) {
      node.position.set(sample.pos[0], sample.pos[1], sample.pos[2]);
      node.rotation.set(0, sample.facing * DEG, 0);
    }
  });
  return (
    <>
      <group
        ref={(node) => { group.current = node; register(id, node); }}
        position={stands} rotation={[0, facing * DEG, 0]}
        onClick={(event) => select(event, id)}
      >
        <primitive object={dummy.object} />
        <primitive object={wedge.object} />
        <primitive object={ring.object} />
        <Label text={`${actor.key} · ${actor.unit}`} colour={css} height={DUMMY_HEIGHT + 6} />
      </group>
      {editing && selected && <DropGuide from={actor.spawn.pos} via={via} to={stands} colour={colour} />}
      {showHelpers && (actor.spawn.alternatives ?? []).map((pos, index) => {
        const altId = actorAltId(actor.key, index);
        return (
          <AlternativeNode
            key={index} id={altId} actor={actor} pos={pos} colour={colour} owner={stands} surface={surface}
            guide={editing && (selected || selection === altId)} register={register}
          />
        );
      })}
    </>
  );
}

function SegmentLine({ from, to, colour, dashed }: { from: Vec3; to: Vec3; colour: number; dashed?: boolean }) {
  const line = useOwned(() => {
    const geometry = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...from), new THREE.Vector3(...to)]);
    const material = dashed
      ? new THREE.LineDashedMaterial({ color: colour, dashSize: 6, gapSize: 4, transparent: true, opacity: 0.7 })
      : new THREE.LineBasicMaterial({ color: colour, transparent: true, opacity: 0.8 });
    const object = new THREE.Line(geometry, material);
    if (dashed) object.computeLineDistances();
    object.raycast = () => undefined;
    return object;
  }, [from[0], from[1], from[2], to[0], to[1], to[2], colour, dashed]);
  return <primitive object={line.object} />;
}

/** A spawn alternative: where the unit would stand had it been let go there; `owner` is where the unit stands. */
function AlternativeNode({ id, actor, pos, colour, owner, surface, guide, register }: {
  id: string; actor: StoryActor; pos: Vec3; colour: number; owner: Vec3; surface: StageSurface | null; guide: boolean; register: Register;
}) {
  const ring = useOwned(() => createRing(colour, 6, 8, 0.6), [colour]);
  const hit = useOwned(() => new THREE.Mesh(new THREE.CylinderGeometry(7, 7, 4, 16), new THREE.MeshBasicMaterial({ visible: false })), []);
  const via = entryEnd(actor, pos);
  const stands = landAt(surface, via);
  return (
    <>
      <group ref={(node) => register(id, node)} position={stands} onClick={(event) => select(event, id)}>
        <primitive object={ring.object} />
        <primitive object={hit.object} />
      </group>
      <SegmentLine from={owner} to={stands} colour={colour} dashed />
      {guide && <DropGuide from={pos} via={via} to={stands} colour={colour} />}
    </>
  );
}

function AreaNode({ area, register }: { area: StoryArea; register: Register }) {
  const id = areaId(area.key);
  const height = area.height ?? 0;
  const body = useOwned(() => {
    const material = new THREE.MeshBasicMaterial({ color: COLOURS.area, transparent: true, opacity: 0.12, side: THREE.DoubleSide, depthWrite: false });
    if (area.shape === "sphere") return new THREE.Mesh(new THREE.SphereGeometry(area.radius, 32, 16), material);
    const mesh = new THREE.Mesh(new THREE.CylinderGeometry(area.radius, area.radius, Math.max(1, height), 48, 1, true), material);
    mesh.position.y = Math.max(1, height) / 2;
    return mesh;
  }, [area.shape, area.radius, height]);
  const ring = useOwned(() => createRing(COLOURS.area, area.radius - 2, area.radius), [area.radius]);
  return (
    <group ref={(node) => register(id, node)} position={area.center} onClick={(event) => select(event, id)}>
      <primitive object={body.object} />
      <primitive object={ring.object} />
      <Label text={area.key} colour="#f5c542" height={Math.max(height, 10) + 4} />
    </group>
  );
}

function PathNode({ path, register, showHelpers }: { path: StoryPath; register: Register; showHelpers: boolean }) {
  const id = pathId(path.key);
  const flat = path.points.flat().join(",");
  const line = useOwned(() => {
    const object = new THREE.Line(
      new THREE.BufferGeometry().setFromPoints(path.points.map((p) => new THREE.Vector3(p[0], p[1], p[2]))),
      new THREE.LineBasicMaterial({ color: COLOURS.path }),
    );
    return object;
  }, [flat]);
  const first = path.points[0];
  return (
    <>
      <primitive object={line.object} onClick={(event: ThreeEvent<MouseEvent>) => select(event, id)} />
      <group ref={(node) => register(id, node)} position={first} />
      {showHelpers && path.points.map((point, index) => (
        <PointNode key={index} id={pathPointId(path.key, index)} pos={point} label={index === 0 ? path.key : String(index)} register={register} />
      ))}
    </>
  );
}

function PointNode({ id, pos, label, register }: { id: string; pos: Vec3; label: string; register: Register }) {
  const box = useOwned(() => new THREE.Mesh(new THREE.BoxGeometry(5, 5, 5), new THREE.MeshBasicMaterial({ color: COLOURS.path })), []);
  return (
    <group ref={(node) => register(id, node)} position={pos} onClick={(event) => select(event, id)}>
      <primitive object={box.object} />
      <Label text={label} colour="#c084fc" height={6} />
    </group>
  );
}

function PlaceNode({ id, pos, label, register }: { id: string; pos: Vec3; label: string; register: Register }) {
  const marker = useOwned(() => new THREE.Mesh(new THREE.OctahedronGeometry(4), new THREE.MeshBasicMaterial({ color: COLOURS.place, wireframe: true })), []);
  return (
    <group ref={(node) => register(id, node)} position={pos} onClick={(event) => select(event, id)}>
      <primitive object={marker.object} />
      <Label text={label} colour="#ff9f43" height={6} />
    </group>
  );
}

function CameraNode({ id, eye, target, ghost, label, register }: { id: string; eye: Vec3; target: Vec3; ghost: boolean; label: string; register: Register }) {
  const icon = useOwned(() => createCameraIcon(COLOURS.camera, ghost), [ghost]);
  const group = useRef<THREE.Group>(null);
  useEffect(() => {
    group.current?.lookAt(target[0], target[1], target[2]);
  });
  return (
    <>
      <group ref={(node) => { group.current = node; register(id, node); }} position={eye} onClick={(event) => select(event, id)}>
        <primitive object={icon.object} />
        <Label text={label} colour="#22d3ee" height={6} />
      </group>
      <SegmentLine from={eye} to={target} colour={COLOURS.camera} dashed />
    </>
  );
}

/** A shot's eye and look-at point: around the subject it has where the shot starts (or ends, for `to`). */
export function shotPose(chapter: StoryChapter, timeline: SimTimeline | null, action: StoryAction, end: boolean): { eye: Vec3; target: Vec3; subject: ShotSubject } | null {
  const played = timeline?.cameras.find((camera) => camera.action === action) ?? null;
  const frame = played ? (end ? Math.max(played.start, played.end - 1) : played.start) : 0;
  const subject = (timeline && played ? shotSubject(chapter, timeline, played, frame) : null) ?? authoredSubject(chapter, action);
  if (!subject) return null;
  const framing = shotFraming(action, end);
  const view = aimView(subject, framing);
  if (action.lookAt) {
    const point = placePosition(chapter, timeline, action.lookAt, frame);
    if (point) view.target = [point[0], point[1] + framing.height, point[2]];
  }
  return { eye: view.eye, target: view.target, subject };
}

const PLACE_PARTS: Array<{ part: ActionPart; read: (action: StoryAction) => Vec3 | undefined }> = [
  { part: "aimAt", read: (action) => action.aimAt?.pos },
  { part: "lookAt", read: (action) => action.lookAt?.pos },
  { part: "at", read: (action) => action.at?.pos },
  { part: "pos", read: (action) => (action.op === "actor.place" ? action.pos : undefined) },
];

function snapValue(value: number, step: number, on: boolean): number {
  return on && step > 0 ? Math.round(value / step) * step : Math.round(value);
}

/** How far the scene draws a selection from the point the chapter stores for it: a unit and a spawn alternative stand
 * where they land; everything else is drawn at its point. */
function displayOffset(chapter: StoryChapter, id: string, surface: StageSurface | null): Vec3 {
  if (parseSelection(id).kind !== "actor") return [0, 0, 0];
  const stored = selectionAnchor(chapter, id);
  const shown = selectionScenePoint(chapter, id, surface);
  if (!stored || !shown) throw new Error(`${id} has no place in the scene`);
  return [shown[0] - stored[0], shown[1] - stored[1], shown[2] - stored[2]];
}

/** What a gizmo drag writes for the selected id: the object's transform into the chapter draft, back in the chapter's
 * terms (`offset`: where the object is drawn from its stored point, taken at the drag's start). */
function writeTransform(draft: StoryChapter, id: string, object: THREE.Object3D, base: StoryChapter, timeline: SimTimeline | null, tool: string, offset: Vec3): void {
  const sel = parseSelection(id);
  const pos: Vec3 = [
    Math.round(object.position.x - offset[0]), Math.round(object.position.y - offset[1]), Math.round(object.position.z - offset[2]),
  ];
  switch (sel.kind) {
    case "actor": {
      const actor = getIn(draft, selectionLocation(draft, id)) as StoryActor;
      if (sel.part === "alt") {
        const alternatives = actor.spawn.alternatives ?? [];
        alternatives[sel.partIndex] = pos;
        return;
      }
      actor.spawn.pos = pos;
      if (tool === "rotate") actor.spawn.facing = Math.round(facingOf(object)) % 360;
      return;
    }
    case "area": {
      const area = getIn(draft, selectionLocation(draft, id)) as StoryArea;
      const original = getIn(base, selectionLocation(base, id)) as StoryArea;
      area.center = pos;
      if (tool === "scale") {
        // A single-axis handle leaves the other axis at 1: the axis that moved away from 1 decides (shrinking too).
        const sx = Math.abs(object.scale.x);
        const sz = Math.abs(object.scale.z);
        const radial = Math.abs(sx - 1) >= Math.abs(sz - 1) ? sx : sz;
        area.radius = Math.max(1, Math.round(original.radius * radial));
        // A cylinder without a height yet grows from 1 (what the viewport draws for it).
        if (area.shape === "cylinder") area.height = Math.max(1, Math.round(Math.max(1, original.height ?? 0) * Math.abs(object.scale.y)));
      }
      return;
    }
    case "path": {
      const path = getIn(draft, selectionLocation(draft, id)) as StoryPath;
      if (sel.part === "point") {
        path.points[sel.partIndex] = pos;
        return;
      }
      const original = getIn(base, selectionLocation(base, id)) as StoryPath;
      const delta = [pos[0] - original.points[0][0], pos[1] - original.points[0][1], pos[2] - original.points[0][2]];
      path.points = original.points.map((point) => [point[0] + delta[0], point[1] + delta[1], point[2] + delta[2]] as Vec3);
      return;
    }
    case "action":
    case "track": {
      const action = getIn(draft, selectionLocation(draft, id)) as StoryAction;
      const part = sel.part as ActionPart | null;
      if (part === "aimAt" || part === "lookAt" || part === "at") {
        (action[part] as ShotPlace).pos = pos;
        return;
      }
      if (part === "pos") {
        action.pos = pos;
        return;
      }
      const original = getIn(base, selectionLocation(base, id)) as StoryAction;
      const pose = shotPose(base, timeline, original, part === "to");
      if (!pose) throw new Error(`camera.shot ${id} has no subject to frame`);
      const height = part === "to" ? original.to?.height ?? 0 : original.height ?? 0;
      const framing = framingFromEye(pose.subject, pos, height);
      if (part === "to") action.to = { ...action.to, ...framing };
      else Object.assign(action, framing);
      return;
    }
    case "chapter":
    case "objective":
    case "trigger":
    case "cutscene":
      throw new Error(`${id} has no place in the scene`);
  }
}

type GizmoMode = "translate" | "rotate" | "scale";

function gizmoModeFor(id: string, tool: string): GizmoMode | null {
  if (tool === "select") return null;
  const sel = parseSelection(id);
  if (tool === "rotate") return sel.kind === "actor" && sel.part === null ? "rotate" : "translate";
  if (tool === "scale") return sel.kind === "area" ? "scale" : "translate";
  return "translate";
}

export function StoryObjects({ chapter, path, timeline, surface, preview, showHelpers }: {
  chapter: StoryChapter; path: string; timeline: SimTimeline | null; surface: StageSurface | null; preview: boolean; showHelpers: boolean;
}) {
  const selection = useStoryEditorStore((s) => s.selection);
  const tool = useStoryEditorStore((s) => s.tool);
  const snapOn = useStoryEditorStore((s) => s.snapOn);
  const snapMove = useStoryEditorStore((s) => s.snapMove);
  const snapRotate = useStoryEditorStore((s) => s.snapRotate);
  const invalidate = useThree((s) => s.invalidate);
  const registry = useRef(new Map<string, THREE.Object3D>());
  const [target, setTarget] = useState<THREE.Object3D | null>(null);
  const dragBase = useRef<StoryChapter | null>(null);
  const register: Register = (id, object) => {
    if (object) registry.current.set(id, object);
    else registry.current.delete(id);
  };
  useEffect(() => {
    setTarget(selection && !preview ? registry.current.get(selection) ?? null : null);
  });
  const mode = selection ? gizmoModeFor(selection, tool) : null;
  const onObjectChange = () => {
    if (!target || !selection) return;
    const base = dragBase.current ?? chapter;
    try {
      // Snapping works on the stored point (a unit's spawn point, not where it stands).
      const offset = displayOffset(base, selection, surface);
      const snap = (value: number, axis: number) => snapValue(value - offset[axis], snapMove, snapOn) + offset[axis];
      target.position.set(snap(target.position.x, 0), snap(target.position.y, 1), snap(target.position.z, 2));
      if (mode === "rotate") target.rotation.set(0, snapValue(facingOf(target), snapRotate, snapOn) * DEG, 0);
      useStoryEditorStore.getState().edit<StoryChapter>(path, `gizmo:${selection}`, (draft) => {
        writeTransform(draft as StoryChapter, selection, target, base, timeline, mode === "rotate" ? "rotate" : mode === "scale" ? "scale" : "move", offset);
      });
    } catch (error: unknown) {
      // A step that cannot be written (a camera dragged onto its subject) is reported once per drag and not written.
      toast.error(error instanceof Error ? error.message : String(error), { id: GIZMO_TOAST });
    }
    // The area's new radius / height rebuild its geometry; the group itself stays at scale 1 (the gizmo keeps its own
    // drag start, so the next step scales from there again).
    if (mode === "scale") target.scale.set(1, 1, 1);
    invalidate();
  };
  const shots: ReactNode[] = [];
  const places: ReactNode[] = [];
  // Trigger actions and cutscene tracks: their places and camera shots.
  const owners = [
    ...chapter.triggers.map((trigger) => ({ key: trigger.key, actions: trigger.do, id: actionId, partId: actionPartId, mark: "#" })),
    ...(chapter.cutscenes ?? []).map((cutscene) => ({ key: cutscene.key, actions: cutscene.tracks, id: trackId, partId: trackPartId, mark: "~" })),
  ];
  for (const owner of owners) {
    owner.actions.forEach((action, index) => {
      const name = `${owner.key}${owner.mark}${index}`;
      for (const { part, read } of PLACE_PARTS) {
        const pos = read(action);
        if (pos) places.push(<PlaceNode key={`${name}:${part}`} id={owner.partId(owner.key, index, part)} pos={pos} label={`${name} ${part}`} register={register} />);
      }
      if (action.op !== "camera.shot") return;
      const start = shotPose(chapter, timeline, action, false);
      if (start) {
        shots.push(<CameraNode key={name} id={owner.id(owner.key, index)} eye={start.eye} target={start.target} ghost={false} label={name} register={register} />);
      }
      const end = action.to ? shotPose(chapter, timeline, action, true) : null;
      if (end) {
        shots.push(<CameraNode key={`${name}:to`} id={owner.partId(owner.key, index, "to")} eye={end.eye} target={end.target} ghost label={`${name} to`} register={register} />);
      }
    });
  }
  return (
    <group name="story-objects">
      {chapter.actors.map((actor) => (
        <ActorNode key={actor.key} actor={actor} selection={selection} register={register} timeline={timeline} surface={surface} preview={preview} showHelpers={showHelpers} />
      ))}
      {(chapter.areas ?? []).map((area) => <AreaNode key={area.key} area={area} register={register} />)}
      {(chapter.paths ?? []).map((route) => <PathNode key={route.key} path={route} register={register} showHelpers={showHelpers} />)}
      {showHelpers && places}
      {showHelpers && shots}
      {target && mode && (
        <SceneTransformControls
          object={target} mode={mode} showX={mode !== "rotate"} showZ={mode !== "rotate"}
          onMouseDown={() => { dragBase.current = chapter; }}
          onMouseUp={() => { dragBase.current = null; }}
          onObjectChange={onObjectChange}
        />
      )}
    </group>
  );
}
