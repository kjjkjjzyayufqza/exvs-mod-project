"""Blender side of blend_bridge.py export: build the unit's armature, skinned meshes and baked motion
from a package directory, then save a .blend.

    blender --background --factory-startup --python build_blend.py -- <package_dir> <out.blend>

The package (written by blend_bridge.py) holds engine-space data (Y up, Z the unit's front, X its
left). Everything hangs under one empty turned +90 degrees about X, so Blender shows the unit
upright facing -Y (the front view looks at its face). Armature space is engine space.

Bones are built head at the bind position, tail toward the main child, so they read well in
Blender; each bone keeps the rotation from its SSBH bind matrix to its Blender rest matrix as the
custom property `exvs_correction` (row-major 4x4), which read_blend.py uses to give back exact
engine matrices.
"""

import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix

HELPER_PREFIXES = ("ATH_", "PHX_")
MIN_BONE_LENGTH = 0.25
LEAF_LENGTH = 0.5
SUCCESS = "EXVS_BLEND_OK"


def _args() -> tuple[Path, Path]:
    argv = sys.argv[sys.argv.index("--") + 1:]
    if len(argv) != 2:
        raise SystemExit("usage: blender --background --python build_blend.py -- <package_dir> <out.blend>")
    return Path(argv[0]), Path(argv[1])


def _normalized(matrix: np.ndarray) -> np.ndarray:
    result = matrix.copy()
    result[:3, :3] = matrix[:3, :3] / np.linalg.norm(matrix[:3, :3], axis=0)[None, :]
    return result


def _bone_tails(names: list[str], parents: np.ndarray, bind: np.ndarray) -> np.ndarray:
    """Tail of every bone: toward its first non-helper child, else along its parent's direction."""
    heads = bind[:, :3, 3]
    tails = np.empty_like(heads)
    children: dict[int, list[int]] = {}
    for index, parent in enumerate(parents):
        if parent >= 0:
            children.setdefault(int(parent), []).append(index)
    for index, name in enumerate(names):
        target = None
        for child in children.get(index, []):
            if names[child].startswith(HELPER_PREFIXES):
                continue
            if np.linalg.norm(heads[child] - heads[index]) > MIN_BONE_LENGTH:
                target = heads[child]
                break
        if target is not None:
            tails[index] = target
            continue
        parent = int(parents[index])
        direction = np.array([0.0, 1.0, 0.0])
        if parent >= 0:
            step = tails[parent] - heads[parent]
            if np.linalg.norm(step) > 1e-9:
                direction = step / np.linalg.norm(step)
        tails[index] = heads[index] + direction * LEAF_LENGTH
    return tails


def _build_armature(root, manifest: dict, arrays) -> tuple[bpy.types.Object, np.ndarray, np.ndarray]:
    names = manifest["bones"]
    parents = arrays["parents"]
    bind = arrays["bind"]
    data = bpy.data.armatures.new(manifest["armature"])
    armature = bpy.data.objects.new(manifest["armature"], data)
    bpy.context.scene.collection.objects.link(armature)
    armature.parent = root
    bpy.context.view_layer.objects.active = armature
    bpy.ops.object.mode_set(mode="EDIT")
    tails = _bone_tails(names, parents, bind)
    for index, name in enumerate(names):
        bone = data.edit_bones.new(name)
        bone.head = bind[index, :3, 3].tolist()
        bone.tail = tails[index].tolist()
        bone.align_roll(_normalized(bind[index])[:3, 2].tolist())
    for index, name in enumerate(names):
        parent = int(parents[index])
        if parent >= 0:
            data.edit_bones[name].parent = data.edit_bones[names[parent]]
    bpy.ops.object.mode_set(mode="OBJECT")
    rest = np.array([np.array(data.bones[name].matrix_local) for name in names])
    corrections = np.array([np.linalg.inv(_normalized(bind[i])) @ rest[i] for i in range(len(names))])
    corrections[:, :3, 3] = 0.0
    for index, name in enumerate(names):
        data.bones[name]["exvs_correction"] = corrections[index].ravel().tolist()
    armature["exvs_frames"] = int(manifest["frames"])
    armature["exvs_stage"] = manifest["stage"]
    return armature, rest, corrections


def _quaternions(rotations: np.ndarray) -> np.ndarray:
    """(n, 4) w, x, y, z of (n, 3, 3) rotations, sign-continuous along n."""
    result = np.array([list(Matrix(rotation.tolist()).to_quaternion()) for rotation in rotations])
    for i in range(1, len(result)):
        if np.dot(result[i], result[i - 1]) < 0:
            result[i] = -result[i]
    return result


def _bake_motion(armature, manifest: dict, arrays, rest: np.ndarray, corrections: np.ndarray) -> int:
    names = manifest["bones"]
    parents = arrays["parents"]
    worlds = arrays["worlds"]
    frames = worlds.shape[0]
    pose = worlds @ corrections[None]  # (frames, bones, 4, 4) armature-space pose matrices
    armature.animation_data_create()
    action = bpy.data.actions.new(manifest["action"])
    armature.animation_data.action = action
    frame_numbers = np.arange(frames, dtype=float)
    keyed = 0
    for index in np.flatnonzero(arrays["animated"]):
        name = names[index]
        parent = int(parents[index])
        rest_local = rest[index] if parent < 0 else np.linalg.inv(rest[parent]) @ rest[index]
        pose_local = pose[:, index] if parent < 0 else np.linalg.inv(pose[:, parent]) @ pose[:, index]
        basis = np.linalg.inv(rest_local)[None] @ pose_local
        scale = np.linalg.norm(basis[:, :3, :3], axis=1)
        channels = {
            "location": basis[:, :3, 3],
            "rotation_quaternion": _quaternions(basis[:, :3, :3] / scale[:, None, :]),
            "scale": scale,
        }
        armature.pose.bones[name].rotation_mode = "QUATERNION"
        for path, values in channels.items():
            for component in range(values.shape[1]):
                curve = action.fcurve_ensure_for_datablock(armature, f'pose.bones["{name}"].{path}',
                                                           index=component, group_name=name)
                curve.keyframe_points.add(frames)
                curve.keyframe_points.foreach_set("co", np.column_stack([frame_numbers, values[:, component]]).ravel())
                for point in curve.keyframe_points:
                    point.interpolation = "LINEAR"
                curve.update()
        keyed += 1
    return keyed


def _build_meshes(armature, manifest: dict, arrays) -> int:
    for index, item in enumerate(manifest["meshes"]):
        positions = arrays[f"mesh{index}_positions"]
        triangles = arrays[f"mesh{index}_indices"].reshape(-1, 3)
        joints = arrays[f"mesh{index}_joints"]
        weights = arrays[f"mesh{index}_weights"]
        mesh = bpy.data.meshes.new(item["name"])
        mesh.from_pydata(positions.tolist(), [], triangles.tolist())
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        mesh.update()
        obj = bpy.data.objects.new(item["name"], mesh)
        bpy.context.scene.collection.objects.link(obj)
        obj.parent = armature
        for slot, bone in enumerate(item["bones"]):
            group = obj.vertex_groups.new(name=bone)
            mask = joints == slot
            vertices, columns = np.nonzero(mask & (weights > 0))
            for weight in np.unique(weights[vertices, columns]):
                chosen = vertices[weights[vertices, columns] == weight]
                group.add(chosen.tolist(), float(weight), "REPLACE")
        modifier = obj.modifiers.new("Armature", "ARMATURE")
        modifier.object = armature
    return len(manifest["meshes"])


def main() -> None:
    package, output = _args()
    manifest = json.loads((package / "manifest.json").read_text(encoding="utf-8"))
    arrays = np.load(package / "arrays.npz")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = int(manifest["fps"])
    scene.frame_start = 0
    scene.frame_end = int(manifest["frames"]) - 1
    root = bpy.data.objects.new("EXVS_ROOT (engine Y-up)", None)
    scene.collection.objects.link(root)
    root.rotation_euler = (math.pi / 2, 0.0, 0.0)
    armature, rest, corrections = _build_armature(root, manifest, arrays)
    keyed = _bake_motion(armature, manifest, arrays, rest, corrections)
    meshes = _build_meshes(armature, manifest, arrays)
    scene.frame_set(0)
    output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(output), compress=True)
    print(f"{SUCCESS} bones {len(manifest['bones'])} keyed {keyed} meshes {meshes} frames {manifest['frames']}")


main()
