#!/bin/bash
# The check commands of Cue's two report loops (docs/checks.md; docs/reviews/bug-loop-approach.md, B4):
#   scripts/loop-checks.sh daily     the fast tests: build, code check, Rust tests, node tests, window tests
#   scripts/loop-checks.sh nightly [--machine <ssh alias>]
#                                    the real-Claude send scenarios (tests/real/run.sh send), each capped in dollars;
#                                    with --machine, first the Desk's end-to-end rig on that machine, and on a failure
#                                    a search for the commit that broke it (scripts/machine-nightly.sh)
# Each loop works in a detached git worktree of its own. This moves that worktree to the repository's local main
# first, so the loop tests what landed last, pushed or not. It refuses a checkout on a branch, or one with changes to
# tracked files, so it never moves anybody's work.
# Exit 0: everything passed. Otherwise each thing that failed is said on a line of its own ("FAILED: <what>"), with
# the end of its log; the full logs are in the worktree's git folder (loop-checks/).
# A loop's check is cut off at 20 minutes (src-tauri/src/loop_check.rs): the daily run takes about 10 with a warm
# build. The nightly's real-Claude spend is capped per scenario by CUE_REAL_CAP (2 dollars unless said; 5 scenarios,
# 3 at a time): that spend is the tests', not the loop session's, so the loop's own spend limit doesn't cover it.
# --warm: only make it buildable and build what that loop's check builds, nothing tested: a loop's setup step, so
# its first check (which Start runs once) isn't cut off by a cold build.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2
what="${1:-}"
case "$what" in daily | nightly) ;; *) echo "usage: scripts/loop-checks.sh daily|nightly [--warm]" >&2; exit 2 ;; esac
warm=0
at_main=0
machine=""
args=("${@:2}")
for ((i = 0; i < ${#args[@]}; i++)); do
  case "${args[$i]}" in
    --warm) warm=1 ;;
    --at-main) at_main=1 ;;
    --machine) i=$((i + 1)); machine="${args[$i]:-}"; [ -n "$machine" ] || { echo "usage: --machine <ssh alias>" >&2; exit 2; } ;;
    *) echo "usage: scripts/loop-checks.sh daily|nightly [--machine <ssh alias>] [--warm]" >&2; exit 2 ;;
  esac
done

# Started by the app, the PATH is short: the login shell's (node, cargo, npm, claude).
login="$("${SHELL:-/bin/zsh}" -lc 'printf %s "$PATH"' 2>/dev/null </dev/null || true)"
export PATH="${login:+$login:}$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

# To local main, then this script again as it is there.
if [ "$at_main" = 0 ]; then
  if git symbolic-ref -q HEAD >/dev/null; then
    echo "FAILED: setup: $ROOT is on a branch; the loop's folder must be a detached worktree of its own" >&2
    exit 2
  fi
  if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "FAILED: setup: $ROOT has changes; not moving it to main" >&2
    git status --short --untracked-files=no | head -20 >&2
    exit 2
  fi
  git checkout -q --detach main || { echo "FAILED: setup: couldn't move $ROOT to main" >&2; exit 2; }
  exec "$ROOT/scripts/loop-checks.sh" "$@" --at-main
fi
echo "loop-checks: $what at $(git log -1 --format='%h %s')"

LOGS="$(git rev-parse --git-path loop-checks)"
mkdir -p "$LOGS"
failed=()

# One step: its output in its own log, said only when it fails.
step() {
  local name="$1" log
  shift
  log="$LOGS/${name// /-}.log"
  echo "loop-checks: $name"
  if ! "$@" >"$log" 2>&1; then
    failed+=("$name")
    echo "FAILED: $name"
    grep -E "FAILED|panicked|failed|✘|Error" "$log" | head -30
    tail -15 "$log"
  fi
}

# node_modules installed again only when package-lock.json changed since the last install here; cue-host's program
# (git ignores it, the app's build needs it) from the main checkout when it has one, built otherwise.
buildable() {
  local stamp="$LOGS/package-lock.installed" main f
  if [ ! -d node_modules ] || ! cmp -s package-lock.json "$stamp"; then
    npm ci --no-audit --no-fund || return 1
    cp package-lock.json "$stamp"
  fi
  main="$(git worktree list --porcelain | sed -n '1s/^worktree //p')"
  mkdir -p src-tauri/binaries
  for f in "$main"/src-tauri/binaries/cue-host-*; do [ -e "$f" ] && cp -p "$f" src-tauri/binaries/; done
  ls src-tauri/binaries/cue-host-* >/dev/null 2>&1 || scripts/build-host.sh
}

daily() {
  step "setup" buildable
  step "build" bash -c 'cd src-tauri && cargo build'
  if [ ${#failed[@]} -gt 0 ] || [ "$warm" = 1 ]; then return; fi
  step "code check" bash -c 'cd src-tauri && cargo run -q -p xtask -- check'
  step "rust tests" env CUE_FULL_RUN=1 scripts/rust-tests.sh
  local t
  for t in tests/*.test.js tests/ui/*.test.js; do step "node $t" node "$t"; done
  local port
  port="$(node -e 'const s = require("net").createServer().listen(0, "127.0.0.1", () => { console.log(s.address().port); s.close(); })')"
  step "window tests" env CUE_UI_PORT="$port" npx playwright test -c tests/ui/playwright.config.mjs
}

nightly() {
  if [ "$warm" = 1 ]; then
    step "setup" buildable
    # What tests/real/run.sh builds before its scenarios.
    step "build" bash -c 'cd src-tauri && cargo build -q --features e2e --target-dir target/e2e'
    step "e2e packages" bash -c '[ -d tests/e2e/node_modules ] || (cd tests/e2e && npm ci --no-audit --no-fund --silent)'
    # What the rig builds: cue-host for Linux and the library's tests.
    if [ -n "$machine" ]; then
      step "rig build" bash -c 'scripts/build-host.sh && cd src-tauri && cargo test --lib --no-run -q'
    fi
    return
  fi
  # The Desk's end-to-end rig on another machine first: a release reads its result (scripts/machine-nightly.sh).
  local machine_failed=0
  if [ -n "$machine" ]; then
    scripts/machine-nightly.sh run "$machine"
    case $? in
      0) ;;
      # Not run (a full run held this Mac): said, not failed; a release passes over such a night.
      3) echo "other machine: not run tonight" ;;
      *) failed+=("other machine"); machine_failed=1 ;;
    esac
  fi
  export CUE_REAL_CAP="${CUE_REAL_CAP:-2}"
  step "real send scenarios" tests/real/run.sh send
  # Each scenario's own line, passed or not.
  grep -E "^(PASS|FAIL) " "$LOGS/real-send-scenarios.log"
  # Last, in the time left before Cue's 20-minute cut-off (2 minutes kept back): which commit broke the machine run.
  local left=$((18 * 60 - SECONDS))
  if [ "$machine_failed" = 1 ]; then
    scripts/machine-nightly.sh search "$machine" $((left > 0 ? left : 0))
  fi
}

main() {
  "$what"
  if [ ${#failed[@]} -gt 0 ]; then
    echo "loop-checks: ${#failed[@]} failed: ${failed[*]}"
    return 1
  fi
  echo "loop-checks: all passed"
}
# On one line: bash reads a script as it runs it, and the machine search moves this checkout (this file) under it.
main; exit $?
