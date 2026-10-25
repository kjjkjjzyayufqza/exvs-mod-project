"""Write the committed metadata catalog of an MBON native class dump.

Reads the local `index.json` of tools/mbon_native_dump.py (decompiled listings stay local) and
writes metadata only: one row per class with its kind, first base, typeinfo and primary vtable
addresses, slot count, number of slots the class implements, number of functions it owns and
the listing file inside the local dump; plus the class count per family.

Usage: python tools/mbon_native_catalog.py <local dump dir>/index.json docs/mbon-native/class-catalog.tsv
"""
import json
import sys
from collections import Counter
from pathlib import Path

COLUMNS = ("class", "kind", "base", "typeinfo", "vtable", "slots", "ownSlots", "ownedFunctions", "file")


def rows(index: dict) -> list[tuple]:
    out = []
    for c in index["classes"]:
        vt = c["vtables"][0] if c["vtables"] else None
        out.append((c["class"], c["kind"], c["bases"][0] if c["bases"] else "", c["typeinfo"],
                    vt["ea"] if vt else "", vt["slotCount"] if vt else 0, len(vt["ownSlots"]) if vt else 0,
                    len(c["owned"]), c["file"]))
    return sorted(out)


def main(argv: list[str]) -> None:
    if len(argv) != 2:
        raise SystemExit(__doc__)
    index = json.loads(Path(argv[0]).read_text(encoding="utf-8"))
    table = rows(index)
    out = Path(argv[1])
    out.parent.mkdir(parents=True, exist_ok=True)
    lines = ["\t".join(COLUMNS)] + ["\t".join(str(v) for v in row) for row in table]
    out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    families = Counter(row[-1].split("/")[1] for row in table)
    print(f"{len(table)} classes -> {out}")
    for family, count in families.most_common():
        print(f"  {family}: {count}")


if __name__ == "__main__":
    main(sys.argv[1:])
