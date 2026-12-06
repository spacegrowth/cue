#!/bin/bash
# Cue's Rust tests (the app's library, `cargo test --lib`) as several programs side by side (#1421).
#
#   scripts/rust-tests.sh [--skip-file <file>] [name…]
#
# Every test, or only the ones named (in full, as cargo's "test … ok/FAILED" lines name them); the names in
# <file> (one a line) are left out. Run from anywhere in a checkout; the build is the checkout's own.
#
# Why: most of Cue's tests start a whole pretend Cue (a World, src-tauri/src/testing/world.rs) that sets what belongs
# to the whole test program (CUE_HOME, the clock, the database), so they take turns at one lock
# (db::test_turn) and run strictly one after another: ten minutes on one core. A program of its own has its own of
# each of those, so the tests are dealt out to CUE_RUST_SHARDS programs (6 unless said) that run at the same time,
# each still taking turns within itself. Dealt in turn (1st to program 1, 2nd to 2, …) over the sorted names, so
# each program gets its share of every area's tests (the Desk's, which are half the time, spread over all six).
# Each program runs through cargo's runner (scripts/test-runner.sh: a private copy of the program), from src-tauri,
# where cargo test runs it, and all write to this script's output as libtest does: "test <name> ... <result>" a line,
# then each program's own "failures:" and "test result:". The exit is 1 when any program failed.
#
# A run of every test takes the whole Mac, so only one goes at a time across this repository's copies (the turn
# scripts/test-runner.sh keeps for a full run; each program here names its tests, so it takes no turn itself), and a
# Desk item's copy doesn't make one unless CUE_FULL_RUN=1 (tests/run.sh card, then the run after landing).
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SHARDS="${CUE_RUST_SHARDS:-6}"
skip_file=""
if [ "${1:-}" = --skip-file ]; then skip_file="${2:-}"; shift 2; fi
named=("$@")

if [ ${#named[@]} -eq 0 ] && [ "${CUE_FULL_RUN:-}" != 1 ] && [[ "$ROOT" =~ /\.claude/worktrees/desk-[0-9]+$ ]]; then
  echo "rust-tests: not run. This is a Desk item's copy, and a full run of Cue's tests is left to the run after landing." >&2
  echo "rust-tests: run tests/run.sh card instead: it runs the tests for what you changed. (CUE_FULL_RUN=1 runs everything anyway.)" >&2
  exit 1
fi

cd "$ROOT/src-tauri" || exit 1
work="$(mktemp -d "${TMPDIR:-/tmp}/cue-rust-tests.XXXXXX")" || exit 1
pids=()
cleanup() {
  local p
  for p in ${pids[@]+"${pids[@]}"}; do kill "$p" 2>/dev/null; done
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

# Built, and its tests listed, by cargo test itself: its runner (scripts/test-runner.sh) writes down the program and
# the settings cargo runs it with (CUE_TEST_ENV_TO), for the programs below to run with the same.
# Off macOS the repository names no runner (.cargo/config.toml), so it's named here.
runner=()
[ "$(uname -s)" = Darwin ] || runner=(--config "target.'cfg(all())'.runner = '$ROOT/scripts/test-runner.sh'")
CUE_TEST_ENV_TO="$work/env" cargo test ${runner[@]+"${runner[@]}"} --lib -- --list >"$work/listed" || { echo "rust-tests: the test program didn't build" >&2; exit 1; }
[ -s "$work/env" ] || { echo "rust-tests: cargo didn't run the test program through scripts/test-runner.sh" >&2; exit 1; }

# Every test the program has, or the ones named that it has; less the ones to skip.
LC_ALL=C sed -n 's/: test$//p' "$work/listed" | LC_ALL=C sort -u >"$work/all"
if [ ${#named[@]} -gt 0 ]; then
  printf '%s\n' "${named[@]}" | LC_ALL=C sort -u | LC_ALL=C comm -12 "$work/all" - >"$work/run"
else
  cp "$work/all" "$work/run"
fi
if [ -n "$skip_file" ] && [ -s "$skip_file" ]; then
  LC_ALL=C sort -u "$skip_file" | LC_ALL=C comm -23 "$work/run" - >"$work/run.left"
  mv -f "$work/run.left" "$work/run"
fi
if [ ! -s "$work/run" ]; then
  echo "rust-tests: no test to run"
  exit 0
fi

# A run of every test waits for any other full run of this repository's copies to end (scripts/test-runner.sh's turn).
if [ ${#named[@]} -eq 0 ]; then
  shared="$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" || shared=""
  if [ -d "$shared" ] && command -v lockf >/dev/null 2>&1; then
    exec 9>>"$shared/cue-full-test-run.lock"
    if ! lockf -s -t 0 9; then
      echo "rust-tests: another full test run of this repository is going (in another copy); waiting for its end…" >&2
      until lockf -s -t 0 9; do sleep "${CUE_TEST_LOCK_POLL:-5}"; done
      echo "rust-tests: its turn is over; running." >&2
    fi
  fi
fi

# Dealt out in turn.
LC_ALL=C awk -v n="$SHARDS" -v dir="$work" '{ print > (dir "/shard-" ((NR - 1) % n)) }' "$work/run"
echo "rust-tests: $(wc -l <"$work/run" | tr -d ' ') tests in $(find "$work" -name 'shard-*' | wc -l | tr -d ' ') programs side by side"
for shard in "$work"/shard-*; do
  names=()
  while IFS= read -r n; do names+=("$n"); done <"$shard"
  # Without the turn's file open: a program a test leaves running mustn't hold the turn after the run.
  # shellcheck disable=SC1091
  (. "$work/env"; exec "$ROOT/scripts/test-runner.sh" "$lib" --exact "${names[@]}") 9>&- &
  pids+=($!)
done
failed=0
for p in "${pids[@]}"; do wait "$p" || failed=1; done
pids=()
exit "$failed"
