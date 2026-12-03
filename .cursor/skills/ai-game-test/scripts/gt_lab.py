"""Local multi-client lab: up to four clients of one install on one PC, matched by a local HomeHost server.

The game is not copied. Lab client N runs `<game>\\vsac27_Release.exe <game>\\lab\\pN`: the hook DLL reads config.ini,
card.ini and the 27\\ save folder from that instance folder (it writes a new random card.ini there on the first boot)
and stops at boot when another client already uses the folder, the Serial or the bind address. Every client sits on the
loopback interface (bind address 127.0.0.N) and talks to HomeHost, the EXVS2-POC Server-Over build kept in lab\\homehost,
on 127.0.0.1:28080 (HTTP) and 3478 / 3479 (STUN).

The user's own client and config.ini are never changed: a lab config.ini is the user's config.ini with the overrides of
`client_overrides`, written again on every `lab-setup`. Lab clients take no controller unless `--controller N` names
one; the keyboard only reaches the focused window; the tool drives them through each process's remote input buffer.
"""
from __future__ import annotations

import hashlib
import json
import re
import shutil
import subprocess
import time
import urllib.error
import urllib.request
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import psutil

from gt_logs import events, log_for_pid, read_text, wait_in
from gt_mode import BACKGROUND, FocusGuard, current_mode, send_behind
from gt_paths import CONFIG_FILE, GAME_EXE, GAME_ROOT, HOMEHOST_BUILD, HOMEHOST_DIR, LAB_BIN, LAB_ROOT, PLUGIN_FILE
from gt_remote import GameMemory, RemoteInput, lab_client_pids
from gt_session import CLIENT_TIMEOUT, DETACHED, MODE_SELECT_MARK, STANDALONE_READY_MARK, press_through_title
from gt_window import frame_source, game_window, process_windows, save_sheet

MAX_CLIENTS = 4
# Lab client N uses Serial 3600 + N; the user's own clients use other serials (main 3533, pcb2 3534).
SERIAL_BASE = 3600
SERVER_EXE = "Server-Over.exe"
SERVER_HOST = "127.0.0.1"
SERVER_PORT = 28080
SERVER_CONFIG = HOMEHOST_DIR / "Configurations" / "server.json"
SERVER_LOG = LAB_ROOT / "homehost.log"
# The lab folder's own state, never replaced by a build sync (a first install takes the build's Configurations).
SERVER_CONFIG_DIR = "Configurations"
HASH_CHUNK = 1 << 20
# The first start creates and migrates the SQLite database (lab\homehost\ServerOver.db).
SERVER_TIMEOUT = 60.0
SERVER_POLL = 0.5
# HomeHost v2 refuses a room list without world and page; v1 ignores them.
ROOMS_URL = f"http://{SERVER_HOST}:{SERVER_PORT}/home/rooms?world=11&page=0"
ROOMS_ANSWER = "rooms "
SAVE_TEMPLATE = GAME_ROOT / "27"
REPORT_SETTLE = 0.5
NO_WINDOW = subprocess.CREATE_NO_WINDOW | subprocess.CREATE_NEW_PROCESS_GROUP

SECTION_LINE = re.compile(r"^\s*\[([^\]]+)\]\s*$")
KEY_LINE = re.compile(r"^\s*([A-Za-z0-9_]+)\s*=")
CONTROLLER_SECTION = re.compile(r"^controller(-.*)?$", re.IGNORECASE)
UTF8_BOM = b"\xef\xbb\xbf"


def client_dir(n: int) -> Path:
    if not 1 <= n <= MAX_CLIENTS:
        raise ValueError(f"lab client {n}: the lab has clients 1..{MAX_CLIENTS}")
    return LAB_ROOT / f"p{n}"


def parse_clients(spec: str) -> list[int]:
    """`4` = clients 1..4, `1,3` = clients 1 and 3."""
    if spec.isdigit():
        clients = list(range(1, int(spec) + 1))
    else:
        clients = [int(part) for part in spec.split(",") if part.strip()]
    if not clients or len(set(clients)) != len(clients):
        raise ValueError(f"client list {spec!r} is empty or repeats a client")
    for n in clients:
        client_dir(n)
    return clients


# Lab clients render 3D at half size by default (the UI stays sharp): `lab-setup --render-scale 100` for full quality.
DEFAULT_RENDER_SCALE = 50


def client_overrides(n: int, render_scale: int) -> dict[str, dict[str, str | None]]:
    """The keys a lab client changes in the user's config.ini (None removes the key)."""
    return {
        "config": {
            # The lab HomeHost is both the card server and the matching server (POC 2026-12-03 split).
            "Server": f"{SERVER_HOST}:{SERVER_PORT}",
            "ServerMatch": f"{SERVER_HOST}:{SERVER_PORT}",
            "InterfaceName": None,
            "IpAddress": "127.0.0.1",
            "BindAddress": f"127.0.0.{n}",
            "Serial": str(SERIAL_BASE + n),
            "CardFileBasePath": None,
        },
        # Retired keys removed (they stop the game: the online ones, FavoriteUnit), server requests logged; the unit
        # memory starts empty.
        "home": {"OnlineMatching": None, "LanHost": None, "ServerLog": "true", "LastUnit": None, "FavoriteUnit": None},
        # The debug snapshot section is machine-wide: only the user's client may publish it.
        "gamedebuginfo": {"PublishSharedMemory": "false"},
        # Tests run at 1080p: the present resolution and the window client size (user 2026-11-16).
        "display": {"Resolution": "1080p"},
        # The 3D render size in percent of 1080p; the UI keeps the full 1080p. 50 halves a client's GPU time in
        # battle and saves ~0.3 GB of memory (AI-measured 2026-11-20), so four clients fit one machine.
        "graphics": {"Resolution": "auto", "WindowSize": "1920x1080", "ResolutionScale": str(render_scale)},
    }


def rewrite_ini(data: bytes, overrides: dict[str, dict[str, str | None]], controllers_off: bool) -> bytes:
    """Apply `overrides` to an ini file, keeping every other byte (BOM, comments, line ends, other keys). A key the
    section lacks goes at the section's end, a missing section at the file's end; repeated keys collapse to one."""
    bom = data.startswith(UTF8_BOM)
    text = (data[len(UTF8_BOM):] if bom else data).decode("utf-8", "surrogateescape")
    newline = "\r\n" if "\r\n" in text else "\n"
    pending = {section.lower(): {key.lower(): (key, value) for key, value in keys.items()}
               for section, keys in overrides.items()}
    out: list[str] = []
    done: set[tuple[str, str]] = set()
    section: str | None = None

    def close(name: str | None) -> None:
        if name is None:
            return
        for key, value in pending.pop(name, {}).values():
            if value is not None:
                out.append(f"{key}={value}{newline}")

    for line in text.splitlines(keepends=True):
        header = SECTION_LINE.match(line)
        if header:
            close(section)
            section = header.group(1).strip().lower()
            if controllers_off and CONTROLLER_SECTION.match(section):
                pending.setdefault(section, {})["enabled"] = ("Enabled", "false")
            out.append(line)
            continue
        key = KEY_LINE.match(line)
        if section is None or key is None:
            out.append(line)
            continue
        name = key.group(1).lower()
        if (section, name) in done:
            continue
        wanted = pending.get(section, {}).pop(name, None)
        if wanted is None:
            out.append(line)
            continue
        done.add((section, name))
        if wanted[1] is not None:
            ending = line[len(line.rstrip("\r\n")):] or newline
            out.append(f"{wanted[0]}={wanted[1]}{ending}")
    close(section)
    if out and not out[-1].endswith(("\n", "\r")):
        out[-1] += newline
    for name in list(pending):
        keys = [(key, value) for key, value in pending.pop(name).values() if value is not None]
        if keys:
            original = next(s for s in overrides if s.lower() == name)
            out.append(f"[{original}]{newline}")
            out.extend(f"{key}={value}{newline}" for key, value in keys)
    body = "".join(out).encode("utf-8", "surrogateescape")
    return UTF8_BOM + body if bom else body


def running_clients() -> dict[int, int]:
    """Lab client number -> pid of every running lab client."""
    folders = {client_dir(n).resolve(): n for n in range(1, MAX_CLIENTS + 1)}
    return {folders[folder]: pid for pid, folder in lab_client_pids().items() if folder in folders}


def client_pid(n: int) -> int:
    pid = running_clients().get(n)
    if pid is None:
        raise LookupError(f"lab client p{n} is not running: `lab-up --clients {n},` (a bare number N starts p1..pN)")
    return pid


def copy_plugin(folder: Path) -> None:
    """Every client loads projectile plugins from <instance>\\plugins; keep the deployed build there."""
    if not PLUGIN_FILE.exists():
        raise FileNotFoundError(f"{PLUGIN_FILE} is missing: build EXVS2-POC (Debug x64) first")
    target = folder / "plugins" / PLUGIN_FILE.name
    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.exists() or target.stat().st_mtime < PLUGIN_FILE.stat().st_mtime:
        shutil.copy2(PLUGIN_FILE, target)


def setup(count: int, reset: bool, controller: int | None, render_scale: int) -> list[str]:
    clients = list(range(1, count + 1))
    for n in clients:
        client_dir(n)
    if controller is not None and controller not in clients:
        raise ValueError(f"--controller {controller} is not one of the clients 1..{count}")
    if not (HOMEHOST_BUILD / SERVER_EXE).exists():
        raise FileNotFoundError(f"{HOMEHOST_BUILD / SERVER_EXE} is missing: run EXVS2-POC build-server-over.bat "
                                "(references/lab.md)")
    running = running_clients()
    busy = [f"p{n}" for n in clients if n in running]
    if busy:
        raise RuntimeError(f"{', '.join(busy)} running: `lab-down` before `lab-setup`")
    source = CONFIG_FILE.read_bytes()
    report = []
    for n in clients:
        folder = client_dir(n)
        if reset and folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "config.ini").write_bytes(rewrite_ini(source, client_overrides(n, render_scale), controllers_off=n != controller))
        # The unit memory starts empty: the game keeps the machine decided last in home_state.ini (EXVS2-POC).
        (folder / "home_state.ini").unlink(missing_ok=True)
        if not (folder / "27").exists():
            shutil.copytree(SAVE_TEMPLATE, folder / "27")
        copy_plugin(folder)
        card = "card kept" if (folder / "card.ini").exists() else "new card on first boot"
        pad = "controller" if n == controller else "no controller"
        report.append(f"p{n}: {folder}, Serial {SERIAL_BASE + n}, bind 127.0.0.{n}, {pad}, {card}")
    return report


def server_pids() -> list[int]:
    home = HOMEHOST_DIR.resolve()
    pids = []
    for process in psutil.process_iter(["name", "exe"]):
        if (process.info["name"] or "").lower() == SERVER_EXE.lower() and process.info["exe"]:
            if Path(process.info["exe"]).resolve().parent == home:
                pids.append(process.pid)
    return pids


def rooms_answer() -> str | None:
    try:
        with urllib.request.urlopen(ROOMS_URL, timeout=2) as response:
            return response.read().decode("utf-8", "replace")
    except (urllib.error.URLError, ConnectionError, TimeoutError):
        return None


def configure_stun() -> None:
    """The PCBs check their NAT with HomeHost's STUN responder before matching.

    The responder listens on every address and each PCB gets the host it reached HomeHost on (lab clients 127.0.0.1).
    Never a fixed loopback Host / BindAddress: the user starts this same folder by hand for friends on other PCs
    (2026-11-23: a friend got STUN host 127.0.0.1, its NAT check never answered and its room battle never entered).
    """
    config = json.loads(SERVER_CONFIG.read_text(encoding="utf-8-sig"))
    config["StunConfig"] = {"Enabled": True, "Host": "", "BindAddress": "", "Port": 3478, "AlternatePort": 3479}
    SERVER_CONFIG.write_text(json.dumps(config, indent=2, ensure_ascii=False) + "\n", encoding="utf-8-sig")


def file_hash(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(HASH_CHUNK):
            digest.update(chunk)
    return digest.hexdigest()


def build_is_installed() -> bool:
    built = HOMEHOST_BUILD / SERVER_EXE
    if not built.exists():
        raise FileNotFoundError(f"{built} is missing: run EXVS2-POC build-server-over.bat (references/lab.md)")
    installed = HOMEHOST_DIR / SERVER_EXE
    return installed.exists() and file_hash(installed) == file_hash(built)


def sync_server_build() -> str:
    """Copies the newest HomeHost build (HOMEHOST_BUILD) into HOMEHOST_DIR; the folder's Configurations, database,
    logs and desync reports stay (the build has none of the last three)."""
    if build_is_installed():
        return f"HomeHost build current ({HOMEHOST_BUILD})"
    if server_pids():
        raise RuntimeError(f"HomeHost runs from {HOMEHOST_DIR}: `lab-server stop` before its build is replaced")
    first_install = not (HOMEHOST_DIR / SERVER_CONFIG_DIR).exists()
    copied = 0
    for source in HOMEHOST_BUILD.rglob("*"):
        relative = source.relative_to(HOMEHOST_BUILD)
        if source.is_dir() or (relative.parts[0] == SERVER_CONFIG_DIR and not first_install):
            continue
        target = HOMEHOST_DIR / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
        copied += 1
    built_at = time.strftime("%Y-%m-%d %H:%M", time.localtime((HOMEHOST_BUILD / SERVER_EXE).stat().st_mtime))
    return f"HomeHost build {built_at} copied to {HOMEHOST_DIR} ({copied} files)"


def running_server_check(pids: list[int]) -> str:
    answer = rooms_answer()
    if answer is None or not answer.startswith(ROOMS_ANSWER):
        raise RuntimeError(f"HomeHost {pids} runs but {ROOMS_URL} does not answer: `lab-server stop`, see "
                           f"{SERVER_LOG}")
    if not build_is_installed():
        raise RuntimeError(f"HomeHost {pids} runs an older build than {HOMEHOST_BUILD}: `lab-server stop`, then start "
                           "it again")
    return f"HomeHost already running ({pids[0]})"


def server_up() -> str:
    pids = server_pids()
    if pids:
        return running_server_check(pids)
    synced = sync_server_build()
    configure_stun()
    SERVER_LOG.parent.mkdir(parents=True, exist_ok=True)
    with SERVER_LOG.open("ab") as log:
        process = subprocess.Popen([str(HOMEHOST_DIR / SERVER_EXE)], cwd=HOMEHOST_DIR, stdout=log,
                                   stderr=subprocess.STDOUT, creationflags=NO_WINDOW)
    deadline = time.time() + SERVER_TIMEOUT
    while time.time() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"HomeHost exited with {process.returncode}: see {SERVER_LOG}")
        answer = rooms_answer()
        if answer is not None:
            if not answer.startswith(ROOMS_ANSWER):
                raise RuntimeError(f"{ROOMS_URL} answered {answer[:60]!r}: this HomeHost has no HomeHost v2 rooms")
            return f"{synced}; HomeHost started ({process.pid}), {answer.splitlines()[0]}"
        time.sleep(SERVER_POLL)
    raise TimeoutError(f"HomeHost did not answer {ROOMS_URL} in {SERVER_TIMEOUT:.0f} s: see {SERVER_LOG}")


def server_run() -> int:
    """HomeHost in the foreground of this console (the game folder's "HomeHost (lab server)" shortcut): the newest
    build, its output in the window; closing the window stops it."""
    pids = server_pids()
    if pids:
        raise RuntimeError(f"HomeHost {pids} already runs from {HOMEHOST_DIR}: `lab-server stop` first")
    print(sync_server_build(), flush=True)
    configure_stun()
    return subprocess.call([str(HOMEHOST_DIR / SERVER_EXE)], cwd=HOMEHOST_DIR)


def server_down() -> list[str]:
    stopped = []
    for pid in server_pids():
        psutil.Process(pid).kill()
        stopped.append(f"HomeHost {pid}")
    return stopped


def boot_to_mode_select(n: int, pid: int, card: bool, tick: Callable[[], None]) -> str:
    """One client from its boot to the mode select (HOME deck), through its own log and input buffer."""
    started = time.time()
    source = lambda: log_for_pid(pid)
    wait_in(source, (STANDALONE_READY_MARK,), CLIENT_TIMEOUT, tick)
    press_through_title(card, RemoteInput(GameMemory(pid)),
                        lambda patterns: wait_in(source, patterns, CLIENT_TIMEOUT, tick)[1])
    log, _ = wait_in(source, (MODE_SELECT_MARK,), CLIENT_TIMEOUT, tick)
    return f"p{n}: pid {pid}, mode select after {time.time() - started:.0f} s, log {log.name}"


def up(clients: list[int], card: bool, with_server: bool) -> list[str]:
    running = running_clients()
    busy = [f"p{n} ({running[n]})" for n in clients if n in running]
    if busy:
        raise RuntimeError(f"already running: {', '.join(busy)}")
    for n in clients:
        if not (client_dir(n) / "config.ini").exists():
            raise FileNotFoundError(f"p{n} has no config.ini: `lab-setup --clients {max(clients)}` first")
        copy_plugin(client_dir(n))
    if with_server:
        report = [server_up()]
    else:
        pids = server_pids()
        if pids:
            raise RuntimeError(f"HomeHost {pids} runs: `lab-server stop` before `lab-up --no-server`")
        report = ["HomeHost left stopped"]
    guard = FocusGuard()
    exe = (LAB_BIN or GAME_ROOT) / GAME_EXE
    pids = {n: subprocess.Popen([str(exe), str(client_dir(n))], cwd=GAME_ROOT,
                                creationflags=DETACHED).pid for n in clients}
    tick = lambda: guard.tick(set(pids.values()))
    with ThreadPoolExecutor(max_workers=len(clients)) as pool:
        futures = [pool.submit(boot_to_mode_select, n, pid, card, tick) for n, pid in pids.items()]
        report.extend(future.result() for future in futures)
    if current_mode() == BACKGROUND:
        send_behind(process_windows(set(pids.values())))
    return report


def down(keep_server: bool) -> list[str]:
    stopped = []
    for n, pid in sorted(running_clients().items()):
        psutil.Process(pid).kill()
        stopped.append(f"p{n} {pid}")
    while running_clients():
        time.sleep(0.2)
    if not keep_server:
        stopped.extend(server_down())
    return stopped or ["nothing was running"]


def press(n: int, keys: str, hold_ms: int, grep: str | None) -> list[str]:
    pid = client_pid(n)
    log = log_for_pid(pid)
    if log is None:
        raise LookupError(f"p{n} ({pid}) has no log yet")
    start = log.stat().st_size
    RemoteInput(GameMemory(pid)).play(keys, hold_ms=hold_ms)
    time.sleep(REPORT_SETTLE)
    return events(read_text(log, start).splitlines(), grep)


def shot(n: int, path: Path, tile: int) -> str:
    pid = client_pid(n)
    with frame_source(game_window(pid), current_mode() == BACKGROUND) as grab:
        image = grab()
    return f"saved {path} {save_sheet([image], path, tile)}"


def log_lines(n: int, last: int, grep: str | None) -> list[str]:
    pid = client_pid(n)
    log = log_for_pid(pid)
    if log is None:
        raise LookupError(f"p{n} ({pid}) has no log yet")
    return events(read_text(log).splitlines(), grep)[-last:] + [f"log {log.name}"]


def status() -> list[str]:
    running = running_clients()
    lines = []
    for n in range(1, MAX_CLIENTS + 1):
        folder = client_dir(n)
        if not folder.exists():
            lines.append(f"p{n}: not set up")
            continue
        pid = running.get(n)
        log = log_for_pid(pid) if pid else None
        state = f"running {pid}, log {log.name if log else '-'}" if pid else "stopped"
        lines.append(f"p{n}: {state}, card {'yes' if (folder / 'card.ini').exists() else 'not yet'}")
    pids = server_pids()
    answer = rooms_answer() if pids else None
    lines.append(f"HomeHost: {'running ' + str(pids[0]) if pids else 'stopped'}"
                 + (f", {answer.splitlines()[0]}" if answer else ""))
    return lines
