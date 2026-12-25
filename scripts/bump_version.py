#!/usr/bin/env python3
"""Bump Keyterm's version across Cargo.toml, Cargo.lock, CHANGELOG.md and README badges.

Usage: python3 scripts/bump_version.py <X.Y.Z> [--dry-run]
"""

import datetime
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+$")


def read_current(cargo_toml: str) -> str:
    m = re.search(r'^version = "([^"]+)"', cargo_toml, re.M)
    if not m:
        raise ValueError("could not find version in Cargo.toml")
    return m.group(1)


def bump(
    root: Path,
    new_version: str,
    today: str,
    dry_run: bool = False,
    entry: str | None = None,
) -> list[str]:
    if not SEMVER.fullmatch(new_version):
        raise ValueError(f"invalid semver version: {new_version}")
    cargo_toml_path = root / "Cargo.toml"
    old_version = read_current(cargo_toml_path.read_text(encoding="utf-8"))
    if old_version == new_version:
        raise ValueError(f"version is already {new_version}")

    changes: dict[Path, str] = {}

    cargo_toml = cargo_toml_path.read_text(encoding="utf-8")
    changes[cargo_toml_path] = re.sub(
        r'^version = "[^"]+"', f'version = "{new_version}"', cargo_toml, count=1, flags=re.M
    )

    lock_path = root / "Cargo.lock"
    if lock_path.exists():
        lock = lock_path.read_text(encoding="utf-8")
        changes[lock_path] = re.sub(
            r'(\[\[package\]\]\nname = "keyterm"\nversion = ")[^"]+(")',
            lambda m: m.group(1) + new_version + m.group(2),
            lock,
            count=1,
        )

    changelog_path = root / "CHANGELOG.md"
    if changelog_path.exists():
        changelog = changelog_path.read_text(encoding="utf-8")
        if not re.search(rf"^##\s+\[{re.escape(new_version)}\]", changelog, re.M):
            first = re.search(r"^##\s+\[", changelog, re.M)
            body = entry.rstrip() if entry else "### Added\n\n- "
            section = f"## [{new_version}] - {today}\n\n{body}\n\n"
            if first:
                pos = first.start()
                changelog = changelog[:pos] + section + changelog[pos:]
            else:
                changelog = changelog.rstrip() + "\n\n" + section
            changes[changelog_path] = changelog

    for name in ("README.md", "README.zh-CN.md"):
        path = root / name
        if path.exists():
            text = path.read_text(encoding="utf-8")
            updated = text.replace(f"version-{old_version}-blue", f"version-{new_version}-blue")
            if updated != text:
                changes[path] = updated

    if not dry_run:
        for path, text in changes.items():
            path.write_text(text, encoding="utf-8")
    return [str(p.relative_to(root)) for p in changes]


def main() -> int:
    args = sys.argv[1:]
    dry_run = "--dry-run" in args
    version_args = [a for a in args if a != "--dry-run"]
    if len(version_args) != 1:
        print("usage: bump_version.py <X.Y.Z> [--dry-run]", file=sys.stderr)
        return 2
    try:
        today = datetime.date.today().isoformat()
        changed = bump(ROOT, version_args[0], today, dry_run)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    prefix = "[dry-run] would update" if dry_run else "Updated"
    print(f"{prefix}: {', '.join(changed)}")
    if not dry_run:
        print("Next: cargo test && ./scripts/package_macos.sh && commit && trigger Release workflow")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
