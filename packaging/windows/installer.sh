#!/usr/bin/env bash
# Make target/package/Saga-<version>-setup.exe, the installer for Windows, from the release build of saga-app and of the command line. Run it in Git Bash, with NSIS installed (https://nsis.sourceforge.io).
#
# The installer is not signed: Windows warns the person who downloads it, once, and they choose "More info", then "Run anyway".
set -euo pipefail

cd "$(dirname "$0")/../.."
if [ "${OS-}" != Windows_NT ]; then
    echo "installer.sh: the Windows installer is made on Windows" >&2
    exit 1
fi
example=upstream/example/gramps/example.gramps
if [ ! -f "$example" ]; then
    echo "installer.sh: $example is missing: run port/tools/fetch-upstream.sh" >&2
    exit 1
fi
PATH=$PATH:"/c/Program Files (x86)/NSIS"

# The commit is shown in About.
export SAGA_COMMIT="${SAGA_COMMIT-$(git rev-parse --short HEAD)}"
# The C library goes in the programs: a computer may not have Microsoft's.
export RUSTFLAGS="-C target-feature=+crt-static"
cargo build --release --locked -p saga-app -p saga-cli
version=$(cargo pkgid -p saga-app | sed 's/.*[#@]//')

files=target/package/windows
rm -rf "$files"
mkdir -p "$files"
cp target/release/saga-app.exe target/release/saga.exe packaging/windows/*.ico "$example" crates/saga-chart/fonts/*-OFL.txt "$files/"
cp LICENSE "$files/LICENSE.txt"
cp NOTICE "$files/NOTICE.txt"
PYTHONUTF8=1 python packaging/licenses/third-party.py "$files/THIRD-PARTY.txt"

# With `-` for its options, Git Bash does not take them for paths.
makensis -V3 -WX "-DVERSION=$version" "-DFILES=$(cygpath -w "$PWD/$files")" "-DOUTPUT=$(cygpath -w "$PWD/target/package/Saga-$version-setup.exe")" packaging/windows/installer.nsi
echo "target/package/Saga-$version-setup.exe"
