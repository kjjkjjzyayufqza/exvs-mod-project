# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""One read-only semantic acceptance gate for the deployed 146-unit MBON build."""
from __future__ import annotations

import argparse
from collections import Counter
import contextlib
import hashlib
import io
import json
from pathlib import Path
import re
import traceback

from pycparser import c_ast, c_parser

import check_mbon_player_deployment as deployment
from check_mbon_warship_input import InputReader
import mbon_hidden_moves as build
import mbon_hidden_moves_b4ac as b4ac
import mbon_player_guide as guide
import mbon_roster_group as roster_group
from mbon_msc_refs import (
    _mask_comments, _parse, _ReferenceFlow, function_offsets,
    symbolize_function_refs,
)
from mscdec_msc import MscFile


PAGES = {80201: 3, 80281: 1, 80321: 1}
HIDDEN_ROWS = {80141: 2, 80161: 2, 80201: 33, 80221: 4, 80231: 1,
               80271: 2, 80281: 6, 80291: 2, 80321: 1}
DIRECTIONS = (0, 8, 4, 2, 1)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def source_functions(source: str) -> dict[str, tuple[int, str]]:
    headers = list(re.finditer(r"^(?:void|int|float) (\w+)\([^\n]*\)\s*\{", source, re.MULTILINE))
    return {header[1]: (header.start(), source[header.start():headers[i + 1].start() if i + 1 < len(headers) else len(source)])
            for i, header in enumerate(headers)}


def occupied_inputs(rows: list[list[int]]) -> set[tuple[int, int]]:
    """Independent native default/directional matching, including special 300."""
    result = set()
    for row in rows[1:]:
        command, direction = row[3:5]
        if command == 400 or command % 100 == 31 or row[10] == 39 or direction >= 100:
            continue
        button = 13 if command == 300 else command % 100
        directions = DIRECTIONS if direction == 0 else tuple(bit for bit in DIRECTIONS[1:] if direction & bit)
        result.update((button, bit) for bit in directions)
    return result


class _Return(Exception):
    def __init__(self, value: int):
        self.value = value


class PageInterpreter(InputReader):
    """Execute only actual page-helper/selector AST; native action calls are observed."""
    def __init__(self, definitions: dict, selector: str, submit: str, table_reader: str):
        super().__init__(definitions[selector])
        self.definitions, self.selector = definitions, selector
        self.submit, self.table_reader = submit, table_reader
        self.checked: list[list[int]] = []
        self.submitted: list[list[int]] = []
        self.command = 14

    def value(self, node) -> int:
        if isinstance(node, c_ast.BinaryOp) and node.op == "%":
            return self.value(node.left) % self.value(node.right)
        if isinstance(node, c_ast.FuncCall):
            name = node.name.name
            arguments = [self.value(arg) for arg in node.args.exprs] if node.args else []
            if name in self.definitions:
                return self.call(name, arguments)
            if name == "sys_74":
                self.checked.append(arguments)
                return 1
            if name == self.table_reader:
                return self.command if arguments[1] == 3 else 0
            if name == self.submit:
                self.submitted.append(arguments)
            # Existing early guards and auxiliary native getters are disabled for this scoped input probe.
            return 0
        return super().value(node)

    def execute(self, node) -> None:
        if isinstance(node, c_ast.Decl):
            self.state[node.name] = self.value(node.init) if node.init else 0
        elif isinstance(node, c_ast.Return):
            raise _Return(self.value(node.expr) if node.expr else 0)
        elif isinstance(node, c_ast.FuncCall):
            self.value(node)
        else:
            super().execute(node)

    def call(self, name: str, arguments: list[int]) -> int:
        function = self.definitions[name]
        parameters = function.decl.type.args.params if function.decl.type.args else []
        saved = {p.name: self.state.get(p.name) for p in parameters if isinstance(p, c_ast.Decl)}
        for parameter, value in zip(parameters, arguments):
            self.state[parameter.name] = value
        try:
            self.execute(function.body)
            answer = 0
        except _Return as result:
            answer = result.value
        finally:
            for key, value in saved.items():
                if value is None:
                    self.state.pop(key, None)
                else:
                    self.state[key] = value
        return answer


def check_page_source(unit: dict, source: str) -> dict:
    uid, page_count = unit["uid"], PAGES[unit["uid"]]
    functions = source_functions(source)
    selector = "func_781" if uid == 80201 else "func_785"
    submit = "func_782" if uid == 80201 else "func_786"
    table_reader = "func_792" if uid == 80201 else "func_796"
    body = functions[selector][1]
    require(re.search(rf"{submit}\(var0, mbon_hidden_native_order_type\(var1\)\);", body) is not None,
            f"{uid}: virtual checker order type is not restored at action submission")
    require(re.search(rf"{submit}\(var0, var1\);", body) is None, f"{uid}: unadapted order-type submission")
    require(functions["func_96"][1].count("mbon_hidden_command_page = 0;") == 1,
            f"{uid}: page initializer reset missing or duplicated")
    require("func_96();" in functions["func_95"][1], f"{uid}: original initializer call changed")
    original = (build.BACKUP / str(uid) / "0.c").read_text(encoding="utf-8-sig")
    original_binary = build.convert_be((build.BACKUP / str(uid) / "001.bin").read_bytes())
    original_symbolized, original_references = symbolize_function_refs(original, original_binary, original)
    require(all(item["kind"] == "reference" for item in original_references), f"{uid}: unsupported original callback flow")
    original_functions = source_functions(original_symbolized)
    for name in (submit, "func_138", "func_139"):
        require(re.sub(r"\s+", "", _mask_comments(functions[name][1])) == re.sub(r"\s+", "", _mask_comments(original_functions[name][1])),
                f"{uid}: native action submission implementation changed: {name}")
    parsed = c_parser.CParser().parse(_mask_comments("\n".join(text for name, (_, text) in functions.items()
                                                             if name == selector or name.startswith("mbon_hidden_"))))
    definitions = {node.decl.name: node for node in parsed.ext}
    vm = PageInterpreter(definitions, selector, submit, table_reader)
    cases = 0
    for page in range(page_count + 1):
        for raw in (0, 1, 2, 0x40, 0x80, 0x100, 0x200, 0x400, 0x7FF):
            vm.state["mbon_hidden_command_page"] = page
            expected = raw if page == 0 else ((raw & 0x400) | (0x4000 if raw & 0x200 else 0)
                                              | (0x8000 if raw & 0x80 else 0) | (0x10000 if raw & 0x100 else 0))
            require(vm.call("mbon_hidden_translate_buttons", [raw]) == expected, f"{uid}: page {page} button translation")
            cases += 1
        for direction in DIRECTIONS:
            vm.state.update(global25=direction, global157=0x1234)
            require(vm.call("mbon_hidden_input_direction", []) == (direction if page == 0 else direction or 0x20),
                    f"{uid}: page {page} lever translation")
            require(vm.call("mbon_hidden_input_condition", []) == (0x1234 if page == 0 else (0x8000 << page)),
                    f"{uid}: page {page} condition translation")
            cases += 1
    for direction in DIRECTIONS:
        vm.state.update(mbon_hidden_command_page=0, global81=0x400, global25=direction)
        vm.checked, vm.submitted = [], []
        vm.call(selector, [])
        expected_page = ({8: 1, 4: 2, 2: 3, 1: 0} if page_count == 3 else {8: 1, 1: 0}).get(direction)
        require(vm.state["mbon_hidden_command_page"] == (expected_page or 0), f"{uid}: empty page selectable")
        require(bool(vm.checked) == (expected_page is None), f"{uid}: page selector intercept changed")
        cases += 1
    for virtual, physical, raw in ((14, 9, 0x200), (15, 7, 0x80), (16, 8, 0x100)):
        vm.state.update(mbon_hidden_command_page=1, global81=raw, global25=0, global56=raw, global268=raw)
        vm.command, vm.checked, vm.submitted = virtual, [], []
        vm.call(selector, [])
        require(vm.submitted == [[1, physical]], f"{uid}: virtual command leaked into native order type")
        require(all(vm.checked[0][index] == 1 << virtual for index in (1, 7, 8)),
                f"{uid}: input/disabled/suppressed masks differ")
        cases += 1
    return {"uid": uid, "pages": page_count, "source_ast_cases": cases, "native_action_bodies_unchanged": True,
            "initializer_reset": True, "respawn_runtime": "untested"}


def check_compiled_references(unit: dict, source: str) -> dict:
    uid = unit["uid"]
    original_source = (build.BACKUP / str(uid) / "0.c").read_text(encoding="utf-8-sig")
    original_binary = build.convert_be((build.BACKUP / str(uid) / "001.bin").read_bytes())
    symbolized, leftovers = symbolize_function_refs(source, original_binary, original_source)
    require(not leftovers and symbolized == source, f"{uid}: remaining numeric/unsupported typed references: {leftovers[:4]}")
    binary = build.member(build.WORK / "040msc" / unit["slug"], 1).read_bytes()
    offsets = function_offsets(binary, source)
    flow = _ReferenceFlow([original_source, source], [_parse(original_source), _parse(source)])
    reached, _ = flow.analyze()
    functions = source_functions(source)
    ordered = sorted((position, name) for name, (position, _) in functions.items())
    required = Counter()
    for key in reached:
        if key[0] == "symbol" and key[1] == 1:
            owner = next(name for index, (position, name) in enumerate(ordered)
                         if position <= key[2] < (ordered[index + 1][0] if index + 1 < len(ordered) else len(source)))
            required[owner, key[3]] += 1
    decoded = MscFile()
    decoded.readFromFile(io.BytesIO(binary))
    scripts = {script.bounds[0]: script for script in decoded.scripts}
    proof = []
    for (owner, target), count in sorted(required.items()):
        matches = [command.commandPosition for command in scripts[offsets[owner]].cmds
                   if command.command == 0x0A and command.parameters[0] == offsets[target]]
        require(len(matches) >= count, f"{uid}: {owner} lacks compiled callback {target}@{offsets[target]:#x} x{count}")
        proof.append({"owner": owner, "target": target, "target_vm": offsets[target],
                      "source_typed_uses": count, "compiled_push_vm": matches})
    selector = "func_781" if uid == 80201 else "func_785"
    require(any(command.command == 0x0A and command.parameters[0] == offsets["mbon_hidden_native_order_type"]
                for command in scripts[offsets[selector]].cmds), f"{uid}: compiled order-type helper call missing")
    return {"uid": uid, "binary_sha256": hashlib.sha256(binary).hexdigest(), "numeric_typed_refs": 0,
            "typed_symbol_uses": sum(required.values()), "compiled_proof": proof,
            "proof_scope": "Current per-owner decoded PUSH values/counts, not a compiler relocation-site map."}


def check_b4ac(report: dict) -> dict:
    units = [unit for unit in report["units"] if unit["group"] == "b4ac"]
    require(len(units) == 51, "Expected 51 B4AC units")
    page_results, reference_results, changes = [], [], []
    seen_pages = {}
    special = {(80321, 17): 300, (80141, 2): 311, (80261, 15): 312}
    for unit in units:
        uid = unit["uid"]
        before = (build.BACKUP / str(uid) / "010.bin").read_bytes()
        after = build.member(build.WORK / "041cpm" / unit["slug"], 10).read_bytes()
        before_count, before_columns, rows = b4ac._table(before)
        count, columns, current = b4ac._table(after)
        require((before_count, before_columns) == (count, columns), f"{uid}: action table dimensions changed")
        mutable = {0x2C + row * columns * 4 + field * 4 + byte
                   for row in range(count) for field in (3, 4) for byte in range(4)}
        require(len(before) == len(after) and all(a == b or index in mutable for index, (a, b) in enumerate(zip(before, after))),
                f"{uid}: data outside action input columns changed")
        occupied = occupied_inputs(rows)
        added = [binding for binding in unit["bindings"] if binding.get("hidden", False)]
        require(len(added) == HIDDEN_ROWS.get(uid, 0), f"{uid}: unexpected new input count")
        for binding in unit["bindings"]:
            row = current[binding["row"]]
            require((binding["command"], binding["lever"]) == tuple(row[3:5]), f"{uid}: report/table input mismatch")
            key = (uid, binding["row"])
            if key in special:
                command = special[key]
                require(binding["command"] == binding.get("native_command") == command
                        and binding.get("native_charge_level") == 4 and binding.get("charge_slot") == row[8]
                        and binding.get("input_uncertain") is True,
                        f"{uid}: special CS metadata lost native command/uncertainty")
                require(("Special charge" if command == 300 else "extra native charge condition") in binding["button"],
                        f"{uid}: special charge mislabeled as ordinary input")
                require(binding.get("native_button") == (13 if command == 300 else command % 100),
                        f"{uid}: special command button bit is wrong")
                special.pop(key)
        for binding in added:
            page = binding.get("page", 0)
            if page:
                require(page <= PAGES.get(uid, 0), f"{uid}: empty hidden page exposed")
                direction = binding["lever"] - 100 - (0x8000 << page)
                require(direction in (*DIRECTIONS[1:], 0x20) and binding["command"] in (14, 15, 16),
                        f"{uid}: page input encoding invalid")
            else:
                directions = DIRECTIONS if binding["lever"] == 0 else (binding["lever"],)
                require(all((binding["command"], direction) not in occupied for direction in directions),
                        f"{uid}: new input overrides an original default/directional command")
        if uid in PAGES:
            seen_pages[uid] = unit.get("page_count")
            require(unit.get("page_count") == PAGES[uid], f"{uid}: wrong page count metadata")
            source = (build.WORK / "040msc" / unit["slug"] / "0.c").read_text(encoding="utf-8-sig")
            page_results.append(check_page_source(unit, source))
            reference_results.append(check_compiled_references(unit, source))
        if before != after:
            changes.append(uid)
    require(not special and seen_pages == PAGES, "Missing special-charge rows or paged units")
    require(set(changes) == set(HIDDEN_ROWS), "Expected exactly nine B4AC input-table patches")
    return {"units": 51, "tables_changed": changes, "new_bindings": sum(HIDDEN_ROWS.values()),
            "all_non_input_bytes_unchanged": True, "no_original_input_overlap": True,
            "pages": page_results, "references": reference_results}


def check_guide(report: dict, group: dict) -> dict:
    supplement = read_json(build.RECORD / "warship-existing-bindings.json")
    prepared = guide.model(report, supplement, group)
    stats = {"units": len(prepared), "new_bindings": sum(unit["added"] for unit in prepared),
             "bindings": sum(len(unit["bindings"]) for unit in prepared),
             "warship_existing_bindings": sum(len(unit["bindings"]) for unit in supplement)}
    require(stats["units"] == 146 and stats["new_bindings"] == report["new_bindings"] == 110,
            "Guide/report unit or new-binding inventory differs")
    require(len(supplement) == 10 and stats["warship_existing_bindings"] == 38, "Warship supplement inventory changed")
    require(guide.markdown(prepared) == (build.NOTES / "PLAYER_GUIDE.md").read_text(encoding="utf-8"),
            "Markdown guide differs from current binding/condition/selection model")
    require(guide.html_guide(prepared, stats) == (build.RECORD / "guide/index.html").read_text(encoding="utf-8"),
            "HTML guide differs from current binding/condition/selection model")
    return {**stats, "markdown_exact_model_match": True, "html_exact_model_match": True,
            "selection_positions_and_binding_semantics": "current pure guide model"}


def check_shared_tools() -> dict:
    before = read_json(build.RECORD / "pointer_fix/shared-tooling-before.json")
    require(len(before) == 6, "Expected six protected shared tools")
    for relative, expected in before.items():
        actual = hashlib.sha256((build.ROOT / relative).read_bytes()).hexdigest()
        require(actual == expected, f"Protected shared tool changed: {relative}")
    return {"count": 6, "sha256": before, "unchanged": True}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group-output", type=Path, default=build.RECORD / "series_group")
    parser.add_argument("--output", type=Path, default=build.RECORD / "input_audit/final.json")
    args = parser.parse_args()
    result = {"status": "RUNNING", "runtime": "untested", "scope": "MBON deployed artifact/source semantics only"}
    try:
        report = read_json(build.RECORD / "report.json")
        require(len(report["units"]) == len({unit["uid"] for unit in report["units"]}) == 146,
                "Expected exactly 146 unique report units")
        captured = io.StringIO()
        with contextlib.redirect_stdout(captured):
            deployment.main()
        result["deployment"] = json.loads(captured.getvalue().strip().splitlines()[-1])
        group = roster_group.verify(build.WORK, args.group_output)
        proof = group["proof"]
        require(len(group["packages"]) == 5 and len(proof["character_lists"]) == 7
                and proof["existing_series_rows_unchanged"] == 37,
                "Roster proof must cover five packages, seven player lists and 37 preserved series")
        require(all(item["original_player_rows"] == 186 for item in proof["character_lists"]),
                "Original player-row proof differs")
        result["roster"] = {"units": len(group["units"]), "proof": proof}
        result["b4ac"] = check_b4ac(report)
        result["guide"] = check_guide(report, group)
        result["shared_tools"] = check_shared_tools()
        result["status"] = "PASS"
    except Exception as error:
        result.update(status="FAIL", error=str(error), traceback=traceback.format_exc())
        raise
    finally:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps({"status": result["status"], "output": str(args.output),
                          "runtime": "untested"}, ensure_ascii=True))


if __name__ == "__main__":
    main()
