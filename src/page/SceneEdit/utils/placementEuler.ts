import * as THREE from "three";

/**
 * Euler order of Over Boost stage placements (`VDK_ROTATION_X/Y/Z`, degrees).
 *
 * OB turns the three angles into `XMQuaternionMultiply(XMQuaternionMultiply(qx, qy), qz)`
 * (`vsac27_Release.exe` 0x14013DD10, order 0, used by OBJECT, SKY, PROP and EFFECT rows):
 * X is applied first, then Y, then Z, so R = Rz * Ry * Rx on column vectors. That is
 * three.js order "ZYX"; the three.js default "XYZ" (Rx * Ry * Rz) only agrees for rows that
 * rotate about a single axis. MB and MBON compose their `obj` / `eff` lines the same way.
 */
export const PLACEMENT_EULER_ORDER: THREE.EulerOrder = "ZYX";

const DEG2RAD = Math.PI / 180;

export type PlacementEulerTuple = [number, number, number, THREE.EulerOrder];

/** Placement degrees as a three.js `rotation` prop tuple (radians plus the placement order). */
export function placementEulerTuple(rotX: number, rotY: number, rotZ: number): PlacementEulerTuple {
  return [rotX * DEG2RAD, rotY * DEG2RAD, rotZ * DEG2RAD, PLACEMENT_EULER_ORDER];
}

/** Write placement degrees into an existing three.js Euler. */
export function setPlacementEuler(target: THREE.Euler, rotX: number, rotY: number, rotZ: number): THREE.Euler {
  return target.set(rotX * DEG2RAD, rotY * DEG2RAD, rotZ * DEG2RAD, PLACEMENT_EULER_ORDER);
}

/** Placement degrees (X, Y, Z) of an object's current orientation, whatever its Euler order. */
export function placementDegreesFromObject(object: THREE.Object3D): [number, number, number] {
  const euler = new THREE.Euler().setFromQuaternion(object.quaternion, PLACEMENT_EULER_ORDER);
  return [
    THREE.MathUtils.radToDeg(euler.x),
    THREE.MathUtils.radToDeg(euler.y),
    THREE.MathUtils.radToDeg(euler.z),
  ];
}
