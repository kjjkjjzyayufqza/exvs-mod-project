"""Changing the test install: config keys, mod packs, the hook plugin. Everything is backed up first."""
from __future__ import annotations

import hashlib
import re
import shutil
import time
from pathlib import Path

from gt_paths import BACKUPS, CONFIG_FILE, CONFIG_SNAPSHOT, DATA_FOLDER, MOD_FOLDER, PLUGIN_FILE

PACK_GLOB = "*.fhm2d"
LOOSE_DATA_FOLDER = "game_data_x64"


def md5(path: Path) -> str:
    return hashlib.md5(path.read_bytes()).hexdigest()


def backup_folder() -> Path:
    folder = BACKUPS / time.strftime("%Y%m%d-%H%M%S")
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def set_config(items: list[str]) -> list[str]:
    """Apply `section.key=value` items; the first call of a session snapshots config.ini."""
    if not CONFIG_SNAPSHOT.exists():
        CONFIG_SNAPSHOT.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(CONFIG_FILE, CONFIG_SNAPSHOT)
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
    start = re.search(rf"^\[{re.escape(section)}\][ \t]*\r?$", text, re.M | re.I)
    if start is None:
        raise KeyError(f"config.ini has no section [{section}]")
    end = re.compile(r"^\[", re.M).search(text, start.end())
    stop = end.start() if end else len(text)
    line = re.compile(rf"^{re.escape(key)}[ \t]*=[^\r\n]*", re.M | re.I)
    match = line.search(text, start.end(), stop)
    if match is None:
        raise KeyError(f"[{section}] has no key {key}")
    return f"{text[:match.start()]}{key} = {value}{text[match.end():]}"


def restore_config() -> str:
    if not CONFIG_SNAPSHOT.exists():
        return "no config snapshot: config.ini was not changed by this tool"
    shutil.copy2(CONFIG_SNAPSHOT, CONFIG_FILE)
    CONFIG_SNAPSHOT.unlink()
    return "config.ini restored"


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
