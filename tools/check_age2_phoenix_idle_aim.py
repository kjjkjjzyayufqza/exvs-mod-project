"""Phoenix idle look-at structure. A PASS here is not an in-game lock.

2026-10-24 author test of the wep_head00-on-ATAMA mount: it did nothing
(registry N3). The watched neck is skinned to KUBI, parent of ATAMA.


Reads the shipped AGE-2 unit script, body_px / body_normal joints and meshes,
and the restored phoenix clip backup. Exits 1 when the aim parent is missing
or when KUBI / ATAMA / MUNE2 Rotate payloads differ from that backup.
"""

from __future__ import annotations

import hashlib
import json
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
UNIT = Path(r"E:\XB\mod\040msc\033gndage_002gnage2_001\2.c")
CHAR_MODELS = Path(r"E:\XB\mod\002chara\033gndage_002gnage2_001\models")
MOTION = Path(r"E:\XB\mod\003motion\001hito_033gndage_002gnage2_001\0\0")
BACKUP = ROOT / "tmp" / "exvs2-json" / "age2-shoulder-neck" / "backup" / "motion"
EXVS2_JSON = ROOT / "src-tauri" / "target" / "debug" / "exvs2_json.exe"
DUMP_ROT = ROOT / "src-tauri" / "target" / "debug" / "examples" / "nuanmb_dump_rot_hdr.exe"
HEAD_SHELL = "0x998168c8"
ATAMA_NAME = "ATAMA"
CHILD_NAME = "ATH_HEAD"
NECK = ("KUBI", "ATAMA", "MUNE2")
IDLE_CLIP = "phoenix_kamae_sht_air_fr.nuanmb"


def fail(errors: list[str], message: str) -> None:
    errors.append(message)


def read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return path.read_text(encoding="utf-8-sig")


def function_body(source: str, name: str) -> str:
    marker = f"void {name}("
    start = source.find(marker)
    if start < 0:
        raise RuntimeError(f"missing function {name}")
    brace = source.find("{", start)
    depth = 0
    for index in range(brace, len(source)):
        char = source[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return source[brace : index + 1]
    raise RuntimeError(f"unclosed function {name}")


def inspect(path: Path, kind: str) -> dict:
    if not EXVS2_JSON.is_file():
        raise RuntimeError(f"missing inspector {EXVS2_JSON}")
    raw = subprocess.check_output(
        [str(EXVS2_JSON), "inspect", str(path), "--type", kind, "--summary"],
        text=True,
        encoding="utf-8",
    )
    return json.loads(raw)["data"]


def jnt_hash_by_name(body: str) -> dict[str, int]:
    folder = CHAR_MODELS / f"033gndage_002gnage2_001_{body}"
    skel = inspect(folder / f"033gndage_002gnage2_001_{body}__maya__.nusktb", "nusktb")
    names = skel["boneNames"]
    table = (folder / f"033gndage_002gnage2_001_{body}.jnttbl").read_bytes()
    if table[:4] != b"JNTT":
        raise RuntimeError(f"{body} jnttbl magic is not JNTT")
    found: dict[str, int] = {}
    for offset in range(16, len(table), 8):
        hash_id, bone_index = struct.unpack_from("<II", table, offset)
        if bone_index >= len(names):
            continue
        found[names[bone_index]] = hash_id
    return found


def bone_weight(body: str, bone_name: str) -> int:
    folder = CHAR_MODELS / f"033gndage_002gnage2_001_{body}"
    mesh = inspect(folder / f"033gndage_002gnage2_001_{body}__maya__.numshb", "numshb")
    total = 0
    for obj in mesh["objects"]:
        for influence in obj.get("boneInfluences") or []:
            if influence["boneName"] == bone_name:
                total += int(influence["weightCount"])
    return total


def head_shell_verts() -> int:
    folder = CHAR_MODELS / "033gndage_002gnage2_001_wep_head00"
    mesh = inspect(folder / "033gndage_002gnage2_001_wep_head00__maya__.numshb", "numshb")
    return sum(int(obj["vertexCount"]) for obj in mesh["objects"])


def form4_head_mounts(body: str) -> list[str]:
    mounts: list[str] = []
    for line in body.splitlines():
        stripped = line.strip()
        if "sys_4b(0x2,0x998168c8,0xe," in stripped.replace(" ", "").lower():
            mounts.append(stripped)
    return mounts


def rotate_headers(path: Path) -> dict[str, str]:
    if not DUMP_ROT.is_file():
        raise RuntimeError(f"missing rotate dump {DUMP_ROT}")
    raw = subprocess.check_output([str(DUMP_ROT), str(path)], text=True, encoding="utf-8")
    found: dict[str, str] = {}
    for line in raw.splitlines():
        name = line.split(" ", 1)[0]
        if name in NECK:
            found[name] = line
    return found


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    digest.update(path.read_bytes())
    return digest.hexdigest().upper()


def check() -> list[str]:
    errors: list[str] = []
    lines: list[str] = []
    source = read_text(UNIT)
    normal = jnt_hash_by_name("body_normal")
    px = jnt_hash_by_name("body_px")
    if ATAMA_NAME not in normal or ATAMA_NAME not in px:
        fail(errors, "ATAMA missing from a joint table")
        return errors
    normal_hash = normal[ATAMA_NAME]
    px_hash = px[ATAMA_NAME]
    lines.append(f"shared ATAMA jnttbl boneHash 0x{normal_hash:X}")
    if normal_hash != px_hash:
        fail(errors, f"body_px ATAMA hash 0x{px_hash:X} != body_normal 0x{normal_hash:X}")
    if normal_hash != 0xE:
        fail(errors, f"ATAMA boneHash 0x{normal_hash:X} is not the form-0 look-at id 0xE")

    atama_weights = bone_weight("body_px", ATAMA_NAME)
    child_weights = bone_weight("body_px", CHILD_NAME)
    shell_verts = head_shell_verts()
    lines.append(
        f"body_px skinned weights ATAMA={atama_weights} {CHILD_NAME}={child_weights}"
    )
    lines.append(f"visible head shell wep_head00 vertices={shell_verts}")
    if shell_verts <= 0:
        fail(errors, "wep_head00 has no vertices")

    entry = function_body(source, "special_shot_transform_phoenix_mode")
    form_at = entry.find("global143 = 0x4;")
    if form_at < 0:
        fail(errors, "phoenix entry does not set global143 = 0x4")
        after = ""
    else:
        after = entry[form_at:]
    if "func_891(0x1)" not in after:
        fail(errors, "phoenix entry does not call func_891(0x1) after form 4")
    if "func_104(0, 0, 0)" not in after or "func_107(0, 0, 0)" not in after:
        fail(errors, "phoenix entry lost func_104(0, 0, 0) or func_107(0, 0, 0)")
    else:
        lines.append("phoenix entry still calls func_104(0, 0, 0) and func_107(0, 0, 0)")

    for name in ("func_892", "func_896"):
        body = function_body(source, name)
        mounts = form4_head_mounts(body)
        if len(mounts) != 1:
            fail(errors, f"{name} form-4 ATAMA head mounts={len(mounts)}")
        else:
            lines.append(f"{name} parents wep_head00 to ATAMA boneHash 0x{px_hash:X}")
        if "0x64, 0x64, 0x64, 0)" not in body:
            fail(errors, f"{name} does not keep the head shell at 100 percent scale")
        if "0x1, 0x1, 0x1, 0)" in body:
            fail(errors, f"{name} scales the idle head shell to 1 percent")

    if atama_weights == 0 and child_weights == 0:
        lines.append(
            "visible head is wep_head00; ATAMA influences it as the parent of that shell"
        )
    else:
        lines.append("visible head is skinned to ATAMA or its child")

    idle_funcs = ("func_45", "func_48", "func_50", "phoenix_start_hover_vernier")
    for name in idle_funcs:
        body = function_body(source, name).lower()
        if "sys_47(0x10, global20, 0xe" in body or "sys_47(0x10, global20, 0xe," in body:
            fail(errors, f"{name} writes a rotation onto ATAMA")
        if "0x998168c8, 0x1, 0x1, 0x1, 0x1" in body:
            fail(errors, f"{name} shrinks the head shell")
    lines.append(
        "form-4 idle does not disable ATAMA look-at relative to form 0: "
        "no rotation write and no zero-scale on boneHash 0xE"
    )

    profile = function_body(source, "func_1208")
    if "if (global143 == 0 || global143 == 0x4)" in profile:
        fail(errors, "func_1208 still forces form 4 onto the mode-1 global152 value")
    if "if (global143 == 0)" not in profile or "global152 = 0x1;" not in profile:
        fail(errors, "mode 1 no longer sets global152 = 1")
    else:
        lines.append("mode 1 global143 == 0 still sets global152 = 1")

    backup_idle = BACKUP / IDLE_CLIP
    live_idle = MOTION / IDLE_CLIP
    if not backup_idle.is_file() or not live_idle.is_file():
        fail(errors, "idle clip or its backup is missing")
    else:
        live_headers = rotate_headers(live_idle)
        backup_headers = rotate_headers(backup_idle)
        for bone in NECK:
            if bone not in live_headers or bone not in backup_headers:
                fail(errors, f"{bone} Rotate header missing")
                continue
            if live_headers[bone] != backup_headers[bone]:
                fail(errors, f"{bone} Rotate header changed: {live_headers[bone]}")
            else:
                lines.append(f"{bone} Rotate header matches backup")
        live_hash = sha256(live_idle)
        backup_hash = sha256(backup_idle)
        lines.append(f"idle clip SHA-256 {live_hash}")
        if live_hash != backup_hash:
            fail(errors, "idle clip bytes differ from the restored backup")
        else:
            lines.append("KUBI ATAMA MUNE2 Rotate payloads identical to backup")

    phoenix_files = sorted(MOTION.glob("phoenix_*.nuanmb"))
    if not phoenix_files:
        fail(errors, "no phoenix clips in the motion folder")
    for path in phoenix_files:
        backup = BACKUP / path.name
        if not backup.is_file():
            fail(errors, f"backup missing for {path.name}")
        elif sha256(path) != sha256(backup):
            fail(errors, f"{path.name} differs from the restored backup")
    if phoenix_files and not any(error.startswith("phoenix_") or "differs" in error for error in errors):
        lines.append(f"phoenix clips checked against backup: {len(phoenix_files)}")

    print("\n".join(lines))
    return errors


def main() -> int:
    try:
        errors = check()
    except (OSError, RuntimeError, json.JSONDecodeError, subprocess.CalledProcessError) as exc:
        print(f"FAIL {exc}")
        return 1
    if errors:
        print("FAIL")
        for error in errors:
            print(error)
        return 1
    print("PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
