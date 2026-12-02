"""Exercise Linux manifest-only pruning against a disposable package and private user files."""

import hashlib
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PRUNE = Path(__file__).resolve().parents[1] / "retire-version.py"
VERSION = "aaaaaaaa"


class Retirement(unittest.TestCase):
    def test_modified_unlisted_and_linked_files_remain(self):
        with tempfile.TemporaryDirectory() as scratch:
            base = Path(scratch)
            root = base / VERSION
            (root / "bin").mkdir(parents=True)
            (root / "assets").mkdir()
            (root / "VERSION").write_text(f"version {VERSION}\nsource {'a' * 40}\n")
            (root / "bin/tbg-world-client").write_bytes(b"mock executable")
            (root / "assets/note").write_bytes(b"supplied note")
            (root / "changed").write_bytes(b"supplied settings")
            manifest = "".join(
                f"{hashlib.sha256(p.read_bytes()).hexdigest()}  ./{p.relative_to(root)}\n"
                for p in sorted(root.rglob("*"))
                if p.is_file()
            )
            (root / "SHA256SUMS").write_text(manifest)
            (root / "changed").write_bytes(b"personal settings")
            (root / "saved game").write_bytes(b"personal save")
            (root / "assets").rename(base / "private")
            (root / "assets").symlink_to(base / "private", target_is_directory=True)

            subprocess.run([sys.executable, PRUNE, root, VERSION], check=True)
            self.assertFalse((root / "bin").exists())
            self.assertFalse((root / "SHA256SUMS").exists())
            self.assertEqual((root / "changed").read_bytes(), b"personal settings")
            self.assertEqual((root / "saved game").read_bytes(), b"personal save")
            self.assertTrue((root / "assets").is_symlink())
            self.assertEqual((base / "private/note").read_bytes(), b"supplied note")


if __name__ == "__main__":
    unittest.main()
