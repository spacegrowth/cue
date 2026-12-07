#!/bin/bash
# scripts/card-base.sh, what a card compares a checkout with (#1490): where HEAD left the nearest of the mains there.
# A throwaway repository; nothing of Cue's runs.
#   tests/release/card_base.test.sh      (tests/run.sh card runs it for scripts/card-base.sh)
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-card-base-test.XXXX")"
WORK="$(cd "$WORK" && pwd -P)"
trap 'rm -rf "$WORK"' EXIT
FAILED=0
fail() { echo "FAIL $CASE: $1"; FAILED=1; }
ok() { echo "ok   $CASE"; }
R="$WORK/repo"
g() { git -C "$R" -c user.email=t@t -c user.name=t "$@"; }
commit() { echo "$1" >"$R/$1"; g add "$1"; g commit -qm "$1"; g rev-parse HEAD; }
base() { "$ROOT/scripts/card-base.sh" "$R"; }
changed() { g diff --no-renames --name-only "$(base)" | tr '\n' ' '; }

git init -q -b main "$R"
OLD="$(commit a)"

CASE="no main here at all: exit 2"
g switch -q -c other
g branch -q -D main
base >/dev/null; [ $? = 2 ] || fail "exit $?, not 2"
ok

CASE="a Desk copy whose local main is behind the main Cue sent it compares with that one"
g branch -q main "$OLD"
for f in b c d e; do commit "$f" >/dev/null; done
LANDED="$(g rev-parse HEAD)"
g update-ref refs/cue/landed/main "$LANDED"
g switch -q -c desk/1 "$LANDED"
commit mine >/dev/null
[ "$(base)" = "$LANDED" ] || fail "compared with $(base), not refs/cue/landed/main ($LANDED)"
[ "$(changed)" = "mine " ] || fail "listed $(changed), not only the branch's own file"
ok

CASE="a local main newer than the main Cue sent: the local one"
g switch -q main
g merge -q --ff-only desk/1
LOCAL="$(g rev-parse HEAD)"
g switch -q -c desk/2
commit later >/dev/null
[ "$(base)" = "$LOCAL" ] || fail "compared with $(base), not the local main ($LOCAL)"
[ "$(changed)" = "later " ] || fail "listed $(changed)"
ok

CASE="a copy on another machine with only its remote's main"
g update-ref -d refs/cue/landed/main
g update-ref refs/remotes/origin/main "$LOCAL"
g branch -q -D main
[ "$(base)" = "$LOCAL" ] || fail "compared with $(base), not origin/main ($LOCAL)"
ok

exit "$FAILED"
