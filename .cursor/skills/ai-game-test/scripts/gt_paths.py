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

ARTIFACTS = REPO_ROOT / "tmp" / "ai-game-test"
SHOTS = ARTIFACTS / "shots"
BACKUPS = ARTIFACTS / "backup"
CONFIG_SNAPSHOT = ARTIFACTS / "config.ini.original"
