"""Body motion for previews: a clip played on a time map, with a pose layer (bones aimed at
directions, skeleton.Aim) blended in and out. Used by bone_path.py and the stage page, so the
mounts the members leave from move exactly like the drawn body.

Motion file (JSON, paths relative to it):

    {"anim": clip inspect (.nuanmb),
     "clip": [[scene_frame, clip_frame], ...],
     "pose": null | {"weight": [[scene_frame, w], ...],
                     "aims": [{"bone": name, "toward": direct child, "dir": [right, up, forward]}, ...]}}

`clip` keys rise in scene frames; between two keys the clip frame runs linearly (rounded), before
the first and after the last key it is held, so [[0, 0], [70, 0], [190, 119]] freezes the clip's
first frame for 70 frames, then plays it at normal speed and keeps its last frame. `weight` keys
(0 .. 1) blend the pose layer with a smoothstep between keys and are held outside them.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from .geometry import rfu_to_engine
from .skeleton import Aim, Matrix, SkeletonError, check_aims, final_frame, read_inspect, world_matrices


@dataclass(frozen=True)
class MotionPlan:
    anim: dict
    clip_keys: tuple[tuple[int, int], ...]
    weight_keys: tuple[tuple[int, float], ...]
    aims: tuple[Aim, ...]
    last_scene_frame: int | None = None  # a clip that is not held ends here (None: held forever)

    def clip_frame(self, scene_frame: int) -> int:
        if self.last_scene_frame is not None and scene_frame > self.last_scene_frame:
            raise SkeletonError(f"scene frame {scene_frame} is after the clip's end (scene frame "
                                f"{self.last_scene_frame}); allow holding the last frame explicitly")
        frames = [key[0] for key in self.clip_keys]
        values = [key[1] for key in self.clip_keys]
        return int(round(float(np.interp(scene_frame, frames, values))))

    def weight(self, scene_frame: int) -> float:
        if not self.weight_keys:
            return 0.0
        keys = self.weight_keys
        if scene_frame <= keys[0][0]:
            return keys[0][1]
        for (frame_a, weight_a), (frame_b, weight_b) in zip(keys, keys[1:]):
            if scene_frame <= frame_b:
                t = (scene_frame - frame_a) / (frame_b - frame_a)
                return weight_a + (weight_b - weight_a) * t * t * (3 - 2 * t)
        return keys[-1][1]

    def world(self, skeleton: dict, scene_frame: int) -> Matrix:
        worlds, _ = world_matrices(skeleton, self.anim, self.clip_frame(scene_frame), self.aims,
                                   self.weight(scene_frame))
        return worlds

    def check(self, skeleton: dict) -> None:
        check_aims(skeleton, self.aims)


def clip_plan(anim: dict, start: int, hold: bool) -> MotionPlan:
    """A clip played from clip frame `start` at normal speed (its last frame held when `hold`)."""
    final = final_frame(anim)
    if not 0 <= start <= final:
        raise SkeletonError(f"start {start} is outside the clip (0 .. {final})")
    span = final - start
    keys = ((0, start), (span, final)) if span > 0 else ((0, start),)
    return MotionPlan(anim=anim, clip_keys=keys, weight_keys=(), aims=(), last_scene_frame=None if hold else span)


def stop_plan(anim: dict, start: int, end: int) -> MotionPlan:
    """A clip played from `start` that stops on clip frame `end` and keeps showing it."""
    final = final_frame(anim)
    if not 0 <= start <= end <= final:
        raise SkeletonError(f"end {end}: must lie between start {start} and the clip's last frame {final}")
    keys = ((0, start), (end - start, end)) if end > start else ((0, start),)
    return MotionPlan(anim=anim, clip_keys=keys, weight_keys=(), aims=())


def _keys(raw: object, where: str, cast: type) -> list[tuple[int, float]]:
    if not isinstance(raw, list) or not raw:
        raise SkeletonError(f"{where}: expected a non-empty list of [scene_frame, value]")
    keys = []
    for index, item in enumerate(raw):
        if (not isinstance(item, list) or len(item) != 2 or not isinstance(item[0], int) or isinstance(item[0], bool)
                or not isinstance(item[1], (int, float)) or isinstance(item[1], bool)):
            raise SkeletonError(f"{where}[{index}]: expected [scene_frame, value]")
        if keys and item[0] <= keys[-1][0]:
            raise SkeletonError(f"{where}[{index}]: scene frames must rise")
        keys.append((item[0], cast(item[1])))
    return keys


def _aims(raw: object, where: str) -> tuple[Aim, ...]:
    if not isinstance(raw, list) or not raw:
        raise SkeletonError(f"{where}: expected a non-empty list")
    aims = []
    for index, item in enumerate(raw):
        place = f"{where}[{index}]"
        if not isinstance(item, dict) or set(item) != {"bone", "toward", "dir"}:
            raise SkeletonError(f"{place}: expected exactly bone, toward and dir")
        direction = item["dir"]
        if (not isinstance(direction, list) or len(direction) != 3
                or not all(isinstance(v, (int, float)) and not isinstance(v, bool) for v in direction)):
            raise SkeletonError(f"{place}.dir: expected [right, up, forward]")
        vector = rfu_to_engine(np.array(direction, dtype=float))
        length = float(np.linalg.norm(vector))
        if length < 1e-6:
            raise SkeletonError(f"{place}.dir: zero length")
        if not isinstance(item["bone"], str) or not isinstance(item["toward"], str):
            raise SkeletonError(f"{place}: bone and toward are bone names")
        aims.append(Aim(bone=item["bone"], toward=item["toward"], direction=vector / length))
    return tuple(aims)


def load_motion(path: Path) -> MotionPlan:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        raise SkeletonError(f"{path}: invalid JSON ({error})") from error
    if not isinstance(data, dict) or set(data) != {"anim", "clip", "pose"}:
        raise SkeletonError(f"{path}: expected exactly anim, clip and pose")
    if not isinstance(data["anim"], str):
        raise SkeletonError(f"{path}: anim is a file path")
    anim = read_inspect((path.parent / data["anim"]).resolve(), "nuanmb")
    final = final_frame(anim)
    clip_keys = [(frame, int(value)) for frame, value in _keys(data["clip"], f"{path.name}: clip", int)]
    for frame, value in clip_keys:
        if not 0 <= value <= final:
            raise SkeletonError(f"{path.name}: clip key at scene frame {frame} names clip frame {value}, "
                                f"outside 0 .. {final}")
    pose = data["pose"]
    if pose is None:
        return MotionPlan(anim=anim, clip_keys=tuple(clip_keys), weight_keys=(), aims=())
    if not isinstance(pose, dict) or set(pose) != {"weight", "aims"}:
        raise SkeletonError(f"{path.name}: pose takes exactly weight and aims")
    weight_keys = _keys(pose["weight"], f"{path.name}: pose.weight", float)
    for frame, value in weight_keys:
        if not 0.0 <= value <= 1.0:
            raise SkeletonError(f"{path.name}: pose weight {value} at scene frame {frame} is outside 0 .. 1")
    return MotionPlan(anim=anim, clip_keys=tuple(clip_keys), weight_keys=tuple(weight_keys),
                      aims=_aims(pose["aims"], f"{path.name}: pose.aims"))
