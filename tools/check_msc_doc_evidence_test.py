"""Evidence ratchet must distinguish research notes from autoload contracts."""
import contextlib
import io
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from check_msc_doc_evidence import DOCS_DIR, NO_GRADE, NO_STATUS, OK, main, scan


class EvidenceScopeTests(unittest.TestCase):
    def test_contracts_exempt_but_research_notes_still_classified(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            docs = root/DOCS_DIR
            docs.mkdir(parents=True)
            for name in ('AGENTS.md','CLAUDE.md','GEMINI.md'):
                (docs/name).write_text('Instruction contract without a research claim.',encoding='utf-8')
            (docs/'new-note.md').write_text('An ungraded claim.',encoding='utf-8')
            (docs/'empty-status.md').write_text('**Status:** under review',encoding='utf-8')
            (docs/'native-note.md').write_text('**Status:** E2 native ABI; gameplay untested',encoding='utf-8')
            self.assertEqual(scan(root),{'empty-status.md':NO_GRADE,
                                        'native-note.md':OK,'new-note.md':NO_STATUS})

    def test_cli_rejects_new_ungraded_note_without_changing_contract_or_baseline(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            docs = root/DOCS_DIR
            docs.mkdir(parents=True)
            contract=docs/'AGENTS.md'
            contract.write_bytes(b'Keep this instruction contract unchanged.\n')
            (docs/'new-note.md').write_text('Unbacked claim.',encoding='utf-8')
            with patch.object(sys,'argv',['check','--root',folder]), contextlib.redirect_stdout(io.StringIO()) as output:
                self.assertEqual(main(),1)
            self.assertIn('new-note.md',output.getvalue())
            self.assertNotIn('AGENTS.md',output.getvalue())
            self.assertEqual(contract.read_bytes(),b'Keep this instruction contract unchanged.\n')
            self.assertFalse((docs/'.evidence-baseline.txt').exists())


if __name__ == '__main__':
    unittest.main()
