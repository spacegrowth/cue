#!/bin/bash
# scripts/full-run.sh against stand-ins: a throwaway repository of a few commits and a steps file
# (CUE_FULL_RUN_STEPS) whose steps pass or fail by what the commit holds, each recording what it was asked. Nothing
# is built, no test of Cue's runs.
#   tests/release/full_run.test.sh      (tests/run.sh unit runs it)
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-full-run-test.XXXX")"
WORK="$(cd "$WORK" && pwd -P)"
trap 'rm -rf "$WORK"' EXIT
FAILED=0
CASE_FAILED=0
CASE=""
OUT=""
STATUS=0
export CALLS="$WORK/calls"
# A waiting call asks for the turn again this often (seconds), so the cases don't wait long.
export CUE_FULL_RUN_POLL=0.2

# ---- the stand-in steps ----------------------------------------------------------------------------------------
# A commit says what is broken in it by the files it holds: broken-build, broken-check, broken-rust (the names of the
# Rust tests that fail, one a line), broken-node (node test files), broken-window (spec files), slow (seconds the
# build takes), flaky-rust (Rust tests that fail the first time they are run in a case and pass after), flaky-check
# (the calls of the check step, counted in a case from 1, that fail). Asked for a
# node test file or a spec by name, the node and window steps fail whenever the commit names it broken, whether the
# file is there or not: as the real runners fail on a file that isn't. Each step appends "<step> <commit's subject> [names…]" to $CALLS.
cat >"$WORK/steps.sh" <<'STEPS'
called() { echo "$1 $(git log -1 --format=%s)${2:+ $2}" >>"$CALLS"; }
make_buildable() { called buildable; }
step_build() {
  called build-start
  [ ! -f slow ] || sleep "$(cat slow)"
  called build
  [ ! -f broken-build ] || { echo "error[E0308]: mismatched types"; return 1; }
}
step_check() {
  called check
  local n; n=$(($(cat "$CALLS.checks" 2>/dev/null || echo 0) + 1)); echo "$n" >"$CALLS.checks"
  [ ! -f flaky-check ] || ! grep -qx "$n" flaky-check || { echo "check: timed out"; return 1; }
  [ ! -f broken-check ] || { echo "check: a lock taken inside a longer expression"; return 1; }
}
# hang-rust: Rust tests that never end (each says it is slow, as libtest does, and starts a process in a group of
# its own); waits-rust: tests that are slow only while a hang-rust test runs, and pass otherwise. Both skip the names in
# CUE_FULL_RUN_SKIP, as the real steps do. hang-node: a node test file that never ends; hang-window: the window step
# never ends.
skipped() { [ -s "${CUE_FULL_RUN_SKIP:-}" ] && grep -qxF -- "$1" "$CUE_FULL_RUN_SKIP"; }
# The stand-in program's stacks: the commit's stuck.sample (macOS sample's form) read against its stuck.list, by the
# script's own tests_in_sample.
still_running_rust() { [ ! -f "$TREE/stuck.sample" ] || tests_in_sample "$TREE/stuck.sample" "$TREE/stuck.list"; }
hang() { perl -e 'setpgrp(0, 0); sleep 600' & echo "$!" >>"$CALLS.started"; sleep 600; }
step_rust() {
  called rust "$*"
  # waits-turn: seconds the step waits for another copy's full test run to end, saying so as scripts/rust-tests.sh
  # does, before it runs.
  if [ -f waits-turn ]; then
    echo "rust-tests: another full test run of this repository is going (in another copy); waiting for its end…"
    sleep "$(cat waits-turn)"
    echo "rust-tests: its turn is over; running."
  fi
  # slow-rust, slow-window: seconds the step takes, saying when it's done ("rust-ended", "window-ended").
  [ ! -f slow-rust ] || { sleep "$(cat slow-rust)"; called rust-ended; }
  [ ! -s "${CUE_FULL_RUN_SKIP:-}" ] || called rust-skipping "$(LC_ALL=C sort "$CUE_FULL_RUN_SKIP" | tr '\n' ' ')"
  echo "running 3 tests"
  skipped desk::lands::tests::it_passes || echo "test desk::lands::tests::it_passes ... ok"
  local n bad=1 hung=0
  if [ -f hang-rust ]; then
    while IFS= read -r n; do skipped "$n" || { echo "test $n has been running for over 1 seconds"; hung=1; }; done <hang-rust
  fi
  if [ -f waits-rust ]; then
    while IFS= read -r n; do if [ "$hung" = 1 ]; then echo "test $n has been running for over 1 seconds"; else echo "test $n ... ok"; fi; done <waits-rust
  fi
  [ "$hung" = 0 ] || hang
  # slow-rust: a test that is slow (seconds in the file) and then passes.
  if [ -f slow-rust ]; then
    echo "test testing::tests::desk_x::slow has been running for over 1 seconds"
    sleep "$(cat slow-rust)"
    echo "test testing::tests::desk_x::slow ... ok"
  fi
  # silent-hang: a test never ends and libtest says nothing of it (it ran on libtest's main thread, #1393).
  [ ! -f silent-hang ] || hang
  # ends-when-stopped: the test its stacks show running (stuck.sample) ends by itself, and says so, as the step is
  # being stopped (#1441).
  if [ -f ends-when-stopped ]; then
    trap 'echo "test $(cat ends-when-stopped) ... ok"; exit 1' TERM
    sleep 600 &
    echo "$!" >>"$CALLS.started"
    wait $!
  fi
  if [ -f flaky-rust ] && [ ! -f "$CALLS.flaked" ]; then
    touch "$CALLS.flaked"
    while IFS= read -r n; do echo "test $n ... FAILED"; done <flaky-rust
    return 1
  fi
  [ -f broken-rust ] || { echo "test result: ok."; return 0; }
  while IFS= read -r n; do echo "test $n ... FAILED"; done <broken-rust
  echo "test result: FAILED."
  return $bad
}
step_node() {
  called node "$*"
  if [ -f hang-node ]; then
    local t
    for t in tests/box.test.js tests/other.test.js; do
      skipped "$t" && continue
      echo "full-run: node test $t"
      if grep -qxF -- "$t" hang-node; then hang; fi
      called node-file "$t"
    done
    return 0
  fi
  [ -f broken-node ] || return 0
  local n
  while IFS= read -r n; do echo "node test $n ... FAILED"; done <broken-node
  return 1
}
step_window() {
  called window "$*"
  echo "${CUE_UI_WORKERS:-}" >>"$CALLS.workers"
  [ ! -f hang-window ] || hang
  [ ! -f slow-window ] || { sleep "$(cat slow-window)"; called window-ended; }
  [ -f broken-window ] || { echo "  12 passed"; return 0; }
  local n i=0
  while IFS= read -r n; do i=$((i + 1)); echo "  $i) [cue] › $n:12:3 › a row stays put ────"; echo "    Error: expected 1, got 2"; done <broken-window
  echo "  $i failed"
  return 1
}
# As scripts/test-desk-e2e.sh ends: "not run" without Docker (no-docker) or at a commit without it (no-desk-script),
# else its table, the bugs in broken-desk-e2e failing, and those in flaky-desk-e2e the first time it runs in a case.
step_desk_e2e() {
  called desk-e2e
  echo "step ${CUE_FULL_RUN_STEP:-}" >>"$CALLS.desk"
  [ ! -f hang-desk-e2e ] || sleep 60
  [ ! -f no-desk-script ] || { echo "desk e2e: not run: no scripts/test-desk-e2e.sh at this commit"; return 3; }
  [ ! -f no-docker ] || { echo "desk e2e: Docker isn't running. Start it with: colima start …"; echo "desk e2e: not run: Docker not running"; return 3; }
  [ ! -f broken-host ] || { echo "error: linking failed"; echo "desk e2e: failed: cue-host's build failed (see above)"; return 1; }
  local n bad=0 flaked=1
  [ ! -f flaky-desk-e2e ] || [ -f "$CALLS.desk-flaked" ] || { touch "$CALLS.desk-flaked"; flaked=0; }
  echo "desk e2e: 2 bugs"
  for n in 1238 1240; do
    if [ -f broken-desk-e2e ] && grep -qx "$n" broken-desk-e2e; then echo "  #$n  FAIL  desk_e2e::bug_${n}_it_holds"; bad=1
    elif [ "$flaked" = 0 ] && grep -qx "$n" flaky-desk-e2e; then echo "  #$n  FAIL  desk_e2e::bug_${n}_it_holds"; bad=1
    else echo "  #$n  PASS  desk_e2e::bug_${n}_it_holds"; fi
  done
  [ ! -f missing-desk-e2e ] || { echo "  #1246  FAIL  no check"; bad=1; }
  return $bad
}
# As tests/e2e/run.sh ends under node's spec reporter: "not run" without tmux (no-tmux), else the journeys in
# broken-app-e2e failing, each said twice (where it ran, and again under "failing tests:").
step_app_e2e() {
  called app-e2e
  [ ! -f no-tmux ] || { echo "app e2e: not run: no tmux on this machine"; return 3; }
  [ -f broken-app-e2e ] || { echo "✔ a journey passes (812.4ms)"; return 0; }
  local n
  while IFS= read -r n; do echo "✖ $n (1520.7ms)"; done <broken-app-e2e
  echo "✖ failing tests:"
  while IFS= read -r n; do echo "test at journeys/x.test.js:13:1"; echo "✖ $n (1520.7ms)"; done <broken-app-e2e
  return 1
}
# As tests/run.sh protocol ends: test_protocol.py's PASS/FAIL lines, failing when broken-protocol is there.
step_protocol() {
  called protocol
  [ -f broken-protocol ] || { echo "PASS test_a_socket_call"; return 0; }
  echo "FAIL test_a_socket_call: AssertionError: kept in Cue"
  return 1
}
# Its left containers removed (and whether the step is still said to be the full run's).
end_desk_e2e() { echo "end${CUE_FULL_RUN_STEP:+ still told $CUE_FULL_RUN_STEP}" >>"$CALLS.desk"; }
STEPS

# ---- running a case --------------------------------------------------------------------------------------------
# A case starts from a fresh repository (one commit, "base", with a node test file and a spec the cases break) and a
# fresh work folder.
commit() {  # subject, then what to do in the repository first
  local subject="$1"; shift
  (cd "$REPO" && eval "${1:-:}" && git add -A && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m "$subject")
  git -C "$REPO" rev-parse HEAD
}

start() {
  CASE="$1"; CASE_FAILED=0
  rm -rf "$WORK/repo" "$WORK/run"
  REPO="$WORK/repo"; RUN="$WORK/run"
  mkdir -p "$REPO"
  (cd "$REPO" && git init -q && echo "cue" >README.md && mkdir -p tests/ui && touch tests/box.test.js tests/ui/desk-list.spec.mjs)
  BASE="$(commit base)"
  : >"$CALLS"; rm -f "$CALLS.flaked" "$CALLS.lock" "$CALLS.checks" "$CALLS.started" "$CALLS.desk" "$CALLS.desk-flaked" "$CALLS.workers"
}

full_run() {
  OUT="$(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" "$@" 2>&1)"
  STATUS=$?
  RESULT="$RUN/result.json"
}

fail() { printf 'FAIL %s: %s\n%s\n%s\n' "$CASE" "$1" "$OUT" "$(cat "$RESULT" 2>/dev/null)" | sed '2,$s/^/    /'; FAILED=1; CASE_FAILED=1; }
exits() { [ "$STATUS" = "$1" ] || fail "exit $STATUS, not $1"; }
says() { grep -qF -- "$1" <<<"$OUT" || fail "doesn't say: $1"; }
# The result file's field `$1` (a path for node: steps.0.name), as JSON.
field() { node -e 'let v = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); for (const k of process.argv[2].split(".")) v = v == null ? undefined : v[k]; console.log(JSON.stringify(v))' "$RESULT" "$1" 2>&1; }
is() { local got; got="$(field "$1")"; [ "$got" = "$2" ] || fail "$1 is $got, not $2"; }
called() { grep -qxF -- "$1" "$CALLS" || fail "never ran: $1"; }
not_called() { if grep -qF -- "$1" "$CALLS"; then fail "ran: $1"; fi; }
done_case() { if [ "$CASE_FAILED" = 0 ]; then printf 'ok   %s\n' "$CASE"; fi; }

start "a passing run says passed, with every step, and its last line is the result file"
full_run --at "$BASE"
exits 0; is passed true; is at "\"$BASE\""; is since null; is failed "[]"; is culprit null; is tail '""'
is steps.0.name '"build"'; is steps.1.name '"code check"'; is steps.2.name '"rust tests"'; is steps.3.name '"node tests"'; is steps.4.name '"window tests"'
is steps.5.name '"desk e2e"'; is steps.5.advisory undefined; is steps.5.skipped undefined; is steps.5.failed "[]"; is steps.5.note '""'
is steps.4.ok true; is steps.5.ok true; is steps.2.log "\"$RUN/logs/rust.log\""; is steps.0.advisory undefined
is steps.6.name '"app e2e"'; is steps.6.ok true; is steps.6.skipped undefined; is steps.6.failed "[]"; is steps.6.log "\"$RUN/logs/app-e2e.log\""
is steps.7.name '"socket tests"'; is steps.7.ok true; is steps.7.log "\"$RUN/logs/protocol.log\""
[ "$(tail -n 1 <<<"$OUT")" = "$RESULT" ] || fail "the last line isn't the result file"
[ "$(field started)" -le "$(field ended)" ] 2>/dev/null || fail "started isn't before ended"
[ "$(git -C "$RUN/tree" rev-parse HEAD)" = "$BASE" ] || fail "the copy isn't at the commit"
[ -z "$(git -C "$REPO" status --porcelain)" ] || fail "the starting checkout was changed"
if grep -qiE "$(hostname -s)|$(id -un)" <(sed "s|$RUN||g; s|$WORK||g" "$RESULT"); then fail "the result says where it ran"; fi
done_case

start "the window tests run two browsers at a time in the full run; a number set by the caller wins (#1423)"
full_run --at "$BASE"
exits 0
[ "$(cat "$CALLS.workers" 2>/dev/null)" = 2 ] || fail "window tests ran with '$(cat "$CALLS.workers" 2>/dev/null)' browsers, not 2"
rm -f "$CALLS.workers"
OUT="$(cd "$REPO" && CUE_UI_WORKERS=3 CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$BASE" --again 2>&1)"; STATUS=$?
exits 0
[ "$(cat "$CALLS.workers" 2>/dev/null)" = 3 ] || fail "with CUE_UI_WORKERS=3 they ran with '$(cat "$CALLS.workers" 2>/dev/null)', not 3"
done_case

start "failing tests give passed=false and their names; the later steps still run"
AT="$(commit "break two" 'printf "desk::lands::tests::it_lands\ntesting::tests::desk_land::done_lands\n" >broken-rust; echo desk-list.spec.mjs >broken-window; echo tests/box.test.js >broken-node')"
full_run --at "$AT"
exits 1; is passed false; is culprit null
is failed '["desk::lands::tests::it_lands","testing::tests::desk_land::done_lands","tests/box.test.js","desk-list.spec.mjs"]'
is steps.0.ok true; is steps.2.ok false; is steps.3.ok false; is steps.4.ok false
grep -qF "it_lands ... FAILED" <<<"$(field tail)" || fail "the tail isn't the first failing step's log"
called "window break two"
[ "$(tail -n 1 <<<"$OUT")" = "$RESULT" ] || fail "the last line isn't the result file"
done_case

start "failing socket tests fail the run by the step's name (#1616: no step ran them before)"
AT="$(commit "break a socket test" 'touch broken-protocol')"
full_run --at "$AT"
exits 1; is passed false; is failed '["socket tests"]'; is steps.7.name '"socket tests"'; is steps.7.ok false
grep -qF "FAIL test_a_socket_call" "$RUN/logs/protocol.log" || fail "the socket tests' log isn't the step's"
done_case

start "the window tests run beside the Rust tests, each recorded on its own, and a failure in one still names its tests (#1422)"
AT="$(commit "both slow, a spec breaks" 'echo 3 >slow-rust; echo 3 >slow-window; echo desk-list.spec.mjs >broken-window')"
full_run --at "$AT"
exits 1; is failed '["desk-list.spec.mjs"]'
is steps.2.name '"rust tests"'; is steps.2.ok true; is steps.3.name '"node tests"'; is steps.4.name '"window tests"'; is steps.4.ok false
is steps.4.log "\"$RUN/logs/window.log\""
grep -qF "a row stays put" "$RUN/logs/window.log" || fail "the window log isn't the window step's"
if grep -qF "a row stays put" "$RUN/logs/rust.log"; then fail "the window step wrote in the Rust log"; fi
[ "$(field steps.4.secs)" -ge 3 ] || fail "the window step's time is $(field steps.4.secs), not its own 3 seconds"
# Begun together: each began before the other ended.
order="$(LC_ALL=C grep -oE '^(rust|rust-ended|window|window-ended) both slow' "$CALLS" | LC_ALL=C awk '{ print $1 }' | tr '\n' ' ')"
case "$order" in
  "rust window "*|"window rust "*) ;;
  *) fail "the two steps didn't begin together: $order" ;;
esac
grep -qF "full-run: rust tests and window tests…" <<<"$OUT" || fail "it doesn't say both run"
done_case

start "a failed build stops the rest and is named by its step; a failed code check doesn't stop the tests"
AT="$(commit "no build" 'touch broken-build')"
full_run --at "$AT"
exits 1; is failed '["build"]'; is steps.length 1; not_called "rust"; not_called "check"
grep -qF "mismatched types" <<<"$(field tail)" || fail "the tail isn't the build's log"
AT="$(commit "builds, check finds" 'git rm -q broken-build; touch broken-check')"
: >"$CALLS"
full_run --at "$AT"
exits 1; is failed '["code check"]'; is steps.length 8; called "rust builds, check finds"; called "desk-e2e builds, check finds"
called "app-e2e builds, check finds"; called "protocol builds, check finds"
done_case

start "app e2e failing fails the run by its step's name, names its journeys, and is traced to the commit that broke it"
C1="$(commit "one: fine" 'echo a >a')"
C2="$(commit "two: a journey breaks" 'printf "parking a session keeps it\nthe reply box takes a reply\n" >broken-app-e2e')"
full_run --at "$C2" --since "$BASE"
exits 1; is passed false; is failed '["app e2e"]'; is culprit.commit "\"$C2\""
is steps.6.name '"app e2e"'; is steps.6.ok false; is steps.6.failed '["parking a session keeps it","the reply box takes a reply"]'
grep -qF "✖ parking a session keeps it" <<<"$(field tail)" || fail "the tail isn't the app e2e's log"
says "app e2e FAILED"
called "app-e2e one: fine"
done_case

start "without tmux, app e2e is skipped and says why; the run still passes"
AT="$(commit "no tmux" 'touch no-tmux')"
full_run --at "$AT"
exits 0; is passed true; is steps.6.ok false; is steps.6.skipped true; is steps.6.failed "[]"; is steps.6.note '"skipped: no tmux on this machine"'
says "app e2e skipped: no tmux on this machine (the run doesn't fail for it"
done_case

start "desk e2e failing fails the run, names its failing checks, and is traced like a test"
AT="$(commit "two bugs open" 'echo 1240 >broken-desk-e2e; touch missing-desk-e2e')"
full_run --at "$AT" --since "$BASE"
exits 1; is passed false; is failed '["#1240 desk_e2e::bug_1240_it_holds","#1246 no check"]'; is culprit.commit "\"$AT\""
is steps.5.name '"desk e2e"'; is steps.5.ok false; is steps.5.advisory undefined; is steps.5.note '""'
is steps.5.failed '["#1240 desk_e2e::bug_1240_it_holds","#1246 no check"]'; is steps.5.log "\"$RUN/logs/desk-e2e.log\""
grep -qF "#1240  FAIL" <<<"$(field tail)" || fail "the tail isn't the desk e2e's log"
says "desk e2e FAILED"
called "desk-e2e two bugs open"; called "desk-e2e base"
[ "$(grep -c "^desk-e2e two bugs open" "$CALLS" | tr -d ' ')" = 2 ] || fail "desk e2e wasn't run once more at --at, once"
done_case

start "desk e2e failing beside another failure: both fail the run, each traced to its own commit"
C1="$(commit "one: a check breaks" 'touch broken-check')"
C2="$(commit "two: a bug open" 'echo 1238 >broken-desk-e2e')"
full_run --at "$C2" --since "$BASE"
exits 1; is failed '["code check","#1238 desk_e2e::bug_1238_it_holds"]'; is steps.5.failed '["#1238 desk_e2e::bug_1238_it_holds"]'
grep -qF "check: a lock taken" <<<"$(field tail)" || fail "the tail isn't the first failing step's log"
called "desk-e2e one: a check breaks"
is culprit.commit "\"$C2\""; is culprits.0.commit "\"$C1\""; is culprits.0.failed '["code check"]'; is culprits.1.failed '["#1238 desk_e2e::bug_1238_it_holds"]'
done_case

start "a desk e2e check that passes when run once more fails only sometimes: flaky, blamed on no commit"
AT="$(commit "a bug sometimes" 'echo 1240 >flaky-desk-e2e')"
full_run --at "$AT" --since "$BASE"
exits 1; is failed '["#1240 desk_e2e::bug_1240_it_holds"]'; is flaky '["#1240 desk_e2e::bug_1240_it_holds"]'; is culprit null
not_called "desk-e2e base"
done_case

start "a commit without the desk e2e doesn't fail it: the commit that broke it is still found"
C1="$(commit "one: before the desk e2e" 'touch no-desk-script')"
C2="$(commit "two: a bug open" 'git rm -q no-desk-script; echo 1240 >broken-desk-e2e')"
full_run --at "$C2" --since "$C1"
exits 1; is failed '["#1240 desk_e2e::bug_1240_it_holds"]'; is culprit.commit "\"$C2\""
called "desk-e2e one: before the desk e2e"
done_case

start "without Docker, desk e2e is skipped and says why; the run still passes"
AT="$(commit "no docker" 'touch no-docker')"
full_run --at "$AT"
exits 0; is passed true; is steps.5.ok false; is steps.5.skipped true; is steps.5.failed "[]"; is steps.5.note '"skipped: Docker not running"'
says "desk e2e skipped: Docker not running (the run doesn't fail for it"
done_case

start "desk e2e failing before any bug ran fails the run by its step's name and says why in its note"
AT="$(commit "no host" 'touch broken-host')"
full_run --at "$AT"
exits 1; is passed false; is failed '["desk e2e"]'; is steps.5.ok false; is steps.5.failed "[]"
is steps.5.note "\"failed: cue-host's build failed (see above)\""
grep -qF "linking failed" <<<"$(field tail)" || fail "the tail isn't the desk e2e's log"
done_case

start "desk e2e stopped at the step limit fails the run and still has its left containers removed"
AT="$(commit "hangs" 'touch hang-desk-e2e')"
CUE_FULL_RUN_STEP_LIMIT=2 full_run --at "$AT"
exits 1; is failed '["desk e2e"]'; is steps.5.ok false; is steps.5.note '"stopped after 0 minutes"'
[ "$(tr '\n' ',' <"$CALLS.desk" 2>/dev/null)" = "step desk-e2e,end," ] || fail "not told it's the full run's step, then its containers removed: $(tr '\n' ',' <"$CALLS.desk" 2>/dev/null)"
done_case

start "a desk e2e that ends by itself has its left containers removed too, and only its step is told it's the full run's"
full_run --at "$BASE"
exits 0
[ "$(tr '\n' ',' <"$CALLS.desk" 2>/dev/null)" = "step desk-e2e,end," ] || fail "not told it's the full run's step, then its containers removed: $(tr '\n' ',' <"$CALLS.desk" 2>/dev/null)"
done_case

start "with --since, the culprit is the first commit where what failed fails, found by running only that"
C1="$(commit "one: fine" 'echo a >a')"
C2="$(commit "two: breaks landing" 'echo desk::lands::tests::it_lands >broken-rust')"
C3="$(commit "three: fine too" 'echo c >c')"
full_run --at "$C3" --since "$BASE"
exits 1; is passed false; is since "\"$BASE\""; is failed '["desk::lands::tests::it_lands"]'
is culprit.commit "\"$C2\""; is culprit.subject '"two: breaks landing"'
called "rust base desk::lands::tests::it_lands"; called "rust one: fine desk::lands::tests::it_lands"; called "rust two: breaks landing desk::lands::tests::it_lands"
not_called "node one: fine"; not_called "window two"; not_called "build two"
# What failed is run once more where it failed before any commit is searched; that one is never searched again.
[ "$(grep -cxF "rust three: fine too desk::lands::tests::it_lands" "$CALLS")" = 1 ] || fail "what failed wasn't run once more at --at, once"
is flaky "[]"
[ "$(git -C "$RUN/tree" rev-parse HEAD)" = "$C3" ] || fail "the copy wasn't put back at --at"
done_case

start "the culprit of a failed step is found by that step alone, and of a spec by that spec"
C1="$(commit "one: fine" 'echo a >a')"
C2="$(commit "two: check finds" 'touch broken-check')"
C3="$(commit "three: a spec breaks" 'echo desk-list.spec.mjs >broken-window')"
full_run --at "$C2" --since "$BASE"
exits 1; is culprit.commit "\"$C2\""; called "check one: fine"; not_called "rust one: fine"
(cd "$REPO" && git rm -q broken-check && git -c user.email=t@t -c user.name=t commit -qm "four: check fixed")
C4="$(git -C "$REPO" rev-parse HEAD)"
: >"$CALLS"
full_run --at "$C4" --since "$C2"
exits 1; is failed '["desk-list.spec.mjs"]'; is culprit.commit "\"$C3\""; is culprit.subject '"three: a spec breaks"'
called "window two: check finds desk-list.spec.mjs"; not_called "check two"
done_case

start "failing already at --since: no culprit, and the note says it failed before this batch"
C1="$(commit "one: broken from the start" 'echo tests/box.test.js >broken-node')"
C2="$(commit "two" 'echo b >b')"
C3="$(commit "three" 'echo c >c')"
full_run --at "$C3" --since "$C1"
exits 1; is failed '["tests/box.test.js"]'; is culprit null
grep -qF "culprit unknown: it already fails at --since" <<<"$(field culprit_note)" || fail "the note doesn't say it failed before"
grep -qF "before this batch" <<<"$(field culprit_note)" || fail "the note doesn't say before this batch"
not_called "node two tests/box.test.js"
[ "$(git -C "$RUN/tree" rev-parse HEAD)" = "$C3" ] || fail "the copy wasn't put back at --at"
done_case

start "one test failing before the batch doesn't hide the commit that broke another"
C1="$(commit "one: a node test broken from the start" 'echo tests/box.test.js >broken-node')"
C2="$(commit "two" 'echo b >b')"
C3="$(commit "three: a Rust test breaks" 'echo desk::lands::tests::new_one >broken-rust')"
C4="$(commit "four" 'echo d >d')"
full_run --at "$C4" --since "$C1"
exits 1; is failed '["desk::lands::tests::new_one","tests/box.test.js"]'; is flaky "[]"
is culprit.commit "\"$C3\""; is culprit.subject '"three: a Rust test breaks"'
grep -qF "already failing before this batch and blamed on no commit: tests/box.test.js" <<<"$(field culprit_note)" || fail "the note doesn't name what failed before"
called "node one: a node test broken from the start tests/box.test.js"; not_called "node two tests/box.test.js"; not_called "node three"
called "rust two desk::lands::tests::new_one"
done_case

start "two things broken by two commits are each blamed on the first commit where it fails, not both on the older (#1381)"
C1="$(commit "one: a node test breaks (#10)" 'echo tests/box.test.js >broken-node')"
C2="$(commit "two" 'echo b >b')"
C3="$(commit "three: a Rust test breaks too (#12)" 'echo desk::lands::tests::new_one >broken-rust')"
C4="$(commit "four" 'echo d >d')"
full_run --at "$C4" --since "$BASE"
exits 1; is failed '["desk::lands::tests::new_one","tests/box.test.js"]'
is culprit.commit "\"$C3\""; is culprit.subject '"three: a Rust test breaks too (#12)"'
is culprits "[{\"commit\":\"$C1\",\"subject\":\"one: a node test breaks (#10)\",\"failed\":[\"tests/box.test.js\"]},{\"commit\":\"$C3\",\"subject\":\"three: a Rust test breaks too (#12)\",\"failed\":[\"desk::lands::tests::new_one\"]}]"
grep -qF "each thing that failed is blamed on the first commit since --since where it fails" <<<"$(field culprit_note)" || fail "the note doesn't say each is blamed on its own"
# One halving at c2 splits them: the node test fails there, the Rust test passes; each is then searched in its half.
called "rust two desk::lands::tests::new_one"; called "node two tests/box.test.js"
called "rust three: a Rust test breaks too (#12) desk::lands::tests::new_one"; called "node one: a node test breaks (#10) tests/box.test.js"
not_called "rust one: a node test breaks"; not_called "node three"
done_case

start "a single culprit lists what it broke in culprits too"
C1="$(commit "one: breaks two tests" 'printf "a::one\na::two\n" >broken-rust')"
C2="$(commit "two" 'echo b >b')"
full_run --at "$C2" --since "$BASE"
exits 1; is culprit.commit "\"$C1\""
is culprits "[{\"commit\":\"$C1\",\"subject\":\"one: breaks two tests\",\"failed\":[\"a::one\",\"a::two\"]}]"
is culprit_note '"the first commit since --since where what failed fails"'
done_case

start "what passes when run once more fails only sometimes: listed as flaky, blamed on no commit"
C1="$(commit "one: fine" 'echo a >a')"
C2="$(commit "two: one sometimes, one always" 'echo a::sometimes >flaky-rust; echo tests/box.test.js >broken-node')"
full_run --at "$C2" --since "$BASE"
exits 1; is failed '["a::sometimes","tests/box.test.js"]'; is flaky '["a::sometimes"]'
is culprit.commit "\"$C2\""; not_called "rust base"; not_called "rust one: fine"; called "node one: fine tests/box.test.js"
grep -qF "passed when run once more" <<<"$(field culprit_note)" || fail "the note doesn't say some of it fails only sometimes"
C3="$(commit "three: only the one that fails sometimes" 'git rm -q broken-node')"
rm -f "$CALLS.flaked"; : >"$CALLS"
full_run --at "$C3" --since "$C1"
exits 1; is passed false; is failed '["a::sometimes"]'; is flaky '["a::sometimes"]'; is culprit null
grep -qF "fails only sometimes" <<<"$(field culprit_note)" || fail "the note doesn't say it fails only sometimes"
not_called "rust one: fine"; not_called "buildable two"
done_case

start "a spec or node test file added failing is blamed on the commit that added it: it fails nowhere it isn't"
C1="$(commit "one: would fail if asked" 'echo new.spec.mjs >broken-window; echo tests/new.test.js >broken-node')"
C2="$(commit "two: adds them" 'touch tests/new.test.js tests/ui/new.spec.mjs')"
C3="$(commit "three" 'echo c >c')"
C4="$(commit "four" 'echo d >d')"
full_run --at "$C4" --since "$C1"
exits 1; is failed '["tests/new.test.js","new.spec.mjs"]'; is culprit.commit "\"$C2\""; is culprit.subject '"two: adds them"'
not_called "window one: would fail if asked new.spec.mjs"; not_called "node one: would fail if asked tests/new.test.js"
called "window two: adds them new.spec.mjs"; called "node two: adds them tests/new.test.js"
done_case

start "a search that ends on a commit that changed only documents blames no commit: what failed fails only sometimes"
# The check fails twice at --at (the run and once more), passes at --since and at c1: by halving, c2 is all that's left.
C1="$(commit "one: code" 'printf "1\n2\n" >flaky-check; echo a >a')"
C2="$(commit "two: a document (#9)" 'mkdir -p docs && echo plan >docs/plan.md && echo note >NOTES.md')"
full_run --at "$C2" --since "$BASE"
exits 1; is failed '["code check"]'; is culprit null; called "check one: code"
grep -qF "changed only documents, so what failed fails only sometimes" <<<"$(field culprit_note)" || fail "the note doesn't say it ended on documents"
done_case

start "a commit that changed a document and code can still be blamed"
C1="$(commit "one: a document and a check break" 'echo plan >plan.md; touch broken-check')"
full_run --at "$C1" --since "$BASE"
exits 1; is culprit.commit "\"$C1\""
done_case

start "the culprit is searched by halving, not commit by commit"
for n in 1 2 3 4 5; do commit "c$n" "echo $n >f" >/dev/null; done
C6="$(commit "c6" 'touch broken-check')"
commit "c7" 'echo 7 >f' >/dev/null
C8="$(commit "c8" 'echo 8 >f')"
: >"$CALLS"
full_run --at "$C8" --since "$BASE"
exits 1; is failed '["code check"]'; is culprit.commit "\"$C6\""
# The run, once more at --at, at --since, then three halvings of eight commits (c4, c6, c5).
[ "$(grep -c "^check " "$CALLS" | tr -d ' ')" = 6 ] || fail "the check ran $(grep -c "^check " "$CALLS") times, not 6: $(grep "^check " "$CALLS" | tr '\n' ',')"
called "check c4"; called "check c5"; called "check c6"; not_called "check c1"; not_called "check c2"; not_called "check c7"
done_case

start "asked again for a run already made, it runs nothing and answers as that run did; --again makes it"
C1="$(commit "one: breaks" 'echo tests/box.test.js >broken-node')"
full_run --at "$C1" --since "$BASE"
exits 1; is culprit.commit "\"$C1\""
WAS="$(cat "$RESULT")"; : >"$CALLS"
full_run --at "$C1" --since "$BASE"
exits 1; says "already made for these commits"; not_called "build"
[ "$(tail -n 1 <<<"$OUT")" = "$RESULT" ] || fail "the last line isn't the result file"
[ "$(cat "$RESULT")" = "$WAS" ] || fail "the result was written again"
full_run --at "$C1"
exits 1; is since null; called "build one: breaks"
: >"$CALLS"
full_run --at "$BASE"
exits 0; called "build base"
: >"$CALLS"
full_run --at "$BASE"
exits 0; says "already made for these commits"; not_called "build"
full_run --at "$BASE" --again
exits 0; called "build base"
done_case

start "the same run asked for twice at once is made once: the second waits and gets the first's result"
SLOW="$(commit "slow" 'echo 2 >slow')"
(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
full_run --at "$SLOW"
exits 0; says "another full run is using"; says "already made for these commits"; is passed true; is at "\"$SLOW\""
wait "$FIRST" || fail "the first call failed: $(cat "$WORK/first.out")"
[ "$(grep -c "^build slow" "$CALLS" | tr -d ' ')" = 1 ] || fail "the run was made $(grep -c "^build slow" "$CALLS") times"
done_case

start "the same commit asked for twice while another runs: made once, and the waiting calls use no processor"
SLOW="$(commit "slow" 'echo 4 >slow')"
NEXT="$(commit "next")"
(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" --out "$WORK/first.json" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
# Each waiting call timed: the one that only waited and answered with the other's result took next to no processor
# (lockf waiting on the turn's descriptor used to spin a whole core the whole time).
TIMEFORMAT='%U %S %R'
( cd "$REPO" && { time CUE_FULL_RUN_POLL=1 CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$NEXT" --since "$BASE" >"$WORK/twin.out" 2>&1; } 2>"$WORK/twin.cpu" ) &
TWIN=$!
{ time CUE_FULL_RUN_POLL=1 full_run --at "$NEXT" --since "$BASE"; } 2>"$WORK/main.cpu"
exits 0; is passed true; is at "\"$NEXT\""
wait "$TWIN" || fail "the twin call failed: $(cat "$WORK/twin.out")"
wait "$FIRST" || fail "the first call failed: $(cat "$WORK/first.out")"
[ "$( { echo "$OUT"; cat "$WORK/twin.out"; } | grep -c "already made for these commits" | tr -d ' ')" = 1 ] || fail "not one call answered with the other's result: $(cat "$WORK/twin.out")"
[ "$(grep -c "^build next" "$CALLS" | tr -d ' ')" = 1 ] || fail "the run of next was made $(grep -c "^build next" "$CALLS") times"
# The call that only waited is the one that answered with the other's result; both ask every second. Waiting, it
# uses under a tenth of the time it waits (spinning, it used all of it).
if grep -q "already made for these commits" <<<"$OUT"; then WAITED="$WORK/main.cpu"; else WAITED="$WORK/twin.cpu"; fi
awk '{ exit !($3 >= 3 && $1 + $2 < 0.1 * $3) }' "$WAITED" \
  || fail "the call that only waited used the processor: $(cat "$WAITED") (user system real)"
done_case

start "a call waiting for an older commit gives up when one for a later commit waits too"
SLOW="$(commit "slow" 'echo 3 >slow')"
OLD="$(commit "old")"
NEW="$(commit "new")"
(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" --out "$WORK/first.json" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$OLD" --out "$WORK/old.json" >"$WORK/old.out" 2>&1) &
OLDER=$!
for _ in $(seq 1 100); do grep -q "waiting for its end" "$WORK/old.out" && break; sleep 0.1; done
full_run --at "$NEW" --out "$WORK/new.json"
exits 0
wait "$OLDER"; OLD_STATUS=$?
[ "$OLD_STATUS" = 2 ] || fail "the older call exited $OLD_STATUS, not 2: $(cat "$WORK/old.out")"
grep -qF "a run of a later commit" "$WORK/old.out" || fail "the older call didn't say why: $(cat "$WORK/old.out")"
[ ! -e "$WORK/old.json" ] || fail "the older call wrote a result"
wait "$FIRST" || fail "the first call failed: $(cat "$WORK/first.out")"
not_called "build old"; called "build new"
[ -z "$(ls -A "$RUN/queue")" ] || fail "calls were left in the queue: $(ls "$RUN/queue")"
done_case

start "calls left by a Cue that quit give up waiting: one commit asked for three times is run once"
SLOW="$(commit "slow" 'echo 3 >slow')"
NEXT="$(commit "next")"
(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" --out "$WORK/first.json" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
# Two Cues that asked for next and then quit (each install starts a new one): their calls go on waiting.
sleep 60 & GONE1=$!
sleep 60 & GONE2=$!
(cd "$REPO" && CUE_FULL_RUN_CALLER=$GONE1 CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$NEXT" --since "$BASE" >"$WORK/w1.out" 2>&1) &
W1=$!
(cd "$REPO" && CUE_FULL_RUN_CALLER=$GONE2 CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$NEXT" --since "$BASE" >"$WORK/w2.out" 2>&1) &
W2=$!
for _ in $(seq 1 100); do grep -q "waiting for its end" "$WORK/w1.out" && grep -q "waiting for its end" "$WORK/w2.out" && break; sleep 0.1; done
kill "$GONE1" "$GONE2"; wait "$GONE1" "$GONE2" 2>/dev/null
wait "$W1"; S1=$?
wait "$W2"; S2=$?
[ "$S1" = 2 ] && [ "$S2" = 2 ] || fail "the calls whose Cue quit exited $S1 and $S2, not 2: $(cat "$WORK/w1.out" "$WORK/w2.out")"
grep -qF "whoever asked for it is gone" "$WORK/w1.out" || fail "a call whose Cue quit didn't say why: $(cat "$WORK/w1.out")"
kill -0 "$FIRST" 2>/dev/null || fail "they gave up only once the run before them ended"
# The Cue running now asks for the same commit: it waits its turn and makes the one run.
CUE_FULL_RUN_CALLER=$$ full_run --at "$NEXT" --since "$BASE"
exits 0; is at "\"$NEXT\""
wait "$FIRST" || fail "the first call failed: $(cat "$WORK/first.out")"
[ "$(grep -c "^build next" "$CALLS" | tr -d ' ')" = 1 ] || fail "the run of next was made $(grep -c "^build next" "$CALLS") times"
[ -z "$(ls -A "$RUN/queue")" ] || fail "calls were left in the queue: $(ls "$RUN/queue")"
done_case

start "a run whose Cue quit stops at its next step when a later commit waits, and leaves no result"
SLOW="$(commit "slow" 'echo 2 >slow')"
NEW="$(commit "new")"
sleep 60 & ASKER=$!
(cd "$REPO" && CUE_FULL_RUN_CALLER=$ASKER CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" --out "$WORK/first.json" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
kill "$ASKER"; wait "$ASKER" 2>/dev/null
full_run --at "$NEW" --out "$WORK/new.json"
exits 0
wait "$FIRST"; FIRST_STATUS=$?
[ "$FIRST_STATUS" = 2 ] || fail "the run whose Cue quit exited $FIRST_STATUS, not 2: $(cat "$WORK/first.out")"
grep -qF "stopped: whoever asked for it is gone" "$WORK/first.out" || fail "it didn't say why it stopped: $(cat "$WORK/first.out")"
[ ! -e "$WORK/first.json" ] || fail "the stopped run wrote a result"
not_called "check slow"; called "build new"
done_case

start "a run whose Cue quit goes on when nothing later waits: asked for again, it answers with its result"
SLOW="$(commit "slow" 'echo 2 >slow')"
sleep 60 & ASKER=$!
(cd "$REPO" && CUE_FULL_RUN_CALLER=$ASKER CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
kill "$ASKER"; wait "$ASKER" 2>/dev/null
CUE_FULL_RUN_CALLER=$$ full_run --at "$SLOW"
exits 0; says "already made for these commits"; is passed true
wait "$FIRST" || fail "the run whose Cue quit didn't finish: $(cat "$WORK/first.out")"
[ "$(grep -c "^build slow" "$CALLS" | tr -d ' ')" = 1 ] || fail "the run was made $(grep -c "^build slow" "$CALLS") times"
done_case

start "with no lockf, flock keeps the one run at a time"
mkdir -p "$WORK/bin"
printf '#!/bin/bash\necho "flock $*" >>"$CALLS.lock"\n' >"$WORK/bin/flock"; chmod +x "$WORK/bin/flock"
CUE_FULL_RUN_LOCKF=no-such-lockf PATH="$WORK/bin:$PATH" full_run --at "$BASE"
exits 0; is passed true
[ "$(cat "$CALLS.lock" 2>/dev/null)" = "flock -n 9" ] || fail "flock wasn't asked for the turn: $(cat "$CALLS.lock" 2>/dev/null)"
done_case

start "a bad commit, or none, is no run: exit 2 and no result file"
full_run --at no-such-commit
exits 2; says "no commit no-such-commit here"; [ ! -e "$RESULT" ] || fail "a result file was written"
full_run --at "$BASE" --since no-such-commit
exits 2; says "no commit no-such-commit here"
full_run
exits 2; says "usage: scripts/full-run.sh --at"
not_called "build"
done_case

start "the copy is kept between runs, with what git ignores in it; --out says where the result goes"
C1="$(commit "one" 'echo target >.gitignore')"
full_run --at "$BASE"
exits 0
mkdir -p "$RUN/tree/target"; echo warm >"$RUN/tree/target/built"; echo stray >"$RUN/tree/stray.txt"
full_run --at "$C1" --out "$WORK/elsewhere/r.json"
exits 0
[ -f "$RUN/tree/target/built" ] || fail "the copy's ignored build folder was removed"
[ ! -e "$RUN/tree/stray.txt" ] || fail "a stray file was left in the copy"
[ "$(git -C "$RUN/tree" rev-parse HEAD)" = "$C1" ] || fail "the copy wasn't moved to the new commit"
[ "$(tail -n 1 <<<"$OUT")" = "$WORK/elsewhere/r.json" ] && [ -f "$WORK/elsewhere/r.json" ] || fail "--out wasn't where the result went"
[ "$(git -C "$REPO" worktree list | wc -l | tr -d ' ')" = 2 ] || fail "more than the one copy was added"
done_case

start "two calls at once run one after the other"
SLOW="$(commit "slow" 'echo 2 >slow')"
(cd "$REPO" && CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$SLOW" --out "$WORK/first.json" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do grep -q "^build-start slow" "$CALLS" && break; sleep 0.1; done
full_run --at "$BASE" --out "$WORK/second.json"
exits 0; says "another full run is using"
wait "$FIRST" || fail "the first call failed: $(cat "$WORK/first.out")"
[ "$(grep -E "^(build-start|build|window) " "$CALLS" | tr '\n' ',')" = "build-start slow,build slow,window slow,build-start base,build base,window base," ] || fail "the two runs' steps were mixed: $(tr '\n' ',' <"$CALLS")"
RESULT="$WORK/first.json"; is passed true; is at "\"$SLOW\""
RESULT="$WORK/second.json"; is passed true; is at "\"$BASE\""
done_case

# Whether every process a hanging stand-in started in a group of its own was stopped with its step.
all_stopped() {
  local p
  [ -s "$CALLS.started" ] || { fail "no hanging test started anything"; return; }
  while IFS= read -r p; do if kill -0 "$p" 2>/dev/null; then fail "process $p a stopped test started still runs"; kill "$p"; fi; done <"$CALLS.started"
}

start "a Rust test past its limit is stopped and fails by name; the rest runs again without it, and the run ends"
AT="$(commit "one hangs" 'echo testing::tests::machines::hangs >hang-rust; echo testing::tests::parking::waits_its_turn >waits-rust')"
T0=$SECONDS
CUE_FULL_RUN_TEST_LIMIT=2 full_run --at "$AT"
exits 1; is failed '["testing::tests::machines::hangs"]'; is steps.2.ok false; is steps.3.ok true; is steps.4.ok true
[ $((SECONDS - T0)) -lt 60 ] || fail "the run took $((SECONDS - T0)) seconds"
grep -qF "testing::tests::machines::hangs ran past 2 seconds and was stopped" "$RUN/logs/rust.log" || fail "the log doesn't say which test ran past its limit"
grep -qE "^full-run: the step ran [0-9]+ seconds on the clock, [0-9]+ awake \(the test program's own time\), and 0 seconds asleep were left out$" "$RUN/logs/rust.log" || fail "the log doesn't say how long the step ran by each clock: $(tail -5 "$RUN/logs/rust.log")"
if sysctl -n kern.waketime >/dev/null 2>&1; then
  grep -qE "^full-run: the Mac (slept|didn't sleep) during the step" "$RUN/logs/rust.log" || fail "the log doesn't say whether the Mac slept during the step"
fi
grep -qxF "test testing::tests::parking::waits_its_turn ... ok" "$RUN/logs/rust.log" || fail "the test waiting behind the stopped one didn't run again"
called "rust-skipping one hangs desk::lands::tests::it_passes testing::tests::machines::hangs "
called "window one hangs"
all_stopped
done_case

start "a Rust test that never ends and that libtest says nothing of is named by its stack when the step is stopped"
AT="$(commit "silent hang" 'touch silent-hang
printf "%s\n" "Call graph:" \
  "    440 Thread_1   DispatchQueue_1: com.apple.main-thread  (serial)" \
  "    + 440 main  (in cue_lib-x) + 36  [0x1]" \
  "    +   440 cue_lib::testing::tests::desk_x::it_hangs::h0123456789abcdef  (in cue_lib-x) + 10  [0x2]" \
  "    440 Thread_2: testing::tests::desk_x::it_waits" \
  "    + 440 cue_lib::testing::tests::desk_x::it_waits::_\$u7b\$\$u7b\$closure\$u7d\$\$u7d\$::h1111111111111111  (in cue_lib-x) + 4  [0x3]" \
  "    +   440 cue_lib::db::test_turn::h2222222222222222  (in cue_lib-x) + 8  [0x4]" \
  "Total number in stack (recursive counted multiple times):" \
  "    440 cue_lib::testing::tests::desk_x::not_this::h3333333333333333  (in cue_lib-x) + 1  [0x5]" >stuck.sample
printf "%s\n" testing::tests::desk_x::it_hangs testing::tests::desk_x::it_waits testing::tests::desk_x::not_this >stuck.list')"
CUE_FULL_RUN_STEP_LIMIT=3 full_run --at "$AT"
exits 1; is failed '["testing::tests::desk_x::it_hangs"]'; is steps.2.ok false
grep -qxF "full-run: still running when it was stopped: testing::tests::desk_x::it_hangs; 1 more waiting for their turn" "$RUN/logs/rust.log" || fail "the log doesn't name what was still running: $(tail -5 "$RUN/logs/rust.log")"
grep -qE "^full-run: the step ran [0-9]+ seconds on the clock, [0-9]+ awake" "$RUN/logs/rust.log" || fail "the stopped step's log doesn't say how long it ran by each clock"
# Its logs outlast the next run's: kept under the commit it ran.
full_run --at "$BASE"
grep -qF "still running when it was stopped" "$RUN/logs/failed-$(git -C "$REPO" rev-parse --short "$AT")/rust.log" 2>/dev/null || fail "the stopped run's log wasn't kept: $(ls "$RUN/logs")"
all_stopped
done_case

start "a stuck test is named from stacks in the newer form of Rust's names, as Rust 1.100 builds them"
AT="$(commit "silent hang, newer names" 'touch silent-hang
printf "%s\n" "Call graph:" \
  "    440 Thread_1   DispatchQueue_1: com.apple.main-thread  (serial)" \
  "    + 440 main  (in cue_lib-x) + 36  [0x1]" \
  "    +   440 _RNvNtNtNtCs6cszZmQbOvA_7cue_lib7testing5tests6desk_xs_8it_hangs  (in cue_lib-x) + 10  [0x2]" \
  "    440 Thread_2: testing::tests::desk_x::it_waits" \
  "    + 440 _RNCNvNtNtNtCs6cszZmQbOvA_7cue_lib7testing5tests6desk_x8it_waits0B9_  (in cue_lib-x) + 4  [0x3]" \
  "    +   440 _RNvNtCs6cszZmQbOvA_7cue_lib2db9test_turn  (in cue_lib-x) + 8  [0x4]" \
  "    440 Thread_3: testing::tests::desk_x::not_this" \
  "    + 440 _RNvNtNtNtCs6cszZmQbOvA_7cue_lib7testing5tests6desk_x12not_this_one  (in cue_lib-x) + 4  [0x5]" \
  "Total number in stack (recursive counted multiple times):" >stuck.sample
printf "%s\n" testing::tests::desk_x::it_hangs testing::tests::desk_x::it_waits testing::tests::desk_x::not_this >stuck.list')"
CUE_FULL_RUN_STEP_LIMIT=3 full_run --at "$AT"
exits 1; is failed '["testing::tests::desk_x::it_hangs"]'
grep -qxF "full-run: still running when it was stopped: testing::tests::desk_x::it_hangs; 1 more waiting for their turn" "$RUN/logs/rust.log" || fail "the log doesn't name what was still running: $(tail -5 "$RUN/logs/rust.log")"
all_stopped
done_case

start "a test seen running that ends by itself as its step is stopped at the limit isn't failed for it: the step is"
AT="$(commit "ends as stopped" 'echo testing::tests::desk_x::it_ends >ends-when-stopped
printf "%s\n" "Call graph:" \
  "    440 Thread_1: testing::tests::desk_x::it_ends" \
  "    + 440 cue_lib::testing::tests::desk_x::it_ends::h0123456789abcdef  (in cue_lib-x) + 10  [0x2]" \
  "Total number in stack (recursive counted multiple times):" >stuck.sample
printf "%s\n" testing::tests::desk_x::it_ends >stuck.list')"
CUE_FULL_RUN_STEP_LIMIT=3 full_run --at "$AT"
exits 1; is failed '["rust tests"]'; is steps.2.ok false
grep -qxF "test testing::tests::desk_x::it_ends ... ok" "$RUN/logs/rust.log" || fail "the test didn't end as the step was stopped: $(tail -8 "$RUN/logs/rust.log")"
if grep -qF "it_ends ... FAILED" "$RUN/logs/rust.log"; then fail "the test that ended by itself was failed: $(tail -8 "$RUN/logs/rust.log")"; fi
grep -qxF "full-run: seen running, then ended by itself as the step was stopped (not failed for it): testing::tests::desk_x::it_ends" "$RUN/logs/rust.log" || fail "the log doesn't say it ended as the step was stopped: $(tail -8 "$RUN/logs/rust.log")"
all_stopped
done_case

start "two Rust tests that never end are each stopped in turn and both fail"
AT="$(commit "two hang" 'printf "a::first\nb::second\n" >hang-rust')"
CUE_FULL_RUN_TEST_LIMIT=2 full_run --at "$AT"
exits 1; is failed '["a::first","b::second"]'
[ "$(grep -c "^rust two hang" "$CALLS" | tr -d ' ')" = 3 ] || fail "the step didn't run three rounds: $(tr '\n' ',' <"$CALLS")"
all_stopped
done_case

start "a node test file past its limit is stopped and fails by name; the files after it still run"
AT="$(commit "node hangs" 'echo tests/box.test.js >hang-node')"
CUE_FULL_RUN_TEST_LIMIT=2 full_run --at "$AT"
exits 1; is failed '["tests/box.test.js"]'; is steps.3.ok false
called "node-file node hangs tests/other.test.js"; not_called "node-file node hangs tests/box.test.js"
all_stopped
done_case

start "a step past its limit is stopped with everything it started, and fails by its name"
AT="$(commit "window hangs" 'touch hang-window')"
T0=$SECONDS
CUE_FULL_RUN_STEP_LIMIT=3 full_run --at "$AT"
exits 1; is failed '["window tests"]'; is steps.4.ok false
[ $((SECONDS - T0)) -lt 60 ] || fail "the run took $((SECONDS - T0)) seconds"
all_stopped
done_case

start "time the Mac sleeps mid-step counts toward neither limit: a slow test that ends by itself passes"
AT="$(commit "sleeps" 'echo 2 >slow-rust')"
(cd "$REPO" && CUE_FULL_RUN_STEP_LIMIT=6 CUE_FULL_RUN_TEST_LIMIT=5 CUE_FULL_RUN_SLEPT_GAP=4 CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$AT" --out "$WORK/slept.json" >"$WORK/slept.out" 2>&1) &
RUNNER=$!
for _ in $(seq 1 100); do grep -q "^rust sleeps" "$CALLS" && break; sleep 0.1; done
# Asleep for 10 seconds: every process of the run stands still while the clock goes on.
ASLEEP="$(ps -axo pid=,ppid= | LC_ALL=C awk -v top="$RUNNER" '
  function walk(p,   n, i, k) { n = split(kids[p], k, " "); for (i = 1; i <= n; i++) walk(k[i]); print p }
  { kids[$2] = kids[$2] " " $1 }
  END { walk(top) }')"
# shellcheck disable=SC2086
kill -STOP $ASLEEP
sleep 10
# shellcheck disable=SC2086
kill -CONT $ASLEEP
wait "$RUNNER"; STATUS=$?; OUT="$(cat "$WORK/slept.out")"; RESULT="$WORK/slept.json"
exits 0; is passed true
grep -qxF "test testing::tests::desk_x::slow ... ok" "$RUN/logs/rust.log" || fail "the slow test was stopped: $(tail -5 "$RUN/logs/rust.log")"
done_case

start "time a step waits for another copy's full test run counts toward no limit: it runs its own after the wait"
# #1693: the rust step waited 29 minutes behind another copy's run and was stopped at 30, a minute into its own.
AT="$(commit "waits its turn" 'echo 8 >waits-turn; echo 1 >slow-rust')"
CUE_FULL_RUN_STEP_LIMIT=5 full_run --at "$AT"
exits 0; is passed true
grep -qxF "test testing::tests::desk_x::slow ... ok" "$RUN/logs/rust.log" || fail "the step was stopped: $(tail -5 "$RUN/logs/rust.log")"
# The stand-in's lines are rust-tests.sh's and test-runner.sh's own.
for s in rust-tests test-runner; do
  grep -qF "$s: another full test run of this repository is going (in another copy); waiting for its end…" "$ROOT/scripts/$s.sh" || fail "scripts/$s.sh no longer says it waits as full-run.sh reads it"
  grep -qF "$s: its turn is over; running." "$ROOT/scripts/$s.sh" || fail "scripts/$s.sh no longer says its wait is over as full-run.sh reads it"
done
done_case

start "a step that hangs after waiting for another copy's run is still stopped, its wait left out of the time it ran"
AT="$(commit "waits then hangs" 'echo 3 >waits-turn; touch silent-hang')"
T0=$SECONDS
CUE_FULL_RUN_STEP_LIMIT=3 full_run --at "$AT"
exits 1; is failed '["rust tests"]'
[ $((SECONDS - T0)) -lt 60 ] || fail "the run took $((SECONDS - T0)) seconds"
grep -qE "^full-run: [0-9]+ seconds it waited for another copy's full test run to end were left out too$" "$RUN/logs/rust.log" || fail "the log doesn't say the wait was left out: $(tail -5 "$RUN/logs/rust.log")"
all_stopped
done_case

start "a run whose Cue quit stops mid-step, not once the step ends, when a later commit waits"
HUNG="$(commit "hung" 'echo a::hangs >hang-rust')"
NEW="$(commit "new" 'git rm -q hang-rust')"
sleep 60 & ASKER=$!
(cd "$REPO" && CUE_FULL_RUN_CALLER=$ASKER CUE_FULL_RUN_STEPS="$WORK/steps.sh" "$ROOT/scripts/full-run.sh" --dir "$RUN" --at "$HUNG" --out "$WORK/first.json" >"$WORK/first.out" 2>&1) &
FIRST=$!
for _ in $(seq 1 100); do [ -s "$CALLS.started" ] && break; sleep 0.1; done
kill "$ASKER"; wait "$ASKER" 2>/dev/null
T0=$SECONDS
full_run --at "$NEW" --out "$WORK/new.json"
exits 0
[ $((SECONDS - T0)) -lt 60 ] || fail "the later run waited $((SECONDS - T0)) seconds"
wait "$FIRST"; FIRST_STATUS=$?
[ "$FIRST_STATUS" = 2 ] || fail "the run whose Cue quit exited $FIRST_STATUS, not 2: $(cat "$WORK/first.out")"
[ ! -e "$WORK/first.json" ] || fail "the stopped run wrote a result"
not_called "node hung"; called "build new"
all_stopped
done_case

if [ "$FAILED" = 0 ]; then echo "full run: all cases passed"; else echo "full run: FAILED"; exit 1; fi
