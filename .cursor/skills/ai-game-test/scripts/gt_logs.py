"""The game's run log and fault log: finding the current run, following it, crash reports."""
from __future__ import annotations

import math
import re
import time
from collections.abc import Callable
from pathlib import Path

import psutil

from gt_paths import FAULT_LOG, GAME_ROOT, IDA_IMAGE_BASE, LAB_BIN, LAB_ROOT, LOG_PATTERN

# One line per interesting event of a run; `--grep` adds more.
EVENT_LINE = re.compile(r"ProjectileHook\].*(fill:|constructed|no |fail|refused|differs|goes live|is live)"
                        r"|CrashReport\] access|\[error\]")
EVENT_NOISE = re.compile(r"WrappedDevice|WSASocket")
CRASH_LINE = re.compile(r"\[CrashReport\] (.+?), faulting rva=(0x[0-9A-Fa-f]+) \| callers: (.+)$")
# std::_Xout_of_range and friends: the engine's own checks. bad_alloc is thrown and caught on every
# Training Setting page, so it says nothing about a crash.
ENGINE_FAILURE = re.compile(r"\[CrashReport\] (std::_X\S+?\(.*?\)) called from rva=(0x[0-9A-Fa-f]+)")
CPP_THROW = re.compile(r"\[CrashReport\] C\+\+ throw (\S+) -- (.+?) \| game-module callers: (.+)$")
# Registers (rax..r9) sit between rsp and the callers since 2026-11-21.
FAULT_LINE = re.compile(r"code=0xC0000005 rva=(0x[0-9A-Fa-f]+) (.+?) rsp=.*? callers: (.+)$")
RVA = re.compile(r"0x[0-9A-Fa-f]+")
MAX_CALLERS = 8
# The log is written through a buffer: its time stamps are exact, but in a quiet menu a line can
# reach the file half a minute late. Boot and battle load log so much that they flush at once, so
# these two marks are safe to wait for; the screens in between are not synchronised on the log.
MACHINE_SELECT_MARK = "[MachineSelectRing] versus opened"
PLAYER_PLACED = re.compile(r"\[TrainingBattleRules\] player placed \(record \d+ with machine (\d+)")
UNIT_TASK = re.compile(r"\[gizmo\]\[discovery\] slot=(\d+) class=(\S+) task=(0x[0-9A-Fa-f]+)")
POLL_SECONDS = 0.25
# EXVS2-debug-YYYYMMDD-HHMMSS-<pid>.log (logs from before the process id was added end at the time).
LOG_PID = re.compile(r"-debug-\d{8}-\d{6}-(\d+)\.log$")
LOG_STAMP = re.compile(r"-debug-(\d{8}-\d{6})-\d+\.log$")
# EXVS2-POC InstanceGuard: "[Instance] folder e:\obhk0.3_v27\lab\p1, serial ..., bind ...", within the boot lines.
LAB_INSTANCE_MARK = f"[Instance] folder {str(LAB_ROOT.resolve()).lower()}\\".encode()
LAB_MARK_WINDOW = 256 * 1024


def log_pid(path: Path) -> int | None:
    """The hook DLL ends a log name with its process id (older logs have none)."""
    match = LOG_PID.search(path.name)
    return int(match.group(1)) if match else None


def is_lab_log(path: Path) -> bool:
    """A lab client logs its instance folder (lower case) at boot, right after the socket setup."""
    with path.open("rb") as handle:
        return LAB_INSTANCE_MARK in handle.read(LAB_MARK_WINDOW)


def newest_log() -> Path:
    """The current run's log of the user's client. Names carry the start time; the mtime of an open file lags on
    Windows. Lab client logs (gt_lab) are left out."""
    for path in sorted(GAME_ROOT.glob(LOG_PATTERN), key=lambda path: path.name, reverse=True):
        if not is_lab_log(path):
            return path
    raise LookupError(f"no {LOG_PATTERN} of the user's client in {GAME_ROOT}")


def log_started(path: Path) -> int:
    """The start of a run (epoch seconds) from its log name, written by the DLL in local time."""
    match = LOG_STAMP.search(path.name)
    if match is None:
        raise ValueError(f"{path.name} carries no start time")
    return int(time.mktime(time.strptime(match.group(1), "%Y%m%d-%H%M%S")))


def log_for_pid(pid: int) -> Path | None:
    """The run log of one client process, or None before the DLL created it."""
    # A lab client started from LAB_BIN writes its log next to that executable.
    folders = [GAME_ROOT] + ([LAB_BIN] if LAB_BIN else [])
    matches = [path for folder in folders for path in folder.glob(f"EXVS2-debug-*-{pid}.log") if log_pid(path) == pid]
    # Windows reuses process ids: a live process owns only the logs started after it was (2026-11-21, a new client
    # took an old run's log as its own and was pressed before its DLL loaded). A gone process cannot be told from an
    # older one of the same id; more than one match is refused below.
    try:
        created = math.floor(psutil.Process(pid).create_time())
    except psutil.NoSuchProcess:
        created = None
    if created is not None:
        matches = [path for path in matches if log_started(path) >= created]
    if len(matches) > 1:
        raise LookupError(f"{len(matches)} logs end with process id {pid}")
    return matches[0] if matches else None


def read_text(path: Path, start: int = 0) -> str:
    with path.open("rb") as handle:
        handle.seek(start)
        return handle.read().decode("utf-8", "replace")


class LogCursor:
    """Reads what a run log gained since the cursor was made."""

    def __init__(self) -> None:
        self.path = newest_log()
        self.position = self.path.stat().st_size

    def new_lines(self) -> list[str]:
        text = read_text(self.path, self.position)
        self.position += len(text.encode("utf-8", "replace"))
        return text.splitlines()


def events(lines: list[str], grep: str | None = None, width: int = 220) -> list[str]:
    extra = re.compile(grep) if grep else None
    picked = [line for line in lines
              if (EVENT_LINE.search(line) and not EVENT_NOISE.search(line)) or (extra and extra.search(line))]
    return [line[:width] for line in picked]


def wait_for_line(pattern: str, path_after: float, timeout: float, tick: Callable[[], None]) -> tuple[Path, str]:
    """Wait for a line in a log newer than `path_after` (a time.time() stamp); `tick` runs every poll."""
    return wait_for_first((pattern,), path_after, timeout, tick)


def wait_for_first(patterns: tuple[str, ...], path_after: float, timeout: float,
                   tick: Callable[[], None]) -> tuple[Path, str]:
    """The first line holding any of `patterns` in a log newer than `path_after`; `tick` runs every poll."""
    def current() -> Path | None:
        log = newest_log()
        return log if log.stat().st_ctime >= path_after else None

    return wait_in(current, patterns, timeout, tick)


def wait_in(source: Callable[[], Path | None], patterns: tuple[str, ...], timeout: float,
            tick: Callable[[], None]) -> tuple[Path, str]:
    """The first line holding any of `patterns` in the log `source` names (None: not there yet)."""
    deadline = time.time() + timeout
    while time.time() < deadline:
        tick()
        log = source()
        if log is not None:
            for line in read_text(log).splitlines():
                if any(pattern in line for pattern in patterns):
                    return log, line
        time.sleep(POLL_SECONDS)
    wanted = " or ".join(f"'{pattern}'" for pattern in patterns)
    raise TimeoutError(f"{wanted} did not appear in {timeout:.0f} s: take a `shot` (21-01 means no server or LM)")


def wait_for_regex(cursor: LogCursor, pattern: re.Pattern[str], timeout: float) -> re.Match[str]:
    deadline = time.time() + timeout
    while time.time() < deadline:
        for line in cursor.new_lines():
            if match := pattern.search(line):
                return match
        time.sleep(POLL_SECONDS)
    raise TimeoutError(f"{pattern.pattern} did not appear in {timeout:.0f} s: take a `shot`")


def ida_address(rva: str) -> str:
    return f"{IDA_IMAGE_BASE + int(rva, 16):#x}"


def explain_crash(rva: str, what: str, callers: str) -> str:
    chain = [ida_address(item) for item in RVA.findall(callers)[:MAX_CALLERS]]
    return f"{what}: at {ida_address(rva)}, called from " + " <- ".join(chain)


def run_crashes() -> list[str]:
    """Access violations of the current run, oldest first, as IDA addresses."""
    found = []
    for line in read_text(newest_log()).splitlines():
        stamp = line[:17]
        if match := CRASH_LINE.search(line):
            found.append(f"{stamp} {explain_crash(match[2], match[1], match[3])}")
        elif match := ENGINE_FAILURE.search(line):
            found.append(f"{stamp} {match[1]} at {ida_address(match[2])}")
        elif (match := CPP_THROW.search(line)) and "bad_alloc" not in match[1]:
            chain = [ida_address(item) for item in RVA.findall(match[3])[:MAX_CALLERS]]
            found.append(f"{stamp} C++ throw {match[2]}: " + " <- ".join(chain))
    return found


def fault_log(last: int) -> list[str]:
    """The newest access violations of the cumulative fault log."""
    if not FAULT_LOG.exists():
        return []
    lines = FAULT_LOG.read_text(encoding="utf-8", errors="replace").splitlines()
    picked = [FAULT_LINE.search(line) for line in lines]
    return [explain_crash(m[1], m[2], m[3]) for m in picked if m][-last:]


def in_battle() -> bool:
    return PLAYER_PLACED.search(read_text(newest_log())) is not None


def unit_tasks() -> dict[int, tuple[str, int]]:
    """Battle slot -> (class, task address) of the newest battle in the current run."""
    out: dict[int, tuple[str, int]] = {}
    for match in UNIT_TASK.finditer(read_text(newest_log())):
        out[int(match[1])] = (match[2], int(match[3], 16))
    return out
