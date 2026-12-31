#!/usr/bin/env bash
# For a workflow that runs each night, given by its file name: write "code=false" when nothing that the tests depend on changed since its last night that passed, and "code=true" otherwise. A night that failed is so run again the next one. Any other event than the schedule always runs.
set -euo pipefail

if [ "$GITHUB_EVENT_NAME" != schedule ]; then
  echo "code=true"
  exit
fi

last=$(gh api "repos/$GITHUB_REPOSITORY/actions/workflows/$1/runs?event=schedule&branch=main&status=success&per_page=1" --jq '.workflow_runs[0].head_sha // ""')
if [ "$last" = "$GITHUB_SHA" ]; then
  echo "code=false"
else
  "$(dirname "$0")/code-changed.sh" "$last"
fi
