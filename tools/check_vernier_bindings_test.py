"""Synthetic regression cases; no publisher assets required."""
import copy
from pathlib import Path
import struct
import tempfile
import unittest

from check_vernier_bindings import shell_model_ids, validate


class VernierBindingTests(unittest.TestCase):
    def setUp(self):
        self.data = {'entryIds': [1, 0xf0000000], 'entries': [
            {'entryId': 1, 'hitgroupRef': 42, 'boneHash': 7,
             'effectId': 100, 'effectModelHash': 200, 'isEnabled': 0, 'keepActive': 1},
            {'entryId': 0xf0000000, 'hitgroupRef': 99, 'boneHash': 8,
             'effectId': 300, 'effectModelHash': 0, 'isEnabled': 1}]}

    def check(self, data=None, shells=None, joints=None, effects=None):
        return validate(self.data if data is None else data, 42,
                        [42, 99] if shells is None else shells,
                        [7] if joints is None else joints,
                        {100, 200} if effects is None else effects)

    def test_valid_unsigned_ids_and_other_model_ignored(self):
        report = self.check()
        self.assertTrue(report['ok'])
        self.assertEqual(report['selectedRows'], 1)

    def test_no_rows_for_replaced_body(self):
        data = copy.deepcopy(self.data)
        data['entries'][0]['hitgroupRef'] = 99
        self.assertIn('NO_MODEL_ROWS', [e['code'] for e in self.check(data)['errors']])

    def test_enabled_zero_does_not_hide_context_row(self):
        self.assertIn('BONE_BINDING', [e['code'] for e in self.check(joints=[])['errors']])

    def test_secondary_effect_is_a_resource_reference(self):
        errors = self.check(effects={100})['errors']
        self.assertEqual(errors[0]['code'], 'EFFECT_MISSING')
        self.assertIn('effectModelHash', errors[0]['detail'])

    def test_zero_secondary_effect_is_optional(self):
        data = copy.deepcopy(self.data)
        data['entries'][0]['effectModelHash'] = 0
        self.assertTrue(self.check(data, effects={100})['ok'])

    def test_missing_or_duplicate_shell_key(self):
        for shells in ([], [42, 42]):
            self.assertIn('MODEL_BINDING', [e['code'] for e in self.check(shells=shells)['errors']])

    def test_duplicate_joint_key(self):
        self.assertIn('BONE_BINDING', [e['code'] for e in self.check(joints=[7, 7])['errors']])

    def test_descending_or_mismatched_ids(self):
        data = copy.deepcopy(self.data)
        data['entries'].reverse()
        self.assertIn('ROW_ORDER', [e['code'] for e in self.check(data)['errors']])

    def test_unchecked_effects_are_explicit(self):
        report = validate(self.data, 42, [42], [7])
        self.assertTrue(report['ok'])
        self.assertTrue(report['warnings'])

    def test_shell_count_is_at_offset_0c(self):
        raw = struct.pack('<4sI4xI', b'SHLL', 100, 2)
        raw += struct.pack('<8I',42,0,0,0,0,0,0,0)
        raw += struct.pack('<8I',99,0,1,0,1,0,0,0)
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/'test.shl'
            path.write_bytes(raw)
            self.assertEqual(shell_model_ids(path),[42,99])

    def test_truncated_shell_is_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/'test.shl'
            path.write_bytes(struct.pack('<4sI4xI', b'SHLL',100,2)+bytes(32))
            with self.assertRaises(ValueError):
                shell_model_ids(path)


if __name__ == '__main__':
    unittest.main()
