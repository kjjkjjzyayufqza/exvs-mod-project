# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Execute the actual MBON input-reader AST with physical A/B/C inputs."""
from __future__ import annotations

import json
import re
import struct

from pycparser import c_ast, c_parser

import mbon_hidden_moves as build
from mbon_msc_refs import _mask_comments, function_offsets
from check_mbon_player_deployment import children, payloads


# The original func_76 maps these to shot, directional melee and jump/BD.
PHYSICAL_INPUTS = {0x410BFB8E: 8, 0x0DCDFE83: 4, 0x273B0C71: 2, 0x1FC7369E: 1,
                   0xB2AE5AF0: 0x10, 0x7FF4546E: 0x20, 0x29AEF3E8: 0x40,
                   0xAE36EF27: 0x80, 0xFDEFCC37: 0x100, 0x66EF652F: 0x200,
                   0x515A833B: 0x400, 0x4841B27A: 0x800, 0x636CE1B9: 0x1000}
CHORDS = {"Special melee": 0x20 | 0x40, "Sub shot": 0x10 | 0x20,
          "Special shot": 0x10 | 0x40}
DIRECTIONS = {"Forward": 8, "Back": 4, "Left": 2, "Right": 1}


class InputReader:
    def __init__(self, function: c_ast.FuncDef):
        self.function = function
        self.state = dict(global25=0, global159=0, global197=0, global199=0,
                          global229=0, global230=0)
        self.physical = 0
        self.suppressed = 0

    def value(self, node):
        if isinstance(node, c_ast.Constant):
            return int(node.value, 0)
        if isinstance(node, c_ast.ID):
            return self.state.get(node.name, 0)
        if isinstance(node, c_ast.UnaryOp):
            value = self.value(node.expr)
            if node.op == "~": return ~value & 0xFFFFFFFF
            if node.op == "!": return int(not value)
        if isinstance(node, c_ast.BinaryOp):
            a = self.value(node.left)
            b = self.value(node.right)
            return {"&": lambda: a & b, "|": lambda: a | b,
                    "==": lambda: int(a == b), "!=": lambda: int(a != b),
                    "&&": lambda: int(bool(a) and bool(b)),
                    "||": lambda: int(bool(a) or bool(b))}[node.op]()
        if isinstance(node, c_ast.FuncCall):
            args = [self.value(arg) for arg in node.args.exprs]
            if node.name.name == "sys_F":
                return int(bool(self.physical & PHYSICAL_INPUTS[args[1]]))
            if node.name.name == "sys_0" and args == [0x30017]:
                return self.suppressed
        raise ValueError(f"Unsupported input-reader expression: {type(node).__name__}")

    def execute(self, node):
        if node is None: return
        if isinstance(node, c_ast.Compound):
            for item in node.block_items or []: self.execute(item)
        elif isinstance(node, c_ast.If):
            self.execute(node.iftrue if self.value(node.cond) else node.iffalse)
        elif isinstance(node, c_ast.Assignment):
            value = self.value(node.rvalue)
            if node.op == "&=": value &= self.state.get(node.lvalue.name, 0)
            elif node.op == "|=": value |= self.state.get(node.lvalue.name, 0)
            elif node.op != "=": raise ValueError(node.op)
            self.state[node.lvalue.name] = value & 0xFFFFFFFF
        else:
            raise ValueError(f"Unsupported input-reader statement: {type(node).__name__}")

    def tick(self, physical: int, suppressed: int = 0):
        self.physical, self.suppressed = physical, suppressed
        self.execute(self.function.body)
        return self.state


def reader(source: str) -> InputReader:
    masked = _mask_comments(source)
    match = re.search(r"void func_104\(\)\s*\{", masked)
    if not match: raise ValueError("Missing native input reader")
    depth = 1
    end = match.end()
    while depth:
        depth += (masked[end] == "{") - (masked[end] == "}")
        end += 1
    function = c_parser.CParser().parse(masked[match.start():end]).ext[0]
    return InputReader(function)


def main():
    report = json.loads((build.RECORD / "report.json").read_text(encoding="utf-8"))
    cases = 0
    for unit in report["units"]:
        if unit["group"] != "warship": continue
        package = build.WORK / "040msc" / unit["slug"]
        source = (package / "0.c").read_text(encoding="utf-8")
        for binding in unit["bindings"]:
            if not binding.get("added", binding.get("hidden", False)): continue
            direction_name, button = binding["button"].split(" + ", 1)
            direction = DIRECTIONS[direction_name]
            physical = direction | CHORDS[button]
            vm = reader(source)
            vm.tick(direction)
            actual = vm.tick(physical)
            expected = direction | binding["request"]
            assert actual["global25"] == expected, (unit["uid"], binding["button"],
                f"physical={physical:#x}", f"expected={expected:#x}", f"actual={actual['global25']:#x}")
            assert actual["global159"] == binding["request"]
            assert vm.tick(physical)["global159"] == 0, "Held alias must not retrigger"
            assert vm.tick(0)["global197"] == expected, "Alias release edge must be retained"
            cases += 1
        assert reader(source).tick(0)["global25"] == 0
        assert reader(source).tick(0x100 | 8 | 0x60)["global25"] == 0x168, "Native command input must retain priority"
        if unit["source_changed"]:
            archive = build.GAME / "mod" / unit["msc_hash"][:2] / (unit["msc_hash"] + ".bin")
            binary = children(payloads(archive.read_bytes())[0])[1]
            assert binary == build.member(package, 1).read_bytes(), "Installed script differs"
            offsets = function_offsets(binary, source)
            for group, slot, symbol in re.findall(
                r"sys_2D\(0x3, (0x[0-9a-f]+|\d+), (0x[0-9a-f]+|\d+), (func_\d+)\);", source):
                args = (3, int(group, 0), int(slot, 0), offsets[symbol])
                code = b"".join(b"\x8a" + struct.pack(">I", arg) for arg in args) + b"\x2d\x04\x2d"
                assert code in binary, f"Unrelocated native callback: {unit['uid']} / {symbol}"
    print(json.dumps({"status": "PASS", "physical_input_cases": cases,
                      "held_and_release_edges": True, "installed_callbacks": "verified",
                      "runtime": "user retest pending"}))


if __name__ == "__main__": main()
