"""Bring up IDA for crash triage: the MCP broker, the OB database, the plugin connection.

The IDA plugin registers with a broker on port 13337. Match the configured OB database path in
the broker or the process arguments; other projects' IDA processes do not satisfy this check.
Open the GUI minimized without activation and wait for its plugin connection. Reconnection
after a plugin failure is manual; this helper never focuses IDA or sends desktop hotkeys.
"""
from __future__ import annotations

import json
import os
import socket
import subprocess
import sys
import time
import urllib.request

import psutil
import win32con
import win32gui

from gt_paths import ARTIFACTS, IDA_BROKER_PORT, IDA_DATABASE, IDA_EXE
from gt_window import process_windows

DETACHED = subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP
BROKER_SETTLE_SECONDS = 4.0
OPEN_TIMEOUT = 45.0
CONFIRM_TITLE = "Please confirm"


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


def canonical_path(value: str) -> str:
    return os.path.normcase(os.path.abspath(os.path.normpath(value)))


def database_pid() -> int | None:
    target = canonical_path(str(IDA_DATABASE))
    for process in psutil.process_iter(["name", "cmdline"]):
        try:
            if (process.info["name"] or "").lower() != "ida.exe":
                continue
            if any(canonical_path(arg) == target for arg in (process.info["cmdline"] or [])[1:]):
                return process.pid
        except (psutil.NoSuchProcess, psutil.AccessDenied, OSError):
            continue
    return None


def database_instance() -> str | None:
    payload = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "instance_list", "arguments": {}}}
    request = urllib.request.Request(
        f"http://127.0.0.1:{IDA_BROKER_PORT}/mcp", json.dumps(payload).encode("utf-8"),
        {"Content-Type": "application/json", "Accept": "application/json"})
    with urllib.request.urlopen(request, timeout=3) as response:
        body = json.load(response)
    if "error" in body or body.get("result", {}).get("isError"):
        raise RuntimeError(f"IDA broker instance_list failed: {body}")
    result = body["result"]
    data = result.get("structuredContent")
    if data is None:
        data = json.loads(result["content"][0]["text"])
    instances = data["result"] if isinstance(data, dict) else data
    if not isinstance(instances, list):
        raise RuntimeError("IDA broker instance_list returned a non-list")
    target = canonical_path(str(IDA_DATABASE))
    matches = [item for item in instances
               if item.get("idb_path") and canonical_path(item["idb_path"]) == target]
    if len(matches) > 1:
        raise RuntimeError("more than one IDA instance has the OB database open")
    return matches[0]["instance_id"] if matches else None


def wait_for_database(pid: int) -> str:
    deadline = time.time() + OPEN_TIMEOUT
    while time.time() < deadline:
        instance = database_instance()
        if instance:
            return f"OB database connected: {instance}"
        if not psutil.pid_exists(pid):
            raise RuntimeError(f"OB IDA process {pid} exited before connecting")
        titles = {win32gui.GetWindowText(hwnd) for hwnd in process_windows({pid})}
        if CONFIRM_TITLE in titles:
            return ("IDA asks about an unpacked database because a previous IDA was killed: choose "
                    "`Proceed with unpacked base` in its dialog, then run `ida` again")
        time.sleep(1.0)
    raise TimeoutError(f"OB IDA did not connect after {OPEN_TIMEOUT:.0f} s; reconnect its MCP plugin manually")


def bring_up() -> list[str]:
    report = [start_broker()]
    instance = database_instance()
    if instance:
        return report + [f"OB database already connected: {instance}"]
    pid = database_pid()
    if pid is None:
        startup = subprocess.STARTUPINFO()
        startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        startup.wShowWindow = win32con.SW_SHOWMINNOACTIVE
        pid = subprocess.Popen([str(IDA_EXE), str(IDA_DATABASE)], creationflags=DETACHED,
                               startupinfo=startup).pid
        report.append(f"IDA opening {IDA_DATABASE.name}")
    else:
        report.append(f"OB IDA already running: {pid}")
    return report + [wait_for_database(pid)]
