"""Game lifecycle: the LM process, the client, and the walk from machine select into a battle.

Boot needs a real LiveMonitor process next to the client; without one the client stops at
`21-01 LIVEMONITOR DISCONNECT`. Both start through their launchers, which set up the process the way
the game expects (a client started directly has its LM discovery packets unanswered).
"""
from __future__ import annotations

import subprocess
import time
from dataclasses import dataclass

import psutil
from PIL import Image

from gt_logs import MACHINE_SELECT_MARK, PLAYER_PLACED, LogCursor, wait_for_line, wait_for_regex
from gt_mode import BACKGROUND, FocusGuard, current_mode, send_behind
from gt_paths import CLIENT_LAUNCHER, GAME_EXE, GAME_ROOT, LM_EXE, LM_LAUNCHER, SHOTS
from gt_remote import RemoteInput, connect, find_pid
from gt_window import GrabFrame, frame_source, game_window, process_windows, save_sheet

DETACHED = subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP
LM_WINDOW_TIMEOUT = 40.0
LM_SETTLE_SECONDS = 15.0
CLIENT_TIMEOUT = 90.0
BATTLE_TIMEOUT = 60.0
# Seconds each screen needs before it takes the next press. Training Setting takes longest: the
# stage preview loads first, and presses sent earlier are dropped.
AFTER_MACHINE_SELECT = 3.0
AFTER_RING_MOVE = 1.2
AFTER_UNIT = 2.5
AFTER_BURST = 3.5
AFTER_STAGE = 7.0
AFTER_SETTING_MOVES = 0.8
START_ROW_TIMEOUT = 20.0
# The stage grid opens on Side 7; the GVS tutorial stage (flat floor, nothing in the way of a test)
# is two rows up and one column right of it.
STAGE_GVS_TUTORIAL = "up,up,right"
# Training Setting opens on the CPU machine row, where confirm opens the enemy machine select. The
# START row is the band below; its border turns yellow when selected (share 0.085, otherwise 0).
START_ROW_BAND = (0.30, 0.865, 0.70, 0.925)
START_ROW_YELLOW_SHARE = 0.03
# The entry motion after `player placed`, until the unit takes input.
ENTRY_SECONDS = 9.0
# In battle: Start opens Training Setting on the 1P unit row, Start again selects its apply row,
# confirm rebuilds the battle. Row edits go between the two Starts.
RELOAD_OPEN = "start,wait:700"
RELOAD_APPLY = "start,wait:700,shoot"
# In-battle Training Setting rows below the 1P unit row: stage, CPU machine, CPU select, CPU level,
# CPU auto guard, EX burst gauge (0 % -> 50 % -> 100 % with `right`), damage display, command guide,
# detail settings. A row edit needs about 250 ms between presses.
EX_GAUGE_FULL = "down,wait:250,down,wait:250,down,wait:250,down,wait:250,down,wait:250,down,wait:400,right,wait:400,right,wait:400"
SETTINGS_SHOT = SHOTS / "training_setting.jpg"


@dataclass(frozen=True)
class BattlePlan:
    """How to walk the pre-battle screens. Moves are comma-joined key scripts (gt_remote.parse_script)."""

    ring: str = ""
    burst: str = ""
    stage: str = ""
    settings: str = ""
    expect_unit: int | None = None


def launch(executable: str) -> None:
    subprocess.Popen([str(GAME_ROOT / executable)], cwd=GAME_ROOT, creationflags=DETACHED)


def kill(*names: str) -> list[str]:
    stopped = []
    wanted = {name.lower() for name in names}
    for process in psutil.process_iter(["name"]):
        if (process.info["name"] or "").lower() in wanted:
            process.kill()
            stopped.append(f"{process.info['name']} {process.pid}")
    return stopped


def game_pids() -> set[int]:
    return {pid for pid in (find_pid(GAME_EXE), find_pid(LM_EXE)) if pid is not None}


def guarded_sleep(guard: FocusGuard, seconds: float) -> None:
    deadline = time.time() + seconds
    while time.time() < deadline:
        guard.tick(game_pids())
        time.sleep(0.25)


def ensure_lm(guard: FocusGuard) -> str:
    pid = find_pid(LM_EXE)
    if pid is not None:
        return f"LM already running ({pid})"
    launch(LM_LAUNCHER)
    deadline = time.time() + LM_WINDOW_TIMEOUT
    while time.time() < deadline:
        guard.tick(game_pids())
        pid = find_pid(LM_EXE)
        if pid is not None and process_windows({pid}):
            guarded_sleep(guard, LM_SETTLE_SECONDS)
            return f"LM started ({pid})"
        time.sleep(0.25)
    raise TimeoutError(f"{LM_EXE} has no window after {LM_WINDOW_TIMEOUT:.0f} s")


def stop_client() -> list[str]:
    stopped = kill(GAME_EXE, CLIENT_LAUNCHER)
    while find_pid(GAME_EXE) is not None:
        time.sleep(0.2)
    return stopped


def start_client(guard: FocusGuard) -> str:
    """(Re)start the client and wait for the machine select screen."""
    stop_client()
    started = time.time()
    launch(CLIENT_LAUNCHER)
    log, _ = wait_for_line(MACHINE_SELECT_MARK, started, CLIENT_TIMEOUT, lambda: guard.tick(game_pids()))
    if current_mode() == BACKGROUND:
        send_behind(process_windows(game_pids()))
    return f"machine select after {time.time() - started:.0f} s, log {log.name}"


def boot() -> list[str]:
    """The LM if needed, then a fresh client. Background mode keeps both off the user's desktop."""
    guard = FocusGuard()
    return [ensure_lm(guard), start_client(guard)]


def play_moves(remote: RemoteInput, script: str, settle: float) -> None:
    for move in (part for part in script.split(",") if part):
        remote.play(move)
        time.sleep(settle)


def start_row_selected(frame: Image.Image) -> bool:
    width, height = frame.size
    left, top, right, bottom = START_ROW_BAND
    band = frame.crop((int(width * left), int(height * top), int(width * right), int(height * bottom)))
    pixels = list(band.convert("RGB").tobytes())
    triples = zip(pixels[0::3], pixels[1::3], pixels[2::3])
    yellow = sum(1 for red, green, blue in triples if red > 190 and green > 170 and blue < 120)
    return yellow / (band.width * band.height) > START_ROW_YELLOW_SHARE


def reach_start_row(remote: RemoteInput, grab: GrabFrame) -> Image.Image:
    """Press down until the screen shows START selected; confirm anywhere else opens another page."""
    deadline = time.time() + START_ROW_TIMEOUT
    while time.time() < deadline:
        frame = grab()
        if start_row_selected(frame):
            return frame
        remote.play("down", hold_ms=60, gap_ms=220)
    raise TimeoutError(f"START not selected after {START_ROW_TIMEOUT:.0f} s: take a `shot`")


def enter_battle(plan: BattlePlan) -> str:
    """From the machine select screen into a training battle."""
    memory = connect()
    remote = RemoteInput(memory)
    time.sleep(AFTER_MACHINE_SELECT)
    play_moves(remote, plan.ring, AFTER_RING_MOVE)
    remote.play("shoot")
    time.sleep(AFTER_UNIT)
    play_moves(remote, plan.burst, AFTER_RING_MOVE)
    remote.play("shoot")
    time.sleep(AFTER_BURST)
    play_moves(remote, plan.stage, AFTER_RING_MOVE)
    remote.play("shoot")
    time.sleep(AFTER_STAGE)
    play_moves(remote, plan.settings, AFTER_SETTING_MOVES)
    with frame_source(game_window(memory.pid), current_mode() == BACKGROUND) as grab:
        settings = reach_start_row(remote, grab)
    save_sheet([settings], SETTINGS_SHOT, tile_width=960)
    cursor = LogCursor()
    remote.play("shoot")
    unit = int(wait_for_regex(cursor, PLAYER_PLACED, BATTLE_TIMEOUT)[1])
    if plan.expect_unit is not None and unit != plan.expect_unit:
        raise RuntimeError(f"battle runs unit {unit}, expected {plan.expect_unit}: check --ring with `shot`")
    time.sleep(ENTRY_SECONDS)
    return f"in battle as unit {unit}; check unit and stage in {SETTINGS_SHOT}"


def reload_battle(settings: str = "") -> str:
    """Rebuild the running training battle from the pause Training Setting, which re-reads the packs.
    `settings` is a key script played on that page first, from the 1P unit row."""
    cursor = LogCursor()
    keys = ",".join(part for part in (RELOAD_OPEN, settings, RELOAD_APPLY) if part)
    RemoteInput(connect()).play(keys)
    unit = int(wait_for_regex(cursor, PLAYER_PLACED, BATTLE_TIMEOUT)[1])
    time.sleep(ENTRY_SECONDS)
    return f"battle reloaded as unit {unit}"
