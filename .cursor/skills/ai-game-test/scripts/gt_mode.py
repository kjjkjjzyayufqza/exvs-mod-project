"""Foreground and background operation of the test session.

Background (the default) leaves the user's desktop alone: the game window stays behind their
windows and never holds focus, frames come from Windows.Graphics.Capture, input goes through the
remote buffer. The game only reads the physical keyboard while its window has focus (button input
and every debug hotkey are gated on that), so the user's typing cannot reach an unfocused game.

Foreground gives the agent the window: it is raised and focused, frames come from the desktop, and
`hotkey` can press physical keys, the only way to reach the debug hotkeys (pause, slow motion, free
camera, UI hide). The mode can be switched at any time; a running game keeps running.
"""
from __future__ import annotations

import time

import pywintypes
import win32api
import win32con
import win32gui
import win32process

from gt_paths import ARTIFACTS
from gt_window import process_windows

BACKGROUND = "background"
FOREGROUND = "foreground"
MODE_FILE = ARTIFACTS / "mode.txt"
USER_WINDOW_FILE = ARTIFACTS / "user_window.txt"
FOCUS_SETTLE_SECONDS = 0.3
NO_MOVE_FLAGS = win32con.SWP_NOMOVE | win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE
# Debug hotkeys of the test config; the [debug] section of config.ini can rebind them.
HOTKEYS = {"pause": ord("T"), "slow": ord("Y"), "freecam": ord("F"), "hideui": ord("M")}


def current_mode() -> str:
    return MODE_FILE.read_text(encoding="utf-8").strip() if MODE_FILE.exists() else BACKGROUND


def store_mode(mode: str) -> None:
    if mode not in (BACKGROUND, FOREGROUND):
        raise ValueError(f"mode must be {BACKGROUND} or {FOREGROUND}, not {mode}")
    MODE_FILE.parent.mkdir(parents=True, exist_ok=True)
    MODE_FILE.write_text(mode, encoding="utf-8")


def take_foreground(hwnd: int) -> None:
    """SetForegroundWindow from a background process, which Windows allows only to the input queue
    of the current foreground thread: attach to it for the call."""
    current = win32gui.GetForegroundWindow()
    foreground_thread = win32process.GetWindowThreadProcessId(current)[0] if current else 0
    this_thread = win32api.GetCurrentThreadId()
    attached = bool(foreground_thread) and foreground_thread != this_thread
    if attached:
        win32process.AttachThreadInput(this_thread, foreground_thread, True)
    try:
        win32gui.BringWindowToTop(hwnd)
        win32gui.SetForegroundWindow(hwnd)
    finally:
        if attached:
            win32process.AttachThreadInput(this_thread, foreground_thread, False)
    time.sleep(FOCUS_SETTLE_SECONDS)


def send_behind(hwnds: list[int]) -> None:
    for hwnd in hwnds:
        win32gui.SetWindowPos(hwnd, win32con.HWND_BOTTOM, 0, 0, 0, 0, NO_MOVE_FLAGS)


def bring_front(hwnd: int) -> None:
    win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
    win32gui.SetWindowPos(hwnd, win32con.HWND_TOP, 0, 0, 0, 0, win32con.SWP_NOMOVE | win32con.SWP_NOSIZE)
    take_foreground(hwnd)


class FocusGuard:
    """Keeps game windows behind the user's while the game boots: they take focus when they open."""

    def __init__(self) -> None:
        self.user_window = win32gui.GetForegroundWindow()
        self.active = current_mode() == BACKGROUND

    def tick(self, pids: set[int]) -> None:
        if not self.active:
            return
        foreground = win32gui.GetForegroundWindow()
        if not foreground:
            return
        if win32process.GetWindowThreadProcessId(foreground)[1] not in pids:
            self.user_window = foreground
            return
        send_behind(process_windows(pids))
        if win32gui.IsWindow(self.user_window):
            try:
                take_foreground(self.user_window)
            except pywintypes.error:
                return  # Windows refused this time; the next tick tries again.


def enter_foreground(hwnd: int) -> None:
    """Give the agent the game window and remember where the user was."""
    store_mode(FOREGROUND)
    USER_WINDOW_FILE.write_text(str(win32gui.GetForegroundWindow()), encoding="utf-8")
    bring_front(hwnd)


def enter_background(game_windows: list[int]) -> None:
    """Put the game behind everything and hand focus back to the user's window."""
    store_mode(BACKGROUND)
    send_behind(game_windows)
    if USER_WINDOW_FILE.exists():
        user_window = int(USER_WINDOW_FILE.read_text(encoding="utf-8"))
        USER_WINDOW_FILE.unlink()
        if win32gui.IsWindow(user_window):
            take_foreground(user_window)


def press_hotkey(hwnd: int, name: str) -> None:
    if current_mode() != FOREGROUND:
        raise RuntimeError("hotkeys are physical keys: run `gametest.py mode foreground` first")
    if name not in HOTKEYS:
        raise KeyError(f"unknown hotkey {name}; known: {sorted(HOTKEYS)}")
    bring_front(hwnd)
    win32api.keybd_event(HOTKEYS[name], 0, 0, 0)
    time.sleep(0.08)
    win32api.keybd_event(HOTKEYS[name], 0, win32con.KEYEVENTF_KEYUP, 0)
