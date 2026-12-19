"""Game process access: memory reads and the hook DLL's remote input buffer.

Input never needs window focus: the DLL exports GetRemoteInputBuffer, the tool writes the pressed
buttons into that buffer and the DLL feeds them to the game once per frame.
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import re
import struct
import time
from pathlib import Path

import pefile
import psutil

from gt_logs import log_for_pid, read_text
from gt_paths import GAME_EXE, HOOK_DLL, LAB_ROOT

INPUT_MAGIC = 0x45585653
INPUT_SIZE = 64
INPUT_FIELDS = {"up": 4, "down": 5, "left": 6, "right": 7, "a": 8, "b": 9, "c": 10, "d": 11,
                "start": 12, "coin": 13, "card": 14, "test": 15, "service": 16, "kill": 17,
                # Test commands of the hook DLL (Input.h RemoteInputBuffer::homeTest): `lose` ends the running CPU
                # course / Triad stage as a counted loss (game/home/HomeCourse.h kTestLoseStage = 1).
                "lose": 18}
KEY_ALIASES = {"shoot": "a", "melee": "b", "jump": "c", "switch": "d"}
DEFAULT_HOLD_MS = 100
DEFAULT_GAP_MS = 40
# Key scripts and settle times are timed for the game's 60 fps. Its frames follow its presents, which Windows throttles
# while the display is idle-off (2026-12-11: 7.8 fps; 100 ms holds fell between frames and menus read a fraction of the
# presses), so holds, waits and settles stretch by 60 / the last frame rate the hook DLL's CPU governor logged
# ([graphics] LogStats = true, every LogIntervalMs). They never shrink.
GAME_FPS = 60.0
GOVERNOR_FPS = re.compile(r"\[CpuGovernor\] ([0-9.]+) fps over")
GOVERNOR_TAIL_BYTES = 1 << 16
LEA_RAX_RIP = b"\x48\x8D\x05"
JMP_REL32 = 0xE9
PROCESS_ACCESS = 0x0010 | 0x0020 | 0x0008 | 0x0400
LIST_MODULES_ALL = 0x03

kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)
kernel32.OpenProcess.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
kernel32.OpenProcess.restype = wt.HANDLE
kernel32.ReadProcessMemory.argtypes = [wt.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
                                       ctypes.POINTER(ctypes.c_size_t)]
kernel32.ReadProcessMemory.restype = wt.BOOL
kernel32.WriteProcessMemory.argtypes = [wt.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
                                        ctypes.POINTER(ctypes.c_size_t)]
kernel32.WriteProcessMemory.restype = wt.BOOL
psapi.EnumProcessModulesEx.argtypes = [wt.HANDLE, ctypes.POINTER(wt.HMODULE), wt.DWORD,
                                       ctypes.POINTER(wt.DWORD), wt.DWORD]
psapi.EnumProcessModulesEx.restype = wt.BOOL
psapi.GetModuleBaseNameW.argtypes = [wt.HANDLE, wt.HMODULE, wt.LPWSTR, wt.DWORD]
psapi.GetModuleBaseNameW.restype = wt.DWORD


def is_lab_client(cmdline: list[str] | None) -> bool:
    """A lab client runs the game exe with an instance folder under lab/ as its only argument."""
    if not cmdline or len(cmdline) != 2:
        return False
    try:
        return Path(cmdline[1]).resolve().is_relative_to(LAB_ROOT.resolve())
    except OSError:
        return False


def lab_client_pids() -> dict[int, Path]:
    """Running lab clients: pid -> instance folder."""
    clients = {}
    for process in psutil.process_iter(["name", "cmdline"]):
        if (process.info["name"] or "").lower() == GAME_EXE.lower() and is_lab_client(process.info["cmdline"]):
            clients[process.pid] = Path(process.info["cmdline"][1]).resolve()
    return clients


def find_pid(exe: str = GAME_EXE) -> int | None:
    """The user's client (or the LM): lab clients run the same exe and are never picked here."""
    for process in psutil.process_iter(["name", "cmdline"]):
        if (process.info["name"] or "").lower() == exe.lower() and not is_lab_client(process.info["cmdline"]):
            return process.pid
    return None


class GameMemory:
    """Read and write access to the running game process."""

    def __init__(self, pid: int) -> None:
        self.pid = pid
        self.handle = kernel32.OpenProcess(PROCESS_ACCESS, False, pid)
        if not self.handle:
            raise OSError(f"OpenProcess({pid}) failed: {ctypes.get_last_error()}")

    def read(self, address: int, size: int) -> bytes | None:
        buffer = ctypes.create_string_buffer(size)
        done = ctypes.c_size_t()
        if not kernel32.ReadProcessMemory(self.handle, address, buffer, size, ctypes.byref(done)):
            return None
        return buffer.raw[:done.value]

    def write(self, address: int, data: bytes) -> None:
        done = ctypes.c_size_t()
        if not kernel32.WriteProcessMemory(self.handle, address, data, len(data), ctypes.byref(done)):
            raise OSError(f"WriteProcessMemory({address:#x}) failed: {ctypes.get_last_error()}")

    def module_base(self, name: str) -> int:
        modules = (wt.HMODULE * 2048)()
        needed = wt.DWORD()
        if not psapi.EnumProcessModulesEx(self.handle, modules, ctypes.sizeof(modules), ctypes.byref(needed),
                                          LIST_MODULES_ALL):
            raise OSError(f"EnumProcessModulesEx failed: {ctypes.get_last_error()}")
        for index in range(needed.value // ctypes.sizeof(wt.HMODULE)):
            text = ctypes.create_unicode_buffer(260)
            if psapi.GetModuleBaseNameW(self.handle, modules[index], text, 260) and text.value.lower() == name.lower():
                return modules[index]
        raise LookupError(f"{name} is not loaded in process {self.pid}")


def export_global_rva(dll: Path, export: bytes) -> int:
    """RVA of the global an exported getter returns (`lea rax, [rip + disp]`).

    A debug build exports an incremental-link thunk (jmp rel32) and the body starts with the Just My
    Code prologue, so the thunk is followed and the LEA is searched further in.
    """
    pe = pefile.PE(str(dll), fast_load=True)
    try:
        pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_EXPORT"]])
        rva = next((s.address for s in pe.DIRECTORY_ENTRY_EXPORT.symbols if s.name == export), None)
        if rva is None:
            raise LookupError(f"{dll.name} has no export {export.decode()}: deploy a build with remote input")
        head = pe.get_data(rva, 5)
        if head[0] == JMP_REL32:
            rva += 5 + struct.unpack_from("<i", head, 1)[0]
        code = pe.get_data(rva, 96)
        offset = code.find(LEA_RAX_RIP)
        if offset < 0:
            raise LookupError(f"{export.decode()} in {dll.name} has no lea rax, [rip + disp]")
        return rva + offset + 7 + struct.unpack_from("<i", code, offset + 3)[0]
    finally:
        pe.close()


def frame_scale(pid: int) -> float:
    """60 / the client's last logged frame rate, at least 1."""
    log = log_for_pid(pid)
    if log is None:
        raise LookupError(f"client {pid} has no run log yet: wait for its boot")
    tail = read_text(log, max(0, log.stat().st_size - GOVERNOR_TAIL_BYTES))
    rates = GOVERNOR_FPS.findall(tail)
    if not rates:
        raise LookupError(f"{log.name} has no [CpuGovernor] fps line in its last {GOVERNOR_TAIL_BYTES} bytes: "
                          "set [graphics] LogStats = true in config.ini")
    fps = float(rates[-1])
    if fps <= 0:
        raise RuntimeError(f"{log.name}: the client presented no frame over the last governor interval")
    return max(1.0, GAME_FPS / fps)


class RemoteInput:
    """Presses buttons through the hook DLL's input buffer."""

    def __init__(self, memory: GameMemory) -> None:
        self.memory = memory
        path = Path(psutil.Process(memory.pid).exe()).parent / HOOK_DLL
        self.address = memory.module_base(HOOK_DLL) + export_global_rva(path, b"GetRemoteInputBuffer")

    def hold(self, keys: list[str]) -> None:
        buffer = bytearray(INPUT_SIZE)
        struct.pack_into("<I", buffer, 0, INPUT_MAGIC)
        for key in keys:
            buffer[INPUT_FIELDS[key]] = 1
        self.memory.write(self.address, bytes(buffer))

    def release(self) -> None:
        self.memory.write(self.address, bytes(INPUT_SIZE))

    def play(self, script: str, hold_ms: int = DEFAULT_HOLD_MS, gap_ms: int = DEFAULT_GAP_MS) -> None:
        scale = frame_scale(self.memory.pid)
        for step in parse_script(script, hold_ms):
            if step.keys:
                self.hold(step.keys)
                time.sleep(step.milliseconds * scale / 1000)
                self.release()
                time.sleep(gap_ms * scale / 1000)
            else:
                time.sleep(step.milliseconds * scale / 1000)

    def settle(self, seconds: float) -> None:
        """Wait `seconds` of 60 fps game time."""
        time.sleep(seconds * frame_scale(self.memory.pid))


class Step:
    def __init__(self, keys: list[str], milliseconds: int) -> None:
        self.keys, self.milliseconds = keys, milliseconds


def parse_script(script: str, hold_ms: int) -> list[Step]:
    """`a+b` presses together, `,` separates steps, `key:300` holds 300 ms, `wait:500` waits."""
    steps = []
    for token in (part.strip() for part in script.split(",") if part.strip()):
        keys_text, _, milliseconds = token.partition(":")
        if keys_text == "wait":
            steps.append(Step([], int(milliseconds)))
            continue
        keys = [KEY_ALIASES.get(key, key) for key in keys_text.split("+")]
        unknown = [key for key in keys if key not in INPUT_FIELDS]
        if unknown:
            raise ValueError(f"unknown keys {unknown}; known: {sorted(INPUT_FIELDS)} and {sorted(KEY_ALIASES)}")
        steps.append(Step(keys, int(milliseconds) if milliseconds else hold_ms))
    return steps


def connect() -> GameMemory:
    pid = find_pid()
    if pid is None:
        raise SystemExit("game is not running: run `gametest.py up` first")
    return GameMemory(pid)
