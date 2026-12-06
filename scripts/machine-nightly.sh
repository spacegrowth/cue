#!/bin/bash
# The Desk's end-to-end rig (scripts/test-desk-e2e.sh, docs/dev/desk-e2e.md) on another machine, as the nightly
# report loop runs it (scripts/loop-checks.sh nightly --machine <ssh alias>). Each night is one line of
# ~/Library/Logs/Cue/other-machine/history.log, which a release reads instead of running the rig there itself
# (scripts/release/gates.sh, docs/dev/releasing.md).
#
#   scripts/machine-nightly.sh run <ssh alias>               the rig on that machine, at this checkout's commit
#   scripts/machine-nightly.sh search <ssh alias> <seconds>  after a failed run: the culprit, in that much time
#
# Run it in a detached checkout of its own (the loop's folder), never one holding work: search moves it to earlier
# commits and puts it back. The rig gives everything it runs on the machine a scratch home folder of its own and
# makes its own throwaway projects, so nothing of yours there is read or changed.
#
# history.log, one line a run, tab-separated: seconds since 1970, date and time, PASS / FAIL / NOT RUN, the commit in
# full, then the rig's summary ("11 bugs, 11 passed, 0 failed") and, for a FAIL, "failed: #<bug> #<bug>…".
# The rig's whole output is latest.log beside it.
#
# search halves the first-parent commits since the last PASS (none on record: nothing to search) for the first one
# where any of the failed bugs fails, running the whole rig at each (its checks can't be run one by one), and stops
# when the next run wouldn't fit in <seconds>. Its last line is "culprit: <commit> <subject>", or the commits the
# culprit is still among. A commit where the rig can't run ends the search there.
#
# Exit (run): 0 passed, 1 failed, 3 not run (the rig's own: a full run going on this Mac). search: 0.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2
OUT="${CUE_MACHINE_NIGHTLY_DIR:-$HOME/Library/Logs/Cue/other-machine}"
HISTORY="$OUT/history.log"
mkdir -p "$OUT"
usage() { echo "usage: scripts/machine-nightly.sh run <ssh alias> | search <ssh alias> <seconds>" >&2; exit 2; }
what="${1:-}"
MACHINE="${2:-}"
[ -n "$MACHINE" ] || usage

# The rig at the checkout's commit, its output in file $1. Its status: 0 passed, 1 failed, 3 couldn't run.
rig() {
  scripts/test-desk-e2e.sh --machine "$MACHINE" >"$1" 2>&1
}

# The bugs that failed in rig output $1, "#<n>" each, on one line.
failed_bugs() {
  grep -E '^[[:space:]]*#[0-9]+[[:space:]]+FAIL' "$1" | awk '{ print $1 }' | sort -u | tr '\n' ' ' | sed 's/ $//'
}

run() {
  local at status summary verdict bugs
  at="$(git rev-parse HEAD)"
  rig "$OUT/latest.log"
  status=$?
  summary="$(grep -E '^desk e2e: ' "$OUT/latest.log" | tail -1 | sed 's/^desk e2e: //')"
  case "$status" in
    0) verdict=PASS ;;
    3) verdict="NOT RUN" ;;
    *) verdict=FAIL ;;
  esac
  bugs="$(failed_bugs "$OUT/latest.log")"
  printf '%s\t%s\t%s\t%s\t%s\n' "$(date +%s)" "$(date '+%Y-%m-%d %H:%M')" "$verdict" "$at" \
    "${summary}${bugs:+; failed: $bugs}" >>"$HISTORY"
  echo "other machine: $verdict at $(git log -1 --format='%h %s' "$at")${summary:+: $summary}"
  grep -E '^[[:space:]]*#[0-9]+[[:space:]]+(PASS|FAIL)' "$OUT/latest.log"
  if [ "$verdict" != PASS ]; then
    tail -15 "$OUT/latest.log"
  fi
  return "$status"
}

# Whether any of the bugs in $2 fails at commit $1 with the rig: 0 yes, 1 no, 2 it couldn't run there.
fails_at() {
  local bug found
  git checkout -q --detach "$1" 2>/dev/null || return 2
  rig "$OUT/search.log"
  [ $? = 3 ] && return 2
  grep -qE '^desk e2e: [0-9]+ bugs' "$OUT/search.log" || return 2
  found=" $(failed_bugs "$OUT/search.log") "
  for bug in $2; do
    case "$found" in *" $bug "*) return 0 ;; esac
  done
  return 1
}

search() {
  local budget="${1:-}" at last good bugs n lo hi mid took started commits c t0
  [[ "$budget" =~ ^[0-9]+$ ]] || usage
  started=$SECONDS
  at="$(git rev-parse HEAD)"
  last="$(tail -1 "$HISTORY" 2>/dev/null)"
  if [ "$(cut -f3 <<<"$last")" != FAIL ] || [ "$(cut -f4 <<<"$last")" != "$at" ]; then
    echo "other machine: no failed run at this commit to search from"
    return 0
  fi
  bugs="$(cut -f5 <<<"$last" | sed -n 's/.*failed: //p')"
  good="$(awk -F'\t' '$3 == "PASS" { c = $4 } END { print c }' "$HISTORY")"
  if [ -z "$good" ] || ! git merge-base --is-ancestor "$good" "$at" 2>/dev/null; then
    echo "other machine: no earlier pass on record to search from: the culprit is anywhere before $(git rev-parse --short "$at")"
    return 0
  fi
  if [ -z "$bugs" ]; then
    echo "other machine: the run failed naming no bug (the rig itself): not searched"
    return 0
  fi
  commits=()
  while read -r c; do commits+=("$c"); done < <(git rev-list --first-parent --reverse "$good..$at")
  n=${#commits[@]}
  # commits[lo] passes (lo = -1: the last pass itself), commits[hi] fails.
  lo=-1
  hi=$((n - 1))
  # How long one rig run takes: the first is taken as 5 minutes, then each is timed.
  took=300
  while [ $((hi - lo)) -gt 1 ]; do
    if [ $((SECONDS - started + took)) -gt "$budget" ]; then break; fi
    mid=$(((lo + hi) / 2))
    t0=$SECONDS
    fails_at "${commits[$mid]}" "$bugs"
    case $? in
      0) hi=$mid ;;
      1) lo=$mid ;;
      *) echo "other machine: the rig couldn't run at $(git rev-parse --short "${commits[$mid]}"): search stopped"; break ;;
    esac
    took=$((SECONDS - t0))
  done
  git checkout -q --detach "$at"
  if [ $((hi - lo)) = 1 ]; then
    echo "other machine: culprit: $(git log -1 --format='%h %s' "${commits[$hi]}") (failed: $bugs)"
  else
    echo "other machine: culprit not found in time; it is one of these $((hi - lo)) commits (failed: $bugs):"
    for ((mid = lo + 1; mid <= hi; mid++)); do git log -1 --format='  %h %s' "${commits[$mid]}"; done
  fi
}

main() {
  case "$what" in
    run) run ;;
    search) search "${3:-}" ;;
    *) usage ;;
  esac
}
# On one line: bash reads a script as it runs it, and search changes this file on disk under it.
main "$@"; exit $?
