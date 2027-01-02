#!/usr/bin/env bash
# Tell continuous integration whether a change calls for its long jobs: write "code=false" when it does not, and "code=true" otherwise, or when the commit to compare with is not known: when in doubt, it builds and tests.
#
# Usage: code-changed.sh [--but-versions] <commit> [path...]
#
# Without a path, the question is whether the Rust tests can give another result: they can't when only files that no crate reads have changed. With paths, as Git takes them, any change there counts, and nothing elsewhere.
#
# --but-versions sets aside the workflows where only the version of actions has changed ("uses: actions/checkout@v4" to "@v7").
set -euo pipefail

but_versions=false
if [ "${1:-}" = --but-versions ]; then
  but_versions=true
  shift
fi
base=${1:-}
shift || true
if ! git rev-parse --quiet --verify "$base^{commit}" >/dev/null; then
  echo "code=true"
  exit
fi

# Whether the Rust tests depend on this file. What is not named here counts.
tests_read() {
  case $1 in
    # What the tests run on, and with what.
    .github/workflows/ci.yml | .github/workflows/tests.yml | .github/run-tests.py) return 0 ;;
    # Gramps' files, which the tests read: the script fetches the version that the other names.
    port/tools/fetch-upstream.sh | port/upstream.md) return 0 ;;
    # The examples that say what the engine answers.
    docs/specs/examples/*) return 0 ;;
    # The words of Saga in a GEDCOM file, each with its paragraph.
    docs/gedcom.md) return 0 ;;
    # The methods for the AI assistants, which are built into the program.
    crates/saga-cli/src/mcp/method/*.md) return 0 ;;
    # The icon and the name of the program on Windows (crates/saga-app/build.rs).
    packaging/windows/*.rc | packaging/windows/*.ico) return 0 ;;
    # Texts for people and for agents.
    *.md | docs/* | .claude/* | .agents/*) return 1 ;;
    # Checked by other jobs, or by hand.
    .github/* | codecov.yml | deny.toml | extension/* | justfile | packaging/* | port/* | site/*) return 1 ;;
  esac
}

# A file of the commit given, without the versions of the actions: "v7", or a commit. Another name after the @ is not one: "dtolnay/rust-toolchain@stable" chooses the compiler.
without_versions() {
  git show "$1:$2" | sed -E 's/^( *(- )?uses: [^@ ]+)@(v[0-9.]+|[0-9a-f]{40})( *#.*)?$/\1/'
}

only_versions() {
  [[ $1 == .github/workflows/* ]] || return 1
  local before after
  # A workflow that is new or deleted is more than a version.
  before=$(without_versions "$base" "$1" 2>/dev/null) && after=$(without_versions HEAD "$1" 2>/dev/null) && [ "$before" = "$after" ]
}

# With --no-renames, a file moved out of the code counts as deleted there. With quotePath, a name with an accent would come in quotes.
changed=$(git -c core.quotePath=false diff --name-only --no-renames "$base" HEAD -- "$@")
while IFS= read -r file; do
  [ -n "$file" ] || continue
  if [ $# = 0 ] && ! tests_read "$file"; then continue; fi
  if $but_versions && only_versions "$file"; then continue; fi
  echo "$file calls for it" >&2
  echo "code=true"
  exit
done <<<"$changed"
echo "code=false"
