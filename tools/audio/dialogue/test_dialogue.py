"""Contract checks for voice casting, quest coverage and digest-keyed publication."""

import tempfile
import unittest
from pathlib import Path

from content import LOCALES, catalogue, quest_lines, residents
from generate import ROOT, digest, json_bytes
from publish import check_release


class DialogueContracts(unittest.TestCase):
    def test_c014_i02_and_c020_i01_cast_and_quest_states_are_complete(self):
        world = residents(ROOT)
        profiles, lines = catalogue(ROOT)
        self.assertEqual(set(profiles), set(world))
        for npc, cue, text in quest_lines(ROOT, world):
            self.assertIn((npc, cue), lines)
            self.assertEqual(set(text), set(LOCALES))
        self.assertIn(("resident-aruan", "ch01_q01_welcome--ready"), lines)

    def test_c014_i05_published_audio_requires_an_owner_status_and_the_exact_hash(self):
        _, authored = catalogue(ROOT)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            rel = "pt_br/resident-aruan/bark-1.ogg"
            clip = root / rel
            clip.parent.mkdir(parents=True)
            clip.write_bytes(b"test-only audio data")
            row = {"locale": "pt_br", "npc": "resident-aruan", "cue": "bark-1", "path": rel,
                   "status": "pending_owner_review", "file_sha256": digest(clip.read_bytes()),
                   "text_sha256": digest(authored["resident-aruan", "bark-1"]["pt_br"].encode())}
            manifest = root / "manifest.json"
            def save():
                manifest.write_bytes(json_bytes({"version": 1, "rights_evidence": "test fixture", "entries": [row]}))
            save()
            with self.assertRaisesRegex(ValueError, "unapproved"):
                check_release(root, authored)
            row["status"] = "owner_approved"
            save()
            self.assertEqual(check_release(root, authored), 1)
            clip.write_bytes(b"unexpected replacement")
            with self.assertRaisesRegex(ValueError, "changed"):
                check_release(root, authored)
