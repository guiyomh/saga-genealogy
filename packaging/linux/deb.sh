#!/usr/bin/env bash
# Make target/package/saga-genealogy_<version>_<architecture>.deb, for Debian and Ubuntu, from the release build of saga-app and of the command line.
# The package is not named `saga`, which Debian has already: SAGA GIS, whose files are in /usr/share/saga.
set -euo pipefail

cd "$(dirname "$0")/../.."
id=io.github.guiyomh.saga
example=upstream/example/gramps/example.gramps
if [ ! -f "$example" ]; then
    echo "deb.sh: $example is missing: run port/tools/fetch-upstream.sh" >&2
    exit 1
fi

# The commit is shown in About.
export SAGA_COMMIT="${SAGA_COMMIT-$(git rev-parse --short HEAD)}"
cargo build --release --locked -p saga-app -p saga-cli
version=$(cargo pkgid -p saga-app | sed 's/.*[#@]//')
architecture=$(dpkg --print-architecture)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root
install -Dm755 -s target/release/saga-app "$root/usr/bin/saga-app"
install -Dm755 -s target/release/saga "$root/usr/bin/saga"
install -Dm644 packaging/linux/$id.desktop "$root/usr/share/applications/$id.desktop"
install -Dm644 packaging/linux/$id.xml "$root/usr/share/mime/packages/$id.xml"
install -Dm644 crates/saga-app/assets/icons/saga-logo.svg "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 packaging/icons/saga-document.svg "$root/usr/share/icons/hicolor/scalable/mimetypes/application-x-saga-tree.svg"
install -Dm644 packaging/icons/saga-lock.svg "$root/usr/share/icons/hicolor/scalable/mimetypes/application-x-saga-lock.svg"
install -Dm644 "$example" "$root/usr/share/saga-genealogy/example.gramps"
install -Dm644 -t "$root/usr/share/doc/saga-genealogy" LICENSE crates/saga-chart/fonts/*-OFL.txt
install -Dm644 NOTICE "$root/usr/share/doc/saga-genealogy/copyright"
packaging/licenses/third-party.py "$work/THIRD-PARTY.txt"
install -Dm644 -t "$root/usr/share/doc/saga-genealogy" "$work/THIRD-PARTY.txt"

# The libraries the programs are linked to; saga-app loads the graphics driver's when it starts.
mkdir -p "$work/debian"
printf 'Source: saga-genealogy\n\nPackage: saga-genealogy\nArchitecture: any\n' > "$work/debian/control"
libraries=$(cd "$work" && dpkg-shlibdeps -O root/usr/bin/saga-app root/usr/bin/saga | sed -n 's/^shlibs:Depends=//p')

mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: saga-genealogy
Version: $version
Architecture: $architecture
Maintainer: The Saga Genealogy contributors <https://github.com/guiyomh/saga-genealogy>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $libraries, libvulkan1
Recommends: mesa-vulkan-drivers
Section: misc
Priority: optional
Homepage: https://github.com/guiyomh/saga-genealogy
Description: Genealogy program
 Saga builds and explores family trees, reads and writes GEDCOM and Gramps XML,
 and prints reports and charts. It is a port of Gramps with a new interface.
EOF
mkdir -p target/package
dpkg-deb --root-owner-group --build "$root" target/package/
