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

# Local multi-client lab (gt_lab.py): instance folders lab/p1..p4 and the local HomeHost server folder lab/homehost
# (the room service of the Home UI V1 clients). `lab-server start|run` and the game folder's "HomeHost (lab server)"
# shortcut first copy a newer HOMEHOST_BUILD into it; the folder's Configurations and database stay.
LAB_ROOT = GAME_ROOT / "lab"
# EXVS2_LAB_HOMEHOST: another HomeHost folder for the lab (same port: one at a time).
HOMEHOST_DIR = Path(os.environ.get("EXVS2_LAB_HOMEHOST", str(LAB_ROOT / "homehost")))
# The newest HomeHost: EXVS2-POC build-server-over.bat publishes Server-Over (HomeHost v2 since 2026-11-25) here.
HOMEHOST_BUILD = Path(os.environ.get("EXVS2_HOMEHOST_BUILD", r"E:\research\EXVS2-POC\Server-Over\bin\Publish"))
# EXVS2_LAB_BIN: a folder with hard links of the game executable and its DLLs plus another hook DLL build, so lab
# clients run a new build while the user's own client keeps the installed bngrw.dll open (working directory stays
# GAME_ROOT; Windows loads DLLs from the executable's folder first).
LAB_BIN = Path(os.environ["EXVS2_LAB_BIN"]) if os.environ.get("EXVS2_LAB_BIN") else None

ARTIFACTS = REPO_ROOT / "tmp" / "ai-game-test"
SHOTS = ARTIFACTS / "shots"
BACKUPS = ARTIFACTS / "backup"
# One copy of the user's own config.ini and home_state.ini, taken before this tool first changes either and never
# replaced (user rule 2026-11-25: tests edit config.ini directly and leave it, the old file is backed up once).
USER_CONFIG_BACKUP = BACKUPS / "user-config"
