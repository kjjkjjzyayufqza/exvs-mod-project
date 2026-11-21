"""Changing the test install: config keys, mod packs, the hook plugin. Everything is backed up first."""
from __future__ import annotations

import hashlib
import re
import shutil
import time
from pathlib import Path

from gt_paths import (BACKUPS, CONFIG_FILE, CONFIG_SNAPSHOT, DATA_FOLDER, MOD_FOLDER, PLUGIN_FILE, STATE_ABSENT,
                      STATE_FILE, STATE_SNAPSHOT)

PACK_GLOB = "*.fhm2d"
LOOSE_DATA_FOLDER = "game_data_x64"


def md5(path: Path) -> str:
    return hashlib.md5(path.read_bytes()).hexdigest()


def backup_folder() -> Path:
    folder = BACKUPS / time.strftime("%Y%m%d-%H%M%S")
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def snapshot_config() -> None:
    """The first config change of a session keeps the original config.ini and home_state.ini (or that there was no
    state file) for restore_config."""
    if not CONFIG_SNAPSHOT.exists():
        CONFIG_SNAPSHOT.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(CONFIG_FILE, CONFIG_SNAPSHOT)
        if STATE_FILE.exists():
            shutil.copy2(STATE_FILE, STATE_SNAPSHOT)
        else:
            STATE_ABSENT.write_text("", encoding="utf-8")


def set_section(section: str, values: dict[str, str]) -> list[str]:
    """Write every key of one config.ini section, creating the section at the end of the file
    when it is missing; keys of the section not in `values` are dropped."""
    snapshot_config()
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
    """Apply `section.key=value` items; the first call of a session snapshots config.ini."""
    snapshot_config()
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
    file (the hook DLL's [home] keys are often absent, which means their defaults); the snapshot taken first
    puts the file back on `config-restore`."""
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


def restore_config() -> str:
    if not CONFIG_SNAPSHOT.exists():
        return "no config snapshot: config.ini was not changed by this tool"
    shutil.copy2(CONFIG_SNAPSHOT, CONFIG_FILE)
    CONFIG_SNAPSHOT.unlink()
    if STATE_SNAPSHOT.exists():
        shutil.copy2(STATE_SNAPSHOT, STATE_FILE)
        STATE_SNAPSHOT.unlink()
        return "config.ini and home_state.ini restored"
    if STATE_ABSENT.exists():
        STATE_FILE.unlink(missing_ok=True)
        STATE_ABSENT.unlink()
        return "config.ini restored, home_state.ini removed (there was none)"
    return "config.ini restored"


def zero_state_unit() -> str | None:
    """[home] LastUnit of home_state.ini to 0 (the snapshot taken first puts it back); None when it is absent or 0."""
    if not STATE_FILE.exists():
        return None
    text = STATE_FILE.read_bytes().decode("utf-8", "surrogateescape")
    current = re.search(r"^LastUnit[ \t]*=[ \t]*([^\r\n]*)", text, re.M | re.I)
    if current is None or current.group(1).strip() == "0":
        return None
    snapshot_config()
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


def deploy_packs(source: Path, dry_run: bool) -> list[str]:
    """Copy the packs (and game_data_x64 loose files) that differ from the game's."""
    packs = [path for path in sorted(source.glob(PACK_GLOB))
             if not ((MOD_FOLDER / path.name).is_file() and md5(path) == md5(MOD_FOLDER / path.name))]
    loose_root = source / LOOSE_DATA_FOLDER
    loose = changed_files(loose_root, DATA_FOLDER, "*") if loose_root.is_dir() else []
    report = [f"pack {path.name}" for path in packs] + [f"loose {path.relative_to(loose_root)}" for path in loose]
    if dry_run or not report:
        return report
    backup = backup_folder()
    copy_with_backup(packs, source, MOD_FOLDER, backup / "mod")
    copy_with_backup(loose, loose_root, DATA_FOLDER, backup / "data")
    return report + [f"backup {backup}"]


def deploy_plugin(dll: Path) -> str:
    backup = backup_folder()
    shutil.copy2(PLUGIN_FILE, backup / PLUGIN_FILE.name)
    shutil.copy2(dll, PLUGIN_FILE)
    return f"plugin deployed, previous one in {backup}"
