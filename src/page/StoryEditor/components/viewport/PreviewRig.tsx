import { useEffect, useMemo, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { directorView, rolledUp } from "../../sim/directorCamera";
import { SIM } from "../../sim/simulate";
import type { SimTimeline } from "../../sim/simTimeline";
import type { StoryChapter } from "../../types/storyModel";
import { DUMMY_HEIGHT } from "./storyMarkers";

// Preview: the play head redraws the frame; the director's camera drives the view (the scene camera's pose is kept
// and given back when the view goes back to the scene camera); shots fired and explosions show for a moment.

/** Redraws the canvas whenever the play head moves (the canvas only draws on demand). */
export function FrameInvalidator() {
  const invalidate = useThree((s) => s.invalidate);
  useEffect(() => useStoryEditorStore.subscribe((state, previous) => {
    if (state.frame !== previous.frame || state.mode !== previous.mode || state.cameraView !== previous.cameraView) invalidate();
  }), [invalidate]);
  return null;
}

export function DirectorCamera({ chapter, timeline }: { chapter: StoryChapter; timeline: SimTimeline }) {
  const camera = useThree((s) => s.camera) as THREE.PerspectiveCamera;
  const controls = useThree((s) => s.controls) as unknown as { enabled: boolean; target: THREE.Vector3; update: () => void } | null;
  const saved = useRef<{ position: THREE.Vector3; target: THREE.Vector3; fov: number } | null>(null);
  useEffect(() => {
    if (controls) {
      saved.current = { position: camera.position.clone(), target: controls.target.clone(), fov: camera.fov };
      controls.enabled = false;
    }
    return () => {
      const pose = saved.current;
      camera.up.set(0, 1, 0);
      if (pose && controls) {
        camera.position.copy(pose.position);
        controls.target.copy(pose.target);
        camera.fov = pose.fov;
        camera.updateProjectionMatrix();
        controls.enabled = true;
        controls.update();
      }
    };
  }, [camera, controls]);
  useFrame(() => {
    const { view } = directorView(chapter, timeline, useStoryEditorStore.getState().frame);
    camera.position.set(view.eye[0], view.eye[1], view.eye[2]);
    const up = rolledUp(view.eye, view.target, view.roll);
    camera.up.set(up[0], up[1], up[2]);
    camera.lookAt(view.target[0], view.target[1], view.target[2]);
    if (camera.fov !== view.fov) {
      camera.fov = view.fov;
      camera.updateProjectionMatrix();
    }
  });
  return null;
}

export function PreviewEffects({ timeline }: { timeline: SimTimeline }) {
  const beams = useMemo(() => timeline.shots.map((shot) => {
    const geometry = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(shot.from[0], shot.from[1] + DUMMY_HEIGHT * 0.6, shot.from[2]),
      new THREE.Vector3(shot.to[0], shot.to[1], shot.to[2]),
    ]);
    const line = new THREE.Line(geometry, new THREE.LineBasicMaterial({ color: 0xffe066, transparent: true }));
    line.raycast = () => undefined;
    line.visible = false;
    return { start: shot.start, line };
  }), [timeline]);
  const blasts = useMemo(() => timeline.explosions.map((explosion) => {
    const mesh = new THREE.Mesh(new THREE.SphereGeometry(1, 16, 12), new THREE.MeshBasicMaterial({ color: 0xff9f43, transparent: true }));
    mesh.position.set(explosion.pos[0], explosion.pos[1] + DUMMY_HEIGHT / 2, explosion.pos[2]);
    mesh.raycast = () => undefined;
    mesh.visible = false;
    return { start: explosion.start, mesh };
  }), [timeline]);
  useEffect(() => () => {
    for (const { line } of beams) {
      line.geometry.dispose();
      (line.material as THREE.Material).dispose();
    }
    for (const { mesh } of blasts) {
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
  }, [beams, blasts]);
  useFrame(() => {
    const frame = useStoryEditorStore.getState().frame;
    for (const { start, line } of beams) {
      const age = frame - start;
      line.visible = age >= 0 && age < SIM.SHOT_FX_FRAMES;
      (line.material as THREE.LineBasicMaterial).opacity = 1 - age / SIM.SHOT_FX_FRAMES;
    }
    for (const { start, mesh } of blasts) {
      const age = frame - start;
      mesh.visible = age >= 0 && age < SIM.EXPLOSION_FRAMES;
      mesh.scale.setScalar(4 + age * 0.9);
      (mesh.material as THREE.MeshBasicMaterial).opacity = 1 - age / SIM.EXPLOSION_FRAMES;
    }
  });
  return (
    <group name="preview-effects">
      {beams.map(({ line }, index) => <primitive key={`beam-${index}`} object={line} />)}
      {blasts.map(({ mesh }, index) => <primitive key={`blast-${index}`} object={mesh} />)}
    </group>
  );
}
