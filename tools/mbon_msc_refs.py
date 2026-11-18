# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Relocate proven function-reference flows in MBON decompiled MSC sources.

This module does not alter the shared compiler or any other game's toolchain.
The AST is used only for analysis; edits retain the original source text.
"""

from __future__ import annotations

from collections import defaultdict, deque
import re
import struct

from pycparser import c_ast, c_parser


_MAGIC = bytes.fromhex("b2acbcbae69032010a21af16")
_INTEGER = re.compile(r"(?:0[xX][0-9a-fA-F]+|[0-9]+)[uUlL]*")
_CALLBACK_GROUPS = {0, 1, 2, 0xD, 0xE}
_SYS1_CALLBACKS = {(0x10001, 2), (0x10001, 0xA), (0x10002, 0), (0x10002, 2)}
_SYS2_SLOTS = {2, 3, 4, 6, 7, 8}


def _mask_comments(source: str) -> str:
    """Hide comments without changing any AST coordinate or string literal."""
    chars = list(source)
    if chars and chars[0] == "\ufeff":
        chars[0] = " "
    index = 0
    while index < len(chars):
        if source[index] in "\"'":
            quote = source[index]
            index += 1
            while index < len(chars):
                if source[index] == "\\":
                    index += 2
                elif source[index] == quote:
                    index += 1
                    break
                else:
                    index += 1
        elif source.startswith("//", index):
            while index < len(chars) and source[index] not in "\r\n":
                chars[index] = " "
                index += 1
        elif source.startswith("/*", index):
            end = source.find("*/", index + 2)
            if end < 0:
                raise ValueError("Unterminated MSC source comment")
            for position in range(index, end + 2):
                if chars[position] not in "\r\n":
                    chars[position] = " "
            index = end + 2
        else:
            index += 1
    return "".join(chars)


def _parse(source: str) -> c_ast.FileAST:
    return c_parser.CParser().parse(_mask_comments(source))


def _functions(tree: c_ast.FileAST) -> list[c_ast.FuncDef]:
    return [node for node in tree.ext if isinstance(node, c_ast.FuncDef)]


def _offsets(binary: bytes, tree: c_ast.FileAST) -> dict[str, int]:
    if len(binary) < 0x30 or binary[:12] != _MAGIC:
        raise ValueError("Expected original little-endian MBON MSC; convert BE input first")
    table = (struct.unpack_from("<I", binary, 0x10)[0] + 0x3F) & ~0xF
    count = struct.unpack_from("<I", binary, 0x18)[0]
    if not count or table < 0x30 or table + count * 4 > len(binary):
        raise ValueError("Invalid MBON MSC function-entry table")
    entries = sorted(set(struct.unpack_from(f"<{count}I", binary, table)))
    definitions = _functions(tree)
    names = [node.decl.name for node in definitions]
    if len(entries) != len(names) or len(names) != len(set(names)):
        raise ValueError(
            f"Original MSC/source function mismatch: {len(entries)} entries, "
            f"{len(names)} definitions, {len(set(names))} unique names"
        )
    if any(entry < 0x10 or entry + 0x30 >= table for entry in entries):
        raise ValueError("MSC function entry lies outside its script body")
    return dict(zip(names, entries))


def function_offsets(binary: bytes, source: str) -> dict[str, int]:
    """Map physical source definition order to sorted actual MSC entries."""
    return _offsets(binary, _parse(source))


def _integer(node: c_ast.Node | None) -> int | None:
    if not isinstance(node, c_ast.Constant) or node.type not in {"int", "unsigned int", "long", "unsigned long"}:
        return None
    token = re.sub(r"[uUlL]+$", "", node.value)
    try:
        return int(token, 16 if token.lower().startswith("0x") else (8 if len(token) > 1 and token[0] == "0" else 10))
    except ValueError:
        return None


def _walk(node: c_ast.Node):
    yield node
    for _, child in node.children():
        yield from _walk(child)


class _ReferenceFlow:
    """Callback requirements flow through aliases and from formals to actuals."""

    def __init__(self, sources: list[str], trees: list[c_ast.FileAST]):
        self.sources = sources
        self.trees = trees
        self.graph: dict[tuple, set[tuple]] = defaultdict(set)
        self.seeds: dict[tuple, str] = {}
        self.literals: dict[tuple, dict] = {}
        self.unsupported: dict[tuple, dict] = {}
        self.line_starts = []
        self.functions: dict[str, c_ast.FuncDef] = {}
        self.globals: set[str] = set()
        self.locals: dict[str, set[str]] = defaultdict(set)
        self.params: dict[str, list[str]] = {}
        for source in sources:
            self.line_starts.append([0] + [match.end() for match in re.finditer("\n", source)])
        for tree in trees:
            self.globals.update(node.name for node in tree.ext if isinstance(node, c_ast.Decl) and not isinstance(node.type, c_ast.FuncDecl))
            for function in _functions(tree):
                name = function.decl.name
                self.functions[name] = function
                declarations = [node for node in _walk(function) if isinstance(node, c_ast.Decl)]
                self.locals[name].update(node.name for node in declarations if node.name)
                arguments = function.decl.type.args
                self.params[name] = [node.name for node in arguments.params if isinstance(node, c_ast.Decl)] if arguments else []

    def variable(self, function: str, name: str) -> tuple:
        scope = "" if name in self.globals and name not in self.locals[function] else function
        return ("variable", scope, name)

    def _position(self, source_id: int, node: c_ast.Node) -> int:
        return self.line_starts[source_id][node.coord.line - 1] + node.coord.column - 1

    def _runtime_reference(self, node: c_ast.FuncCall) -> bool:
        args = node.args.exprs if node.args else []
        if not isinstance(node.name, c_ast.ID) or node.name.name != "sys_2C" or len(args) < 3:
            return False
        group = _integer(args[1])
        return _integer(args[0]) == 3 and group in _CALLBACK_GROUPS

    def values(self, source_id: int, function: str, node: c_ast.Node | None) -> list[tuple]:
        """Value-producing leaves only: predicates and scalar operands stay untyped."""
        if node is None:
            return []
        if isinstance(node, c_ast.ID):
            if node.name in self.functions:
                # Decompilers can label a scalar collision (for example state
                # index 0x10) as main. A symbol is therefore not a type seed,
                # and separate occurrences must not join unrelated flows.
                return [("symbol", source_id, self._position(source_id, node), node.name)]
            return [self.variable(function, node.name)]
        if isinstance(node, c_ast.Constant):
            value = _integer(node)
            if value is None:
                return []
            position = self._position(source_id, node)
            key = ("literal", source_id, position)
            self.literals[key] = {"source_id": source_id, "function": function, "line": node.coord.line,
                                  "column": node.coord.column, "position": position, "value": value, "old": node.value}
            return [key]
        if isinstance(node, c_ast.FuncCall):
            if isinstance(node.name, c_ast.ID) and node.name.name in self.functions:
                return [("return", node.name.name)]
            if self._runtime_reference(node):
                key = ("runtime", source_id, self._position(source_id, node))
                self.seeds[key] = "sys_2C callback-table lookup"
                return [key]
            return []
        if isinstance(node, c_ast.Cast):
            return self.values(source_id, function, node.expr)
        if isinstance(node, c_ast.TernaryOp):
            return self.values(source_id, function, node.iftrue) + self.values(source_id, function, node.iffalse)
        if isinstance(node, c_ast.ExprList):
            return self.values(source_id, function, node.exprs[-1]) if node.exprs else []
        if isinstance(node, c_ast.UnaryOp) and node.op == "&" and isinstance(node.expr, c_ast.ID) and node.expr.name in self.functions:
            return self.values(source_id, function, node.expr)
        if isinstance(node, c_ast.Assignment) and node.op == "=":
            return self.values(source_id, function, node.lvalue)
        key = ("unsupported", source_id, self._position(source_id, node))
        self.unsupported[key] = {"source_id": source_id, "function": function, "line": node.coord.line,
                                 "reason": f"Function-pointer flow reaches unsupported {type(node).__name__}"}
        return [key]

    def connect(self, targets: list[tuple], values: list[tuple], *, bidirectional: bool = True) -> None:
        for target in targets:
            for value in values:
                self.graph[target].add(value)
                if bidirectional:
                    self.graph[value].add(target)

    def require(self, source_id: int, function: str, node: c_ast.Node, reason: str,
                call_name: str | None = None, arg_index: int | None = None,
                call_prefix: list[int | None] | None = None) -> None:
        for key in self.values(source_id, function, node):
            self.seeds[key] = reason
            if key in self.literals:
                self.literals[key].update(call_name=call_name, arg_index=arg_index, call_prefix=call_prefix)

    def analyze(self) -> tuple[set[tuple], dict[tuple, str]]:
        for source_id, tree in enumerate(self.trees):
            for definition in _functions(tree):
                function = definition.decl.name
                for node in _walk(definition.body):
                    if isinstance(node, c_ast.Assignment) and node.op == "=":
                        self.connect(self.values(source_id, function, node.lvalue), self.values(source_id, function, node.rvalue))
                    elif isinstance(node, c_ast.Decl) and node.init is not None:
                        self.connect([self.variable(function, node.name)], self.values(source_id, function, node.init))
                    elif isinstance(node, c_ast.Return):
                        self.connect([("return", function)], self.values(source_id, function, node.expr))
                    elif isinstance(node, c_ast.FuncCall):
                        args = node.args.exprs if node.args else []
                        if not isinstance(node.name, c_ast.ID):
                            callee = node.name.expr if isinstance(node.name, c_ast.UnaryOp) and node.name.op == "*" else node.name
                            self.require(source_id, function, callee, "indirect function call")
                            continue
                        name = node.name.name
                        if name in self.functions:
                            for formal, actual in zip(self.params[name], args):
                                # A callee's callback requirement constrains its actual.
                                # The reverse is invalid: a local can hold a scalar key,
                                # then the callback returned by lookup(local). Treating
                                # that result as the lookup's scalar formal merges all
                                # unrelated callers and corrupts numeric IDs/thresholds.
                                self.connect([self.variable(name, formal)], self.values(source_id, function, actual), bidirectional=False)
                        elif name in self.locals[function] or name in self.globals:
                            self.require(source_id, function, node.name, "indirect function-variable call")
                        indices = []
                        prefix = [_integer(arg) for arg in args]
                        if name == "sys_2D" and len(args) >= 4 and prefix[0] == 3 and prefix[1] in _CALLBACK_GROUPS:
                            indices = [3]
                        elif name == "sys_11" and len(args) >= 2:
                            indices = [1]
                        elif name in {"callFunc", "callFunc2", "callFunc3", "set_main"} and args:
                            indices = [0]
                        elif name == "sys_1" and len(args) >= 4:
                            if tuple(prefix[:2]) in _SYS1_CALLBACKS or prefix[:3] == [0x10001, 0, 1]:
                                indices = [3]
                        elif name == "sys_2" and len(args) >= 3 and prefix[0] == 0 and prefix[1] in _SYS2_SLOTS:
                            indices = [2]
                        for index in indices:
                            self.require(source_id, function, args[index], f"{name} callback argument {index}", name, index, prefix[:index])
        reached = set(self.seeds)
        reasons = dict(self.seeds)
        pending = deque(reached)
        while pending:
            key = pending.popleft()
            for neighbor in self.graph[key]:
                if neighbor not in reached:
                    reached.add(neighbor)
                    reasons[neighbor] = reasons[key]
                    pending.append(neighbor)
        return reached, reasons


def _annotate_lines(source: str, changed_lines: set[int]) -> str:
    lines = source.splitlines(keepends=True)
    newline = "\r\n" if "\r\n" in source else "\n"
    output = []
    in_existing_block = False
    in_new_block = False
    indent = ""
    for number, line in enumerate(lines, 1):
        existing_start = "// AI decision" in line
        existing_end = "// End, origin is" in line
        changed = number in changed_lines and not in_existing_block and not existing_start
        if in_new_block and (not changed or existing_start):
            output.append(indent + "// End, origin is AI-assisted MSC edit; MBON function-reference relocation." + newline)
            in_new_block = False
        if changed and not in_new_block:
            indent = re.match(r"[ \t]*", line).group(0)
            output.extend(indent + comment + newline for comment in (
                "// AI decision (2026-10-31): Relocate MBON MSC callback references.",
                "// sys_2D/sys_11 and indirect-call flows require function symbols after code grows.",
                "// Original entries identify this unit's callbacks; scalar IDs and thresholds stay numeric.",
                "// Origin: AI-assisted MSC edit; original MBON entry table and callback dataflow.",
            ))
            in_new_block = True
        output.append(line)
        if existing_start:
            in_existing_block = True
        if existing_end:
            in_existing_block = False
    if in_new_block:
        if output and not output[-1].endswith("\n"):
            output.append(newline)
        output.append(indent + "// End, origin is AI-assisted MSC edit; MBON function-reference relocation." + newline)
    return "".join(output)


def symbolize_function_refs(source: str, original_binary: bytes,
                            original_source: str) -> tuple[str, list[dict]]:
    """Replace only original-entry literals reached by proven callback flows.

    Records have kind ``reference`` or ``unresolved``. Lines and columns refer
    to the input source, before inserted audit comments. No files are written.
    """
    original_tree = _parse(original_source)
    current_tree = _parse(source)
    offsets = _offsets(original_binary, original_tree)
    missing = set(offsets) - {node.decl.name for node in _functions(current_tree)}
    if missing:
        raise ValueError(f"Current MSC source is missing original functions: {sorted(missing)}")
    by_offset = {offset: name for name, offset in offsets.items()}
    flow = _ReferenceFlow([original_source, source], [original_tree, current_tree])
    reached, reasons = flow.analyze()
    records = []
    edits = []
    changed_lines = set()
    for key, literal in flow.literals.items():
        if literal["source_id"] != 1 or key not in reached or literal["value"] in {0, 0xFFFFFFFF}:
            continue
        record = {field: value for field, value in literal.items() if field not in {"source_id", "position", "value"}}
        record["reason"] = reasons[key]
        symbol = by_offset.get(literal["value"])
        if symbol is None:
            record["kind"] = "unresolved"
            record["reason"] += "; non-null constant is not an original function entry"
        else:
            position = literal["position"]
            match = _INTEGER.match(source, position)
            if match is None or match.group(0) != literal["old"]:
                raise ValueError(f"MSC literal coordinate mismatch at {record}")
            record.update(kind="reference", symbol=symbol)
            edits.append((position, match.end(), symbol))
            changed_lines.add(literal["line"])
        records.append(record)
    for key, issue in flow.unsupported.items():
        if key in reached and issue["source_id"] == 1:
            records.append({field: value for field, value in issue.items() if field != "source_id"} | {"kind": "unresolved"})
    for start, end, replacement in sorted(set(edits), reverse=True):
        source = source[:start] + replacement + source[end:]
    records.sort(key=lambda record: (record["line"], record.get("column", 0)))
    return _annotate_lines(source, changed_lines), records
