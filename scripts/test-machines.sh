#!/bin/bash
# Hosted sessions on Linux machines, for real: Cue's tests (src-tauri/src/hosted/machine_tests.rs) against Docker
# containers running sshd (tests/machines/), reached with real ssh. cue-host is built for Linux first and put on each
# container by Cue itself, as it would put it on your machines. The stand-in agent is the tests' fake Claude.
#
#   scripts/test-machines.sh              on this Mac's own architecture (arm64 on Apple silicon)
#   scripts/test-machines.sh --both       and on x86_64 (emulated: slower)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PLATFORMS="linux/$(uname -m | sed 's/x86_64/amd64/; s/aarch64/arm64/')"
[ "${1:-}" = "--both" ] && PLATFORMS="linux/arm64 linux/amd64"

"$ROOT/scripts/build-host.sh"

# Docker, and each platform's machine image (scripts/machine-images.sh).
# shellcheck disable=SC1091
. "$ROOT/scripts/machine-images.sh"
docker_here
trap 'rm -rf "$DOCKER_CONFIG"' EXIT
machine_images "$PLATFORMS"

cd "$ROOT/src-tauri"
# One test at a time: they share the ssh stand-in (testing::FakeSsh), and each starts its own container.
env -u CUE_HOSTED CUE_TEST_MACHINES="$PLATFORMS" cargo test --lib hosted::machine_tests -- --ignored --test-threads=1 "${@:2}"
