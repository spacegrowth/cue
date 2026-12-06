#!/bin/bash
# scripts/rust-tests.sh (#1421): the tests dealt out to programs side by side, each once, run with the settings cargo
# gave the program, the ones named or skipped honoured, and a failure in any program failing the run.
# A throwaway copy of the script with a stand-in cargo and test program; no test of Cue's runs.
#   tests/release/rust_tests.test.sh      (tests/run.sh card runs it for scripts/rust-tests.sh)
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-rust-tests-test.XXXX")"
WORK="$(cd "$WORK" && pwd -P)"
trap 'rm -rf "$WORK"' EXIT

T="$WORK/tree"
mkdir -p "$T/scripts" "$T/src-tauri" "$WORK/bin" "$WORK/ran"
cp "$ROOT/scripts/rust-tests.sh" "$T/scripts/"
# cargo's runner: here it only writes down what it's asked to, as the real one does, and runs the program.
cat >"$T/scripts/test-runner.sh" <<'EOF'
#!/bin/bash
bin="$1"; shift
if [ -n "${CUE_TEST_ENV_TO:-}" ]; then
  { export -p | grep -v '^declare -x CUE_TEST_ENV_TO='; printf 'lib=%q\n' "$bin"; } >"$CUE_TEST_ENV_TO"
  unset CUE_TEST_ENV_TO
fi
exec "$bin" "$@"
EOF
# The test program: lists t00…t13 (and says so as libtest does), or runs the ones named after --exact, writing
# which program ran each and the setting cargo gave it; "t07" fails when FAIL_ONE is set.
cat >"$WORK/bin/cue_lib-0000" <<'EOF'
#!/bin/bash
if [ "$1" = --list ]; then for i in $(seq -w 0 13); do echo "t$i: test"; done; echo; echo "14 tests, 0 benchmarks"; exit 0; fi
[ "$1" = --exact ] || { echo "not --exact: $*"; exit 3; }
shift
status=0
for n in "$@"; do
  echo "$$ ${STAND_IN_CARGO_SET:-unset} $PWD" >>"$RAN/$n"
  if [ "$n" = t07 ] && [ -n "${FAIL_ONE:-}" ]; then echo "test $n ... FAILED"; status=101; else echo "test $n ... ok"; fi
done
exit $status
EOF
# cargo: runs the program through the runner with a setting of its own, as cargo test does.
cat >"$WORK/bin/cargo" <<EOF
#!/bin/bash
cd "$T/src-tauri"
STAND_IN_CARGO_SET=yes exec "$T/scripts/test-runner.sh" "$WORK/bin/cue_lib-0000" --list
EOF
chmod +x "$T/scripts/"*.sh "$WORK/bin/"*
git -C "$T" init -q

FAILED=0
OUT=""
fail() { printf 'FAIL %s\n    %s\n' "$1" "$OUT"; FAILED=1; }
run() { rm -f "$WORK/ran/"*; OUT="$(cd "$T" && PATH="$WORK/bin:$PATH" RAN="$WORK/ran" CUE_RUST_SHARDS=4 "$@" 2>&1)"; }

run scripts/rust-tests.sh
[ $? = 0 ] || fail "every test: exit not 0"
[ "$(ls "$WORK/ran" | wc -l | tr -d ' ')" = 14 ] || fail "every test: not all 14 ran"
[ "$(cat "$WORK/ran/"* | wc -l | tr -d ' ')" = 14 ] || fail "every test: one ran twice"
[ "$(cat "$WORK/ran/"* | cut -d' ' -f1 | sort -u | wc -l | tr -d ' ')" = 4 ] || fail "every test: not in 4 programs"
grep -qv " yes $T/src-tauri\$" "$WORK/ran/"* && fail "every test: a program ran without cargo's settings or outside src-tauri"
grep -qF "14 tests in 4 programs side by side" <<<"$OUT" || fail "every test: it didn't say how it dealt them"

printf 't03\nt04\n' >"$WORK/skip"
run scripts/rust-tests.sh --skip-file "$WORK/skip" t02 t03 t99
[ $? = 0 ] || fail "named: exit not 0"
[ "$(ls "$WORK/ran" | tr '\n' ' ')" = "t02 " ] || fail "named: ran $(ls "$WORK/ran" | tr '\n' ' ')instead of only t02"

run env FAIL_ONE=1 scripts/rust-tests.sh
[ $? = 1 ] || fail "one failing: exit not 1"
grep -qF "test t07 ... FAILED" <<<"$OUT" || fail "one failing: not said"
[ "$(ls "$WORK/ran" | wc -l | tr -d ' ')" = 14 ] || fail "one failing: the rest didn't all run"

run scripts/rust-tests.sh --skip-file "$WORK/skip" t03
[ $? = 0 ] && grep -qF "no test to run" <<<"$OUT" || fail "nothing left: should say so and pass"

if [ "$FAILED" = 0 ]; then echo "rust tests side by side: all cases passed"; else echo "rust tests side by side: FAILED"; exit 1; fi
