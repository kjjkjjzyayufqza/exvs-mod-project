"""Verify grouped CLI entry points without launching games or writing game assets."""

from __future__ import annotations

import ast
import ctypes
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
DEBUG = ROOT / "src-tauri/target/debug"
RETIRED = {
    "fhm2d_extract", "fhm2d_extract_folder", "fhm2d_named_tree", "gvs_voice_port",
    "mbon_stage_port", "gen_hkt_from_import", "gen_hkt_variants", "gen_simple_hkt",
    "hkt_compress_compare", "hkt_xml_to_obj", "debug_hkt_to_obj", "perf_preview_hkt",
    "stage_texture_roundtrip_check", "unit_model_repack_roundtrip",
}
GROUPS = {
    "fhm2d_tool": ["extract", "folder", "tree"],
    "gvs_tool": ["voice-port"],
    "mbon_tool": ["stage-port"],
    "hkt_tool": ["from-import", "variants", "simple", "compress-compare", "xml-to-obj", "to-obj"],
    "asset_check": ["hkt-preview", "stage-textures", "unit-model"],
}


def invoke(tool: str, *args: str, success: bool = True) -> subprocess.CompletedProcess:
    result = subprocess.run([str(DEBUG / (tool + ".exe")), *args], cwd=ROOT,
                            capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20)
    assert (result.returncode == 0) == success, (tool, args, result.returncode, result.stdout, result.stderr)
    return result


def check_icons(tools: list[str]) -> int:
    if os.name != "nt":
        return 0
    from ctypes import wintypes as w
    config = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    icon = ROOT / "src-tauri" / next(path for path in config["bundle"]["icon"] if path.endswith(".ico"))
    raw = icon.read_bytes()
    images = []
    for index in range(struct.unpack_from("<H", raw, 4)[0]):
        entry = struct.unpack_from("<BBBBHHII", raw, 6 + index * 16)
        images.append((entry[:4] + entry[5:6], raw[entry[7]:entry[7] + entry[6]]))
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.LoadLibraryExW.argtypes = [w.LPCWSTR, w.HANDLE, w.DWORD]
    kernel.LoadLibraryExW.restype = w.HMODULE
    kernel.FindResourceW.argtypes = [w.HMODULE, ctypes.c_void_p, ctypes.c_void_p]
    kernel.FindResourceW.restype = w.HRSRC
    kernel.SizeofResource.argtypes = [w.HMODULE, w.HRSRC]
    kernel.SizeofResource.restype = w.DWORD
    kernel.LoadResource.argtypes = [w.HMODULE, w.HRSRC]
    kernel.LoadResource.restype = w.HGLOBAL
    kernel.LockResource.argtypes = [w.HGLOBAL]
    kernel.LockResource.restype = ctypes.c_void_p
    kernel.FreeLibrary.argtypes = [w.HMODULE]

    def resource(module, identity: int, kind: int) -> bytes:
        item = kernel.FindResourceW(module, ctypes.c_void_p(identity), ctypes.c_void_p(kind))
        assert item, (identity, kind, ctypes.get_last_error())
        loaded = kernel.LoadResource(module, item)
        return ctypes.string_at(kernel.LockResource(loaded), kernel.SizeofResource(module, item))

    for tool in tools:
        module = kernel.LoadLibraryExW(str(DEBUG / (tool + ".exe")), None, 0x22)
        assert module, (tool, ctypes.get_last_error())
        try:
            group = resource(module, 32512, 14)
            amount = struct.unpack_from("<H", group, 4)[0]
            assert amount == len(images), tool
            for index in range(amount):
                entry = struct.unpack_from("<BBBBHHIH", group, 6 + index * 14)
                assert (entry[:4] + entry[5:6], resource(module, entry[7], 3)) in images, tool
        finally:
            kernel.FreeLibrary(module)
    return len(tools)


def main() -> None:
    manifest = tomllib.loads((ROOT / "src-tauri/Cargo.toml").read_text(encoding="utf-8-sig"))
    targets = {item["name"]: item for item in manifest["bin"] if item["name"] != "app"}
    assert not RETIRED.intersection(targets), sorted(RETIRED.intersection(targets))
    assert len(targets) == 11, sorted(targets)
    for name in targets:
        assert (DEBUG / (name + ".exe")).is_file(), name
    for name in GROUPS:
        assert not targets[name].get("required-features"), name
    for package in ("gvs", "mbon"):
        child = tomllib.loads((ROOT / f"src-tauri/crates/{package}/Cargo.toml").read_text(encoding="utf-8"))
        assert not child.get("bin") and child["package"]["autobins"] is False

    help_checks = 0
    for tool, commands in GROUPS.items():
        top = invoke(tool, "--help").stdout
        assert "kjjkjjzyayufqza" in top, tool
        assert invoke(tool).stdout, tool
        invoke(tool, "__invalid_group_command__", success=False)
        for command in commands:
            assert command in top, (tool, command, top)
            help_text = invoke(tool, command, "--help").stdout
            assert tool in help_text and command in help_text, (tool, command, help_text)
            assert "kjjkjjzyayufqza" in help_text, (tool, command)
            assert command in invoke(tool, "help", command).stdout, (tool, command)
            help_checks += 1
    for tool in ("gvs_tool", "mbon_tool"):
        credits = json.loads(invoke(tool, "credits").stdout)
        assert credits["tool"] == tool and credits["provenance"] and credits["result"]
    modern_help = invoke("fhm2d_tool", "extract", "--help").stdout
    assert "--type" in modern_help and "--layout" in modern_help
    invoke("fhm2d_tool", "extract", "missing.fhm2d", success=False)
    invoke("fhm2d_tool", "folder", "missing.fhm2d", success=False)
    invoke("fhm2d_tool", "tree", "missing.fhm2d", success=False)
    invoke("gvs_tool", "voice-port", "plan", success=False)
    invoke("mbon_tool", "stage-port", "port", success=False)
    for command in GROUPS["hkt_tool"]:
        invoke("hkt_tool", command, success=False)
    for command in GROUPS["asset_check"]:
        invoke("asset_check", command, success=False)

    scratch = ROOT / "tmp/cli-consolidation"
    scratch.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="smoke-", dir=scratch)).resolve()
    assert work.parent == scratch.resolve()
    marker = work / "keep.txt"
    marker.write_bytes(b"existing-user-data")
    for command in ("stage-textures", "unit-model"):
        result = invoke("asset_check", command, str(marker), str(work), success=False)
        assert "already exists" in result.stderr, (command, result.stdout, result.stderr)
        assert marker.read_bytes() == b"existing-user-data"
        assert sorted(path.name for path in work.iterdir()) == ["keep.txt"]

    command = ["rg", "--files", "--hidden", "--no-ignore", "-g", "*.md", "-g", "*.mdc"]
    for excluded in (".git", ".worktrees", "node_modules", "target", "external", ".reference",
                     ".codegraph", "tmp", "work", "dist", "exvs2_easy_blender_tools"):
        command += ["-g", "!**/" + excluded + "/**"]
    markdown = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout.splitlines()
    old = "(?:" + "|".join(sorted(RETIRED)) + ")"
    pattern = re.compile(r"(?<![\w])" + old + r"\.exe\b|--bin\s+" + old + r"\b")
    for name in markdown:
        try:
            text = (ROOT / name).read_text(encoding="utf-8-sig")
        except UnicodeError:
            continue
        assert not pattern.search(text), (name, pattern.search(text).group())
    caller_receipt = scratch / "python-caller-updates.json"
    callers = json.loads(caller_receipt.read_text(encoding="utf-8")) if caller_receipt.exists() else []
    for caller in callers:
        ast.parse((ROOT / caller["path"]).read_text(encoding="utf-8"))
    icons = check_icons(list(GROUPS))
    receipt = {"status": "PASS", "cliCount": len(targets), "groupCount": len(GROUPS),
               "subcommandHelpChecks": help_checks, "markdownFilesChecked": len(markdown),
               "pythonCallersChecked": len(callers), "iconsChecked": icons,
               "existingWorkDirectoryPreserved": True, "receiptDirectory": str(work)}
    (work / "receipt.json").write_text(json.dumps(receipt, indent=2), encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
