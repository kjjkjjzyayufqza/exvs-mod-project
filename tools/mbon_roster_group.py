#!/usr/bin/env python3
"""Put MBON's 146 added units in one new, ordered series.

Run after ``mbon_roster_mod.py build`` and before repacking the five packages.
This edits only the MBON workspace. It never writes the game or its eboot.
``build`` keeps complete before-files and ``verify`` checks every changed field.
Native selection evidence: docs/mbon-gvs/mbon-roster-mod.md, sections 1-3.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mbon_ntxl  # noqa: E402
import mbon_roster_mod as roster  # noqa: E402
from vs2_table import FieldTable  # noqa: E402


SERIES_KEY = "SERIES_EXVS_MOD_NONPLAYER"
# This is a new project-owned ID. Stock IDs need not hash their display key.
SERIES_ROW_ID = zlib.crc32(SERIES_KEY.encode("ascii"))
TEMPLATE_SERIES_KEY = "SERIES_100"
SERIES_ORDER_FIELDS = (0x273CB684, 0xC0922304)
GROUPS = (("boss", 39), ("warship", 10), ("npc", 97))
ROWS_PER_PAGE = 5
EXPECTED_PLAYERS = 186
PACKAGE_HASHES = {
    "012list/character_list": "DFD38C70",
    "012list/boss_list": "367CF942",
    "012list/zako_list": "C5E73FE8",
    "012list/series_list": "B7367090",
    "010localizedtext/system": "1212B83E",
}
# The six NTXL language IDs are checked against the actual workspace members.
SERIES_NAMES = {
    1: "\u30dc\u30b9 / \u6226\u8266 / NPC",
    2: "Boss / Warships / NPC",
    8: "\ubcf4\uc2a4 / \uc804\ud568 / NPC",
    11: "Boss / \u6230\u8266 / NPC",
    12: "Boss / \u6230\u8266 / NPC",
    3: "Boss / Vaisseaux / PNJ",
}


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_json(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")


def cells(table: FieldTable, row_id: int) -> dict[str, object]:
    return {f"{field_hash:08X}": table.get(row_id, field_hash) for field_hash in sorted(table.fields)}


def rows_digest(table: FieldTable, row_ids: list[int]) -> str:
    snapshot = {str(row_id): cells(table, row_id) for row_id in row_ids}
    return sha256(json.dumps(snapshot, sort_keys=True, ensure_ascii=True).encode("utf-8"))


def unit_kind(unit_id: int) -> str:
    if unit_id >= 80000:
        return "boss"
    if 60000 <= unit_id < 61000:
        return "warship"
    if 70000 <= unit_id < 72000:
        return "npc"
    raise ValueError(f"unit {unit_id} is outside the non-player ranges")


def load_units(path: Path) -> list[dict]:
    data = json.loads(path.read_text(encoding="utf-8"))
    units = data["units"]
    validate_units(units)
    return units


def validate_units(units: list[dict]) -> None:
    ids = [unit["uid"] for unit in units]
    if len(ids) != 146 or len(set(ids)) != 146:
        raise ValueError("the unit report must contain exactly 146 unique units")
    for kind, expected in GROUPS:
        actual = sum(unit_kind(unit_id) == kind for unit_id in ids)
        if actual != expected:
            raise ValueError(f"expected {expected} {kind} units, got {actual}")


def layout_units(units: list[dict]) -> tuple[list[dict], list[dict], int]:
    validate_units(units)
    entries = []
    sections = []
    first_row = 0
    for kind, count in GROUPS:
        section_units = sorted((unit for unit in units if unit_kind(unit["uid"]) == kind),
                               key=lambda unit: unit["uid"])
        sections.append({"kind": kind, "count": count, "first_select_order": first_row,
                         "rows": (count + roster.UNITS_PER_ROW - 1) // roster.UNITS_PER_ROW})
        for index, unit in enumerate(section_units):
            order = first_row + index // roster.UNITS_PER_ROW
            minor = index % roster.UNITS_PER_ROW
            entries.append({"uid": unit["uid"], "name": unit["name"], "kind": kind,
                            "series_id": SERIES_ROW_ID, "select_order": order,
                            "select_order_minor": minor, "page": order // ROWS_PER_PAGE + 1,
                            "row": order % ROWS_PER_PAGE + 1, "column": minor + 1})
        first_row += sections[-1]["rows"]
    return entries, sections, first_row


def prepare_roster_plan(ws: roster.Workspace, units: list[roster.Unit]) -> None:
    """Apply the same layout to a fresh normal roster build, before any writes."""
    entries, _, _ = layout_units([{"uid": unit.unit_id, "name": unit.name} for unit in units])
    template_id = ws.series_by_key(TEMPLATE_SERIES_KEY)
    if SERIES_ROW_ID in ws.series.rows:
        if ws.series.get(SERIES_ROW_ID, roster.SERIES_TEXT_KEY) != SERIES_KEY:
            raise ValueError(f"series ID collision at 0x{SERIES_ROW_ID:08X}")
    else:
        if any(ws.series.get(row_id, roster.SERIES_TEXT_KEY) == SERIES_KEY for row_id in ws.series.rows):
            raise ValueError(f"series key {SERIES_KEY} has an unexpected row ID")
        ws.series.add_row(SERIES_ROW_ID, template_id)
        ws.series.set(SERIES_ROW_ID, roster.SERIES_TEXT_KEY, SERIES_KEY)
        for field_hash in SERIES_ORDER_FIELDS:
            last = max(ws.series.get(row_id, field_hash) for row_id in ws.series.rows if row_id != SERIES_ROW_ID)
            ws.series.set(SERIES_ROW_ID, field_hash, last + 1)
    by_id = {unit.unit_id: unit for unit in units}
    for entry in entries:
        unit = by_id[entry["uid"]]
        unit.series_id = SERIES_ROW_ID
        unit.select_order = entry["select_order"]
        unit.select_minor = entry["select_order_minor"]
    first = units[0]
    for path, (language, _, lookup) in ws.texts.items():
        if language not in SERIES_NAMES:
            raise ValueError(f"unsupported system text language {language}")
        if SERIES_KEY in lookup:
            if lookup[SERIES_KEY] != SERIES_NAMES[language]:
                raise ValueError(f"unexpected existing text for {SERIES_KEY} in {path}")
        elif not any(member == path.name and key == SERIES_KEY for member, key, _ in first.new_texts):
            first.new_texts.append((path.name, SERIES_KEY, SERIES_NAMES[language]))


def input_paths(ws: roster.Workspace) -> list[Path]:
    series_paths = roster.members(ws.root / "012list" / "series_list")
    if len(series_paths) != 1:
        raise ValueError("expected one series_list member")
    if len(ws.character_lists) != 7 or len(ws.texts) != 6:
        raise ValueError("expected seven character lists and six system text members")
    return sorted([*ws.character_lists, ws.boss_path, ws.zako_path, series_paths[0], *ws.texts])


def player_ids(ws: roster.Workspace, units: list[dict]) -> list[int]:
    added = {unit["uid"] for unit in units}
    listed = set(ws.base_list.rows)
    if not added <= listed:
        raise ValueError(f"build the roster first; missing units: {sorted(added - listed)}")
    players = sorted(listed - added)
    if len(players) != EXPECTED_PLAYERS or len(listed) != EXPECTED_PLAYERS + len(added):
        raise ValueError("expected exactly the original 186 player rows plus the 146 added rows")
    for path, table in ws.character_lists.items():
        if set(table.rows) != listed:
            raise ValueError(f"{path} has a different unit set")
    return players


def make_plan(ws: roster.Workspace, units: list[dict], source: Path) -> dict:
    paths = input_paths(ws)
    players = player_ids(ws, units)
    template_id = ws.series_by_key(TEMPLATE_SERIES_KEY)
    if SERIES_ROW_ID in ws.series.rows:
        raise ValueError(f"series ID 0x{SERIES_ROW_ID:08X} already exists; use verify for a built workspace")
    if any(ws.series.get(row_id, roster.SERIES_TEXT_KEY) == SERIES_KEY for row_id in ws.series.row_ids()):
        raise ValueError(f"series text key {SERIES_KEY} is already used by another row")
    for path, (language, _, lookup) in ws.texts.items():
        if language not in SERIES_NAMES:
            raise ValueError(f"unsupported system text language {language} in {path}")
        if SERIES_KEY in lookup:
            raise ValueError(f"text key {SERIES_KEY} already exists in {path}")
    orders = {f"{field_hash:08X}": max(ws.series.get(row_id, field_hash)
              for row_id in ws.series.row_ids()) + 1 for field_hash in SERIES_ORDER_FIELDS}
    entries, sections, first_row = layout_units(units)
    return {
        "format": 1, "workspace": str(ws.root.resolve()), "unit_report": str(source.resolve()),
        "unit_report_sha256": sha256(source.read_bytes()), "runtime": "untested",
        "series": {"key": SERIES_KEY, "id": SERIES_ROW_ID, "id_hex": f"0x{SERIES_ROW_ID:08X}",
                   "id_algorithm": "IEEE CRC32 of the new ASCII text key; collision checked",
                   "template_key": TEMPLATE_SERIES_KEY, "template_id": template_id,
                   "copied_logo_and_resource_fields": {key: value for key, value in cells(ws.series, template_id).items()
                                                       if int(key, 16) not in (*SERIES_ORDER_FIELDS, roster.SERIES_TEXT_KEY)},
                   "sort_fields": orders,
                   "names": {path.name: {"language": language, "name": SERIES_NAMES[language]}
                             for path, (language, _, _) in ws.texts.items()}},
        "layout": {"units_per_row": roster.UNITS_PER_ROW, "rows_per_page": ROWS_PER_PAGE,
                   "category_starts_new_row": True, "rows": first_row,
                   "pages": (first_row + ROWS_PER_PAGE - 1) // ROWS_PER_PAGE, "sections": sections},
        "original_player_ids": players, "units": entries,
        "packages": [{"package": package, "archive": archive} for package, archive in PACKAGE_HASHES.items()],
        "before_files": [{"path": path.relative_to(ws.root).as_posix(), "sha256": sha256(path.read_bytes())}
                         for path in paths],
    }


def capture_backup(ws: roster.Workspace, plan: dict, output: Path) -> None:
    backup = output / "backup"
    if backup.exists():
        raise ValueError(f"{backup} already exists; preserve it and use verify or choose another output")
    backup.mkdir(parents=True)
    for path in input_paths(ws):
        destination = backup / path.relative_to(ws.root)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, destination)
    snapshots = {path.relative_to(ws.root).as_posix(): {
        str(row_id): cells(table, row_id) for row_id in plan["original_player_ids"]}
        for path, table in ws.character_lists.items()}
    write_json(backup / "original_player_rows.json", snapshots)
    write_json(backup / "manifest.json", {"files": plan["before_files"],
                                        "original_player_ids": plan["original_player_ids"]})


def apply_plan(ws: roster.Workspace, plan: dict) -> dict[Path, bytes]:
    ws.series.add_row(SERIES_ROW_ID, plan["series"]["template_id"])
    ws.series.set(SERIES_ROW_ID, roster.SERIES_TEXT_KEY, SERIES_KEY)
    for field_hash, value in plan["series"]["sort_fields"].items():
        ws.series.set(SERIES_ROW_ID, int(field_hash, 16), value)
    for unit in plan["units"]:
        unit_id = unit["uid"]
        for table in ws.character_lists.values():
            table.set(unit_id, roster.SERIES_ID, SERIES_ROW_ID)
            table.set(unit_id, roster.SELECT_ORDER, unit["select_order"])
            table.set(unit_id, roster.SELECT_ORDER_MINOR, unit["select_order_minor"])
        for table in (ws.boss, ws.zako):
            if unit_id in table.rows:
                table.set(unit_id, roster.SERIES_ID, SERIES_ROW_ID)
    outputs = {path: table.build() for path, table in ws.character_lists.items()}
    outputs[ws.boss_path] = ws.boss.build()
    outputs[ws.zako_path] = ws.zako.build()
    outputs[roster.members(ws.root / "012list" / "series_list")[0]] = ws.series.build()
    for path, (language, entries, _) in ws.texts.items():
        updated = mbon_ntxl.add(entries, [(SERIES_KEY, SERIES_NAMES[language])])
        outputs[path] = mbon_ntxl.encode(mbon_ntxl.build(language, updated))
    return outputs


def compare_fields(before: FieldTable, after: FieldTable, allowed: dict[int, set[int]], label: str) -> int:
    if before.fields != after.fields or set(before.rows) != set(after.rows):
        raise ValueError(f"{label}: table schema or row IDs changed")
    changes = 0
    for row_id in before.row_ids():
        for field_hash in before.fields:
            if before.get(row_id, field_hash) != after.get(row_id, field_hash):
                if field_hash not in allowed.get(row_id, set()):
                    raise ValueError(f"{label}: unexpected change at row {row_id}, field 0x{field_hash:08X}")
                changes += 1
    return changes


def verify(workspace: Path, output: Path) -> dict:
    plan = json.loads((output / "plan.json").read_text(encoding="utf-8"))
    backup = output / "backup"
    for item in plan["before_files"]:
        if sha256((backup / item["path"]).read_bytes()) != item["sha256"]:
            raise ValueError(f"backup hash mismatch: {item['path']}")
    before = roster.Workspace(backup)
    current = roster.Workspace(workspace)
    players = plan["original_player_ids"]
    units = plan["units"]
    added = {unit["uid"] for unit in units}
    if player_ids(current, units) != players:
        raise ValueError("original player IDs changed")
    character_allowed = {unit_id: {roster.SERIES_ID, roster.SELECT_ORDER, roster.SELECT_ORDER_MINOR}
                         for unit_id in added}
    proof = []
    for path, table in current.character_lists.items():
        relative = path.relative_to(workspace)
        original = before.character_lists[backup / relative]
        changed = compare_fields(original, table, character_allowed, str(relative))
        if rows_digest(original, players) != rows_digest(table, players):
            raise ValueError(f"{relative}: the original 186 player rows changed")
        if any(bytes(original.rows[row_id]) != bytes(table.rows[row_id]) for row_id in players):
            raise ValueError(f"{relative}: original player row bytes changed")
        selected = sorted((table.get(unit_id, roster.SELECT_ORDER), table.get(unit_id, roster.SELECT_ORDER_MINOR), unit_id)
                          for unit_id in table.row_ids() if table.get(unit_id, roster.SERIES_ID) == SERIES_ROW_ID)
        expected = [(unit["select_order"], unit["select_order_minor"], unit["uid"]) for unit in units]
        if selected != expected:
            raise ValueError(f"{relative}: new series membership or order differs")
        for unit in units:
            if table.get(unit["uid"], roster.SELECTABLE) == 0:
                raise ValueError(f"{relative}: added unit {unit['uid']} is not selectable")
        proof.append({"path": relative.as_posix(), "rows": len(table.rows), "new_series_units": len(selected),
                      "original_player_rows": len(players), "original_player_all_fields_unchanged": True,
                      "original_player_row_bytes_unchanged": True, "original_player_rows_sha256": rows_digest(table, players),
                      "changed_cells": changed, "sha256": sha256(path.read_bytes())})
    display_proof = []
    for label, original, table in (("boss_list", before.boss, current.boss), ("zako_list", before.zako, current.zako)):
        changed = compare_fields(original, table, {unit_id: {roster.SERIES_ID} for unit_id in added}, label)
        target_rows = sorted(added & set(table.rows))
        if any(table.get(unit_id, roster.SERIES_ID) != SERIES_ROW_ID for unit_id in target_rows):
            raise ValueError(f"{label}: a non-player display row still uses another series")
        display_proof.append({"table": label, "grouped_rows": target_rows, "changed_cells": changed})
    if set(current.series.rows) != set(before.series.rows) | {SERIES_ROW_ID}:
        raise ValueError("series_list must contain precisely one new row")
    if current.series.fields != before.series.fields:
        raise ValueError("series_list schema changed")
    for row_id in before.series.row_ids():
        if cells(before.series, row_id) != cells(current.series, row_id):
            raise ValueError(f"existing series {row_id} changed")
    expected_series = cells(before.series, plan["series"]["template_id"])
    expected_series[f"{roster.SERIES_TEXT_KEY:08X}"] = SERIES_KEY
    expected_series.update(plan["series"]["sort_fields"])
    if cells(current.series, SERIES_ROW_ID) != expected_series:
        raise ValueError("new series does not match the planned label, sort order and stock logo")
    text_proof = []
    for path, (language, entries, _) in current.texts.items():
        _, old_entries, _ = before.texts[backup / path.relative_to(workspace)]
        if entries != old_entries + [(SERIES_KEY, SERIES_NAMES[language])]:
            raise ValueError(f"{path}: existing text entries changed or the new series text is missing")
        text_proof.append({"member": path.name, "language": language, "name": SERIES_NAMES[language],
                           "original_entries_unchanged": True, "before_count": len(old_entries), "after_count": len(entries)})
    report = {**plan, "status": "verified_workspace", "backup": str(backup.resolve()),
              "proof": {"character_lists": proof, "display_lists": display_proof,
                        "existing_series_rows_unchanged": len(before.series.rows), "series_rows": len(current.series.rows),
                        "texts": text_proof, "only_planned_fields_changed": True},
              "after_files": [{"path": path.relative_to(workspace).as_posix(), "sha256": sha256(path.read_bytes())}
                              for path in input_paths(current)]}
    write_json(output / "report.json", report)
    return report


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("plan", "build", "verify"))
    parser.add_argument("workspace", type=Path)
    parser.add_argument("--units", type=Path, help="player_moves/report.json (default: inside workspace)")
    parser.add_argument("--output", type=Path, help="plan, backup and report directory (default: player_moves/series_group)")
    args = parser.parse_args()
    workspace = args.workspace.resolve()
    source = (args.units or workspace / "player_moves" / "report.json").resolve()
    output = (args.output or workspace / "player_moves" / "series_group").resolve()
    try:
        if args.command == "verify":
            report = verify(workspace, output)
            print(f"PASS: {len(report['units'])} units in new series 0x{SERIES_ROW_ID:08X}; "
                  "7 x 186 original player rows unchanged; 6 pages; six localized labels")
            print(output / "report.json")
            return
        ws = roster.Workspace(workspace)
        plan = make_plan(ws, load_units(source), source)
        if args.command == "build":
            capture_backup(ws, plan, output)
        write_json(output / "plan.json", plan)
        if args.command == "build":
            outputs = apply_plan(ws, plan)
            for path, data in outputs.items():
                temporary = path.with_name(path.name + ".series-group.tmp")
                temporary.write_bytes(data)
                temporary.replace(path)
            print(f"Built {len(outputs)} workspace members; game archives unchanged")
        else:
            print(f"Planned {len(plan['units'])} units, {plan['layout']['rows']} rows, {plan['layout']['pages']} pages")
        print(output / "plan.json")
    except (ValueError, KeyError, OSError) as error:
        parser.exit(1, f"error: {error}\n")


if __name__ == "__main__":
    main()
