#!/usr/bin/env bash
# Build and package Keyterm as a macOS .app bundle in dist/.
# Reveals the bundle in Finder without launching the application.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "error: macOS .app packaging requires macOS" >&2
    exit 1
fi

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
if [[ -z "$VERSION" ]]; then
    echo "error: could not read version from Cargo.toml" >&2
    exit 1
fi

if [[ "${1:-}" != "--skip-build" ]]; then
    cargo build --release
fi

BIN="$ROOT/target/release/keyterm"
ICON="$ROOT/assets/keyterm.icns"
PLIST_TEMPLATE="$ROOT/packaging/macos/Info.plist"
DIST="$ROOT/dist"
APP="$DIST/keyterm.app"
CONTENTS="$APP/Contents"

for f in "$BIN" "$ICON" "$PLIST_TEMPLATE"; do
    if [[ ! -f "$f" ]]; then
        echo "error: missing required file: $f" >&2
        exit 1
    fi
done

rm -rf "$APP"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"
cp "$BIN" "$CONTENTS/MacOS/keyterm"
chmod +x "$CONTENTS/MacOS/keyterm"
cp "$ICON" "$CONTENTS/Resources/keyterm.icns"
sed "s/__VERSION__/$VERSION/g" "$PLIST_TEMPLATE" > "$CONTENTS/Info.plist"
printf 'APPL????' > "$CONTENTS/PkgInfo"

# Ad-hoc signing gives the bundle a stable identity and lets macOS show the Dock icon.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || {
    echo "warning: ad-hoc codesign failed" >&2
}

echo "Packaged: $APP (version $VERSION)"
open -R "$APP"
