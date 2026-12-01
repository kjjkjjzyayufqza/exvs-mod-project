"""Blender side of blend_bridge.py import: sample every bone of the unit's armature on every frame
of the scene range and save engine-space world matrices.

    blender --background <in.blend> --python read_blend.py -- <out.npz>

The armature is the one build_blend.py made (custom property `exvs_frames`). Pose matrices are read
in armature space (= engine space), so moving the armature object itself has no effect; each is
turned back to the SSBH bone axes with the bone's `exvs_correction`. Constraints, IK and drivers
are included because the evaluated pose is sampled, not the keys.
"""

import sys
from pathlib import Path

import bpy
import numpy as np

SUCCESS = "EXVS_READ_OK"


def main() -> None:
    argv = sys.argv[sys.argv.index("--") + 1:]
    if len(argv) != 1:
        raise SystemExit("usage: blender --background <in.blend> --python read_blend.py -- <out.npz>")
    output = Path(argv[0])
    armatures = [obj for obj in bpy.data.objects if obj.type == "ARMATURE" and "exvs_frames" in obj]
    if len(armatures) != 1:
        raise SystemExit(f"expected one armature made by build_blend.py, found {len(armatures)}")
    armature = armatures[0]
    scene = bpy.context.scene
    names = [bone.name for bone in armature.data.bones]
    missing = [name for name in names if "exvs_correction" not in armature.data.bones[name]]
    if missing:
        raise SystemExit(f"bones without exvs_correction (added in Blender?): {missing}")
    inverse = np.array([np.linalg.inv(np.array(armature.data.bones[name]["exvs_correction"]).reshape(4, 4))
                        for name in names])
    frames = range(scene.frame_start, scene.frame_end + 1)
    worlds = np.empty((len(frames), len(names), 4, 4))
    for row, frame in enumerate(frames):
        scene.frame_set(frame)
        for column, name in enumerate(names):
            worlds[row, column] = np.array(armature.pose.bones[name].matrix) @ inverse[column]
    np.savez(output, names=np.array(names), worlds=worlds, fps=scene.render.fps,
             frame_start=scene.frame_start, frame_end=scene.frame_end)
    print(f"{SUCCESS} bones {len(names)} frames {len(frames)} ({scene.frame_start} .. {scene.frame_end})")


main()
