#!/bin/bash
# A full day of made-up Desk work, many times over (docs/dev/long-day.md): days with new seeds on a fast clock, the rules
# that must always hold checked after each step. One that breaks a rule fails the run, with its seed and the fewest steps
# that still break it. On a pretend Cue of its own: no real data, no real machine, no model calls, and nothing is sent.
#
#   scripts/test-long-day.sh [minutes]          new seeds for that long (20 unless told)
#   scripts/test-long-day.sh --seed 12[,13…]    these days again
#   scripts/test-long-day.sh --play "here: file 1/0; wait 0/20"    the day written there, each step and message said
#
# CUE_DAY_STEPS: how many steps a day has (200). CUE_DAY_SHRINK_SECS: how long cutting one down may take (300).
set -uo pipefail
cd "$(dirname "$0")/../src-tauri" || exit 1
usage() { sed -n 's/^#   //p' ../scripts/test-long-day.sh >&2; exit 2; }
case "${1:-}" in
  --seed) [[ "${2:-}" =~ ^[0-9]+(,[0-9]+)*$ ]] || usage; export CUE_DAY_SEEDS="$2" ;;
  --play) [ -n "${2:-}" ] || usage; export CUE_DAY_PLAY="$2" ;;
  "") ;;
  *) [[ "$1" =~ ^[1-9][0-9]*$ ]] || usage; export CUE_DAY_MINUTES="$1" ;;
esac
log="$(mktemp "${TMPDIR:-/tmp}/cue-long-day.XXXXXX")" || exit 1
trap 'rm -f "$log"' EXIT
# Cue's own notes of what it did (stderr, "cue: …") are left out: thousands of lines a day.
cargo test -q --lib -- --ignored --nocapture desk_setups::long_day::long_run 2>&1 | grep -v --line-buffered '^cue: ' | tee "$log"
status=${PIPESTATUS[0]}
grep -q '^running 1 test' "$log" || { echo "long day: not run (said above)" >&2; exit 1; }
exit "$status"
