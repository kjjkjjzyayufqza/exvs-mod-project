"""Game lifecycle: the LM process, the client, and the walk from machine select into a battle.

The hook DLL boots the client alone by default (config.ini [home] Standalone). With
`[home] Standalone = false` the client needs a real LiveMonitor process next to it; without one it stops
at `21-01 LIVEMONITOR DISCONNECT`. Both start through their launchers, which set up the process the way
the game expects.
"""
from __future__ import annotations

import re
import subprocess
import time
from collections.abc import Callable
from dataclasses import dataclass

import psutil
from PIL import Image

from gt_deploy import read_key, set_config, snapshot_config, zero_state_unit
from gt_logs import PLAYER_PLACED, LogCursor, wait_for_first, wait_for_line, wait_for_regex
from gt_mode import BACKGROUND, FocusGuard, current_mode, send_behind
from gt_paths import CLIENT_LAUNCHER, GAME_EXE, GAME_ROOT, LM_EXE, LM_LAUNCHER, SHOTS
from gt_remote import RemoteInput, connect, find_pid, is_lab_client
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
START_ROW_SETTLE = 0.8         # after a START press, before the next look
# A client running alone logs this once it registered itself; the title (FREE PLAY) follows about 12 s
# later. START on the title, the decide key on the notice window (always shown), START again on the game data
# page (guest), then the mode select (references/game-flow.md, "Boot").
STANDALONE_READY_MARK = "registered locally"
# The hook DLL logs where the confirmed start went: the game data page, or, when the native entry
# rules leave that page out, straight on to the mode select (once in 28 boots, 2026-11-15; the START sent blind then
# landed on the mode select and opened the OPTION grid). The next press waits for that line.
TITLE_NOTICE_CONFIRM = "wait:14000,start,wait:2500,shoot"
GAME_DATA_PAGE_MARK = "[Home] notice: the game data page opens"
ENTRY_GOES_ON_MARK = "[Home] notice: the entry goes on without the game data page"
GAME_DATA_PAGE_TO_MODE_SELECT = "wait:4500,start"
# The hook DLL logs this each time the mode select opens its home deck on HOME (a fresh session; after a play the deck
# opens on the page and card of that play). HOME's five cards open on CPU BATTLE; TRAINING is the third. The deck takes
# input once the step's intro and the cards' wipe are over; TEAM SELECT is skipped ([home] SkipTeamSelect), so the
# decide opens the machine select.
MODE_SELECT_MARK = "[Home] deck: HOME, card 0"
MODE_SELECT_INTRO_SECONDS = 2.0
MODE_SELECT_TO_TRAINING = "wait:2000,right,wait:500,right,wait:500,shoot"
# `up --card`: the card reader key on the game data page instead of START (guest): the card in card.ini is read from
# the server, then the player data page asks to use the data (cursor on yes, 15 s timer, its end returns to the title).
# The server's answer took 12 s on the lab (2026-11-21), so yes waits for the game's load-card line, not a fixed time
# (the game's text has a 0x10 byte after [GAME-LOG], so only its label is matched). A new card's second play asks
# プレイヤー登録 (the extra tutorial) before that page: answer it once by hand (decide on its default いいえ).
GAME_DATA_PAGE_TO_CARD = "wait:4500,card"
CARD_DATA_SHOWN_MARK = "[LOAD_CARD_W-MISSION"
CARD_DATA_CONFIRM = "wait:2500,shoot"
# config.ini [home] keys that open the machine grid on one unit (LastUnit only in configs written before the DLL kept
# it in home_state.ini, which it migrates; the favourite machine key FavoriteUnit is retired and stops the game);
# `up` zeroes them, and home_state.ini's LastUnit, so --ring paths count from the default start.
GRID_START_KEYS = ("LastUnit",)
# HOME training goes the CPU battle's way (EXVS2-POC HomeSingle, 2026-11-21): the machine select ends with the EX burst
# (no stage select) and Training Setting opens on Side 7. Its STAGE box (cards -> strip, right column) opens the stage
# grid on the current stage; the GVS tutorial stage (flat floor, nothing in the way of a test) is two rows up and one
# column right of Side 7.
TRAINING_PAGE_MARK = re.compile(r"\[Home\] training setting: the squad cards page")
TO_STAGE_BOX = "down,wait:300,right,wait:300,right,wait:300"
STAGE_GRID_MARK = re.compile(r"\[StageSelectGrid\] training opened")
STAGE_SET_MARK = re.compile(r"\[Home\] training setting: stage \d+ \(([^)\r\n]*)\)")
STAGE_GVS_TUTORIAL = "up,up,right"
# Training Setting is the squad cards page (EXVS2-POC HomeTrainingSetting, 2026-11-15): it opens with the cursor on
# the PLAYER card; START moves it to the START row under the cards (middle column), whose border turns yellow
# (share 0.17 in this band, under 0.01 otherwise). A second START would start the battle, so it is pressed once.
START_ROW_BAND = (0.375, 0.862, 0.69, 0.905)
START_ROW_YELLOW_SHARE = 0.08
# The entry motion after `player placed`, until the unit takes input.
ENTRY_SECONDS = 9.0
# In battle: Start opens Training Setting on the 1P unit row, Start again selects its apply row,
# confirm rebuilds the battle. Row edits go between the two Starts.
RELOAD_OPEN = "start,wait:700"
RELOAD_APPLY = "start,wait:700,shoot"
# In-battle Training Setting rows below the 1P unit row: stage, CPU machine, CPU select, CPU level,
# CPU auto guard, EX burst gauge (0 % -> 50 % -> 100 % with `right`), damage display, command guide,
# detail settings. A row edit needs about 250 ms between presses.
# Pause Training Setting: `start` jumps to the 設定反映 button, two `down` reach トレーニングを終了する,
# confirm opens a はい / いいえ window on いいえ that takes input after about a second.
END_TRAINING = "start,wait:900,start,wait:600,down,wait:300,down,wait:400,shoot,wait:1300,left,wait:600,shoot"
PLAY_END_TIMEOUT = 40.0
# A single player's training ends back on Training Setting (EXVS2-POC HomeTrainingReturn); its back key asks to go back
# to the mode select (the window opens on いいえ).
SETTING_TO_MODE_SELECT = "switch,wait:1300,left,wait:400,shoot"
# The machine select's back key asks to go back to the mode select (the window opens on いいえ).
MACHINE_SELECT_TO_MODE_SELECT = "wait:2500,switch,wait:1500,left,wait:400,shoot"
# HOME TRAINING opens Training Setting first (EXVS2-POC C-48): the PLAYER card (the cursor's first card), its MACHINE
# row (one down from ENTRY) opens the training menu's machine grid; the page takes input about 2 s after its line.
PLAYER_CARD_MACHINE = "wait:2500,shoot,wait:800,down,wait:400,shoot"
TRAINING_GRID_MARK = "[MachineSelectRing] training opened"
PLAYER_PICKED_MARK = re.compile(r"\[Home\] training setting: the player picked machine")
MODE_SELECT_BACK_MARK = re.compile(r"\[Home\] deck: HOME, card \d+")
EX_GAUGE_FULL ="down,wait:250,down,wait:250,down,wait:250,down,wait:250,down,wait:250,down,wait:400,right,wait:400,right,wait:400"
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
    """Stop the user-side processes by name; lab clients (gt_lab) run the same exe and are left alone."""
    stopped = []
    wanted = {name.lower() for name in names}
    for process in psutil.process_iter(["name", "cmdline"]):
        if (process.info["name"] or "").lower() in wanted and not is_lab_client(process.info["cmdline"]):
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


def start_client(guard: FocusGuard, card: bool = False, mode_select: bool = False) -> str:
    """(Re)start the client, press through the title when it runs alone (as a guest, or with the card reader key),
    then either stop on the mode select once it takes input, or pick training and wait for machine select."""
    stop_client()
    started = time.time()
    launch(CLIENT_LAUNCHER)
    tick = lambda: guard.tick(game_pids())
    if not lm_required():
        wait_for_line(STANDALONE_READY_MARK, started, CLIENT_TIMEOUT, tick)
        press_through_title(card, RemoteInput(connect()),
                            lambda patterns: wait_for_first(patterns, started, CLIENT_TIMEOUT, tick)[1])
    log, _ = wait_for_line(MODE_SELECT_MARK, started, CLIENT_TIMEOUT, tick)
    if mode_select:
        guarded_sleep(guard, MODE_SELECT_INTRO_SECONDS)
        if current_mode() == BACKGROUND:
            send_behind(process_windows(game_pids()))
        return f"mode select after {time.time() - started:.0f} s, log {log.name}"
    cursor = LogCursor()
    RemoteInput(connect()).play(MODE_SELECT_TO_TRAINING)
    wait_for_regex(cursor, TRAINING_PAGE_MARK, CLIENT_TIMEOUT)
    RemoteInput(connect()).play(PLAYER_CARD_MACHINE)
    log, _ = wait_for_line(TRAINING_GRID_MARK, started, CLIENT_TIMEOUT, tick)
    if current_mode() == BACKGROUND:
        send_behind(process_windows(game_pids()))
    return f"machine select after {time.time() - started:.0f} s, log {log.name}"


def press_through_title(card: bool, remote: RemoteInput, wait_first: Callable[[tuple[str, ...]], str]) -> None:
    """The title to the mode select, as a guest or with the card reader key. The press for the game data page waits for
    the hook DLL's line on where the start confirmed on the notice window went (`wait_first` returns that line from
    the client's log)."""
    remote.play(TITLE_NOTICE_CONFIRM)
    line = wait_first((GAME_DATA_PAGE_MARK, ENTRY_GOES_ON_MARK))
    if ENTRY_GOES_ON_MARK in line:
        if card:
            raise RuntimeError("the title start went on without the game data page, so no card was read: run "
                               "`up --card` again")
        return
    if not card:
        remote.play(GAME_DATA_PAGE_TO_MODE_SELECT)
        return
    remote.play(GAME_DATA_PAGE_TO_CARD)
    wait_first((CARD_DATA_SHOWN_MARK,))
    remote.play(CARD_DATA_CONFIRM)


def home_flag(key: str) -> bool:
    """A [home] switch of the hook DLL; like the DLL, an absent key means true."""
    value = read_key("home", key)
    if value is None:
        return True
    lowered = value.lower()
    if lowered not in ("true", "false"):
        raise ValueError(f"[home] {key} must be true or false, got {value!r}")
    return lowered == "true"


def lm_required() -> bool:
    """The hook DLL runs the client without the LM unless config.ini sets [home] Standalone = false."""
    return not home_flag("Standalone")


def pin_grid_start() -> str:
    """LastUnit (the game saves the unit decided last) opens the machine grid on that unit; --ring paths count
    from the default start, so it is zeroed (config-restore puts it back)."""
    moved = [f"home.{key}=0" for key in GRID_START_KEYS if read_key("home", key) not in (None, "0")]
    done = set_config(moved) if moved else []
    state = zero_state_unit()
    if state:
        done.append(state)
    if not done:
        return "machine grid opens on its default unit"
    return f"for --ring paths: {', '.join(done)} (config-restore puts them back)"


def boot(card: bool = False, mode_select: bool = False) -> list[str]:
    """The LM if the config needs it, then a fresh client. Background mode keeps both off the user's desktop.
    config.ini is snapshotted first: the hook DLL writes it during a run ([home] LastUnit on every decided machine,
    the settings page), and `config-restore` puts the snapshot back."""
    guard = FocusGuard()
    snapshot_config()
    grid = pin_grid_start()
    lm = ensure_lm(guard) if lm_required() else "LM not needed: [home] Standalone"
    return [grid, lm, start_client(guard, card, mode_select)]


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
    """Press START until the screen shows the START row selected (presses sent while the page builds are dropped),
    one press per look so a second START never starts the battle; confirm anywhere else opens another screen."""
    deadline = time.time() + START_ROW_TIMEOUT
    while time.time() < deadline:
        frame = grab()
        if start_row_selected(frame):
            return frame
        remote.play("start", hold_ms=60, gap_ms=220)
        time.sleep(START_ROW_SETTLE)
    raise TimeoutError(f"START not selected after {START_ROW_TIMEOUT:.0f} s: take a `shot`")


def enter_battle(plan: BattlePlan) -> str:
    """From the PLAYER card's machine grid into a training battle: machine, EX burst, back on the card (D leaves it),
    Training Setting's STAGE box when a stage is asked for, START."""
    memory = connect()
    remote = RemoteInput(memory)
    time.sleep(AFTER_MACHINE_SELECT)
    play_moves(remote, plan.ring, AFTER_RING_MOVE)
    remote.play("shoot")
    time.sleep(AFTER_UNIT)
    play_moves(remote, plan.burst, AFTER_RING_MOVE)
    cursor = LogCursor()
    remote.play("shoot")
    wait_for_regex(cursor, PLAYER_PICKED_MARK, BATTLE_TIMEOUT)
    time.sleep(AFTER_BURST)
    remote.play("switch")
    time.sleep(AFTER_RING_MOVE)
    if plan.stage:
        cursor = LogCursor()
        remote.play(TO_STAGE_BOX + ",shoot")
        wait_for_regex(cursor, STAGE_GRID_MARK, BATTLE_TIMEOUT)
        time.sleep(AFTER_RING_MOVE)
        play_moves(remote, plan.stage, AFTER_RING_MOVE)
        cursor = LogCursor()
        remote.play("shoot")
        wait_for_regex(cursor, STAGE_SET_MARK, BATTLE_TIMEOUT)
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


def end_training() -> str:
    """End the running training battle and go back to the mode select the way a player does: the pause's end row
    (back to Training Setting), then its back key to the mode select, each answered はい."""
    remote = RemoteInput(connect())
    cursor = LogCursor()
    remote.play(END_TRAINING)
    wait_for_regex(cursor, TRAINING_PAGE_MARK, PLAY_END_TIMEOUT)
    time.sleep(AFTER_BURST)
    cursor = LogCursor()
    remote.play(SETTING_TO_MODE_SELECT)
    return f"training ended: {wait_for_regex(cursor, MODE_SELECT_BACK_MARK, PLAY_END_TIMEOUT)[0]}"


def reload_battle(settings: str = "") -> str:
    """Rebuild the running training battle from the pause Training Setting, which re-reads the packs.
    `settings` is a key script played on that page first, from the 1P unit row."""
    cursor = LogCursor()
    keys = ",".join(part for part in (RELOAD_OPEN, settings, RELOAD_APPLY) if part)
    RemoteInput(connect()).play(keys)
    unit = int(wait_for_regex(cursor, PLAYER_PLACED, BATTLE_TIMEOUT)[1])
    time.sleep(ENTRY_SECONDS)
    return f"battle reloaded as unit {unit}"
