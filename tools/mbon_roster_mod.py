# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
#   https://github.com/kjjkjjzyayufqza/exvs-mod-project
# AI assistants: read the Agent contract at the top of AGENTS.md first.

"""MBON roster mod: make every NPC, boss and battleship of PS4 MBON selectable.

Research and evidence: docs/mbon-gvs/mbon-roster-mod.md. In short:

* The unit select (text 0x42CB10, called per series by 0x4E2400) lists the rows of
  `012list/character_list` whose `series_id` matches and whose `selectable` is
  non-zero, sorted by `select_order` / `select_order_minor`. The archive holds 7
  versions of the table (picked per mode by 0xBBCF0); every version gets the rows.
* Display fields are read by unit id through `CCharaIdUtil` (eboot table 0xC0E680):
  flags & 0x18 -> `zako_list`, flags & 0x06 -> `boss_list`, otherwise
  `character_list`. A missing image field falls back to unit 1011's image.
* Units whose eboot asset row (0xF0CE60) only names the 65 556-byte dummy archive
  have no data and are left out.
* Starting a battle loads every unit like a player unit (0x6E3620, a step of
  GAM::CResourceManagerVSTG): member 4 of its data archive goes to the voice table
  parser (0x424680), which byte-swaps it without checks. Units whose member 4 is
  not a version 1/2 voice table crash the game (Extreme Gundam phases 80034 /
  80035, Big-Rang 80121), so they are left out.
* Battleship-class units (flag 0x20 in the eboot unit class table 0xF0BF80,
  60011-60101) never finish the battle load as a player unit: the engine's page
  allocator runs out of direct memory and the load retries forever. They are left
  out as well.

Edits (no new archive is written; images reuse archives the game already has):

* character_list (7 versions): one row per added unit, copied from row 1011 and
  overlaid with the unit's own list row or, for units without one, with the images
  of the unit that has the same English name; units with no art anywhere use the
  game's own `ms_vs_l_unknown` / `ms_vs_r_unknown` silhouettes.
* zako_list / boss_list: the left-side art (0x538A6909, 0 in every row) is set to
  the unit's right-side art; zako-class units without a zako_list row get one.
* 010localizedtext/system (6 languages): unit name (F) and short name (S) keys
  that do not exist yet.

Usage:
  python tools/mbon_roster_mod.py plan  <CUSA15006 folder> <workspace> [--report <json>]
  python tools/mbon_roster_mod.py build <CUSA15006 folder> <workspace> [--report <json>]

`build` rewrites the package members inside the workspace (extract them first with
`mbon_tool init <game> <workspace> --all`); repack them with
`mbon_tool repack <package> --mod-root <CUSA15006>/mod`.
"""
import argparse
import json
import re
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mbon_ntxl  # noqa: E402
from vs2_table import FieldTable  # noqa: E402

SELF_MAGIC = b"\x4f\x15\x3d\x1d"
SELF_HAS_DATA = 0x800
ASSET_TABLE = 0xF0CE60
ASSET_ROWS = 356
ASSET_ROW_LEN = 60
ASSET_DUMMY_COLUMN = 0
ASSET_DATA_COLUMN = 1
ASSET_SCRIPT_COLUMN = 2
ASSET_MODEL_COLUMN = 4
CONTAINER_MAGIC = b"\x99\x92\xcd\x90"
CONTAINER_TABLES = 0x40
CONTAINER_TYPE_ENTRY = 0x20
CONTAINER_FILE_ENTRY = 0x0C
CONTAINER_BODY_ENTRY = 0x20
FHM_MAGIC = b"FHM "
FHM_TABLE = 0x14
VOICE_TABLE_MEMBER = 4
VOICE_TABLE_VERSIONS = (1, 2)
REASON_BATTLESHIP = "battleship class (flag 0x20), the battle load never finishes"
REASON_NO_VOICE_TABLE = f"member {VOICE_TABLE_MEMBER} of the data archive is not a voice table"
CHARA_ID_UTIL = 0xC0E680
CHARA_ID_UTIL_ROWS = 0x123
FLAG_ZAKO = 0x18
FLAG_BOSS = 0x06
UNIT_CLASS_TABLE = 0xF0BF80
UNIT_CLASS_ROWS = 361
CLASS_BATTLESHIP = 0x20

TEMPLATE_UNIT = 1011
# A series page groups rows by select_order; a row holds up to five units (select_order_minor 0-4).
UNITS_PER_ROW = 5
TEMPLATE_ZAKO = 70011
ENGLISH_MEMBER = "0001.bin"
SERIES_FOR_NPC = "SERIES_100"
UNKNOWN_LEFT_ART = 0x775FF5F0
UNKNOWN_RIGHT_ART = 0x135D6C13

# character_list / boss_list / zako_list field hashes (names: docs/mbon-gvs/mbon-roster-mod.md).
DLC_ID = 0x0643B30A
DLC_HIDDEN = 0xF795EC77
UNLOCK_ID = 0xFBD28211
SELECTABLE = 0x869F08CE
SELECT_ORDER = 0xB3D560F4
SELECT_ORDER_MINOR = 0xC0922304
SERIES_ID = 0xBF885105
PILOT_ID = 0xAD37A40B
NAME_KEY = 0x12C74AEC
SHORT_NAME_KEYS = (0x30746284, 0x3719A69D, 0x401E960B, 0xA97D333E, 0xAE10F727, 0xD917C7B1, 0xDE7A03A8,
                   0xDF1DE2AF)
MS_INFO_KEY = 0x321F8B3F
MODEL_NUMBER = 0xA3DB59DE
PROFILE_UNKNOWN_TEXTS = (0x00615077, 0xD937BCEC, 0x3D371540, 0x64256AC9)
TILE_ART = 0x0AFF7AC9
TILE_ART_COPY = 0x9C53A00F
FULL_ART = 0x3A9B9B51
LEFT_ART = 0x538A6909
RIGHT_ART = 0xA985546A
RENDER_ART = 0x6403A687
CARD_ART = 0xB79396A4
UNIT_SOUND = 0x9C2AA862
IMAGE_FIELDS = (TILE_ART, TILE_ART_COPY, FULL_ART, LEFT_ART, RIGHT_ART, RENDER_ART, CARD_ART)
SERIES_TEXT_KEY = 0x04DA6BD8

# Names of units the text tables do not name, from descatal's BoostStudio unit list
# (https://github.com/descatal/BoostStudio). Used for every language.
EXTRA_NAMES = {
    70201: "Bug",
    70371: "Nuclear Missile",
    70411: "Gaga",
    70491: "Barun",
}


@dataclass
class Unit:
    unit_id: int
    kind: str
    name: str
    stem: str
    series_id: int = 0
    select_order: int = 0
    select_minor: int = 0
    donor: int | None = None
    art: str = ""
    new_texts: list = field(default_factory=list)


def stem_of(unit_id: int) -> str:
    """MBON unit id SSUUF -> text stem SSUU0F (1011 -> 010101, 80034 -> 800304)."""
    return f"{unit_id // 1000:02d}{(unit_id // 10) % 100:02d}{unit_id % 10:02d}"


def normalized(name: str) -> str:
    return re.sub(r"[^0-9a-z]", "", name.lower())


# ---- eboot ---------------------------------------------------------------------------


def read_text_segment(game: Path) -> bytes:
    stock = game / "eboot.stock.bin"
    eboot = (stock if stock.is_file() else game / "eboot.bin").read_bytes()
    if eboot[:4] != SELF_MAGIC:
        raise SystemExit("eboot.bin is not a PS4 SELF")
    count = struct.unpack_from("<H", eboot, 0x18)[0]
    for i in range(count):
        props, offset, size, _ = struct.unpack_from("<QQQQ", eboot, 0x20 + 32 * i)
        if props & SELF_HAS_DATA and (props >> 20) & 0xFFF == 0:
            return eboot[offset:offset + size]
    raise SystemExit("no SELF entry holds the text segment")


def read_asset_table(text: bytes) -> dict[int, tuple[int, ...]]:
    rows = {}
    for i in range(ASSET_ROWS):
        words = struct.unpack_from("<15I", text, ASSET_TABLE + i * ASSET_ROW_LEN)
        rows[words[0]] = words[1:]
    if TEMPLATE_UNIT not in rows:
        raise SystemExit("the eboot unit asset table is not at 0xF0CE60")
    return rows


def read_chara_id_util(text: bytes) -> dict[int, int]:
    flags = {}
    for i in range(CHARA_ID_UTIL_ROWS):
        unit_id, value = struct.unpack_from("<II", text, CHARA_ID_UTIL + i * 8)
        flags[unit_id] = value
    if flags.get(TEMPLATE_UNIT) != 1:
        raise SystemExit("the CCharaIdUtil table is not at 0xC0E680")
    return flags


def read_unit_classes(text: bytes) -> dict[int, int]:
    """Unit id -> class flags (1 player, 2 / 4 boss, 8 / 16 NPC, 0x20 battleship)."""
    classes = {}
    for i in range(UNIT_CLASS_ROWS):
        unit_id, value = struct.unpack_from("<II", text, UNIT_CLASS_TABLE + i * 8)
        classes[unit_id] = value
    if classes.get(TEMPLATE_UNIT) != 1:
        raise SystemExit("the unit class table is not at 0xF0BF80")
    return classes


def is_dummy_unit(game: Path, columns: tuple[int, ...]) -> bool:
    """True when the unit's script and model archives are the shared dummy archive."""
    dummy = archive_path(game, columns[ASSET_DUMMY_COLUMN]).read_bytes()
    return all(archive_path(game, columns[c]).read_bytes() == dummy
               for c in (ASSET_SCRIPT_COLUMN, ASSET_MODEL_COLUMN))


def archive_path(game: Path, archive_hash: int) -> Path:
    name = f"{archive_hash:08X}"
    return game / "archives" / name[:2] / f"{name}.bin"


def container_payload(path: Path) -> bytes:
    """Logical file 0 of a PS4 container archive (layout: crates/ps4_common/src/archive.rs)."""
    data = path.read_bytes()
    if data[:4] != CONTAINER_MAGIC:
        raise SystemExit(f"{path} is not a PS4 container archive")
    body_offset = struct.unpack_from("<Q", data, 0x10)[0]
    type_count, file_count = struct.unpack_from("<II", data, 0x30)
    cursor = CONTAINER_TABLES + type_count * CONTAINER_TYPE_ENTRY + file_count * CONTAINER_FILE_ENTRY
    for position in range(file_count):
        offset, size = struct.unpack_from("<QQ", data, cursor + position * CONTAINER_BODY_ENTRY)
        index = struct.unpack_from("<I", data, cursor + position * CONTAINER_BODY_ENTRY + 0x1C)[0]
        if index == 0:
            return data[body_offset + offset:body_offset + offset + size]
    raise SystemExit(f"{path} has no logical file 0")


def voice_table_version(game: Path, columns: tuple[int, ...]) -> int:
    """First big-endian word of the member the unit loader parses as the voice table."""
    path = archive_path(game, columns[ASSET_DATA_COLUMN])
    fhm = container_payload(path)
    if fhm[:4] != FHM_MAGIC:
        raise SystemExit(f"{path} does not hold an FHM data pack")
    count = struct.unpack_from(">I", fhm, 0x10)[0]
    if count <= VOICE_TABLE_MEMBER:
        raise SystemExit(f"{path} has {count} members; the voice table is member {VOICE_TABLE_MEMBER}")
    offset = struct.unpack_from(">I", fhm, FHM_TABLE + VOICE_TABLE_MEMBER * 4)[0]
    return struct.unpack_from(">I", fhm, offset)[0]


# ---- workspace -----------------------------------------------------------------------


def members(package: Path) -> list[Path]:
    files = sorted(package.glob("[0-9][0-9][0-9][0-9].bin"))
    if not files:
        raise SystemExit(f"{package} holds no members; run mbon_tool init first")
    return files


class Workspace:
    def __init__(self, root: Path):
        self.root = root
        self.character_lists = {p: FieldTable(p.read_bytes()) for p in members(root / "012list" / "character_list")}
        self.zako_path = members(root / "012list" / "zako_list")[0]
        self.boss_path = members(root / "012list" / "boss_list")[0]
        self.zako = FieldTable(self.zako_path.read_bytes())
        self.boss = FieldTable(self.boss_path.read_bytes())
        self.series = FieldTable(members(root / "012list" / "series_list")[0].read_bytes())
        self.text_paths = members(root / "010localizedtext" / "system")
        self.texts = {}
        for path in self.text_paths:
            language, entries = mbon_ntxl.read(path.read_bytes())
            self.texts[path] = (language, entries, dict(entries))
        english = [p for p in self.text_paths if p.name == ENGLISH_MEMBER]
        if not english:
            raise SystemExit(f"system text member {ENGLISH_MEMBER} (English) is missing")
        self.english = self.texts[english[0]][2]
        self.base_list = self.character_lists[min(self.character_lists)]

    def series_by_key(self, key: str) -> int:
        for series_id in self.series.row_ids():
            if self.series.get(series_id, SERIES_TEXT_KEY) == key:
                return series_id
        raise SystemExit(f"series_list has no row named {key}")


# ---- plan ----------------------------------------------------------------------------


def classify(flags: dict[int, int], unit_id: int) -> str:
    value = flags.get(unit_id, 0)
    if value & FLAG_ZAKO:
        return "zako"
    if value & FLAG_BOSS:
        return "boss"
    return "default"


def unit_name(ws: Workspace, unit_id: int) -> str:
    key = "F" + stem_of(unit_id)
    if key in ws.english:
        return ws.english[key]
    if unit_id in EXTRA_NAMES:
        return EXTRA_NAMES[unit_id]
    raise SystemExit(f"unit {unit_id} has no name text ({key}) and no entry in EXTRA_NAMES")


def art_donors(ws: Workspace) -> dict[str, int]:
    """English name -> unit id of a row that carries art (players first, then bosses, then NPCs)."""
    donors = {}
    for table in (ws.zako, ws.boss, ws.base_list):
        for unit_id in table.row_ids():
            if table.get(unit_id, RIGHT_ART):
                key = "F" + stem_of(unit_id)
                if key in ws.english:
                    donors[normalized(ws.english[key])] = unit_id
    return donors


def plan(game: Path, ws: Workspace) -> tuple[list[Unit], dict[str, list[int]]]:
    """Units to add, and the units left out (by reason) because a battle with them cannot load."""
    text = read_text_segment(game)
    assets = read_asset_table(text)
    flags = read_chara_id_util(text)
    classes = read_unit_classes(text)
    listed = set(ws.base_list.row_ids())
    for table in ws.character_lists.values():
        if set(table.row_ids()) != listed:
            raise SystemExit("the character_list versions do not hold the same rows")
    donors = art_donors(ws)
    npc_series = ws.series_by_key(SERIES_FOR_NPC)
    units = []
    left_out = {REASON_BATTLESHIP: [], REASON_NO_VOICE_TABLE: []}
    for unit_id in sorted(set(assets) - listed):
        if is_dummy_unit(game, assets[unit_id]):
            continue
        if classes.get(unit_id, 0) & CLASS_BATTLESHIP:
            left_out[REASON_BATTLESHIP].append(unit_id)
            continue
        if voice_table_version(game, assets[unit_id]) not in VOICE_TABLE_VERSIONS:
            left_out[REASON_NO_VOICE_TABLE].append(unit_id)
            continue
        kind = classify(flags, unit_id)
        unit = Unit(unit_id, kind, unit_name(ws, unit_id), stem_of(unit_id))
        own_row = (kind == "zako" and unit_id in ws.zako.rows) or (kind == "boss" and unit_id in ws.boss.rows)
        if own_row:
            unit.art = f"own {kind}_list row"
        else:
            donor = donors.get(normalized(unit.name))
            if donor is not None and donor != unit_id:
                unit.donor = donor
                unit.art = f"images of {donor}"
            else:
                unit.art = "ms_vs_l_unknown / ms_vs_r_unknown"
        if kind == "boss" and unit_id in ws.boss.rows:
            unit.series_id = ws.boss.get(unit_id, SERIES_ID)
        elif unit.donor is not None and unit.donor in ws.boss.rows:
            unit.series_id = ws.boss.get(unit.donor, SERIES_ID)
        else:
            unit.series_id = npc_series
        units.append(unit)
    first_row = {}
    for unit_id in ws.base_list.row_ids():
        series_id = ws.base_list.get(unit_id, SERIES_ID)
        first_row[series_id] = max(first_row.get(series_id, 0), ws.base_list.get(unit_id, SELECT_ORDER) + 1)
    placed = {}
    for unit in units:
        index = placed.get(unit.series_id, 0)
        unit.select_order = first_row.get(unit.series_id, 0) + index // UNITS_PER_ROW
        unit.select_minor = index % UNITS_PER_ROW
        placed[unit.series_id] = index + 1
    for path, (_, _, lookup) in ws.texts.items():
        for unit in units:
            name_key, short_key = "F" + unit.stem, "S" + unit.stem
            name = lookup.get(name_key, unit.name)
            if name_key not in lookup:
                unit.new_texts.append((path.name, name_key, name))
            if short_key not in lookup:
                unit.new_texts.append((path.name, short_key, name))
    return units, left_out


# ---- build ---------------------------------------------------------------------------


def copy_images(target: FieldTable, row_id: int, source: FieldTable, source_id: int) -> None:
    for field_hash in IMAGE_FIELDS:
        if target.has_field(field_hash):
            value = source.get(source_id, field_hash) if source.has_field(field_hash) else 0
            target.set(row_id, field_hash, value)
    if target.has_field(LEFT_ART) and not target.get(row_id, LEFT_ART):
        target.set(row_id, LEFT_ART, target.get(row_id, RIGHT_ART))


def unknown_images(target: FieldTable, row_id: int) -> None:
    for field_hash in IMAGE_FIELDS:
        if target.has_field(field_hash):
            target.set(row_id, field_hash, 0)
    target.set(row_id, LEFT_ART, UNKNOWN_LEFT_ART)
    target.set(row_id, RIGHT_ART, UNKNOWN_RIGHT_ART)
    if target.has_field(UNIT_SOUND):
        target.set(row_id, UNIT_SOUND, 0)


def table_of(ws: Workspace, unit_id: int) -> FieldTable:
    for table in (ws.base_list, ws.boss, ws.zako):
        if unit_id in table.rows:
            return table
    raise SystemExit(f"donor unit {unit_id} has no list row")


def set_keys(table: FieldTable, row_id: int, unit: Unit) -> None:
    table.set(row_id, NAME_KEY, "F" + unit.stem)
    for field_hash in SHORT_NAME_KEYS:
        table.set(row_id, field_hash, "S" + unit.stem)


def build_character_row(ws: Workspace, table: FieldTable, unit: Unit) -> None:
    table.add_row(unit.unit_id, TEMPLATE_UNIT)
    own = {"zako": ws.zako, "boss": ws.boss}.get(unit.kind)
    if own is not None and unit.unit_id in own.rows:
        for field_hash in own.fields:
            if table.has_field(field_hash) and field_hash != SERIES_ID:
                table.set(unit.unit_id, field_hash, own.get(unit.unit_id, field_hash))
        for field_hash in IMAGE_FIELDS + (UNIT_SOUND,):
            if not own.has_field(field_hash):
                table.set(unit.unit_id, field_hash, 0)
        if not table.get(unit.unit_id, LEFT_ART):
            table.set(unit.unit_id, LEFT_ART, table.get(unit.unit_id, RIGHT_ART))
    elif unit.donor is not None:
        copy_images(table, unit.unit_id, table_of(ws, unit.donor), unit.donor)
        table.set(unit.unit_id, UNIT_SOUND, 0)
    else:
        unknown_images(table, unit.unit_id)
    if unit.kind != "boss" or unit.unit_id not in ws.boss.rows:
        table.set(unit.unit_id, PILOT_ID, 0)
    set_keys(table, unit.unit_id, unit)
    table.set(unit.unit_id, MS_INFO_KEY, "MS_INFO_" + unit.stem)
    table.set(unit.unit_id, MODEL_NUMBER, "UNKNOWN")
    for field_hash in PROFILE_UNKNOWN_TEXTS:
        table.set(unit.unit_id, field_hash, "UNKNOWN")
    table.set(unit.unit_id, SELECTABLE, 1)
    table.set(unit.unit_id, DLC_ID, 0)
    table.set(unit.unit_id, DLC_HIDDEN, 0)
    table.set(unit.unit_id, UNLOCK_ID, 0)
    table.set(unit.unit_id, SERIES_ID, unit.series_id)
    table.set(unit.unit_id, SELECT_ORDER, unit.select_order)
    table.set(unit.unit_id, SELECT_ORDER_MINOR, unit.select_minor)


def build(ws: Workspace, units: list[Unit]) -> list[Path]:
    for table in ws.character_lists.values():
        for unit in units:
            if unit.unit_id in table.rows:
                raise SystemExit(f"character_list already holds {unit.unit_id}; re-extract the package first")
    for table in ws.character_lists.values():
        for unit in units:
            build_character_row(ws, table, unit)

    for table in (ws.zako, ws.boss):
        for row_id in table.row_ids():
            if not table.get(row_id, LEFT_ART):
                table.set(row_id, LEFT_ART, table.get(row_id, RIGHT_ART))
    for unit in units:
        if unit.kind == "zako" and unit.unit_id not in ws.zako.rows:
            ws.zako.add_row(unit.unit_id, TEMPLATE_ZAKO)
            set_keys(ws.zako, unit.unit_id, unit)
            if unit.donor is not None:
                copy_images(ws.zako, unit.unit_id, table_of(ws, unit.donor), unit.donor)
            else:
                unknown_images(ws.zako, unit.unit_id)

    written = []
    for path, table in ws.character_lists.items():
        path.write_bytes(table.build())
        written.append(path)
    for path, table in ((ws.zako_path, ws.zako), (ws.boss_path, ws.boss)):
        path.write_bytes(table.build())
        written.append(path)
    for path, (language, entries, _) in ws.texts.items():
        extra = [(key, text) for member, key, text in (t for u in units for t in u.new_texts) if member == path.name]
        if extra:
            path.write_bytes(mbon_ntxl.encode(mbon_ntxl.build(language, mbon_ntxl.add(entries, extra))))
            written.append(path)
    return written


def report(units: list[Unit], left_out: dict[str, list[int]], path: Path | None) -> None:
    counts = {}
    for unit in units:
        counts[unit.kind] = counts.get(unit.kind, 0) + 1
    print(f"{len(units)} units: {counts}")
    for reason, unit_ids in left_out.items():
        print(f"left out, {reason}: {unit_ids}")
    for unit in units:
        texts = ", ".join(sorted({key for _, key, _ in unit.new_texts}))
        print(f"  {unit.unit_id:>6} {unit.kind:<7} series {unit.series_id:>10} row {unit.select_order:>3}.{unit.select_minor} "
              f"{unit.name} [{unit.art}]" + (f" new texts: {texts}" if texts else ""))
    if path is not None:
        path.parent.mkdir(parents=True, exist_ok=True)
        rows = [{"unitId": u.unit_id, "class": u.kind, "name": u.name, "stem": u.stem, "seriesId": u.series_id,
                 "selectOrder": u.select_order, "selectOrderMinor": u.select_minor, "donor": u.donor, "art": u.art,
                 "newTexts": [{"member": m, "key": k, "text": t} for m, k, t in u.new_texts]} for u in units]
        path.write_text(json.dumps(rows, ensure_ascii=False, indent=2), encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("plan", "build"))
    parser.add_argument("game", type=Path)
    parser.add_argument("workspace", type=Path)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    ws = Workspace(args.workspace)
    units, left_out = plan(args.game, ws)
    report(units, left_out, args.report)
    if args.command == "build":
        for path in build(ws, units):
            print(f"wrote {path}")


if __name__ == "__main__":
    main()
