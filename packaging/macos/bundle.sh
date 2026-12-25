#!/usr/bin/env bash
# Make target/package/Saga.app from the release build of saga-app, with the command line `saga` beside it; with --dmg, also the disk image Saga-<version>.dmg.
#
# The bundle is signed without a certificate ("ad hoc"), which Apple's processors require: Saga does not pay for Apple's membership (port/plans/etape-9.md). macOS refuses the copy a person downloads until they allow it in System Settings > Privacy & Security.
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
# The commit is shown in About.
export SAGA_COMMIT="${SAGA_COMMIT-$(git rev-parse --short HEAD)}"
cargo build --release --locked -p saga-app -p saga-cli
version=$(cargo pkgid -p saga-app | sed 's/.*[#@]//')

out=target/package
app=$out/Saga.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/saga-app target/release/saga "$app/Contents/MacOS/"
sed "s/@VERSION@/$version/" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
cp packaging/macos/*.icns "$example" LICENSE NOTICE crates/saga-chart/fonts/*-OFL.txt "$app/Contents/Resources/"
packaging/licenses/third-party.py "$app/Contents/Resources/THIRD-PARTY.txt"

# A program inside is signed before the bundle that holds it.
codesign --force --sign - "$app/Contents/MacOS/saga"
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
echo "$app"

if $make_dmg; then
    # dmgbuild sets the window without the Finder, which GitHub's machines do not let a script drive.
    tools=$out/dmgbuild
    if [ ! -x "$tools/bin/dmgbuild" ]; then
        python3 -m venv "$tools"
        "$tools/bin/pip" install --quiet --disable-pip-version-check dmgbuild==2.0.0 ds_store==1.3.4 mac_alias==2.2.4
    fi
    dmg=$out/Saga-$version.dmg
    rm -f "$dmg"
    "$tools/bin/dmgbuild" -s packaging/macos/dmg/settings.py -D app="$app" -D folder=packaging/macos/dmg "Saga Genealogy" "$dmg"
    echo "$dmg"
fi
