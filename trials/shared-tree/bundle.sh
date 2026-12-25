#!/usr/bin/env bash
# Make "target/Essai Saga.app", for both kinds of Mac, signed ad hoc as packaging/macos/bundle.sh signs Saga.
set -euo pipefail
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=11.0
for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --target "$target"
done
app="target/Essai Saga.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
lipo -create -output "$app/Contents/MacOS/saga-connection-trial" target/{aarch64,x86_64}-apple-darwin/release/saga-connection-trial
cp Info.plist "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
