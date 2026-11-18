# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Expose existing MBON B4AC commands without replacing their action lifecycle."""

from __future__ import annotations

import re
import struct


_BUTTON_NAMES = {
    0: "Shot", 1: "Melee", 6: "BD melee", 9: "Special-melee",
    7: "Sub-shot", 8: "Special-shot", 10: "Awakening",
    11: "Shot CS", 12: "Melee CS", 13: "Special charge (input unconfirmed)",
    14: "Special-melee", 15: "Sub-shot", 16: "Special-shot",
}
_DIRECTION_NAMES = {0: "Default", 1: "Right", 2: "Left", 3: "Left/Right", 4: "Back", 8: "Forward", 12: "Forward/Back", 15: "Any direction"}
_COMMANDS = (9, 7, 8, 0, 1, 10)
_DIRECTIONS = (0, 8, 4, 2, 1)
_PAGE_BITS = (0, 0x10000, 0x20000, 0x40000)


def _native_button(command: int) -> int:
    # MBON 0x803e91 handles 300 before the normal modulo/shift branch.
    return 13 if command == 300 else command % 100


def _command_metadata(command: int, slot: int) -> dict:
    button = _native_button(command)
    result = {"native_command": command, "native_button": button}
    if command >= 100 or button == 13:
        result.update(native_charge_level=command // 100 + 1, charge_slot=slot)
    if button == 13 or command >= 100 and button in (11, 12):
        result.update(input_uncertain=True, input_uncertainty="Native charge condition and physical slot owner require in-game confirmation.")
    return result


def _label(command: int, lever: int, *, neutral_only: bool = False) -> str:
    button = _native_button(command)
    name = _BUTTON_NAMES.get(button, f"Command {command}")
    if command >= 100 and button in (11, 12):
        name += " (extra native charge condition)"
    direction = "N" if neutral_only and lever == 0 else _DIRECTION_NAMES.get(lever, hex(lever))
    return f"{direction} + {name}"


def _table(data: bytes) -> tuple[int, int, list[list[int]]]:
    if len(data) < 0x2C or data[:4] != bytes.fromhex("b4acacaf"):
        raise ValueError("Not a big-endian MBON B4AC action table")
    count, columns = struct.unpack_from(">II", data, 0x20)
    if not count or columns == 0:
        return count, columns, []
    if columns not in (66, 113, 128) or 0x2C + count * columns * 4 > len(data):
        raise ValueError(f"Invalid MBON B4AC dimensions {count} x {columns}")
    rows = [list(struct.unpack_from(f">{columns}I", data, 0x2C + row * columns * 4)) for row in range(count)]
    return count, columns, rows


def _occupied(rows: list[list[int]]) -> set[tuple[int, int]]:
    result = set()
    for row in rows[1:]:
        command, direction = row[3], row[4]
        button = _native_button(command)
        if button not in _BUTTON_NAMES or command == 400 or direction >= 100 or row[0x0A] == 0x27:
            continue
        if direction == 0:
            # Native 0x804deb skips the direction gate when this value is zero.
            result.update((button, bit) for bit in _DIRECTIONS)
        elif direction <= 15:
            result.update((button, bit) for bit in (1, 2, 4, 8) if direction & bit)
    return result


def _block(body: str, title: str) -> str:
    return (
        f"// AI decision (2026-10-31): {title}\n"
        "// Origin: AI-assisted MSC edit; MBON B4AC player command adapter.\n"
        + body
        + "\n// End, origin is AI-assisted MSC edit; MBON B4AC player command adapter."
    )


def _page_source(source: str, page_count: int) -> str:
    """Add isolated page state; the original command checker owns all action gates."""
    if page_count not in (1, 2, 3):
        raise ValueError(f"Unsupported hidden page count {page_count}")
    call = re.compile(r"(?P<indent> +)(?P<result>var\d+) = sys_74\(0x3, global81, global25, global157, (?P<rest>[^;\n]+)\);")
    matches = list(call.finditer(source))
    if len(matches) != 1:
        raise ValueError(f"Expected one MBON player command checker, found {len(matches)}")
    match = matches[0]
    indent = match["indent"]
    native_state, native_disabled, native_suppressed = match["rest"].rsplit(", ", 2)
    headers = list(re.finditer(r"^(?:void|int|float) \w+\([^\n]*\)\s*\{", source, re.MULTILINE))
    owner = next(i for i, header in enumerate(headers) if header.start() <= match.start() < (headers[i + 1].start() if i + 1 < len(headers) else len(source)))
    start = headers[owner].start()
    end = headers[owner + 1].start() if owner + 1 < len(headers) else len(source)
    selector = source[start:end]
    submissions = list(re.finditer(rf"(?P<indent> +)(?P<callee>func_\d+)\({match['result']}, (?P<order>var\d+)\);", selector))
    if len(submissions) != 1:
        raise ValueError(f"Expected one selected-row submission, found {len(submissions)}")
    submission = submissions[0]
    command_read = rf"{submission['order']} = func_\d+\({match['result']}, 0x3\) % 0x64;"
    if re.search(command_read, selector) is None:
        raise ValueError("Selected-row order type is not the native f03 modulo result")
    submit_body = (
        "// Native func_138 stores this argument in global82, then global4.\n"
        "// Virtual checker buttons must not enter that original order-type chain.\n"
        f"{submission['callee']}({match['result']}, mbon_hidden_native_order_type({submission['order']}));"
    )
    replacement = "\n".join(submission['indent'] + line for line in _block(submit_body, "Restore physical command types before native action submission.").splitlines())
    # The submission is later than the syscall, so the original syscall offsets stay valid.
    source = source[:start + submission.start()] + replacement + source[start + submission.end():]
    controls = [(8, 1), (4, 2), (2, 3), (1, 0)]
    controls = [(direction, page) for direction, page in controls if page == 0 or page <= page_count]
    if page_count == 3:
        direction_gate = "(global25 & 0xf) != 0"
    else:
        direction_gate = "(" + " || ".join(f"(global25 & 0xf) == {direction:#x}" for direction, _ in controls) + ")"
    control_body = []
    for i, (direction, page) in enumerate(controls):
        condition = f"if ((global25 & {direction:#x}) != 0)" if i == 0 else ("else" if page == 0 else f"else if ((global25 & {direction:#x}) != 0)")
        control_body.extend(["    " + condition, "    {", f"        mbon_hidden_command_page = {page:#x};", "    }"])
    body = (
        "// global81 is the native command input; global25 contains the lever.\n"
        "// Select a page before checking commands, without entering or ending an action.\n"
        f"if ((global81 & 0x400) != 0 && {direction_gate})\n"
        "{\n"
        + "\n".join(control_body) + "\n"
        "    return;\n"
        "}\n"
        "// MBON 0x8036f0: argument 2 is direction, argument 3 contributes conditions.\n"
        "// Virtual button bits isolate hidden pages; translate the native disable masks too.\n"
        f"{match['result']} = sys_74(0x3, mbon_hidden_translate_buttons(global81), mbon_hidden_input_direction(), mbon_hidden_input_condition(), {native_state}, mbon_hidden_translate_buttons({native_disabled}), mbon_hidden_translate_buttons({native_suppressed}));"
    )
    source = source[:match.start()] + "\n".join(indent + line for line in _block(body, "Select native B4AC hidden-command pages.").splitlines()) + source[match.end():]
    reset = re.search(r"(?P<indent> +)global81 = 0;", source)
    if reset is None:
        raise ValueError("MBON initializer has no global81 reset")
    insert = "\n" + "\n".join(reset["indent"] + line for line in _block("mbon_hidden_command_page = 0;", "Reset command page in the original initializer; respawn scheduling remains unverified.").splitlines())
    source = source[:reset.end()] + insert + source[reset.end():]
    first_function = re.search(r"^(?:void|int|float) \w+\([^\n]*\)\s*\{", source, re.MULTILINE)
    if first_function is None:
        raise ValueError("No MSC function body found")
    declaration = _block("int mbon_hidden_command_page;", "Own the input page independently of action state.") + "\n"
    source = source[:first_function.start()] + declaration + source[first_function.start():]
    page_masks = "\n".join(f"    if (mbon_hidden_command_page == {page:#x})\n    {{\n        return {_PAGE_BITS[page]:#x};\n    }}" for page in range(1, page_count + 1))
    helper = "int mbon_hidden_page_mask()\n{\n" + page_masks + "\n    return 0;\n}\n" + """

int mbon_hidden_native_order_type(int checker_command)
{
    if (checker_command == 0xe)
    {
        return 0x9;
    }
    if (checker_command == 0xf)
    {
        return 0x7;
    }
    if (checker_command == 0x10)
    {
        return 0x8;
    }
    return checker_command;
}

int mbon_hidden_translate_buttons(int raw_buttons)
{
    int translated_buttons;
    if (mbon_hidden_command_page == 0)
    {
        return raw_buttons;
    }
    // MBON 0x803f6d excludes only command 400/31 and archetype 39.
    // Commands 14..16 therefore use disjoint input bits accepted by the native checker.
    translated_buttons = raw_buttons & 0x400;
    if ((raw_buttons & 0x200) != 0)
    {
        translated_buttons |= 0x4000;
    }
    if ((raw_buttons & 0x80) != 0)
    {
        translated_buttons |= 0x8000;
    }
    if ((raw_buttons & 0x100) != 0)
    {
        translated_buttons |= 0x10000;
    }
    return translated_buttons;
}

int mbon_hidden_input_direction()
{
    if (mbon_hidden_command_page == 0)
    {
        return global25;
    }
    if ((global25 & 0xf) == 0)
    {
        return 0x20;
    }
    return global25 & 0xf;
}

int mbon_hidden_input_condition()
{
    if (mbon_hidden_command_page == 0)
    {
        return global157;
    }
    // Clear buffered low-direction conditions: native f04 tests are any-bit AND.
    // The direction word has no page tag, so a tag cannot bypass the lever gate.
    return mbon_hidden_page_mask();
}"""
    return source.rstrip() + "\n" + _block(helper, "Return the current command-page condition without touching lifecycle state.") + "\n"


def _patch_unit(uid: int, source: str, action_table: bytes, action_column: int, allow_pages: bool) -> dict:
    count, columns, rows = _table(action_table)
    result = {"source": source, "action_table": action_table, "bindings": [], "notes": [], "unresolved": []}
    if not rows:
        return result
    # f30..f39 are the complete native derivation range, not just its first two cells.
    derived = {value for row in rows for value in row[0x30:0x3A] if value not in (0, 0xFFFFFFFF)}
    hidden = []
    for index, row in enumerate(rows[1:], 1):
        command, lever, action = row[3], row[4], row[action_column]
        if lever >= 100 or (command in (31, 400) and action not in derived and row[0x0A] != 0x27):
            hidden.append(index)
        elif command not in (31, 400) and _native_button(command) in _BUTTON_NAMES:
            result["bindings"].append({"button": _label(command, lever), "target": f"row {index} / action 0x{action:08x}", "reason": "Existing native input row; direction zero is a default without a direction gate. Form, ammo and native state gates are preserved.", "hidden": False, "row": index, "command": command, "lever": lever, "page": 0, **_command_metadata(command, row[8])})
    if not hidden:
        result["notes"].append(f"Scanned {count - 1} action rows; non-inputtable rows are reached by existing native derivation links.")
        return result
    occupied = _occupied(rows)
    free = [(command, direction) for command in _COMMANDS for direction in _DIRECTIONS if (command, direction) not in occupied]
    paged = len(hidden) > len(free)
    if paged:
        if not allow_pages:
            raise ValueError(f"Unit {uid}: legacy hidden commands exceed unoccupied input capacity; native paging ABI is required")
        page_count = (len(hidden) + 14) // 15
        if page_count > 3:
            raise ValueError(f"Unit {uid}: {len(hidden)} commands exceed three complete input pages")
        assignments = [(page, command, direction) for page in range(1, page_count + 1) for command in (14, 15, 16) for direction in _DIRECTIONS]
        result["source"] = _page_source(source, page_count)
        result["page_count"] = page_count
        page_controls = "Forward+Awakening selects page 1; "
        if page_count >= 2:
            page_controls += "Back+Awakening selects page 2; "
        if page_count >= 3:
            page_controls += "Left+Awakening selects page 3; "
        page_controls += "Right+Awakening restores page 0. "
        if page_count == 1:
            page_controls += "Back/Left+Awakening are not intercepted and continue to the native checker. "
        result["notes"].append(page_controls + "Hidden pages replace ordinary Shot/Melee/BD/CS input with three virtual skill buttons; return to page 0 for ordinary inputs. Virtual buttons are restored to physical order types 9/7/8 before action submission. Neutral Awakening remains passed to native gates, not guaranteed usable. Initialization clears the page; respawn behavior is unverified. Page changes do not directly reset active action state. Native evidence: MBON sys74 0x8036f0, record builder 0x803d49, predicate 0x804c30, comparator 0x7ebe50.")
    else:
        assignments = [(0, command, direction) for command, direction in free]
    output = bytearray(action_table)
    for index, (page, command, direction) in zip(hidden, assignments):
        row = rows[index]
        previous = (row[3], row[4])
        lever = direction if page == 0 else 100 + _PAGE_BITS[page] + (direction or 0x20)
        struct.pack_into(">II", output, 0x2C + index * columns * 4 + 3 * 4, command, lever)
        result["bindings"].append({"button": _label(command, direction, neutral_only=page != 0), "target": f"row {index} / action 0x{row[action_column]:08x}", "reason": f"Added directional alias replacing original command/condition {previous[0]}/{previous[1]:#x}; original physical accessibility was not established. Existing action resources and native enter/tick/exit remain; direct-entry gameplay is unverified.", "hidden": True, "row": index, "command": command, "lever": lever, "page": page, "original_command": previous[0], "original_condition": previous[1], **_command_metadata(command, row[8])})
    result["action_table"] = bytes(output)
    result["notes"].append("Only B4AC input columns 3/4 change; action hashes, callback keys, form/state/air/ammo gates, derived links and all resources retain their current-target values. Runtime reachability remains untested.")
    return result


def patch_unit(uid: int, source: str, action_table: bytes) -> dict:
    """Patch modern MBON 113/128-column tables; preserve every non-input cell."""
    if _table(action_table)[1] == 66:
        raise ValueError("Use patch_legacy_unit for 66-column FB tables")
    return _patch_unit(uid, source, action_table, 0x2E, True)


def patch_legacy_unit(uid: int, source: str, action_table: bytes) -> dict:
    """Patch 66-column FB inputs; its action key is f08, not modern f2E."""
    if _table(action_table)[1] != 66:
        raise ValueError("Expected a 66-column FB action table")
    return _patch_unit(uid, source, action_table, 0x08, False)
