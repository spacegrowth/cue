#!/bin/bash
# scripts/test-runner.sh's one full test run at a time: a run waiting for another's end takes its turn once that one
# ends, and uses next to no processor while it waits (lockf waiting on the turn's descriptor used to spin a whole core).
# And each run's own temporary folder (#1997): gone with the run, a killed run's cleared once nothing uses it, one in use
# never. A throwaway repository and a stand-in test program; no test of Cue's runs.
#   tests/release/test_runner_lock.test.sh      (tests/run.sh unit runs it)
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-test-runner-test.XXXX")"
WORK="$(cd "$WORK" && pwd -P)"
HOLDER=""
STARTED=()
trap '[ -z "$HOLDER" ] || kill "$HOLDER" 2>/dev/null; for p in ${STARTED[@]+"${STARTED[@]}"}; do kill -9 "$p" 2>/dev/null; done; chmod -R u+rwX "$WORK"; rm -rf "$WORK"' EXIT
command -v lockf >/dev/null 2>&1 || { echo "test runner lock: no lockf here, nothing to test"; exit 0; }

git -C "$WORK" init -q repo
mkdir -p "$WORK/repo/target/debug/deps"
# The stand-in test program, named as the full suite's is: it says it ran, and where its temporary folder and its own
# copy are, and leaves files there. Told to (STAND_IN_STAYS), it starts a program that outlives it, or waits itself.
cat >"$WORK/repo/target/debug/deps/cue_lib-0000" <<'EOF'
#!/bin/bash
echo ran
echo "tmp $TMPDIR"
echo "copy $0"
mkdir "$TMPDIR/left" && touch "$TMPDIR/left/file" && chmod 500 "$TMPDIR/left"
case "${STAND_IN_STAYS:-}" in
  child) sleep 60 >/dev/null 2>&1 & echo $! >"$SAYS.child" ;;
esac
if [ -n "${SAYS:-}" ]; then
  echo $$ >"$SAYS.pid"; echo "$TMPDIR" >"$SAYS.part"; mv "$SAYS.part" "$SAYS"
  until [ -e "$SAYS.go" ]; do sleep 0.1; done
  [ -e "$TMPDIR/left/file" ] || echo "its files went under it"
fi
exit "${STAND_IN_EXIT:-0}"
EOF
chmod +x "$WORK/repo/target/debug/deps/cue_lib-0000"
LOCK="$(git -C "$WORK/repo" rev-parse --path-format=absolute --git-common-dir)/cue-full-test-run.lock"

# Another full run holds the turn for 4 seconds.
( exec 9>>"$LOCK"; lockf -s -t 0 9 || exit 1; touch "$WORK/held"; sleep 4 ) &
HOLDER=$!
for _ in $(seq 1 50); do [ -e "$WORK/held" ] && break; sleep 0.1; done

TIMEFORMAT='%U %S %R'
{ time OUT="$(cd "$WORK/repo" && CUE_TEST_LOCK_POLL=1 "$ROOT/scripts/test-runner.sh" "$WORK/repo/target/debug/deps/cue_lib-0000" 2>&1)"; } 2>"$WORK/cpu"
STATUS=$?
read -r U S R <"$WORK/cpu"
FAILED=0
fail() { printf 'FAIL %s\n    %s\n' "$1" "$OUT"; FAILED=1; }
[ "$STATUS" = 0 ] || fail "exit $STATUS"
grep -qx "ran" <<<"$OUT" || fail "the test program never ran"
grep -qF "waiting for its end" <<<"$OUT" || fail "it didn't wait for the other run"
awk -v u="$U" -v s="$S" -v r="$R" 'BEGIN { exit !(r >= 2.5 && u + s < 0.5) }' || fail "waiting $R s took $U s user + $S s system of the processor"
wait "$HOLDER"; HOLDER=""

# --- each run's own temporary folder (#1997) ---
mkdir "$WORK/tmp"
RUNS="$WORK/tmp/cue-t"
RUN=(env TMPDIR="$WORK/tmp/" "$ROOT/scripts/test-runner.sh" "$WORK/repo/target/debug/deps/cue_lib-0000" one_test)
one() { (cd "$WORK/repo" && "${RUN[@]}" 2>&1); }
# A run told to wait, in the background as $BG: $1 is the name of the file it says its folder in.
going() {
  # exec: $BG is the runner itself, not a shell around it.
  (cd "$WORK/repo" && SAYS="$WORK/$1" STAND_IN_STAYS="${2:-}" exec "${RUN[@]}") >"$WORK/$1.out" 2>&1 & BG=$!
  STARTED+=("$BG")
  for _ in $(seq 1 100); do [ -e "$WORK/$1" ] && break; sleep 0.1; done
  AT="$(cat "$WORK/$1")"; PROGRAM="$(cat "$WORK/$1.pid")"; STARTED+=("$PROGRAM")
  [ -d "$AT" ] || fail "$1: no folder"
}
gone() {
  local at; at="$(sed -n 's/^tmp //p' <<<"$OUT")"
  case "$at" in "$RUNS"/??????) ;; *) fail "$1: its temporary folder isn't its own: $at" ;; esac
  [ ! -e "$at" ] || fail "$1: its temporary folder stayed: $at"
  [ ! -e "$(sed -n 's/^copy //p' <<<"$OUT")" ] || fail "$1: the copy of the program stayed"
  grep -qxF "copy $WORK/repo/target/debug/deps/cue_lib-0000" <<<"$OUT" && fail "$1: it ran from target/"
}
OUT="$(one)" || fail "a passing run: exit $?"
gone "a passing run"
OUT="$(STAND_IN_EXIT=7 one)"; STATUS=$?
[ "$STATUS" = 7 ] || fail "a failed run: exit $STATUS, not its 7"
gone "a failed run"
[ -z "$(ls -A "$RUNS")" ] || fail "something stayed in $RUNS: $(ls -A "$RUNS")"

# Two at once: each its own folder, and one starting and ending leaves the other's alone, however old it looks.
going first; FIRST="$AT"; FIRST_RUN="$BG"
touch -t 202001010000 "$FIRST" "$FIRST/.in-use"
OUT="$(one)" || fail "a run beside another: exit $?"
gone "a run beside another"
[ -e "$FIRST/left/file" ] || fail "a run cleared the folder of one still going"

# Killed outright, its program still going: kept. Once that ends too, the next run clears it, at any age.
kill -9 "$FIRST_RUN"; wait "$FIRST_RUN" 2>/dev/null
OUT="$(one)"
[ -e "$FIRST/left/file" ] || fail "a killed run's folder went while its program still used it"
touch "$WORK/first.go"
for _ in $(seq 1 100); do kill -0 "$(cat "$WORK/first.pid")" 2>/dev/null || break; sleep 0.1; done
OUT="$(one)"
[ ! -e "$FIRST" ] || fail "a killed run's folder stayed with nothing using it"

# Run and program both killed, a program a test started still going: kept until that ends.
going second child; SECOND="$AT"; CHILD="$(cat "$WORK/second.child")"; STARTED+=("$CHILD")
kill -9 "$BG" "$PROGRAM"; wait "$BG" 2>/dev/null
OUT="$(one)"
[ -e "$SECOND/left/file" ] || fail "a killed run's folder went while a program it started still used it"
kill -9 "$CHILD"; sleep 0.3
OUT="$(one)"
[ ! -e "$SECOND" ] || fail "a killed run's folder stayed after the last program it started ended"

# Asked to stop (kill): its program isn't left without its folder, and the folder goes when it ends.
going third
kill "$BG"; sleep 0.3
[ -e "$AT/left/file" ] || fail "a stopped run's folder went under its program"
touch "$WORK/third.go"; wait "$BG" 2>/dev/null
[ ! -e "$AT" ] || fail "a stopped run's folder stayed"

# A folder there that no run said it uses is left as it is.
mkdir "$RUNS/abcdef"; touch "$RUNS/abcdef/file"
OUT="$(one)"
[ -e "$RUNS/abcdef/file" ] || fail "it cleared a folder that isn't a run's"
if [ "$FAILED" = 0 ]; then echo "test runner lock: all cases passed"; else echo "test runner lock: FAILED"; exit 1; fi
