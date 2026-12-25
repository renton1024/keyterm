#!/usr/bin/env python3
"""Tests for bump_version.py."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bump_version  # noqa: E402


class BumpVersionTest(unittest.TestCase):
    def test_updates_all_versioned_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.toml").write_text('[package]\nname = "keyterm"\nversion = "0.3.1"\n')
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "keyterm"\nversion = "0.3.1"\n'
            )
            (root / "CHANGELOG.md").write_text(
                "# Changelog\n\n## [0.3.1] - 2026-12-25\n\n- Old\n"
            )
            (root / "README.md").write_text("badge/version-0.3.1-blue\n")
            (root / "README.zh-CN.md").write_text("badge/version-0.3.1-blue\n")

            changed = bump_version.bump(root, "0.3.2", "2026-12-26")
            self.assertEqual(
                changed,
                ["Cargo.toml", "Cargo.lock", "CHANGELOG.md", "README.md", "README.zh-CN.md"],
            )
            self.assertIn('version = "0.3.2"', (root / "Cargo.toml").read_text())
            self.assertIn('version = "0.3.2"', (root / "Cargo.lock").read_text())
            self.assertIn("## [0.3.2] - 2026-12-26", (root / "CHANGELOG.md").read_text())
            self.assertIn("version-0.3.2-blue", (root / "README.md").read_text())
            self.assertIn("version-0.3.2-blue", (root / "README.zh-CN.md").read_text())

    def test_dry_run_does_not_write(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cargo = root / "Cargo.toml"
            cargo.write_text('[package]\nversion = "0.3.1"\n')
            bump_version.bump(root, "0.4.0", "2026-12-26", dry_run=True)
            self.assertIn('version = "0.3.1"', cargo.read_text())

    def test_rejects_invalid_and_same_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.toml").write_text('[package]\nversion = "0.3.1"\n')
            with self.assertRaises(ValueError):
                bump_version.bump(root, "v0.3.2", "2026-12-26")
            with self.assertRaises(ValueError):
                bump_version.bump(root, "0.3.1", "2026-12-26")


if __name__ == "__main__":
    unittest.main()
