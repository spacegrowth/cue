#!/bin/bash
# Cargo's runner for this repository's programs (.cargo/config.toml).
#
# A test program runs from a private copy, never from target/: a build that rewrites or replaces the program at
# its target/ path while a run still uses it makes macOS refuse every process that run starts (the kernel logs
# "ASP: Security policy would not allow process … cue_lib-…"), and a test run that keeps starting processes
# then floods syspolicyd until the whole Mac stops responding. Sessions share this checkout and its target/,
# so one session's build during another's test run is ordinary. Anything else (cargo run) runs where it is.
set -e
bin="$1"
shift
# Asked by scripts/rust-tests.sh (#1421): the program and the settings cargo runs it with (RUSTUP_TOOLCHAIN, CARGO_*,
# the library path), written to that file, so the programs it starts side by side run as cargo test would run them.
if [ -n "${CUE_TEST_ENV_TO:-}" ]; then
  { export -p | grep -v '^declare -x CUE_TEST_ENV_TO='; printf 'lib=%q\n' "$bin"; } >"$CUE_TEST_ENV_TO"
  unset CUE_TEST_ENV_TO
fi
case "$bin" in
  */deps/*) ;;
  *) exec "$bin" "$@" ;;
esac
# The run's own folder, gone with the run, passed or failed (#1997): the private copy, and the temporary folder the tests
# get as theirs ($TMPDIR). What they left used to stay in yours for good, some 88,000 folders. Its name is short: a
# socket's whole path has to fit in 103 characters on macOS, and yours takes 48 of them.
#
# In use is a lock on its .in-use, taken through a file the test program, and everything it starts, keeps open: the
# system lets go of it when the last of them ends, however it ends. So a later run clears a killed run's folder exactly
# when nothing uses it, whatever its age, and never one of a run still going.
runs="${TMPDIR:-/tmp}"
runs="${runs%/}/cue-t"
mkdir -p "$runs"
# Take the lock on open file number $1, if it's free. Where there's no way to lock, never: nothing is cleared.
hold() {
  if command -v lockf >/dev/null 2>&1; then lockf -s -t 0 "$1"
  elif command -v flock >/dev/null 2>&1; then flock -n "$1"
  else return 1; fi
}
# Everything in folder $1, then the folder: .in-use last, so one that couldn't be cleared whole is still a later run's to
# clear. A folder a test closed to writing is opened first.
clear_run() {
  local rest=(find "$1" -mindepth 1 -maxdepth 1 ! -name .in-use)
  "${rest[@]}" -exec rm -rf {} + 2>/dev/null || { chmod -R u+rwX "$1"; "${rest[@]}" -exec rm -rf {} +; } 2>/dev/null || return 0
  rm -rf "$1" 2>/dev/null || true
}
# "on" is written in .in-use once its lock is held: without it, a run is just starting there.
for old in "$runs"/??????; do
  [ -s "$old/.in-use" ] || continue
  ( if hold 7; then clear_run "$old"; fi ) 7<"$old/.in-use" 2>/dev/null || true
done
tmp="$(mktemp -d "$runs/XXXXXX")"
trap 'clear_run "$tmp"' EXIT
# Stopped by a signal: bash gets to these once the program has ended, so its folder isn't taken from under it.
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
exec 8>"$tmp/.in-use"
if hold 8; then echo on >&8; fi
# Its real path ($TMPDIR is under /var, a link to /private/var): Tauri refuses to start an updater from a program
# whose path goes through a link, so every updater test would fail from the copy.
copy="$(cd "$tmp" && pwd -P)/$(basename "$bin")-$$"
# A clone (instant, no extra space on APFS), keeping the program's times: a test reads them.
cp -cp "$bin" "$copy" 2>/dev/null || cp -p "$bin" "$copy"

# A full run of Cue's tests (no test named: every one) takes the whole Mac's attention for minutes, so only one goes at
# a time across all of this repository's copies (its worktrees share one git folder, where the turn is kept); another
# waits for it. A run of some tests by name goes at once.
full=1
case "$(basename "$bin")" in cue_lib-*) ;; *) full=0 ;; esac
skip_value=0
listing=0
for a in "$@"; do
  if [ "$skip_value" = 1 ]; then skip_value=0; continue; fi
  case "$a" in
    --list) listing=1 ;;
    --skip|--test-threads|--format|--logfile|--color|--shuffle-seed|-Z) skip_value=1 ;;
    -*) ;;
    *) full=0 ;;
  esac
done
# A Desk item's copy (.claude/worktrees/desk-<number>) doesn't make a full run at all: its session runs the tests for
# what it changed (tests/run.sh card), and every test runs once after landing. CUE_FULL_RUN=1 goes ahead anyway
# (tests/run.sh card sets it for a wide card). Naming the tests (--list) is no run.
if [ "$full" = 1 ] && [ "$listing" = 0 ] && [ "${CUE_FULL_RUN:-}" != 1 ]; then
  top="$(git rev-parse --show-toplevel 2>/dev/null)" || top="$PWD"
  if [[ "$top" =~ /\.claude/worktrees/desk-[0-9]+$ ]]; then
    echo "test-runner: not run. This is a Desk item's copy, and a full run of Cue's tests is left to the run after landing." >&2
    echo "test-runner: run tests/run.sh card instead: it runs the tests for what you changed. (CUE_FULL_RUN=1 runs everything anyway.)" >&2
    exit 1
  fi
fi
# Naming the tests (--list) takes no turn either: it runs nothing.
if [ "$full" = 1 ] && [ "$listing" = 0 ]; then
  shared="$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" || shared=""
  [ -d "$shared" ] || shared="$runs"
  lock="$shared/cue-full-test-run.lock"
  exec 9>>"$lock"
  # Asked again every few seconds, sleeping in between: lockf waiting on a descriptor (`lockf -s 9`) spins a whole
  # processor core for as long as it waits.
  if ! lockf -s -t 0 9; then
    echo "test-runner: another full test run of this repository is going (in another copy); waiting for its end…" >&2
    until lockf -s -t 0 9; do sleep "${CUE_TEST_LOCK_POLL:-5}"; done
    echo "test-runner: its turn is over; running." >&2
  fi
fi

set +e
# Without the turn's file open: a program a test leaves running mustn't hold the turn after the run.
# CUE_TEST_KEPT_TMP: your temporary folder, for the one small program every run shares (fake_claude::runner): macOS checks
# a program it hasn't run before, one at a time, and with a new one in each run the tests waited seconds for it.
CUE_TEST_KEPT_TMP="${runs%/cue-t}" TMPDIR="$tmp" "$copy" "$@" 9>&-
exit $?
