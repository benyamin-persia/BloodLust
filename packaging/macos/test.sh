#!/bin/sh
# Takes the app out of the disk image, checks its signature, and starts it.
set -eu

dir=$(cd "$1" && pwd)
work=$(mktemp -d)
volume=$work/volume
trap 'hdiutil detach -quiet "$volume" 2> /dev/null || true; rm -rf "$work"' EXIT

hdiutil attach -quiet -nobrowse -readonly -mountpoint "$volume" "$dir"/BloodLust_*_aarch64.dmg
test "$(readlink "$volume/Applications")" = /Applications
app=$work/BloodLust.app
cp -R "$volume/BloodLust.app" "$app"
codesign --verify --deep --strict "$app"
plutil -lint -s "$app/Contents/Info.plist"
test "$(lipo -archs "$app/Contents/MacOS/bloodlust")" = arm64
"$app/Contents/MacOS/bloodlust" --self-test
"$app/Contents/MacOS/bloodlust" --self-test window
python3 "$(dirname "$0")/../leave.py" "$app/Contents/MacOS/bloodlust"
