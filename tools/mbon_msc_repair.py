# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Repair only MBON callback immediates, proving every other byte is retained."""
from __future__ import annotations

import concurrent.futures
import hashlib
import json
from pathlib import Path
import shutil
import struct
import sys

import mbon_hidden_moves as build
from mbon_msc_refs import function_offsets, symbolize_function_refs


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> None:
    directory = build.RECORD / "pointer_fix"
    inventory = json.loads((directory / "pointer_inventory.json").read_text(encoding="utf-8"))
    report = json.loads((build.RECORD / "report.json").read_text(encoding="utf-8"))
    units = {unit["uid"]: unit for unit in report["units"]}
    if {unit["uid"] for unit in inventory["units"]} != {uid for uid, unit in units.items() if unit["source_changed"]}:
        raise ValueError("Repair inventory must cover exactly this build's modified MBON scripts")
    staged = []
    for audit in inventory["units"]:
        uid = audit["uid"]
        unit = units[uid]
        package = build.WORK / "040msc" / unit["slug"]
        for info in audit["fingerprints"].values():
            if digest(Path(info["path"])) != info["sha256"]:
                raise ValueError(f"Repair inventory is stale: {info['path']}")
        source = (package / "0.c").read_text(encoding="utf-8")
        original_source = (build.BACKUP / str(uid) / "0.c").read_text(encoding="utf-8")
        original_binary = build.convert_be((build.BACKUP / str(uid) / "001.bin").read_bytes())
        updated, references = symbolize_function_refs(source, original_binary, original_source)
        unresolved = [record for record in references if record["kind"] != "reference"]
        if unresolved:
            raise ValueError(f"Unresolved callback typing for {uid}: {unresolved[:4]}")
        actual_sites = {(record["line"], record["column"]): record["symbol"] for record in references}
        safe = [site for site in audit["candidates"] if site["safe_to_symbolize"]]
        expected_sites = {(site["source_line"], site["source_column"]): site["oldfn"] for site in safe}
        if actual_sites != expected_sites:
            raise ValueError(f"Callback analysis differs from the independent inventory: {uid}")
        output = directory / str(uid)
        output.mkdir(parents=True, exist_ok=True)
        candidate = output / "0.c"
        candidate.write_text(updated, encoding="utf-8", newline="\n")
        (output / "references.json").write_text(json.dumps(references, indent=2), encoding="utf-8")
        before = build.member(package, 1).read_bytes()
        old_offsets = function_offsets(before, source)
        expected = bytearray(before)
        repaired = 0
        for site in safe:
            offset = site["compiled_immediate_file"]
            old_value = struct.unpack_from(">I", before, offset)[0]
            if old_value != site["oldaddr"]:
                raise ValueError(f"Callback immediate identity failed: {uid} at {offset:#x}")
            target = old_offsets[site["oldfn"]]
            struct.pack_into(">I", expected, offset, target)
            repaired += old_value != target
        staged.append(dict(unit=unit, directory=output, source=candidate, before=before,
                           expected=bytes(expected), old_offsets=old_offsets,
                           typed_references=len(references), repaired=repaired))
    for gate in ("check_msc_ai_blocks.py", "check_msc_opaque_func_ptrs.py"):
        build.run([sys.executable, build.TOOLS / gate, *[item["source"] for item in staged]],
                  directory / f"{gate}.log")
    print(f"Typed callback analysis and source guards passed for {len(staged)} MBON scripts.", flush=True)

    def compile_one(item: dict) -> dict:
        uid = item["unit"]["uid"]
        binary = item["directory"] / "001.bin"
        build.run([sys.executable, build.TOOLS / "msclang.py", item["source"], "-o", binary, "-i"],
                  item["directory"] / "compile.log", cwd=item["directory"])
        compiled = bytearray(binary.read_bytes())
        compiled[0x0C:0x10] = item["before"][0x0C:0x10]
        compiled[0x28:0x30] = item["before"][0x28:0x30]
        compiled = bytes(compiled)
        current_source = item["source"].read_text(encoding="utf-8")
        if function_offsets(compiled, current_source) != item["old_offsets"]:
            raise ValueError(f"Callback-only repair unexpectedly changes function layout: {uid}")
        if compiled != item["expected"]:
            differences = [i for i, (a, b) in enumerate(zip(compiled, item["expected"])) if a != b]
            raise ValueError(f"Unexpected non-callback byte changes: {uid}; sizes "
                             f"{len(compiled)}/{len(item['expected'])}, offsets={differences[:12]}")
        binary.write_bytes(compiled)
        item["sha256"] = hashlib.sha256(compiled).hexdigest()
        return item

    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
        staged = list(pool.map(compile_one, staged))
    protected = json.loads((directory / "shared-tooling-before.json").read_text(encoding="utf-8"))
    if any(digest(build.ROOT / path) != expected for path, expected in protected.items()):
        raise ValueError("Shared compiler/decompiler boundary changed during MBON repair")
    print("All repaired binaries equal the previous build with only audited callback immediates relocated.", flush=True)
    delivered = []
    for item in staged:
        unit = item["unit"]
        uid = unit["uid"]
        package = build.WORK / "040msc" / unit["slug"]
        backup = directory / "before" / str(uid)
        backup.mkdir(parents=True, exist_ok=True)
        archive = build.GAME / "mod" / unit["msc_hash"][:2] / (unit["msc_hash"] + ".bin")
        for source in (package / "0.c", build.member(package, 1), archive):
            if not (backup / source.name).exists():
                shutil.copy2(source, backup / source.name)
        shutil.copy2(item["source"], package / "0.c")
        shutil.copy2(item["directory"] / "001.bin", build.member(package, 1))
        build.repack(package, unit["msc_hash"])
        record = dict(uid=uid, archive=str(archive), sha256=item["sha256"],
                      typed_references=item["typed_references"], repaired_callbacks=item["repaired"])
        unit["callback_relocation"] = record
        delivered.append(record)
        # Keep any future stock-based rebuild from reintroducing raw pointers.
        unit["runtime"] = "repair built; user flight retest pending"
    report["callback_repair"] = dict(units=delivered, total_repaired=sum(x["repaired_callbacks"] for x in delivered),
                                      total_typed=sum(x["typed_references"] for x in delivered),
                                      shared_tooling_unchanged=True, runtime="user retest pending")
    (directory / "repair-report.json").write_text(json.dumps(report["callback_repair"], indent=2), encoding="utf-8")
    (build.RECORD / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"status": "PASS", "deployed_scripts": len(delivered),
                      "repaired_callbacks": report["callback_repair"]["total_repaired"],
                      "typed_references": report["callback_repair"]["total_typed"],
                      "shared_tooling_unchanged": True, "runtime": "user retest pending"}), flush=True)


if __name__ == "__main__":
    main()
