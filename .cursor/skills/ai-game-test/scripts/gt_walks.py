"""Scripted lab walks: the home flows of the EXVS2-POC Home UI V1 release check, run on lab clients (gt_lab).

A walk is a chain of steps on one to four lab clients that sit on HOME (`lab-up`): key scripts through each client's
remote input buffer, and after each one the log line that proves the step. Every client has its own read cursor, so
an expectation only matches a line written after the previous expectation of that client. A step fails at once when a
client is gone, logs a crash report or a fatal (`[critical]`), and the walk stops there with the step's name.

Menu lines can reach the log file seconds after the screen changed (the log is buffered), so expectations wait with a
timeout instead of a fixed sleep; key scripts carry their own waits for the screens' fades.
"""
from __future__ import annotations

import re
import statistics
import threading
import time
import urllib.parse
import urllib.request
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
import psutil
import win32con
import win32gui
from PIL import Image

import gt_lab
from gt_logs import MACHINE_SELECT_MARK, log_for_pid, read_text
from gt_paths import SHOTS as SHOT_ROOT
from gt_remote import GameMemory, RemoteInput
from gt_session import END_TRAINING, PLAYER_CARD_MACHINE, SETTING_TO_MODE_SELECT
from gt_window import process_windows

# The game's top-level window class (its console window is the other one of the process).
GAME_WINDOW_CLASS = "nuFoundation.Window"

HOLD_MS = 120
EXPECT_TIMEOUT = 45.0
POLL_SECONDS = 0.25
SHOTS = SHOT_ROOT / "walks"
# Width of a walk screenshot (a 1080p client frame scaled down).
SHOT_TILE = 960
FAILURE_LINE = re.compile(r"\[critical\]|\[CrashReport\] access")
FPS_LINE = re.compile(r"^\[(\d{8}-\d{6})\] .*\[CpuGovernor\] ([\d.]+) fps over")
ROOM_CREATED = re.compile(r"\[Home\] room (\d{6}): created")
# A digit on the 6-digit entry page: `up` counts it up from 0, `right` moves to the next box. Quick presses in a row
# lost one press (2026-11-19), so every press has its own pause.
DIGIT_GAP_MS = 160


def digits(number: str) -> str:
    """The key script that types a room number on the digit page (cursor on the first box, every box 0)."""
    if not number.isdigit():
        raise ValueError(f"room number {number!r} is not all digits")
    boxes = [f",wait:{DIGIT_GAP_MS},".join(["up"] * int(d)) if d != "0" else f"wait:{DIGIT_GAP_MS}" for d in number]
    return f",wait:{DIGIT_GAP_MS},right,wait:{DIGIT_GAP_MS},".join(boxes)


@dataclass
class Client:
    n: int
    pid: int
    log: Path
    position: int


@dataclass
class Walk:
    """One run of a walk: its clients, the steps done, the evidence kept."""

    name: str
    clients: dict[int, Client] = field(default_factory=dict)
    report: list[str] = field(default_factory=list)
    started: float = field(default_factory=time.time)

    @classmethod
    def on(cls, name: str, numbers: list[int]) -> Walk:
        walk = cls(name)
        for n in numbers:
            pid = gt_lab.client_pid(n)
            log = log_for_pid(pid)
            if log is None:
                raise LookupError(f"p{n} ({pid}) has no log yet")
            walk.clients[n] = Client(n, pid, log, log.stat().st_size)
        return walk

    def note(self, line: str) -> None:
        stamp = f"{time.time() - self.started:6.1f}s"
        self.report.append(f"{stamp} {line}")
        print(f"{stamp} {line}", flush=True)

    def client(self, n: int) -> Client:
        if n not in self.clients:
            raise LookupError(f"walk {self.name} has no client p{n}")
        return self.clients[n]

    def alive(self, n: int) -> None:
        client = self.client(n)
        if not psutil.pid_exists(client.pid):
            raise RuntimeError(f"p{n} ({client.pid}) is gone")

    def press(self, n: int, keys: str, what: str) -> None:
        self.alive(n)
        RemoteInput(GameMemory(self.client(n).pid)).play(keys, hold_ms=HOLD_MS)
        self.note(f"p{n} pressed: {what}")

    def kill(self, n: int, what: str) -> None:
        """The client process ends without a goodbye (a crash or a pulled cable, as the others see it)."""
        self.alive(n)
        psutil.Process(self.client(n).pid).kill()
        self.note(f"p{n} killed: {what}")

    def restart(self, n: int, what: str) -> None:
        """A killed client boots again to HOME (same instance folder, card and node); the walk follows its new log."""
        if psutil.pid_exists(self.client(n).pid):
            raise RuntimeError(f"p{n} ({self.client(n).pid}) still runs")
        for line in gt_lab.up([n], card=False, with_server=True):
            self.note(f"p{n} restart: {line}")
        pid = gt_lab.client_pid(n)
        log = log_for_pid(pid)
        if log is None:
            raise LookupError(f"p{n} ({pid}) has no log yet")
        self.clients[n] = Client(n, pid, log, log.stat().st_size)
        self.note(f"p{n} restarted: {what}")

    def expect(self, n: int, pattern: str, what: str, timeout: float = EXPECT_TIMEOUT) -> re.Match[str]:
        """The first line after the client's cursor that matches `pattern`; the cursor moves past it."""
        client = self.client(n)
        wanted = re.compile(pattern)
        deadline = time.time() + timeout
        while True:
            self.alive(n)
            text = read_text(client.log, client.position)
            offset = 0
            for line in text.splitlines(keepends=True):
                offset += len(line.encode("utf-8", "replace"))
                if FAILURE_LINE.search(line):
                    raise RuntimeError(f"p{n} while waiting for {what}: {line.strip()[:220]}")
                if match := wanted.search(line):
                    client.position += offset
                    self.note(f"p{n} ok: {what}")
                    return match
            if time.time() >= deadline:
                raise TimeoutError(f"p{n}: {what} ({pattern}) did not appear in {timeout:.0f} s")
            time.sleep(POLL_SECONDS)

    def quiet(self, n: int, pattern: str, what: str, seconds: float) -> None:
        """No line after the client's cursor matches `pattern` for `seconds` (the cursor stays, later expects still
        see those lines)."""
        client = self.client(n)
        unwanted = re.compile(pattern)
        deadline = time.time() + seconds
        while time.time() < deadline:
            self.alive(n)
            for line in read_text(client.log, client.position).splitlines():
                if FAILURE_LINE.search(line):
                    raise RuntimeError(f"p{n} while checking {what}: {line.strip()[:220]}")
                if unwanted.search(line):
                    raise RuntimeError(f"p{n}: {what} broken by: {line.strip()[:220]}")
            time.sleep(POLL_SECONDS)
        self.note(f"p{n} ok: {what} ({seconds:.0f} s)")

    def step(self, n: int, keys: str, pattern: str, what: str, timeout: float = EXPECT_TIMEOUT) -> re.Match[str]:
        self.press(n, keys, what)
        return self.expect(n, pattern, what, timeout)

    def step_until(self, n: int, keys: str, pattern: str, what: str, attempts: int, each: float) -> re.Match[str]:
        """Press `keys` again every `each` seconds until `pattern` shows: for screens that ignore input during their
        intro (the mode select after a play's end takes no key for about 5 s)."""
        for attempt in range(1, attempts + 1):
            self.press(n, keys, f"{what} (try {attempt})")
            try:
                return self.expect(n, pattern, what, each)
            except TimeoutError:
                if attempt == attempts:
                    raise
        raise AssertionError("unreachable")

    def shot(self, n: int, name: str) -> Path:
        SHOTS.mkdir(parents=True, exist_ok=True)
        path = SHOTS / f"{self.name}_{name}_p{n}.jpg"
        # A lab window that got minimized (another window took the desktop) gives no frame: shown again without focus.
        for hwnd in process_windows({self.client(n).pid}):
            if win32gui.IsIconic(hwnd) and win32gui.GetClassName(hwnd) == GAME_WINDOW_CLASS:
                win32gui.ShowWindow(hwnd, win32con.SW_SHOWNOACTIVATE)
                self.note(f"p{n} window restored (it was minimized)")
        gt_lab.shot(n, path, SHOT_TILE)
        self.note(f"p{n} shot {path.name}")
        return path

    def fps(self, n: int, seconds: float, what: str) -> tuple[float, float]:
        """Minimum and median of the client's 5 s fps samples written while `seconds` pass."""
        client = self.client(n)
        start = time.strftime("%Y%m%d-%H%M%S")
        time.sleep(seconds)
        self.alive(n)
        samples = []
        for line in read_text(client.log, client.position).splitlines():
            match = FPS_LINE.search(line)
            if match and match[1] >= start:
                samples.append(float(match[2]))
        if not samples:
            raise RuntimeError(f"p{n}: no fps sample in {seconds:.0f} s ({what})")
        low, middle = min(samples), statistics.median(samples)
        self.note(f"p{n} fps {what}: min {low:.1f}, median {middle:.1f} ({len(samples)} samples)")
        return low, middle

    def save(self) -> Path:
        SHOTS.mkdir(parents=True, exist_ok=True)
        path = SHOTS / f"{self.name}.txt"
        path.write_text("\n".join(self.report) + "\n", encoding="utf-8")
        return path


# HOME deck: CPU BATTLE, ONLINE BATTLE, TRAINING, PLAYER DATA, OPTION (left to right). A page change logs
# "[Home] deck: <PAGE>, card N"; D goes back one page; a new mode select opens on the page and card left last.
DECK = r"\[Home\] deck: {page}, card"
PLAYER_PLACED = r"\[TrainingBattleRules\] player placed"
# Every battle's HUD adds one pilot plate per unit (training, course and online battles alike).
BATTLE_HUD = r"\[GAME-LOG\]add_pilot_mc"
# A placed unit takes input (the pause included) about 9 s after `player placed`.
BATTLE_INPUT_DELAY_MS = 10000
# A machine select opened, or rebuilt from the last one's state (the ring logs "refreshed" then, 2026-11-21).
MACHINE_SELECT = re.escape(MACHINE_SELECT_MARK) + "|" + re.escape(MACHINE_SELECT_MARK.replace("opened", "refreshed"))
PLAY_ENDED = r"\[Home\] play \d+ ended"
TO_ONLINE = "wait:800,right,wait:700,shoot,wait:2500"
# ONLINE BATTLE 3 x 2: RANDOM, RANK, CUSTOM / RANDOM (TEAM), RANK (TEAM), LAN.
TO_CUSTOM = "right,wait:500,right,wait:500,shoot,wait:2500"
TO_LAN = "right,wait:500,right,wait:500,down,wait:500,shoot,wait:2500"
# CUSTOM / LAN MATCH: ルームを作る, ルームを探す, ルームに入る.
ROOM_CREATE = "shoot,wait:2500"
ROOM_JOIN = "right,wait:500,right,wait:500,shoot,wait:2500"
# ROOM SETTING: START moves to the create button, START again creates.
SETTING_CREATE = "start,wait:500,start,wait:2500"
# The native machine select from a room page: machine, burst (a room pick has no stage).
PICK = "shoot,wait:8000,shoot,wait:3000,shoot,wait:6000"


# The deck cursor stops at the row's ends: four presses reach either end of HOME from any card.
HOME_FIRST = "wait:600,left,wait:400,left,wait:400,left,wait:400,left,wait:400"
HOME_LAST = "wait:600,right,wait:400,right,wait:400,right,wait:400,right,wait:400"


def menus(walk: Walk) -> None:
    """HOME (any card): OPTION and PLAYER DATA open and close; ends on HOME, PLAYER DATA card."""
    walk.step(1, HOME_LAST + ",shoot,wait:2500", DECK.format(page="OPTION"), "HOME -> OPTION")
    walk.shot(1, "option")
    walk.step(1, "switch,wait:2500", DECK.format(page="HOME"), "OPTION -> D -> HOME")
    # PLAYER DATA logs nothing on open and close: its screenshot shows it, the next HOME step proves the way back.
    walk.press(1, "left,wait:500,shoot,wait:3500,right,wait:800,right,wait:800,right,wait:800", "HOME -> PLAYER DATA tabs")
    walk.shot(1, "player_data")
    walk.press(1, "switch,wait:2500", "PLAYER DATA -> D -> HOME")
    walk.fps(1, 12, "HOME")


def training(walk: Walk) -> None:
    """HOME (any card) -> TRAINING SETTING on Side 7 (C-48), START refused without the player's machine -> PLAYER card
    pick -> training battle -> the end row -> TRAINING SETTING with its settings -> PLAYER card pick again -> D -> はい ->
    HOME, TRAINING card."""
    walk.step(1, HOME_FIRST + ",right,wait:400,right,wait:400,shoot", TRAINING_PAGE, "HOME -> TRAINING SETTING",
              timeout=30)
    walk.expect(1, TRAINING_SIDE7, "the training starts on Side 7")
    walk.step(1, "wait:2500,start,wait:600,shoot", TRAINING_REFUSED, "START without the player's machine is refused")
    walk.shot(1, "training_unpicked")
    walk.press(1, "wait:1500,shoot,wait:1200", "the notice closes")
    player_pick(walk, 1, "PLAYER card pick (the refusal left the cursor on MACHINE)", on_machine_row=True)
    walk.step(1, "start,wait:600,shoot,wait:2000", PLAYER_PLACED, "START button -> training battle", timeout=90)
    walk.fps(1, 20, "training battle")
    walk.shot(1, "training_battle")
    walk.step(1, f"wait:{BATTLE_INPUT_DELAY_MS}," + END_TRAINING, TRAINING_RETURNED, "the end row -> TRAINING SETTING",
              timeout=60)
    player_pick(walk, 1, "PLAYER card pick again")
    walk.step(1, SETTING_TO_MODE_SELECT, DECK.format(page="HOME") + " 2", "D -> はい -> HOME, TRAINING card", timeout=30)


RANDOM_OPENS = r"\[Home\] training random: the RANDOM bar opens \((\d+) machines\)"
RANDOM_PICKED = r"\[Home\] training random: 2500 -> machine (\d+)"


def training_random(walk: Walk) -> None:
    """HOME (any card) -> TRAINING SETTING -> CPU 3 card's grid (the training menu's CPU machine select): down past the column's last machine opens the RANDOM bar (C-41); D
    closes it without switching the grid's list; 2500 -> a random machine -> burst -> START: the battle places the CPU
    machine the bar picked; end -> HOME."""
    training_entry(walk, 1, "HOME -> TRAINING")
    # CPU 3 card, its MACHINE row (two downs reach the card's last row from its first one that applies).
    walk.step(1, "wait:2500,right,wait:400,right,wait:400,shoot,wait:800,down,wait:400,down,wait:400,shoot",
              TRAINING_GRID, "CPU 3 card -> machine grid", timeout=60)
    full = walk.step(1, "wait:3000,down,wait:400,down,wait:400,down,wait:900", RANDOM_OPENS,
                     "down at the column end opens the bar")[1]
    walk.step(1, "switch,wait:1500", r"\[Home\] training random: the RANDOM bar closes", "D closes the bar")
    again = walk.step(1, "down,wait:900", RANDOM_OPENS, "the bar opens again")[1]
    if again != full:
        raise RuntimeError(f"D switched the grid's list: {full} machines before, {again} after")
    walk.shot(1, "random_bar")
    machine = walk.step(1, "left,wait:400,left,wait:500,shoot,wait:3000", RANDOM_PICKED, "2500 -> a random machine")[1]
    # The burst, then D leaves the card and START moves to the START button.
    walk.step(1, "shoot,wait:4000,switch,wait:1000,start,wait:800,shoot,wait:2000",
              rf"\[TrainingBattleRules\] CPU 3 placed \(record 1 with machine {machine}",
              "START -> CPU 3 is the random machine", timeout=90)
    # The unit takes the pause about 9 s after it is placed.
    walk.step(1, f"wait:{BATTLE_INPUT_DELAY_MS}," + END_TRAINING, TRAINING_RETURNED, "the end row -> TRAINING SETTING",
              timeout=60)
    walk.step(1, "wait:2500," + SETTING_TO_MODE_SELECT, DECK.format(page="HOME"), "D -> はい -> HOME", timeout=30)


SQUAD_RECORD = r"\[TrainingCpuSquad\] record {record}: CPU {slot} unit \d+ burst \d+ level \d+, team {team}"
SQUAD_PLACED = r"\[TrainingBattleRules\] CPU {slot} placed \(record {record} "
PLAYER_CPU = r"\[TrainingPlayerCpu\] the player's machine \(unit \d+\) reads a CPU's input"


def training_format(walk: Walk) -> None:
    """HOME (any card) -> TRAINING SETTING (C-43): CPU 2 in on team B and CPU 4 in = 1 vs 3, one battle; back, the
    player's ENTRY on CPU = CPUs only (1 vs 3), one battle; back, the cards as they were; HOME."""
    training_entry(walk, 1, "HOME -> TRAINING")
    # CPU 2 (second place): ENTRY CPU, TEAM B (its card goes to the right of VS), D; CPU 4 (last place): ENTRY CPU, D.
    walk.press(1, "wait:2500,right,wait:500,shoot,wait:600,right,wait:500,down,wait:500,right,wait:600,switch,wait:600",
               "CPU 2 in, team B")
    walk.press(1, "right,wait:500,right,wait:500,shoot,wait:600,right,wait:500,switch,wait:600", "CPU 4 in")
    walk.shot(1, "training_format_1v3")
    walk.press(1, "start,wait:800,shoot", "START")
    for record, slot in ((2, 2), (3, 4)):
        walk.expect(1, SQUAD_RECORD.format(record=record, slot=slot, team=1), f"CPU {slot} is on team B", timeout=60)
    for record, slot in ((1, 3), (2, 2), (3, 4)):
        walk.expect(1, SQUAD_PLACED.format(record=record, slot=slot), f"CPU {slot} placed", timeout=90)
    walk.fps(1, 15, "1 vs 3 training battle")
    walk.shot(1, "training_format_1v3_battle")
    walk.step(1, f"wait:{BATTLE_INPUT_DELAY_MS}," + END_TRAINING, TRAINING_RETURNED, "the end row -> TRAINING SETTING",
              timeout=60)
    walk.step(1, "wait:2500,shoot,wait:600,right,wait:600,switch,wait:600,start,wait:800,shoot", PLAYER_CPU,
              "the player's ENTRY on CPU, START", timeout=90)
    walk.expect(1, PLAYER_PLACED, "the player's machine placed", timeout=60)
    walk.fps(1, 15, "training battle of CPUs only")
    walk.shot(1, "training_format_cpus")
    walk.step(1, f"wait:{BATTLE_INPUT_DELAY_MS}," + END_TRAINING, TRAINING_RETURNED, "the end row -> TRAINING SETTING",
              timeout=60)
    # The squad keeps its state for the whole run: back to 1 vs 1 (the player; CPU 2 on team A and out; CPU 4 out).
    walk.press(1, "wait:2500,shoot,wait:600,right,wait:600,switch,wait:600", "the player's ENTRY on 1P")
    walk.press(1, "right,wait:500,shoot,wait:600,down,wait:500,right,wait:500,up,wait:500,right,wait:500,switch,wait:600",
               "CPU 2 on team A, out")
    walk.press(1, "right,wait:500,right,wait:500,shoot,wait:600,right,wait:500,switch,wait:600", "CPU 4 out")
    walk.shot(1, "training_format_restored")
    walk.step(1, SETTING_TO_MODE_SELECT, DECK.format(page="HOME"), "D -> はい -> HOME", timeout=30)


TWO_P_BUTTON = "down,wait:500,right,wait:500,right,wait:500,down,wait:500,shoot,wait:1500"
TWO_P_PAGE = r"\[Home\] training setting: the second player page"


def training_2p_cancel(walk: Walk) -> None:
    """HOME (any card) -> TRAINING SETTING -> 2Pと遊ぶ -> ルームを作る -> the button gives the room up: the search's sequence
    ends with it (no entry of its own afterwards, no wait message), then a second room and D; HOME. Needs HomeHost."""
    training_entry(walk, 1, "HOME -> TRAINING")
    walk.step(1, "wait:2500," + TWO_P_BUTTON, TWO_P_PAGE, "the second player page")
    walk.shot(1, "training_2p_page")
    walk.step(1, "shoot,wait:5000", COOP_TRAINING_ROOM, "ルームを作る")
    walk.shot(1, "training_2p_room")
    walk.step(1, "shoot", r"\[Home\] co-op training: room \d+ given up", "the button gives the room up")
    walk.quiet(1, r"ENTRY_MATCHING", "no search goes on", 15)
    walk.shot(1, "training_2p_stopped")
    walk.step(1, "shoot,wait:1500,shoot,wait:3000", COOP_TRAINING_ROOM, "a second room")
    walk.step(1, "switch", r"\[Home\] co-op training: room \d+ given up", "D gives the second room up")
    walk.quiet(1, r"ENTRY_MATCHING", "no search goes on", 10)
    walk.step(1, "wait:500," + SETTING_TO_MODE_SELECT, DECK.format(page="HOME"), "D -> はい -> HOME", timeout=30)


def triad(walk: Walk) -> None:
    """HOME (any card) -> CPU BATTLE -> Triad -> machine, burst -> COURSE SELECT -> the first course -> stage 1 ->
    pause -> メニューに戻る -> CPU BATTLE, Triad card."""
    walk.step(1, HOME_FIRST + ",shoot,wait:2500", DECK.format(page="CPU BATTLE"), "HOME -> CPU BATTLE")
    walk.step(1, "shoot", MACHINE_SELECT, "Triad -> machine select", timeout=30)
    # Without a server the course select comes after the register request's 10 s timeout: wait for the game's line of
    # its WANTED panel (logged on every course select; the menu timer's own line comes once per process).
    walk.step(1, "wait:3000,shoot,wait:3000,shoot", r"\[TRIAD_WANTED\]", "machine, burst -> COURSE SELECT", timeout=60)
    walk.step(1, "wait:1500,shoot", BATTLE_HUD, "the first course -> stage", timeout=90)
    walk.fps(1, 20, "Triad battle")
    walk.step(1, "wait:9000,start", r"\[Home\] pause: the game is paused", "START pauses the stage")
    walk.shot(1, "pause")
    # Rows 再開 / やり直す / 機体変更 / ゲーム設定 / メニューに戻る; メニューに戻る asks first (cursor on いいえ).
    walk.step(1, "down,wait:300,down,wait:300,down,wait:300,down,wait:300,shoot,wait:1300,left,wait:400,shoot",
              r"\[Home\] pause: the play ends, the mode select follows", "pause -> メニューに戻る -> はい")
    walk.expect(1, PLAY_ENDED, "the Triad play ended")
    walk.expect(1, DECK.format(page="CPU BATTLE") + " 0", "back on CPU BATTLE, Triad card")
    back_home(walk, 1, "CPU BATTLE")


def tutorial(walk: Walk) -> None:
    """HOME (any card) -> CPU BATTLE -> tutorial -> pause -> quit -> CPU BATTLE -> HOME."""
    walk.step(1, HOME_FIRST + ",shoot,wait:2500", DECK.format(page="CPU BATTLE"), "HOME -> CPU BATTLE")
    walk.step(1, "wait:1500,right,wait:500,right,wait:500,shoot", r"\[Home\] single: the tutorial starts",
              "CPU BATTLE -> tutorial")
    walk.step(1, "wait:25000,start", r"\[Home\] pause: the game is paused", "START pauses the tutorial", timeout=60)
    walk.shot(1, "tutorial_pause")
    # Rows 再開 / ゲーム設定 / チュートリアルをやめる (it asks nothing).
    walk.step(1, "down,wait:300,down,wait:300,shoot", r"\[Home\] pause: the tutorial ends", "pause -> quit the tutorial")
    walk.expect(1, DECK.format(page="CPU BATTLE"), "back on CPU BATTLE")
    back_home(walk, 1, "CPU BATTLE")


ROOM_PAGE = r"\[Home\] room (\d{6}): the room page"
# Battle time limits count frames (12600 = 210 s at 60 fps): the waits allow for a machine down to 24 fps.
ROOM_BATTLE_END = 12600 // 24 + 60


def room_pick(walk: Walk, n: int) -> None:
    """On a room page with no machine: 機体を選ぶ -> machine, burst -> the room page -> 出撃する (ready)."""
    walk.step(n, "wait:1500,shoot", r"\[Home\] room \d{6}: machine select, then the room again", "機体を選ぶ")
    walk.step(n, PICK, r"\[Home\] room \d{6}: member state waiting \(machine [1-9]", "machine, burst -> room page",
              timeout=60)
    walk.step(n, "wait:2500,shoot", r"\[Home\] room \d{6}: member state ready", "出撃する (ready)")


def custom(walk: Walk) -> None:
    """CUSTOM MATCH on HomeHost (PRIVATE MATCH)."""
    room_walk(walk, "CUSTOM MATCH", TO_CUSTOM)


# ROOM SETTING: right = the rule panel (対戦形式 first), down = ルール, decide edits it, right twice = the third rule
# (past デュアルセレクト), decide keeps it.
SETTING_SCORE_RULE = "right,wait:500,down,wait:400,shoot,wait:400,right,wait:400,right,wait:400,shoot,wait:500,"


# ROOM SETTING: down twice on the rule panel = +BURST X! (OFF / ON, a flag on the rule, not a rule of the list: the
# list is ノーマル..無限射撃 and wraps), decide edits it, right = ON, decide keeps it.
SETTING_BURST_ON = "right,wait:500,down,wait:400,down,wait:400,shoot,wait:400,right,wait:400,shoot,wait:500,"
BURST_RULES = r"\[Home\] room rules: rule 0 \(native 0\), flags 0x1,"


def custom_fes(walk: Walk) -> None:
    """A CUSTOM room with a fes rule: its battle shows the エクバフェス title (kind 9, U-13)."""
    room_walk(walk, "CUSTOM MATCH", TO_CUSTOM, SETTING_SCORE_RULE, r"battle kind 9 \(native \d+, rule [1-9]\)")


def custom_burst(walk: Walk) -> None:
    """A CUSTOM room with +BURST X! on (the normal rule with flag kRuleFlagBurstX, xDocs 14 M-5): the room's rules and
    its battle's rules carry the flag; the battle runs to its time limit."""
    room = room_open(walk, "CUSTOM MATCH", TO_CUSTOM, SETTING_BURST_ON)
    walk.expect(1, BURST_RULES, "p1 room rules with +BURST X!")
    room_play(walk, room, "CUSTOM MATCH", r"battle kind \d+ \(native \d+, rule 0\)")


# ROOM SETTING rule walks (xDocs 14 M-2 / M-5). The RULE panel opens on the format row; the rule row is one down; the
# time row goes from 210 s three steps back to 120 s (a shorter battle at the lab's ~24 fps). Rows that do not apply
# are skipped: the tier row outside 1on1.
TIME_120 = "shoot,wait:400,left,wait:400,left,wait:400,left,wait:400,shoot,wait:500,"
# The format from SHUFFLE two steps on to 1on1; the rule becomes the first 1on1 rule (7, ONE).
FORMAT_ONE_ON_ONE = "right,wait:500,shoot,wait:400,right,wait:400,right,wait:400,shoot,wait:500,"


def setting_team_rule(steps: int) -> str:
    """A team-format rule `steps` on from ノーマル (kTeamRules), the time two rows further down (+BURST X!, time)."""
    return ("right,wait:500,down,wait:400,shoot,wait:400," + "right,wait:400," * steps +
            "shoot,wait:500,down,wait:400,down,wait:400," + TIME_120)


def setting_one_on_one_rule(steps: int) -> str:
    """1on1 and its rule `steps` on from ONE (kOneOnOneRules), all costs (a tier blacks the cursor's machine out), the
    time three rows further down (+BURST X!, tier, time)."""
    rule = "down,wait:400,shoot,wait:400," + "right,wait:400," * steps + "shoot,wait:500," if steps else "down,wait:400,"
    return FORMAT_ONE_ON_ONE + rule + "down,wait:400,down,wait:400,down,wait:400," + TIME_120


def rule_walk(setting: str, rule: int, native: int) -> Callable[[Walk], None]:
    """A CUSTOM room with one room rule (HomeRoomRules::Rule `rule`, the native rule `native`), 120 s: the room logs
    the rule, the battle's mode title carries the native rule, the battle runs to its end and both leave. In the
    1on1 rules (native 4 / 9) the battle has the two players and no CPU (the battle shot shows it)."""
    def run(walk: Walk) -> None:
        room = room_open(walk, "CUSTOM MATCH", TO_CUSTOM, setting)
        walk.expect(1, rf"\[Home\] room rules: rule {rule} \(native {native}\), flags 0x0, 7200 frames",
                    f"p1 room rules {rule} (native {native})")
        room_play(walk, room, "CUSTOM MATCH", rf"battle kind \d+ \(native \d+, rule {native}\)")
    return run


# DUAL SELECT (rule 1) picks two machines, which the room pick (PICK) does not press: no walk.
RULE_WALKS: dict[str, Callable[[Walk], None]] = {
    "custom-1on1": rule_walk(setting_one_on_one_rule(0), 7, 4),
    "custom-1on1-ueb": rule_walk(setting_one_on_one_rule(1), 8, 9),
    "custom-ascore": rule_walk(setting_team_rule(3), 3, 5),
    "custom-aboost": rule_walk(setting_team_rule(4), 4, 6),
    "custom-unlimited": rule_walk(setting_team_rule(5), 5, 7),
    "custom-mugen": rule_walk(setting_team_rule(6), 6, 8),
}


def custom_rules(walk: Walk) -> None:
    """Every rule walk above in order, each in its own room."""
    for run in RULE_WALKS.values():
        run(walk)


def lan(walk: Walk) -> None:
    """LAN MATCH with no server at all (`lab-up --no-server`): the creator hosts the room itself (OFFLINE MATCH)."""
    room_walk(walk, "LAN MATCH", TO_LAN)


def room_walk(walk: Walk, menu: str, to_menu: str, setting: str = "", kind: str = "") -> None:
    """p1 creates a room (`setting`: keys on ROOM SETTING first; default settings without), p2 finds it in the room
    list and joins; both pick from the room page and get ready; the host starts (`kind`: the mode title line it must
    log); one battle with CPUs to its time limit; both back on the room page, then both leave the room (member first)
    back to HOME."""
    room_play(walk, room_open(walk, menu, to_menu, setting), menu, kind)


def room_open(walk: Walk, menu: str, to_menu: str, setting: str = "") -> str:
    """p1 creates a room from HOME (`setting`: keys on ROOM SETTING first) and waits on its page; p2 opens the room
    list from HOME. The room's number."""
    page = DECK.format(page=re.escape(menu))
    walk.step(1, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), "p1 HOME -> ONLINE")
    walk.step(1, to_menu, page, f"p1 ONLINE -> {menu}")
    walk.press(1, ROOM_CREATE, "p1 ルームを作る -> ROOM SETTING")
    walk.shot(1, "room_setting")
    walk.step(1, setting + SETTING_CREATE, r"\[Home\] room entry: create \(", "p1 ROOM SETTING -> create")
    room = walk.expect(1, ROOM_PAGE, "p1 on its room page")[1]
    walk.note(f"room {room}")
    walk.step(2, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), "p2 HOME -> ONLINE")
    walk.step(2, to_menu, page, f"p2 ONLINE -> {menu}")
    # Held keys: a tap of right went unseen at a low frame rate (lab 2026-12-01) and the decide created a room instead.
    walk.press(2, "right:200,wait:600,shoot:200,wait:4000", "p2 ルームを探す -> room list")
    walk.shot(2, "room_list")
    return room


# HomeHost drops a member that stopped polling after its timeout (the host hand-over took 12 s in the v2 suite).
ROOM_DROP_TIMEOUT = 60.0


ROOM_SERVER = f"http://{gt_lab.SERVER_HOST}:{gt_lab.SERVER_PORT}"
# A character key no game data has (a friend's mod machine; HomeHost takes 0..2^31-1) and a member node no lab client
# uses.
UNKNOWN_MACHINE = 999999901
GHOST_NODE = 4100
# HomeHost drops a member that stopped polling; the walk's member polls faster than that.
GHOST_POLL_SECONDS = 2.0


def room_request(method: str, path: str, **params: int | str) -> str:
    """One HomeHost room request the walk makes itself (a member that is no lab client); its answer line."""
    request = urllib.request.Request(f"{ROOM_SERVER}{path}?{urllib.parse.urlencode(params)}",
                                     data=b"" if method == "POST" else None, method=method)
    with urllib.request.urlopen(request, timeout=10) as answer:
        return answer.read().decode("ascii").strip()


def keep_member(number: str, node: int, stop: threading.Event) -> None:
    """The walk's member polls its room until `stop` (as a PCB's room page does)."""
    while not stop.wait(GHOST_POLL_SECONDS):
        room_request("GET", "/home/room", number=number, node=node, since=0)


def build_tag(walk: Walk, n: int) -> int:
    """The client's netplay build tag (logged at boot, before the walk's cursor)."""
    match = re.search(r"\[BuildTag\] tag ([0-9A-F]{8})", read_text(walk.client(n).log, 0))
    if match is None:
        raise LookupError(f"p{n} logged no build tag")
    return int(match.group(1), 16)


def room_unknown_machine(walk: Walk) -> None:
    """A CUSTOM room member picks a machine this PC's game data does not have (a friend's mod machine; the member is
    posted to HomeHost by the walk): p1's room page shows RX-78-2's picture and name for it and logs the stand-in once;
    nothing stops the game (user 2026-12-01: no error window, RX-78-2 by default). The client is ended (lab-up again)."""
    walk.step(1, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), "p1 HOME -> ONLINE")
    walk.step(1, TO_CUSTOM, DECK.format(page="CUSTOM MATCH"), "p1 ONLINE -> CUSTOM MATCH")
    walk.press(1, ROOM_CREATE, "p1 ルームを作る -> ROOM SETTING")
    walk.step(1, SETTING_CREATE, r"\[Home\] room entry: create \(", "p1 ROOM SETTING -> create")
    room = walk.expect(1, ROOM_PAGE, "p1 on its room page")[1]
    answer = room_request("POST", "/home/room/join", number=room, node=GHOST_NODE, name="GHOST",
                          build=build_tag(walk, 1))
    walk.note(f"a member joins room {room}: {answer}")
    stop = threading.Event()
    poller = threading.Thread(target=keep_member, args=(room, GHOST_NODE, stop), daemon=True)
    poller.start()
    try:
        # A ready member's card shows its machine (a picking one shows none).
        answer = room_request("POST", "/home/room/member", number=room, node=GHOST_NODE, state="ready",
                              unit=UNKNOWN_MACHINE, burst=0, stage=0)
        walk.note(f"the member is ready with machine {UNKNOWN_MACHINE}: {answer}")
        walk.expect(1, rf"\[Home\] (art swap: {UNKNOWN_MACHINE}|room ui: machine {UNKNOWN_MACHINE}) has no",
                    "p1 shows RX-78-2 for the unknown machine", timeout=30)
        walk.quiet(1, r"\[critical\]", "p1 keeps running with the unknown machine on its page", 10)
        walk.shot(1, "unknown_machine_room")
    finally:
        stop.set()
        poller.join()
    walk.kill(1, "the walk ends")


def room_drop(walk: Walk) -> None:
    """CUSTOM room on HomeHost: p2 joins, then p2's process is killed; the host sees the member dropped and leaves the
    room back to HOME. p2 stays gone (`lab-up` again)."""
    room = room_open(walk, "CUSTOM MATCH", TO_CUSTOM)
    walk.step(2, "shoot", rf"\[Home\] room entry: join room {room}", "p2 joins the listed room")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page")
    walk.expect(1, rf"\[Home\] room {room}: event join, node \d+", "p1 sees p2 join")
    walk.kill(2, "the member's client")
    walk.expect(1, rf"\[Home\] room {room}: event (drop|leave), node \d+", "p1 sees the member dropped",
                timeout=ROOM_DROP_TIMEOUT)
    walk.shot(1, "room_member_dropped")
    leave_room(walk, 1, room, "CUSTOM MATCH")


def room_host_drop(walk: Walk) -> None:
    """CUSTOM room on HomeHost: p2 joins, then the host p1's process is killed; p2 becomes the host and leaves the
    room back to HOME. p1 stays gone (`lab-up` again)."""
    room = room_open(walk, "CUSTOM MATCH", TO_CUSTOM)
    walk.step(2, "shoot", rf"\[Home\] room entry: join room {room}", "p2 joins the listed room")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page")
    walk.kill(1, "the host's client")
    walk.expect(2, rf"\[Home\] room {room}: event host, node \d+", "p2 sees the host hand-over",
                timeout=ROOM_DROP_TIMEOUT)
    walk.shot(2, "room_host_dropped")
    leave_room(walk, 2, room, "CUSTOM MATCH")


# 2026-11-23 netplay round: a room battle that cannot start ends with a popup and the room page; a crashed member can
# join again. HomeHost drops a silent battle member after BattleDropSeconds (20 s) and cancels a battle whose seats did
# not all enter after BattleEntrySeconds (20 s).
BATTLE_FAILED = r"\[Home\] room {room}: battle (\d+) (?:given up \((\w+)\)|cancelled by the host: reason (\w+))"
SEARCH_STOPPED = r"\[Home\] room {room}: the search stopped, the room page comes back"
BATTLE_STARTS = r"\[Home\] room {room}: battle (\d+) starts"
# EXVS2-POC HomeWarmup: a ready room member (the host too) trains while it waits; START asks a question.
WARMUP_RUNS = r"\[Home\] warmup: the training section runs"
WARMUP_TOASTS = r"\[Home\] room \d+: the room's toasts show over the warm-up battle"
WARMUP_ASK_START = r"\[Home\] warmup: START asks the host whether the room's battle starts with CPUs"
WARMUP_ASK_RETURN = r"\[Home\] warmup: START asks for the way back to the room page"
ROOM_FAIL_TIMEOUT = 60.0


def room_pair_ready(walk: Walk) -> tuple[str, float]:
    """A 1on1 CUSTOM room (rule ONE, 120 s): p1 creates it, p2 joins from the list, both pick and get ready; the
    second ready forms the battle at once. The room's number and the time of the second ready."""
    room = room_open(walk, "CUSTOM MATCH", TO_CUSTOM, setting_one_on_one_rule(0))
    walk.step(2, "shoot", rf"\[Home\] room entry: join room {room}", "p2 joins the listed room")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page")
    room_pick(walk, 1)
    room_pick(walk, 2)
    return room, time.time()


def room_failed_back_to_room(walk: Walk, n: int, room: str) -> None:
    """Client n's room battle failed: the failure line (its reason), the popup over the room page, no battle."""
    failed = walk.expect(n, BATTLE_FAILED.format(room=room), f"p{n} the battle failed", timeout=ROOM_FAIL_TIMEOUT)
    walk.note(f"p{n} battle {failed[1]} failed: {failed[2] or failed[3]}")
    walk.expect(n, SEARCH_STOPPED.format(room=room), f"p{n} the search stopped")
    walk.expect(n, rf"\[Home\] room {room}: the room page", f"p{n} back on the room page")
    # A failed hole punch's notice waits 4 s for a relayed battle (EXVS2-POC HomeRoomLobby kPunchNoticeDelayMs).
    walk.press(n, "wait:6000", "the popup opens")
    walk.shot(n, "room_battle_failed_popup")
    walk.press(n, "shoot,wait:1500", "the popup closes")
    walk.quiet(n, BATTLE_STARTS.format(room=room), f"p{n} no battle starts afterwards", 10)


def room_start_fail(kill_on: str) -> Callable[[Walk], None]:
    """Both ready in a 1on1 room; p2 is killed at `kill_on` (p2's assignment, or p1's hole punch start): p1's battle
    fails (no entry, a drop, or the punch), p1 gets the popup on its room page and leaves; p2 stays gone."""

    def body(walk: Walk) -> None:
        room, _ = room_pair_ready(walk)
        if kill_on == "assignment":
            walk.expect(2, rf"\[Home\] room {room}: battle \d+, seat", "p2 assigned to the battle")
        else:
            walk.expect(1, r"\[Home\] multiplayer: hole punch starts", "p1 hole punch starts")
        walk.kill(2, f"the member's client at its {kill_on}")
        room_failed_back_to_room(walk, 1, room)
        leave_room(walk, 1, room, "CUSTOM MATCH")

    return body


def room_battle_kill_rejoin(walk: Walk) -> None:
    """A 1on1 room battle (ready -> battle start timed); p2 is killed in the battle: p1 sees the drop, plays the battle
    to its end and is back on the room page; p2 boots again and joins the same room from the list."""
    room, ready_at = room_pair_ready(walk)
    started = walk.expect(1, BATTLE_STARTS.format(room=room), "p1 battle starts", timeout=60)
    walk.note(f"ready -> battle starts (p1): {time.time() - ready_at:.1f} s, battle {started[1]}")
    walk.expect(2, BATTLE_STARTS.format(room=room), "p2 in the same battle")
    walk.expect(1, BATTLE_HUD, "p1 battle HUD", timeout=90)
    walk.kill(2, "the member's client in the battle")
    # The native battle may end on the lost peer before HomeHost drops it (BattleDropSeconds), or after.
    over = r"\[Home\] multiplayer: the room battle is over, back to the room"
    dropped = rf"\[Home\] room {room}: event drop, node \d+"
    room_page = rf"\[Home\] room {room}: the room page"
    first = walk.expect(1, rf"(?:{over}|{dropped})", "p1 battle over or p2 dropped", timeout=ROOM_BATTLE_END)
    if re.search(over, first[0]):
        walk.expect(1, room_page, "p1 back on the room page")
        walk.expect(1, dropped, "p1 sees p2 dropped", timeout=ROOM_DROP_TIMEOUT)
    else:
        walk.expect(1, over, "p1 battle over", timeout=ROOM_BATTLE_END)
        walk.expect(1, room_page, "p1 back on the room page")
    walk.restart(2, "the crashed member")
    walk.step(2, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), "p2 HOME -> ONLINE")
    walk.step(2, TO_CUSTOM, DECK.format(page=re.escape("CUSTOM MATCH")), "p2 ONLINE -> CUSTOM MATCH")
    # Held keys: a tap of right went unseen at a low frame rate (lab 2026-12-01) and the decide created a room instead.
    walk.press(2, "right:200,wait:600,shoot:200,wait:4000", "p2 ルームを探す -> room list")
    walk.step(2, "shoot", rf"\[Home\] room entry: join room {room}", "p2 joins the same room again")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page again")
    walk.expect(1, rf"\[Home\] room {room}: event join, node \d+", "p1 sees p2 join again")
    walk.shot(1, "room_rejoined")
    leave_room(walk, 2, room, "CUSTOM MATCH")
    leave_room(walk, 1, room, "CUSTOM MATCH")


def room_play(walk: Walk, room: str, menu: str, kind: str = "") -> None:
    """From p2 on the room list (the room first in the list) and p1 alone on its room page to both back on HOME."""
    walk.step(2, "shoot", rf"\[Home\] room entry: join room {room}", "p2 joins the listed room")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page")
    walk.shot(2, "room_page_member")
    room_pick(walk, 1)
    room_pick(walk, 2)
    # The host warms up once ready like every member (EXVS2-POC 2026-11-26); its はじめる with CPUs is the warm-up's
    # START question (cursor on いいえ) while another member is ready.
    walk.expect(1, WARMUP_RUNS, "p1 (host) warm-up section runs", timeout=60)
    walk.expect(1, BATTLE_HUD, "p1 warm-up battle HUD", timeout=90)
    walk.step(1, "wait:2500,start,wait:1500", WARMUP_ASK_START, "p1 START: the CPU start question")
    walk.shot(1, "warmup_start_question")
    walk.step(1, "left,wait:600,shoot", rf"\[Home\] room {room}: battle \d+ starts", "p1 yes: はじめる", timeout=60)
    walk.expect(2, rf"\[Home\] room {room}: battle \d+ starts", "p2 in the same battle")
    if kind:
        # The line names the battle's matching room, not the HomeHost room number.
        walk.expect(1, rf"\[Home\] mode title: room \d+ {kind}", "p1 mode title", timeout=90)
        walk.shot(1, "vs_title")
    walk.expect(1, BATTLE_HUD, "p1 battle HUD", timeout=90)
    walk.fps(1, 30, f"{menu} battle (two clients)")
    walk.shot(1, "room_battle")
    # The result pose comes between the battle result and the way back; its action window (the winner's OPTION menu,
    # the loser's rematch prompt) stays hidden at home, so both sides are shot.
    walk.expect(1, r"\[Home\] battle result: ", "p1 battle result", timeout=ROOM_BATTLE_END)
    walk.press(1, "wait:2500", "the result pose")
    walk.shot(1, "room_result_pose")
    walk.shot(2, "room_result_pose")
    for n in (1, 2):
        walk.expect(n, r"\[Home\] multiplayer: the room battle is over, back to the room", f"p{n} battle over",
                    timeout=ROOM_BATTLE_END)
        walk.expect(n, rf"\[Home\] room {room}: the room page", f"p{n} back on the room page")
    walk.press(1, "wait:2500", "the room page fades in")
    walk.shot(1, "room_page_after")
    leave_room(walk, 2, room, menu)
    leave_room(walk, 1, room, menu)


# D puts the room page's cursor on ルームを出る; its question's cursor starts on いいえ.
LEAVE_ROOM = "wait:1500,switch,wait:600,shoot,wait:1500,left,wait:600,shoot"
# The parent page of each deck page that a room or a pair leads back to.
PARENT = {"CUSTOM MATCH": "ONLINE BATTLE", "LAN MATCH": "ONLINE BATTLE", "RANDOM MATCH team": "ONLINE BATTLE",
          "ONLINE BATTLE": "HOME", "CO-OP TRIAD": "CPU BATTLE", "CPU BATTLE": "HOME"}


def back_home(walk: Walk, n: int, page: str) -> None:
    """D page by page from a deck page to HOME; a D during the mode select's intro is ignored, so it is pressed again
    until the parent page's line shows."""
    while page != "HOME":
        parent = PARENT[page]
        walk.step_until(n, "wait:1000,switch", DECK.format(page=re.escape(parent)), f"p{n} D: {page} -> {parent}",
                        attempts=4, each=4.0)
        page = parent


def leave_room(walk: Walk, n: int, room: str, menu: str) -> None:
    """Leave the room page (ルームを出る -> はい) back to its deck page, then to HOME."""
    walk.step(n, LEAVE_ROOM, rf"\[Home\] room {room}: the player left the room", f"p{n} ルームを出る")
    walk.expect(n, DECK.format(page=re.escape(menu)), f"p{n} back on {menu}")
    back_home(walk, n, menu)


COOP_ROOM = r"\[Home\] multiplayer: co-op Triad pair, room (\d+)"
COOP_PICKED = r"\[Home\] multiplayer: the pick from the pair's page ends without the wait for the partner"
COURSE_STAGE_END = 180 * 60 // 24


def coop(walk: Walk) -> None:
    """CO-OP TRIAD room first (C-02): p1 creates a room, p2 enters its number; both pick from the pair's page; the
    host's 出撃する takes both to COURSE SELECT; the host picks; one stage on both to its time limit; both back on
    the CO-OP TRIAD page."""
    for n in (1, 2):
        walk.step(n, HOME_FIRST + ",shoot,wait:2500", DECK.format(page="CPU BATTLE"), f"p{n} HOME -> CPU BATTLE")
        walk.step(n, "right,wait:600,shoot,wait:2500", DECK.format(page="CO-OP TRIAD"), f"p{n} -> CO-OP TRIAD")
    walk.press(1, "right,wait:600,shoot", "p1 ルームを作る")
    room = walk.expect(1, COOP_ROOM, "p1 on the pair's page")[1]
    walk.note(f"room {room}")
    walk.press(2, "right,wait:500,right,wait:500,shoot,wait:2500," + digits(room) + ",wait:400,shoot", "p2 ルームに入る")
    walk.expect(2, COOP_ROOM.replace(r"(\d+)", room), "p2 on the pair's page")
    for n in (1, 2):
        walk.expect(n, r"\[Home\] multiplayer: partner found", f"p{n} partner linked", timeout=60)
    walk.shot(2, "coop_page")
    for n in (1, 2):
        walk.step(n, "wait:1500,shoot,wait:8000,shoot,wait:3000,shoot", COOP_PICKED, f"p{n} picks from the page",
                  timeout=60)
    walk.shot(1, "coop_page_ready")
    walk.step(1, "wait:2500,shoot", r"\[Home\] multiplayer: the co-op pair's course starts", "p1 出撃する")
    walk.expect(2, r"\[Home\] multiplayer: the co-op pair's course starts", "p2 follows to the course")
    walk.press(1, "wait:12000,shoot", "p1 picks the course")
    for n in (1, 2):
        walk.expect(n, BATTLE_HUD, f"p{n} in the stage", timeout=90)
    walk.fps(1, 25, "co-op Triad stage (two clients)")
    walk.shot(1, "coop_stage")
    for n in (1, 2):
        walk.expect(n, PLAY_ENDED, f"p{n} play ended", timeout=COURSE_STAGE_END)
        walk.expect(n, DECK.format(page="CO-OP TRIAD"), f"p{n} back on CO-OP TRIAD")


TRAINING_PAGE = r"\[Home\] training setting: the squad cards page"
TRAINING_PICKED = r"\[Home\] training setting: the player picked machine"
# HOME training goes the CPU battle's way (2026-11-21): the arcade machine select, the EX burst, then TRAINING SETTING
# on Side 7 (0xFE67F4F9); the end row and the PLAYER card's machine come back to it with its settings.
TRAINING_SIDE7 = r"\[Home\] training setting: stage 4268225785 "
TRAINING_RETURNED = r"\[Home\] training return: the setup starts from the last battle's settings"
TRAINING_REFUSED = r"\[Home\] training setting: START refused, the player has not picked a machine"
# A card's pick at ~24 fps (2026-11-21): fixed waits lost presses, so each step waits for the screen's own line and the
# decides are pressed again until they land. The grid logs its opening; the game logs the burst popup when its intro
# starts (a ported machine took 27 s to get there).
TRAINING_GRID = r"\[MachineSelectRing\] training (opened|refreshed)"
BURST_POPUP = r"\[EXBRST_MSG\]"


def machine_pick(walk: Walk, n: int, after: str, what: str) -> None:
    """The open machine select's pick: the machine once the screen takes it, then the burst, until `after` is logged.
    A retry must wait out the screen's answer: an extra decide after a landed one acts on the next screen."""
    walk.step_until(n, "wait:1500,shoot", BURST_POPUP, f"{what}: machine", attempts=6, each=7.0)
    walk.step_until(n, "wait:1500,shoot", after, f"{what}: burst", attempts=4, each=7.0)


def training_entry(walk: Walk, n: int, what: str) -> None:
    """HOME (any card) -> TRAINING SETTING (C-48) -> the PLAYER card's pick on the training menu's grid -> the cards."""
    walk.step(n, HOME_FIRST + ",right,wait:400,right,wait:400,shoot", TRAINING_PAGE, f"{what}: TRAINING SETTING",
              timeout=30)
    player_pick(walk, n, what)


def player_pick(walk: Walk, n: int, what: str, settle: bool = True, on_machine_row: bool = False) -> None:
    """TRAINING SETTING's PLAYER card (the cursor on it): its MACHINE row, the grid's machine, the burst, back on the
    card; D leaves the card for the cards row. `on_machine_row`: the cursor already rests on the MACHINE row (a refused
    START puts it there), one decide opens the grid."""
    if on_machine_row:
        keys = "shoot"
    else:
        keys = PLAYER_CARD_MACHINE if settle else PLAYER_CARD_MACHINE.removeprefix("wait:2500,")
    walk.step(n, keys, TRAINING_GRID, f"{what}: grid", timeout=60)
    walk.step_until(n, "wait:1500,shoot", BURST_POPUP, f"{what}: machine", attempts=6, each=7.0)
    walk.step_until(n, "wait:1500,shoot", TRAINING_PICKED, f"{what}: burst", attempts=4, each=7.0)
    walk.press(n, "wait:1500,switch,wait:800", f"{what}: D leaves the card")


def training_pick(walk: Walk, n: int, what: str, settle: bool = True) -> None:
    """A co-op player's own card's pick on the training menu's grid: card and machine row, the machine once the grid is
    up, then the burst."""
    walk.step(n, ("wait:2500," if settle else "") + "shoot,wait:1500,shoot", TRAINING_GRID, f"{what}: grid", timeout=60)
    walk.step_until(n, "wait:1500,shoot", BURST_POPUP, f"{what}: machine", attempts=6, each=7.0)
    walk.step_until(n, "wait:1500,shoot", TRAINING_PICKED, f"{what}: burst", attempts=4, each=7.0)
COOP_TRAINING_ROOM = r"\[Home\] single: co-op training, the training searches its second player online \(room (\d+), create"


def training_digits(number: str) -> str:
    """The 2P room number page of TRAINING SETTING: `up` counts a box up, decide moves to the next box."""
    if not number.isdigit():
        raise ValueError(f"room number {number!r} is not all digits")
    # 400 ms per press: at the lab's ~25 fps a 250 ms gap lost presses (2026-12-01, 788493 came out as 780930).
    boxes = [",".join(["up,wait:400"] * int(d) + ["shoot,wait:500"]) for d in number]
    return ",".join(boxes)


def coop_training_join(walk: Walk) -> str:
    """Both pick their machine on their PLAYER card first; p1 makes a room on the second player
    page (2Pと遊ぶ -> ルームを作る); p2 enters its number on the same page (ルームに入る). Returns the room number."""
    for n in (1, 2):
        training_entry(walk, n, f"p{n} HOME -> TRAINING")
    # The strip under the cards: down, right, right, down = 2Pと遊ぶ.
    walk.step(1, "wait:2500," + TWO_P_BUTTON, TWO_P_PAGE, "p1 the second player page")
    room = walk.step(1, "shoot,wait:2500", COOP_TRAINING_ROOM, "p1 ルームを作る")[1]
    walk.note(f"room {room}")
    # The second player's card (CPU 2's place) shows the room's number with the spinner over its machine box (U-14).
    walk.press(1, "wait:1500", "the room's card settles")
    walk.shot(1, "coop_training_room_card")
    walk.step(2, "wait:2500," + TWO_P_BUTTON, TWO_P_PAGE, "p2 the second player page")
    walk.step(2, "down,wait:500,shoot,wait:1500", r"\[Home\] training setting: the 2P room number page", "p2 ルームに入る")
    walk.press(2, training_digits(room) + ",shoot", "p2 enters the room number")
    for n in (1, 2):
        walk.expect(n, rf"\[Home\] co-op training: the partner is linked \(room {room}\)", f"p{n} partner linked",
                    timeout=60)
    walk.shot(1, "coop_training_linked")
    walk.shot(2, "coop_training_linked")
    return room


def coop_training(walk: Walk) -> None:
    """Co-op training (C-24): the 2P joins with the machine it picked on its machine select and changes it on its own
    card; the host (its cursor on the PLAYER card after the section is rebuilt) starts; one TAG battle on both; the host
    ends the training and both return to HOME."""
    coop_training_join(walk)
    # The section is built again with the partner: the 2P's page comes back (about 3 s after the link), its cursor on
    # its own card: card -> machine row -> machine -> burst (the training menu's own grid: the room stays).
    walk.expect(2, TRAINING_PAGE, "p2 TRAINING SETTING built again with the partner")
    walk.expect(1, TRAINING_PAGE, "p1 TRAINING SETTING built again with the partner")
    training_pick(walk, 2, "p2 changes its machine on its own card")
    # The host's cursor rests on its PLAYER card (not inside it, where D would leave the page): START moves it to the
    # START button.
    walk.step(1, "wait:1500,start,wait:1000,shoot", BATTLE_HUD, "p1 START", timeout=90)
    walk.expect(2, BATTLE_HUD, "p2 in the same battle", timeout=60)
    walk.fps(1, 20, "co-op training (two clients)")
    walk.shot(2, "coop_training_battle")
    walk.step(1, END_TRAINING, r"\[Home\] multiplayer: the co-op training ends, its room is closed", "p1 ends the training")
    for n in (1, 2):
        walk.expect(n, PLAY_ENDED, f"p{n} play ended")
        walk.expect(n, DECK.format(page="HOME"), f"p{n} back on HOME")


ONLINE_BATTLE_END = 12600 // 24 + 90
NEXT_BATTLE = r"\[Home\] multiplayer: the battle is over, next battle page"
WAITING = r"\[Home\] multiplayer: waiting for the opponent \(no CPU course\)"


def online_battle_and_menu(walk: Walk, clients: tuple[int, ...], what: str, page: str = "ONLINE BATTLE") -> None:
    """Every client in one online battle, to its end, NEXT BATTLE, D (menu), back on the deck page the play began
    on, then HOME."""
    for n in clients:
        walk.expect(n, BATTLE_HUD, f"p{n} in the {what} battle", timeout=150)
    walk.fps(1, 30, f"{what} battle ({len(clients)} clients)")
    walk.shot(1, f"{what}_battle")
    for n in clients:
        walk.expect(n, NEXT_BATTLE, f"p{n} NEXT BATTLE", timeout=ONLINE_BATTLE_END)
    walk.shot(1, f"{what}_next_battle")
    for n in clients:
        # D points at メニューに戻る (the last card); decide takes it.
        walk.step(n, "wait:1500,switch,wait:600,shoot", r"\[Home\] multiplayer: the play ends after the battle",
                  f"p{n} D, メニューに戻る")
        walk.expect(n, DECK.format(page=re.escape(page)), f"p{n} back on {page}")
        back_home(walk, n, page)


def shuffle(walk: Walk) -> None:
    """RANDOM MATCH (SINGLE) with four humans: machine, burst and stage first, then the waiting page; the match
    starts once four are in (D-9); one battle; NEXT BATTLE -> menu."""
    for n in (1, 2, 3, 4):
        shuffle_wait(walk, n)
    walk.shot(4, "shuffle_waiting")
    online_battle_and_menu(walk, (1, 2, 3, 4), "shuffle")


STOPPED = r"\[Home\] multiplayer: the player stopped searching"
# The waiting page: D puts the cursor on 検索をやめる, decide takes it. Both keys are held: the page reads them once a
# frame, and a tap during the hole punch's start (a long frame at ~23 fps) went unseen (D lost, decide on the card).
STOP_SEARCH = "switch:200,wait:800,shoot:200"
# After a stop, how long the three left waiting must stay out of a battle (a match formed around the stopped player).
GHOST_WATCH_SECONDS = 30.0


def shuffle_wait(walk: Walk, n: int) -> None:
    """HOME -> RANDOM MATCH (SINGLE) -> machine, burst, stage -> the waiting page."""
    walk.step(n, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), f"p{n} HOME -> ONLINE")
    walk.step(n, "wait:1000,shoot", MACHINE_SELECT, f"p{n} RANDOM (SINGLE) -> machine select", timeout=30)
    walk.step(n, "wait:3000,shoot,wait:3000,shoot,wait:5000,shoot", WAITING, f"p{n} machine, burst, stage -> wait",
              timeout=60)


def search_cancel(walk: Walk) -> None:
    """The stop-search race (xDocs 09 H4 / S9): p1..p3 wait in RANDOM MATCH (SINGLE), p4 joins the wait and p1 stops
    searching while the four are being matched. No battle may form around p1; p1 searches again and the four meet in
    one battle (the next round still sends its entry); NEXT BATTLE -> menu."""
    for n in (1, 2, 3):
        shuffle_wait(walk, n)
    shuffle_wait(walk, 4)
    walk.step(1, STOP_SEARCH, STOPPED, "p1 stops searching while the four are matched")
    walk.expect(1, DECK.format(page="ONLINE BATTLE"), "p1 back on ONLINE BATTLE")
    for n in (2, 3, 4):
        walk.quiet(n, BATTLE_HUD, f"p{n} no battle without p1", GHOST_WATCH_SECONDS)
    walk.shot(2, "search_cancel_left_waiting")
    back_home(walk, 1, "ONLINE BATTLE")
    shuffle_wait(walk, 1)
    online_battle_and_menu(walk, (1, 2, 3, 4), "search-cancel")


PUNCH_STARTS = r"\[Home\] multiplayer: hole punch starts"


def punch_cancel(walk: Walk) -> None:
    """The stop-during-punch race (xDocs 09 H4 / S9, 14 S-9 / S-19): the four wait in RANDOM MATCH (SINGLE); once
    p1's hole punch starts p1 stops searching. No battle may form without p1 (the others' punch fails and their
    search goes on); p1 searches again and the four meet in one battle (p1 still sends its entry); NEXT BATTLE ->
    menu."""
    for n in (1, 2, 3, 4):
        shuffle_wait(walk, n)
    walk.expect(1, PUNCH_STARTS, "p1's hole punch starts", timeout=90)
    walk.step(1, STOP_SEARCH, STOPPED, "p1 stops searching during its hole punch")
    walk.expect(1, DECK.format(page="ONLINE BATTLE"), "p1 back on ONLINE BATTLE")
    for n in (2, 3, 4):
        walk.quiet(n, BATTLE_HUD, f"p{n} no battle without p1", GHOST_WATCH_SECONDS)
    walk.shot(2, "punch_cancel_left_waiting")
    back_home(walk, 1, "ONLINE BATTLE")
    shuffle_wait(walk, 1)
    online_battle_and_menu(walk, (1, 2, 3, 4), "punch-cancel")


TEAM_ROOM = r"\[Home\] multiplayer: the .* uses room (\d+) \(create\)"
TEAM_SEARCH = r"\[Home\] multiplayer: the team searches its opponents together"


def team_pair(walk: Walk, host: int, guest: int) -> None:
    """RANDOM MATCH (TEAM): the host creates the room, the guest enters its number; both pick from the waiting page;
    the team searches once both picked."""
    for n in (host, guest):
        walk.step(n, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"),
                  f"p{n} HOME -> ONLINE")
        walk.step(n, "wait:800,down,wait:500,shoot,wait:2500", DECK.format(page="RANDOM MATCH team"),
                  f"p{n} -> RANDOM MATCH (TEAM)")
    walk.press(host, "wait:800,shoot", f"p{host} ルームを作る")
    room = walk.expect(host, TEAM_ROOM, f"p{host} team room")[1]
    walk.note(f"team room {room}")
    walk.press(guest, "wait:800,right,wait:500,shoot,wait:2500," + digits(room) + ",wait:500,shoot",
               f"p{guest} ルームに入る {room}")
    for n in (host, guest):
        walk.step(n, "wait:3000,shoot", r"\[Home\] multiplayer: the machine select from the page", f"p{n} 機体を選ぶ")
        # A team pick votes a stage too (the native team matching draws the battle's stage from the four picks).
        walk.press(n, "wait:7000,shoot,wait:3000,shoot,wait:5000,shoot,wait:3000", f"p{n} machine, burst, stage")
    for n in (host, guest):
        walk.expect(n, TEAM_SEARCH, f"p{n} team searches", timeout=60)


def team(walk: Walk) -> None:
    """Two RANDOM MATCH (TEAM) rooms (p1 + p2, p3 + p4) match each other; one battle; NEXT BATTLE -> menu."""
    team_pair(walk, 1, 2)
    team_pair(walk, 3, 4)
    walk.shot(1, "team_waiting")
    online_battle_and_menu(walk, (1, 2, 3, 4), "team", "RANDOM MATCH team")


REMATCH = r"\[Home\] multiplayer: the next opponent"
PARTNER_LEFT = r"\[Home\] multiplayer: the partner left, the team forms again in the new room"
PLAY_ENDS = r"\[Home\] multiplayer: the play ends after the battle"


def team_split(walk: Walk) -> None:
    """The split after a team battle (xDocs 09 H5, 14 S-10): p1 + p2 against p3 + p4; on NEXT BATTLE p1 takes the
    next opponent (the first card) while its partner p2 and the other team go to the menu. p1's team forms again in a
    new room (no ghost partner) and no battle starts for it; p1 stops searching and every client is back on HOME."""
    team_pair(walk, 1, 2)
    team_pair(walk, 3, 4)
    clients = (1, 2, 3, 4)
    for n in clients:
        walk.expect(n, BATTLE_HUD, f"p{n} in the team battle", timeout=150)
    for n in clients:
        walk.expect(n, NEXT_BATTLE, f"p{n} NEXT BATTLE", timeout=ONLINE_BATTLE_END)
    walk.shot(1, "team_split_next_battle")
    walk.step(1, "wait:1500,shoot:200", REMATCH, "p1 次の対戦")
    for n in (2, 3, 4):
        walk.step(n, "wait:1500,switch:200,wait:800,shoot:200", PLAY_ENDS, f"p{n} D, メニューに戻る")
    walk.expect(1, PARTNER_LEFT, "p1's team forms again without p2", timeout=60)
    walk.quiet(1, BATTLE_HUD, "p1 no battle with a ghost partner", GHOST_WATCH_SECONDS)
    walk.shot(1, "team_split_alone")
    walk.step(1, STOP_SEARCH, STOPPED, "p1 stops searching")
    walk.expect(1, DECK.format(page="RANDOM MATCH team"), "p1 back on RANDOM MATCH team")
    back_home(walk, 1, "RANDOM MATCH team")
    for n in (2, 3, 4):
        walk.expect(n, DECK.format(page="RANDOM MATCH team"), f"p{n} back on RANDOM MATCH team")
        back_home(walk, n, "RANDOM MATCH team")


def solo(walk: Walk) -> None:
    """Every single-client part in order, from HOME."""
    for part in (menus, training, triad, tutorial):
        part(walk)


def warmup_toast(walk: Walk) -> None:
    """The room's toasts over a warm-up battle (EXVS2-POC HomeWarmup + training.lm /RoomToast_mc): p1 creates a CUSTOM
    room, p2 joins, both pick, both are ready and warm up (the host too); p3 joins the room and leaves it again: both
    toasts show over p2's battle (shots). p2 and then p1 go back to the room page (START -> yes), all leave."""
    room = room_open(walk, "CUSTOM MATCH", TO_CUSTOM)
    walk.step(2, "shoot", rf"\[Home\] room entry: join room {room}", "p2 joins the listed room")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page")
    room_pick(walk, 1)
    room_pick(walk, 2)
    walk.expect(2, WARMUP_RUNS, "p2 warm-up section runs")
    walk.expect(2, WARMUP_TOASTS, "p2 binds the room's toasts to its battle HUD", timeout=60)
    walk.expect(2, BATTLE_HUD, "p2 warm-up battle HUD", timeout=90)
    walk.step(3, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), "p3 HOME -> ONLINE")
    walk.step(3, TO_CUSTOM, DECK.format(page="CUSTOM MATCH"), "p3 ONLINE -> CUSTOM MATCH")
    walk.press(3, "right,wait:500,shoot,wait:4000", "p3 room search -> room list")
    walk.step(3, "shoot", rf"\[Home\] room entry: join room {room}", "p3 joins the listed room")
    walk.expect(2, rf"\[Home\] room {room}: event join, node", "p2 hears the join")
    walk.press(2, "wait:700", "the toast slides in")
    walk.shot(2, "toast_join")
    walk.expect(3, rf"\[Home\] room {room}: the room page", "p3 on the room page")
    leave_room(walk, 3, room, "CUSTOM MATCH")
    walk.expect(2, rf"\[Home\] room {room}: event leave, node", "p2 hears the leave")
    walk.press(2, "wait:700", "the leave toast slides in")
    walk.shot(2, "toast_leave")
    walk.fps(2, 6, "warm-up battle with toasts (p2)")
    walk.press(2, "start,wait:1500", "p2 START")
    walk.step(2, "left,wait:600,shoot", r"\[Home\] warmup: the training ends \(back to the room page\)", "yes")
    walk.expect(2, rf"\[Home\] room {room}: the room page", "p2 on the room page again", timeout=60)
    # The page fades in after the warm-up: a leave pressed meanwhile opens its question too late for the walk's answer.
    walk.press(2, "wait:2500", "the room page fades in")
    leave_room(walk, 2, room, "CUSTOM MATCH")
    # The host alone is ready now: its START asks for the way back, not the CPU start.
    walk.step(1, "start,wait:1500", WARMUP_ASK_RETURN, "p1 (host) START: the way back question")
    walk.step(1, "left,wait:600,shoot", r"\[Home\] warmup: the training ends \(back to the room page\)", "p1 yes")
    walk.expect(1, rf"\[Home\] room {room}: the room page", "p1 on the room page again", timeout=60)
    walk.press(1, "wait:2500", "the room page fades in")
    leave_room(walk, 1, room, "CUSTOM MATCH")


# The mean luma below which a frame counts as black (E's ux_probe uses the same line).
BLACK_LUMA = 6.0


def mean_luma(path: Path) -> float:
    with Image.open(path) as image:
        return float(np.asarray(image.convert("L"), dtype=np.float32).mean())


def next_battle(walk: Walk) -> None:
    """NEXT BATTLE's background and its machine change (ux-review F14), the shuffle warm-up's way back: four players, one
    RANDOM MATCH (SINGLE) battle; p2..p4 go to the menu, p1 changes its machine (a frame shortly after must not be black),
    picks, warms up, START -> yes opens the waiting page with the search still running, then stops searching."""
    for n in (1, 2, 3, 4):
        shuffle_wait(walk, n)
    for n in (1, 2, 3, 4):
        walk.expect(n, BATTLE_HUD, f"p{n} in the shuffle battle", timeout=150)
    for n in (1, 2, 3, 4):
        walk.expect(n, NEXT_BATTLE, f"p{n} NEXT BATTLE", timeout=ONLINE_BATTLE_END)
    walk.press(1, "wait:2500", "NEXT BATTLE fades in")
    walk.shot(1, "next_battle_page")
    for n in (2, 3, 4):
        walk.step(n, "wait:1500,switch,wait:600,shoot", PLAY_ENDS, f"p{n} D, back to the menu")
    walk.step(1, "right,wait:600,shoot", r"\[Home\] multiplayer: machine select, then the next opponent", "p1 change machine",
              timeout=30)
    luma = mean_luma(walk.shot(1, "next_change_unit"))
    walk.note(f"p1 after the machine change: mean luma {luma:.1f}")
    if luma < BLACK_LUMA:
        raise RuntimeError(f"p1's screen is black after the machine change (mean luma {luma:.1f})")
    walk.expect(1, MACHINE_SELECT, "p1 machine select", timeout=30)
    walk.step(1, "wait:2000,shoot,wait:3000,shoot,wait:5000,shoot", WARMUP_RUNS, "p1 machine, burst, stage -> warm-up",
              timeout=90)
    walk.expect(1, BATTLE_HUD, "p1 warm-up battle", timeout=90)
    # The way back is offered once the fight runs (HomeWarmup: START is read in the fight phase only).
    walk.press(1, f"wait:{BATTLE_INPUT_DELAY_MS},start,wait:1500", "p1 START")
    walk.step(1, "left,wait:600,shoot", r"\[Home\] warmup: the training ends \(back to the room page\)", "yes")
    walk.expect(1, r"\[Home\] warmup: the training section ends \(no partner, the search goes on\)", "the search goes on",
                timeout=60)
    walk.expect(1, r"\[Home\] warmup: the training is gone, the waiting page opens", "p1 waiting page", timeout=60)
    walk.step(1, "wait:2500," + STOP_SEARCH, STOPPED, "p1 stops searching")
    for n in (1, 2, 3, 4):
        walk.expect(n, DECK.format(page="ONLINE BATTLE"), f"p{n} back on ONLINE BATTLE", timeout=60)
        back_home(walk, n, "ONLINE BATTLE")


# EXVS2-POC network errors (2026-11-30): the NETWORK TEST page in OPTION > ゲーム設定 and the checks before a join.
NET_TEST_ASKED = r"\[HomeSettings\] the game settings ask for the network test"
NET_TEST_PAGE = r"\[NetPage\] the network test page"
NET_TEST_DONE = r"\[NetTest\] done: "
NET_TEST_BACK = r"\[Home\] options: back from the network test to the game settings"
# A room number nobody made (the lab's HomeHost has no room 111111 unless a walk made it).
MISSING_ROOM = "111111"
ROOM_CHECKED_MISSING = r"\[Home\] partner room 111111 checked: answer 2 "
RM01 = r"\[NetError\] RM-01 "


def net_test(walk: Walk) -> None:
    """HOME -> OPTION -> ゲーム設定 (the first card): ネットワークテスト under the settings opens the NETWORK TEST page,
    which runs the test (adapter, game server, UDP, UPnP, NAT type, relay, build); もう一度テストする runs it again; the
    relay switch writes [home] RelayAllBattles and is switched back; D returns to the game settings, then OPTION, HOME."""
    walk.step(1, HOME_LAST + ",shoot,wait:2500", DECK.format(page="OPTION"), "HOME -> OPTION")
    walk.press(1, "wait:800,shoot,wait:2500", "OPTION -> ゲーム設定")
    walk.shot(1, "game_settings")
    # The game category: last machine, language, then ネットワークテスト.
    walk.step(1, "down,wait:500,down,wait:500,shoot", NET_TEST_ASKED, "ネットワークテスト")
    walk.expect(1, NET_TEST_PAGE, "the NETWORK TEST page")
    done = walk.expect(1, NET_TEST_DONE + r".*", "the test ends", timeout=30)
    walk.note(done[0])
    walk.press(1, "wait:1500", "the results settle")
    walk.shot(1, "network_test")
    walk.step(1, "shoot", r"\[NetTest\] the network test runs", "もう一度テストする")
    walk.expect(1, NET_TEST_DONE, "the second test ends", timeout=30)
    walk.step(1, "down,wait:500,shoot", r"\[NetPage\] \[home\] RelayAllBattles = true saved", "relay ON")
    walk.shot(1, "network_test_relay_on")
    walk.step(1, "wait:800,shoot", r"\[NetPage\] \[home\] RelayAllBattles = false saved", "relay OFF again")
    walk.step(1, "wait:800,switch,wait:2500", NET_TEST_BACK, "D -> the game settings")
    walk.shot(1, "game_settings_again")
    # A deck page that closes logs no page line: the OPTION shot shows it, the next HOME line proves the way back.
    walk.press(1, "wait:800,switch,wait:2500", "D -> OPTION")
    walk.shot(1, "option_again")
    walk.step(1, "wait:800,switch,wait:2500", DECK.format(page="HOME"), "D -> HOME")


def join_missing(walk: Walk) -> None:
    """A room number nobody made is an error at once (RM-01), never a search that waits for ever: CO-OP TRIAD ルームに入る,
    RANDOM MATCH (TEAM) ルームに入る and the co-op training's 2P ルームに入る each check the number on the game server
    first and show the error window; OK keeps the number page; back to HOME."""
    # CO-OP TRIAD (CPU BATTLE, the second card).
    walk.step(1, HOME_FIRST + ",shoot,wait:2500", DECK.format(page="CPU BATTLE"), "HOME -> CPU BATTLE")
    walk.step(1, "right,wait:600,shoot,wait:2500", DECK.format(page="CO-OP TRIAD"), "-> CO-OP TRIAD")
    walk.press(1, "right,wait:500,right,wait:500,shoot,wait:2500," + digits(MISSING_ROOM) + ",wait:400,shoot",
               "ルームに入る 111111")
    walk.expect(1, ROOM_CHECKED_MISSING, "co-op: the room is checked: none")
    walk.expect(1, RM01, "co-op: RM-01")
    walk.press(1, "wait:1500", "the window settles")
    walk.shot(1, "coop_rm01")
    walk.quiet(1, r"ENTRY_MATCHING", "co-op: no search started", 5)
    walk.press(1, "shoot,wait:1500", "OK")
    # A deck page that closes logs no page line; back_home proves the way back with the parent pages' lines.
    walk.press(1, "switch,wait:2500", "D: the number page -> CO-OP TRIAD")
    back_home(walk, 1, "CO-OP TRIAD")
    # RANDOM MATCH (TEAM) (ONLINE BATTLE, second row).
    walk.step(1, HOME_FIRST + ",right,wait:400,shoot,wait:2500", DECK.format(page="ONLINE BATTLE"), "HOME -> ONLINE")
    # ONLINE BATTLE's intro takes no key for a moment: the decide is pressed again until the page changes.
    walk.press(1, "wait:1500,down,wait:500", "down to RANDOM MATCH (TEAM)")
    walk.step_until(1, "shoot,wait:1500", DECK.format(page="RANDOM MATCH team"), "-> RANDOM MATCH (TEAM)",
                    attempts=4, each=5.0)
    walk.press(1, "wait:800,right,wait:500,shoot,wait:2500," + digits(MISSING_ROOM) + ",wait:500,shoot",
               "ルームに入る 111111")
    walk.expect(1, ROOM_CHECKED_MISSING, "team: the room is checked: none")
    walk.expect(1, RM01, "team: RM-01")
    walk.press(1, "wait:1500", "the window settles")
    walk.shot(1, "team_rm01")
    walk.press(1, "shoot,wait:1500", "OK")
    walk.press(1, "switch,wait:2500", "D: the number page -> TEAM")
    back_home(walk, 1, "RANDOM MATCH team")
    # The co-op training's second player page.
    training_entry(walk, 1, "HOME -> TRAINING")
    walk.step(1, "wait:2500," + TWO_P_BUTTON, TWO_P_PAGE, "the second player page")
    walk.step(1, "down,wait:500,shoot,wait:1500", r"\[Home\] training setting: the 2P room number page", "ルームに入る")
    walk.press(1, training_digits(MISSING_ROOM) + ",shoot", "the room number 111111")
    walk.expect(1, r"\[Home\] co-op training: room 111111 is checked before the join", "training: the check starts")
    walk.expect(1, ROOM_CHECKED_MISSING, "training: the room is checked: none")
    walk.expect(1, RM01, "training: RM-01")
    walk.press(1, "wait:2000", "the notice settles")
    walk.shot(1, "training_rm01")
    walk.quiet(1, r"ENTRY_MATCHING", "training: no search started", 5)
    walk.press(1, "shoot,wait:1500", "OK")
    walk.step(1, "wait:500," + SETTING_TO_MODE_SELECT, DECK.format(page="HOME"), "D -> はい -> HOME", timeout=30)


COOP_OPEN_PAIRED = r"\[Home\] multiplayer: partner found 1, link state \d+, linked 1"


def coop_open(walk: Walk) -> None:
    """CO-OP TRIAD パートナー急募 on two clients: both open searches meet (world 21, room 0), the page shows the open
    search's players while it waits, both are linked; both leave the pair (ルームを出る -> はい)."""
    for n in (1, 2):
        walk.step(n, HOME_FIRST + ",shoot,wait:2500", DECK.format(page="CPU BATTLE"), f"p{n} HOME -> CPU BATTLE")
        walk.step(n, "right,wait:600,shoot,wait:2500", DECK.format(page="CO-OP TRIAD"), f"p{n} -> CO-OP TRIAD")
        walk.step(n, "shoot", r"\[Home\] multiplayer: co-op Triad pair, room 0", f"p{n} パートナー急募")
    for n in (1, 2):
        walk.expect(n, r"\[Home\] multiplayer: ENTRY_MATCHING world 21, room 0,", f"p{n} open search entry", timeout=60)
    walk.shot(1, "coop_open_waiting")
    for n in (1, 2):
        walk.expect(n, COOP_OPEN_PAIRED, f"p{n} partner linked", timeout=60)
    walk.press(1, "wait:2500", "the page shows the partner")
    walk.shot(1, "coop_open_paired")
    for n in (1, 2):
        walk.step(n, LEAVE_ROOM, r"\[Home\] multiplayer: the player stopped searching", f"p{n} leaves the pair")
        walk.expect(n, DECK.format(page="CO-OP TRIAD"), f"p{n} back on CO-OP TRIAD", timeout=60)
        back_home(walk, n, "CO-OP TRIAD")


def coop_room_pair(walk: Walk) -> str:
    """p1 ルームを作る on CO-OP TRIAD, p2 ルームに入る with its number (the room check answers open, then the partner
    search); returns the room number once p2's entry went out."""
    for n in (1, 2):
        walk.step(n, HOME_FIRST + ",shoot,wait:2500", DECK.format(page="CPU BATTLE"), f"p{n} HOME -> CPU BATTLE")
        walk.step(n, "right,wait:600,shoot,wait:2500", DECK.format(page="CO-OP TRIAD"), f"p{n} -> CO-OP TRIAD")
    walk.press(1, "right,wait:600,shoot", "p1 ルームを作る")
    room = walk.expect(1, COOP_ROOM, "p1 on the pair's page")[1]
    walk.note(f"room {room}")
    walk.expect(1, rf"\[Home\] multiplayer: ENTRY_MATCHING world 21, room {room}, create_room_flag 1", "p1 room entry",
                timeout=60)
    walk.press(2, "right,wait:500,right,wait:500,shoot,wait:2500," + digits(room) + ",wait:400,shoot", "p2 ルームに入る")
    walk.expect(2, rf"\[Home\] partner room {room} checked: answer 1 ", "p2: the room is checked: open")
    walk.expect(2, rf"\[Home\] multiplayer: ENTRY_MATCHING world 21, room {room}, create_room_flag 0", "p2 room entry",
                timeout=60)
    return room


def coop_join(walk: Walk) -> None:
    """A CO-OP TRIAD room by number: the join's room check answers open, the two link; both leave the pair."""
    coop_room_pair(walk)
    for n in (1, 2):
        walk.expect(n, COOP_OPEN_PAIRED, f"p{n} partner linked", timeout=60)
    walk.shot(2, "coop_join_paired")
    for n in (1, 2):
        walk.step(n, LEAVE_ROOM, r"\[Home\] multiplayer: the player stopped searching|the partner left", f"p{n} leaves")
    for n in (1, 2):
        walk.expect(n, DECK.format(page="CO-OP TRIAD") + r"|\[Home\] multiplayer: the player stopped searching",
                    f"p{n} off the pair", timeout=60)


def coop_punch_fail(walk: Walk) -> None:
    """The partner's link cannot come up (p2 stands still from its entry on, as behind a NAT that lets nothing in): p1's
    hole punch times out and p1 gets NW-01 (the direct link failed) with its room and number kept; p1 stops searching.
    p2 is ended (lab-up again)."""
    room = coop_room_pair(walk)
    psutil.Process(walk.client(2).pid).suspend()
    walk.note("p2 suspended after its entry")
    walk.expect(1, r"\[Home\] multiplayer: hole punch starts", "p1's hole punch starts", timeout=60)
    walk.expect(1, r"\[NetError\] NW-01 ", "p1: NW-01", timeout=60)
    walk.press(1, "wait:1500", "the window settles")
    walk.shot(1, "coop_nw01")
    walk.step(1, "shoot,wait:1500", rf"\[Home\] multiplayer: the partner never linked, the team forms again in its room "
                                    rf"{room}", "OK: p1 keeps its room")
    walk.shot(1, "coop_nw01_room_kept")
    walk.kill(2, "p2 (suspended)")
    walk.step(1, "wait:1500,switch,wait:600,shoot", r"\[Home\] multiplayer: the player stopped searching", "p1 stops")
    walk.expect(1, DECK.format(page="CO-OP TRIAD"), "p1 back on CO-OP TRIAD", timeout=60)
    back_home(walk, 1, "CO-OP TRIAD")


def coop_punch_fail_guest(walk: Walk) -> None:
    """The room's maker stands still from p2's entry on: p2 (who entered the number) gets NW-01 and, after OK, leaves
    the play for CO-OP TRIAD (its search and partner went with the error). p1 is ended (lab-up again)."""
    coop_room_pair(walk)
    psutil.Process(walk.client(1).pid).suspend()
    walk.note("p1 suspended after p2's entry")
    walk.expect(2, r"\[Home\] multiplayer: hole punch starts", "p2's hole punch starts", timeout=60)
    walk.expect(2, r"\[NetError\] NW-01 ", "p2: NW-01", timeout=60)
    walk.press(2, "wait:1500", "the window settles")
    walk.shot(2, "coop_nw01_guest")
    walk.step(2, "shoot,wait:1500", r"\[Home\] multiplayer: the player stopped searching", "OK: p2 leaves the play")
    walk.expect(2, DECK.format(page="CO-OP TRIAD"), "p2 back on CO-OP TRIAD", timeout=60)
    walk.kill(1, "p1 (suspended)")
    back_home(walk, 2, "CO-OP TRIAD")


def coop_training_punch_fail(walk: Walk) -> None:
    """Co-op training: p1 makes the room, p2 enters it; p1 stands still from p2's entry on. p2's link never comes up:
    TRAINING SETTING shows NW-01 and the training goes on alone; p2 back to HOME. p1 is ended (lab-up again)."""
    for n in (1, 2):
        training_entry(walk, n, f"p{n} HOME -> TRAINING")
    walk.step(1, "wait:2500," + TWO_P_BUTTON, TWO_P_PAGE, "p1 the second player page")
    room = walk.step(1, "shoot,wait:2500", COOP_TRAINING_ROOM, "p1 ルームを作る")[1]
    walk.expect(1, rf"\[Home\] multiplayer: ENTRY_MATCHING world 21, room {room}, create_room_flag 1", "p1 room entry",
                timeout=60)
    walk.step(2, "wait:2500," + TWO_P_BUTTON, TWO_P_PAGE, "p2 the second player page")
    walk.step(2, "down,wait:500,shoot,wait:1500", r"\[Home\] training setting: the 2P room number page", "p2 ルームに入る")
    walk.press(2, training_digits(room) + ",shoot", "p2 enters the room number")
    walk.expect(2, rf"\[Home\] partner room {room} checked: answer 1 ", "p2: the room is checked: open")
    walk.expect(2, rf"\[Home\] multiplayer: ENTRY_MATCHING world 21, room {room}, create_room_flag 0", "p2 room entry",
                timeout=60)
    psutil.Process(walk.client(1).pid).suspend()
    walk.note("p1 suspended after p2's entry")
    walk.expect(2, r"\[NetError\] NW-01 ", "p2: NW-01", timeout=90)
    walk.press(2, "wait:2000", "the notice settles")
    walk.shot(2, "training_nw01")
    walk.press(2, "shoot,wait:1500", "OK")
    walk.kill(1, "p1 (suspended)")
    walk.step(2, "wait:500," + SETTING_TO_MODE_SELECT, DECK.format(page="HOME"), "p2 D -> はい -> HOME", timeout=30)


def team_join(walk: Walk) -> None:
    """RANDOM MATCH (TEAM) by number on two clients (the join's room check answers open): both pick, the team searches
    with its watchdog and its first ENTRY goes out (the pair warms up meanwhile); both clients are ended (lab-up
    again)."""
    team_pair(walk, 1, 2)
    for n in (1, 2):
        walk.expect(n, r"\[Home\] multiplayer: the watchdog follows the team's opponent search", f"p{n} search watched")
    # One member enters for the team (the other rides in its entry's groups).
    walk.expect(1, r"\[Home\] multiplayer: ENTRY_MATCHING world 12, room \d+", "the team's entry", timeout=60)
    walk.shot(1, "team_join_searching")
    for n in (1, 2):
        walk.quiet(n, r"\[NetError\]", f"p{n}: no network error while the team searches", 25)
    for n in (1, 2):
        walk.kill(n, "the walk ends")


def shuffle_watch(walk: Walk) -> None:
    """RANDOM MATCH (SINGLE) alone: the opponent search is watched, its first ENTRY (world 11) goes out, 30 s pass
    without a network error while the player warms up (the queue only waits for players); the client is ended (lab-up
    again)."""
    shuffle_wait(walk, 1)
    walk.expect(1, r"\[Home\] multiplayer: the watchdog follows the opponent search", "the search is watched")
    walk.expect(1, r"\[Home\] multiplayer: ENTRY_MATCHING world 11, room 0,", "the shuffle's entry", timeout=60)
    walk.quiet(1, r"\[NetError\]", "no network error while the shuffle waits", 30)
    walk.shot(1, "shuffle_watch_warmup")
    walk.kill(1, "the walk ends")


WALKS: dict[str, tuple[int, Callable[[Walk], None]]] = {
    "menus": (1, menus),
    "training": (1, training),
    "training-random": (1, training_random),
    "training-format": (1, training_format),
    "training-2p-cancel": (1, training_2p_cancel),
    "triad": (1, triad),
    "tutorial": (1, tutorial),
    "solo": (1, solo),
    "custom": (2, custom),
    "custom-fes": (2, custom_fes),
    "custom-burst": (2, custom_burst),
    **{name: (2, run) for name, run in RULE_WALKS.items()},
    "custom-rules": (2, custom_rules),
    "room-drop": (2, room_drop),
    "room-unknown-machine": (1, room_unknown_machine),
    "room-host-drop": (2, room_host_drop),
    "room-entry-fail": (2, room_start_fail("assignment")),
    "room-punch-fail": (2, room_start_fail("punch")),
    "room-battle-kill-rejoin": (2, room_battle_kill_rejoin),
    "warmup-toast": (3, warmup_toast),
    "lan": (2, lan),
    "coop": (2, coop),
    "coop-open": (2, coop_open),
    "coop-join": (2, coop_join),
    "coop-punch-fail": (2, coop_punch_fail),
    "coop-punch-fail-guest": (2, coop_punch_fail_guest),
    "coop-training-punch-fail": (2, coop_training_punch_fail),
    "coop-training": (2, coop_training),
    "team-join": (2, team_join),
    "shuffle-watch": (1, shuffle_watch),
    "net-test": (1, net_test),
    "join-missing": (1, join_missing),
    "shuffle": (4, shuffle),
    "search-cancel": (4, search_cancel),
    "punch-cancel": (4, punch_cancel),
    "team": (4, team),
    "team-split": (4, team_split),
    "next-battle": (4, next_battle),
}


def run(name: str, numbers: list[int] | None) -> list[str]:
    if name not in WALKS:
        raise ValueError(f"no walk {name!r}: {', '.join(sorted(WALKS))}")
    needed, body = WALKS[name]
    clients = numbers or list(range(1, needed + 1))
    if len(clients) != needed:
        raise ValueError(f"walk {name} needs {needed} clients, got {clients}")
    walk = Walk.on(name, clients)
    try:
        body(walk)
        walk.note(f"walk {name}: passed")
    except (RuntimeError, TimeoutError, LookupError) as error:
        walk.note(f"walk {name}: FAILED: {error}")
        for n in clients:
            if psutil.pid_exists(walk.client(n).pid):
                walk.shot(n, "failed")
        raise
    finally:
        walk.note(f"report {walk.save()}")
    return walk.report
