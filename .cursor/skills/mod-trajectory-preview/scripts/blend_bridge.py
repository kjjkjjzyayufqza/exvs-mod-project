"""Hand the stage body to Blender for hand keying, and bring the keyed motion back.

    python blend_bridge.py export <stage.json> -o <name>.blend [--blender <blender.exe>]
    python blend_bridge.py import <name>.blend --stage <stage.json> -o <name>.anim.json [--blender ...]
    python blend_bridge.py game <name>.anim.json --skeleton <body>.nusktb -o <clip>.nuanmb [--converter ...]

export: the stage spec's body (skeleton, skinned meshes, rigid parts such as hands and head, and its
motion over the trajectory spec's stat_frames, pose layer and time map included) becomes an
armature with every animated bone keyed on every frame (blender/build_blend.py). Members and
cameras are not exported. Open the file in Blender 5.1.

import: every bone of the edited armature is sampled on every frame of the scene range
(blender/read_blend.py) and written as a clip in exvs2-json's nuanmb inspect layout: one Transform
track per bone whose local transform differs from its bind pose on some frame, in the skeleton's
own axes. Scene frame start .. end become clip frames 0 .. n-1. A motion file with
{"anim": <that file>, "clip": [[0, 0], [n-1, n-1]], "pose": null} plays it in the stage page and
in bone_path.py. It is a preview clip, not a game file.

game: an imported clip becomes a game .nuanmb for the body whose skeleton (.nusktb) the stage used.
The repo motion writer does the encoding (docs/nuanmb-exvs2-import-in-game-layout.md: stock
channel layout, indexed multi-frame keys, every n-th frame keyed past 256 frames, no ATH_* helper
tracks since the body's .nuhlpb drives them) through the unit-port converter's `motion` command
(local-note/mbon-unit-port/model-port). Bones without a track keep their rest pose. The written
file is read back with exvs2_json and must hold the clip's frame count.

Blender is run in the background with --factory-startup; the default path is the standard
Blender 5.1 install (the version the project's FBX compose uses).
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

from trajlib.model import SpecError
from trajlib.skeleton import SkeletonError, world_matrices
from trajlib.stage import load_stage

SCRIPTS = Path(__file__).resolve().parent / "blender"
DEFAULT_BLENDER = Path(r"C:\Program Files\Blender Foundation\Blender 5.1\blender.exe")
REPO = Path(__file__).resolve().parents[4]
DEFAULT_CONVERTER = REPO / "src-tauri" / "target" / "debug" / "mbon_unit_model.exe"
EXVS2_JSON = REPO / "src-tauri" / "target" / "debug" / "exvs2_json.exe"
CHANGED = 1e-5


def _run_blender(blender: Path, arguments: list[str], marker: str) -> str:
    if not blender.is_file():
        raise SystemExit(f"Blender not found at {blender} (pass --blender)")
    result = subprocess.run([str(blender), "--background", "--factory-startup", *arguments],
                            capture_output=True, text=True, encoding="utf-8", errors="replace")
    lines = [line for line in result.stdout.splitlines() if line.startswith(marker)]
    if result.returncode != 0 or not lines:
        tail = "\n".join((result.stdout + result.stderr).splitlines()[-25:])
        raise SystemExit(f"Blender failed (exit {result.returncode}):\n{tail}")
    return lines[-1]


def _locals(worlds: np.ndarray, parents: list[int | None]) -> np.ndarray:
    """(frames, bones, 4, 4) local matrices from world matrices."""
    result = worlds.copy()
    for index, parent in enumerate(parents):
        if parent is not None:
            result[:, index] = np.linalg.inv(worlds[:, parent]) @ worlds[:, index]
    return result


def export(stage_path: Path, output: Path, blender: Path) -> None:
    stage = load_stage(stage_path)
    body = stage.body
    skeleton = body.skeleton
    if body.motion is None:
        raise SystemExit(f"{stage_path}: body.motion is null, there is no motion to key")
    frames = stage.trajectory.figure.stat_frames
    bones = skeleton["bones"]
    names = [bone["name"] for bone in bones]
    parents = [bone["parent_index"] for bone in bones]
    bind, _ = world_matrices(skeleton, None, 0)
    worlds = np.stack([body.motion.world(skeleton, frame) for frame in range(frames)])
    bind_locals = _locals(bind[None], parents)[0]
    animated = np.abs(_locals(worlds, parents) - bind_locals[None]).max(axis=(0, 2, 3)) > CHANGED
    arrays: dict[str, np.ndarray] = {
        "parents": np.array([-1 if parent is None else parent for parent in parents]),
        "bind": bind, "worlds": worlds, "animated": animated,
    }
    meshes = []
    for item, part_bone in [(item, None) for item in body.meshes] + list(body.parts):
        index = len(meshes)
        positions = item.positions
        if part_bone is not None:
            # A rigid part follows its bone: put its vertices where the bone's bind pose holds them.
            matrix = bind[names.index(part_bone)]
            positions = positions @ matrix[:3, :3].T + matrix[:3, 3]
        arrays[f"mesh{index}_positions"] = positions
        arrays[f"mesh{index}_indices"] = item.indices
        arrays[f"mesh{index}_joints"] = item.joints if part_bone is None else np.zeros_like(item.joints)
        weights = item.weights if part_bone is None else np.pad(np.ones((len(positions), 1)), ((0, 0), (0, 3)))
        arrays[f"mesh{index}_weights"] = weights
        name = item.name if part_bone is None else f"part_{part_bone}_{item.name}"
        meshes.append({"name": name, "bones": list(item.bones) if part_bone is None else [part_bone]})
    manifest = {"bones": names, "frames": frames, "fps": stage.trajectory.scene.fps, "meshes": meshes,
                "armature": "body", "action": f"{output.stem}_motion", "stage": str(stage_path.resolve())}
    with tempfile.TemporaryDirectory(prefix="blend_bridge_") as folder:
        package = Path(folder)
        (package / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        np.savez(package / "arrays.npz", **arrays)
        print(_run_blender(blender, ["--python", str(SCRIPTS / "build_blend.py"), "--", str(package),
                                     str(output.resolve())], "EXVS_BLEND_OK"))
    print(f"wrote {output} ({int(animated.sum())} animated bones keyed on {frames} frames)")


def _quaternion(rotation: np.ndarray) -> list[float]:
    """x, y, z, w of a 3x3 rotation (Shepperd's method)."""
    m = rotation
    trace = np.trace(m)
    if trace > 0:
        s = np.sqrt(trace + 1.0) * 2
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, 0.25 * s]
    elif m[0, 0] > m[1, 1] and m[0, 0] > m[2, 2]:
        s = np.sqrt(1.0 + m[0, 0] - m[1, 1] - m[2, 2]) * 2
        q = [0.25 * s, (m[0, 1] + m[1, 0]) / s, (m[0, 2] + m[2, 0]) / s, (m[2, 1] - m[1, 2]) / s]
    elif m[1, 1] > m[2, 2]:
        s = np.sqrt(1.0 + m[1, 1] - m[0, 0] - m[2, 2]) * 2
        q = [(m[0, 1] + m[1, 0]) / s, 0.25 * s, (m[1, 2] + m[2, 1]) / s, (m[0, 2] - m[2, 0]) / s]
    else:
        s = np.sqrt(1.0 + m[2, 2] - m[0, 0] - m[1, 1]) * 2
        q = [(m[0, 2] + m[2, 0]) / s, (m[1, 2] + m[2, 1]) / s, 0.25 * s, (m[1, 0] - m[0, 1]) / s]
    return [float(v) for v in q]


def _transform(local: np.ndarray) -> dict[str, object]:
    scale = np.linalg.norm(local[:3, :3], axis=0)
    return {"translation": [float(v) for v in local[:3, 3]],
            "rotation": _quaternion(local[:3, :3] / scale[None, :]),
            "scale": [float(v) for v in scale], "compensate_scale": 0.0}


def import_blend(blend: Path, stage_path: Path, output: Path, blender: Path) -> None:
    skeleton = load_stage(stage_path).body.skeleton
    bones = skeleton["bones"]
    names = [bone["name"] for bone in bones]
    parents = [bone["parent_index"] for bone in bones]
    with tempfile.TemporaryDirectory(prefix="blend_bridge_") as folder:
        sampled = Path(folder) / "sampled.npz"
        print(_run_blender(blender, [str(blend.resolve()), "--python", str(SCRIPTS / "read_blend.py"), "--",
                                     str(sampled)], "EXVS_READ_OK"))
        with np.load(sampled) as data:
            blender_names = [str(name) for name in data["names"]]
            blender_worlds = data["worlds"]
    missing = sorted(set(names) - set(blender_names))
    extra = sorted(set(blender_names) - set(names))
    if missing or extra:
        raise SystemExit(f"{blend}: the armature's bones differ from the skeleton (missing {missing}, extra {extra})")
    order = [blender_names.index(name) for name in names]
    worlds = blender_worlds[:, order]
    bind, _ = world_matrices(skeleton, None, 0)
    bind_locals = _locals(bind[None], parents)[0]
    locals_ = _locals(worlds, parents)
    changed = np.abs(locals_ - bind_locals[None]).max(axis=(0, 2, 3)) > CHANGED
    flags = {"override_translation": False, "override_rotation": False, "override_scale": False,
             "override_compensate_scale": False}
    nodes = [{"name": names[index],
              "tracks": [{"name": "Transform", "transform_flags": flags,
                          "values": {"Transform": [_transform(locals_[frame, index]) for frame in range(len(worlds))]}}]}
             for index in np.flatnonzero(changed)]
    document = {"detectedType": "nuanmb", "source": f"blend_bridge import of {blend.name} (preview clip)",
                "data": {"final_frame_index": len(worlds) - 1, "frame_count": len(worlds),
                         "groups": [{"group_type": "Transform", "nodes": nodes}]}}
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(document), encoding="utf-8", newline="\n")
    print(f"wrote {output} ({len(nodes)} animated bones, {len(worlds)} frames)")


def _clip_nodes(anim: Path) -> tuple[list[str], list[list[dict]]]:
    """Bone names and, per frame, each bone's local transform of an imported clip."""
    document = json.loads(anim.read_text(encoding="utf-8"))
    data = document.get("data", {})
    groups = [group for group in data.get("groups", []) if group.get("group_type") == "Transform"]
    if document.get("detectedType") != "nuanmb" or len(groups) != 1:
        raise SpecError(f"{anim}: expected a clip written by `blend_bridge.py import`")
    frame_count = data["frame_count"]
    names, tracks = [], []
    for node in groups[0]["nodes"]:
        if len(node["tracks"]) != 1:
            raise SpecError(f"{anim}: bone {node['name']} has {len(node['tracks'])} tracks, expected 1")
        values = node["tracks"][0]["values"]["Transform"]
        if len(values) != frame_count:
            raise SpecError(f"{anim}: bone {node['name']} has {len(values)} frames, the clip {frame_count}")
        names.append(node["name"])
        tracks.append(values)
    frames = [[{"t": track[frame]["translation"], "r": track[frame]["rotation"], "s": track[frame]["scale"]}
               for track in tracks] for frame in range(frame_count)]
    return names, frames


def game_clip(anim: Path, skeleton: Path, output: Path, converter: Path) -> None:
    for tool in (converter, EXVS2_JSON):
        if not tool.is_file():
            raise SystemExit(f"{tool} not found (build it first)")
    if not skeleton.is_file() or skeleton.suffix.lower() != ".nusktb":
        raise SystemExit(f"{skeleton}: expected the body's .nusktb")
    names, frames = _clip_nodes(anim)
    ath = [name for name in names if name.startswith("ATH_")]
    if ath:
        raise SpecError(f"{anim}: ATH_* helper bones carry tracks ({ath}); the body's .nuhlpb drives them in game")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="blend_bridge_game_") as folder:
        decoded = Path(folder) / "clip.json"
        decoded.write_text(json.dumps({"source": str(anim), "bones": names, "frames": frames}), encoding="utf-8")
        plan = Path(folder) / "plan.json"
        plan.write_text(json.dumps({"clips": [{"input": str(decoded), "skeleton": str(skeleton.resolve()),
                                               "output": str(output.resolve()), "omitAth": True,
                                               "additive": False}]}), encoding="utf-8")
        result = subprocess.run([str(converter), "motion", str(plan)], capture_output=True, text=True,
                                encoding="utf-8", errors="replace")
        if result.returncode != 0:
            raise SystemExit(f"converter failed: {(result.stderr or result.stdout)[-2000:]}")
    inspect = subprocess.run([str(EXVS2_JSON), "inspect", str(output), "--type", "nuanmb"], capture_output=True,
                             text=True, encoding="utf-8", errors="replace")
    if inspect.returncode != 0:
        raise SystemExit(f"exvs2_json cannot read {output}: {(inspect.stderr or inspect.stdout)[-1000:]}")
    written = json.loads(inspect.stdout)["data"]
    if round(written["final_frame_index"]) + 1 != len(frames):
        raise SystemExit(f"{output}: final frame {written['final_frame_index']} written for {len(frames)} frames")
    tracked = sorted(node["name"] for group in written["groups"] if group["group_type"] == "Transform"
                     for node in group["nodes"])
    print(f"wrote {output} ({len(frames)} frames, {len(names)} keyed bones, {len(tracked)} Transform tracks)")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("export", "import", "game"))
    parser.add_argument("source", type=Path, help="stage spec (export), .blend (import) or .anim.json (game)")
    parser.add_argument("--stage", type=Path, help="import: the stage spec whose skeleton the .blend carries")
    parser.add_argument("--skeleton", type=Path, help="game: the body's .nusktb")
    parser.add_argument("-o", "--output", type=Path, required=True)
    parser.add_argument("--blender", type=Path, default=DEFAULT_BLENDER)
    parser.add_argument("--converter", type=Path, default=DEFAULT_CONVERTER)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    try:
        if args.command == "export":
            export(args.source, args.output, args.blender)
        elif args.command == "import":
            if args.stage is None:
                parser.error("import needs --stage <stage.json>")
            import_blend(args.source, args.stage, args.output, args.blender)
        else:
            if args.skeleton is None:
                parser.error("game needs --skeleton <body>.nusktb")
            game_clip(args.source, args.skeleton, args.output, args.converter)
    except (SpecError, SkeletonError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
