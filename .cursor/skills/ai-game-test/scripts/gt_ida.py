"""Bring up IDA for crash triage: the MCP broker, the OB database, the plugin connection.

The IDA plugin registers with a broker on port 13337. An editor that hosts the MCP server normally
starts it; a terminal agent's stdio MCP server only talks to it, so it has to be started here. The
plugin retries once when IDA opens; Ctrl+Alt+M in IDA makes it connect again.
"""
from __future__ import annotations

import socket
import subprocess
import sys
import time

import psutil
import win32api
import win32con
import win32gui

from gt_paths import ARTIFACTS, IDA_BROKER_PORT, IDA_DATABASE, IDA_EXE
from gt_remote import find_pid
from gt_window import process_windows

DETACHED = subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP
BROKER_SETTLE_SECONDS = 4.0
OPEN_TIMEOUT = 120.0
RECONNECT_SETTLE_SECONDS = 3.0
CONFIRM_TITLE = "Please confirm"
MAIN_TITLE_PREFIX = "IDA -"


def broker_up() -> bool:
    with socket.socket() as probe:
        probe.settimeout(0.5)
        return probe.connect_ex(("127.0.0.1", IDA_BROKER_PORT)) == 0


def start_broker() -> str:
    if broker_up():
        return "broker already running"
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    log = (ARTIFACTS / "ida_broker.log").open("ab")
    subprocess.Popen([sys.executable, "-m", "ida_pro_mcp.server", "--broker", "--port", str(IDA_BROKER_PORT)],
                     stdout=log, stderr=log, creationflags=DETACHED)
    time.sleep(BROKER_SETTLE_SECONDS)
    if not broker_up():
        raise RuntimeError(f"the broker did not open port {IDA_BROKER_PORT}: read {log.name}")
    return "broker started"


def ida_windows() -> dict[str, int]:
    pids = {p.pid for p in psutil.process_iter(["name"]) if (p.info["name"] or "").lower() == "ida.exe"}
    return {win32gui.GetWindowText(hwnd): hwnd for hwnd in process_windows(pids)}


def wait_for_main_window() -> str:
    deadline = time.time() + OPEN_TIMEOUT
    while time.time() < deadline:
        titles = ida_windows()
        if CONFIRM_TITLE in titles:
            return ("IDA asks about an unpacked database because a previous IDA was killed: choose "
                    "`Proceed with unpacked base` in its dialog, then run `ida` again")
        if any(title.startswith(MAIN_TITLE_PREFIX) for title in titles):
            return ""
        time.sleep(1.0)
    raise TimeoutError(f"IDA has no main window after {OPEN_TIMEOUT:.0f} s")


def press_reconnect() -> None:
    """Ctrl+Alt+M in the IDA window. The Alt tap lets a background process take the foreground."""
    hwnd = next(hwnd for title, hwnd in ida_windows().items() if title.startswith(MAIN_TITLE_PREFIX))
    win32api.keybd_event(win32con.VK_MENU, 0, 0, 0)
    win32gui.SetForegroundWindow(hwnd)
    win32api.keybd_event(win32con.VK_MENU, 0, win32con.KEYEVENTF_KEYUP, 0)
    time.sleep(0.4)
    chord = (win32con.VK_CONTROL, win32con.VK_MENU, ord("M"))
    for key in chord:
        win32api.keybd_event(key, 0, 0, 0)
        time.sleep(0.03)
    for key in reversed(chord):
        win32api.keybd_event(key, 0, win32con.KEYEVENTF_KEYUP, 0)
        time.sleep(0.03)


def bring_up() -> list[str]:
    report = [start_broker()]
    if find_pid("ida.exe") is None:
        subprocess.Popen([str(IDA_EXE), str(IDA_DATABASE)], creationflags=DETACHED)
        report.append(f"IDA opening {IDA_DATABASE.name}")
    problem = wait_for_main_window()
    if problem:
        return report + [problem]
    press_reconnect()
    time.sleep(RECONNECT_SETTLE_SECONDS)
    return report + ["reconnect sent: mcp instance_list must now show the database"]
