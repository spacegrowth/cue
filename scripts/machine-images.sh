# The Docker side of Cue's tests on Linux machines (sourced by scripts/test-machines.sh and scripts/test-desk-e2e.sh):
# Docker as it's set up here, and the test machine image of each platform (tests/machines/). Needs ROOT set.

# Docker as it's set up here, without a credential helper that may not be installed. The caller removes
# $DOCKER_CONFIG when it ends.
docker_here() {
  DOCKER_HOST="$(docker context inspect --format '{{.Endpoints.docker.Host}}')" || return 1
  DOCKER_CONFIG="$(mktemp -d)" || return 1
  export DOCKER_HOST DOCKER_CONFIG
  echo '{}' >"$DOCKER_CONFIG/config.json"
}

# The desk e2e test containers (label cue.desk-e2e=<pid of the test process that started them>) whose process is gone,
# removed. A process still running keeps its own, so a run going beside this one is never hit.
remove_orphan_containers() {
  local id pid
  docker ps -a --filter label=cue.desk-e2e --format '{{.ID}} {{.Label "cue.desk-e2e"}}' 2>/dev/null | while read -r id pid; do
    [ -n "$id" ] || continue
    case "$pid" in ''|*[!0-9]*) ;; *) ! kill -0 "$pid" 2>/dev/null || continue ;; esac
    docker rm -f "$id" >/dev/null 2>&1 || true
  done
}

# Each platform's machine image (`$1`: "linux/arm64 linux/amd64"), made by running tests/machines/setup.sh in a plain
# Ubuntu container of that platform and saving the result (not a Dockerfile: Docker's classic builder can't build for
# another platform here). Made again only when setup.sh or start.sh change (their checksum is the image's label).
machine_images() {
  local setup p arch tag
  setup="$(cat "$ROOT/tests/machines/setup.sh" "$ROOT/tests/machines/start.sh" | shasum -a 256 | cut -c1-16)"
  for p in $1; do
    arch="${p#linux/}"
    tag="cue-test-machine:$arch"
    [ "$(docker image inspect --format '{{index .Config.Labels "cue.setup"}}' "$tag" 2>/dev/null)" = "$setup" ] && continue
    echo "  making $tag (a minute or two; longer for a platform that's emulated)"
    docker rm -f "cue-test-setup-$arch" >/dev/null 2>&1 || true
    docker run --platform "$p" --name "cue-test-setup-$arch" -v "$ROOT/tests/machines:/setup:ro" ubuntu:24.04 sh /setup/setup.sh || return 1
    docker commit --change 'CMD ["/start.sh"]' --change "LABEL cue.setup=$setup" "cue-test-setup-$arch" "$tag" >/dev/null || return 1
    docker rm "cue-test-setup-$arch" >/dev/null
  done
}
