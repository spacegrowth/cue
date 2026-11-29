#!/bin/bash
# Loops as you use them, against the real `claude` CLI (loops.mjs): opt-in, never part of the default test run, since
# it spends real tokens (each scenario is capped: CUE_REAL_CAP dollars, default 3). Run from anywhere:
#   tests/real/run.sh [scenario numbers or words…]
# It builds Cue's debug app with the e2e feature (its own target folder, never the app you use), then runs each
# scenario in a private Cue of its own (own CUE_HOME and HOME) on fresh git repos under $TMPDIR.
set -euo pipefail
# This folder in a Cue checkout (tests/real): the checkout is two up.
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
[ -f "$ROOT/src-tauri/Cargo.toml" ] || { echo "run it from a Cue checkout's tests/real"; exit 1; }
command -v claude >/dev/null || { echo "the claude CLI isn't on PATH"; exit 1; }
(cd "$ROOT/src-tauri" && cargo build -q --features e2e --target-dir target/e2e)
[ -d "$ROOT/tests/e2e/node_modules" ] || (cd "$ROOT/tests/e2e" && npm ci --no-audit --no-fund --silent)
export CUE_ROOT="$ROOT" CUE_E2E_BIN="$ROOT/src-tauri/target/e2e/debug/cue"
exec node "$(cd "$(dirname "$0")" && pwd -P)/loops.mjs" "$@"
