#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "build.sh builds the macOS app bundle and must run on macOS" >&2
  exit 1
fi
cargo build --locked --release -p awp-app
binary="target/release/awp"
version=$("$binary" --version | awk '{print $2}')
app="out/AWP Studio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
install -m 755 "$binary" "$app/Contents/MacOS/awp"
plutil -create xml1 "$app/Contents/Info.plist"
set_plist() { plutil -insert "$1" "$2" "$3" "$app/Contents/Info.plist"; }
set_plist CFBundleIdentifier -string io.github.nirendy.awp-studio
set_plist CFBundleName -string "AWP Studio"
set_plist CFBundleExecutable -string awp
set_plist CFBundlePackageType -string APPL
set_plist CFBundleShortVersionString -string "$version"
set_plist CFBundleVersion -string "$version"
set_plist NSHighResolutionCapable -bool true
codesign --force --sign - "$app"
codesign --verify --strict "$app"
