"""Cameras of the stage page: a clip of a game camera table, or shots written in the stage spec
with the same fields as a camera table row (so a chosen camera can be written into the table as is).

Either form (JSON):

    {"table": camera table .vgsht2, "clip": "0x...", "start": clip frame at scene frame 0,
     "origin_height": h}
    {"label": text, "origin_height": h, "shots": [shot, ...]}

A shot (one table row; look-at origin 2 = the unit, orientation 3 = the unit's facing, no distance
scale, no roll):

    frames     its length; 0 = forever (the last shot only)
    ease       easing of every channel and of the look-at: linear, in, out, in_out,
               in_out_slow_start, in_out_slow_end (kernels 0, 1, 2, 6, 7, 8 of sub_14030B900;
               authored table modes 1, 2, 3, 4, 5, 6)
    look_at    {"from": point, "to": point}: [right, up, forward] from the camera origin
    yaw        degrees; 0 = the eye in front of the look-at, + = toward the unit's right
    pitch      degrees; negative = the eye above the look-at
    distance   eye to look-at
    fov        vertical field of view, degrees
    Every channel is {"from": v, "to": v} (eased over the shot) or {"from": v, "rate": r} (r a
    frame, constant; the table's rate form). In a shot that lasts forever every channel is a rate or
    has to == from, and the look-at does not move.

The camera's unit origin is not the feet: sub_140645860 adds the unit's local vector at +0x430 (and
characterparam 0x38FDFC10 / 0x4FFACC86 / 0xD6F39D3C) to its position. Over all 1169 clips of
02winlose.vgsht2 the last shot's look-at height has a median of 1.0 (mostly -2 .. 5), so the
origin sits near the body centre; 10 (the CENTER_RT bind height of the humanoid skeletons) frames
the clips as authored. `origin_height` states it in the spec; the tool does not guess it.
Roll is not applied, like the camera table editor.
"""

from __future__ import annotations

import base64
import math
import re
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from . import camera_clip
from .model import SpecError
from .spec import _Node

EASES = {"linear": 0, "in": 1, "out": 2, "in_out": 6, "in_out_slow_start": 7, "in_out_slow_end": 8}
UNIT_ORIGIN = 2
UNIT_FACING = 3
PITCH_LIMIT = 85.0


@dataclass(frozen=True)
class StageCamera:
    label: str
    shots: list[camera_clip.Shot]
    start: int
    origin_height: float


def _channel(node: _Node, key: str, ease: int, angle: bool, forever: bool) -> camera_clip.Channel:
    channel = node.child(key)
    scale = math.radians(1.0) if angle else 1.0
    start = channel.number("from")
    if ("to" in channel.data) == ("rate" in channel.data):
        raise SpecError(f"{channel.path}: give exactly one of to or rate")
    if "rate" in channel.data:
        rate = channel.number("rate") * scale
        result = camera_clip.Channel(v1_authored=False, v0=start * scale, v1=start * scale, v2=rate, v3=rate,
                                     ease=ease, nan_v0=False)
    else:
        end = channel.number("to")
        if forever and end != start:
            raise SpecError(f"{channel.path}: a shot that lasts forever cannot ease to a new value (use rate)")
        result = camera_clip.Channel(v1_authored=True, v0=start * scale, v1=end * scale, v2=0.0, v3=0.0,
                                     ease=ease, nan_v0=False)
    channel.close()
    return result


def _shot(node: _Node, last: bool) -> camera_clip.Shot:
    frames = node.integer("frames", minimum=0)
    forever = frames == 0
    if forever and not last:
        raise SpecError(f"{node.where('frames')}: only the last shot can last forever (0)")
    ease = EASES[node.choice("ease", tuple(EASES))]
    look = node.child("look_at")
    look_from, look_to = look.point("from"), look.point("to")
    look.close()
    if forever and look_from != look_to:
        raise SpecError(f"{look.path}: the look-at of a shot that lasts forever cannot move")
    pitch = _channel(node, "pitch", ease, True, forever)
    for value in (pitch.v0, pitch.v1):
        if abs(math.degrees(value)) > PITCH_LIMIT:
            raise SpecError(f"{node.where('pitch')}: keep pitch within +-{PITCH_LIMIT:g} degrees")
    shot = camera_clip.Shot(
        duration=float(frames), first_shot=0, position_target=UNIT_ORIGIN, orientation_target=UNIT_FACING,
        frame_mode=0, distance_scale=0, offset_start=look_from, offset_end=look_to, offset_ease=ease,
        pitch=pitch, yaw=_channel(node, "yaw", ease, True, forever),
        distance=_channel(node, "distance", ease, False, forever),
        roll=camera_clip.Channel(v1_authored=True, v0=0.0, v1=0.0, v2=0.0, v3=0.0, ease=ease, nan_v0=False),
        field_of_view=_channel(node, "fov", ease, False, forever),
    )
    node.close()
    return shot


def load_camera(raw: object, where: str, base: Path) -> StageCamera:
    node = _Node(raw, where)
    origin_height = node.number("origin_height")
    if "shots" in node.data:
        items = node.items("shots")
        shots = [_shot(_Node(item, f"{node.where('shots')}[{index}]"), index == len(items) - 1)
                 for index, item in enumerate(items)]
        camera = StageCamera(label=node.text("label"), shots=shots, start=0, origin_height=origin_height)
        node.close()
        return camera
    clip_text = node.text("clip")
    if not re.fullmatch(r"0x[0-9A-Fa-f]{8}", clip_text):
        raise SpecError(f"{node.where('clip')}: expected a hash like 0x54EDDD08")
    table = (base / node.text("table")).resolve()
    if not table.is_file():
        raise SpecError(f"{node.where('table')}: {table} does not exist")
    try:
        shots = camera_clip.clip_shots(camera_clip.read_table(table), int(clip_text, 16))
    except camera_clip.CameraClipError as error:
        raise SpecError(f"{node.path}: {error}") from error
    camera = StageCamera(label=f"{table.name} 0x{int(clip_text, 16):08X}", shots=shots,
                         start=node.integer("start", minimum=0), origin_height=origin_height)
    node.close()
    return camera


def _b64(array: np.ndarray) -> str:
    return base64.b64encode(np.ascontiguousarray(array, dtype="<f4").tobytes()).decode("ascii")


@dataclass(frozen=True)
class CameraFrames:
    eye: np.ndarray  # (frames, 3) engine axes, origin lifted
    target: np.ndarray  # (frames, 3)
    fov: np.ndarray  # (frames,) vertical, degrees
    shot: np.ndarray  # (frames,) shot index


def camera_frames(camera: StageCamera, frame_count: int) -> CameraFrames:
    """Eye, look-at and field of view on every scene frame."""
    eyes, targets, fovs, shots = [], [], [], []
    for frame in range(frame_count):
        try:
            pose = camera_clip.evaluate(camera.shots, camera.start + frame)
        except camera_clip.CameraClipError as error:
            raise SpecError(f"camera {camera.label}: {error}") from error
        eyes.append(camera_clip.to_engine(pose.eye))
        targets.append(camera_clip.to_engine(pose.look_at))
        fovs.append(pose.field_of_view)
        shots.append(pose.shot)
    # Every origin (unit, target, their midpoint) is at the same height, so the camera moves up whole.
    lift = np.array([0.0, camera.origin_height, 0.0])
    return CameraFrames(np.array(eyes) + lift, np.array(targets) + lift, np.array(fovs), np.array(shots))


def camera_payload(camera: StageCamera, frame_count: int) -> dict[str, object]:
    frames = camera_frames(camera, frame_count)
    return {
        "label": camera.label,
        "eye": _b64(frames.eye),
        "target": _b64(frames.target),
        "fov": _b64(frames.fov),
        "shot": base64.b64encode(frames.shot.astype("<u1").tobytes()).decode("ascii"),
    }
