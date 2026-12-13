#!/bin/bash
# The Rust tests on GitHub (.github/workflows/tests.yml), from src-tauri. A test that fails is run once more on its
# own: one that passes then counts as flaky (named in the run's summary) rather than failing the run, so a test that
# fails now and then doesn't throw out a whole group in the merge queue. One that fails twice fails the run.
set -uo pipefail
cd "$(dirname "$0")/../src-tauri" || exit 1
log="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/cue-rust-tests.log"
summary="${GITHUB_STEP_SUMMARY:-/dev/null}"

cargo test --workspace --no-fail-fast 2>&1 | tee "$log"
first=${PIPESTATUS[0]}
[ "$first" = 0 ] && exit 0

names() { sed -nE 's/^test ([A-Za-z0-9_:]+) \.\.\. FAILED$/\1/p' "$1" | sort -u; }
failed=$(names "$log")
if [ -z "$failed" ]; then
  echo "The tests didn't run to a result (exit $first): a build error, or a test program that crashed." | tee -a "$summary"
  exit "$first"
fi
echo "Failed once, running again on their own:"
echo "$failed"
# shellcheck disable=SC2086
if cargo test --workspace --no-fail-fast -- --exact $failed 2>&1 | tee "$log.again"; then
  { echo "### Flaky: failed once, passed on a second run"; echo "$failed" | sed 's/^/- /'; } | tee -a "$summary"
  exit 0
fi
{ echo "### Failed twice"; names "$log.again" | sed 's/^/- /'; } | tee -a "$summary"
exit 1
