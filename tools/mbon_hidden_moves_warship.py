"""Expose MBON warship command inputs through directional player chords.

The native input reader owns global25 (held), global159 (pressed), and
global197 (released).  Translate the held chord before its original edge
calculation; the original weapon comparators, timers, form gates and cleanup
remain the owners of ENTER/ACTIVE/EXIT/INTERRUPT/RESPAWN.  No action, motion,
projectile, ammo, model or function-pointer resource is added by this patch.
"""

from __future__ import annotations

import re


_FUNCTION = re.compile(r"^(?:void|int) (\w+)\(([^\n]*)\)\n\{", re.MULTILINE)
_CALL = re.compile(r"\b(func_\d+)\(([^;\n()]*)\)")
_LITERAL = re.compile(r"(?:0x[0-9a-fA-F]+|\d+)$")
_EDGE = "    global159 = ~global229 & global25;"
_MARKER = "MBON directional warship command aliases"

# Native low-level chords, proven by func_79/func_284 in these same scripts:
# A=shot(0x10), B=melee(0x20), C=jump(0x40): AB=sub, AC=special shot, BC=special melee.
_CHORDS = [
    (button, chord, direction, direction_name)
    for button, chord in (("Special melee", 0x60), ("Sub shot", 0x30), ("Special shot", 0x50))
    for direction, direction_name in ((8, "Forward"), (4, "Back"), (2, "Left"), (1, "Right"))
]


def _functions(source: str) -> dict[str, tuple[str, str]]:
    matches = list(_FUNCTION.finditer(source))
    return {
        match.group(1): (
            match.group(2),
            source[match.start() : matches[i + 1].start() if i + 1 < len(matches) else len(source)],
        )
        for i, match in enumerate(matches)
    }


def _trigger_codes(source: str) -> tuple[dict[int, set[str]], list[str]]:
    """Trace literal trigger arguments through the existing unit wrappers."""
    functions = _functions(source)
    comparators = {
        name
        for name, (_, body) in functions.items()
        if "0xfffffeff" in body
        and re.search(r"return var\d+ == var\d+;", body)
        and re.search(r"global\d+ & 0xfffffeff", body)
    }
    if len(comparators) != 1:
        raise ValueError(f"Expected one native warship command comparator, got {comparators}")

    # Each entry says which arguments are input requests, including helpers such
    # as Adrastea's eight-request selector and its two-stage barrage wrapper.
    request_args = {name: {0} for name in comparators}
    unit_functions = {
        name: body
        for name, (_, body) in functions.items()
        if name.startswith("func_") and int(name[5:]) >= 760
    }
    for name, body in unit_functions.items():
        for match in re.finditer(r"global159 & arg(\d+)", body):
            request_args.setdefault(name, set()).add(int(match.group(1)))

    changed = True
    while changed:
        changed = False
        for caller, body in unit_functions.items():
            for call in _CALL.finditer(body):
                callee, args_text = call.groups()
                if callee == caller:
                    continue
                args = [value.strip() for value in args_text.split(",")]
                for index in tuple(request_args.get(callee, ())):
                    if index >= len(args):
                        continue
                    argument = re.fullmatch(r"arg(\d+)", args[index])
                    if argument:
                        mapped = int(argument.group(1))
                        slots = request_args.setdefault(caller, set())
                        if mapped not in slots:
                            slots.add(mapped)
                            changed = True

    codes: dict[int, set[str]] = {}
    for caller, body in unit_functions.items():
        for call in _CALL.finditer(body):
            callee, args_text = call.groups()
            args = [value.strip() for value in args_text.split(",")]
            for index in request_args.get(callee, ()):
                if index >= len(args) or not _LITERAL.fullmatch(args[index]):
                    continue
                value = int(args[index], 0)
                if value:
                    codes.setdefault(value, set()).add(f"{caller} -> {callee}")
    return codes, sorted(comparators)


def patch_unit(uid: int, source: str, action_table: bytes) -> dict:
    """Return a source-only input patch; building/deployment belongs to caller."""
    if uid not in range(60011, 60102, 10):
        raise ValueError(f"Not a target MBON warship: {uid}")
    original_source = source
    source = source.replace("\r\n", "\n")
    if _MARKER in source:
        raise ValueError("Warship aliases already present; use the original source baseline")
    functions = _functions(source)
    input_body = functions.get("func_104", ("", ""))[1]
    if input_body.count(_EDGE) != 1 or "global197 = ~global25 & global229;" not in input_body:
        raise ValueError("Native held/pressed/released input reader differs from audited source")

    codes, comparators = _trigger_codes(source)
    hidden = {code: owners for code, owners in codes.items() if code >= 0x100}
    # Archangel's separate internal action request is outside the chord
    # comparator. Reuse a synthetic input bit with no vanilla reader in this
    # target, and leave all of its original safety gates in place.
    archangel_internal = "global22 & 0x20000000 && global698 == 0"
    if uid == 60071:
        if source.count(archangel_internal) != 1:
            raise ValueError("Archangel independent action gate differs from audited source")
        if re.search(r"global(?:25|159)\s*&\s*0x20000000", source):
            raise ValueError("Archangel synthetic input bit already has a vanilla reader")
        hidden[0x20000000] = {"func_826 -> func_138(func_1011, 1, 2, 0x1c)"}

    if len(hidden) > len(_CHORDS):
        raise ValueError(f"{uid}: {len(hidden)} requests exceed {len(_CHORDS)} player chords")

    bindings = []
    branches = []
    for index, (code, owners) in enumerate(sorted(hidden.items())):
        button, chord, direction, direction_name = _CHORDS[index]
        branches.extend(
            [
                f"        {'if' if index == 0 else 'else if'} "
                f"((global25 & 0x70) == {hex(chord)} && (global25 & 0xf) == {hex(direction)})",
                "        {",
                f"            global25 = (global25 & 0xffffff8f) | {hex(code)};",
                "        }",
            ]
        )
        bindings.append(
            {
                "button": f"{direction_name} + {button}",
                "target": f"native request {hex(code)}: {', '.join(sorted(owners))}",
                "reason": "AI/command-only input alias; native action gates, cooldown and cleanup retained",
                "request": code,
                "added": True,
            }
        )

    if branches:
        block = "\n".join(
            [
                f"    // AI decision (2026-10-31): {_MARKER}.",
                "    // global25 is held input; translate before global159/global197 edge derivation.",
                "    // Existing command inputs keep priority. Native weapon handlers own timers and cleanup.",
                "    // Origin: AI-assisted MSC edit; same-unit func_104 and native command comparator audit.",
                "    if ((global25 & 0x1f00) == 0)",
                "    {",
                *branches,
                "    }",
                "    // End, origin is AI-assisted MSC edit; MBON warship player input aliases.",
                "",
            ]
        )
        source = source.replace(_EDGE, block + _EDGE, 1)

    if uid == 60071:
        source = source.replace(
            f"    else if ({archangel_internal})\n    {{\n"
            "        if (!(global25 & 0x100))\n        {\n"
            "            func_138(func_1011, 0x1, 0x2, 0x1c);\n        }\n    }",
            "    // AI decision (2026-10-31): expose Archangel's existing independent action request.\n"
            "    // global159 is the one-frame edge of the directional alias; global698 still blocks conflicts.\n"
            "    // Origin: AI-assisted MSC edit; original func_826 to func_1011 lifetime audit.\n"
            "    else if (((global22 & 0x20000000) || (global159 & 0x20000000)) && global698 == 0)\n"
            "    {\n        if (!(global25 & 0x100))\n        {\n"
            "            func_138(func_1011, 0x1, 0x2, 0x1c);\n        }\n    }\n"
            "    // End, origin is AI-assisted MSC edit; Archangel original action request alias.",
            1,
        )
        if archangel_internal in source:
            raise ValueError("Archangel action gate patch did not match")

    native = ", ".join(hex(code) for code in sorted(codes) if code < 0x100)
    notes = [
        f"Source evidence: native comparator {', '.join(comparators)}; original physical requests: {native or 'none'}.",
        "Neutral native chords remain available; directional special melee/sub shot/special shot select the new aliases.",
        "Input ownership: func_104 rebuilds held/pressed/released every tick; no additional persistent state.",
        "Lifecycle: original weapon/form handlers retain entry guards, active timers, natural exit, interrupt cleanup and initialization.",
        "Resource proof: every alias targets a literal request already passed to an existing handler in this same source; no new assets or callbacks.",
        "Static source analysis only; player behavior requires the scoped in-game run.",
    ]
    if not hidden:
        source = original_source
        notes.append("No command-only request found: existing reachable attack chords are retained without an MSC edit.")
    return {
        "source": source,
        "action_table": action_table,
        "bindings": bindings,
        "notes": notes,
        "unresolved": [],
    }
