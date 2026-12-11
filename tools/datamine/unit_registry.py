#!/usr/bin/env python3
"""Cross-version unit registry for VS2 / XB / OB data mining.

Author: kjjkjjzyayufqza, EXVS Mod Project. License: PolyForm Shield 1.0.0.

Inputs per version (all produced beforehand with the repo CLIs, see
docs/datamining/README.md):
  <root>/<ver>/lists/character_id_table.json   exvs2_json inspect of the id table
  <root>/<ver>/lists/character_list.json       exvs2_json inspect --type param-table
  <root>/<ver>/pack_inventory.json             tools/datamine/pack_inventory.py
and, for VS2 only, <root>/vs2/authoring_paths.tsv (pack hash, authoring path).

Outputs: <root>/_shared/unit_registry.json (one record per unit id seen in any
source) and <root>/_shared/unit_registry_summary.json (the id groups the
data-mining notes use).
"""

from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re

VERSIONS = ("vs2", "xb", "ob")
RESOURCE_COLUMNS = ("model", "effect", "sound", "param", "msc", "motion")
NON_UNIT_CATEGORIES = {"009gui", "060navi", "010localizedtext"}
CODENAME = re.compile(r"(?<![0-9a-z])(\d{3})([a-z][a-z0-9]{2,8})_(\d{3})([a-z0-9]{3,10})_(\d{3})(?![0-9])")


def series_kind(unit_id: int) -> str:
    """Id ranges as the corpus uses them (series = id // 1_000_000)."""
    series = unit_id // 1_000_000
    if series >= 1000:
        return "ported_or_custom"
    if series >= 900:
        return "series_9xx"
    if series >= 700:
        return "mob_7xx"
    if series >= 600:
        return "boss_6xx"
    if series >= 500:
        return "assist_5xx"
    return "main"


def codename_to_id(match: re.Match) -> int:
    series, _, unit, _, form = match.groups()
    return int(series) * 1_000_000 + int(unit) * 1_000 + int(form)


def hex_value(cell: dict) -> str:
    return cell["hex"].upper().replace("0X", "0x")


def load_version(root: Path, version: str) -> dict:
    lists = root / version / "lists"
    id_table = json.loads((lists / "character_id_table.json").read_text(encoding="utf-8"))
    roster = json.loads((lists / "character_list.json").read_text(encoding="utf-8"))
    inventory = json.loads((root / version / "pack_inventory.json").read_text(encoding="utf-8"))
    packs = {p["hash"].upper().replace("0X", "0x"): p for p in inventory["packs"]}
    rows = {}
    for row in id_table["data"]["rows"]:
        resources = {}
        for column in RESOURCE_COLUMNS:
            pack = hex_value(row[column])
            info = packs.get(pack)
            resources[column] = {
                "pack": pack,
                "present": info is not None,
                "members": None if info is None else info.get("members"),
            }
        rows[row["characterId"]] = resources
    return {
        "idTable": rows,
        "roster": [r["entryId"] for r in roster["data"]["rows"]],
        "packs": packs,
    }


def path_codenames(authoring: str) -> list[re.Match]:
    """Codenames in one authoring path.

    Motion paths are <group>/<series>/<codename>/<group>_<codename>_<clip>, so
    only their codename component counts (the group token such as 001hito would
    otherwise pair with the series token as a false codename). GUI and
    navigator folders name navigators with the same digit pattern, so they
    are skipped. Other categories use every whole-component or suffix match.
    """
    parts = authoring.lower().split("/")
    if parts[0] in NON_UNIT_CATEGORIES:
        return []
    if parts[0] == "003motion":
        if len(parts) > 3:
            match = CODENAME.fullmatch(parts[3])
            return [match] if match else []
        return []
    return [m for part in parts for m in CODENAME.finditer(part)]


def vs2_codenames(root: Path) -> dict[int, dict]:
    """Unit codenames named by VS2 authoring paths, with the categories they occur in."""
    found: dict[int, dict] = {}
    path = root / "vs2" / "authoring_paths.tsv"
    for line in path.read_text(encoding="utf-8").splitlines():
        pack, authoring = line.split("\t", 1)
        category = authoring.split("/", 1)[0]
        for match in path_codenames(authoring):
            unit_id = codename_to_id(match)
            entry = found.setdefault(unit_id, {"codename": match.group(0),
                                               "categories": Counter(), "packs": set()})
            entry["categories"][category] += 1
            entry["packs"].add(pack)
    return found


def load_pack_names(name_map: Path) -> dict[str, str]:
    """Pack hash -> readable pack name from src/assets/fhm2d-name-map.generated.json."""
    data = json.loads(name_map.read_text(encoding="utf-8"))
    return {e["hashName"].upper().replace("0X", "0x"): e["name"] for e in data["entries"]}


def unit_label(record: dict, pack_names: dict[str, str]) -> str | None:
    """Codename of a resource pack whose name encodes this very unit id.

    Shared packs (one sound bank behind many reserved ids, a template unit's
    effect pack) name another unit, so their names are never used as labels.
    """
    for version in reversed(VERSIONS):
        resources = record[version]["resources"]
        if not resources:
            continue
        for column in ("msc", "param", "model", "motion", "effect", "sound"):
            name = pack_names.get(resources[column]["pack"])
            match = CODENAME.search(name) if name else None
            if match and codename_to_id(match) == record["id"]:
                return match.group(0)
    return None


def build_units(versions: dict, codenames: dict, pack_names: dict) -> list[dict]:
    all_ids = set(codenames)
    for data in versions.values():
        all_ids |= set(data["idTable"]) | set(data["roster"])
    units = []
    for unit_id in sorted(all_ids):
        record = {"id": unit_id, "kind": series_kind(unit_id)}
        if unit_id in codenames:
            entry = codenames[unit_id]
            record["vs2Codename"] = entry["codename"]
            record["vs2PathCategories"] = dict(sorted(entry["categories"].items()))
            record["vs2PathPackCount"] = len(entry["packs"])
        for version, data in versions.items():
            resources = data["idTable"].get(unit_id)
            record[version] = {
                "inIdTable": resources is not None,
                "inRoster": unit_id in data["roster"],
                "missingPacks": [] if resources is None else
                [c for c, r in resources.items() if not r["present"]],
                "resources": resources,
            }
        record["label"] = record.get("vs2Codename") or unit_label(record, pack_names)
        record["packNames"] = sorted({
            f"{column}:{pack_names.get(r['pack'], r['pack'])}"
            for version in VERSIONS if record[version]["resources"]
            for column, r in record[version]["resources"].items() if r["present"]
        })
        units.append(record)
    return units


def summarize(units: list[dict]) -> dict[str, list[int]]:
    summary: dict[str, list[int]] = defaultdict(list)
    for u in units:
        vs2, xb, ob = (u[v] for v in VERSIONS)
        if "vs2Codename" in u and not vs2["inIdTable"]:
            summary["vs2_paths_without_vs2_id"].append(u["id"])
        for version in VERSIONS:
            state = u[version]
            if state["inIdTable"] and state["missingPacks"]:
                summary[f"{version}_id_with_missing_packs"].append(u["id"])
            if state["inRoster"] and not state["inIdTable"]:
                summary[f"{version}_roster_without_id"].append(u["id"])
            if u["kind"] in ("main", "series_9xx") and state["inIdTable"] and not state["inRoster"]:
                summary[f"{version}_{u['kind']}_id_not_in_roster"].append(u["id"])
        for older in ("vs2", "xb"):
            if u[older]["inIdTable"] and not ob["inIdTable"]:
                summary[f"{older}_id_dropped_by_ob"].append(u["id"])
            if u[older]["inRoster"] and not ob["inRoster"]:
                summary[f"{older}_roster_dropped_by_ob"].append(u["id"])
        if vs2["inIdTable"] and not xb["inIdTable"]:
            summary["vs2_id_dropped_by_xb"].append(u["id"])
    return summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", required=True, type=Path, help="data-mining output root")
    parser.add_argument("--name-map", required=True, type=Path,
                        help="src/assets/fhm2d-name-map.generated.json")
    args = parser.parse_args(argv)
    versions = {v: load_version(args.root, v) for v in VERSIONS}
    units = build_units(versions, vs2_codenames(args.root), load_pack_names(args.name_map))

    shared = args.root / "_shared"
    shared.mkdir(parents=True, exist_ok=True)
    (shared / "unit_registry.json").write_text(
        json.dumps(units, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"units seen: {len(units)} -> {shared / 'unit_registry.json'}")
    for version in VERSIONS:
        kinds = Counter((u["kind"], u[version]["inIdTable"], u[version]["inRoster"]) for u in units
                        if u[version]["inIdTable"] or u[version]["inRoster"])
        print(f"[{version}] (kind, inIdTable, inRoster): {dict(sorted(kinds.items()))}")

    summary = summarize(units)
    labels = {u["id"]: u["label"] for u in units}
    for key, ids in sorted(summary.items()):
        print(f"{key}: {len(ids)}")
    report = {key: [{"id": i, "label": labels[i]} for i in ids] for key, ids in sorted(summary.items())}
    (shared / "unit_registry_summary.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
