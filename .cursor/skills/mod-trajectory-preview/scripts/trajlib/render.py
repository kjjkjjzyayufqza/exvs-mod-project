"""Static figures: rows are views, columns are options (one frame) or frames (one option).

3D views (chase / ground / air) keep true proportions; top and side are flat projections.
Every label text comes from the spec, so this module holds no user-facing words.
"""

from __future__ import annotations

import unicodedata
from dataclasses import dataclass
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib.lines import Line2D  # noqa: E402

from .geometry import ENGINE_FORWARD, Vec, clip_segment, rfu_to_engine, side_screen, to_plot, top_screen  # noqa: E402
from .model import Deploy, Option, Spec, SpecError  # noqa: E402
from .patterns import ScenePaths, Track, build_track, scene_paths  # noqa: E402
from .stats import option_stats  # noqa: E402

# (elevation, azimuth) of matplotlib's camera; azimuth 110 sits behind the player, a little right.
VIEW_3D = {"chase": (24.0, 110.0), "ground": (4.0, 110.0), "air": (78.0, 110.0)}
CJK_FONTS = ["Microsoft YaHei", "SimHei", "Noto Sans CJK SC", "DejaVu Sans"]
GROUND_COLOR = "#8d6e63"
UNIT_COLOR = "#222222"
SKELETON_COLOR = "#7a7f87"
JET_GLOW = "#ff8c1a"
JET_CORE = "#ffd166"
BLAST_COLOR = "#ff4d2e"
BLAST_SAMPLES = 37
GROUND_HIT = 1e-6  # a beam end this close to height 0 met the ground
ENEMY_COLOR = "#b03a2e"
AUTO_EXTENT_SCALE = 1.08
AUTO_EXTENT_MARGIN = 8.0
HEIGHT_MARGIN = 6.0
MIN_3D_HEIGHT_RATIO = 0.25  # 3D boxes are at least this tall relative to their half width
BOX_ZOOM_3D = 1.25
TITLE_FONT_SIZE = 11
TITLE_WIDTH_SHARE = 0.85  # part of a panel's width a title line may use (layout margins take the rest)
SUPTITLE_FONT_SIZE = 13
CJK_CHAR_EM = 1.0
LATIN_CHAR_EM = 0.55


@dataclass(frozen=True)
class Computed:
    option: Option
    tracks: list[Track]
    stats: dict[str, float | int]
    paths: ScenePaths  # the unit's, its model's and the enemy's world paths for this option


@dataclass(frozen=True)
class Box:
    extent: float
    low: float
    high: float

    def corners(self) -> tuple[Vec, Vec]:
        return (np.array([-self.extent, self.low, -self.extent]), np.array([self.extent, self.high, self.extent]))


def compute(spec: Spec, options: tuple[Option, ...]) -> list[Computed]:
    frame_count = spec.figure.stat_frames
    result = []
    for option in options:
        paths = scene_paths(spec.scene, option.movement, frame_count)
        tracks = [build_track(group, paths, frame_count) for group in option.groups]
        result.append(Computed(option, tracks, option_stats(tracks, spec.scene.fps, paths.unit), paths))
    return result


def uses_enemy(option: Option) -> bool:
    return any(
        isinstance(group, Deploy)
        and (group.slots.around == "enemy" or (group.beam is not None and group.beam.target == "enemy"))
        for group in option.groups
    )


def _world_reach(points: Vec) -> float:
    """Largest |x| or |z| of finite points: the half width a box around the world origin needs."""
    flat = points.reshape(-1, 3)
    flat = flat[np.isfinite(flat).all(axis=1)]
    return float(np.abs(flat[:, [0, 2]]).max()) if len(flat) else 0.0


def view_box(spec: Spec, computed: list[Computed]) -> Box:
    """Fit `computed` (one column, or every column for "shared"); a numeric extent is used as given.

    The box is centred on the world origin (the unit's start), so a moving unit stays inside it.
    """
    reach = max(_world_reach(track.positions) for item in computed for track in item.tracks)
    reach = max(reach, max(_world_reach(item.paths.unit) for item in computed))
    low = min(0.0, min(float(item.stats["lowest"]) for item in computed)) - HEIGHT_MARGIN
    high = max(max(spec.scene.unit_height + float(item.paths.unit[:, 1].max()) for item in computed),
               max(float(item.stats["highest"]) for item in computed))
    for item in computed:
        if item.paths.enemy is not None and uses_enemy(item.option):
            reach = max(reach, _world_reach(item.paths.enemy))
            high = max(high, float(item.paths.enemy[:, 1].max()))
    extent = spec.figure.extent
    if isinstance(extent, str):
        extent = reach * AUTO_EXTENT_SCALE + AUTO_EXTENT_MARGIN
    return Box(extent=extent, low=low, high=high + HEIGHT_MARGIN)


def column_boxes(spec: Spec, computed: list[Computed]) -> dict[str, Box]:
    """Box per option key: fitted per option for "auto", one common box otherwise."""
    if spec.figure.extent == "auto":
        return {item.option.key: view_box(spec, [item]) for item in computed}
    shared = view_box(spec, computed)
    return {item.option.key: shared for item in computed}


def fill(template: str, where: str, fields: dict[str, object]) -> str:
    try:
        return template.format(**fields)
    except KeyError as error:
        raise SpecError(f"{where} uses {{{error.args[0]}}}; available fields: {sorted(fields)}") from error


class Panel:
    """One subplot; draws engine-space points in its own projection."""

    def __init__(self, ax: plt.Axes, view: str, box: Box) -> None:
        self.ax = ax
        self.view = view
        self.box = box
        self.is_3d = view in VIEW_3D

    def _flat(self, points: Vec) -> tuple[Vec, Vec]:
        return top_screen(points) if self.view == "top" else side_screen(points)

    def line(self, points: Vec, **style: object) -> None:
        if self.is_3d:
            self.ax.plot(*to_plot(points), **style)
        else:
            self.ax.plot(*self._flat(points), **style)

    def dots(self, points: Vec, color: str, size: float) -> None:
        points = points[np.isfinite(points).all(axis=-1)]
        if not len(points):
            return
        style = {"color": color, "s": size, "edgecolors": "white", "linewidths": 0.5, "zorder": 5}
        if self.is_3d:
            self.ax.scatter(*to_plot(points), depthshade=False, **style)
        else:
            self.ax.scatter(*self._flat(points), **style)

    def arrows(self, starts: Vec, vectors: Vec, color: str, width: float) -> None:
        keep = np.isfinite(starts).all(axis=-1) & np.isfinite(vectors).all(axis=-1)
        keep &= np.linalg.norm(np.nan_to_num(vectors), axis=-1) > 1e-9
        starts, vectors = starts[keep], vectors[keep]
        if not len(starts):
            return
        if self.is_3d:
            self.ax.quiver(*to_plot(starts), *to_plot(vectors), color=color, linewidth=width, arrow_length_ratio=0.35)
            return
        (sx, sy), (ex, ey) = self._flat(starts), self._flat(starts + vectors)
        self.ax.quiver(sx, sy, ex - sx, ey - sy, color=color, angles="xy", scale_units="xy", scale=1,
                       width=0.0022 * width, zorder=6)

    def segment(self, start: Vec, end: Vec, **style: object) -> None:
        low, high = self.box.corners()
        clipped = clip_segment(start, end, low, high)
        if clipped is not None:
            self.line(np.stack(clipped), **style)

    def finish(self, title: str) -> None:
        ax, box = self.ax, self.box
        extent = box.extent
        if self.is_3d:
            top = max(box.high, box.low + MIN_3D_HEIGHT_RATIO * extent)
            xs, ys = np.meshgrid(np.linspace(-extent, extent, 9), np.linspace(-extent, extent, 9))
            ax.plot_wireframe(xs, ys, np.zeros_like(xs), color=GROUND_COLOR, linewidth=0.4, alpha=0.35)
            ax.plot_surface(xs, ys, np.zeros_like(xs), color=GROUND_COLOR, alpha=0.10, shade=False)
            ax.set_xlim(-extent, extent)
            ax.set_ylim(-extent, extent)
            ax.set_zlim(box.low, top)
            ax.set_box_aspect((2 * extent, 2 * extent, top - box.low), zoom=BOX_ZOOM_3D)
            ax.set_axis_off()
            elevation, azimuth = VIEW_3D[self.view]
            ax.view_init(elev=elevation, azim=azimuth)
        else:
            ax.set_xlim(-extent, extent)
            if self.view == "top":
                ax.set_ylim(-extent, extent)
            else:
                ax.set_ylim(box.low, max(box.high, box.low + extent))
                ax.axhline(0.0, color=GROUND_COLOR, linewidth=2)
            ax.set_aspect("equal")
            ax.grid(alpha=0.25)
        ax.set_title(title, fontsize=TITLE_FONT_SIZE)


def draw_actors(panel: Panel, spec: Spec, paths: ScenePaths, frame: int) -> None:
    """The unit (its posed skeleton when the spec has one, else a pole), its facing and the enemy."""
    scene = spec.scene
    unit = paths.unit[frame]
    feet, head = unit, unit + np.array([0.0, scene.unit_height, 0.0])
    if scene.skeleton is not None:
        # Bones are on the model, so they turn with scene.body_spin; the facing arrow below does not.
        segments = paths.mounted(rfu_to_engine(np.array(scene.skeleton)))[frame]
        for segment in segments:
            panel.line(segment, color=SKELETON_COLOR, linewidth=1.6, alpha=0.9)
    elif panel.view == "top":
        panel.dots(feet[None, :], UNIT_COLOR, 60)
    else:
        panel.line(np.stack([feet, head]), color=UNIT_COLOR, linewidth=4)
    chest = unit + np.array([0.0, scene.facing_height, 0.0])
    panel.arrows(chest[None, :], (ENGINE_FORWARD * scene.facing_length)[None, :], UNIT_COLOR, 2.6)
    if paths.enemy is None:
        return
    enemy = paths.enemy[frame]
    if max(abs(enemy[0]), abs(enemy[2])) > panel.box.extent:
        return
    base = np.array([enemy[0], 0.0, enemy[2]])
    if panel.view != "top":
        panel.line(np.stack([base, enemy]), color=ENEMY_COLOR, linewidth=3)
    panel.dots(enemy[None, :], ENEMY_COLOR, 90)


def blast_ring(center: Vec, radius: float) -> Vec:
    """(samples, 3) circle on the ground around a beam's ground hit."""
    angle = np.linspace(0.0, 2.0 * np.pi, BLAST_SAMPLES)
    return center + radius * np.stack([np.cos(angle), np.zeros_like(angle), np.sin(angle)], axis=-1)


def jet_segment(track: Track, frame: int, member: int) -> tuple[Vec, Vec, Vec]:
    """Tail point, flame tip (behind the tail, opposite the nose) and muzzle (`body` ahead)."""
    position, nose = track.positions[frame, member], track.facing[frame, member]
    tail = position - nose * track.jet.start
    return tail, tail - nose * track.jet.length, position + nose * track.jet.body


def draw_track(panel: Panel, track: Track, frame: int, trail: int, arrow_scale: float) -> None:
    color = track.color
    if track.outline is not None:
        panel.line(track.outline(frame), color=color, linewidth=1.0, alpha=0.55)
    else:
        for member in range(track.positions.shape[1]):
            panel.line(track.positions[:, member], color=color, linewidth=0.7, alpha=0.18)
    if trail > 0:
        first = max(0, frame - trail)
        for member in range(track.positions.shape[1]):
            panel.line(track.positions[first:frame + 1, member], color=color, linewidth=1.5, alpha=0.85)
    for member in np.flatnonzero(track.beam_on[frame]):
        start, end = track.positions[frame, member], track.beam_end[frame, member]
        panel.segment(start, end, color=color, linewidth=5.0, alpha=0.22)
        panel.segment(start, end, color=color, linewidth=1.6, alpha=0.95)
        if track.blast is not None and end[1] <= GROUND_HIT and max(abs(end[0]), abs(end[2])) <= panel.box.extent:
            panel.line(blast_ring(end, track.blast), color=BLAST_COLOR, linewidth=1.4, alpha=0.9)
    if track.jet is not None:
        for member in np.flatnonzero(track.jet_on[frame]):
            tail, flame_end, muzzle = jet_segment(track, frame, member)
            if track.jet.body > 0.0:
                panel.segment(tail, muzzle, color=track.color, linewidth=3.0, alpha=0.95)
            panel.segment(tail, flame_end, color=JET_GLOW, linewidth=6.0, alpha=0.35)
            panel.segment(tail, flame_end, color=JET_CORE, linewidth=2.0, alpha=0.95)
    here = track.positions[frame]
    if arrow_scale > 0.0:
        panel.arrows(here, (track.positions[frame + 1] - here) * arrow_scale, color, 1.4)
    panel.dots(here, color, 22)


def _legend_handles(computed: list[Computed]) -> list[Line2D]:
    seen: dict[tuple[str, str], Line2D] = {}
    for item in computed:
        for track in item.tracks:
            key = (track.name, track.color)
            if key not in seen:
                seen[key] = Line2D([0], [0], color=track.color, marker="o", linewidth=2, label=track.name)
    return list(seen.values())


def _columns(spec: Spec, computed: list[Computed]) -> list[tuple[Computed, int]]:
    if spec.figure.columns == "options":
        return [(item, spec.figure.frames[0]) for item in computed]
    return [(computed[0], frame) for frame in spec.figure.frames]


def wrap_text(text: str, limit_em: float) -> str:
    """Wrap every line to `limit_em` font-size units; CJK characters count one em, others about half."""
    lines = []
    for line in text.split("\n"):
        current, width = "", 0.0
        for char in line:
            step = CJK_CHAR_EM if unicodedata.east_asian_width(char) in ("W", "F") else LATIN_CHAR_EM
            if current and width + step > limit_em:
                lines.append(current)
                current, width = "", 0.0
            current += char
            width += step
        lines.append(current)
    return "\n".join(lines)


def _panel_title(spec: Spec, item: Computed, frame: int, view: str, first_row: bool) -> str:
    """Titles are str.format templates over the option's stats plus label, key, frame and seconds."""
    fields: dict[str, object] = dict(item.stats)
    fields.update(label=item.option.label, key=item.option.key, frame=frame, seconds=frame / spec.scene.fps)
    title = fill(spec.figure.view_titles[view], f"figure.view_titles.{view}", fields)
    if first_row:
        header = fill(spec.figure.column_title, "figure.column_title", fields)
        if spec.figure.stats_line:
            header += "\n" + fill(spec.figure.stats_line, "figure.stats_line", fields)
        title = header + "\n" + title
    return wrap_text(title, spec.figure.panel_inches * 72.0 * TITLE_WIDTH_SHARE / TITLE_FONT_SIZE)


def render(spec: Spec, output: Path) -> list[Computed]:
    figure_spec = spec.figure
    computed = compute(spec, spec.shown_options())
    boxes = column_boxes(spec, computed)
    columns = _columns(spec, computed)
    rows = len(figure_spec.views)
    plt.rcParams["font.sans-serif"] = CJK_FONTS
    plt.rcParams["axes.unicode_minus"] = False
    size = figure_spec.panel_inches
    figure = plt.figure(figsize=(len(columns) * size, rows * size + 1.6), dpi=figure_spec.dpi, layout="constrained")
    heading = spec.title + ("\n" + spec.subtitle if spec.subtitle else "")
    figure.suptitle(wrap_text(heading, len(columns) * size * 72.0 / SUPTITLE_FONT_SIZE), fontsize=SUPTITLE_FONT_SIZE)
    for row, view in enumerate(figure_spec.views):
        for column, (item, frame) in enumerate(columns):
            index = row * len(columns) + column + 1
            ax = figure.add_subplot(rows, len(columns), index, projection="3d" if view in VIEW_3D else None)
            panel = Panel(ax, view, boxes[item.option.key])
            for track in item.tracks:
                draw_track(panel, track, frame, figure_spec.trail, figure_spec.arrow_scale)
            draw_actors(panel, spec, item.paths, frame)
            panel.finish(_panel_title(spec, item, frame, view, row == 0))
    figure.legend(handles=_legend_handles(computed), loc="outside lower center", ncol=8, fontsize=11)
    output.parent.mkdir(parents=True, exist_ok=True)
    figure.savefig(output)
    plt.close(figure)
    return computed
