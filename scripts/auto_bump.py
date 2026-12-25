#!/usr/bin/env python3
"""Compute the next Keyterm version from Conventional Commits and update files.

Usage: python3 scripts/auto_bump.py [--dry-run]

Version rules (evaluated over commits since the latest vX.Y.Z tag):
  - BREAKING CHANGE in body or type!:  -> major
  - feat:                              -> minor
  - fix: / perf:                       -> patch
  - Release-As: X.Y.Z in body          -> exact version (overrides rules above)
  - docs: / chore: / ci: / test: / ... -> no release
  - commits with [skip release] or chore(release): are ignored

Outputs to stdout and (when set) $GITHUB_OUTPUT: bump, version, tag.
"""

import datetime
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bump_version  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CONVENTIONAL = re.compile(
    r"^(?P<type>[a-z]+)(?:\((?P<scope>[^)]+)\))?(?P<breaking>!)?:\s*(?P<subject>.+)$"
)
BREAKING = re.compile(r"^BREAKING[ -]CHANGE:\s*.+", re.M | re.I)
RELEASE_AS = re.compile(r"^Release-As:\s*([0-9]+\.[0-9]+\.[0-9]+)\s*$", re.M | re.I)
SKIP = re.compile(r"\[skip release\]", re.I)
AUTO_COMMIT = re.compile(r"^chore\(release\):", re.I)
BOT_AUTHOR = "github-actions[bot]"

SECTION_ORDER = ("breaking", "feat", "fix", "perf", "refactor")
SECTION_TITLES = {
    "breaking": "Breaking Changes",
    "feat": "Added",
    "fix": "Fixed",
    "perf": "Performance",
    "refactor": "Changed",
}
TYPE_TO_SECTION = {
    "feat": "feat",
    "fix": "fix",
    "perf": "perf",
    "refactor": "refactor",
}


def run_git(*args: str, root: Path = ROOT) -> str:
    result = subprocess.run(
        ["git", *args], cwd=root, capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)} failed: {result.stderr.strip()}")
    return result.stdout


def latest_version_tag(root: Path = ROOT) -> str | None:
    out = run_git("tag", "--list", "v[0-9]*", "--sort=-v:refname", root=root)
    for line in out.splitlines():
        tag = line.strip()
        if bump_version.SEMVER.fullmatch(tag[1:]):
            return tag
    return None


def collect_commits(root: Path = ROOT, base_tag: str | None = None) -> list[str]:
    rng = f"{base_tag}..HEAD" if base_tag else "HEAD"
    out = run_git("log", "--format=%an%x1f%B%x00", rng, root=root)
    commits: list[str] = []
    for raw in out.split("\x00"):
        if not raw.strip():
            continue
        author, sep, message = raw.partition("\x1f")
        if not sep or BOT_AUTHOR in author.lower():
            continue
        message = message.strip()
        if message:
            commits.append(message)
    return commits


def is_relevant(message: str) -> bool:
    return not SKIP.search(message) and not AUTO_COMMIT.search(message)


def parse_subject(message: str) -> re.Match[str] | None:
    first_line = message.splitlines()[0] if message else ""
    return CONVENTIONAL.match(first_line.strip())


def level_of(message: str) -> str | None:
    if BREAKING.search(message):
        return "major"
    m = parse_subject(message)
    if not m:
        return None
    if m.group("breaking"):
        return "major"
    kind = m.group("type")
    if kind == "feat":
        return "minor"
    if kind in ("fix", "perf"):
        return "patch"
    return None


def next_version(current: str, level: str) -> str:
    major, minor, patch = (int(x) for x in current.split("."))
    if level == "major":
        return f"{major + 1}.0.0"
    if level == "minor":
        return f"{major}.{minor + 1}.0"
    if level == "patch":
        return f"{major}.{minor}.{patch + 1}"
    raise ValueError(f"unknown bump level: {level}")


def build_sections(commits: list[str]) -> dict[str, list[str]]:
    sections: dict[str, list[str]] = {}
    for message in commits:
        m = parse_subject(message)
        if not m:
            continue
        kind = m.group("type")
        scope = m.group("scope")
        subject = m.group("subject").strip()
        lines = [f"- **{scope}**: {subject}" if scope else f"- {subject}"]
        if BREAKING.search(message) or m.group("breaking"):
            entries = sections.setdefault("breaking", [])
            for line in lines:
                if line not in entries:
                    entries.append(line)
        elif kind in TYPE_TO_SECTION:
            entries = sections.setdefault(TYPE_TO_SECTION[kind], [])
            for line in lines:
                if line not in entries:
                    entries.append(line)
    return sections


def render_entry(sections: dict[str, list[str]]) -> str:
    parts = []
    for key in SECTION_ORDER:
        entries = sections.get(key)
        if entries:
            parts.append(f"### {SECTION_TITLES[key]}\n\n" + "\n".join(entries))
    return "\n\n".join(parts) + "\n" if parts else ""


def analyze(commits: list[str], current: str) -> tuple[str, str | None, dict[str, list[str]]]:
    """Return (bump level, target version or None, changelog sections)."""
    relevant = [c for c in commits if is_relevant(c)]
    if not relevant:
        return "none", None, {}
    sections = build_sections(relevant)
    for message in reversed(relevant):
        m = RELEASE_AS.search(message)
        if m:
            version = m.group(1)
            return ("none", None, {}) if version == current else ("release-as", version, sections)
    levels = [level_of(c) for c in relevant]
    if "major" in levels:
        level = "major"
    elif "minor" in levels:
        level = "minor"
    elif "patch" in levels:
        level = "patch"
    else:
        return "none", None, {}
    return level, next_version(current, level), sections


def emit_outputs(values: dict[str, str]) -> None:
    for key, value in values.items():
        print(f"{key}={value}")
    path = os.environ.get("GITHUB_OUTPUT")
    if path:
        with open(path, "a", encoding="utf-8") as fh:
            for key, value in values.items():
                fh.write(f"{key}={value}\n")


def main() -> int:
    dry_run = "--dry-run" in sys.argv[1:]
    if len([a for a in sys.argv[1:] if a != "--dry-run"]) != 0:
        print("usage: auto_bump.py [--dry-run]", file=sys.stderr)
        return 2
    current = bump_version.read_current((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    base_tag = latest_version_tag(ROOT)
    commits = collect_commits(ROOT, base_tag)
    level, version, sections = analyze(commits, current)
    if version is None:
        emit_outputs({"bump": "none", "version": "", "tag": ""})
        return 0
    entry = render_entry(sections)
    bump_version.bump(ROOT, version, datetime.date.today().isoformat(), dry_run, entry)
    emit_outputs({"bump": level, "version": version, "tag": f"v{version}"})
    if not dry_run:
        print(f"Next: git add Cargo.toml Cargo.lock CHANGELOG.md README.md README.zh-CN.md && git commit && git push")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
