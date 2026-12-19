import * as THREE from "three";

// Three.js stand-ins for the chapter's objects: unit dummies (team coloured, facing +Z), text labels, the camera icon
// of a shot. Every factory returns a fresh object the caller owns (disposeObject releases it).

export const DUMMY_HEIGHT = 22;
export const TEAM_COLOURS: Record<string, number> = { player: 0x3fa7ff, ally: 0x5fd17a, enemy: 0xff5a5a };
export const COLOURS = {
  area: 0xf5c542,
  path: 0xc084fc,
  camera: 0x22d3ee,
  place: 0xff9f43,
  selection: 0xffffff,
} as const;

/** A mannequin facing +Z (its visor marks the front). */
export function createDummy(colour: number, translucent: boolean): THREE.Group {
  const group = new THREE.Group();
  const body = new THREE.MeshStandardMaterial({ color: colour, roughness: 0.6, metalness: 0.2, transparent: translucent, opacity: translucent ? 0.45 : 1 });
  const dark = new THREE.MeshStandardMaterial({ color: 0x222831, roughness: 0.8, transparent: translucent, opacity: translucent ? 0.45 : 1 });
  const box = (w: number, h: number, d: number, x: number, y: number, z: number, material = body) => {
    const mesh = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), material);
    mesh.position.set(x, y, z);
    group.add(mesh);
  };
  const H = DUMMY_HEIGHT;
  box(2.6, H * 0.45, 2.6, -2, H * 0.225, 0);
  box(2.6, H * 0.45, 2.6, 2, H * 0.225, 0);
  box(7, H * 0.32, 4.2, 0, H * 0.61, 0);
  box(2.2, H * 0.34, 2.2, -4.8, H * 0.6, 0);
  box(2.2, H * 0.34, 2.2, 4.8, H * 0.6, 0);
  box(3.6, H * 0.14, 3.4, 0, H * 0.86, 0);
  box(2.8, H * 0.05, 0.8, 0, H * 0.87, 1.9, dark);
  box(1.4, 1.4, 9, 4.8, H * 0.55, 3.6, dark);
  return group;
}

/** A filled wedge on the ground opening along +Z: the facing cue (MissionSpawnMarkers' look). */
export function createFacingWedge(colour: number, radius = 16): THREE.Mesh {
  const shape = new THREE.Shape();
  const half = THREE.MathUtils.degToRad(28);
  shape.moveTo(0, 0);
  shape.absarc(0, 0, radius, Math.PI / 2 - half, Math.PI / 2 + half, false);
  shape.lineTo(0, 0);
  const mesh = new THREE.Mesh(
    new THREE.ShapeGeometry(shape),
    new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: 0.55, side: THREE.DoubleSide, depthWrite: false }),
  );
  // Shape +Y becomes world -Z under -90 degrees about X; turn it to +Z.
  mesh.rotation.set(-Math.PI / 2, 0, Math.PI);
  mesh.position.y = 0.6;
  return mesh;
}

export function createRing(colour: number, inner: number, outer: number, opacity = 0.8): THREE.Mesh {
  const mesh = new THREE.Mesh(
    new THREE.RingGeometry(inner, outer, 48),
    new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity, side: THREE.DoubleSide, depthWrite: false }),
  );
  mesh.rotation.x = -Math.PI / 2;
  mesh.position.y = 0.5;
  return mesh;
}

/** A label that always faces the camera and keeps its size on screen. */
export function createLabel(text: string, colour: string): THREE.Sprite {
  const canvas = document.createElement("canvas");
  canvas.width = 512;
  canvas.height = 64;
  const g = canvas.getContext("2d");
  if (!g) throw new Error("no 2D canvas for a label");
  g.font = "600 30px ui-sans-serif, system-ui, sans-serif";
  const width = Math.min(canvas.width, g.measureText(text).width + 24);
  g.fillStyle = "rgba(10,14,20,0.72)";
  g.fillRect(0, 8, width, 48);
  g.fillStyle = colour;
  g.fillText(text, 12, 43);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, depthTest: false, transparent: true, sizeAttenuation: false }));
  sprite.center.set(0, 0);
  sprite.scale.set(0.24, 0.03, 1);
  sprite.renderOrder = 10;
  sprite.raycast = () => undefined;
  return sprite;
}

/** A camera body with its lens along +Z (Object3D.lookAt turns +Z toward the target) and a short frustum. */
export function createCameraIcon(colour: number, ghost: boolean): THREE.Group {
  const group = new THREE.Group();
  const material = new THREE.MeshStandardMaterial({ color: colour, roughness: 0.4, transparent: ghost, opacity: ghost ? 0.45 : 1, emissive: colour, emissiveIntensity: 0.25 });
  const body = new THREE.Mesh(new THREE.BoxGeometry(5, 4, 7), material);
  body.position.z = -1.5;
  const lens = new THREE.Mesh(new THREE.ConeGeometry(2.4, 4, 4), material);
  lens.rotation.x = -Math.PI / 2;
  lens.position.z = 3.5;
  group.add(body, lens);
  const far = 18;
  const s = Math.tan(THREE.MathUtils.degToRad(22.5)) * far;
  const corners = [new THREE.Vector3(-s * 1.6, -s, far), new THREE.Vector3(s * 1.6, -s, far), new THREE.Vector3(s * 1.6, s, far), new THREE.Vector3(-s * 1.6, s, far)];
  const points: THREE.Vector3[] = [];
  for (const corner of corners) points.push(new THREE.Vector3(0, 0, 0), corner);
  for (let i = 0; i < 4; i++) points.push(corners[i], corners[(i + 1) % 4]);
  const frustum = new THREE.LineSegments(
    new THREE.BufferGeometry().setFromPoints(points),
    new THREE.LineBasicMaterial({ color: colour, transparent: true, opacity: ghost ? 0.35 : 0.8 }),
  );
  frustum.raycast = () => undefined;
  group.add(frustum);
  return group;
}

/** Releases the geometries, materials and textures under an object. */
export function disposeObject(object: THREE.Object3D): void {
  object.traverse((child) => {
    const mesh = child as THREE.Mesh;
    if (mesh.geometry) mesh.geometry.dispose();
    const material = mesh.material as THREE.Material | THREE.Material[] | undefined;
    for (const entry of Array.isArray(material) ? material : material ? [material] : []) {
      const map = (entry as THREE.MeshBasicMaterial).map;
      if (map) map.dispose();
      entry.dispose();
    }
  });
}
