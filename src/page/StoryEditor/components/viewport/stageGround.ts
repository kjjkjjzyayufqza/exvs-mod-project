import * as THREE from "three";
import type { StageModelInstance } from "../../hooks/useStoryStage";
import type { StageSurface } from "../../sim/simTimeline";
import { drawsOf, placementRotation } from "./stageDraws";

// The loaded stage as ground: a unit let go in the air lands on the first surface of the stage under it (the game
// drops a start unit while the screen is black, so the intro's first frame shows it standing). The stage's opaque
// models stand in for its collision; the sky and see-through draws (effects, foliage, glass) are left out. One
// downward ray per point, on the draws' BVH (built when the draw list is), after a world-box test per draw.

/** A point this close under a surface still stands on it (coordinates are whole units). */
const SURFACE_TOLERANCE = 2;
const DOWN = new THREE.Vector3(0, -1, 0);
// Rays only: never rendered, so never disposed. Both faces count (a floor's winding is not checked).
const RAY_MATERIAL = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });

interface GroundDraw {
  mesh: THREE.Mesh;
  box: THREE.Box3;
}

function groundDraws(instances: StageModelInstance[]): GroundDraw[] {
  const out: GroundDraw[] = [];
  const quaternion = new THREE.Quaternion();
  for (const instance of instances) {
    if (instance.sky) continue;
    quaternion.setFromEuler(placementRotation(instance));
    const matrix = new THREE.Matrix4().compose(new THREE.Vector3(...instance.position), quaternion, new THREE.Vector3(...instance.scale));
    for (const { draw, binding } of drawsOf(instance.bundle)) {
      if (binding.renderHints.isTransparent) continue;
      const geometry = draw.geometry;
      if (!geometry.boundingBox) geometry.computeBoundingBox();
      const local = geometry.boundingBox;
      if (!local) throw new Error(`stage draw ${draw.key} has no bounding box`);
      const mesh = new THREE.Mesh(geometry, RAY_MATERIAL);
      mesh.matrixAutoUpdate = false;
      mesh.matrixWorld.copy(matrix);
      out.push({ mesh, box: local.clone().applyMatrix4(matrix) });
    }
  }
  return out;
}

export class StageGround implements StageSurface {
  private readonly draws: GroundDraw[];
  private readonly raycaster = new THREE.Raycaster();
  private readonly origin = new THREE.Vector3();
  private readonly samples = new Map<string, number | null>();

  constructor(instances: StageModelInstance[]) {
    this.draws = groundDraws(instances);
    this.raycaster.firstHitOnly = true;
  }

  groundUnder(x: number, z: number, fromY: number): number | null {
    const key = `${x},${z},${fromY}`;
    const known = this.samples.get(key);
    if (known !== undefined) return known;
    const top = fromY + SURFACE_TOLERANCE;
    const candidates = this.draws
      .filter(({ box }) => x >= box.min.x && x <= box.max.x && z >= box.min.z && z <= box.max.z && box.min.y <= top)
      .map(({ mesh }) => mesh);
    this.raycaster.set(this.origin.set(x, top, z), DOWN);
    const hit = candidates.length ? this.raycaster.intersectObjects(candidates, false)[0] : undefined;
    const ground = hit ? hit.point.y : null;
    this.samples.set(key, ground);
    return ground;
  }
}
