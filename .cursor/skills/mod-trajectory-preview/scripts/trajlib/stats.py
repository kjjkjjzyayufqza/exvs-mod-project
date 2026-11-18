"""Numbers printed under every option, so the user compares options by value and not by eye.

Fields (all over frames 0 .. stat_frames-1, NaN members ignored):
    closest   smallest distance between two members of groups with "closest": true (absent if < 2)
    lowest        lowest member height above the ground (negative = under it)
    highest       highest member height
    reach         farthest horizontal distance from the unit (where the unit is at that frame)
    count         members in the option
    stat_frames   the window length;  stat_seconds = stat_frames / fps
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from .geometry import Vec
from .patterns import Track

PAIR_CHUNK_FRAMES = 60


@dataclass(frozen=True)
class GroupStats:
    name: str
    count: int
    max_speed: float  # units a frame
    lowest: float
    reach: float


def closest_pair(points: Vec) -> float | None:
    """Smallest distance between two different members over all frames; None with fewer than 2."""
    members = points.shape[1]
    if members < 2:
        return None
    upper = np.triu(np.ones((members, members), dtype=bool), k=1)
    best = np.inf
    for start in range(0, points.shape[0], PAIR_CHUNK_FRAMES):
        block = points[start:start + PAIR_CHUNK_FRAMES]
        gaps = np.linalg.norm(block[:, :, None, :] - block[:, None, :, :], axis=-1)[:, upper]
        if np.isfinite(gaps).any():
            best = min(best, float(np.nanmin(gaps)))
    return None if not np.isfinite(best) else best


def _across(points: Vec, unit_path: Vec) -> Vec:
    """Horizontal distance of every member from the unit at the same frame."""
    relative = points - unit_path[:, None, :]
    return np.hypot(relative[..., 0], relative[..., 2])


def group_stats(track: Track, unit_path: Vec) -> GroupStats:
    steps = np.linalg.norm(np.diff(track.positions, axis=0), axis=-1)
    heights = track.positions[..., 1]
    across = _across(track.positions, unit_path)
    return GroupStats(
        name=track.name,
        count=track.positions.shape[1],
        max_speed=float(np.nanmax(steps)) if np.isfinite(steps).any() else 0.0,
        lowest=float(np.nanmin(heights)),
        reach=float(np.nanmax(across)),
    )


def option_stats(tracks: list[Track], fps: int, unit_path: Vec) -> dict[str, float | int]:
    points = np.concatenate([track.positions for track in tracks], axis=1)
    stats: dict[str, float | int] = {
        "lowest": float(np.nanmin(points[..., 1])),
        "highest": float(np.nanmax(points[..., 1])),
        "reach": float(np.nanmax(_across(points, unit_path))),
        "count": int(points.shape[1]),
        "stat_frames": int(points.shape[0]),
        "stat_seconds": points.shape[0] / fps,
    }
    flagged = [track.positions for track in tracks if track.closest]
    if flagged:
        closest = closest_pair(np.concatenate(flagged, axis=1))
        if closest is not None:
            stats["closest"] = closest
    return stats
