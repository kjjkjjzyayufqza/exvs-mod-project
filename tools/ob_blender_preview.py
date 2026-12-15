"""Build a separate Blender preview from one exported OB pose or action."""

import json
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def load(root, relative):
    path = (root / relative).resolve(strict=True)
    if not path.is_relative_to(root / "FBX") or path.suffix.lower() != ".fbx":
        raise ValueError("Expected an FBX from this export")
    before = set(bpy.context.scene.objects)
    native = "fbx_import" in dir(bpy.ops.wm)
    if native:
        bpy.ops.wm.fbx_import(filepath=str(path))
    else:
        bpy.ops.import_scene.fbx(filepath=str(path), use_image_search=False)
    objects = set(bpy.context.scene.objects) - before
    armature, = [obj for obj in objects if obj.type == "ARMATURE"]
    if not native:
        # Legacy FBX import silently locks translation on connected bones.
        bpy.context.view_layer.objects.active = armature
        bpy.ops.object.mode_set(mode="EDIT")
        for bone in armature.data.edit_bones:
            bone.use_connect = False
        bpy.ops.object.mode_set(mode="OBJECT")
    armature.name = path.stem
    armature.hide_set(True)
    return armature, objects


def bone_world(armature, bone):
    return armature.matrix_world @ armature.pose.bones[bone].matrix


def assemble(root, layout):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    body, _ = load(root, layout["body"])
    # Blender can change the scene rate on each import. Frame bounds come
    # only from the host action, never from a static or shorter attachment.
    action = body.animation_data and body.animation_data.action
    start, end = map(round, action.frame_range) if action else (1, 1)
    nodes = [body]
    mounts = []
    for entry in layout["mounts"]:
        host = nodes[entry["parent"]]
        guest, objects = load(root, entry["path"])
        nodes.append(guest)
        pivot = bpy.data.objects.new("Mount " + entry["hostBone"], None)
        scene.collection.objects.link(pivot)
        pivot.rotation_mode = "QUATERNION"
        pivot.empty_display_size = 0.03
        pivot.hide_set(True)
        for obj in objects:
            if obj.parent is None:
                obj.parent = pivot
        mounts.append((host, guest, pivot, entry))
    scene.render.fps = 60
    scene.render.fps_base = 1
    scene.frame_start, scene.frame_end = start, end

    # Bake parent-first. The guest action may animate its own anchor.
    # Remove the pivot from its current world matrix before solving.
    for frame in range(start, end + 1):
        scene.frame_set(frame)
        solved = {}
        for host, guest, pivot, entry in mounts:
            target = bone_world(host, entry["hostBone"])
            if host in solved:
                target = solved[host] @ target
            current = bone_world(guest, entry["guestBone"])
            local = pivot.matrix_world.inverted() @ current
            correction = target @ local.inverted()
            solved[guest] = correction @ pivot.matrix_world.inverted()
            location, rotation, scale = correction.decompose()
            if pivot.rotation_quaternion.dot(rotation) < 0:
                rotation.negate()
            pivot.location, pivot.rotation_quaternion, pivot.scale = location, rotation, scale
            if action:
                for prop in ("location", "rotation_quaternion", "scale"):
                    pivot.keyframe_insert(data_path=prop, frame=frame)

    scene.frame_set(start)
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = None
    corners = [obj.matrix_world @ Vector(corner) for obj in scene.objects
               if obj.type == "MESH" for corner in obj.bound_box]
    low = Vector(map(min, zip(*corners)))
    high = Vector(map(max, zip(*corners)))
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                view = area.spaces.active
                view.shading.color_type = "TEXTURE"
                view.overlay.show_overlays = False
                region = view.region_3d
                region.view_rotation = Vector((0.45, 1, 0.25)).to_track_quat("Z", "Y")
                region.view_location = (high + low) / 2
                region.view_distance = max((high - low).length * 1.25, 0.01)
    for image in bpy.data.images:
        if image.source == "FILE" and image.has_data and not image.packed_file:
            image.pack()


if __name__ == "__main__":
    spec, directory = sys.argv[sys.argv.index("--") + 1:]
    root = Path(directory).resolve(strict=True)
    target = root / "Preview.blend"
    if target.exists():
        raise FileExistsError(target)
    assemble(root, json.loads(Path(spec).read_text(encoding="utf-8-sig")))
    if "FINISHED" not in bpy.ops.wm.save_as_mainfile(filepath=str(target), compress=True):
        raise RuntimeError("Preview save failed")
    print(json.dumps({"ok": True}))
