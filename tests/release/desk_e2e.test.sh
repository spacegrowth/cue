#!/bin/bash
# scripts/test-desk-e2e.sh against stand-ins: a throwaway folder holding the script, its Docker helper, a stand-in
# cue-host build, and stand-in `docker` and `cargo` on PATH that only record what they were asked and answer as a case
# says. No container starts, nothing is built, no test of Cue's runs.
#   tests/release/desk_e2e.test.sh      (tests/run.sh unit runs it)
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-desk-e2e-test.XXXX")"
trap 'rm -rf "$WORK"' EXIT
FAILED=0
CASE_FAILED=0
CASE=""
export CALLS="$WORK/calls"

# ---- the stand-ins ---------------------------------------------------------------------------------------------
# docker: STUB_DOCKER_DOWN (it isn't running), STUB_DOCKER_BLIND (it can't see the probe folder), STUB_LEFT (test
# containers are there: c0ffee of a test process that's gone, beef of one still running, STUB_LIVE_PID). cargo: prints
# STUB_TESTS (cargo's test lines) after "running N tests", or nothing with STUB_NO_BUILD; exits STUB_CARGO_STATUS;
# with STUB_LEAVE leaves a process running, its pid in $CALLS.left. A full run's work folder of the cases' own
# (CUE_FULL_RUN_DIR), so one going on this Mac doesn't count.
mkdir -p "$WORK/bin" "$WORK/root/scripts" "$WORK/root/tests/machines" "$WORK/root/src-tauri"
cat >"$WORK/bin/docker" <<'STUB'
#!/bin/bash
echo "docker $*" >>"$CALLS"
case "$1" in
  context) echo "unix:///stub.sock" ;;
  info) [ -z "${STUB_DOCKER_DOWN:-}" ] || { echo "Cannot connect to the Docker daemon" >&2; exit 1; } ;;
  image) exit 1 ;;
  commit) [ -z "${STUB_IMAGE_FAILS:-}" ] || { echo "commit failed" >&2; exit 1; } ;;
  ps) [ -z "${STUB_LEFT:-}" ] || printf 'c0ffee 999999\nbeef %s\n' "$STUB_LIVE_PID" ;;
  run)
    case "$*" in
      *"/probe:ro"*)
        [ -z "${STUB_DOCKER_BLIND:-}" ] || { echo "cat: /probe/probe: No such file or directory"; exit 1; }
        src="$(printf '%s\n' "$@" | sed -n 's/:\/probe:ro$//p')"
        cat "$src/probe" ;;
    esac ;;
esac
exit 0
STUB
cat >"$WORK/bin/cargo" <<'STUB'
#!/bin/bash
echo "cargo $* | machine=${CUE_DESK_E2E_MACHINE:-} machines=${CUE_TEST_MACHINES:-} " >>"$CALLS"
[ -z "${STUB_LEAVE:-}" ] || { sleep 300 >/dev/null 2>&1 </dev/null & echo $! >"$CALLS.left"; }
[ -n "${STUB_NO_BUILD:-}" ] && { echo "error[E0425]: cannot find value"; exit 101; }
case " $* " in
  *" --list "*) printf '%s\n' "${STUB_TESTS:-}" | sed -n 's/^test \([^ ]*\) .*/\1: test/p'; exit 0 ;;
  *" --exact "*) STUB_TESTS="$(for n in "$@"; do printf '%s\n' "${STUB_TESTS:-}" | grep -F "test $n ..."; done)" ;;
esac
echo "running $(printf '%s' "${STUB_TESTS:-}" | grep -c . | tr -d ' ') tests"
[ -z "${STUB_TESTS:-}" ] || printf '%s\n' "$STUB_TESTS"
exit "${STUB_CARGO_STATUS:-0}"
STUB
chmod +x "$WORK/bin/docker" "$WORK/bin/cargo"
cp "$ROOT/scripts/test-desk-e2e.sh" "$ROOT/scripts/machine-images.sh" "$WORK/root/scripts/"
printf '#!/bin/bash\necho "build-host.sh" >>"$CALLS"\n[ -z "${STUB_HOST_FAILS:-}" ] || { echo "error: linking failed"; exit 1; }\n' >"$WORK/root/scripts/build-host.sh"
chmod +x "$WORK/root/scripts/build-host.sh"
echo "setup" >"$WORK/root/tests/machines/setup.sh"
echo "start" >"$WORK/root/tests/machines/start.sh"

# Every bug's test line, `ok` unless named in $1 (bugs that fail) or $2 (bugs with no test).
tests_for() {
  local n
  for n in 1238 1239 1240 1241 1242 1243 1244 1245 1246 1258 1270; do
    case " $2 " in *" $n "*) continue ;; esac
    case " $1 " in
      *" $n "*) echo "test testing::tests::desk_e2e::bug_${n}_it_holds ... FAILED" ;;
      *) echo "test testing::tests::desk_e2e::bug_${n}_it_holds ... ok" ;;
    esac
  done
}

# ---- running a case --------------------------------------------------------------------------------------------
start() {
  CASE="$1"; CASE_FAILED=0
  unset STUB_DOCKER_DOWN STUB_DOCKER_BLIND STUB_LEFT STUB_LIVE_PID STUB_TESTS STUB_NO_BUILD STUB_CARGO_STATUS STUB_LEAVE STUB_HOST_FAILS STUB_IMAGE_FAILS
  : >"$CALLS"
}
run() {
  OUT="$(PATH="$WORK/bin:$PATH" CUE_FULL_RUN_DIR="$WORK/full-run" "$WORK/root/scripts/test-desk-e2e.sh" "$@" 2>&1)"
  STATUS=$?
}
fail() { printf 'FAIL %s: %s\n%s\n' "$CASE" "$1" "$OUT" | sed '3,$s/^/    /'; FAILED=1; CASE_FAILED=1; }
exits() { [ "$STATUS" = "$1" ] || fail "exit $STATUS, not $1"; }
says() { grep -qF -- "$1" <<<"$OUT" || fail "doesn't say: $1"; }
called() { grep -qF -- "$1" "$CALLS" || fail "never ran: $1"; }
not_called() { if grep -qF -- "$1" "$CALLS"; then fail "ran: $1"; fi; }
done_case() { if [ "$CASE_FAILED" = 0 ]; then printf 'ok   %s\n' "$CASE"; fi; }

start "every bug passing: a PASS line each, exit 0, on a container of this Mac's architecture"
export STUB_TESTS="$(tests_for "" "")"
run
exits 0; says "desk e2e: 11 bugs, 11 passed, 0 failed"; says "  #1238  PASS  desk_e2e::bug_1238_it_holds"; says "  #1246  PASS  desk_e2e::bug_1246_it_holds"
called "build-host.sh"; called "cargo test --lib desk_e2e:: -- --ignored --list | machine= machines=linux/"
[ "$(grep -c -- "cargo test --lib -- --ignored --test-threads=1 --exact" "$CALLS")" = 4 ] || fail "not four programs side by side"
for n in 1238 1258 1270; do [ "$(grep -c -- "--exact.*bug_${n}_" "$CALLS")" = 1 ] || fail "#$n not run once"; done
called "docker run --platform linux/"   # the machine image made
done_case

start "a failing bug and one with no test: FAIL lines for both, exit 1"
export STUB_TESTS="$(tests_for "1240" "1246")" STUB_CARGO_STATUS=101
run
exits 1; says "desk e2e: 11 bugs, 9 passed, 2 failed"
says "  #1240  FAIL  desk_e2e::bug_1240_it_holds"; says "  #1246  FAIL  no check"; says "  #1239  PASS  desk_e2e::bug_1239_it_holds"
done_case

start "tests that don't build: every bug says no check, and why"
export STUB_NO_BUILD=1
run
exits 1; says "desk e2e: 11 bugs, 0 passed, 11 failed"; says "  #1242  FAIL  no check (the tests didn't build: see above)"
done_case

start "a test cut off partway (no result on its line) fails its bug"
export STUB_TESTS="$(tests_for "" "1241"; echo "test testing::tests::desk_e2e::bug_1241_it_holds ... ")" STUB_CARGO_STATUS=101
run
exits 1; says "  #1241  FAIL  desk_e2e::bug_1241_it_holds"; says "desk e2e: 11 bugs, 10 passed, 1 failed"
done_case

start "every row passing still fails when cargo test failed, or another desk_e2e test did, and says why"
export STUB_TESTS="$(tests_for "" "")" STUB_CARGO_STATUS=101
run
exits 1; says "desk e2e: 11 bugs, 11 passed, 0 failed"
[ "$(tail -n 1 <<<"$OUT")" = "desk e2e: failed: cargo test exited 101 although every bug passed (see above)" ] || fail "the last line doesn't say cargo test failed"
export STUB_TESTS="$(tests_for "" ""; echo "test testing::tests::desk_e2e::the_rig_starts ... FAILED")"
run
exits 1; says "desk e2e: 11 bugs, 11 passed, 0 failed"
[ "$(tail -n 1 <<<"$OUT")" = "desk e2e: failed: other desk e2e tests failed: desk_e2e::the_rig_starts" ] || fail "the last line doesn't name the other test"
done_case

start "the second-machine cases are counted, and one that fails is named in the last line"
export STUB_TESTS="$(tests_for "" ""; echo "test testing::tests::desk_e2e::second_machine::it_goes_away ... ok"; echo "test testing::tests::desk_e2e::second_machine::the_lead_there ... FAILED")" STUB_CARGO_STATUS=101
run
exits 1; says "  second machine: 2 cases, 1 passed"
[ "$(tail -n 1 <<<"$OUT")" = "desk e2e: failed: other desk e2e tests failed: desk_e2e::second_machine::the_lead_there" ] || fail "the last line doesn't name the case"
done_case

start "cue-host or the image not built: no table, and the last line says why"
export STUB_HOST_FAILS=1
run
exits 1; not_called "cargo"
[ "$(tail -n 1 <<<"$OUT")" = "desk e2e: failed: cue-host's build failed (see above)" ] || fail "the last line doesn't say cue-host failed"
unset STUB_HOST_FAILS; export STUB_IMAGE_FAILS=1
run
exits 1; not_called "cargo"
[ "$(tail -n 1 <<<"$OUT")" = "desk e2e: failed: the test machine image couldn't be made (see above)" ] || fail "the last line doesn't say the image failed"
done_case

start "Docker not running: exit 3, the colima command, nothing built or run"
export STUB_DOCKER_DOWN=1
run
exits 3; says "colima start --mount <your home folder>:w --mount /var/folders:w"; says "desk e2e: not run: Docker not running"
not_called "build-host.sh"; not_called "cargo"
[ "$(tail -n 1 <<<"$OUT")" = "desk e2e: not run: Docker not running" ] || fail "the last line isn't why it didn't run"
done_case

start "Docker that can't see a mktemp -d folder: exit 3, the colima mounts"
export STUB_DOCKER_BLIND=1
run
exits 3; says "desk e2e: not run: Docker can't see temporary folders"; says "--mount /var/folders:w"; not_called "cargo"
done_case

start "--machine points the tests at that machine, with no Docker check and no image"
export STUB_DOCKER_DOWN=1 STUB_TESTS="$(tests_for "" "")"
run --machine test-vm
exits 0; says "desk e2e: on machine test-vm"; called "| machine=test-vm machines= "; not_called "docker"
called "cargo test --lib desk_e2e:: -- --ignored --test-threads=1 --skip desk_e2e::second_machine::"   # its disk and network left alone
run --machine
exits 2; says "usage: scripts/test-desk-e2e.sh [--machine <ssh alias>]"
done_case

start "at its end, the test containers whose process is gone are removed; a running one's are left"
export STUB_TESTS="$(tests_for "" "")" STUB_LEFT=1 STUB_LIVE_PID=$$
run
exits 0; called "docker ps -a --filter label=cue.desk-e2e"; called "docker rm -f c0ffee"; not_called "docker rm -f beef"
done_case

start "whatever the tests left running is ended with the run"
export STUB_TESTS="$(tests_for "" "")" STUB_LEAVE=1
rm -f "$CALLS.left"
run
exits 0
LEFT="$(cat "$CALLS.left" 2>/dev/null)"
[ -n "$LEFT" ] || fail "the stand-in left nothing to end"
if [ -n "$LEFT" ] && kill -0 "$LEFT" 2>/dev/null; then fail "process $LEFT the tests left is still running"; kill "$LEFT"; fi
done_case

start "beside a full run it doesn't start (exit 3), unless it is that run's own step"
mkdir -p "$WORK/full-run"
( exec 9>>"$WORK/full-run/lock"; if command -v lockf >/dev/null 2>&1; then lockf -s -t 0 9; else flock -n 9; fi && exec sleep 30 ) &
HOLDER=$!
sleep 0.5
export STUB_TESTS="$(tests_for "" "")"
run
exits 3; says "a full run is going on this Mac"; says "desk e2e: not run: a full run is going"; not_called "build-host.sh"; not_called "docker"
CUE_FULL_RUN_STEP=desk-e2e run
exits 0; says "desk e2e: 11 bugs, 11 passed, 0 failed"
kill "$HOLDER"; wait "$HOLDER" 2>/dev/null
run
exits 0
done_case

if [ "$FAILED" = 0 ]; then echo "desk e2e: all cases passed"; else echo "desk e2e: FAILED"; exit 1; fi
