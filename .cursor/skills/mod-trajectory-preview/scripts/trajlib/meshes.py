"""Model meshes for the stage page, read from `exvs2-json inspect <mesh>.numshb --raw-fields`.

Vertices stay in the model's own space (engine axes). Each vertex keeps its skin bones (at most
four, weights normalized); the stage turns them into matrix slots of one palette.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np

MAX_INFLUENCES = 4


class MeshError(ValueError):
    """A mesh file is not a raw numshb inspect output, or a vertex cannot be skinned."""


@dataclass(frozen=True)
class MeshObject:
    name: str
    positions: np.ndarray  # (vertices, 3) float
    normals: np.ndarray  # (vertices, 3) float, unit
    indices: np.ndarray  # (triangles * 3,) int
    bones: tuple[str, ...]  # skin bone names this object uses
    joints: np.ndarray  # (vertices, 4) index into `bones`
    weights: np.ndarray  # (vertices, 4) summing to 1


def _vectors(attribute: dict, where: str) -> np.ndarray:
    data = attribute["data"]
    if "Vector3" in data:
        return np.array(data["Vector3"], dtype=float)
    if "Vector4" in data:
        return np.array(data["Vector4"], dtype=float)[:, :3]
    raise MeshError(f"{where}: attribute {attribute['name']} is neither Vector3 nor Vector4")


def _skin(raw: dict, count: int, where: str) -> tuple[tuple[str, ...], np.ndarray, np.ndarray]:
    influences: list[list[tuple[int, float]]] = [[] for _ in range(count)]
    names = []
    for bone_slot, influence in enumerate(raw["bone_influences"]):
        names.append(influence["bone_name"])
        for item in influence["vertex_weights"]:
            if item["vertex_weight"] > 0.0:
                influences[item["vertex_index"]].append((bone_slot, item["vertex_weight"]))
    if not names:
        if not raw["parent_bone_name"]:
            raise MeshError(f"{where}: no skin weights and no parent bone")
        # A rigid object follows its parent bone.
        names = [raw["parent_bone_name"]]
        influences = [[(0, 1.0)] for _ in range(count)]
    joints = np.zeros((count, MAX_INFLUENCES), dtype=int)
    weights = np.zeros((count, MAX_INFLUENCES), dtype=float)
    for vertex, items in enumerate(influences):
        if not items:
            raise MeshError(f"{where}: vertex {vertex} has no skin weight")
        if len(items) > MAX_INFLUENCES:
            raise MeshError(f"{where}: vertex {vertex} has {len(items)} skin weights (at most {MAX_INFLUENCES})")
        total = sum(weight for _slot, weight in items)
        for column, (slot, weight) in enumerate(items):
            joints[vertex, column] = slot
            weights[vertex, column] = weight / total
    return tuple(names), joints, weights


def load_meshes(path: Path) -> list[MeshObject]:
    """Every object of a raw numshb inspect output."""
    document = json.loads(path.read_text(encoding="utf-8"))
    if document.get("detectedType") != "numshb":
        raise MeshError(f"{path}: not an exvs2-json numshb inspect output")
    objects = []
    for raw in document["data"]["objects"]:
        where = f"{path.name}:{raw.get('name')}"
        if "positions" not in raw:
            raise MeshError(f"{where}: no vertex buffers (inspect it with --raw-fields)")
        positions = _vectors(raw["positions"][0], where)
        normals = _vectors(raw["normals"][0], where)
        lengths = np.linalg.norm(normals, axis=1, keepdims=True)
        normals = np.divide(normals, lengths, out=np.zeros_like(normals), where=lengths > 1e-12)
        indices = np.array(raw["vertex_indices"], dtype=np.int64)
        if len(indices) % 3 != 0 or (len(indices) and indices.max() >= len(positions)):
            raise MeshError(f"{where}: the index buffer does not form triangles over its vertices")
        bones, joints, weights = _skin(raw, len(positions), where)
        objects.append(MeshObject(raw["name"], positions, normals, indices, bones, joints, weights))
    if not objects:
        raise MeshError(f"{path}: no mesh object")
    return objects
