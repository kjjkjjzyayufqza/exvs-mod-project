"""Fixed locations of the test install and of the tool's own artifacts."""
from __future__ import annotations

import os
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[4]
GAME_ROOT = Path(os.environ.get("EXVS2_GAME_ROOT", r"E:\OBHK0.3_v27"))
MOD_FOLDER = GAME_ROOT / "data" / "x64" / "mod"
DATA_FOLDER = GAME_ROOT / "data" / "x64"
PLUGIN_FILE = GAME_ROOT / "plugins" / "exvs2_projectiles.dll"
CONFIG_FILE = GAME_ROOT / "config.ini"
# Game-written state beside config.ini (EXVS2-POC HomeLastUnit, since 2026-11-21): [home] LastUnit.
STATE_FILE = GAME_ROOT / "home_state.ini"
FAULT_LOG = GAME_ROOT / "EXVS2-fault.log"
LOG_PATTERN = "EXVS2-debug-*.log"
HOOK_DLL = "bngrw.dll"

GAME_EXE = "vsac27_Release.exe"
LM_EXE = "vsac27_Release_LM.exe"
CLIENT_LAUNCHER = "Run_oboost_CLIENT_mode_v4.exe"
LM_LAUNCHER = "Run_oboost_LM_mode_v4.exe"

# The exe's image base in IDA: crash reports print RVAs, IDA shows base + RVA.
IDA_IMAGE_BASE = 0x140000000
IDA_EXE = Path(os.environ.get("IDA_EXE", r"C:\Program Files\IDA Professional 9.1\ida.exe"))
IDA_DATABASE = GAME_ROOT / "vsac27_Release.exe.i64"
IDA_BROKER_PORT = 13337

# Local multi-client lab (gt_lab.py): instance folders lab/p1..p4 and the local HomeHost server build lab/homehost-v2
# (the room service of the Home UI V1 clients; the older lab/homehost build answers their room requests with HTTP 405).
LAB_ROOT = GAME_ROOT / "lab"
# EXVS2_LAB_HOMEHOST: another HomeHost build for the lab (same port: one at a time).
HOMEHOST_DIR = Path(os.environ.get("EXVS2_LAB_HOMEHOST", str(LAB_ROOT / "homehost-v2")))
# EXVS2_LAB_BIN: a folder with hard links of the game executable and its DLLs plus another hook DLL build, so lab
# clients run a new build while the user's own client keeps the installed bngrw.dll open (working directory stays
# GAME_ROOT; Windows loads DLLs from the executable's folder first).
LAB_BIN = Path(os.environ["EXVS2_LAB_BIN"]) if os.environ.get("EXVS2_LAB_BIN") else None

ARTIFACTS = REPO_ROOT / "tmp" / "ai-game-test"
SHOTS = ARTIFACTS / "shots"
BACKUPS = ARTIFACTS / "backup"
CONFIG_SNAPSHOT = ARTIFACTS / "config.ini.original"
# The state file as it was (or the marker that there was none) when config.ini was snapshotted.
STATE_SNAPSHOT = ARTIFACTS / "home_state.ini.original"
STATE_ABSENT = ARTIFACTS / "home_state.ini.absent"
