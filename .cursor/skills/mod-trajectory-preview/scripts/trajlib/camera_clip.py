"""Game camera clips (the common pack's camera tables) evaluated per frame for the stage page.

A port of the camera table editor's compile + evaluate step (src/page/TestEditor/components/
camera-table/compileCameraClip.ts and evalCameraClip.ts), which follows the OB player: the shot
compiler sub_1405DC540 / sub_1405DC150, the ticker sub_140647290 / sub_140647590, the easing
kernel sub_14030B900, the look-at origin sub_140643640 and the eye sub_140645240. Evidence:
docs/msc-research/camera-clip-bst-loader.md sections 4 and 5.

Layout as in the editor: the unit stands at the origin facing +Z, its target 150 ahead, so every
supported orientation target is the world axes. Results are in camera axes (x the unit's right,
y up, z its front); `to_engine` turns them into the model's engine axes (x the unit's left).
"""

from __future__ import annotations

import math
import struct
from dataclasses import dataclass
from pathlib import Path

HEADER_SIZE = 0x20
ENTRY_SIZE = 220
EASE_REMAP = (0, 0, 1, 2, 6, 7, 8)
PITCH_CLAMP_RAD = 1.48353
DISTANCE_FLOOR = 1e-4
DEG2RAD = math.pi / 180.0
UNIT_POSITION = (0.0, 0.0, 0.0)
TARGET_POSITION = (0.0, 0.0, 150.0)
UNIT_RADIUS = 7.0  # sub_140643D60: characterparam 0xFEADD5BE (1.0 on most units) x 7
HANDOVER_EYE = (50.0, 20.0, 50.0)
HANDOVER_FIELD_OF_VIEW = 45.0

CLIP_HASH = 0x980ABFA6
SORT_KEY = 0xE52F114D
FIRST_SHOT = 0x4AF79689
DURATION = 0x42ACFE7D
POSITION_TARGET = 0x9C5FA5E6
ORIENTATION_TARGET = 0x796CB7B3
FRAME_MODE = 0xDC16B398
DISTANCE_SCALE = 0xF7CB1B33
OFFSET_EASE = 0x37FC285F
OFFSETS = ((0xA50831E5, 0xE62932A7), (0xD20F0173, 0x912E0231), (0x4B0650C9, 0x0827538B))  # x, y, z
# (mode, v0, v1, v2, v3, degrees)
PITCH = (0xFD0C46C8, 0x215E1F85, 0xEC55CE76, 0x9DABE9FF, 0x90CAE2FB, True)
YAW = (0xC06C6F78, 0x1C3E3635, 0xD135E7C6, 0xA0CBC04F, 0xADAACB4B, True)
DISTANCE = (0xF0CF0D20, 0x749B8F0E, 0xA84CEFFB, 0xE7EEEFBF, 0xEB8FD535, False)
ROLL = (0x87CC15A8, 0x5B9E4CE5, 0x96959D16, 0xE76BBA9F, 0xEA0AB19B, True)
FIELD_OF_VIEW = (0xEA409385, 0x00836396, 0x01EE59B8, 0x7C1C4F1B, 0xAB3DFDD0, False)


class CameraClipError(ValueError):
    """The table or the clip cannot be read or evaluated."""


@dataclass(frozen=True)
class Channel:
    v1_authored: bool
    v0: float
    v1: float
    v2: float
    v3: float
    ease: int
    nan_v0: bool


@dataclass(frozen=True)
class Shot:
    duration: float
    first_shot: int
    position_target: int
    orientation_target: int
    frame_mode: int
    distance_scale: int
    offset_start: tuple[float, float, float]
    offset_end: tuple[float, float, float]
    offset_ease: int
    pitch: Channel
    yaw: Channel
    distance: Channel
    roll: Channel
    field_of_view: Channel


@dataclass(frozen=True)
class CameraPose:
    eye: tuple[float, float, float]
    look_at: tuple[float, float, float]
    field_of_view: float  # degrees
    roll: float  # radians, evaluated like the editor (the editor does not apply it)
    shot: int
    done: bool


class _Row:
    def __init__(self, raw: bytes, offsets: dict[int, int]) -> None:
        self.raw = raw
        self.offsets = offsets

    def _at(self, column: int) -> int | None:
        return self.offsets.get(column)

    def float(self, column: int) -> float:
        offset = self._at(column)
        if offset is None:
            return math.nan
        return struct.unpack_from("<f", self.raw, offset)[0]

    def uint(self, column: int) -> int:
        offset = self._at(column)
        if offset is None:
            return 0
        return struct.unpack_from("<I", self.raw, offset)[0]


def read_table(path: Path) -> list[_Row]:
    """Rows of a camera table (param binary: 32-byte header, column hashes, column specs, row ids,
    then 220-byte rows), each knowing its column offsets."""
    data = path.read_bytes()
    if len(data) < HEADER_SIZE:
        raise CameraClipError(f"{path}: too small for a camera table")
    entry_count, command_count, entry_size = struct.unpack_from("<III", data, 0x10)
    if entry_size != ENTRY_SIZE:
        raise CameraClipError(f"{path}: rows are {entry_size} bytes, a camera table has {ENTRY_SIZE}")
    hash_base = HEADER_SIZE
    spec_base = hash_base + command_count * 4
    ids_base = spec_base + command_count * 12
    rows_base = ids_base + entry_count * 4
    if rows_base + entry_count * entry_size > len(data):
        raise CameraClipError(f"{path}: rows run past the end of the file")
    offsets = {}
    for index in range(command_count):
        column = struct.unpack_from("<I", data, hash_base + index * 4)[0]
        offsets[column] = struct.unpack_from("<I", data, spec_base + index * 12)[0]
    return [_Row(data[rows_base + i * entry_size: rows_base + (i + 1) * entry_size], offsets)
            for i in range(entry_count)]


def _remap(authored: int) -> int:
    return EASE_REMAP[authored] if authored < len(EASE_REMAP) else 0


def _channel(row: _Row, columns: tuple) -> Channel:
    mode, c0, c1, c2, c3, degrees = columns
    a0, a1, a2, a3 = (row.float(c) for c in (c0, c1, c2, c3))

    def convert(value: float, fallback: float) -> float:
        if not math.isfinite(value):
            return fallback
        return value * DEG2RAD if degrees else value

    v0 = convert(a0, 0.0)
    v2 = convert(a2, 0.0)
    return Channel(v1_authored=math.isfinite(a1), v0=v0, v1=convert(a1, v0), v2=v2, v3=convert(a3, v2),
                   ease=_remap(row.uint(mode)), nan_v0=not math.isfinite(a0))


def _offset_axis(row: _Row, start_column: int, end_column: int) -> tuple[float, float]:
    start = row.float(start_column)
    end = row.float(end_column)
    start = start if math.isfinite(start) else 0.0
    return start, end if math.isfinite(end) else start


def clip_shots(rows: list[_Row], clip: int) -> list[Shot]:
    """The clip's shots in sort key order (the editor's pack order)."""
    chosen = sorted((row for row in rows if row.uint(CLIP_HASH) == clip), key=lambda row: row.uint(SORT_KEY))
    if not chosen:
        raise CameraClipError(f"no camera clip 0x{clip:08X} in the table")
    shots = []
    for row in chosen:
        axes = [_offset_axis(row, s, e) for s, e in OFFSETS]
        duration = row.float(DURATION)
        shots.append(Shot(
            duration=duration if math.isfinite(duration) else 0.0,
            first_shot=row.uint(FIRST_SHOT),
            position_target=row.uint(POSITION_TARGET),
            orientation_target=row.uint(ORIENTATION_TARGET),
            frame_mode=row.uint(FRAME_MODE),
            distance_scale=row.uint(DISTANCE_SCALE),
            offset_start=(axes[0][0], axes[1][0], axes[2][0]),
            offset_end=(axes[0][1], axes[1][1], axes[2][1]),
            offset_ease=_remap(row.uint(OFFSET_EASE)),
            pitch=_channel(row, PITCH),
            yaw=_channel(row, YAW),
            distance=_channel(row, DISTANCE),
            roll=_channel(row, ROLL),
            field_of_view=_channel(row, FIELD_OF_VIEW),
        ))
    return shots


def _bezier_cosine(t: float, control1: float, control2: float) -> float:
    s = 1.0 - t
    b = 3 * t * s * s * control1 + 3 * t * t * s * control2 + t * t * t
    return 0.5 - 0.5 * math.cos(math.pi * b)


def ease_kernel(kind: int, clock: float, duration: float) -> float:
    """sub_14030B900: kernels 0-8 over clock / duration."""
    if duration <= 1e-6 or duration - clock <= 1e-6:
        return 0.0 if 3 <= kind <= 5 else 1.0
    t = min(max(clock / duration, 0.0), 1.0)
    kernels = {
        0: lambda: t,
        1: lambda: 1 - math.cos(math.pi / 2 * t),
        2: lambda: math.sin(math.pi / 2 * t),
        3: lambda: 1 - t,
        4: lambda: math.cos(math.pi / 2 * t),
        5: lambda: 1 - math.sin(math.pi / 2 * t),
        6: lambda: _bezier_cosine(t, 0.0, 1.0),
        7: lambda: _bezier_cosine(t, 0.0, 0.2),
        8: lambda: _bezier_cosine(t, 0.8, 1.0),
    }
    if kind not in kernels:
        raise CameraClipError(f"easing kernel {kind} does not exist")
    return kernels[kind]()


def _lerp(start: float, end: float, kind: int, clock: float, duration: float) -> float:
    if abs(end - start) < 1e-6:
        return start
    return start + (end - start) * ease_kernel(kind, clock, duration)


def _lerp_angle(start: float, end: float, kind: int, clock: float, duration: float) -> float:
    delta = end - start
    while delta > math.pi:
        delta -= 2 * math.pi
    while delta < -math.pi:
        delta += 2 * math.pi
    if abs(delta) < 1e-6:
        return start
    return start + delta * ease_kernel(kind, clock, duration)


def _integrate_rate(start: float, channel: Channel, clock: float, duration: float) -> float:
    if clock <= 0:
        return start
    if abs(channel.v3 - channel.v2) < 1e-6:
        return start + channel.v2 * clock
    live = start
    steps = max(0, math.floor(clock))
    for i in range(steps):
        live += _lerp(channel.v2, channel.v3, channel.ease, i, duration)
    fraction = clock - steps
    if fraction > 0:
        live += _lerp(channel.v2, channel.v3, channel.ease, steps, duration) * fraction
    return live


def _channel_value(channel: Channel, start: float, clock: float, duration: float, angle: bool) -> float:
    """sub_140647590: an authored end lerps from the shot-start value, otherwise v2 -> v3 is a rate."""
    if not channel.v1_authored:
        return _integrate_rate(start, channel, clock, duration)
    if angle:
        return _lerp_angle(start, channel.v1, channel.ease, clock, duration)
    return _lerp(start, channel.v1, channel.ease, clock, duration)


def _clamp_pitch(value: float) -> float:
    return min(PITCH_CLAMP_RAD, max(-PITCH_CLAMP_RAD, value))


def framing_distance(field_of_view: float) -> float:
    """sub_140643D60 for the unit alone: the distance that fits its box at this field of view."""
    return (4.0 / 3.0 * UNIT_RADIUS) / math.tan(field_of_view * DEG2RAD / 2.0)


def _scale(shot: Shot, field_of_view: float) -> float:
    return framing_distance(field_of_view) if shot.distance_scale == 1 else 1.0


def _origin(position_target: int) -> tuple[float, float, float]:
    if position_target == 2:
        return UNIT_POSITION
    if position_target == 3:
        return TARGET_POSITION
    return tuple((u + t) * 0.5 for u, t in zip(UNIT_POSITION, TARGET_POSITION))  # type: ignore[return-value]


def _check_supported(shot: Shot, index: int) -> None:
    if shot.position_target not in (1, 2, 3):
        raise CameraClipError(f"shot {index}: look-at origin {shot.position_target} is not supported")
    if shot.orientation_target not in (1, 2, 3, 4):
        raise CameraClipError(f"shot {index}: orientation target {shot.orientation_target} is not supported")
    if shot.frame_mode != 0:
        raise CameraClipError(f"shot {index}: frame mode {shot.frame_mode} is not supported")


@dataclass
class _Live:
    pitch: float
    yaw: float
    distance: float
    roll: float
    field_of_view: float


def _shot_start(shot: Shot, index: int, live: _Live, eye: tuple, look_at_start: tuple) -> _Live:
    """sub_140646C20: authored starts (and every start of the first shot) are copied; a NaN
    pitch / yaw / distance start is measured from the eye against the shot's starting look-at."""
    def copied(channel: Channel) -> bool:
        return index == 0 or not channel.nan_v0

    start = _Live(
        pitch=_clamp_pitch(shot.pitch.v0) if copied(shot.pitch) else live.pitch,
        yaw=shot.yaw.v0 if copied(shot.yaw) else live.yaw,
        distance=shot.distance.v0 if copied(shot.distance) else live.distance,
        roll=shot.roll.v0 if copied(shot.roll) else live.roll,
        field_of_view=shot.field_of_view.v0 if copied(shot.field_of_view) else live.field_of_view,
    )
    if index == 0 and shot.field_of_view.nan_v0:
        start.field_of_view = HANDOVER_FIELD_OF_VIEW
    if not (shot.pitch.nan_v0 or shot.yaw.nan_v0 or shot.distance.nan_v0):
        return start
    source = HANDOVER_EYE if index == 0 else eye
    v = tuple(a - b for a, b in zip(source, look_at_start))
    if shot.pitch.nan_v0:
        start.pitch = _clamp_pitch(math.atan2(-v[1], math.hypot(v[0], v[2])))
    if shot.yaw.nan_v0:
        start.yaw = math.atan2(v[0], v[2])
    if shot.distance.nan_v0:
        start.distance = math.hypot(*v) / _scale(shot, start.field_of_view)
    return start


def _shot_pose(shot: Shot, start: _Live, origin: tuple, clock: float, duration: float) -> tuple[_Live, tuple, tuple]:
    pitch = _clamp_pitch(_channel_value(shot.pitch, start.pitch, clock, duration, True))
    yaw = _channel_value(shot.yaw, start.yaw, clock, duration, True)
    distance = max(DISTANCE_FLOOR, _channel_value(shot.distance, start.distance, clock, duration, False))
    roll = _channel_value(shot.roll, start.roll, clock, duration, True)
    field_of_view = _channel_value(shot.field_of_view, start.field_of_view, clock, duration, False)
    offset = tuple(_lerp(s, e, shot.offset_ease, clock, duration) for s, e in zip(shot.offset_start, shot.offset_end))
    look_at = tuple(o + d for o, d in zip(origin, offset))
    reach = distance * _scale(shot, field_of_view)
    eye = (look_at[0] + reach * math.sin(yaw) * math.cos(pitch),
           look_at[1] - reach * math.sin(pitch),
           look_at[2] + reach * math.cos(yaw) * math.cos(pitch))
    return _Live(pitch, yaw, distance, roll, field_of_view), look_at, eye


def evaluate(shots: list[Shot], clock: float) -> CameraPose:
    """The camera `clock` frames into the clip; past its end the last frame stays (done)."""
    live = _Live(0.0, 0.0, 0.0, 0.0, HANDOVER_FIELD_OF_VIEW)
    look_at: tuple = (0.0, 0.0, 0.0)
    eye: tuple = HANDOVER_EYE
    remaining = max(0.0, clock)
    for index, shot in enumerate(shots):
        _check_supported(shot, index)
        origin = _origin(shot.position_target)
        start = _shot_start(shot, index, live, eye, tuple(o + s for o, s in zip(origin, shot.offset_start)))
        duration = max(shot.duration, 0.0)
        span = math.inf if duration == 0 else duration
        at_end = math.isfinite(span) and remaining >= span
        shot_clock = span if at_end else remaining
        live, look_at, eye = _shot_pose(shot, start, origin, shot_clock, duration or 1.0)
        if not at_end:
            return CameraPose(eye, look_at, live.field_of_view, live.roll, index, False)
        remaining -= span
    return CameraPose(eye, look_at, live.field_of_view, live.roll, len(shots) - 1, True)


def total_frames(shots: list[Shot]) -> float:
    return sum(max(shot.duration, 0.0) for shot in shots)


def to_engine(point: tuple[float, float, float]) -> tuple[float, float, float]:
    """Camera axes (x the unit's right) to the model's engine axes (x the unit's left)."""
    return (-point[0], point[1], point[2])
