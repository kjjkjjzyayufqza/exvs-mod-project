"""Regression tests for motion archive hierarchy validation, without game assets."""

from __future__ import annotations

import copy
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

from check_fhm2d_structure import check_path


ZERO = "00000000"


def folder(count: int, action: int = 0) -> dict:
    return {"type": "Folder", "folderCount": count, "unk1": struct.pack("<I", action).hex(),
            "unk2": ZERO, "unk3": 2 if action else 0}


def item(index: int, action: int = 0) -> dict:
    return {"type": "Item", "fileIndex": index, "unk1": struct.pack("<I", action).hex(),
            "unk2": ZERO, "unk3": 0}


def end(count: int = 1) -> dict:
    return {"type": "EndMark", "endMarkCount": count}


def valid_document() -> dict:
    return {
        "Fhm2dTotalCount": 1,
        "SubFileData": [{"index": 0, "fileIndex": 7, "fileUrl": "clip.nuanmb"}],
        "SubFileStructure": [folder(3), folder(2), folder(1, 1), item(7), end(),
                             item(7, 2), end(), folder(0), end(), folder(0), end(2)],
    }


def moved_after_group_close() -> dict:
    document = valid_document()
    entries = document["SubFileStructure"]
    entries[4]["endMarkCount"] = 2
    del entries[6]
    return document


def archive_bytes(document: dict) -> bytes:
    tree = bytearray()
    for row in document["SubFileStructure"]:
        if row["type"] == "EndMark":
            tree.extend(b"\x0b" * row["endMarkCount"])
            continue
        tree.append(0x0A if row["type"] == "Folder" else 0)
        tree.extend(bytes.fromhex(row.get("unk1", ZERO)))
        value = row["folderCount"] if row["type"] == "Folder" else 0
        tree.extend(struct.pack("<i", value))
        tree.extend(bytes.fromhex(row.get("unk2", ZERO)))
        tree.extend(struct.pack("<iii", 0, row.get("unk3", 0), 0))
        if row["type"] == "Folder":
            tree.extend(bytes(8))
    meta = bytearray(0x24 + 0x20 + 0x0C + 0x2C)
    struct.pack_into("<I", meta, 0, 14)
    struct.pack_into("<I", meta, 0x10, len(meta))
    struct.pack_into("<II", meta, 0x18, 1, 1)
    struct.pack_into("<I", meta, 0x24 + 0x1C, 1)
    meta.extend(tree)
    compressor = zlib.compressobj(wbits=-15)
    compressed = compressor.compress(meta) + compressor.flush()
    header = bytearray(0x30)
    header[:4] = bytes.fromhex("b9b7b2cd")
    struct.pack_into("<I", header, 0x10, 0x30 + len(compressed) + 4)
    struct.pack_into("<I", header, 0x18, len(meta))
    struct.pack_into("<I", header, 0x20, len(compressed))
    return bytes(header) + compressed + b"clip"


class StructureChecks(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        (self.root / "clip.nuanmb").write_bytes(b"clip")

    def check_document(self, document: dict) -> dict:
        path = self.root / "motion_structure.json"
        path.write_text(json.dumps(document), encoding="utf-8")
        return check_path(path, motion=True)

    def codes(self, result: dict) -> set[str]:
        return {error["code"] for error in result["errors"]}

    def test_valid_combined_end_marks_sparse_pool_and_shared_references(self) -> None:
        result = self.check_document(valid_document())
        self.assertTrue(result["ok"], result)
        self.assertEqual(result["summary"]["files"], 1)

    def test_early_double_close_reports_counts_and_motion_layout(self) -> None:
        result = self.check_document(moved_after_group_close())
        self.assertFalse(result["ok"])
        self.assertTrue({"FOLDER_COUNT", "MOTION_LAYOUT"} <= self.codes(result))

    def test_changing_only_counts_does_not_hide_wrong_motion_parent(self) -> None:
        document = moved_after_group_close()
        document["SubFileStructure"][0]["folderCount"] = 4
        document["SubFileStructure"][1]["folderCount"] = 1
        result = self.check_document(document)
        self.assertNotIn("FOLDER_COUNT", self.codes(result))
        self.assertIn("MOTION_LAYOUT", self.codes(result))

    def test_unknown_file_reference(self) -> None:
        document = valid_document()
        document["SubFileStructure"][3]["fileIndex"] = 8
        self.assertIn("FILE_INDEX", self.codes(self.check_document(document)))

    def test_duplicate_pool_indices(self) -> None:
        document = valid_document()
        document["SubFileData"].append(copy.deepcopy(document["SubFileData"][0]))
        document["Fhm2dTotalCount"] = 2
        self.assertIn("DUPLICATE_FILE_INDEX", self.codes(self.check_document(document)))

    def test_declared_file_total(self) -> None:
        document = valid_document()
        document["Fhm2dTotalCount"] = 2
        self.assertIn("FILE_COUNT", self.codes(self.check_document(document)))

    def test_missing_and_empty_payloads(self) -> None:
        (self.root / "clip.nuanmb").unlink()
        self.assertIn("MISSING_FILE", self.codes(self.check_document(valid_document())))
        (self.root / "clip.nuanmb").write_bytes(b"")
        self.assertIn("EMPTY_FILE", self.codes(self.check_document(valid_document())))

    def test_unbalanced_and_zero_end_marks(self) -> None:
        for ending in (end(3), end(0), end(-1), end(True)):
            with self.subTest(ending=ending):
                document = valid_document()
                document["SubFileStructure"][-1] = ending
                self.assertFalse(self.check_document(document)["ok"])

    def test_unclosed_folder_and_unknown_tag(self) -> None:
        document = valid_document()
        document["SubFileStructure"].pop()
        self.assertIn("UNCLOSED_FOLDER", self.codes(self.check_document(document)))
        document["SubFileStructure"].append({"type": "Other"})
        self.assertIn("ENTRY_TYPE", self.codes(self.check_document(document)))

    def test_parsed_tree_hierarchy_mismatch(self) -> None:
        document = valid_document()
        document["SubFileParseStructure"] = {"name": "Root", "children": [
            {"type": "Folder", "name": "0", "children": []}
        ]}
        self.assertIn("PARSED_TREE", self.codes(self.check_document(document)))

    def test_parsed_tree_ids_and_model_channels_must_match(self) -> None:
        document = valid_document()
        body, added = item(7), item(7, 2)
        for row in (body, added):
            row["name"] = str(row.pop("fileIndex"))
        bundle = folder(1, 1) | {"name": "0", "children": [body]}
        group = folder(2) | {"name": "0", "children": [bundle, added]}
        root = folder(3) | {"name": "0", "children": [
            group, folder(0) | {"name": "1", "children": []},
            folder(0) | {"name": "2", "children": []},
        ]}
        document["SubFileParseStructure"] = {"name": "Root", "children": [root]}
        self.assertTrue(self.check_document(document)["ok"])
        for key in ("unk1", "unk2"):
            with self.subTest(key=key):
                changed = copy.deepcopy(document)
                changed["SubFileParseStructure"]["children"][0]["children"][0]["children"][1][key] = "01000000"
                self.assertIn("PARSED_TREE", self.codes(self.check_document(changed)))

    def test_asset_base_for_a_saved_backup(self) -> None:
        path = self.root / "backup/motion.json"
        path.parent.mkdir()
        path.write_text(json.dumps(valid_document()), encoding="utf-8")
        self.assertTrue(check_path(path, motion=True, asset_base=self.root)["ok"])

    def test_packed_archive_and_saved_bad_archive(self) -> None:
        for document, valid in ((valid_document(), True), (moved_after_group_close(), False)):
            with self.subTest(valid=valid):
                path = self.root / "motion.fhm2d"
                path.write_bytes(archive_bytes(document))
                self.assertEqual(check_path(path, motion=True)["ok"], valid)

    def test_truncated_or_invalid_packed_metadata_is_an_error(self) -> None:
        good = archive_bytes(valid_document())
        for data in (good[:20], good[:-10], b"NOPE" + good[4:]):
            with self.subTest(size=len(data)):
                path = self.root / "motion.fhm2d"
                path.write_bytes(data)
                self.assertFalse(check_path(path, motion=True)["ok"])

    def test_cli_json_and_nonzero_status_for_bad_archive(self) -> None:
        good = self.root / "good.fhm2d"
        bad = self.root / "bad.fhm2d"
        good.write_bytes(archive_bytes(valid_document()))
        bad.write_bytes(archive_bytes(moved_after_group_close()))
        result = subprocess.run(
            [sys.executable, str(Path(__file__).with_name("check_fhm2d_structure.py")),
             "--motion", "--json", str(good), str(bad)],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 1, result.stderr)
        report = json.loads(result.stdout)
        self.assertTrue(report["results"][0]["ok"])
        self.assertFalse(report["results"][1]["ok"])


if __name__ == "__main__":
    unittest.main()
