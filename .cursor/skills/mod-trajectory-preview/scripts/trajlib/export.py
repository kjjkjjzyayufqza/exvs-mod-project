"""Interactive HTML: the same tracks as the PNG, embedded into templates/viewer.html.

The page is self-contained (no network, no libraries) and plays every option of the spec over
frames 0 .. stat_frames-1 with free camera, view presets, trails, beams and group toggles.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

from .geometry import rfu_to_engine
from .model import Spec
from .patterns import RING_OUTLINE_SAMPLES, Track
from .render import column_boxes, compute, jet_segment

PLACEHOLDER = "__TRACKS_JSON__"
DECIMALS = 2
ROTATION_DECIMALS = 4
OUTLINE_STEP_FRAMES = 10
OUTLINE_SAMPLES = 61


def _rounded(values: np.ndarray, decimals: int = DECIMALS) -> list[float | None]:
    flat = np.round(values.astype(float).ravel(), decimals)
    return [None if not np.isfinite(value) else float(value) for value in flat]


def _track_json(track: Track, frame_count: int) -> dict[str, object]:
    beams = [
        [int(frame), int(member), *_rounded(track.beam_end[frame, member])]
        for frame, member in zip(*np.nonzero(track.beam_on))
    ]
    outlines = None
    if track.outline is not None:
        pick = np.linspace(0, RING_OUTLINE_SAMPLES - 1, OUTLINE_SAMPLES).astype(int)
        rings = [track.outline(frame)[pick] for frame in range(0, frame_count, OUTLINE_STEP_FRAMES)]
        outlines = {"step": OUTLINE_STEP_FRAMES, "samples": OUTLINE_SAMPLES, "data": _rounded(np.stack(rings))}
    jets = None
    if track.jet is not None:
        jets = []
        for frame, member in zip(*np.nonzero(track.jet_on)):
            tail, tip, muzzle = jet_segment(track, frame, member)
            jets.append([int(frame), int(member), *_rounded(tail), *_rounded(tip), *_rounded(muzzle)])
    return {
        "name": track.name,
        "color": track.color,
        "kind": track.kind,
        "count": int(track.positions.shape[1]),
        "positions": _rounded(track.positions),
        "beams": beams,
        "jets": jets,
        "body": track.jet is not None and track.jet.body > 0.0,
        # Explosion radius drawn where a beam meets the ground (its end at height 0), or null.
        "blast": track.blast,
        "outlines": outlines,
    }


def build_payload(spec: Spec) -> dict[str, object]:
    computed = compute(spec, spec.options)
    boxes = column_boxes(spec, computed)
    frame_count = spec.figure.stat_frames
    scene = spec.scene
    return {
        "title": spec.title,
        "subtitle": spec.subtitle,
        "fps": scene.fps,
        "frames": frame_count,
        "trail": spec.figure.trail,
        "scene": {
            "unit_height": scene.unit_height,
            "facing_height": scene.facing_height,
            "facing_length": scene.facing_length,
            "skeleton": None if scene.skeleton is None else _rounded(rfu_to_engine(np.array(scene.skeleton))),
        },
        "options": [
            {
                "key": item.option.key,
                "label": item.option.label,
                "extent": boxes[item.option.key].extent,
                "stats": item.stats,
                "show_enemy": scene.enemy is not None,
                "events": [list(event) for event in item.option.events],
                # Engine-space paths, one xyz per frame: the unit's feet (skeleton and arrow ride on
                # it) and the enemy (null without an enemy).
                "unit_path": _rounded(item.paths.unit),
                "enemy_path": None if item.paths.enemy is None else _rounded(item.paths.enemy),
                # The model's turn (body_spin): one row-major 3x3 per frame about body_pivot, or null.
                "body_turn": (None if item.option.movement.body_spin is None
                              else _rounded(item.paths.body, ROTATION_DECIMALS)),
                "body_pivot": _rounded(item.paths.pivot),
                "groups": [_track_json(track, frame_count) for track in item.tracks],
            }
            for item in computed
        ],
    }


def write_html(spec: Spec, template: Path, output: Path) -> None:
    page = template.read_text(encoding="utf-8")
    if page.count(PLACEHOLDER) != 1:
        raise ValueError(f"{template}: expected exactly one {PLACEHOLDER}")
    # Escape '<' so no label can close the <script> block that carries the data.
    payload = json.dumps(build_payload(spec), ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(page.replace(PLACEHOLDER, payload), encoding="utf-8", newline="\n")
