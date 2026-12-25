#!/usr/bin/env python3
"""Extract GitHub Release notes for a tag from CHANGELOG.md.

Usage: python3 scripts/changelog_notes.py <tag> [changelog_path]
"""

import re
import sys
from pathlib import Path

REPO = "https://github.com/renton1024/keyterm"
ROOT = Path(__file__).resolve().parent.parent


def extract(tag: str, changelog: Path) -> str:
    version = tag[1:] if tag.startswith("v") else tag
    lines = changelog.read_text(encoding="utf-8").splitlines()
    sections: list[tuple[str, int, int]] = []
    for i, line in enumerate(lines):
        m = re.match(r"^##\s+\[([^\]]+)\]", line)
        if m:
            sections.append((m.group(1), i, i))
    for idx, (ver, start, _) in enumerate(sections):
        end = sections[idx + 1][1] if idx + 1 < len(sections) else len(lines)
        if ver == version:
            body = "\n".join(lines[start + 1 : end]).strip()
            prev = sections[idx + 1][0] if idx + 1 < len(sections) else None
            link = (
                f"{REPO}/compare/v{prev}...{tag}"
                if prev and tag.startswith("v")
                else f"{REPO}/commits/{tag}"
            )
            return f"{body}\n\n**Full Changelog**: {link}\n"
    return f"**Full Changelog**: {REPO}/commits/{tag}\n"


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: changelog_notes.py <tag> [changelog_path]", file=sys.stderr)
        return 2
    tag = sys.argv[1]
    changelog = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "CHANGELOG.md"
    if not tag or not re.fullmatch(r"[A-Za-z0-9._-]+", tag):
        print(f"error: invalid tag: {tag}", file=sys.stderr)
        return 2
    print(extract(tag, changelog), end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
