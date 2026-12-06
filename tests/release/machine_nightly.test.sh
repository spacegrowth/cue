#!/bin/bash
# scripts/machine-nightly.sh against a stand-in rig (no machine, nothing real run): a run's line in the history, and
# the search for the commit that broke a bug, by halving the commits since the last pass.
#   tests/release/machine_nightly.test.sh
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-machine-nightly-test.XXXX")"
trap 'rm -rf "$WORK"' EXIT
export CUE_MACHINE_NIGHTLY_DIR="$WORK/out"
FAILED=0
fail() { echo "FAIL $1"; printf '%s\n' "${OUT:-}" | sed 's/^/    /'; FAILED=1; }
has() { grep -qF -- "$1" <<<"$OUT" || fail "doesn't say: $1"; }

# A repo whose stand-in rig fails bug #1240 once the file "broken" is there, and says how often it ran.
REPO="$WORK/repo"
mkdir -p "$REPO/scripts"
cp "$ROOT/scripts/machine-nightly.sh" "$REPO/scripts/"
cat >"$REPO/scripts/test-desk-e2e.sh" <<'STUB'
#!/bin/bash
echo "ran" >>"$CUE_MACHINE_NIGHTLY_DIR/../rig-runs"
[ "$1 $2" = "--machine test-machine" ] || { echo "desk e2e: not run: wrong machine $*"; exit 3; }
if [ -e "$(dirname "$0")/../broken" ]; then
  printf 'desk e2e: 2 bugs, 1 passed, 1 failed\n  #1238  PASS  desk_e2e::a\n  #1240  FAIL  desk_e2e::b\n'
  exit 1
fi
printf 'desk e2e: 2 bugs, 2 passed, 0 failed\n  #1238  PASS  desk_e2e::a\n  #1240  PASS  desk_e2e::b\n'
STUB
chmod +x "$REPO/scripts/"*.sh
git() { command git -C "$REPO" -c user.email=t@t -c user.name=t "$@"; }
git init -q
git add -A
git commit -qm "the rig"
git checkout -q --detach
commit() { echo "$1" >"$REPO/$1"; git add -A; git commit -qm "$1"; }
night() { OUT="$(cd "$REPO" && scripts/machine-nightly.sh "$@" 2>&1)"; STATUS=$?; }

night run test-machine
[ "$STATUS" = 0 ] || fail "a passing night exits 0"
has "other machine: PASS"
[ "$(cut -f3 "$WORK/out/history.log")" = PASS ] || fail "the history holds the pass"

for c in one two three four five; do commit "$c"; done
commit broken
for c in six seven; do commit "$c"; done
night run test-machine
[ "$STATUS" = 1 ] || fail "a failing night exits 1"
has "#1240  FAIL"
tail -1 "$WORK/out/history.log" | grep -qF "failed: #1240" || fail "the history line names the failed bug"
: >"$WORK/rig-runs"
head="$(git rev-parse HEAD)"
night search test-machine 3600
has "culprit: $(git log -1 --format='%h' HEAD~2) broken"
[ "$(git rev-parse HEAD)" = "$head" ] || fail "the search puts the checkout back"
[ "$(wc -l <"$WORK/rig-runs")" -le 3 ] || fail "8 commits are searched in 3 runs at most"

# No time left: the commits it is still among, and nothing run.
: >"$WORK/rig-runs"
night search test-machine 0
has "culprit not found in time; it is one of these 8 commits"
[ ! -s "$WORK/rig-runs" ] || fail "no run with no time"

# A night it couldn't run isn't searched from.
OUT="$(cd "$REPO" && scripts/machine-nightly.sh run other-machine 2>&1)"
[ $? = 3 ] || fail "a night the rig couldn't run exits 3"
night search test-machine 3600
has "no failed run at this commit to search from"

[ "$FAILED" = 0 ] && echo "machine_nightly: ok"
exit "$FAILED"
