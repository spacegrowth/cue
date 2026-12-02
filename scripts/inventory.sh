#!/bin/bash
# Regenerate docs/dev/inventory.md and docs/dev/lock-graph.dot for the commit you're about to make: from HEAD plus
# the files you name (as they are in the folder), in a clean copy, never from the folder's other uncommitted files.
# The folder is shared by many sessions; running xtask in it lists their unfinished code too, and that stale list
# then fails the inventory test on main (#1281). Writes the two files into the folder: commit them with yours.
#
#   scripts/inventory.sh <your files…>    HEAD plus your files (a named file that's gone counts as removed)
#   scripts/inventory.sh                  HEAD alone (main's list is stale and nothing of yours is in it)
#
# Cue's own landings do this by themselves; this is for a commit you make by hand.
set -euo pipefail
top="$(git rev-parse --show-toplevel)"
cd "$top"
dir="$(mktemp -d "${TMPDIR:-/tmp}/cue-inventory.XXXXXX")"
trap 'rm -rf "$dir"' EXIT
git archive HEAD | tar -x -C "$dir"
for f in "$@"; do
  f="${f#./}"
  if [ -e "$f" ]; then
    mkdir -p "$dir/$(dirname "$f")"
    cp -p "$f" "$dir/$f"
  else
    rm -f "$dir/$f"
  fi
done
# Built in the main checkout's build folder: xtask is small, and a fresh folder would build it from scratch each time.
CARGO_TARGET_DIR="$top/src-tauri/target" cargo run -q --manifest-path "$dir/src-tauri/Cargo.toml" -p xtask -- inventory --repo "$dir"
cp "$dir/docs/dev/inventory.md" "$dir/docs/dev/lock-graph.dot" docs/dev/
echo "docs/dev/inventory.md and docs/dev/lock-graph.dot are HEAD's$([ $# -gt 0 ] && echo " plus the $# file(s) named"): commit them with yours"
