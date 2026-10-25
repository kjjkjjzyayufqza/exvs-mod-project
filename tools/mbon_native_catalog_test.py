"""Black-box test of tools/mbon_native_catalog.py on a small synthetic dump index."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parent / "mbon_native_catalog.py"

INDEX = {
    "classes": [
        {"class": "GAM::CDerived", "kind": "si", "bases": ["GAM::CBase"], "typeinfo": "0x20",
         "vtables": [{"ea": "0x200", "addressPoint": "0x210", "offsetToTop": 0, "slotCount": 4,
                      "ownSlots": [{"slot": 3, "ea": "0x900", "name": "GAM::CDerived::vf3"}]}],
         "vptrWrittenBy": [], "owned": ["0x900", "0x910"], "file": "classes/misc/GAM__CDerived.cpp"},
        {"class": "GAM::CBase", "kind": "class", "bases": [], "typeinfo": "0x10",
         "vtables": [{"ea": "0x100", "addressPoint": "0x110", "offsetToTop": 0, "slotCount": 3,
                      "ownSlots": [{"slot": i, "ea": f"0x80{i}", "name": f"GAM::CBase::vf{i}"} for i in range(3)]}],
         "vptrWrittenBy": [], "owned": ["0x800", "0x801", "0x802"], "file": "classes/misc/GAM__CBase.cpp"},
        {"class": "GAM::CData", "kind": "class", "bases": [], "typeinfo": "0x30", "vtables": [],
         "vptrWrittenBy": [], "owned": [], "file": "classes/misc/GAM__CData.cpp"},
    ]
}


class CatalogTest(unittest.TestCase):
    def test_rows_hold_metadata_sorted_by_class(self):
        with tempfile.TemporaryDirectory() as tmp:
            index, out = Path(tmp) / "index.json", Path(tmp) / "docs" / "class-catalog.tsv"
            index.write_text(json.dumps(INDEX), encoding="utf-8")
            done = subprocess.run([sys.executable, str(TOOL), str(index), str(out)], capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stderr)
            lines = out.read_text(encoding="utf-8").splitlines()
            self.assertEqual(lines[0].split("\t"), ["class", "kind", "base", "typeinfo", "vtable", "slots",
                                                    "ownSlots", "ownedFunctions", "file"])
            self.assertEqual(lines[1].split("\t"), ["GAM::CBase", "class", "", "0x10", "0x100", "3", "3", "3",
                                                    "classes/misc/GAM__CBase.cpp"])
            self.assertEqual(lines[2].split("\t")[:8], ["GAM::CData", "class", "", "0x30", "", "0", "0", "0"])
            self.assertEqual(lines[3].split("\t")[:8], ["GAM::CDerived", "si", "GAM::CBase", "0x20", "0x200",
                                                        "4", "1", "2"])

    def test_wrong_arguments_fail(self):
        done = subprocess.run([sys.executable, str(TOOL)], capture_output=True, text=True)
        self.assertNotEqual(done.returncode, 0)


if __name__ == "__main__":
    unittest.main()
