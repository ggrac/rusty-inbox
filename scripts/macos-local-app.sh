#!/bin/sh
# Build "ggrac inbox.app" for this Mac from the local checkout (uses the Homebrew Qt it was built
# against, so it is meant for this machine only; releases use macdeployqt, see release.yml).
# Usage: scripts/macos-local-app.sh [destination dir, default ~/Applications]
set -eu
cd "$(dirname "$0")/.."
dest="${1:-$HOME/Applications}"
cargo build --release -p rusty-inbox
version=$(grep -m1 '^version' Cargo.toml | sed 's/.*"\(.*\)"/\1/')
app="$dest/ggrac inbox.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/rusty-inbox "$app/Contents/MacOS/"
sed "s/@VERSION@/$version/g" app/packaging/macos/Info.plist > "$app/Contents/Info.plist"
iset=$(mktemp -d)/rusty-inbox.iconset
mkdir -p "$iset"; p=app/packaging/icons
for s in 16 32 128 256 512; do
  cp "$p/rusty-inbox-$s.png" "$iset/icon_${s}x${s}.png"
  d=$((s * 2)); cp "$p/rusty-inbox-$d.png" "$iset/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$iset" -o "$app/Contents/Resources/rusty-inbox.icns"
codesign --force --deep -s - "$app"
echo "Built: $app"
