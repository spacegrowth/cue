# The gates a release passes before anything is built (sourced by scripts/release.sh; docs/dev/releasing.md).
# Each gate's output goes to its own log; the first gate that fails stops the release. Gate functions run as an
# `if` condition, where `set -e` doesn't apply, so each one chains its steps with && or returns its own status.

SOAK_MINUTES=10
LONG_DAY_MINUTES=15
GATES_PASSED=""   # the gates passed so far, for the release's record
GATE_LOGS=""

# Nothing uncommitted or untracked: the build is of a commit, so the record's commit id says what shipped.
gate_clean_tree() {
  local dirty
  dirty="$(git status --porcelain)" || return 1
  [ -z "$dirty" ] && return 0
  printf '%s\n' "$dirty"
  echo "uncommitted changes: commit or stash them first"
  return 1
}

# No private word (a name, a host) in the code, in any commit about to become public, or in the release's notes (its
# version commit's message and the update card): see the script. No list of them fails it.
gate_private_words() {
  scripts/check-private-words.sh --text "$NOTES"
}

gate_xtask_check() {
  (cd src-tauri && cargo run -q -p xtask -- check)
}

# The inventory and lock graph, regenerated from the code, are what's committed.
gate_inventory_current() {
  (cd src-tauri && cargo run -q -p xtask -- inventory) || return 1
  git diff --exit-code -- docs/dev/inventory.md docs/dev/lock-graph.dot && return 0
  echo "docs/dev/inventory.md is stale: commit the regenerated one (left in the tree)"
  return 1
}

# Packages from package-lock.json. A node_modules that is a link (a Desk copy borrows the main checkout's) is used as
# it is: npm ci goes through the link and empties the folder it points at, which 0.1.99's release did to the main
# checkout, failing every check that borrows it.
gate_node_packages() {
  if [ -L node_modules ]; then
    if [ -e node_modules/playwright/package.json ]; then
      echo "node_modules links to $(readlink node_modules): used as it is, not reinstalled"
      return 0
    fi
    echo "node_modules links to $(readlink node_modules), which has no Playwright: install there, or remove the link"
    return 1
  fi
  npm ci --no-audit --no-fund
}

# The Swift helpers build from nothing (a scratch folder of their own), not only from a warm build cache.
gate_swift_helpers() {
  local scratch failed=0 pkg
  scratch="$(mktemp -d "${TMPDIR:-/tmp}/cue-release-swift.XXXX")" || return 1
  swiftc -O -o "$scratch/cue-listen" src-tauri/listen/main.swift || failed=1
  for pkg in speak voice; do
    swift build -c release --package-path "src-tauri/$pkg" --scratch-path "$scratch/$pkg" || failed=1
  done
  rm -rf "$scratch"
  return "$failed"
}

# The Desk's end-to-end rig on another machine isn't run here: the nightly report loop runs it every night
# (scripts/machine-nightly.sh). This reads that: the latest night's line must be a PASS, no more than 36 hours old,
# at a commit this release holds. Its file: CUE_MACHINE_NIGHTLY_DIR, as that script's.
gate_other_machine() {
  local history last at verdict when
  history="${CUE_MACHINE_NIGHTLY_DIR:-$HOME/Library/Logs/Cue/other-machine}/history.log"
  last="$(grep -v $'\tNOT RUN\t' "$history" 2>/dev/null | tail -1)"
  if [ -z "$last" ]; then
    echo "no nightly run on another machine on record ($history): start the nightly report loop with --machine"
    return 1
  fi
  IFS=$'\t' read -r when _ verdict at _ <<<"$last"
  echo "latest nightly run on another machine: $last"
  [ "$verdict" = PASS ] || { echo "it failed: its item on the Desk says why"; return 1; }
  [ $(($(date +%s) - when)) -le $((36 * 3600)) ] || { echo "it is over 36 hours old: the nightly loop hasn't run since"; return 1; }
  git merge-base --is-ancestor "$at" HEAD 2>/dev/null || { echo "it ran at $at, which this release doesn't hold"; return 1; }
}

# One gate: `name`, then the command. Passes quietly into its log, or stops the release with the log's end.
run_gate() {
  local name="$1" start=$SECONDS log
  shift
  log="$GATE_LOGS/$(printf '%s' "$name" | tr ' ' '-').log"
  if "$@" >"$log" 2>&1; then
    say "passed  $name ($((SECONDS - start)) s)"
    GATES_PASSED="$GATES_PASSED${GATES_PASSED:+, }$name"
  else
    say "FAILED  $name: $log"
    tail -15 "$log" | sed 's/^/          /' >&2
    die "the $name gate failed: not releasing"
  fi
}

# Every gate, cheapest first, with their logs in $1. --skip-gates runs only the clean tree and private words
# (its reason is recorded): a build is always of a commit, and a run that fails puts the version files back from it.
run_gates() {
  GATE_LOGS="$1"
  mkdir -p "$GATE_LOGS"
  run_gate "clean tree" gate_clean_tree
  run_gate "private words" gate_private_words
  if [ -n "$SKIP_GATES" ]; then
    say "the other gates skipped: $SKIP_GATES"
    return 0
  fi
  say "gates (logs in $GATE_LOGS)"
  run_gate "xtask check" gate_xtask_check
  run_gate "inventory current" gate_inventory_current
  run_gate "swift helpers" gate_swift_helpers
  # The window's check runs on Playwright from node_modules, which a fresh clone (a release's usual folder) hasn't got:
  # 0.1.98's first try failed seven unit tests on that alone.
  run_gate "node packages" gate_node_packages
  run_gate "unit tests" tests/run.sh unit
  run_gate "ui tests" tests/run.sh ui
  run_gate "e2e tests" tests/run.sh e2e
  # The Desk's bugs end to end on a Linux machine in Docker (docs/dev/desk-e2e.md): strict here, any bug that fails
  # (or no Docker) stops the release. In the full run a failing bug fails the run too, but no Docker only skips it.
  run_gate "desk e2e" tests/run.sh desk-e2e
  # --skip-machine "<why>" skips only this one (no machine to run the rig on), and is recorded with its reason.
  if [ -n "$SKIP_MACHINE" ]; then
    say "skipped other machine (last night): $SKIP_MACHINE"
  else
    run_gate "other machine (last night)" gate_other_machine
  fi
  # Days of made-up Desk work with new seeds, and the rules that must always hold (docs/dev/long-day.md).
  run_gate "long day $LONG_DAY_MINUTES min" scripts/test-long-day.sh "$LONG_DAY_MINUTES"
  run_gate "soak $SOAK_MINUTES min" tests/run.sh soak "$SOAK_MINUTES"
}
