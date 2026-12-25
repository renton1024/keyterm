#!/usr/bin/env python3
"""Tests for auto_bump.py."""

import contextlib
import datetime
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import auto_bump  # noqa: E402
import bump_version  # noqa: E402


class AutoBumpTest(unittest.TestCase):
    def test_level_of_conventional_commits(self):
        self.assertEqual(auto_bump.level_of("feat(ssh): add agent forward"), "minor")
        self.assertEqual(auto_bump.level_of("fix: handle EOF"), "patch")
        self.assertEqual(auto_bump.level_of("perf(ui): cache glyphs"), "patch")
        self.assertEqual(auto_bump.level_of("feat!: drop legacy mode"), "major")
        self.assertEqual(
            auto_bump.level_of("refactor: clean up\n\nBREAKING CHANGE: config format changed"),
            "major",
        )
        self.assertIsNone(auto_bump.level_of("docs: fix typo"))
        self.assertIsNone(auto_bump.level_of("ci: speed up matrix"))
        self.assertIsNone(auto_bump.level_of("chore(release): v0.3.2 [skip release]"))
        self.assertIsNone(auto_bump.level_of("plain message without prefix"))

    def test_next_version(self):
        self.assertEqual(auto_bump.next_version("0.3.1", "patch"), "0.3.2")
        self.assertEqual(auto_bump.next_version("0.3.1", "minor"), "0.4.0")
        self.assertEqual(auto_bump.next_version("0.3.1", "major"), "1.0.0")

    def test_analyze_priority_and_skip(self):
        level, version, sections = auto_bump.analyze(
            [
                "docs: fix typo [skip release]",
                "chore(release): v0.3.2 [skip release]",
                "fix: correct cursor",
                "feat(terminal): add history hint",
            ],
            "0.3.1",
        )
        self.assertEqual((level, version), ("minor", "0.4.0"))
        self.assertIn("Added", auto_bump.render_entry(sections))
        self.assertIn("**terminal**: add history hint", auto_bump.render_entry(sections))
        self.assertIn("### Fixed", auto_bump.render_entry(sections))
        self.assertNotIn("fix typo", auto_bump.render_entry(sections))

    def test_analyze_breaking_and_no_release(self):
        self.assertEqual(
            auto_bump.analyze(["feat: x", "fix!: break api"], "0.3.1")[:2],
            ("major", "1.0.0"),
        )
        self.assertEqual(
            auto_bump.analyze(["docs: update readme", "ci: cache cargo"], "0.3.1")[:2],
            ("none", None),
        )

    def test_release_as_override(self):
        level, version, _ = auto_bump.analyze(
            ["fix: minor tweak\n\nRelease-As: 1.2.3"], "0.3.1"
        )
        self.assertEqual((level, version), ("release-as", "1.2.3"))
        self.assertEqual(
            auto_bump.analyze(["fix: no-op\n\nRelease-As: 0.3.1"], "0.3.1")[:2],
            ("none", None),
        )

    def test_git_repo_end_to_end(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def git(*args):
                subprocess.run(
                    ["git", *args],
                    cwd=root,
                    check=True,
                    capture_output=True,
                    text=True,
                    env={**os.environ, "GIT_AUTHOR_NAME": "Dev", "GIT_AUTHOR_EMAIL": "d@e.io",
                         "GIT_COMMITTER_NAME": "Dev", "GIT_COMMITTER_EMAIL": "d@e.io"},
                )

            git("init", "-q")
            (root / "Cargo.toml").write_text('[package]\nname = "keyterm"\nversion = "0.3.1"\n')
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "keyterm"\nversion = "0.3.1"\n'
            )
            (root / "CHANGELOG.md").write_text(
                "# Changelog\n\n## [0.3.1] - 2026-12-25\n\n- Old\n"
            )
            (root / "README.md").write_text("badge/version-0.3.1-blue\n")
            (root / "README.zh-CN.md").write_text("badge/version-0.3.1-blue\n")
            git("add", ".")
            git("commit", "-q", "-m", "chore: initial")
            git("tag", "v0.3.1")

            gh_output = root / "gh_output.txt"
            with mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(gh_output)}):
                with mock.patch.object(auto_bump, "ROOT", root):
                    self.assertEqual(auto_bump.latest_version_tag(root), "v0.3.1")
                    self.assertEqual(auto_bump.collect_commits(root, "v0.3.1"), [])
                    with mock.patch("sys.argv", ["auto_bump.py"]), contextlib.redirect_stdout(io.StringIO()):
                        self.assertEqual(auto_bump.main(), 0)
                    self.assertIn("bump=none", gh_output.read_text())
                    self.assertIn('version = "0.3.1"', (root / "Cargo.toml").read_text())

            (root / "src.txt").write_text("x")
            git("add", ".")
            git("commit", "-q", "-m", "fix(ssh): handle timeout")
            git("commit", "-q", "--allow-empty", "-m", "feat(ui): add badge")

            with mock.patch.object(auto_bump, "ROOT", root):
                with mock.patch.object(bump_version, "ROOT", root):
                    self.assertEqual(len(auto_bump.collect_commits(root, "v0.3.1")), 2)
                    gh_output.write_text("")
                    with mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(gh_output)}):
                        with mock.patch("sys.argv", ["auto_bump.py"]), contextlib.redirect_stdout(io.StringIO()):
                            self.assertEqual(auto_bump.main(), 0)
                    self.assertIn("bump=minor", gh_output.read_text())
                    self.assertIn("version=0.4.0", gh_output.read_text())

            self.assertIn('version = "0.4.0"', (root / "Cargo.toml").read_text())
            changelog = (root / "CHANGELOG.md").read_text()
            self.assertIn(f"## [0.4.0] - {datetime.date.today().isoformat()}", changelog)
            self.assertIn("### Added", changelog)
            self.assertIn("**ui**: add badge", changelog)
            self.assertIn("### Fixed", changelog)
            self.assertIn("**ssh**: handle timeout", changelog)
            self.assertIn("version-0.4.0-blue", (root / "README.md").read_text())


if __name__ == "__main__":
    unittest.main()
