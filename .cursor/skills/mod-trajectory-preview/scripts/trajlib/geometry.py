"""Coordinate helpers shared by every pattern and view.

Engine space is right-handed with +Y up. The unit stands at the origin and faces +Z, so the
player's right is -X. Specs write points as [right, up, forward] relative to the unit's feet;
`rfu_to_engine` converts them. Plots use (x, -z, y): matplotlib's right-handed Z-up axes
without a mirror.
"""

from __future__ import annotations

import numpy as np
from numpy.typing import ArrayLike, NDArray

Vec = NDArray[np.float64]

ENGINE_RIGHT = np.array([-1.0, 0.0, 0.0])
ENGINE_UP = np.array([0.0, 1.0, 0.0])
ENGINE_FORWARD = np.array([0.0, 0.0, 1.0])


def rfu_to_engine(rfu: ArrayLike) -> Vec:
    """[right, up, forward] (any leading shape) -> engine (x, y, z)."""
    v = np.asarray(rfu, dtype=float)
    return np.stack([-v[..., 0], v[..., 1], v[..., 2]], axis=-1)


def rot_y(v: Vec, angle: ArrayLike) -> Vec:
    """Turn `v` about +Y by `angle` radians: +Z goes toward +X (the player's left)."""
    c, s = np.cos(angle), np.sin(angle)
    return np.stack([v[..., 0] * c + v[..., 2] * s, v[..., 1] + 0.0 * c, -v[..., 0] * s + v[..., 2] * c], axis=-1)


def on_circle(tilt: float, node: ArrayLike, angle: ArrayLike) -> Vec:
    """Unit circle in XZ at `angle`, tilted about X by `tilt`, then turned about Y to `node` (radians)."""
    angle = np.asarray(angle, dtype=float)
    unit = np.stack([np.cos(angle), -np.sin(angle) * np.sin(tilt), np.sin(angle) * np.cos(tilt)], axis=-1)
    return rot_y(unit, node)


def fold_floor_angle(radius: float, hub_height: float, clearance: float) -> float:
    """Elevation (radians, seen from the hub) of the lowest allowed point on a sphere of `radius`."""
    return float(np.arcsin(np.clip((clearance - hub_height) / radius, -1.0, 1.0)))


def fold_above_floor(unit: Vec, radius: float, reach: float, hub_height: float, clearance: float) -> Vec:
    """Fold a ring's low part up along its sphere so it never passes `clearance` above the feet.

    Elevations [-reach, reach] are mapped linearly onto [floor, reach]; the top of the ring stays
    and the horizontal heading of every point is kept. A ring whose lowest point is already above
    the floor is returned unchanged. The caller guarantees floor < reach.
    """
    floor = fold_floor_angle(radius, hub_height, clearance)
    if -reach >= floor:
        return unit
    elevation = np.arcsin(np.clip(unit[..., 1], -1.0, 1.0))
    lifted = reach - (reach - elevation) * (reach - floor) / (2.0 * reach)
    across = np.stack([unit[..., 0], np.zeros_like(unit[..., 1]), unit[..., 2]], axis=-1)
    span = np.linalg.norm(across, axis=-1, keepdims=True)
    across = np.divide(across, span, out=np.zeros_like(across), where=span > 1e-9)
    horizontal = np.cos(lifted)
    return np.stack([across[..., 0] * horizontal, np.sin(lifted), across[..., 2] * horizontal], axis=-1)


def normalize(v: Vec) -> Vec:
    length = float(np.linalg.norm(v))
    if length <= 1e-12:
        raise ValueError("cannot normalize a zero vector")
    return v / length


def turn_toward(heading: Vec, desired: Vec, max_angle: float) -> Vec:
    """Rotate unit vector `heading` toward unit vector `desired` by at most `max_angle` radians."""
    angle = float(np.arccos(np.clip(np.dot(heading, desired), -1.0, 1.0)))
    if angle <= max_angle:
        return desired.copy()
    axis = np.cross(heading, desired)
    if np.linalg.norm(axis) <= 1e-9:
        # Opposite directions: any perpendicular axis gives the same great-circle step.
        axis = np.cross(heading, ENGINE_UP)
        if np.linalg.norm(axis) <= 1e-9:
            axis = np.cross(heading, ENGINE_FORWARD)
    return _rotate(heading, normalize(axis), max_angle)


def axis_rotations(axis: Vec, angles: ArrayLike) -> Vec:
    """(n, 3, 3) right-handed rotations about unit `axis` (engine space) by `angles` radians.

    Seen looking along the axis (from behind it), a positive angle turns clockwise.
    """
    angles = np.asarray(angles, dtype=float)
    c, s = np.cos(angles)[:, None, None], np.sin(angles)[:, None, None]
    x, y, z = axis
    cross = np.array([[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]])
    return c * np.eye(3) + s * cross + (1.0 - c) * np.outer(axis, axis)


def _rotate(v: Vec, axis: Vec, angle: float) -> Vec:
    """Rodrigues rotation of `v` about unit `axis` by `angle` radians."""
    c, s = np.cos(angle), np.sin(angle)
    return v * c + np.cross(axis, v) * s + axis * np.dot(axis, v) * (1.0 - c)


def slerp(a: Vec, b: Vec, t: float) -> Vec:
    """Rotate unit vector `a` toward unit vector `b` by fraction `t` of the angle between them.

    Opposite vectors (a half turn) flip over the top: the turn axis is horizontal, so the nose
    sweeps through the vertical instead of spinning in place.
    """
    angle = float(np.arccos(np.clip(np.dot(a, b), -1.0, 1.0)))
    if angle <= 1e-6:
        return b.copy()
    axis = np.cross(a, b)
    if np.linalg.norm(axis) <= 1e-6:
        axis = np.cross(a, ENGINE_UP)
        if np.linalg.norm(axis) <= 1e-6:
            axis = np.cross(a, ENGINE_FORWARD)
    return _rotate(a, normalize(axis), angle * t)


def flip_over_top(a: Vec, b: Vec, t: float) -> Vec:
    """Half turn of a part's nose from `a` to `b` as a forward somersault: the nose first swings up
    (toward world up, in the vertical plane of `a`) and then down onto `b`.

    A direct slerp between nearly opposite vectors picks an almost arbitrary axis and often turns
    the part sideways; going through this fixed middle direction keeps both halves well defined.
    """
    middle = ENGINE_UP - a * np.dot(a, ENGINE_UP)
    if np.linalg.norm(middle) <= 1e-6:
        middle = ENGINE_FORWARD - a * np.dot(a, ENGINE_FORWARD)
    middle = normalize(middle)
    if t <= 0.5:
        return slerp(a, middle, 2.0 * t)
    return slerp(middle, b, 2.0 * t - 1.0)


def smoothstep(t: ArrayLike) -> Vec:
    t = np.clip(np.asarray(t, dtype=float), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def to_plot(v: Vec) -> tuple[Vec, Vec, Vec]:
    """Engine (x, y up, z forward) -> matplotlib 3D (x, -z, y)."""
    return v[..., 0], -v[..., 2], v[..., 1]


def top_screen(v: Vec) -> tuple[Vec, Vec]:
    """Seen from above: the player's right to the right, forward up."""
    return -v[..., 0], v[..., 2]


def side_screen(v: Vec) -> tuple[Vec, Vec]:
    """Seen from the player's right: forward to the right, height up."""
    return v[..., 2], v[..., 1]


def clip_segment(start: Vec, end: Vec, low: Vec, high: Vec) -> tuple[Vec, Vec] | None:
    """Liang-Barsky clip of segment start->end to the box [low, high]; None when it misses the box."""
    t0, t1 = 0.0, 1.0
    delta = end - start
    for axis in range(3):
        for p, q in ((-delta[axis], start[axis] - low[axis]), (delta[axis], high[axis] - start[axis])):
            if abs(p) <= 1e-12:
                if q < 0.0:
                    return None
                continue
            r = q / p
            if p < 0.0:
                t0 = max(t0, r)
            else:
                t1 = min(t1, r)
            if t0 > t1:
                return None
    return start + delta * t0, start + delta * t1
