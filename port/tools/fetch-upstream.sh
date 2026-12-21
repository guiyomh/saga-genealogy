#!/usr/bin/env bash
# Recreate upstream/ as a shallow clone of the pinned Gramps release and
# check that the commit matches the one recorded in port/upstream.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
pin="$root/port/upstream.md"
dest="$root/upstream"

field() {
    sed -n "s/^| $1 | \(.*\) |\$/\1/p" "$pin"
}

repo="$(field Repository)"
tag="$(field Tag)"
commit="$(field Commit)"

if [ -z "$repo" ] || [ -z "$tag" ] || [ -z "$commit" ]; then
    echo "error: could not read Repository, Tag and Commit from $pin" >&2
    exit 1
fi

if [ -e "$dest" ]; then
    if [ "${1:-}" != "--force" ]; then
        echo "error: $dest already exists; rerun with --force to replace it" >&2
        exit 1
    fi
    rm -rf "$dest"
fi

git -c advice.detachedHead=false clone --quiet --branch "$tag" --depth 1 "$repo" "$dest"

actual="$(git -C "$dest" rev-parse HEAD)"
if [ "$actual" != "$commit" ]; then
    echo "error: $tag resolved to $actual, expected $commit (see $pin)" >&2
    exit 1
fi

echo "upstream/ is Gramps $tag at $commit"
