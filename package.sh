#!/bin/sh
set -eu
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=14.0
target="${CARGO_TARGET_DIR:-target}"
app="$target/BubbleSift.app"
bin="$app/Contents/MacOS"
res="$app/Contents/Resources"
mkdir -p "$bin" "$res" "$target/BubbleSift.iconset" "$target/swift-cache"
cargo build --release --locked
cp "$target/release/bubblesift" "$bin/bubblesift"
cp mac/Info.plist "$app/Contents/Info.plist"
swiftc -target "$(uname -m)-apple-macosx$MACOSX_DEPLOYMENT_TARGET" -swift-version 5 -O \
  -module-cache-path "$target/swift-cache" mac/Assist.swift -o "$bin/bubblesift-ax"
"$bin/bubblesift-ax" --self-test
swiftc -module-cache-path "$target/swift-cache" mac/Icon.swift -o "$target/icon-builder"
"$target/icon-builder" "$target/BubbleSift.iconset"
iconutil -c icns "$target/BubbleSift.iconset" -o "$res/BubbleSift.icns"
codesign --force --sign - "$bin/bubblesift-ax"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
echo "Built $app"
