#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
export CARGO_TARGET_DIR="$PWD/target"
app=dist/Pinpoint.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" target/Pinpoint.iconset
for arch in aarch64 x86_64; do
  cargo build --locked --release --target "$arch-apple-darwin"
done
cp macos/Info.plist "$app/Contents/Info.plist"
cp LICENSE THIRD-PARTY-NOTICES.txt licenses/LiquidGlass-MIT.txt "$app/Contents/Resources/"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/pinpoint -output "$app/Contents/MacOS/Pinpoint"
lipo "$app/Contents/MacOS/Pinpoint" -verify_arch x86_64 arm64
for n in 16 32 128 256 512; do
  sips -z "$n" "$n" assets/icon.png --out "target/Pinpoint.iconset/icon_${n}x${n}.png" >/dev/null
  sips -z "$((n*2))" "$((n*2))" assets/icon.png --out "target/Pinpoint.iconset/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns target/Pinpoint.iconset -o "$app/Contents/Resources/Pinpoint.icns"
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
ditto -c -k --keepParent "$app" dist/Pinpoint-macOS-universal.zip
