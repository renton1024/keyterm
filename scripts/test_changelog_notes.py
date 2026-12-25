#!/usr/bin/env python3
"""Tests for changelog_notes.py."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import changelog_notes  # noqa: E402


class ChangelogNotesTest(unittest.TestCase):
    def test_extracts_version_section_and_compare_link(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "CHANGELOG.md"
            path.write_text(
                "# Changelog\n\n"
                "## [0.3.2] - 2026-12-26\n\n### Added\n\n- New feature\n\n"
                "## [0.3.1] - 2026-12-25\n\n### Fixed\n\n- Old fix\n",
                encoding="utf-8",
            )
            notes = changelog_notes.extract("v0.3.2", path)
            self.assertIn("### Added", notes)
            self.assertIn("- New feature", notes)
            self.assertNotIn("Old fix", notes)
            self.assertIn("/compare/v0.3.1...v0.3.2", notes)

            notes = changelog_notes.extract("v0.3.1", path)
            self.assertIn("### Fixed", notes)
            self.assertIn("- Old fix", notes)
            self.assertIn("/commits/v0.3.1", notes)

    def test_missing_version_falls_back_to_commits_link(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "CHANGELOG.md"
            path.write_text("# Changelog\n\n## [0.3.1] - 2026-12-25\n\n- Item\n", encoding="utf-8")
            notes = changelog_notes.extract("v9.9.9", path)
            self.assertIn("/commits/v9.9.9", notes)
            self.assertNotIn("- Item", notes)


if __name__ == "__main__":
    unittest.main()
