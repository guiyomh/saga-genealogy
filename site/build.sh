#!/usr/bin/env bash
# Build the web site in site/public/, then check it.
#
# Usage: site/build.sh [--here] [--serve]
#
# The guide, what is new and the files to download are those of the latest version published on GitHub: what is only in main is not announced. --here takes the guide and what is new from this checkout instead, to check them before a release. --serve shows the site on this computer instead of building it.
set -euo pipefail
cd "$(dirname "$0")/.."
repository=guiyomh/saga-genealogy
here=false serve=false
for argument in "$@"; do
  case $argument in
    --here) here=true ;;
    --serve) serve=true ;;
    *) echo "unknown argument: $argument" >&2; exit 2 ;;
  esac
done

released=site/.released
rm -rf "$released" site/public
mkdir -p "$released"
# With a token, GitHub answers more often.
curl -fsSL --retry 3 ${GITHUB_TOKEN:+-H "Authorization: Bearer $GITHUB_TOKEN"} "https://api.github.com/repos/$repository/releases/latest" |
  python3 -c 'import json, sys
release = json.load(sys.stdin)
files = [{"name": f["name"], "size": f["size"], "url": f["browser_download_url"]} for f in release["assets"]]
json.dump({"tag": release["tag_name"], "version": release["tag_name"].removeprefix("v"), "files": files}, sys.stdout)' >"$released/release.json"
tag=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["tag"])' "$released/release.json")

if $here; then
  mkdir -p "$released/docs"
  cp -R docs/guide "$released/docs/guide"
  cp CHANGELOG.md CHANGELOG.fr.md "$released/"
else
  git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null || git fetch --quiet --depth 1 origin "refs/tags/$tag:refs/tags/$tag"
  git archive "refs/tags/$tag" docs/guide CHANGELOG.md CHANGELOG.fr.md | tar -x -C "$released"
fi

if $serve; then exec hugo server --source site; fi
hugo --source site --minify --panicOnWarning
python3 site/check.py
python3 -B site/check_test.py
