# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Prepare and build the local PS4 MBON NPC player-input mod."""
from __future__ import annotations

import argparse
import concurrent.futures
import importlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "tools"
GAME = Path(r"E:\shadps4\PKG\CUSA15006")
WORK = Path(r"E:\XB\mbon_mod")
RECORD = WORK / "player_moves"
BACKUP = RECORD / "backup"
MBON = ROOT / "src-tauri/target/debug/mbon_tool.exe"
NOTES = ROOT / "local-note/mbon-npc-boss-moves"
CACHE = ROOT / "local-note/mbon-unit-port/mbon-msc"


def member(package: Path, index: int) -> Path:
    legacy = package / "0000.fhm" / f"{index:03}.bin"
    return legacy if legacy.exists() else package / f"{index:03}.bin"


def is_package(package: Path) -> bool:
    return ((package.parent / (package.name + "_structure.json")).exists()
            or (package / "mbon_package.json").exists())


def units() -> list[dict]:
    result = []
    for line in (NOTES / "INDEX.md").read_text(encoding="utf-8").splitlines():
        if not re.match(r"\| `\d{5}`", line):
            continue
        cols = [x.strip().strip("`") for x in line.split("|")[1:-1]]
        result.append(dict(uid=int(cols[0]), kind=cols[1], name=cols[2], slug=cols[3],
                           cpm_hash=cols[4], msc_hash=cols[5]))
    if len(result) != 146 or len({r["uid"] for r in result}) != 146:
        raise ValueError("Expected the existing 146-unit inventory")
    return result


def run(command: list, log: Path | None = None, cwd: Path = ROOT) -> str:
    proc = subprocess.run([str(x) for x in command], cwd=cwd, capture_output=True,
                          text=True, encoding="utf-8", errors="replace")
    output = proc.stdout + proc.stderr
    if log:
        log.parent.mkdir(parents=True, exist_ok=True)
        log.write_text(output, encoding="utf-8")
    if proc.returncode:
        raise RuntimeError(f"Command failed ({proc.returncode}): {command}\n{output[-4000:]}")
    return output


def archive(hash_: str) -> Path:
    return GAME / "archives" / hash_[:2] / (hash_ + ".bin")


def backup_mod(hash_: str) -> None:
    marker = BACKUP / "mod" / hash_[:2] / (hash_ + ".json")
    if marker.exists():
        return
    marker.parent.mkdir(parents=True, exist_ok=True)
    target = GAME / "mod" / hash_[:2] / (hash_ + ".bin")
    existed = target.exists()
    if existed:
        shutil.copy2(target, marker.with_suffix(".bin"))
    marker.write_text(json.dumps({"target": str(target), "existed": existed}), encoding="utf-8")


def repack(package: Path, hash_: str) -> None:
    backup_mod(hash_)
    run([MBON, "repack", package, "--mod-root", GAME / "mod"],
        RECORD / "logs" / f"repack-{package.parent.name}-{package.name}.log")


def convert_be(data: bytes) -> bytes:
    if data[:12] != bytes.fromhex("B2ACBCBA013290E616AF210A"):
        return data
    out = bytearray(data)
    out[:16] = bytes.fromhex("B2ACBCBAE69032010A21AF1600000000")
    fields = struct.unpack_from(">8I", data, 0x10)
    struct.pack_into("<8I", out, 0x10, *fields)
    offsets = (fields[0] + 0x3F) & ~15
    struct.pack_into(f"<{fields[2]}I", out, offsets,
                     *struct.unpack_from(f">{fields[2]}I", data, offsets))
    return bytes(out)


def prepare_one(unit: dict) -> dict:
    for category, key in (("041cpm", "cpm_hash"), ("040msc", "msc_hash")):
        package = WORK / category / unit["slug"]
        if not is_package(package):
            current = GAME / "mod" / unit[key][:2] / (unit[key] + ".bin")
            run([MBON, "extract", current if current.exists() else archive(unit[key]), package])
    package = WORK / "040msc" / unit["slug"]
    script = member(package, 1)
    original = script.read_bytes()
    converted = convert_be(original)
    stock_dir = BACKUP / str(unit["uid"])
    stock_dir.mkdir(parents=True, exist_ok=True)
    if not (stock_dir / "001.bin").exists():
        (stock_dir / "001.bin").write_bytes(original)
    if converted != original:
        script.write_bytes(converted)
        repack(package, unit["msc_hash"])
    source = CACHE / str(unit["uid"]) / f"c03_{unit['msc_hash']}.c"
    log = source.with_suffix(".mscdec.log")
    if not (package / "0.c").exists():
        if source.exists():
            shutil.copy2(source, package / "0.c")
            if log.exists():
                shutil.copy2(log, package / "0.mscdec.log")
        else:
            run([sys.executable, TOOLS / "mscdec.py", script, "-o", package / "0.c"],
                RECORD / "logs" / f"decompile-{unit['uid']}.log", cwd=package)
            if (package / "decompiler.log").exists():
                shutil.copy2(package / "decompiler.log", package / "0.mscdec.log")
    if not (stock_dir / "0.c").exists():
        shutil.copy2(package / "0.c", stock_dir / "0.c")
    table = member(WORK / "041cpm" / unit["slug"], 10)
    if not (stock_dir / "010.bin").exists():
        shutil.copy2(table, stock_dir / "010.bin")
    return {"uid": unit["uid"], "be_converted": converted != original}


def prepare() -> None:
    RECORD.mkdir(parents=True, exist_ok=True)
    rows = units()
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(prepare_one, rows))
    print(f"Prepared {len(rows)} MSC/CPM pairs; converted {sum(x['be_converted'] for x in results)} BE scripts.", flush=True)
    by_id = {u["uid"]: u for u in rows}
    for uid, donor in ((80034, 80033), (80035, 80033), (80121, 80111)):
        package = WORK / "041cpm" / by_id[uid]["slug"]
        voice = bytearray(member(WORK / "041cpm" / by_id[donor]["slug"], 5).read_bytes())
        struct.pack_into(">I", voice, 4, uid)
        member(package, 5).write_bytes(voice)
        ammo = bytearray(member(package, 8).read_bytes())
        if uid in (80034, 80035) and len(ammo) == 304:
            if struct.unpack_from(">I", ammo, 4)[0] != 0x9AEBA80A:
                raise ValueError(f"Unexpected legacy ammo layout: {uid}")
            struct.pack_into(">I", ammo, 4, 0x67F019CE)
            ammo.extend(bytes(16))
            member(package, 8).write_bytes(ammo)
        repack(package, by_id[uid]["cpm_hash"])
    import mbon_roster_mod as roster
    list_packages = (("012list/character_list", "DFD38C70"),
                     ("012list/zako_list", "C5E73FE8"),
                     ("012list/boss_list", "367CF942"),
                     ("012list/series_list", "B7367090"),
                     ("010localizedtext/system", "1212B83E"))
    if not (RECORD / "roster-prepared.json").exists():
        for rel, hash_ in list_packages:
            package = WORK / rel
            if package.exists():
                shutil.copytree(package, BACKUP / "workspace" / rel, dirs_exist_ok=True)
            run([MBON, "init", GAME, WORK, hash_, "--overwrite"])
        ws = roster.Workspace(WORK)
        added, omitted = roster.plan(GAME, ws)
        if len(added) != 146 or omitted:
            raise ValueError(f"Roster expected 146 additions; got {len(added)}, omitted={omitted}")
        roster.build(ws, added)
        for rel, hash_ in list_packages:
            repack(WORK / rel, hash_)
        (RECORD / "roster-prepared.json").write_text(json.dumps({"added": len(added), "omitted": omitted}), encoding="utf-8")
    (RECORD / "prepared.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    print("Prepared 146 selectable units, including the three legacy-data repairs.", flush=True)


def apply(group: str) -> None:
    import msc_ai_header
    from mbon_msc_refs import symbolize_function_refs
    rows = units()
    results = []
    scripts = []
    for unit in rows:
        uid = unit["uid"]
        stock = BACKUP / str(uid)
        source = (stock / "0.c").read_text(encoding="utf-8")
        table = (stock / "010.bin").read_bytes()
        kind = "warship" if uid // 1000 == 60 else ("b4ac" if len(table) > 68 else "script")
        if group != "all" and kind != group:
            continue
        module = importlib.import_module("mbon_hidden_moves_" + kind)
        result = module.patch_unit(uid, source, table)
        changed_source = result.pop("source")
        changed_table = result.pop("action_table")
        if changed_source != source:
            original_binary = convert_be((stock / "001.bin").read_bytes())
            changed_source, references = symbolize_function_refs(changed_source, original_binary, source)
            unresolved = [entry for entry in references if entry["kind"] != "reference"]
            if unresolved:
                raise ValueError(f"Unresolved MBON callback references for {uid}: {unresolved[:4]}")
            result["symbolized_callbacks"] = len(references)
        result.update(unit)
        result.update(group=kind, source_changed=changed_source != source,
                      table_changed=changed_table != table, runtime="untested")
        if changed_source != source:
            source_path = WORK / "040msc" / unit["slug"] / "0.c"
            source_path.write_text(msc_ai_header.stamp(changed_source), encoding="utf-8", newline="\n")
            scripts.append(source_path)
        if changed_table != table:
            member(WORK / "041cpm" / unit["slug"], 10).write_bytes(changed_table)
        results.append(result)
    if scripts:
        for gate in ("check_msc_ai_blocks.py", "check_msc_opaque_func_ptrs.py"):
            run([sys.executable, TOOLS / gate, *scripts], RECORD / "logs" / f"{group}-{gate}.log")
        print(f"Source guards passed for {len(scripts)} changed MSC files.", flush=True)

    def build_one(result: dict) -> dict:
        uid = result["uid"]
        if result["source_changed"]:
            package = WORK / "040msc" / result["slug"]
            built = RECORD / "build" / str(uid) / "001.bin"
            built.parent.mkdir(parents=True, exist_ok=True)
            run([sys.executable, TOOLS / "msclang.py", package / "0.c", "-o", built, "-i"],
                RECORD / "logs" / f"compile-{uid}.log", cwd=built.parent)
            blob = bytearray(built.read_bytes())
            original = convert_be((BACKUP / str(uid) / "001.bin").read_bytes())
            if blob[:12] != original[:12]:
                raise ValueError(f"Compiler changed the MSC version for {uid}")
            # Retain source header flags/reserved words; offsets and global count
            # remain the compiler's relocated values.
            blob[0x28:0x30] = original[0x28:0x30]
            built.write_bytes(blob)
            member(package, 1).write_bytes(blob)
            repack(package, result["msc_hash"])
            result["compiled"] = True
        if result["table_changed"]:
            repack(WORK / "041cpm" / result["slug"], result["cpm_hash"])
        result["deployed"] = result["source_changed"] or result["table_changed"]
        return result

    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        results = list(pool.map(build_one, results))
    (RECORD / f"{group}-report.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")
    for result in results:
        lines = [f"# {result['uid']} {result['name']}", "", "Status: source/native analysis; not tested in game.", "",
                 f"Workspace: `{WORK / '040msc' / result['slug']}`", "",
                 "| Player input | Native action | Type |", "|---|---|---|"]
        for binding in result["bindings"]:
            hidden = binding.get("hidden", binding.get("added", True))
            lines.append(f"| {binding['button']} | {binding['target']} | {'Added player-input entry' if hidden else 'Existing player input/follow-up'} |")
        if result["unresolved"]:
            lines.extend(["", "Remaining requirements:", "", *["- " + s for s in result["unresolved"]]])
        lines.extend(["", *["- " + s for s in result["notes"]]])
        (NOTES / f"{result['uid']}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(json.dumps({"group": group, "audited": len(results),
                      "source_builds": sum(r["source_changed"] for r in results),
                      "table_patches": sum(r["table_changed"] for r in results),
                      "new_bindings": sum(sum(b.get("hidden", b.get("added", True)) for b in r["bindings"]) for r in results),
                      "unresolved": [{"uid": r["uid"], "issues": r["unresolved"]} for r in results if r["unresolved"]]}, ensure_ascii=False), flush=True)


def migrate() -> None:
    roots = ("009gui", "010localizedtext", "012list", "040msc", "041cpm",
             "051mission", "060navi", "090sound", "800etcetera", "common")
    packages = []
    workspace = WORK.resolve()
    for category in roots:
        parent = WORK / category
        if parent.exists():
            packages.extend(path.parent for path in parent.rglob("mbon_package.json"))
    for package in packages:
        package.resolve().relative_to(workspace)
        relative = package.relative_to(WORK)
        saved = BACKUP / "layout-metadata" / relative
        saved.mkdir(parents=True, exist_ok=True)
        for name in ("mbon_package.json", "mbon_package.state.json"):
            if (package / name).exists() and not (saved / name).exists():
                shutil.copy2(package / name, saved / name)

    def migrate_one(package: Path) -> str:
        run([MBON, "migrate-layout", package], RECORD / "logs" / f"migrate-{package.parent.name}-{package.name}.log")
        return str(package.relative_to(WORK))

    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        migrated = list(pool.map(migrate_one, packages))
    (RECORD / "migration-report.json").write_text(json.dumps(migrated, indent=2), encoding="utf-8")
    print(f"Migrated {len(migrated)} packages to flat assets and external structure sidecars.", flush=True)


def finish() -> None:
    previous_path = RECORD / "report.json"
    previous = json.loads(previous_path.read_text(encoding="utf-8")) if previous_path.exists() else {}
    previous_units = {unit["uid"]: unit for unit in previous.get("units", [])}
    reports = []
    for group in ("warship", "script", "b4ac"):
        reports.extend(json.loads((RECORD / f"{group}-report.json").read_text(encoding="utf-8")))
    reports.sort(key=lambda row: row["uid"])
    for result in reports:
        for key, value in previous_units.get(result["uid"], {}).items():
            result.setdefault(key, value)
    if len(reports) != 146:
        raise ValueError("All 146 unit reports must be present before finishing")
    hidden = [(r, b) for r in reports for b in r["bindings"] if b.get("hidden", b.get("added", True))]
    remaining = [r for r in reports if r["unresolved"]]
    header = ["# MBON NPC / Boss / Warship Player Inputs", "", "Status: built/repacked; not tested in game. Native ammo, form and derivation conditions still apply.", "",
              "Paged units: 80201 has three hidden pages (Forward/Back/Left+Awakening selects 1/2/3). 80281 and 80321 each have one hidden page (Forward+Awakening selects 1); their Back/Left+Awakening still use the native path. Right+Awakening returns to page 0. Hidden pages accept only Special-melee/Sub-shot/Special-shot; return to page 0 for ordinary Shot/Melee/BD/CS. Neutral Awakening still requires native gates. Initialization resets page 0; respawn behavior is unverified.", "",
              f"Audited {len(reports)} units; added {len(hidden)} player inputs.", "",
              "| Unit | New input | Native action | Page |", "|---|---|---|---|"]
    for result, binding in hidden:
        header.append(f"| [{result['uid']} {result['name']}]({result['uid']}.md) | {binding['button']} | {binding['target']} | {binding.get('page', 0)} |")
    if remaining:
        header.extend(["", "Unresolved:", ""])
        for result in remaining:
            header.extend(f"- {result['uid']}: {issue}" for issue in result["unresolved"])
    header.extend(["", "Runtime checks: trigger each input; observe natural exit, hit interruption and control after respawn. Paged units also need page-0 return and original Awakening checked.", "",
                   f"Mod：`{GAME / 'mod'}`", f"Backup: `{BACKUP}`", ""])
    (NOTES / "KEYBINDS.md").write_text("\n".join(header), encoding="utf-8")
    summary = {"audited": len(reports), "new_bindings": len(hidden),
               "source_builds": sum(r["source_changed"] for r in reports),
               "table_patches": sum(r["table_changed"] for r in reports),
               "unresolved": [{"uid": r["uid"], "issues": r["unresolved"]} for r in remaining],
               "runtime": "untested", "units": reports}
    for key, value in previous.items():
        summary.setdefault(key, value)
    (RECORD / "report.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    index = (NOTES / "INDEX.md").read_text(encoding="utf-8").replace(" *(待生成)*", "")
    if "[KEYBINDS.md]" not in index:
        index = index.replace("## \u5168\u90e8 146 \u53f0", "- Current build and new inputs: [KEYBINDS.md](KEYBINDS.md); individual unit records are available.\n\n## \u5168\u90e8 146 \u53f0", 1)
    (NOTES / "INDEX.md").write_text(index, encoding="utf-8")
    status = (NOTES / "STATUS.md").read_text(encoding="utf-8")
    progress = ("## 2026-10-31 Codex continuation\n\n"
                f"- Audited 146 units; added {len(hidden)} player inputs; compiled {summary['source_builds']} MSC files and patched {summary['table_patches']} action tables into the game mod.\n"
                "- Converted 31 legacy BE script headers and repaired legacy voice/ammo layouts for 80034/80035/80121; see individual records for final action dependencies.\n"
                "- Actual inventory: 10 warships, 97 NPCs, 39 bosses; the older 62/40 count below is superseded.\n"
                "- Physical ABC correction: command 7=sub shot (A+B), 8=special shot (A+C), 9=special melee (B+C); command 6 is BD melee. Raw A/B/C bits are 0x10/0x20/0x40. Warship global159 is a derived pressed-input edge.\n"
                "- Resources now live directly in unit directories; structure and baseline share an external <name>_structure.json. Legacy packages remain readable.\n"
                "- Input index: [KEYBINDS.md](KEYBINDS.md). Evidence is source/native only; this build has no in-game E3 confirmation.\n"
                f"- Units with unresolved requirements: {', '.join(str(r['uid']) for r in remaining) or 'none'}。\n\n")
    if "## 2026-10-31 Codex continuation" not in status:
        status = status.replace("---\n", "---\n\n" + progress, 1)
    (NOTES / "STATUS.md").write_text(status, encoding="utf-8")
    print(json.dumps({k: summary[k] for k in ("audited", "new_bindings", "source_builds", "table_patches", "unresolved", "runtime")}, ensure_ascii=False), flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("prepare", "apply", "migrate", "finish"))
    parser.add_argument("--group", choices=("all", "warship", "script", "b4ac"), default="all")
    args = parser.parse_args()
    if args.command == "prepare":
        prepare()
    elif args.command == "apply":
        apply(args.group)
    elif args.command == "migrate":
        migrate()
    else:
        finish()


if __name__ == "__main__":
    main()
