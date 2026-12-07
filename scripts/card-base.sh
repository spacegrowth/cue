#!/bin/bash
# The commit a card compares this checkout with (tests/run.sh card): where HEAD left main. Of the mains there may be
# here (the main Cue sent this Desk, refs/cue/landed/main; the local main; its remote's), the one whose merge-base
# with HEAD is nearest HEAD (#1490). A Desk copy starts from refs/cue/landed/main while the local main can be days
# behind it: compared with that, a branch that changed one file listed every file main changed since, and its card
# ran the full suites. A copy on another machine may have no local main at all (#1427).
#
#   scripts/card-base.sh [<checkout folder>]     prints that commit; exit 2 when there's no main to compare with
#   tests/release/card_base.test.sh              (tests/run.sh card runs it for this file)
set -uo pipefail
dir="${1:-.}"
best="" fewest=""
for m in refs/cue/landed/main refs/heads/main refs/remotes/origin/main; do
  b="$(git -C "$dir" merge-base HEAD "$m" 2>/dev/null)" || continue
  n="$(git -C "$dir" rev-list --count "$b..HEAD" 2>/dev/null)" || continue
  if [ -z "$best" ] || [ "$n" -lt "$fewest" ]; then best="$b"; fewest="$n"; fi
done
[ -n "$best" ] || exit 2
echo "$best"
