"""Screen capture of the game window.

Background capture uses Windows.Graphics.Capture: it works behind other windows and raises nothing.
Foreground capture reads the desktop with the window raised (it is what a person would see). The
game presents through a flip-model swap chain, so PrintWindow only returns a black image.
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import threading
import time
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path

import win32con
import win32gui
import win32process
from PIL import Image, ImageGrab
from windows_capture import WindowsCapture

ctypes.windll.shcore.SetProcessDpiAwareness(2)

MIN_CLIENT_WIDTH = 640
RAISE_SETTLE_SECONDS = 0.2
FRAME_TIMEOUT_SECONDS = 3.0
NO_MOVE_FLAGS = win32con.SWP_NOMOVE | win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE
CONTACT_COLUMNS = 3
DWMWA_EXTENDED_FRAME_BOUNDS = 9

GrabFrame = Callable[[], Image.Image]


def process_windows(pids: set[int]) -> list[int]:
    found: list[int] = []

    def visit(hwnd: int, _: object) -> bool:
        if win32gui.IsWindowVisible(hwnd) and win32process.GetWindowThreadProcessId(hwnd)[1] in pids:
            found.append(hwnd)
        return True

    win32gui.EnumWindows(visit, None)
    return found


def game_window(pid: int) -> int:
    for hwnd in process_windows({pid}):
        if win32gui.GetClientRect(hwnd)[2] >= MIN_CLIENT_WIDTH and "Console" not in win32gui.GetClassName(hwnd):
            return hwnd
    raise LookupError(f"process {pid} has no game window yet")


def client_box(hwnd: int) -> tuple[int, int, int, int]:
    left, top, right, bottom = win32gui.GetClientRect(hwnd)
    x0, y0 = win32gui.ClientToScreen(hwnd, (left, top))
    x1, y1 = win32gui.ClientToScreen(hwnd, (right, bottom))
    return x0, y0, x1, y1


def window_bounds(hwnd: int) -> tuple[int, int, int, int]:
    """The rectangle Windows.Graphics.Capture delivers: the window without its drop shadow."""
    rect = wt.RECT()
    ctypes.windll.dwmapi.DwmGetWindowAttribute(wt.HWND(hwnd), DWMWA_EXTENDED_FRAME_BOUNDS,
                                               ctypes.byref(rect), ctypes.sizeof(rect))
    return rect.left, rect.top, rect.right, rect.bottom


class BackgroundFeed:
    """Frames of one window through Windows.Graphics.Capture, cropped to its client area."""

    def __init__(self, hwnd: int) -> None:
        client, bounds = client_box(hwnd), window_bounds(hwnd)
        self.crop = (client[0] - bounds[0], client[1] - bounds[1], client[2] - bounds[0], client[3] - bounds[1])
        self.wanted, self.ready = threading.Event(), threading.Event()
        self.image: Image.Image | None = None
        capture = WindowsCapture(cursor_capture=False, draw_border=False, window_hwnd=hwnd)

        @capture.event
        def on_frame_arrived(frame: object, _: object) -> None:
            if self.wanted.is_set():
                pixels = frame.frame_buffer
                self.image = Image.frombuffer("RGB", (frame.width, frame.height), pixels.tobytes(),
                                              "raw", "BGRX", 0, 1).crop(self.crop)
                self.wanted.clear()
                self.ready.set()

        @capture.event
        def on_closed() -> None:
            self.ready.set()

        self.control = capture.start_free_threaded()

    def grab(self) -> Image.Image:
        self.ready.clear()
        self.wanted.set()
        if not self.ready.wait(FRAME_TIMEOUT_SECONDS) or self.image is None:
            raise TimeoutError("no frame from the game window: is it minimized?")
        return self.image

    def close(self) -> None:
        self.control.stop()


@contextmanager
def raised(hwnd: int) -> Iterator[None]:
    win32gui.SetWindowPos(hwnd, win32con.HWND_TOPMOST, 0, 0, 0, 0, NO_MOVE_FLAGS)
    time.sleep(RAISE_SETTLE_SECONDS)
    try:
        yield
    finally:
        if win32gui.IsWindow(hwnd):
            win32gui.SetWindowPos(hwnd, win32con.HWND_NOTOPMOST, 0, 0, 0, 0, NO_MOVE_FLAGS)


@contextmanager
def frame_source(hwnd: int, background: bool) -> Iterator[GrabFrame]:
    """A frame grabber for one capture session; open it before pressing keys."""
    if background:
        feed = BackgroundFeed(hwnd)
        try:
            feed.grab()
            yield feed.grab
        finally:
            feed.close()
        return
    box = client_box(hwnd)
    with raised(hwnd):
        yield lambda: ImageGrab.grab(bbox=box, all_screens=True).convert("RGB")


def grab_burst(grab: GrabFrame, frames: int, gap_ms: int) -> list[Image.Image]:
    shots = []
    for _ in range(frames):
        started = time.perf_counter()
        shots.append(grab())
        time.sleep(max(0.0, gap_ms / 1000 - (time.perf_counter() - started)))
    return shots


def save_sheet(shots: list[Image.Image], path: Path, tile_width: int) -> tuple[int, int]:
    """One tile per frame, left to right, top to bottom."""
    height = tile_width * shots[0].height // shots[0].width
    columns = min(CONTACT_COLUMNS, len(shots))
    rows = (len(shots) + columns - 1) // columns
    sheet = Image.new("RGB", (columns * tile_width, rows * height))
    for index, shot in enumerate(shots):
        tile = shot.resize((tile_width, height), Image.BILINEAR)
        sheet.paste(tile, ((index % columns) * tile_width, (index // columns) * height))
    path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(path, quality=72)
    return sheet.size
