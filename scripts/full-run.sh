#!/bin/bash
# The full run: every test of Cue at one commit, in a clean copy kept for it, and one result file that says what
# failed and which commit broke it. Cards run only their own tests (tests/run.sh card); this runs everything once
# for what landed (docs/faster-checks-plan.md, docs/dev/test-speed.md). A plain script: whoever starts it (the Desk
# after a landing, on this machine or another machine, or you by hand) reads the result file.
#
#   scripts/full-run.sh --at <commit> [--since <last passed commit>] [--dir <work folder>] [--out <result file>] [--again]
#
# Run from inside a clone or checkout of the repository. It takes the whole machine for many minutes.
#
# <work folder> (CUE_FULL_RUN_DIR, or cue-full-run in your cache folder) is kept between runs:
#   tree/         the clean copy: a detached git worktree of the repository it was started from, moved to each
#                 commit. What git ignores stays (src-tauri/target, node_modules), so its build is warm.
#   logs/         one log per step of the latest run (find-<commit>-<step>.log: the search for the culprit)
#   result.json   the latest run's result (--out puts it elsewhere)
#   lock          one run at a time per work folder: a second call waits for the first, using no processor while
#                 it waits; a call waiting for an older commit than another waiting call isn't made (exit 2)
#   queue/        the calls waiting for their turn, one file each
# CUE_FULL_RUN_CALLER: the process that asked for the run (Cue sets it to its own). Once it's gone nobody reads this
# call's result: waiting, it gives up (exit 2); running, it stops at its next step when a call for a later commit of
# its line waits (exit 2, no result file), and otherwise goes on, so the same call asked again gets its result.
# Asked again for a run already made (the result file holds a finished result for the same --at and --since), it
# runs nothing: it prints that file's path and exits as that run did. So a caller that lost track of a run (it quit,
# its connection dropped) asks for the same run again, waits behind the one still going, and gets its result.
# --again makes the run anyway.
# The checkout it was started from is never touched beyond having that worktree added to it.
#
# The steps, in order, each timed, each with its own log: build, code check, rust tests, node tests, window tests, desk e2e,
# app e2e, socket tests.
# desk e2e (scripts/test-desk-e2e.sh: the Desk's bugs on a Linux machine in Docker, docs/dev/desk-e2e.md) fails the
# run as any step does: each failing check is in `failed` as "#<bug> <test's name, or no check>" (the step's name when
# it failed naming none), run once more and searched for a culprit like a test. Without Docker it is skipped, which
# doesn't fail the run, and its step's note says why. However it ends (stopped at the step limit too), the test
# containers it left are removed after it (end_desk_e2e).
# app e2e (tests/e2e/run.sh: the real app driven over WebDriver, docs/dev/e2e.md) comes after them. It fails the run by its
# step's name and is searched for as a whole; its step's `failed` names the journeys that failed. Without tmux it is
# skipped, as desk e2e is without Docker.
# A test step that runs past CUE_FULL_RUN_STEP_LIMIT seconds (30 minutes) is stopped, and what never ended fails (a
# test that ends by itself while it's being stopped doesn't: the step fails by its name if nothing else is left);
# one Rust test or node test file that runs past CUE_FULL_RUN_TEST_LIMIT seconds (5 minutes) is stopped and fails,
# and the rest of its step runs on without it.
# A failed build stops the rest; any other failure doesn't, so one run reports everything that fails. The window
# tests run beside the Rust tests and the node tests (#1422), each with its own log, limits and result.
#
# With --since, when something failed: what failed is first run once more at <commit>. What passes that time fails
# only sometimes: it is listed in `flaky` and blamed on no commit. For what still fails, the first-parent commits of
# since..at are searched by halving, in the same copy, running only that (those Rust tests, those node test files,
# those specs, or that step). Each thing that failed is searched on its own (#1381): the first commit where it fails
# is its culprit, so two things broken by two commits are each blamed on their own one, never both on the older. One
# search covers them all while they agree, and splits where they don't. A node test file or spec that isn't in
# a commit doesn't fail there (so one added failing is blamed on the commit that added it), as a Rust test's name
# that matches no test doesn't. Failing at <since> itself: no culprit, it failed before this batch. A search that ends
# on a commit that changed only documents: no culprit either, what failed fails only sometimes. The copy is put
# back at <commit> afterwards.
#
# The result file, JSON:
#   at, since       the commits, in full (since: null when not given)
#   passed          true when every step passed
#   started, ended  milliseconds since 1970
#   steps           [{name, ok, secs, log}] for each step that ran; desk e2e's also has failed (what failed in it,
#                   "#<bug> <test's name, or no check>"), note ("skipped: <why>", "failed: <why>" when it failed naming
#                   no bug, "stopped after <n> minutes", or "") and, when it couldn't run here, skipped: true;
#                   app e2e's has failed (the journeys that failed), note and skipped the same way
#   failed          names: Rust tests, node test files, spec files, desk e2e checks ("#<bug> <test's name>"), or a
#                   step's name when it names nothing
#   culprit         {commit, subject} of the newest culprit (the one that broke main last), or null
#   culprits        [{commit, subject, failed}] every culprit, oldest first, with the names of `failed` it broke
#   culprit_note    why there is no culprit, or what else to know about it
#   flaky           the names of `failed` that passed when run once more: they fail only sometimes
#   tail            the last 60 lines of the first failing step's log
# It never says where it ran. The last line this prints is the result file's path.
# Exit: 0 passed, 1 something failed, 2 the run couldn't be made (a bad commit, no copy): then there is no result file.
#
# CUE_FULL_RUN_STEPS names a file sourced after the steps below are defined: it may replace any of make_buildable,
# step_build, step_check, step_rust, step_node, step_window, step_desk_e2e, end_desk_e2e, step_app_e2e, step_protocol (tests/release/full_run.test.sh
# does, with stand-ins).
# Each runs in the copy's top folder, its output in the step's log; step_rust, step_node and step_window take the names to run, none for all.
set -uo pipefail
unset TMUX TMUX_PANE

usage() { echo "usage: scripts/full-run.sh --at <commit> [--since <last passed commit>] [--dir <work folder>] [--out <result file>] [--again]" >&2; exit 2; }
die() { echo "full-run: $*" >&2; exit 2; }

AT="" SINCE="" DIR="${CUE_FULL_RUN_DIR:-}" OUT="" AGAIN=0
while [ $# -gt 0 ]; do
  case "$1" in
    --at) AT="${2:-}"; shift ;;
    --since) SINCE="${2:-}"; shift ;;
    --dir) DIR="${2:-}"; shift ;;
    --out) OUT="${2:-}"; shift ;;
    --again) AGAIN=1 ;;
    *) usage ;;
  esac
  shift || usage
done
[ -n "$AT" ] || usage

REPO="$(git rev-parse --show-toplevel 2>/dev/null)" || die "run it from inside a checkout of the repository"
if [ -z "$DIR" ]; then
  if [ -d "$HOME/Library/Caches" ]; then DIR="$HOME/Library/Caches/cue-full-run"; else DIR="${XDG_CACHE_HOME:-$HOME/.cache}/cue-full-run"; fi
fi
mkdir -p "$DIR/logs" || die "couldn't make $DIR"
DIR="$(cd "$DIR" && pwd -P)"
case "$DIR/" in "$(cd "$REPO" && pwd -P)"/*) die "the work folder ($DIR) must be outside the repository" ;; esac
[ -n "$OUT" ] || OUT="$DIR/result.json"
case "$OUT" in /*) ;; *) OUT="$PWD/$OUT" ;; esac
TREE="$DIR/tree"
LOGS="$DIR/logs"

AT_FULL="$(git -C "$REPO" rev-parse --verify -q "$AT^{commit}")" || die "no commit $AT here"
SINCE_FULL=""
if [ -n "$SINCE" ]; then
  SINCE_FULL="$(git -C "$REPO" rev-parse --verify -q "$SINCE^{commit}")" || die "no commit $SINCE here"
fi

# One run at a time per work folder. The turn is this open file: nothing a step starts keeps it (9>&- below).
# lockf where there is one, flock where there isn't (CUE_FULL_RUN_LOCKF names lockf's program: a test's way to
# have none). A call that has to wait asks again every few seconds (CUE_FULL_RUN_POLL) and sleeps in between: lockf
# waiting on a descriptor (`lockf 9`) spins a whole processor core for as long as it waits.
LOCKF="${CUE_FULL_RUN_LOCKF:-lockf}"
if command -v "$LOCKF" >/dev/null 2>&1; then
  lock_try() { "$LOCKF" -s -t 0 9; }
elif command -v flock >/dev/null 2>&1; then
  lock_try() { flock -n 9; }
else
  die "neither lockf nor flock is here: one run at a time can't be kept"
fi
# The calls waiting for the turn: queue/<pid> holds the commit each waits to run. A call waiting for an older commit
# than another waiting call gives up: that one's run covers it.
QUEUE="$DIR/queue"
mkdir -p "$QUEUE" || die "couldn't make $QUEUE"
trap 'rm -f "$QUEUE/$$"; [ -z "${WINDOW_PID:-}" ] || stop_window' EXIT
CALLER="${CUE_FULL_RUN_CALLER:-}"
# Whether the process that asked for this run is known and gone.
caller_gone() { [ -n "$CALLER" ] && ! kill -0 "$CALLER" 2>/dev/null; }
# The later commit of this one's line another live call waits for, if any.
newer_waiting() {
  local f pid c
  for f in "$QUEUE"/*; do
    [ -f "$f" ] || continue
    pid="${f##*/}"
    [ "$pid" != "$$" ] || continue
    if ! kill -0 "$pid" 2>/dev/null; then rm -f "$f"; continue; fi
    c="$(cat "$f" 2>/dev/null)"
    [ -n "$c" ] && [ "$c" != "$AT_FULL" ] || continue
    if git -C "$REPO" merge-base --is-ancestor "$AT_FULL" "$c" 2>/dev/null; then echo "$c"; return 0; fi
  done
  return 1
}
exec 9>>"$DIR/lock"
echo "$AT_FULL" >"$QUEUE/$$"
said_waiting=0
while :; do
  if newer="$(newer_waiting)"; then
    echo "full-run: not made: a run of a later commit ($(git -C "$REPO" rev-parse --short "$newer")) is waiting, and it covers this one" >&2
    exit 2
  fi
  if caller_gone; then
    echo "full-run: not made: whoever asked for it is gone, so nobody would read its result" >&2
    exit 2
  fi
  lock_try && break
  if [ "$said_waiting" = 0 ]; then echo "full-run: another full run is using $DIR; waiting for its end…" >&2; said_waiting=1; fi
  sleep "${CUE_FULL_RUN_POLL:-5}"
done
rm -f "$QUEUE/$$"

# The run already made: the result file is written whole, so one that is there is finished; it starts with the
# commits and whether it passed (write_result).
if [ "$AGAIN" = 0 ] && [ -f "$OUT" ]; then
  made="{\"at\":\"$AT_FULL\",\"since\":null,\"passed\":"
  [ -z "$SINCE_FULL" ] || made="{\"at\":\"$AT_FULL\",\"since\":\"$SINCE_FULL\",\"passed\":"
  case "$(head -c 400 "$OUT" 2>/dev/null)" in
    "$made"true*) echo "full-run: already made for these commits (--again makes it anyway): passed" >&2; echo "$OUT"; exit 0 ;;
    "$made"false*) echo "full-run: already made for these commits (--again makes it anyway): FAILED" >&2; echo "$OUT"; exit 1 ;;
  esac
fi

now_ms() { echo "$(( $(date +%s) * 1000 ))"; }

# A string as a JSON string: control characters dropped, tabs as spaces, lines joined with \n.
json() {
  local s
  s=$(printf '%s' "$1" | LC_ALL=C tr -d '\000-\010\013-\037' | LC_ALL=C tr '\t' ' ' | LC_ALL=C sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' | awk 'NR > 1 { printf "%s", "\\n" } { printf "%s", $0 }')
  printf '"%s"' "$s"
}

# ---- the steps (each replaceable: CUE_FULL_RUN_STEPS) ---------------------------------------------------------

# Started by an app, the PATH is short: the steps get the login shell's (node, cargo, npm).
login_path() {
  local login; login="$("${SHELL:-/bin/zsh}" -lc 'printf %s "$PATH"' 2>/dev/null </dev/null || true)"
  export PATH="${login:+$login:}$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
}

# The copy made buildable, as scripts/self-install.sh does for its own: node_modules (installed again only when
# package-lock.json changed since the last install here), and cue-host's program, which git ignores and the app's
# build expects in src-tauri/binaries: the starting checkout's when it has one, built otherwise.
make_buildable() {
  login_path
  if [ -f package-lock.json ] && { [ ! -d node_modules ] || ! cmp -s package-lock.json "$DIR/package-lock.installed"; }; then
    npm ci || return 1
    cp package-lock.json "$DIR/package-lock.installed"
  fi
  mkdir -p src-tauri/binaries
  local f have=0
  for f in "$REPO"/src-tauri/binaries/cue-host-*; do [ -e "$f" ] && cp -p "$f" src-tauri/binaries/; done
  for f in src-tauri/binaries/cue-host-*; do [ -e "$f" ] && have=1; done
  [ "$have" = 1 ] || scripts/build-host.sh
}

step_build() { cd src-tauri && cargo build; }
step_check() { cd src-tauri && cargo run -p xtask -- check; }
# Every test, or the ones named (in full, as cargo's "test … FAILED" lines name them). CUE_FULL_RUN: this is the
# run scripts/test-runner.sh leaves the full suite to. Never CUE_QUIET here: the tests set what they need.
# The tests named in file CUE_FULL_RUN_SKIP (one a line, run_round's) are skipped. Several test programs side by side
# (scripts/rust-tests.sh, #1421), each saying its tests as cargo test does.
step_rust() {
  CUE_FULL_RUN=1 scripts/rust-tests.sh --skip-file "${CUE_FULL_RUN_SKIP:-}" "$@"
}
# The Rust tests step process `$1`'s test programs are in now, each "running<tab><name>", or "waiting<tab><name>" for
# one that only waits for its turn (World tests take turns, db::test_turn): each program sampled for a second, its
# threads' stacks matched against the program's own list of tests. A stack is read, not a thread's name: libtest
# runs a test on its main thread when it can't start one for it, and a name is cut at 63 characters (#1393).
still_running_rust() {
  local p prog
  for p in $(tree_pids "$1"); do
    prog="$(ps -o comm= -p "$p" 2>/dev/null)"
    case "$(basename -- "$prog" 2>/dev/null)" in cue_lib-*) ;; *) continue ;; esac
    "$prog" --list 2>/dev/null | LC_ALL=C sed -n 's/: test$//p' >"$LOGS/rust-tests.list"
    /usr/bin/sample "$p" 1 -file "$LOGS/rust-stopped.sample" >/dev/null 2>&1 || continue
    tests_in_sample "$LOGS/rust-stopped.sample" "$LOGS/rust-tests.list"
  done
}
# The tests of list `$2` (one a line) on the threads of macOS `sample` output `$1`, as still_running_rust says them.
# A function's name comes in either of Rust's two forms: cue_lib::a::b::h<hash>, or the newer _R…7cue_lib1a1b (the
# path's names, each after its length), which sample leaves as it is. Rust 1.100 builds the newer one, and read only
# for the older, no test was ever found on its stacks (#1441). A closure counts as the function it's in.
tests_in_sample() {
  LC_ALL=C awk -v list="$2" '
    BEGIN { while ((getline n < list) > 0) known[n] = 1 }
    function flush(   n) { for (n in seen) print (waiting ? "waiting" : "running") "\t" n; split("", seen); waiting = 0 }
    # The path in a symbol of the newer form, after the crate (cue_lib): its names, each "<length>[_]<name>", maybe
    # with "s<n>_" before it, up to whatever follows them (a closure, a generic, a back-reference).
    function v0(sym,   i, rest, out, len) {
      i = index(sym, "_7cue_lib")
      if (!i) return ""
      rest = substr(sym, i + 9)
      out = ""
      while (1) {
        if (match(rest, /^s[0-9A-Za-z]*_/)) rest = substr(rest, RLENGTH + 1)
        if (!match(rest, /^[1-9][0-9]*/)) break
        len = substr(rest, 1, RLENGTH) + 0
        rest = substr(rest, RLENGTH + 1)
        sub(/^_/, "", rest)
        out = out (out == "" ? "" : "::") substr(rest, 1, len)
        rest = substr(rest, len + 1)
      }
      return out
    }
    /^Total number in stack|^Sort by top of stack/ { flush(); done = 1 }
    done { next }
    /^ +[0-9]+ Thread_[0-9]+/ { flush(); next }
    {
      s = ""
      if (match($0, /cue_lib::[^ ]+::h[0-9a-f]+/)) {
        s = substr($0, RSTART + 9, RLENGTH - 9)
        sub(/::h[0-9a-f]+$/, "", s)
        gsub(/::_\$u7b\$\$u7b\$closure\$u7d\$\$u7d\$/, "", s)
      } else if (match($0, /_R[0-9A-Za-z_]+/)) {
        s = v0(substr($0, RSTART, RLENGTH))
      }
      if (s == "db::test_turn") waiting = 1
      if (s in known) seen[s] = 1
    }
    END { flush() }' "$1" | sort -u
}
# Every node test file, or the ones named; each that fails is said on a line of its own, and the rest still run.
# The files named in file CUE_FULL_RUN_SKIP are skipped.
step_node() {
  local t bad=0 files=("$@")
  [ $# -gt 0 ] || files=(tests/*.test.js tests/ui/*.test.js)
  for t in "${files[@]}"; do
    if [ -s "${CUE_FULL_RUN_SKIP:-}" ] && grep -qxF -- "$t" "$CUE_FULL_RUN_SKIP"; then continue; fi
    [ -f "$t" ] || { echo "full-run: no $t at this commit"; continue; }
    echo "full-run: node test $t"
    node "$t" || { echo "node test $t ... FAILED"; bad=1; }
  done
  return $bad
}
# On a port free now, not the copy's own fixed one: a page server left running by a run that was stopped holds that
# one, and then every run's window tests failed before any started ("is already used").
free_port() { node -e 'const s = require("net").createServer().listen(0, "127.0.0.1", () => { console.log(s.address().port); s.close(); })'; }
# The socket tests (tests/test_protocol.py, #1616): hooks and the window talking to a private Cue over its socket, as
# tests/run.sh unit runs them. Before, no step ran them, so a change they catch (#1582) landed with them failing. They
# fail the run by the step's name; a run of them isn't split by test. Status 3: a commit from before the step (a
# culprit search going back) has no tests/run.sh protocol, so it isn't blamed for them there.
step_protocol() {
  grep -q '^  protocol) protocol ;;' tests/run.sh || { echo "socket tests: not run: no tests/run.sh protocol at this commit"; return 3; }
  CUE_FULL_RUN=1 tests/run.sh protocol
}
step_window() { CUE_UI_PORT="${CUE_UI_PORT:-$(free_port)}" npx playwright test -c tests/ui/playwright.config.mjs "$@"; }
# Two browsers at a time in the full run too (tests/ui/playwright.config.mjs) (#1423). Four were tried: beside the
# six Rust test programs, and a card's window tests started meanwhile, the Desk felt slow while the run's first
# window tests ran (load average over 200), so it went back to two. CUE_UI_WORKERS set by the caller still wins.
export CUE_UI_WORKERS="${CUE_UI_WORKERS:-2}"
# The Desk's bugs end to end. Status 3, with a last line "desk e2e: not run: <why>": it couldn't run here.
step_desk_e2e() {
  [ -x scripts/test-desk-e2e.sh ] || { echo "desk e2e: not run: no scripts/test-desk-e2e.sh at this commit"; return 3; }
  login_path
  scripts/test-desk-e2e.sh
}
# The real app driven over WebDriver, each journey on a private Cue and tmux server of its own (tests/e2e/run.sh,
# docs/dev/e2e.md). Status 3, with a last line "app e2e: not run: <why>": it couldn't run here.
step_app_e2e() {
  [ -x tests/e2e/run.sh ] || { echo "app e2e: not run: no tests/e2e/run.sh at this commit"; return 3; }
  login_path
  command -v tmux >/dev/null || { echo "app e2e: not run: no tmux on this machine"; return 3; }
  tests/e2e/run.sh
}
# After the desk e2e step, however it ended (stopped at the step limit too): the test containers whose test process
# is gone (label cue.desk-e2e=<pid>) removed; those of a test still running elsewhere are never touched.
end_desk_e2e() {
  [ -f scripts/machine-images.sh ] || return 0
  login_path
  (
    # shellcheck disable=SC1091
    . scripts/machine-images.sh
    docker_here >/dev/null 2>&1 || exit 0
    remove_orphan_containers
    rm -rf "$DOCKER_CONFIG"
  )
}

if [ -n "${CUE_FULL_RUN_STEPS:-}" ]; then
  [ -f "$CUE_FULL_RUN_STEPS" ] || die "no steps file $CUE_FULL_RUN_STEPS"
  # shellcheck disable=SC1090
  . "$CUE_FULL_RUN_STEPS"
fi

# ---- the copy --------------------------------------------------------------------------------------------------

# Whether tree/ is a checkout of its own, of this same repository: only then is it reused. A folder inside some
# other repository would otherwise have that one checked out and cleaned.
own_tree() {
  [ -d "$TREE" ] || return 1
  local top; top="$(git -C "$TREE" rev-parse --show-toplevel 2>/dev/null)" || return 1
  [ -n "$top" ] && [ "$(cd "$top" && pwd -P)" = "$(cd "$TREE" && pwd -P)" ] || return 1
  [ "$(git -C "$TREE" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" = "$(git -C "$REPO" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)" ]
}

# The copy at commit `$1`, buildable. Only files git doesn't ignore are cleaned away, so its builds stay.
move_copy() {
  if own_tree; then
    git -C "$TREE" checkout -q --detach --force "$1" && git -C "$TREE" clean -fdq || return 1
  else
    rm -rf "$TREE"
    git -C "$REPO" worktree prune
    git -C "$REPO" worktree add -q --detach --force "$TREE" "$1" || return 1
  fi
  [ "$(git -C "$TREE" rev-parse HEAD 2>/dev/null)" = "$1" ] || return 1
  (cd "$TREE" && make_buildable) 9>&-
}

# ---- running ---------------------------------------------------------------------------------------------------

STEPS_JSON=""      # the result's steps, as they end
FIRST_FAILED_LOG=""
BUILD_OK=1
FAILED=()          # every name that failed, as the result lists them
F_RUST=() F_NODE=() F_SPEC=() F_DESK=() F_STEPS=()   # the same, by how each is run again

# Before each step: a run whose caller is gone, with a call for a later commit of its line waiting, stops there
# (no result file, exit 2): nobody would read its result and the later one covers it.
stop_if_stale() {
  local newer
  caller_gone || return 0
  newer="$(newer_waiting)" || return 0
  echo "full-run: stopped: whoever asked for it is gone and a run of a later commit ($(git -C "$REPO" rev-parse --short "$newer")) is waiting" >&2
  rm -f "$OUT"
  exit 2
}

# The longest a test step may run, in seconds (CUE_FULL_RUN_STEP_LIMIT, 30 minutes): one whose test never ends is
# stopped there, everything it started with it, and what was still running is named as failed (#1216), so the run
# still ends and says what failed. The build and the code check have no limit.
STEP_LIMIT="${CUE_FULL_RUN_STEP_LIMIT:-1800}"
# The longest one test may run, in seconds (CUE_FULL_RUN_TEST_LIMIT, 5 minutes): a Rust test, or a node test file.
# One past it is stopped and named as failed, and the rest of its step runs again without it (#1236). One Rust test
# that never ended used to hold all the others: World tests take turns (db::test_turn), so every one after it waited
# behind it, and the step ran until its own limit, or, before that, for hours.
TEST_LIMIT="${CUE_FULL_RUN_TEST_LIMIT:-300}"
# Both limits count the seconds the run was awake (AWAKE), not SECONDS: SECONDS goes on while the Mac sleeps and
# every process stands still, so a run across a 17-minute sleep stopped a step that was fine, and named the tests it
# happened to be in as never ending (#1413). Each poll (awake_tick, every 2 seconds) adds the time since the last
# one, unless that was past SLEPT_GAP seconds (CUE_FULL_RUN_SLEPT_GAP, 60): then the Mac was asleep in between, and
# that gap isn't counted. libtest's own "running for over" count already leaves sleep out (its clock is uptime).
SLEPT_GAP="${CUE_FULL_RUN_SLEPT_GAP:-60}"
AWAKE=0
SLEPT=0
AWAKE_AT=$SECONDS
awake_tick() {
  local gap=$((SECONDS - AWAKE_AT))
  AWAKE_AT=$SECONDS
  if [ "$gap" -gt "$SLEPT_GAP" ]; then SLEPT=$((SLEPT + gap)); else AWAKE=$((AWAKE + gap)); fi
}
# When the step running now began: on the clock (SECONDS, and the epoch second), awake (AWAKE), and how much sleep
# had been left out by then (SLEPT). Set by run_limited_rounds.
STEP_AT=0 STEP_EPOCH=0 STEP_AWAKE=0 STEP_SLEPT=0
# Awake seconds the step running now spent waiting for another copy's full test run to end (#1693): left out of
# STEP_LIMIT as sleep is. A test step takes the turn one full run of this repository's copies holds at a time
# (scripts/rust-tests.sh, scripts/test-runner.sh) and, while another copy's run has it, waits, saying so in its log;
# counted, a rust step that waited 29 minutes behind another copy's run was stopped a minute into its own. Set by
# run_limited_rounds, added to by run_round.
STEP_WAITED=0
# Whether the round's log (`$1`, its own part from byte `$2` on) says its step is waiting for that turn now: more
# "waiting for its end" lines than "its turn is over" ones. Status 0 waiting, 1 not.
turn_waiting() {
  tail -c "+$(($2 + 1))" "$1" | LC_ALL=C awk '
    /another full test run of this repository is going .*waiting for its end/ { w++ }
    /its turn is over; running\./ { o++ }
    END { exit !(w > o) }'
}
# A step stopped for running too long says how long it ran by each clock, so the log shows whether it was a hang or a
# sleep (#1413): on the clock, awake (as libtest's clock counts, which is the test program's own time), and the
# sleep left out. macOS's kern.sleeptime / kern.waketime say the Mac's last sleep: named when it woke during the step.
timing_words() {
  local slept woke
  echo "full-run: the step ran $((SECONDS - STEP_AT)) seconds on the clock, $((AWAKE - STEP_AWAKE)) awake (the test program's own time), and $((SLEPT - STEP_SLEPT)) seconds asleep were left out"
  [ "$STEP_WAITED" = 0 ] || echo "full-run: $STEP_WAITED seconds it waited for another copy's full test run to end were left out too"
  woke="$(sysctl -n kern.waketime 2>/dev/null | LC_ALL=C sed -n 's/^{ sec = \([0-9]*\),.*/\1/p')"
  slept="$(sysctl -n kern.sleeptime 2>/dev/null | LC_ALL=C sed -n 's/^{ sec = \([0-9]*\),.*/\1/p')"
  [ -n "$woke" ] || return 0
  if [ "$woke" -ge "$STEP_EPOCH" ]; then
    echo "full-run: the Mac slept during the step: last asleep at $(date -r "${slept:-0}" '+%F %T'), awake again at $(date -r "$woke" '+%F %T')"
  else
    echo "full-run: the Mac didn't sleep during the step (last woke at $(date -r "$woke" '+%F %T'), before it began)"
  fi
}

# The Rust tests a stopped log says ran for long and never finished ("test <name> has been running for over 60
# seconds", with no "test <name> ... <result>" after it), one a line.
hung_rust() {
  LC_ALL=C awk '
    /^test .* has been running for over [0-9]+ seconds$/ { n = $0; sub(/^test /, "", n); sub(/ has been running for over [0-9]+ seconds$/, "", n); if (!(n in done)) slow[n] = 1; next }
    /^test .* \.\.\. / { n = $0; sub(/^test /, "", n); sub(/ \.\.\. .*$/, "", n); done[n] = 1; delete slow[n] }
    END { for (n in slow) print n }' "$1" | sort -u
}

# A failed run's logs (and the sample of what was stuck) kept in logs/failed-<its commit>/, the newest three: the
# next run starts at once and clears logs/*.log, which took the only record of a hang with it (#1393).
keep_failed_logs() {
  local to="$LOGS/failed-$(git -C "$REPO" rev-parse --short "$AT_FULL" 2>/dev/null || echo unknown)" d
  mkdir -p "$to" || return 0
  cp -p "$LOGS"/*.log "$to"/ 2>/dev/null
  cp -p "$LOGS"/*.sample "$to"/ 2>/dev/null
  # shellcheck disable=SC2012
  ls -1dt "$LOGS"/failed-* 2>/dev/null | tail -n +4 | while IFS= read -r d; do rm -rf -- "$d"; done
  return 0
}

# What still_running_rust found (`$1`) said in the log: the tests still running when the step was stopped, and how
# many waited for their turn behind them. Nothing when it found none.
# still_running_rust's lines `$1` less the tests seen running that said how they ended in log `$2` (from byte `$3`)
# by the time the step was stopped; with `$4` "ended", only the names of those instead. The stacks are read before
# the step is stopped, a second a program, and stopping takes seconds more: a test seen running then can end in that
# time and say "ok". Named as never ending anyway, it failed, passed when run once more, and was listed as failing
# only sometimes (#1441: three tests that did nothing wrong, in a step stopped at its limit).
stuck_ended() {
  tail -c "+$(($3 + 1))" "$2" | STUCK="$1" WANT="${4:-left}" LC_ALL=C awk '
    /^test .* \.\.\. / { n = $0; sub(/^test /, "", n); sub(/ \.\.\. .*$/, "", n); sub(/ - should panic$/, "", n); done[n] = 1 }
    END {
      k = split(ENVIRON["STUCK"], line, "\n")
      for (i = 1; i <= k; i++) {
        if (line[i] == "") continue
        split(line[i], f, "\t")
        ended = f[1] == "running" && (f[2] in done)
        if (ENVIRON["WANT"] == "ended") { if (ended) print f[2] } else if (!ended) print line[i]
      }
    }'
}
stuck_words() {
  local running waiting
  running="$(LC_ALL=C sed -n 's/^running\t//p' <<<"$1" | paste -sd ',' - | LC_ALL=C sed 's/,/, /g')"
  waiting="$(LC_ALL=C grep -c '^waiting' <<<"$1")"
  [ -n "$running" ] || [ "$waiting" != 0 ] || return 0
  [ "$waiting" != 0 ] || waiting=""
  echo "full-run: still running when it was stopped: ${running:-no test found}${waiting:+; $waiting more waiting for their turn}"
}

# The Rust tests libtest said are slow (it says so once, at <n> seconds) and that haven't finished, in the order it
# said so, which is the order they started: "<n><tab><name>" a line. Read from byte `$2` of log `$1` on.
slow_rust() {
  tail -c "+$(($2 + 1))" "$1" | LC_ALL=C awk '
    /^test .* has been running for over [0-9]+ seconds$/ {
      n = $0; sub(/^test /, "", n); sub(/ has been running for over [0-9]+ seconds$/, "", n)
      s = $0; sub(/.* for over /, "", s); sub(/ seconds$/, "", s)
      if (!(n in done) && !(n in at)) { at[n] = ++k; name[k] = n; secs[k] = s }
      next
    }
    /^test .* \.\.\. / { n = $0; sub(/^test /, "", n); sub(/ \.\.\. .*$/, "", n); sub(/ - should panic$/, "", n); done[n] = 1 }
    END { for (i = 1; i <= k; i++) if (!(name[i] in done)) printf "%s\t%s\n", secs[i], name[i] }'
}

# The first Rust test of this round (log `$1` from byte `$2`) past TEST_LIMIT, if any. File `$3` keeps when each
# slow one was first seen here. Only the first: the ones that started after it may only be waiting for it.
overdue_rust() {
  local n name at now=$AWAKE
  while IFS=$'\t' read -r n name; do
    [ -n "$name" ] || continue
    at="$(LC_ALL=C awk -F'\t' -v k="$name" '$2 == k { print $1; exit }' "$3")"
    if [ -z "$at" ]; then at=$now; printf '%s\t%s\n' "$now" "$name" >>"$3"; fi
    if [ $((at + TEST_LIMIT - n)) -le "$now" ]; then echo "$name"; fi
    return 0
  done < <(slow_rust "$1" "$2")
}

# The node test file this round (log `$1` from byte `$2`) is on, when it has been on it past TEST_LIMIT. File `$3`
# keeps which file it was on when first seen, and since when.
overdue_node() {
  local name was at now=$AWAKE
  name="$(tail -c "+$(($2 + 1))" "$1" | LC_ALL=C sed -n 's/^full-run: node test \(.*\)$/\1/p' | tail -n 1)"
  [ -n "$name" ] || return 0
  IFS=$'\t' read -r at was <"$3" 2>/dev/null || true
  if [ "$was" != "$name" ]; then printf '%s\t%s\n' "$now" "$name" >"$3"; return 0; fi
  [ $((at + TEST_LIMIT)) -gt "$now" ] || echo "$name"
}

# What a step's log `$2` says was run, for its next round to skip: the Rust tests with a result, the node test files
# started.
ran_names() {
  case "$1" in
    step_rust) LC_ALL=C sed -n 's/^test \(.*\) \.\.\. .*$/\1/p' "$2" | LC_ALL=C sed 's/ - should panic$//' ;;
    step_node) LC_ALL=C sed -n 's/^full-run: node test \(.*\)$/\1/p' "$2" ;;
  esac
}

# Every process under `$1` (its children, theirs…), `$1` last. Fake machines and agents a test starts make process
# groups of their own, so stopping the step's group alone left them running: a fake machine waiting for a file that
# never came ran on for hours after its test was gone.
tree_pids() {
  ps -axo pid=,ppid= | LC_ALL=C awk -v top="$1" '
    function walk(p,   n, i, k) { n = split(kids[p], k, " "); for (i = 1; i <= n; i++) walk(k[i]); print p }
    { kids[$2] = kids[$2] " " $1 }
    END { walk(top) }'
}

# Step process `$1` stopped, with everything it started: asked to end, then made to.
stop_tree() {
  local pids
  pids="$(tree_pids "$1")"
  # shellcheck disable=SC2086
  kill -TERM -- "-$1" $pids 2>/dev/null
  sleep 3
  # shellcheck disable=SC2086
  kill -KILL -- "-$1" $pids 2>/dev/null
  wait "$1" 2>/dev/null
}

# One round of a test step: its function (`$4` on) run in the copy as a process group of its own, its output added
# to log `$1`, skipping the names in file `$2` (CUE_FULL_RUN_SKIP: step_rust and step_node read it). `$3` is when the
# step began. Its status, or 124 when the step ran past STEP_LIMIT (its log then names what never ended as failed,
# as its runner names a failure: cargo's "test <name> ... FAILED", step_node's "node test <file> ... FAILED"), or 125
# when one test ran past TEST_LIMIT (named failed the same way, and added to `$2` with all that ran).
run_round() {
  local log="$1" skip="$2" t0="$3" pid from name seen="$1.seen" was size grown=-1 waiting=1
  shift 3
  from=$(wc -c <"$log" | tr -d ' ')
  : >"$seen"
  set -m
  (cd "$TREE" && CUE_FULL_RUN_SKIP="$skip" "$@") >>"$log" 2>&1 9>&- </dev/null &
  pid=$!
  set +m
  while kill -0 "$pid" 2>/dev/null; do
    was=$AWAKE
    sleep 2
    awake_tick
    kill -0 "$pid" 2>/dev/null || break
    # Its Cue gone and a later commit waiting: stopped now, not once this step ends (a step that never ended kept
    # such a run, and every run waiting behind it, going for hours).
    if caller_gone && newer_waiting >/dev/null; then stop_tree "$pid"; stop_if_stale; fi
    # Waiting for another copy's full run to end (#1693): those seconds don't count toward its limit. The log is read
    # again only once it has grown.
    size=$(wc -c <"$log" | tr -d ' ')
    if [ "$size" != "$grown" ]; then
      grown=$size
      turn_waiting "$log" "$from"
      waiting=$?
    fi
    [ "$waiting" != 0 ] || STEP_WAITED=$((STEP_WAITED + AWAKE - was))
    if [ $((AWAKE - t0 - STEP_WAITED)) -ge "$STEP_LIMIT" ]; then
      # What its tests are in, read before it's stopped: libtest may have said nothing of a test that never ended.
      local stuck="" ended=""
      [ "$1" != step_rust ] || stuck="$(still_running_rust "$pid")"
      stop_tree "$pid"
      if [ "$1" = step_rust ]; then
        ended="$(stuck_ended "$stuck" "$log" "$from" ended)"
        stuck="$(stuck_ended "$stuck" "$log" "$from")"
      fi
      {
        echo
        echo "full-run: stopped after $((STEP_LIMIT / 60)) minutes: something in it never ended"
        timing_words
        case "$1" in
          step_rust)
            stuck_words "$stuck"
            [ -z "$ended" ] || echo "full-run: seen running, then ended by itself as the step was stopped (not failed for it): $(paste -sd ',' - <<<"$ended" | LC_ALL=C sed 's/,/, /g')"
            { hung_rust "$log"; LC_ALL=C sed -n 's/^running\t//p' <<<"$stuck"; } | LC_ALL=C sort -u | LC_ALL=C sed 's/.*/test & ... FAILED/'
            ;;
          step_node) tail -c "+$((from + 1))" "$log" | LC_ALL=C sed -n 's/^full-run: node test \(.*\)$/node test \1 ... FAILED/p' | tail -n 1 ;;
        esac
      } >>"$log"
      return 124
    fi
    case "$1" in
      step_rust) name="$(overdue_rust "$log" "$from" "$seen")" ;;
      step_node) name="$(overdue_node "$log" "$from" "$seen")" ;;
      *) name="" ;;
    esac
    [ -n "$name" ] || continue
    stop_tree "$pid"
    {
      echo
      echo "full-run: $name ran past $TEST_LIMIT seconds and was stopped; the rest runs again without it"
      timing_words
      case "$1" in
        step_rust) echo "test $name ... FAILED" ;;
        step_node) echo "node test $name ... FAILED" ;;
      esac
    } >>"$log"
    { cat "$skip"; ran_names "$1" "$log"; echo "$name"; } | LC_ALL=C sort -u >"$skip.new" && mv -f "$skip.new" "$skip"
    return 125
  done
  wait "$pid"
}

# A step's function run in the copy, its output in log `$1`, then the function and its arguments; its status. A test
# step runs in rounds (run_round): one test past TEST_LIMIT ends a round, and the next runs what hadn't run yet. A
# step with a test stopped so fails, whatever its last round says. The desk e2e step is told it is the full run's own
# (scripts/test-desk-e2e.sh refuses to run beside a full run otherwise), and its left containers go after it.
run_limited() {
  local status
  if [ "$2" = step_desk_e2e ]; then
    export CUE_FULL_RUN_STEP=desk-e2e
    run_limited_rounds "$@"
    status=$?
    unset CUE_FULL_RUN_STEP
    (cd "$TREE" && end_desk_e2e) >>"$1" 2>&1 9>&- </dev/null
    return "$status"
  fi
  run_limited_rounds "$@"
}
run_limited_rounds() {
  local log="$1" t0 status stopped=0
  shift
  awake_tick
  t0=$AWAKE
  STEP_AT=$SECONDS STEP_EPOCH="$(date +%s)" STEP_AWAKE=$AWAKE STEP_SLEPT=$SLEPT STEP_WAITED=0
  case "$1" in
    step_rust|step_node|step_window|step_desk_e2e) ;;
    *) (cd "$TREE" && "$@") >"$log" 2>&1 9>&- </dev/null; return ;;
  esac
  : >"$log"; : >"$log.skip"
  while :; do
    run_round "$log" "$log.skip" "$t0" "$@"
    status=$?
    [ "$status" = 125 ] || break
    stopped=1
  done
  rm -f "$log.skip" "$log.seen"
  [ "$status" != 0 ] || [ "$stopped" = 0 ] || status=1
  return "$status"
}

# One step: `$1` its name, `$2` its log's name, then its function and arguments. Timed, recorded; its status returned.
run_step() {
  local name="$1" log="$LOGS/$2.log" t0=$SECONDS status
  shift 2
  stop_if_stale
  echo "full-run: ${name}$(beside)…" >&2
  run_limited "$log" "$@"
  status=$?
  record_step "$name" "$log" $((SECONDS - t0)) "$status"
  return $status
}
# Step `$1` (log `$2`) recorded in the result: it took `$3` seconds and ended with status `$4`.
record_step() {
  local ok=true; [ "$4" = 0 ] || ok=false
  STEPS_JSON="$STEPS_JSON${STEPS_JSON:+,}{\"name\":$(json "$1"),\"ok\":$ok,\"secs\":$3,\"log\":$(json "$2")}"
  if [ "$4" != 0 ]; then
    echo "full-run: $1 FAILED (see $2)" >&2
    [ -n "$FIRST_FAILED_LOG" ] || FIRST_FAILED_LOG="$2"
  fi
}

# The window tests run beside the Rust tests and the node tests (#1422): none of them builds anything or uses
# another's files (the window tests serve the page on a port of their own and test it against a fake Cue), and the
# window tests took minutes the run spent doing nothing else. Begun in the background with its own limits
# (run_limited), it writes its status and time to window.status; finish_window records it, in its place after the
# node tests, as run_step would have. A run that ends early (stopped for a later commit) stops it with itself.
WINDOW_PID=""
start_window() {
  ( trap - EXIT; t0=$SECONDS; run_limited "$LOGS/window.log" step_window; echo "$? $((SECONDS - t0))" >"$LOGS/window.status" ) &
  WINDOW_PID=$!
}
# " and window tests" while the window tests run beside the step that begins, for the line saying which step it's at.
beside() { if [ -n "$WINDOW_PID" ] && kill -0 "$WINDOW_PID" 2>/dev/null; then echo " and window tests"; fi; }
# The window tests waited for and recorded; their status (1 when they ended without saying, as when stopped).
finish_window() {
  local status=1 secs=0
  [ -n "$WINDOW_PID" ] || return 1
  if kill -0 "$WINDOW_PID" 2>/dev/null; then echo "full-run: window tests…" >&2; fi
  wait "$WINDOW_PID" 2>/dev/null
  WINDOW_PID=""
  read -r status secs <"$LOGS/window.status" 2>/dev/null || status=1
  record_step "window tests" "$LOGS/window.log" "${secs:-0}" "${status:-1}"
  return "${status:-1}"
}
# The window tests stopped with everything they started, when the run ends before they do.
stop_window() {
  [ -n "$WINDOW_PID" ] && kill -0 "$WINDOW_PID" 2>/dev/null || return 0
  stop_tree "$WINDOW_PID"
}

# What a failed step's log names, one a line: cargo's "test <name> ... FAILED", this script's "node test <file> ...
# FAILED", and Playwright's numbered failures ("  1) [cue] › desk-list.spec.mjs:12:3 › …"), each once.
names_rust() { LC_ALL=C sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$1" | LC_ALL=C sed 's/ - should panic$//' | sort -u; }
names_node() { LC_ALL=C sed -n 's/^node test \(.*\) \.\.\. FAILED$/\1/p' "$1" | sort -u; }
names_spec() { LC_ALL=C grep -E '^ +[0-9]+\) ' "$1" | LC_ALL=C grep -oE '[^ ]+\.spec\.mjs:[0-9]+:[0-9]+' | LC_ALL=C sed 's/:[0-9]*:[0-9]*$//' | sort -u; }
# What the desk e2e table says failed (scripts/test-desk-e2e.sh's "  #<bug>  FAIL  <what>"), one a line: "#<bug> <what>".
names_desk_e2e() { LC_ALL=C sed -n 's/^  #\([0-9]*\)  FAIL  \(.*\)$/#\1 \2/p' "$1"; }

# The desk e2e step: run and recorded as run_step does, with what failed in it and a note. What fails in it fails the
# run: its checks go to F_DESK ("#<bug> <test's name, or no check>"), or the step's name to F_STEPS when it failed
# naming none. Its status 3: it couldn't run here (no Docker): skipped, which doesn't fail the run.
run_desk_e2e() {
  local name="desk e2e" log="$LOGS/desk-e2e.log" t0=$SECONDS status ok=false skipped="" note="" why="" failed="" n
  stop_if_stale
  echo "full-run: ${name}…" >&2
  run_limited "$log" step_desk_e2e
  status=$?
  case "$status" in
    0) ok=true ;;
    3) why="$(LC_ALL=C sed -n 's/^desk e2e: not run: //p' "$log" | tail -n 1)"; note="skipped${why:+: $why}"; skipped=',"skipped":true' ;;
    124) note="stopped after $((STEP_LIMIT / 60)) minutes" ;;
  esac
  while IFS= read -r n; do
    [ -n "$n" ] || continue
    failed="$failed${failed:+,}$(json "$n")"; F_DESK+=("$n")
  done < <(names_desk_e2e "$log")
  # Failed with no bug named (cue-host or the image didn't build, cargo test failed): its "failed: <why>" line.
  if [ "$status" = 1 ] && [ -z "$failed" ]; then
    why="$(LC_ALL=C sed -n 's/^desk e2e: failed: //p' "$log" | tail -n 1)"; note="failed${why:+: $why}"
  fi
  if [ "$status" != 0 ] && [ "$status" != 3 ] && [ -z "$failed" ]; then F_STEPS+=("$name"); fi
  STEPS_JSON="$STEPS_JSON${STEPS_JSON:+,}{\"name\":$(json "$name"),\"ok\":$ok$skipped,\"secs\":$((SECONDS - t0)),\"log\":$(json "$log"),\"failed\":[$failed],\"note\":$(json "$note")}"
  if [ "$status" = 3 ]; then
    echo "full-run: $name $note (the run doesn't fail for it; see $log)" >&2
  elif [ "$ok" != true ]; then
    echo "full-run: $name FAILED${note:+ ($note)} (see $log)" >&2
    [ -n "$FIRST_FAILED_LOG" ] || FIRST_FAILED_LOG="$log"
  fi
}

# What the app e2e's log says failed: node's spec reporter's "✖ <journey> (<time>)" lines, each journey once.
names_app_e2e() { LC_ALL=C sed -n 's/^✖ \(.*\) ([0-9.]*m\{0,1\}s)$/\1/p' "$1" | sort -u; }

# The app e2e step: run and recorded as run_step does, with the journeys that failed in it. It fails the run by its
# step's name ("app e2e", searched for as a whole), and its status 3 (it couldn't run here: no tmux) is skipped,
# which doesn't fail the run.
run_app_e2e() {
  local name="app e2e" log="$LOGS/app-e2e.log" t0=$SECONDS status ok=false skipped="" note="" failed="" n
  stop_if_stale
  echo "full-run: ${name}…" >&2
  run_limited "$log" step_app_e2e
  status=$?
  case "$status" in
    0) ok=true ;;
    3) note="skipped: $(LC_ALL=C sed -n 's/^app e2e: not run: //p' "$log" | tail -n 1)"; skipped=',"skipped":true' ;;
    *) F_STEPS+=("$name")
       while IFS= read -r n; do [ -n "$n" ] && failed="$failed${failed:+,}$(json "$n")"; done < <(names_app_e2e "$log") ;;
  esac
  STEPS_JSON="$STEPS_JSON${STEPS_JSON:+,}{\"name\":$(json "$name"),\"ok\":$ok$skipped,\"secs\":$((SECONDS - t0)),\"log\":$(json "$log"),\"failed\":[$failed],\"note\":$(json "$note")}"
  if [ "$status" = 3 ]; then
    echo "full-run: $name $note (the run doesn't fail for it; see $log)" >&2
  elif [ "$ok" != true ]; then
    echo "full-run: $name FAILED (see $log)" >&2
    [ -n "$FIRST_FAILED_LOG" ] || FIRST_FAILED_LOG="$log"
  fi
}

FLAKY=()           # what failed and then passed when run once more
CULPRITS=""        # every culprit found, as JSON objects joined by commas (see find_culprit)
write_result() {  # passed culprit-json note
  local failed="" flaky="" n tail=""
  for n in ${FAILED[@]+"${FAILED[@]}"}; do failed="$failed${failed:+,}$(json "$n")"; done
  for n in ${FLAKY[@]+"${FLAKY[@]}"}; do flaky="$flaky${flaky:+,}$(json "$n")"; done
  [ -z "$FIRST_FAILED_LOG" ] || tail="$(tail -n 60 "$FIRST_FAILED_LOG" 2>/dev/null)"
  local since=null; [ -z "$SINCE_FULL" ] || since="$(json "$SINCE_FULL")"
  mkdir -p "$(dirname "$OUT")"
  printf '{"at":%s,"since":%s,"passed":%s,"started":%s,"ended":%s,"steps":[%s],"failed":[%s],"culprit":%s,"culprits":[%s],"culprit_note":%s,"flaky":[%s],"tail":%s}\n' \
    "$(json "$AT_FULL")" "$since" "$1" "$STARTED" "$(now_ms)" "$STEPS_JSON" "$failed" "$2" "$CULPRITS" "$(json "$3")" "$flaky" "$(json "$tail")" >"$OUT.tmp" \
    && mv -f "$OUT.tmp" "$OUT"
}

STARTED="$(now_ms)"
rm -f "$OUT" "$LOGS"/*.log "$LOGS"/*.sample "$LOGS/window.status"
move_copy "$AT_FULL" >"$LOGS/copy.log" 2>&1 || { echo "full-run: couldn't make the clean copy at $AT in $TREE:" >&2; tail -n 20 "$LOGS/copy.log" >&2; exit 2; }

if run_step "build" build step_build; then
  run_step "code check" check step_check || F_STEPS+=("code check")
  stop_if_stale
  start_window
  if ! run_step "rust tests" rust step_rust; then
    while IFS= read -r n; do [ -n "$n" ] && F_RUST+=("$n"); done < <(names_rust "$LOGS/rust.log")
    [ ${#F_RUST[@]} -gt 0 ] || F_STEPS+=("rust tests")
  fi
  if ! run_step "node tests" node step_node; then
    while IFS= read -r n; do [ -n "$n" ] && F_NODE+=("$n"); done < <(names_node "$LOGS/node.log")
    [ ${#F_NODE[@]} -gt 0 ] || F_STEPS+=("node tests")
  fi
  if ! finish_window; then
    while IFS= read -r n; do [ -n "$n" ] && F_SPEC+=("$n"); done < <(names_spec "$LOGS/window.log")
    [ ${#F_SPEC[@]} -gt 0 ] || F_STEPS+=("window tests")
  fi
  run_desk_e2e
  run_app_e2e
  run_step "socket tests" protocol step_protocol || F_STEPS+=("socket tests")
else
  BUILD_OK=0
  F_STEPS+=("build")
fi
FAILED=(${F_STEPS[@]+"${F_STEPS[@]}"} ${F_RUST[@]+"${F_RUST[@]}"} ${F_NODE[@]+"${F_NODE[@]}"} ${F_SPEC[@]+"${F_SPEC[@]}"} ${F_DESK[@]+"${F_DESK[@]}"})

if [ ${#FAILED[@]} -eq 0 ]; then
  write_result true null "" || die "couldn't write $OUT"
  echo "full-run: passed" >&2
  echo "$OUT"
  exit 0
fi

# ---- the culprit -----------------------------------------------------------------------------------------------

# One step's function run in the copy: `$1` its log, then the function and what it's to run. Its status.
run_in_copy() {
  local log="$1"; shift
  stop_if_stale
  run_limited "$log" "$@"
}
# run_in_copy at another commit than --at: a desk e2e that couldn't run there (status 3: that commit has no
# scripts/test-desk-e2e.sh) doesn't fail there.
run_in_copy_there() {
  run_in_copy "$@"
  local status=$?
  if [ "$status" = 3 ] && { [ "$2" = step_desk_e2e ] || [ "$2" = step_app_e2e ] || [ "$2" = step_protocol ]; }; then return 0; fi
  return "$status"
}

step_fn() {
  case "$1" in
    build) echo step_build ;; "code check") echo step_check ;; "rust tests") echo step_rust ;;
    "node tests") echo step_node ;; "window tests") echo step_window ;; "desk e2e") echo step_desk_e2e ;;
    "app e2e") echo step_app_e2e ;; "socket tests") echo step_protocol ;;
  esac
}

# Whether commit `$1` has file `$2`: by that path, or under any folder (a spec is named from its tests' folder).
in_commit() {
  git -C "$REPO" ls-tree -r --name-only "$1" | awk -v n="$2" '$0 == n || (length($0) > length(n) && substr($0, length($0) - length(n)) == "/" n) { f = 1 } END { exit !f }'
}

# What failed, as lines "<kind><tab><name>" (kind: s a step, r a Rust test, n a node test file, w a spec, d a desk
# e2e check), so a search can carry some of it apart from the rest (#1381).
TAB=$'\t'
tagged() {
  local n
  for n in ${F_STEPS[@]+"${F_STEPS[@]}"}; do printf 's\t%s\n' "$n"; done
  for n in ${F_RUST[@]+"${F_RUST[@]}"}; do printf 'r\t%s\n' "$n"; done
  for n in ${F_NODE[@]+"${F_NODE[@]}"}; do printf 'n\t%s\n' "$n"; done
  for n in ${F_SPEC[@]+"${F_SPEC[@]}"}; do printf 'w\t%s\n' "$n"; done
  for n in ${F_DESK[@]+"${F_DESK[@]}"}; do printf 'd\t%s\n' "$n"; done
}
# F_STEPS, F_RUST, F_NODE, F_SPEC and F_DESK made from tagged lines `$1`.
set_from() {
  local tag n
  F_STEPS=(); F_RUST=(); F_NODE=(); F_SPEC=(); F_DESK=()
  while IFS="$TAB" read -r tag n; do
    case "$tag" in s) F_STEPS+=("$n") ;; r) F_RUST+=("$n") ;; n) F_NODE+=("$n") ;; w) F_SPEC+=("$n") ;; d) F_DESK+=("$n") ;; esac
  done <<<"$1"
}

# STILL (of kind `$1`) added to FAILS, PASSED to PASSES, as tagged lines.
FAILS=""
PASSES=""
sort_out() {
  local n
  for n in ${STILL[@]+"${STILL[@]}"}; do FAILS="$FAILS$1$TAB$n"$'\n'; done
  for n in ${PASSED[@]+"${PASSED[@]}"}; do PASSES="$PASSES$1$TAB$n"$'\n'; done
}
# Node test files or specs `$6…` (kind `$1`) at commit `$2`, run by `$4` (its log `$3`, names read by `$5`): sorted out.
# One the commit doesn't have isn't run and doesn't fail there (run all the same, its runner would say there is no
# such test and fail).
split_files() {
  local kind="$1" at="$2" log="$3" step="$4" names="$5" n status have=() gone=()
  shift 5
  for n in "$@"; do if in_commit "$at" "$n"; then have+=("$n"); else gone+=("$n"); fi; done
  STILL=(); PASSED=()
  if [ ${#have[@]} -gt 0 ]; then
    run_in_copy "$log" "$step" "${have[@]}"; status=$?
    STILL=("${have[@]}"); still_failing "$status" "$log" "$names"
  fi
  PASSED=(${PASSED[@]+"${PASSED[@]}"} ${gone[@]+"${gone[@]}"})
  sort_out "$kind"
}

# Only what failed (F_*), run again in the copy at commit `$1` (logs named from `$2`), each thing judged on its own:
# what fails there goes to FAILS, what passes to PASSES (tagged lines). 2: the copy couldn't be put there. A Rust test's
# name that matches no test passes by itself; a desk e2e that couldn't run there passes (run_in_copy_there).
split_at() {
  local log="$2" s status keep=() gone=()
  FAILS=""; PASSES=""
  move_copy "$1" >"$log-copy.log" 2>&1 || return 2
  for s in ${F_STEPS[@]+"${F_STEPS[@]}"}; do
    if run_in_copy_there "$log-${s%% *}.log" "$(step_fn "$s")"; then gone+=("$s"); else keep+=("$s"); fi
  done
  STILL=(${keep[@]+"${keep[@]}"}); PASSED=(${gone[@]+"${gone[@]}"}); sort_out s
  if [ ${#F_RUST[@]} -gt 0 ]; then
    run_in_copy "$log-rust.log" step_rust "${F_RUST[@]}"; status=$?
    STILL=("${F_RUST[@]}"); still_failing "$status" "$log-rust.log" names_rust; sort_out r
  fi
  split_files n "$1" "$log-node.log" step_node names_node ${F_NODE[@]+"${F_NODE[@]}"}
  split_files w "$1" "$log-window.log" step_window names_spec ${F_SPEC[@]+"${F_SPEC[@]}"}
  if [ ${#F_DESK[@]} -gt 0 ]; then
    run_in_copy_there "$log-desk-e2e.log" step_desk_e2e; status=$?
    STILL=("${F_DESK[@]}"); still_failing "$status" "$log-desk-e2e.log" names_desk_e2e; sort_out d
  fi
  return 0
}

# The names in STILL (what failed, of one kind) that still fail after being run once more with status `$1`: those
# its log `$2` names with `$3`, all of them when it failed and named none; the others are left in PASSED.
STILL=()
PASSED=()
still_failing() {
  local status="$1" log="$2" names="$3" n named="" keep=() gone=()
  [ "$status" = 0 ] || named="$("$names" "$log")"
  for n in ${STILL[@]+"${STILL[@]}"}; do
    if [ "$status" != 0 ] && { [ -z "$named" ] || grep -qxF -- "$n" <<<"$named"; }; then keep+=("$n"); else gone+=("$n"); fi
  done
  STILL=(${keep[@]+"${keep[@]}"})
  PASSED=(${gone[@]+"${gone[@]}"})
}

# What failed, run once more where it failed (the copy is at --at): what passes now fails only sometimes, and no
# commit is searched for it.
run_again() {
  local s status keep=()
  echo "full-run: running what failed once more…" >&2
  for s in ${F_STEPS[@]+"${F_STEPS[@]}"}; do
    if run_in_copy "$LOGS/again-${s%% *}.log" "$(step_fn "$s")"; then FLAKY+=("$s"); else keep+=("$s"); fi
  done
  F_STEPS=(${keep[@]+"${keep[@]}"})
  if [ ${#F_RUST[@]} -gt 0 ]; then
    run_in_copy "$LOGS/again-rust.log" step_rust "${F_RUST[@]}"; status=$?
    STILL=("${F_RUST[@]}"); still_failing "$status" "$LOGS/again-rust.log" names_rust; F_RUST=(${STILL[@]+"${STILL[@]}"}); FLAKY+=(${PASSED[@]+"${PASSED[@]}"})
  fi
  if [ ${#F_NODE[@]} -gt 0 ]; then
    run_in_copy "$LOGS/again-node.log" step_node "${F_NODE[@]}"; status=$?
    STILL=("${F_NODE[@]}"); still_failing "$status" "$LOGS/again-node.log" names_node; F_NODE=(${STILL[@]+"${STILL[@]}"}); FLAKY+=(${PASSED[@]+"${PASSED[@]}"})
  fi
  if [ ${#F_SPEC[@]} -gt 0 ]; then
    run_in_copy "$LOGS/again-window.log" step_window "${F_SPEC[@]}"; status=$?
    STILL=("${F_SPEC[@]}"); still_failing "$status" "$LOGS/again-window.log" names_spec; F_SPEC=(${STILL[@]+"${STILL[@]}"}); FLAKY+=(${PASSED[@]+"${PASSED[@]}"})
  fi
  # The whole desk e2e once more (its checks can't be run one by one): the checks that pass now fail only sometimes.
  if [ ${#F_DESK[@]} -gt 0 ]; then
    run_in_copy "$LOGS/again-desk-e2e.log" step_desk_e2e; status=$?
    STILL=("${F_DESK[@]}"); still_failing "$status" "$LOGS/again-desk-e2e.log" names_desk_e2e; F_DESK=(${STILL[@]+"${STILL[@]}"}); FLAKY+=(${PASSED[@]+"${PASSED[@]}"})
  fi
}

# What still fails, run at --since: what fails there too failed before this batch, goes to BEFORE and is searched
# for no further, so that one test broken for long doesn't hide the commit that broke another. 2: the copy couldn't
# be put there. A node test file or a spec --since doesn't have doesn't fail there (see fails_at).
BEFORE=()
drop_failing_before() {
  local tag n
  split_at "$SINCE_FULL" "$LOGS/since" || return 2
  while IFS="$TAB" read -r tag n; do [ -z "$tag" ] || BEFORE+=("$n"); done <<<"$FAILS"
  set_from "$PASSES"
  return 0
}

# Whether commit `$1` changed only documents (Markdown, a licence) or nothing at all, against its first
# parent: no test or build reads those, so it can't have broken anything, and a search that ends on it was led there
# by a test that fails only sometimes.
only_documents() {
  local f
  while IFS= read -r f; do
    case "$f" in
      "") ;;
      *.md|*.markdown|LICENSE|*/LICENSE) ;;
      *) return 1 ;;
    esac
  done < <(git -C "$REPO" diff --no-renames --name-only "$1^1" "$1" 2>/dev/null || echo "?")
  return 0
}

CULPRIT=null
NOTE="no --since given: nothing to search"
find_culprit() {
  local c status subject commits=() lo hi mid left set i k tag n names jlo=() jhi=() jset=() j=0 found=() fset=() said="" docs="" list many=0
  if [ "$SINCE_FULL" = "$AT_FULL" ]; then NOTE="--since is the commit that was run: no commits to search"; return; fi
  if ! git -C "$REPO" merge-base --is-ancestor "$SINCE_FULL" "$AT_FULL" 2>/dev/null; then
    NOTE="--since ($(git -C "$REPO" rev-parse --short "$SINCE_FULL")) isn't an earlier commit of this one's line: not searched"; return
  fi
  run_again
  left=$(( ${#F_STEPS[@]} + ${#F_RUST[@]} + ${#F_NODE[@]} + ${#F_SPEC[@]} + ${#F_DESK[@]} ))
  if [ "$left" = 0 ]; then NOTE="culprit unknown: what failed passed when run once more, so it fails only sometimes"; return; fi
  echo "full-run: looking for the commit that broke it…" >&2
  drop_failing_before; status=$?
  if [ "$status" = 2 ]; then NOTE="couldn't put the copy at --since ($(git -C "$REPO" rev-parse --short "$SINCE_FULL")): not searched"; return; fi
  left=$(( ${#F_STEPS[@]} + ${#F_RUST[@]} + ${#F_NODE[@]} + ${#F_SPEC[@]} + ${#F_DESK[@]} ))
  if [ "$left" = 0 ]; then NOTE="culprit unknown: it already fails at --since ($(git -C "$REPO" rev-parse --short "$SINCE_FULL")), before this batch"; return; fi
  while IFS= read -r c; do [ -n "$c" ] && commits+=("$c"); done < <(git -C "$REPO" rev-list --first-parent --reverse "$SINCE_FULL..$AT_FULL")
  # By halving, each thing that failed on its own (#1381): a job is a set that passes before commits[lo+1] (at
  # --since) and fails at commits[hi] (at first the last one, --at). Run at the middle, what fails there is searched
  # in the first half and what passes in the second, so two things broken by two commits are each blamed on their
  # own, and one thing costs no more runs than a search of everything together.
  hi=$(( ${#commits[@]} - 1 ))
  if [ "$hi" -lt 0 ]; then NOTE="no commits between --since and the commit that was run: not searched"; return; fi
  jlo=(-1); jhi=("$hi"); jset=("$(tagged)")
  while [ "$j" -lt ${#jlo[@]} ]; do
    lo="${jlo[$j]}"; hi="${jhi[$j]}"; set="${jset[$j]}"; j=$((j + 1))
    if [ $((hi - lo)) -le 1 ]; then found+=("$hi"); fset+=("$set"); continue; fi
    mid=$(( (lo + hi) / 2 ))
    set_from "$set"
    split_at "${commits[$mid]}" "$LOGS/find-$(git -C "$REPO" rev-parse --short "${commits[$mid]}")"; status=$?
    if [ "$status" = 2 ]; then NOTE="couldn't put the copy at $(git -C "$REPO" rev-parse --short "${commits[$mid]}"): the search stopped there"; return; fi
    if [ -n "$FAILS" ]; then jlo+=("$lo"); jhi+=("$mid"); jset+=("$FAILS"); fi
    if [ -n "$PASSES" ]; then jlo+=("$mid"); jhi+=("$hi"); jset+=("$PASSES"); fi
  done
  # The commits found, oldest first, each with what it broke. One that changed only documents broke nothing: what
  # the search led there fails only sometimes.
  for i in "${!commits[@]}"; do
    names=()
    for k in "${!found[@]}"; do
      [ "${found[$k]}" = "$i" ] || continue
      while IFS="$TAB" read -r tag n; do [ -z "$tag" ] || names+=("$n"); done <<<"${fset[$k]}"
    done
    [ ${#names[@]} -gt 0 ] || continue
    c="${commits[$i]}"
    subject="$(git -C "$REPO" log -1 --format=%s "$c")"
    if only_documents "$c"; then
      docs="$docs${docs:+; }the search for ${names[*]} ended on $(git -C "$REPO" rev-parse --short "$c") ($subject), which changed only documents"
      continue
    fi
    list=""; many=$((many + 1))
    for n in "${names[@]}"; do list="$list${list:+,}$(json "$n")"; done
    CULPRIT="{\"commit\":$(json "$c"),\"subject\":$(json "$subject")}"
    CULPRITS="$CULPRITS${CULPRITS:+,}{\"commit\":$(json "$c"),\"subject\":$(json "$subject"),\"failed\":[$list]}"
    said="$said${said:+; }$(git -C "$REPO" rev-parse --short "$c") ($subject) broke ${names[*]}"
  done
  if [ "$CULPRIT" = null ]; then
    NOTE="culprit unknown: $docs, so what failed fails only sometimes"
    return
  fi
  # `culprit` is the newest commit found: the one that broke main last.
  NOTE="the first commit since --since where what failed fails"
  [ "$many" -le 1 ] || NOTE="each thing that failed is blamed on the first commit since --since where it fails: $said"
  [ -z "$docs" ] || NOTE="$NOTE; $docs, so that fails only sometimes"
  [ ${#FLAKY[@]} -eq 0 ] || NOTE="$NOTE; some of it passed when run once more and is blamed on no commit"
  [ ${#BEFORE[@]} -eq 0 ] || NOTE="$NOTE; already failing before this batch and blamed on no commit: ${BEFORE[*]}"
}
if [ -n "$SINCE_FULL" ]; then
  find_culprit
  # Back where the run was made, for whoever reads the copy next.
  git -C "$TREE" checkout -q --detach --force "$AT_FULL" 2>/dev/null && git -C "$TREE" clean -fdq 2>/dev/null
fi
[ "$BUILD_OK" = 1 ] || NOTE="$NOTE; the build failed, so no test ran"

keep_failed_logs
write_result false "$CULPRIT" "$NOTE" || die "couldn't write $OUT"
echo "full-run: FAILED: ${FAILED[*]}" >&2
echo "$OUT"
exit 1
