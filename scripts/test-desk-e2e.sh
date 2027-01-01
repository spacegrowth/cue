#!/bin/bash
# The Desk's bugs #1238–#1246, #1258 and #1270, each proved fixed (or not) end to end: a real Cue hub, sessions on a Linux machine
# reached with real ssh, real git (src-tauri/src/testing/tests/desk_e2e/, one ignored test per bug, named
# desk_e2e::bug_<n>_<words>). docs/dev/desk-e2e.md.
#
#   scripts/test-desk-e2e.sh                     on a Docker container of this Mac's architecture (tests/machines/)
#   scripts/test-desk-e2e.sh --machine <alias>   on that ssh machine instead (CUE_DESK_E2E_MACHINE): it starts sessions
#                                                and makes branches there, so never one holding real projects
#
# On containers the tests run as four programs side by side (CUE_DESK_E2E_AT_ONCE for another number), among them the
# Desk kinds with another machine (desk_e2e::second_machine, docs/dev/desk-setups.md), which --machine leaves out.
#
# Ends with one line per bug: PASS or FAIL and its test's name ("no check" when no test names it). Exit 0 when every
# bug passed, 1 when any failed or something else did (then the last line is "desk e2e: failed: <why>": cue-host or the
# image didn't build, cargo test failed, another desk_e2e test failed), 3 when it can't run here: Docker isn't running or can't see this Mac's temporary
# folders, or a full run is going (unless this is its own step, CUE_FULL_RUN_STEP=desk-e2e). Then nothing ran, and
# the last line says why ("desk e2e: not run: <why>"). The test containers carry the label cue.desk-e2e=<pid of the
# test process>; at the end those whose process is gone are removed, and whatever the tests left running is ended.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUGS="1238 1239 1240 1241 1242 1243 1244 1245 1246 1258 1270"
# Checks that fail for a bug still open in Cue ("<bug> <why>", one a line): still FAIL (never counted as passing), the
# line says it's known. Take a line out once its bug's fix lands.
KNOWN_OPEN=""
MACHINE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --machine) MACHINE="${2:-}"; [ -n "$MACHINE" ] || { echo "usage: scripts/test-desk-e2e.sh [--machine <ssh alias>]" >&2; exit 2; }; shift ;;
    -h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "usage: scripts/test-desk-e2e.sh [--machine <ssh alias>]" >&2; exit 2 ;;
  esac
  shift
done

WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-desk-e2e.XXXX")"
OWN_DOCKER_CONFIG=""   # the Docker settings folder docker_here made, removed at the end
TESTS_GROUP=""         # the tests' own process group: whatever they started that is still there at the end goes with it
cleanup() {
  if [ -n "$TESTS_GROUP" ]; then
    kill -TERM -- "-$TESTS_GROUP" 2>/dev/null && { sleep 1; kill -KILL -- "-$TESTS_GROUP" 2>/dev/null; }
  fi
  # The test containers whose test process is gone (this run's, and any an earlier run left); a running one's stay.
  [ -z "$OWN_DOCKER_CONFIG" ] || { remove_orphan_containers; rm -rf "$OWN_DOCKER_CONFIG"; }
  rm -rf "$WORK"
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

not_run() {  # why (short, for the full run's step), then what to do about it
  echo "desk e2e: $2" >&2
  echo "desk e2e: not run: $1"
  exit 3
}

# Not beside a full run (scripts/full-run.sh) of this Mac, unless this is that run's own step (CUE_FULL_RUN_STEP): the
# two at once once ran this Mac out of processes. A run is going while its work folder's lock is held.
if [ "${CUE_FULL_RUN_STEP:-}" != desk-e2e ]; then
  FULL_RUN_DIR="${CUE_FULL_RUN_DIR:-}"
  if [ -z "$FULL_RUN_DIR" ]; then
    if [ -d "$HOME/Library/Caches" ]; then FULL_RUN_DIR="$HOME/Library/Caches/cue-full-run"; else FULL_RUN_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/cue-full-run"; fi
  fi
  if [ -f "$FULL_RUN_DIR/lock" ] && ! (
    exec 9>>"$FULL_RUN_DIR/lock"
    if command -v lockf >/dev/null 2>&1; then lockf -s -t 0 9; else flock -n 9; fi
  ); then
    not_run "a full run is going" "a full run is going on this Mac (its lock: $FULL_RUN_DIR/lock). Run this once it ends; it runs as the full run's own last step anyway."
  fi
fi

PLATFORM="linux/$(uname -m | sed 's/x86_64/amd64/; s/aarch64/arm64/')"
if [ -z "$MACHINE" ]; then
  # Docker up, and able to see a folder made with mktemp -d (on a Mac that's under /var/folders, which colima doesn't
  # share unless told: the tests' files there would look empty inside the containers).
  command -v docker >/dev/null 2>&1 || not_run "Docker not installed" "no docker command here. Install Docker (colima), then start it with: colima start --mount <your home folder>:w --mount /var/folders:w"
  # shellcheck disable=SC1091
  . "$ROOT/scripts/machine-images.sh"
  docker_here >/dev/null 2>&1 && OWN_DOCKER_CONFIG="$DOCKER_CONFIG" && docker info >/dev/null 2>&1 \
    || not_run "Docker not running" "Docker isn't running. Start it with: colima start --mount <your home folder>:w --mount /var/folders:w"
  PROBE="$(mktemp -d)"
  echo seen >"$PROBE/probe"
  seen="$(docker run --rm -v "$PROBE:/probe:ro" ubuntu:24.04 cat /probe/probe 2>&1)"
  rm -rf "$PROBE"
  [ "$seen" = seen ] || not_run "Docker can't see temporary folders" "Docker can't see a folder made with mktemp -d (it said: $(tail -n 1 <<<"$seen")). Start colima sharing them: colima stop; colima start --mount <your home folder>:w --mount /var/folders:w"
fi

# Failed before any test ran: the last line says why ("desk e2e: failed: <why>"), the full run's note too.
failed_before() { echo "desk e2e: failed: $1"; exit 1; }
"$ROOT/scripts/build-host.sh" || failed_before "cue-host's build failed (see above)"
if [ -z "$MACHINE" ]; then
  machine_images "$PLATFORM" || failed_before "the test machine image couldn't be made (see above)"
fi

# The tests, their output kept to be read for the table. One program runs them one at a time (they share the ssh stand-in
# and the World), each on a container of its own, so they are dealt out to AT_ONCE programs side by side (#2121), each
# writing to a log of its own: two at once in one log would cut each other's lines. On a machine of your own, one
# program, without the cases that cut its network and fill its disk (desk_e2e::second_machine). All in a process group
# of their own (TESTS_GROUP): what they leave running (a tail, a cat, an ssh) is ended with it at the end.
AT_ONCE="${CUE_DESK_E2E_AT_ONCE:-4}"
LOG="$WORK/tests.log"
tests() {  # the tests named (in full) in one program, or with none named, every one
  (cd "$ROOT/src-tauri" && "${TEST_ENV[@]}" cargo test --lib "$@") 2>&1 </dev/null
}
run_dealt() {
  local i failed=0 pids=() names=()
  tests desk_e2e:: -- --ignored --list >"$WORK/listed" || { cat "$WORK/listed"; return 1; }
  LC_ALL=C sed -n 's/: test$//p' "$WORK/listed" | LC_ALL=C sort -u | LC_ALL=C awk -v n="$AT_ONCE" -v dir="$WORK" '{ print > (dir "/deal-" ((NR - 1) % n)) }'
  for i in "$WORK"/deal-*; do
    [ -f "$i" ] || { echo "no desk_e2e test to run"; return 1; }
    names=()
    while IFS= read -r n; do names+=("$n"); done <"$i"
    tests -- --ignored --test-threads=1 --exact "${names[@]}" >"$i.log" &
    pids+=($!)
  done
  for i in "${!pids[@]}"; do wait "${pids[$i]}" || failed=$?; cat "$WORK/deal-$i.log"; done
  return "$failed"
}
if [ -n "$MACHINE" ]; then
  echo "desk e2e: on machine $MACHINE" >&2
  TEST_ENV=(env -u CUE_HOSTED -u CUE_TEST_MACHINES CUE_DESK_E2E_MACHINE="$MACHINE")
else
  TEST_ENV=(env -u CUE_HOSTED -u CUE_DESK_E2E_MACHINE CUE_TEST_MACHINES="$PLATFORM")
fi
set -m
( if [ -n "$MACHINE" ]; then tests desk_e2e:: -- --ignored --test-threads=1 --skip desk_e2e::second_machine::; else run_dealt; fi | tee "$LOG" ) &
TESTS_GROUP=$!
set +m
wait "$TESTS_GROUP"
TESTS_STATUS=$?
RAN=1
grep -qE '^running [0-9]+ tests?$' "$LOG" || RAN=0

# One line per bug: PASS only when it has tests and every one of their lines ends in "ok"; any other ending (FAILED,
# ignored, or none: a test killed, hung or crashed partway) is FAIL.
bad=0 passed=0 rows=""
for n in $BUGS; do
  lines="$(LC_ALL=C grep -E "^test .*desk_e2e::bug_${n}_[A-Za-z0-9_]* \.\.\.( |$)" "$LOG")"
  names="$(LC_ALL=C sed -n "s/^test \(.*desk_e2e::bug_${n}_[A-Za-z0-9_]*\) \.\.\..*/\1/p" <<<"$lines" | sort -u | sed 's/.*desk_e2e::/desk_e2e::/' | paste -sd ' ' -)"
  if [ -z "$names" ]; then
    what="no check"; [ "$RAN" = 1 ] || what="no check (the tests didn't build: see above)"
    rows="$rows$(printf '  #%s  FAIL  %s' "$n" "$what")"$'\n'; bad=$((bad + 1)); continue
  fi
  if LC_ALL=C grep -qvE ' \.\.\. ok$' <<<"$lines"; then
    known="$(LC_ALL=C sed -n "s/^$n //p" <<<"$KNOWN_OPEN")"
    [ -z "$known" ] || names="$names (known open bug: $known)"
    rows="$rows$(printf '  #%s  FAIL  %s' "$n" "$names")"$'\n'; bad=$((bad + 1))
  else
    rows="$rows$(printf '  #%s  PASS  %s' "$n" "$names")"$'\n'; passed=$((passed + 1))
  fi
done
echo
# The Desk kinds with another machine (docs/dev/desk-setups.md): one that failed is named in the last line.
there="$(LC_ALL=C grep -cE '^test .*desk_e2e::second_machine::[a-z0-9_]* \.\.\.' "$LOG")"
[ "$there" = 0 ] || echo "  second machine: $there cases, $(LC_ALL=C grep -cE '^test .*desk_e2e::second_machine::[a-z0-9_]* \.\.\. ok$' "$LOG") passed"
echo "desk e2e: $(echo $BUGS | wc -w | tr -d ' ') bugs, $passed passed, $bad failed"
printf '%s' "$rows"
# What the rows don't show still fails the run: a desk_e2e test named after no bug that failed, or cargo itself failing.
other="$(LC_ALL=C sed -n 's/^test \(.*desk_e2e::.*\) \.\.\. FAILED$/\1/p' "$LOG" | LC_ALL=C grep -vE "desk_e2e::bug_($(tr ' ' '|' <<<"$BUGS"))_" | sed 's/.*desk_e2e::/desk_e2e::/' | paste -sd ' ' -)"
if [ -n "$other" ]; then
  echo "desk e2e: failed: other desk e2e tests failed: $other"
  exit 1
fi
if [ "$TESTS_STATUS" != 0 ] && [ "$bad" = 0 ]; then
  echo "desk e2e: failed: cargo test exited $TESTS_STATUS although every bug passed (see above)"
  exit 1
fi
[ "$bad" = 0 ]
