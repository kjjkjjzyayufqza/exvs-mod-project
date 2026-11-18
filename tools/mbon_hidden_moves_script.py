"""Audit MBON script-owned player inputs without treating combo rows as AI moves.

The 70xxx command templates use button 7 for sub shot and button 6 for
boost-dash melee.  Rows with command 31/type 20 are normally linked melee
continuations, rather than independent AI attacks.  Dynamic enable writes are
intentionally excluded from initialization discovery.
"""

from __future__ import annotations

import re
from collections import defaultdict


_NUMBER = r"(?:0x[0-9a-fA-F]+|\d+)"
_DEFINITION = re.compile(r"^(?:void|int|float)\s+(func_\d+|main)\([^)]*\)\s*\{", re.MULTILINE)
_TABLE_WRITE = re.compile(
    rf"sys_2D\(0x3,\s*({_NUMBER}),\s*({_NUMBER}),\s*({_NUMBER})\);"
)
_BUTTONS = {
    0: "Shot", 1: "Melee", 2: "Forward + Melee", 3: "Left + Melee",
    4: "Right + Melee", 5: "Back + Melee", 6: "BD + Melee",
    7: "Sub shot", 8: "Special shot", 9: "Special melee", 10: "Burst",
    11: "Shot charge", 12: "Melee charge", 13: "Special charge",
}
_DIRECTIONS = {
    0: "", 1: "Right + ", 2: "Left + ", 3: "Left/Right + ",
    4: "Back + ", 8: "Forward + ", 12: "Forward/Back + ",
    15: "Any direction + ",
}


def _end_of_block(source: str, opening: int) -> int:
    depth = 0
    for position in range(opening, len(source)):
        if source[position] == "{":
            depth += 1
        elif source[position] == "}":
            depth -= 1
            if depth == 0:
                return position + 1
    raise ValueError("Unbalanced MSC function body")


def _functions(source: str) -> dict[str, str]:
    return {
        match.group(1): source[match.start():_end_of_block(source, match.end() - 1)]
        for match in _DEFINITION.finditer(source)
    }


def _slot_bindings(functions: dict[str, str]) -> tuple[list[dict], list[str], list[str]]:
    initializers = []
    for name, body in functions.items():
        writes = list(_TABLE_WRITE.finditer(body))
        # Runtime ammo/form writers only change column zero.  A real table
        # initializer writes the complete first slot, including its command.
        if any(int(m[1], 0) == 13 and int(m[2], 0) == 1 for m in writes):
            initializers.append((name, body, writes))
    if not initializers:
        return [], [], []
    name, _, writes = max(initializers, key=lambda item: len(item[2]))
    slots: dict[int, dict[int, int]] = defaultdict(dict)
    for match in writes:
        row, column, value = (int(value, 0) for value in match.groups())
        if row >= 13:
            slots[row - 12][column] = value
    slots = {slot: row for slot, row in slots.items() if 1 in row and 3 in row}
    selectors = [
        (selector_name, body)
        for selector_name, body in functions.items()
        if "global81 & var1" in body and "0xd + var3" in body
    ]
    bindings, unresolved = [], []
    if not selectors:
        unresolved.append("Weapon table has no recognized native player selector")
    for selector_name, body in selectors:
        limits = re.findall(rf"while\s*\(var3\s*<\s*({_NUMBER})\)", body)
        if not limits or any(int(limit, 0) < max(slots) for limit in limits):
            unresolved.append(f"{selector_name}: input loop does not cover every initialized slot")
    for slot, row in sorted(slots.items()):
        command, direction, action = row[1], row.get(2, 0), row[3]
        target = f"weapon slot {slot} / action type {action}"
        if command == 31:
            parents = [
                parent for parent, parent_row in slots.items()
                if slot in [parent_row.get(column) for column in range(14, 18)]
            ]
            if action == 20 and parents:
                button = "Melee follow-up from slot " + ", ".join(map(str, parents))
                reason = "existing linked melee continuation; native parent columns 14..17 select this row"
            else:
                unresolved.append(f"{target}: unbound command 31 has no recognized parent continuation")
                button, reason = "Unbound", "unresolved command 31; no speculative direct action entry"
        else:
            button = _DIRECTIONS.get(direction, f"Direction mask {direction:#x} + ")
            button += _BUTTONS.get(command, f"Command {command}")
            reason = "existing initialized player input; native dynamic ammo/form gates preserved"
            if command not in _BUTTONS:
                unresolved.append(f"{target}: unsupported player command {command}")
        if row.get(0, 0) == 0:
            unresolved.append(f"{target}: disabled at initialization; resource/owner audit required")
        bindings.append({
            "button": button, "target": target, "reason": reason, "hidden": False,
            "slot": slot, "command": command, "direction": direction,
            "initializer": name, "enabled_at_init": row.get(0, 0) == 1,
        })
    notes = [
        "Native command bits: sub shot=0x80 (command 7), special shot=0x100 (command 8), special melee=0x200 (command 9); 0x40 is BD melee.",
        "Only complete initialization rows were audited; later enable=0 writes remain native ammo/form state.",
        "ENTER/ACTIVE/EXIT/INTERRUPT/RESPAWN owners, resources, timers and follow-up inheritance remain unchanged.",
    ]
    return bindings, notes, unresolved


def _direct_value(node, command: int | None, direction: int, companion_mask: int = 0) -> int | None:
    """Evaluate input-only terms; leave native state and helper calls unknown."""
    from pycparser import c_ast

    if isinstance(node, c_ast.Constant):
        try:
            return int(node.value.rstrip("uUlL"), 0)
        except ValueError:
            return None
    if isinstance(node, c_ast.ID):
        if node.name != "global81":
            return None
        if command is None:
            return 0
        if command == 1:
            return 0x2 | {0: 0, 8: 0x4, 2: 0x8, 1: 0x10, 4: 0x20}[direction] | companion_mask
        if command == 6:
            return 0x2 | 0x4 | 0x40 | companion_mask
        return (1 << command) | companion_mask
    if isinstance(node, c_ast.UnaryOp) and node.op == "!":
        value = _direct_value(node.expr, command, direction, companion_mask)
        return None if value is None else int(not value)
    if not isinstance(node, c_ast.BinaryOp):
        return None
    if node.op == "&":
        for variable, mask_node in ((node.left, node.right), (node.right, node.left)):
            if isinstance(variable, c_ast.ID) and variable.name == "global25":
                mask = _direct_value(mask_node, command, direction, companion_mask)
                if mask is not None and 0 <= mask <= 0xF:
                    return direction & mask
    left = _direct_value(node.left, command, direction, companion_mask)
    right = _direct_value(node.right, command, direction, companion_mask)
    if node.op == "&&":
        if left == 0 or right == 0:
            return 0
        return None if left is None or right is None else 1
    if node.op == "||":
        if (left is not None and left != 0) or (right is not None and right != 0):
            return 1
        return None if left is None or right is None else 0
    if left is None or right is None:
        return None
    operations = {
        "&": lambda: left & right, "|": lambda: left | right, "^": lambda: left ^ right,
        "==": lambda: int(left == right), "!=": lambda: int(left != right),
        "<": lambda: int(left < right), "<=": lambda: int(left <= right),
        ">": lambda: int(left > right), ">=": lambda: int(left >= right),
    }
    return operations[node.op]() if node.op in operations else None


def _direct_bindings(functions: dict[str, str]) -> tuple[list[dict], list[str]]:
    """Follow selector branches without turning action-internal calls into inputs."""
    from pycparser import c_ast, c_generator
    from mbon_msc_refs import _parse

    generator = c_generator.CGenerator()
    bindings, unresolved, seen = [], [], set()
    direction_names = {0: "N", 8: "Forward", 4: "Back", 2: "Left", 1: "Right"}
    command_directions = {6: 8}

    def expression(node, expected=True):
        text = generator.visit(node)
        return f"({text})" if expected else f"!({text})"

    def command_masks(node):
        result = set()
        if isinstance(node, c_ast.BinaryOp) and node.op == "&":
            for variable, constant in ((node.left, node.right), (node.right, node.left)):
                if isinstance(variable, c_ast.ID) and variable.name == "global81":
                    value = _direct_value(constant, None, 0)
                    if value is not None:
                        result.add(value)
        for _, child in node.children():
            result.update(command_masks(child))
        return result

    def allows(guard, command, direction, companion_mask=0):
        node, expected = guard
        value = _direct_value(node, command, direction, companion_mask)
        return value is None or bool(value) == expected

    def native_condition(node):
        if isinstance(node, c_ast.FuncCall):
            return True
        if isinstance(node, c_ast.ID) and node.name not in ("global81", "global25"):
            return True
        if isinstance(node, c_ast.BinaryOp) and node.op == "&":
            for variable, constant in ((node.left, node.right), (node.right, node.left)):
                if isinstance(variable, c_ast.ID) and variable.name == "global25":
                    mask = _direct_value(constant, None, 0)
                    if mask is None or mask & ~0xF:
                        return True
        return any(native_condition(child) for _, child in node.children())

    for name, body in functions.items():
        if name == "main" or int(name.split("_")[1]) <= 700 or "func_138(" not in body:
            continue
        # Keep the existing direct-selector discovery boundary; do not trace callees.
        if not re.search(r"if\s*\([^\n]*global81", body):
            continue
        function = _parse(body).ext[0]

        def record(call, guards):
            args = call.args.exprs if call.args is not None else []
            if len(args) < 2 or not isinstance(args[0], c_ast.ID) or not re.fullmatch(r"func_\d+", args[0].name):
                return
            masks = set().union(*(command_masks(node) for node, _ in guards)) if guards else set()
            # func_184 can pair each allowed input bit with bit+14. These
            # companions require native filtering state; they are not new keys.
            logical_bits = {bit - 14 if 14 <= bit <= 27 else bit
                            for bit in range(32) if any(mask & (1 << bit) for mask in masks)}
            commands = sorted({1 if bit in (1, 2, 3, 4, 5) else bit for bit in logical_bits})
            companion_tests = 0
            for input_mask in masks:
                companion_tests |= input_mask & 0xFFFC000
            for command in commands:
                variants = defaultdict(list)
                for direction in direction_names:
                    if command in command_directions and direction != command_directions[command]:
                        continue
                    base = _direct_value(c_ast.ID("global81"), command, direction)
                    tested_companions = (base << 14) & companion_tests
                    companion_bits = [1 << bit for bit in range(14, 28) if tested_companions & (1 << bit)]
                    for subset in range(1 << len(companion_bits)):
                        companion = sum(bit for index, bit in enumerate(companion_bits) if subset & (1 << index))
                        if not all(allows(guard, command, direction, companion) for guard in guards):
                            continue
                        # An excluded previous command is not a positive input gate.
                        if not any(allows(guard, command, direction, companion) and not allows(guard, None, direction) for guard in guards):
                            continue
                        variants[companion].append(direction)
                for companion, options in variants.items():
                    button = _BUTTONS.get(command, f"Command bit {1 << command:#x}")
                    if command not in command_directions and len(options) != len(direction_names):
                        button = "/".join(direction_names[value] for value in options) + " + " + button
                    native = [expression(node, expected) for node, expected in guards if native_condition(node)]
                    if companion:
                        native += ["(global80 && global18 == 0)", f"((global54 & {companion >> 14:#x}) == {companion >> 14:#x})"]
                    condition = " && ".join([expression(node, expected) for node, expected in guards]
                                            + (native[-2:] if companion else []))
                    arguments = ", ".join(generator.visit(arg) for arg in args[1:])
                    target = args[0].name
                    key = (name, command, tuple(options), target, arguments, condition)
                    if key in seen:
                        continue
                    seen.add(key)
                    mask = 0
                    for direction in options:
                        mask |= direction
                    bindings.append({
                        "button": button, "target": target,
                        "reason": "existing native player selector; complete branch conditions retained; native state gates preserved",
                        "hidden": False, "selector": name, "command": command,
                        "condition": condition, "arguments": arguments,
                        "direction": options[0] if len(options) == 1 else None,
                        "direction_mask": mask, "directions": options,
                        "other_conditions": native, "native_input_companion": companion,
                    })
                    if command not in _BUTTONS:
                        unresolved.append(f"{name}: input bit {1 << command:#x} is not a recognized player command")

        def walk(node, guards):
            if node is None:
                return [guards]
            if isinstance(node, c_ast.Compound):
                paths = [guards]
                for item in node.block_items or []:
                    paths = [path for active in paths for path in walk(item, active)]
                return paths
            if isinstance(node, c_ast.If):
                return (walk(node.iftrue, guards + [(node.cond, True)])
                        + walk(node.iffalse, guards + [(node.cond, False)]))
            if isinstance(node, c_ast.Return):
                return []
            if isinstance(node, c_ast.FuncCall) and isinstance(node.name, c_ast.ID) and node.name.name == "func_138":
                record(node, guards)
            elif isinstance(node, (c_ast.For, c_ast.While, c_ast.DoWhile, c_ast.Switch)):
                unresolved.append(f"{name}: control-flow node {type(node).__name__} requires a selector audit")
            return [guards]

        walk(function.body, [])
    return bindings, sorted(set(unresolved))


def patch_unit(uid: int, source: str, action_table: bytes) -> dict:
    """Return source-pinned bindings; change only a proved unreachable entry.

    The current native script cohort has no proved unreachable independent
    command: its command-31 rows are player melee continuations, its runtime
    disabled rows are ammo/form gates, and its independent attacks already use
    physical player commands.  Preserving this source avoids false unlocks.
    """
    if uid in (80034, 80035, 80121) and "global68" in source:
        from mbon_hidden_moves_legacy import patch_unit as patch_legacy

        return patch_legacy(uid, source, action_table)
    functions = _functions(source)
    bindings, notes, unresolved = _slot_bindings(functions)
    if not bindings:
        bindings, unresolved = _direct_bindings(functions)
        notes = [
            "Native player selector audited; ordinary inputs and charge entries retain their existing command paths.",
            "No independently unreachable AI command was proved; no charge shortcuts or action lifecycle changes added.",
        ]
    if not bindings:
        unresolved.append(f"Unit {uid}: no recognized script-owned attack inputs")
    return {
        "source": source, "action_table": action_table, "bindings": bindings,
        "notes": notes, "unresolved": sorted(set(unresolved)),
    }
