#!/usr/bin/env bash
# Write "retry=true" when a finished run stopped only because GitHub had no machine to give to some of its jobs, and "retry=false" otherwise: a test that failed, or a run that someone cancelled, is not run again.
# Usage: no-machine.sh <run> <attempt>, with GH_REPO and GH_TOKEN.
set -euo pipefail

run=$1
attempt=$2
# Each job that did not pass: its number, how it ended, and the machine it had, if any.
stopped=$(gh api "repos/$GH_REPO/actions/runs/$run/attempts/$attempt/jobs?per_page=100" \
  --jq '.jobs[] | select(.conclusion != "success" and .conclusion != "skipped") | "\(.id) \(.conclusion) \(.runner_name // "")"')

retry=false
while read -r job conclusion machine; do
  [ -n "$job" ] || continue
  # A cancelled job without a machine may also be one that someone cancelled while it waited: only GitHub's message tells them apart.
  if [ "$conclusion" = cancelled ] && [ -z "$machine" ] &&
    gh api "repos/$GH_REPO/check-runs/$job/annotations" --jq '.[].message' | grep 'not acquired by Runner' >/dev/null; then
    retry=true
  else
    retry=false
    break
  fi
done <<<"$stopped"
echo "retry=$retry"
