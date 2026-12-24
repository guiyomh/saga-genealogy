#!/usr/bin/env bash
# Make target/package/Saga.app from the release build of saga-app; with --dmg, also the disk image Saga-<version>.dmg.
#
# The bundle is signed for this Mac only ("ad hoc"), unless SAGA_SIGN_IDENTITY names a "Developer ID Application" certificate of the keychain. Without it, macOS refuses to open the copy another person downloads until they allow it in the system settings.
set -euo pipefail

cd "$(dirname "$0")/../.."
if [ "$(uname -s)" != Darwin ]; then
    echo "bundle.sh: a macOS bundle is made on macOS" >&2
    exit 1
fi
make_dmg=false
case "${1:-}" in
    "") ;;
    --dmg) make_dmg=true ;;
    *) echo "usage: bundle.sh [--dmg]" >&2; exit 2 ;;
esac
example=upstream/example/gramps/example.gramps
if [ ! -f "$example" ]; then
    echo "bundle.sh: $example is missing: run port/tools/fetch-upstream.sh" >&2
    exit 1
fi

# The oldest macOS of Info.plist: the linker writes it in the program.
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --locked -p saga-app
version=$(cargo pkgid -p saga-app | sed 's/.*[#@]//')

out=target/package
app=$out/Saga.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/saga-app "$app/Contents/MacOS/"
sed "s/@VERSION@/$version/" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
cp packaging/macos/Saga.icns packaging/macos/SagaDocument.icns "$example" LICENSE NOTICE crates/saga-chart/fonts/*-OFL.txt "$app/Contents/Resources/"
packaging/licenses/third-party.py "$app/Contents/Resources/THIRD-PARTY.txt"

identity=${SAGA_SIGN_IDENTITY:--}
options=()
if [ "$identity" != - ]; then
    # What Apple's notarization asks for.
    options=(--options runtime --timestamp)
fi
codesign --force --sign "$identity" ${options[@]+"${options[@]}"} "$app"
codesign --verify --strict --verbose "$app"
echo "$app"

if $make_dmg; then
    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT
    cp -R "$app" "$folder/"
    ln -s /Applications "$folder/Applications"
    hdiutil create -quiet -ov -format UDZO -volname Saga -srcfolder "$folder" "$out/Saga-$version.dmg"
    echo "$out/Saga-$version.dmg"
fi
