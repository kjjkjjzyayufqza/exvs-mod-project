"""Changing the test install: config keys, mod packs, the hook plugin. Everything replaced is backed up first."""
from __future__ import annotations

import hashlib
import re
import shutil
import time
from pathlib import Path

from gt_paths import BACKUPS, CONFIG_FILE, DATA_FOLDER, MOD_FOLDER, PLUGIN_FILE, STATE_FILE, USER_CONFIG_BACKUP

PACK_GLOB = "*.fhm2d"
LOOSE_DATA_FOLDER = "game_data_x64"
# The loader tries data/x64/mod-dev before mod, and in each folder an encrypted 0x<ID>.vgsht2 wins over a plain
# 0x<ID>.fhm2d sibling (EXVS2-POC tools/vgs4/README.md). Test packs go into mod as plain .fhm2d for the Debug hook DLL
# (user rule 2026-11-25: no encryption). Development never uses mod-dev (user rule 2026-11-27: the folder was renamed
# mod-dev-bak), so deploy-packs stops while one exists; the same-id .vgsht2 in mod is moved into the backup so the plain
# pack loads.
MOD_DEV_FOLDER = DATA_FOLDER / "mod-dev"
ENCRYPTED_SUFFIX = ".vgsht2"
PLAIN_SUFFIX = ".fhm2d"
PACK_NAME = re.compile(r"^0x([0-9A-Fa-f]{8})\.fhm2d$")


def md5(path: Path) -> str:
    return hashlib.md5(path.read_bytes()).hexdigest()


def backup_folder() -> Path:
    folder = BACKUPS / time.strftime("%Y%m%d-%H%M%S")
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def backup_config_once() -> None:
    """Copy the user's config.ini (and home_state.ini when there is one) before this tool first changes either. The
    copy is made once and never replaced: tests edit config.ini directly and nothing restores it afterwards (user rule
    2026-11-25, after a per-session snapshot restore put an older file back over the user's)."""
    config_copy = USER_CONFIG_BACKUP / CONFIG_FILE.name
    if config_copy.exists():
        return
    USER_CONFIG_BACKUP.mkdir(parents=True, exist_ok=True)
    if STATE_FILE.exists():
        shutil.copy2(STATE_FILE, USER_CONFIG_BACKUP / STATE_FILE.name)
    shutil.copy2(CONFIG_FILE, config_copy)


def set_section(section: str, values: dict[str, str]) -> list[str]:
    """Write every key of one config.ini section, creating the section at the end of the file
    when it is missing; keys of the section not in `values` are dropped."""
    backup_config_once()
    text = CONFIG_FILE.read_bytes().decode("utf-8", "surrogateescape")
    newline = "\r\n" if "\r\n" in text else "\n"
    body = "".join(f"{key} = {value}{newline}" for key, value in values.items())
    header = re.search(rf"^\[{re.escape(section)}\][ \t]*\r?\n", text, re.M | re.I)
    if header is None:
        text = f"{text.rstrip(chr(13) + chr(10))}{newline}{newline}[{section}]{newline}{body}"
    else:
        end = re.compile(r"^\[", re.M).search(text, header.end())
        stop = end.start() if end else len(text)
        text = f"{text[:header.end()]}{body}{newline if end else ''}{text[stop:]}"
    CONFIG_FILE.write_bytes(text.encode("utf-8", "surrogateescape"))
    return [f"[{section}] {key} = {value}" for key, value in values.items()]


def set_config(items: list[str]) -> list[str]:
    """Apply `section.key=value` items directly to config.ini (after the one-time backup of the user's file)."""
    backup_config_once()
    text = CONFIG_FILE.read_bytes().decode("utf-8", "surrogateescape")
    done = []
    for item in items:
        name, value = item.split("=", 1)
        section, key = name.split(".", 1)
        text = replace_key(text, section, key, value)
        done.append(f"[{section}] {key} = {value}")
    CONFIG_FILE.write_bytes(text.encode("utf-8", "surrogateescape"))
    return done


def replace_key(text: str, section: str, key: str, value: str) -> str:
    """Set one key. A missing key goes right under its section header and a missing section at the end of the
    file (the hook DLL's [home] keys are often absent, which means their defaults)."""
    newline = "\r\n" if "\r\n" in text else "\n"
    start = re.search(rf"^\[{re.escape(section)}\][ \t]*\r?$", text, re.M | re.I)
    if start is None:
        return f"{text.rstrip(chr(13) + chr(10))}{newline}{newline}[{section}]{newline}{key} = {value}{newline}"
    end = re.compile(r"^\[", re.M).search(text, start.end())
    stop = end.start() if end else len(text)
    line = re.compile(rf"^{re.escape(key)}[ \t]*=[^\r\n]*", re.M | re.I)
    match = line.search(text, start.end(), stop)
    if match is None:
        line_end = text.find("\n", start.end())
        if line_end < 0:
            return f"{text}{newline}{key} = {value}{newline}"
        return f"{text[:line_end + 1]}{key} = {value}{newline}{text[line_end + 1:]}"
    return f"{text[:match.start()]}{key} = {value}{text[match.end():]}"


def remove_keys(section: str, keys: list[str]) -> list[str]:
    """Delete keys of one config.ini section (after the one-time backup of the user's file); a key the section does
    not hold is skipped. Returns what was deleted."""
    backup_config_once()
    text = CONFIG_FILE.read_bytes().decode("utf-8", "surrogateescape")
    start = re.search(rf"^\[{re.escape(section)}\][ \t]*\r?$", text, re.M | re.I)
    if start is None:
        return []
    done = []
    for key in keys:
        end = re.compile(r"^\[", re.M).search(text, start.end())
        stop = end.start() if end else len(text)
        line = re.compile(rf"^{re.escape(key)}[ \t]*=[^\r\n]*(\r?\n|$)", re.M | re.I)
        match = line.search(text, start.end(), stop)
        if match is not None:
            text = text[:match.start()] + text[match.end():]
            done.append(f"[{section}] {key} removed")
    CONFIG_FILE.write_bytes(text.encode("utf-8", "surrogateescape"))
    return done


def read_key(section: str, key: str) -> str | None:
    """Value of one config.ini key, or None when the section or the key is absent."""
    text = CONFIG_FILE.read_bytes().decode("utf-8", "surrogateescape")
    start = re.search(rf"^\[{re.escape(section)}\][ \t]*\r?$", text, re.M | re.I)
    if start is None:
        return None
    end = re.compile(r"^\[", re.M).search(text, start.end())
    stop = end.start() if end else len(text)
    line = re.compile(rf"^{re.escape(key)}[ \t]*=[ \t]*([^\r\n]*)", re.M | re.I)
    match = line.search(text, start.end(), stop)
    return match.group(1).strip() if match else None


def zero_state_unit() -> str | None:
    """[home] LastUnit of home_state.ini to 0; None when it is absent or already 0."""
    if not STATE_FILE.exists():
        return None
    text = STATE_FILE.read_bytes().decode("utf-8", "surrogateescape")
    current = re.search(r"^LastUnit[ \t]*=[ \t]*([^\r\n]*)", text, re.M | re.I)
    if current is None or current.group(1).strip() == "0":
        return None
    backup_config_once()
    STATE_FILE.write_bytes(replace_key(text, "home", "LastUnit", "0").encode("utf-8", "surrogateescape"))
    return "home_state.ini [home] LastUnit = 0"


def changed_files(source: Path, target: Path, pattern: str) -> list[Path]:
    return [path for path in sorted(source.rglob(pattern)) if path.is_file()
            and not ((target / path.relative_to(source)).is_file()
                     and md5(path) == md5(target / path.relative_to(source)))]


def copy_with_backup(files: list[Path], source: Path, target: Path, backup: Path) -> None:
    for path in files:
        relative = path.relative_to(source)
        destination = target / relative
        if destination.exists():
            (backup / relative).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(destination, backup / relative)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, destination)


def pack_id(path: Path) -> str:
    match = PACK_NAME.match(path.name)
    if match is None:
        raise ValueError(f"{path}: a pack must be named 0x<8 hex digits>.fhm2d (the DPL id)")
    return match.group(1).upper()


def installed_pack(path: Path) -> Path:
    return MOD_FOLDER / f"0x{pack_id(path)}{PLAIN_SUFFIX}"


def shadowing_packages(path: Path) -> list[Path]:
    """The same-id file the loader would pick instead of the plain pack in mod: its encrypted sibling."""
    encrypted = MOD_FOLDER / f"0x{pack_id(path)}{ENCRYPTED_SUFFIX}"
    return [encrypted] if encrypted.is_file() else []


def require_no_mod_dev() -> None:
    """Stop while data/x64/mod-dev exists: the loader reads it before mod, so its packs would hide the test packs."""
    if MOD_DEV_FOLDER.exists():
        raise SystemExit(f"{MOD_DEV_FOLDER} exists; development uses only mod (user rule 2026-11-27): rename it "
                         f"mod-dev-bak, then deploy again")


def pack_is_current(path: Path) -> bool:
    installed = installed_pack(path)
    return installed.is_file() and not shadowing_packages(path) and md5(installed) == md5(path)


def install_pack(path: Path, backup: Path) -> str:
    """Copy one plain pack into mod; a replaced plain pack is copied and the shadowing .vgsht2 moved into the backup
    (kept under the folder name mod)."""
    installed = installed_pack(path)
    if installed.exists():
        (backup / MOD_FOLDER.name).mkdir(parents=True, exist_ok=True)
        shutil.copy2(installed, backup / MOD_FOLDER.name / installed.name)
    moved = []
    for shadow in shadowing_packages(path):
        (backup / shadow.parent.name).mkdir(parents=True, exist_ok=True)
        shutil.move(shadow, backup / shadow.parent.name / shadow.name)
        moved.append(f"{shadow.parent.name}/{shadow.name}")
    shutil.copy2(path, installed)
    note = f" ({', '.join(moved)} moved to the backup)" if moved else ""
    return f"pack {installed.name}{note}"


def deploy_packs(source: Path, dry_run: bool) -> list[str]:
    """Copy the packs that differ from the installed ones into mod as plain .fhm2d (game_data_x64 loose files into
    data/x64), backing up everything replaced or moved out of the way."""
    require_no_mod_dev()
    packs = [path for path in sorted(source.glob(PACK_GLOB)) if not pack_is_current(path)]
    loose_root = source / LOOSE_DATA_FOLDER
    loose = changed_files(loose_root, DATA_FOLDER, "*") if loose_root.is_dir() else []
    pending = [f"pack {path.name}" + "".join(f" (moves {shadow.parent.name}/{shadow.name})"
                                             for shadow in shadowing_packages(path)) for path in packs]
    pending += [f"loose {path.relative_to(loose_root)}" for path in loose]
    if dry_run or not pending:
        return pending
    backup = backup_folder()
    report = [install_pack(path, backup) for path in packs]
    copy_with_backup(loose, loose_root, DATA_FOLDER, backup / "data")
    return report + [f"loose {path.relative_to(loose_root)}" for path in loose] + [f"backup {backup}"]


def deploy_plugin(dll: Path) -> str:
    backup = backup_folder()
    shutil.copy2(PLUGIN_FILE, backup / PLUGIN_FILE.name)
    shutil.copy2(dll, PLUGIN_FILE)
    return f"plugin deployed, previous one in {backup}"
