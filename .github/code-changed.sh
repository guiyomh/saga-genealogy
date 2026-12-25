#!/usr/bin/env bash
# Write "code=false" when every file changed since the commit given is a text or an image for people (Markdown files, docs/), and "code=true" otherwise, or when that commit is not known: when in doubt, continuous integration builds and tests.
set -euo pipefail

base=${1:-}
if ! git rev-parse --quiet --verify "$base^{commit}" >/dev/null; then
  echo "code=true"
  exit
fi

# With --no-renames, a file moved out of the code counts as deleted there.
changed=$(git diff --name-only --no-renames "$base" HEAD)
if [ -n "$changed" ] && ! grep -qvE '^docs/|\.md$' <<<"$changed"; then
  echo "code=false"
else
  echo "code=true"
fi
