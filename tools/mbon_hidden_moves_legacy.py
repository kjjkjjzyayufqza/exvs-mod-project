"""Inspect the three legacy FB scripts retained in the PS4 MBON roster.

The unused Extreme variants contain generic B4AC consumers, but no local
weapon-row registrations. An empty CPM action table is a missing dependency,
not an AI-only button that can safely be reassigned.
"""

from __future__ import annotations

import re
from typing import Any


def _function(source: str, name: str) -> str:
    match = re.search(rf"(?:void|int) {re.escape(name)}\([^)]*\)\s*\{{", source)
    if match is None:
        return ""
    depth = 1
    end = match.end()
    while end < len(source) and depth:
        depth += (source[end] == "{") - (source[end] == "}")
        end += 1
    return source[match.start():end]


def patch_unit(uid: int, source: str, action_table: bytes) -> dict[str, Any]:
    """Return an input audit without fabricating absent legacy move rows."""
    result: dict[str, Any] = {
        "source": source,
        "action_table": action_table,
        "bindings": [],
        "notes": [],
        "unresolved": [],
        "existing_bindings": [],
    }
    if uid in (80034, 80035):
        consumer = _function(source, "func_729")
        if "sys_74(0x3, global68, global17" not in consumer:
            result["unresolved"].append(
                "Legacy B4AC input consumer differs from the audited func_729; "
                "no input patch applied."
            )
            return result
        literal_rows = [
            int(match.group(1), 0)
            for match in re.finditer(
                r"sys_2D\(0x3, (0x[0-9a-f]+|\d+), "
                r"(?:0x[0-9a-f]+|\d+), (?:0x[0-9a-f]+|\d+)\);",
                source,
            )
            if int(match.group(1), 0) >= 0xF
        ]
        result["notes"].append(
            "Legacy input uses global68 and global17. func_729 selects a "
            "native B4AC row; func_730 submits it through func_141, and "
            "func_731 reads that row's action, motion, and phase parameters. "
            "No lifecycle, resource, or shared-state writes were changed."
        )
        if len(action_table) <= 68 and not literal_rows:
            if uid == 80034:
                result["notes"].append(
                    "Recovery evidence: E:/XB/mbon_mod/tools/legacy_recovery/"
                    "FB_STOCK_Mystic.c and FB_STOCK_Mystic.mscdec.log come "
                    "from original FB EXFB.psarc DATA00.PAC hash 09770A83, "
                    "whose unit metadata identifies 80201. The recovered "
                    "script contains 51 embedded 65-column row payloads and "
                    "1116 functions, while this retained slot has 910 "
                    "functions. Restoring only table registrations would "
                    "omit custom callbacks and their state/resource owners."
                )
            else:
                result["notes"].append(
                    "Recovery evidence: E:/XB/mbon_mod/tools/legacy_recovery/"
                    "MB_pdata_22_11_80311_PATCHB2A97481.PAC and "
                    "MB_PATCH_80311_001.bin through MB_PATCH_80311_010.bin "
                    "are the original MB Dystopia resources for unit 80311. "
                    "Their B4AC has 128 columns and belongs to the modern "
                    "script ABI, rather than this slot's legacy 66-column "
                    "consumer. Its global layout, callbacks, and parameter "
                    "dependencies require an explicit adapter."
                )
            result["unresolved"].append(
                "CPM 010.bin has no action rows and the script has no literal "
                "sys_2D registrations at row 0xf or above. func_712 and "
                "func_713 are empty registration hooks. Missing move/phase "
                "parameter rows must be recovered before player bindings "
                "can be generated; direct generic-handler calls would read "
                "undefined row data."
            )
            result["unresolved"].append(
                "Recovered FB/MB data belongs to a different native unit "
                "slot and does not establish compatibility with this target's "
                "motion, projectile, ammo, callback, and global-state layout. "
                "A whole-script/resource restoration is required; copying "
                "only those recovered rows is not an input-only change. "
                "Original source and CPM data were preserved."
            )
        else:
            from mbon_hidden_moves_b4ac import patch_legacy_unit

            return patch_legacy_unit(uid, source, action_table)
        return result
    if uid == 80121:
        selector = _function(source, "func_722")
        if "global68" not in selector or "func_141(func_750" not in selector:
            result["unresolved"].append(
                "Legacy Big-Rang input selector differs from audited func_722; "
                "no input patch applied."
            )
            return result
        result["existing_bindings"] = [
            {
                "button": "Shoot / Sub Shot / Special Shot / Special Melee",
                "target": "func_754",
                "reason": "Existing native player input in func_722.",
                "hidden": False,
            },
            {
                "button": "Melee (all directions) / Boost Dash Melee",
                "target": "func_750",
                "reason": "Existing native player input in func_722.",
                "hidden": False,
            },
        ]
        result["bindings"] = result["existing_bindings"].copy()
        result["notes"].append(
            "func_722 already maps ordinary player commands to both "
            "implemented attack entries: func_750 melee and func_754 shooting. "
            "No additional AI-only selector entry was found. Existing "
            "initialization, action exit, interrupt, and respawn paths remain "
            "unchanged; no duplicate shortcut was added."
        )
    return result
