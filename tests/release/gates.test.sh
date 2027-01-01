#!/bin/bash
# scripts/release.sh's gates and checks, against stand-ins: a throwaway repo holding a copy of the release
# scripts, a tests/run.sh that passes or fails as a case says, and stand-ins on PATH for everything that builds,
# signs, notarizes or reaches GitHub (STUBBED below), which only record what they were asked. Nothing is built,
# nothing reaches GitHub or Apple, no keychain is read, nothing touches your Cue.
#   tests/release/gates.test.sh      (tests/run.sh unit runs it)
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/cue-release-test.XXXX")"
trap 'rm -rf "$WORK"' EXIT
FAILED=0       # any case failed
CASE_FAILED=0  # this case failed
CASE=""

# ---- the stand-ins ----------------------------------------------------------------------------------------
# Every command the script could reach that signs, notarizes, builds or talks to GitHub has a stand-in here, first
# on PATH, so no case can reach the real one. Each appends its arguments to $CALLS; what it answers is set per
# case through STUB_* variables. HOME is a folder of the test's own, holding a stand-in update key.
STUBBED="cargo gh swift swiftc security xcrun npm npx rustup codesign hdiutil spctl ditto lipo dwarfdump strings tar"

make_stubs() {
  mkdir -p "$WORK/bin" "$WORK/home/.tauri"
  echo "not a key" >"$WORK/home/.tauri/cue.key"
  cat >"$WORK/bin/stub" <<'STUB'
#!/bin/bash
name="$(basename "$0")"
echo "$name $*" >>"$CALLS"
now="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
case "$name $1 $2" in
  "cargo "*)
    case "$*" in
      *"xtask -- inventory"*) [ -n "${STUB_INVENTORY:-}" ] && printf '%s\n' "$STUB_INVENTORY" >../docs/dev/inventory.md; exit 0 ;;
      *"xtask -- check"*) [ -z "${STUB_XTASK_FAILS:-}" ] ;;
    esac ;;
  "gh api repos/"*)
    old='{"tag_name":"v0.1.80","published_at":"2026-01-02T03:04:05Z","assets":[{"name":"latest.json","created_at":"2026-01-02T03:04:05Z"}]}'
    if [ -n "${STUB_SHIPPED_TODAY:-}" ]; then echo "[{\"tag_name\":\"$STUB_SHIPPED_TODAY\",\"published_at\":\"$now\",\"assets\":[]},$old]"
    elif [ -n "${STUB_PROMOTED_TODAY:-}" ]; then echo "[{\"tag_name\":\"$STUB_PROMOTED_TODAY\",\"published_at\":\"2026-01-01T00:00:00Z\",\"assets\":[{\"name\":\"latest.json\",\"created_at\":\"$now\"}]},$old]"
    else echo "[$old]"; fi ;;
  "gh release view")
    case "$*" in
      *isPrerelease*) echo true ;;
      *"--json body"*) echo "Notes." ;;
      "release view v"*)
        [ -n "${STUB_VIEW_ERROR:-}" ] && { echo "$STUB_VIEW_ERROR" >&2; exit 1; }
        case " ${STUB_RELEASED:-} " in *" $3 "*) echo "{\"tagName\":\"$3\"}" ;; *) echo "release not found" >&2; exit 1 ;; esac ;;
      *) echo "${STUB_STABLE_TAG:-v0.1.86}" ;;
    esac ;;
  "gh release download")
    dir="$(printf '%s\n' "$@" | sed -n '/^--dir$/{n;p;}')"
    case "$*" in
      *update.json*) printf '{"version":"%s","notes":"n","pub_date":"%s","platforms":{}}' "${STUB_BETA_VERSION:-0.2.0}" "${STUB_BETA_PUBLISHED:-$now}" >"$dir/update.json" ;;
      *latest-beta.json*)
        [ -z "${STUB_DOWNLOAD_ERROR:-}" ] || { echo "$STUB_DOWNLOAD_ERROR" >&2; exit 1; }
        [ -n "${STUB_BETA_FILE_VERSION:-}" ] || { echo "no assets match the file pattern" >&2; exit 1; }
        printf '{"version":"%s","notes":"n","pub_date":"%s","platforms":{}}' "$STUB_BETA_FILE_VERSION" "$now" >"$dir/latest-beta.json" ;;
    esac ;;
  "security find-identity "*) echo '  1) ABC "Developer ID Application: Test (TEAM)"' ;;
  "security "*) echo "a password" ;;
  "xcrun notarytool history") [ -z "${STUB_NO_NOTARY:-}" ] ;;
  "npx "*)
    # Where the build ran, and whether the checkout's add-on reached it.
    echo "built-in $(pwd -P) ext=$([ -e src-tauri/ext ] && echo yes || echo no)" >>"$CALLS"
    [ -z "${STUB_BUILD_FAILS:-}" ] || { echo "error: the build failed"; exit 1; } ;;
  "strings "*) [ -z "${STUB_STRINGS:-}" ] || printf '%s\n' "$STUB_STRINGS" ;;
esac
STUB
  chmod +x "$WORK/bin/stub"
  local name
  for name in $STUBBED; do ln -s stub "$WORK/bin/$name"; done
}

# A repo with the release scripts as they are now, the inventory committed, and a tests/run.sh whose suites pass
# unless $STUB_FAILS names one (soak included).
make_repo() {
  local repo="$WORK/repo"
  rm -rf "$repo"; mkdir -p "$repo/scripts" "$repo/tests" "$repo/docs/dev" "$repo/src-tauri"
  cp -R "$ROOT/scripts/release.sh" "$ROOT/scripts/release" "$ROOT/scripts/check-private-words.sh" "$repo/scripts/"
  echo "inventory" >"$repo/docs/dev/inventory.md"
  echo "lock graph" >"$repo/docs/dev/lock-graph.dot"
  printf '# a lock file\n\n[[package]]\nname = "cue"\nversion = "0.1.86"\n' >"$repo/src-tauri/Cargo.lock"
  echo '{ "version": "0.1.86" }' >"$repo/package.json"
  echo '{ "version": "0.1.86" }' >"$repo/src-tauri/tauri.conf.json"
  printf '[package]\nname = "cue"\nversion = "0.1.86"\n' >"$repo/src-tauri/Cargo.toml"
  printf 'dist/\nsrc-tauri/ext\nnode_modules\n' >"$repo/.gitignore"
  cat >"$repo/tests/run.sh" <<'STUB'
#!/bin/bash
echo "tests/run.sh $*" >>"$CALLS"
[ "$1" != "${STUB_FAILS:-}" ] || { echo "1 failed"; exit 1; }
echo "$1: ok"
STUB
  chmod +x "$repo/tests/run.sh"
  # cue-host's build (scripts/build-host.sh, a cargo build): a stand-in like everything else that builds.
  cat >"$repo/scripts/build-host.sh" <<'STUB'
#!/bin/bash
echo "build-host.sh $*" >>"$CALLS"
STUB
  chmod +x "$repo/scripts/build-host.sh"
  # The long day (scripts/test-long-day.sh), as tests/run.sh's suites: it passes unless $STUB_FAILS is "long-day".
  cat >"$repo/scripts/test-long-day.sh" <<'STUB'
#!/bin/bash
echo "test-long-day.sh $*" >>"$CALLS"
[ "${STUB_FAILS:-}" != long-day ] || { echo "1 day(s) broke a rule"; exit 1; }
STUB
  chmod +x "$repo/scripts/test-long-day.sh"
  # Its private words, outside the repo by its GitHub name; the remote is only a name here, never reached.
  mkdir -p "$WORK/home/.cue/private-words/pat-example"
  printf '# names\nRobin Sample\n' >"$WORK/home/.cue/private-words/pat-example/widget.txt"
  (cd "$repo" && git init -q && git remote add origin https://github.com/pat-example/widget.git && git add -A && git -c user.email=t@t -c user.name=t commit -qm init)
  echo "$repo"
}

# ---- running a case ---------------------------------------------------------------------------------------
# A case starts from a fresh repo and no stand-in answers; `release` runs the script there, keeping its output.
start() {
  CASE="$1"; CASE_FAILED=0
  unset STUB_FAILS STUB_INVENTORY STUB_XTASK_FAILS STUB_SHIPPED_TODAY STUB_BETA_VERSION STUB_BETA_PUBLISHED \
    STUB_NO_NOTARY STUB_BUILD_FAILS STUB_DOWNLOAD_ERROR STUB_BETA_FILE_VERSION STUB_STABLE_TAG \
    STUB_PROMOTED_TODAY STUB_RELEASED STUB_VIEW_ERROR STUB_STRINGS
  REPO="$(make_repo)"
  export CALLS="$WORK/calls"; : >"$CALLS"
  # Last night's run on another machine (scripts/machine-nightly.sh): passed, at this commit, an hour ago.
  NIGHTLY="$WORK/home/Library/Logs/Cue/other-machine"
  rm -rf "$NIGHTLY"; mkdir -p "$NIGHTLY"
  nightly PASS "$(git -C "$REPO" rev-parse HEAD)" 3600
}

# A line of the nightly machine run's history: verdict, commit, and how many seconds ago.
nightly() {
  printf '%s\t%s\t%s\t%s\t%s\n' "$(($(date +%s) - $3))" "a date" "$1" "$2" "11 bugs" >>"$NIGHTLY/history.log"
}

release() {
  OUT="$(cd "$REPO" && HOME="$WORK/home" PATH="$WORK/bin:$PATH" scripts/release.sh "$@" 2>&1)"
  STATUS=$?
}

fail() { printf 'FAIL %s: %s\n%s\n' "$CASE" "$1" "$OUT" | sed '3,$s/^/    /'; FAILED=1; CASE_FAILED=1; }
refused() { [ "$STATUS" != 0 ] || fail "should have been refused"; }
passed() { [ "$STATUS" = 0 ] || fail "should have passed"; }
says() { grep -qF -- "$1" <<<"$OUT" || fail "doesn't say: $1"; }
called() { grep -qF -- "$1" "$CALLS" || fail "never ran: $1"; }
not_called() { if grep -qF -- "$1" "$CALLS"; then fail "ran: $1"; fi; }
done_case() { if [ "$CASE_FAILED" = 0 ]; then printf 'ok   %s\n' "$CASE"; fi; }

make_stubs

start "a dry run with every gate green stops before building"
release 0.2.0 "Notes." --beta --dry-run
passed; says "dry run: Cue 0.2.0 (beta) would be built now"; says "gates passed: clean tree, private words, xtask check, inventory current, swift helpers, node packages, unit tests, ui tests, e2e tests, desk e2e, other machine (last night), long day 15 min, soak 10 min"
called "npm ci --no-audit --no-fund"; called "tests/run.sh unit"; called "tests/run.sh ui"; called "tests/run.sh e2e"; called "tests/run.sh desk-e2e"; called "tests/run.sh soak 10"; called "swift build -c release"
not_called "security"; not_called "gh release create"
[ -z "$(cd "$REPO" && git status --porcelain)" ] || fail "the dry run changed the tree (a version bumped?)"
done_case

start "a node_modules linked to another checkout's is used as it is, never reinstalled through the link"
mkdir -p "$WORK/borrowed/playwright"; echo '{}' >"$WORK/borrowed/playwright/package.json"
ln -s "$WORK/borrowed" "$REPO/node_modules"
release 0.2.0 "Notes." --beta --dry-run
passed; says "passed  node packages"; not_called "npm ci"
[ -e "$WORK/borrowed/playwright/package.json" ] || fail "the linked folder's packages were removed"
done_case

start "a node_modules linked to a folder without Playwright stops the release, nothing reinstalled there"
rm -rf "$WORK/borrowed"; mkdir -p "$WORK/borrowed"
ln -s "$WORK/borrowed" "$REPO/node_modules"
release 0.2.0 "Notes." --beta --dry-run
refused; says "the node packages gate failed: not releasing"; not_called "npm ci"
done_case

start "a failing suite stops the release at that gate"
export STUB_FAILS=ui
release 0.2.0 "Notes." --publish --dry-run
refused; says "the ui tests gate failed: not releasing"; not_called "tests/run.sh e2e"
done_case

start "a Desk bug failing end to end stops the release (no Docker stops it too, unlike in the full run)"
export STUB_FAILS=desk-e2e
release 0.2.0 "Notes." --beta --dry-run
refused; says "FAILED  desk e2e"; says "the desk e2e gate failed: not releasing"; not_called "tests/run.sh soak"
done_case

start "the release reads last night's run on another machine: a failure there stops it"
nightly FAIL "$(git -C "$REPO" rev-parse HEAD)" 600
release 0.2.0 "Notes." --beta --dry-run
refused; says "FAILED  other machine (last night)"; not_called "tests/run.sh soak"
done_case

start "a night the machine run couldn't run is passed over for the one before"
nightly "NOT RUN" "$(git -C "$REPO" rev-parse HEAD)" 600
release 0.2.0 "Notes." --beta --dry-run
passed
done_case

start "no machine run on record, or one over 36 hours old, stops the release"
rm "$NIGHTLY/history.log"
release 0.2.0 "Notes." --beta --dry-run
refused; says "the other machine (last night) gate failed"
nightly PASS "$(git -C "$REPO" rev-parse HEAD)" $((37 * 3600))
release 0.2.0 "Notes." --beta --dry-run
refused; says "the other machine (last night) gate failed"
done_case

start "a long day that breaks a rule stops the release"
export STUB_FAILS=long-day
release 0.2.0 "Notes." --beta --dry-run
refused; called "test-long-day.sh 15"; says "the long day 15 min gate failed: not releasing"; not_called "tests/run.sh soak"
done_case

start "--skip-machine skips only the machine gate, runs every other one, and records why"
rm "$NIGHTLY/history.log"
release 0.2.0 "Notes." --beta --dry-run --skip-machine "no machine to run it on"
passed; says "skipped other machine (last night): no machine to run it on"; says "passed  soak 10 min"
says "gate skipped: other machine (last night), no machine to run it on"
release 0.2.0 "Notes." --beta --dry-run --skip-machine
refused; says "--skip-machine needs a reason"
done_case

start "a dirty tree is refused before anything runs"
echo "edit" >>"$REPO/docs/dev/inventory.md"
release 0.2.0 "Notes." --dry-run
refused; says "the clean tree gate failed"; not_called "tests/run.sh"
done_case

start "an untracked file counts as dirty"
echo "new" >"$REPO/scratch.txt"
release 0.2.0 "Notes." --dry-run
refused; says "the clean tree gate failed"
done_case

start "a stale inventory is refused"
export STUB_INVENTORY="regenerated, different"
release 0.2.0 "Notes." --dry-run
refused; says "the inventory current gate failed"; not_called "tests/run.sh"
done_case

start "a failing xtask check is refused"
export STUB_XTASK_FAILS=1
release 0.2.0 "Notes." --dry-run
refused; says "the xtask check gate failed"
done_case

start "a second release the same day is refused"
export STUB_SHIPPED_TODAY=v0.1.99
release 0.2.0 "Notes." --publish --dry-run
refused; says "already released today (v0.1.99)"; not_called "tests/run.sh"
done_case

start "a second beta the same day is refused too"
export STUB_SHIPPED_TODAY=v0.1.99
release 0.2.0 "Notes." --beta --dry-run
refused; says "one ship a day"
done_case

start "a hotfix may be the second release of the day, and says why in its record"
export STUB_SHIPPED_TODAY=v0.1.99
release 0.2.0 "Notes." --publish --dry-run --hotfix "the update card crashes on launch"
passed; says "a second release today (after v0.1.99): hotfix, the update card crashes on launch"
says "hotfix: the update card crashes on launch"
done_case

start "a build that isn't published isn't a ship"
export STUB_SHIPPED_TODAY=v0.1.99
release 0.2.0 "Notes." --dry-run
passed; not_called "gh api"
done_case

start "a private word in the code or in an unpushed commit stops the release, even with the gates skipped"
release 0.2.0 "Notes." --beta --dry-run
passed; says "passed  private words"
(cd "$REPO" && echo "asked by robin sample" >notes.txt && git add notes.txt && git -c user.email=t@t -c user.name=t commit -qm "notes")
: >"$CALLS"
release 0.2.0 "Notes." --beta --dry-run --skip-gates "in a hurry"
refused; says "the private words gate failed"; says "notes.txt:1:asked by robin sample"; not_called "tests/run.sh"
(cd "$REPO" && git rm -q notes.txt && git -c user.email=t@t -c user.name=t commit -qm "take it out")
release 0.2.0 "Notes." --beta --dry-run --skip-gates "in a hurry"
refused; says "in commit"; says "+asked by robin sample"
(cd "$REPO" && git update-ref refs/remotes/origin/main HEAD)
release 0.2.0 "Notes." --beta --dry-run --skip-gates "in a hurry"
passed
(cd "$REPO" && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m "what Robin Sample asked")
release 0.2.0 "Notes." --beta --dry-run --skip-gates "in a hurry"
refused; says "'s message:"; says "what Robin Sample asked"
done_case

start "a private word in the release's notes stops it"
release 0.2.0 "Thanks to robin sample." --beta --dry-run --skip-gates "in a hurry"
refused; says "in the text given:"; says "Thanks to robin sample."
done_case

start "no list of private words, or an empty one, stops the release and says so"
LIST="$WORK/home/.cue/private-words/pat-example/widget.txt"
rm "$LIST"
release 0.2.0 "Notes." --beta --dry-run --skip-gates "in a hurry"
refused; says "the private words gate failed"; says "there is no list of private words at $LIST"
: >"$LIST"
release 0.2.0 "Notes." --beta --dry-run
refused; says "the list of private words at $LIST is empty"; not_called "tests/run.sh"
printf '# names\n\n   \n' >"$LIST"
release 0.2.0 "Notes." --beta --dry-run
refused; says "the list of private words at $LIST is empty"
done_case

start "with no GitHub remote there's no knowing which list: refused, unless one is named"
git -C "$REPO" remote remove origin
release 0.2.0 "Notes." --beta --dry-run
refused; says "origin isn't a GitHub repo"
printf 'zorblax\n' >"$WORK/named-list"
export PRIVATE_WORDS="$WORK/named-list"
release 0.2.0 "Notes." --beta --dry-run
passed; says "passed  private words"
release 0.2.0 "Zorblax notes." --beta --dry-run
refused; says "in the text given:"
unset PRIVATE_WORDS
done_case

start "skipping the gates runs none and records why"
release 0.2.0 "Notes." --beta --dry-run --skip-gates "Apple's notary is down; tried the suites by hand"
passed; not_called "tests/run.sh"; not_called "cargo"; says "passed  clean tree"
says "gates: SKIPPED (all but the clean tree and private words), Apple's notary is down; tried the suites by hand"
echo "edit" >>"$REPO/package.json"
release 0.2.0 "Notes." --beta --dry-run --skip-gates "in a hurry"
refused; says "the clean tree gate failed"
done_case

start "a reason is required"
release 0.2.0 "Notes." --dry-run --skip-gates
refused; says "--skip-gates needs a reason"
release 0.2.0 "Notes." --publish --hotfix --dry-run
refused; says "--hotfix needs a reason"
done_case

start "--publish and --beta together are refused"
release 0.2.0 "Notes." --publish --beta --dry-run
refused; says "not both"
done_case

start "promoting a beta under a day old is refused"
release --promote 0.2.0 --dry-run
refused; says "has been on beta 0 h: give it a day"
done_case

start "promoting a day-old beta copies its own update file, nothing rebuilt"
export STUB_BETA_PUBLISHED=2026-01-01T00:00:00Z
release --promote 0.2.0 --dry-run
passed; says "dry run: v0.2.0"; says "would become stable, the same build"
called "gh release download v0.2.0 --repo spacegrowth/cue --pattern update.json"; not_called "gh release upload"; not_called "cargo"
done_case

start "a beta file GitHub fails to give is an error, never read as no beta"
export STUB_BETA_PUBLISHED=2026-01-01T00:00:00Z STUB_DOWNLOAD_ERROR="HTTP 502: Bad Gateway"
release --promote 0.2.0 --dry-run
refused; says "couldn't read the beta file on GitHub: HTTP 502: Bad Gateway"
done_case

start "a promote whose update file is another version's is refused"
export STUB_BETA_PUBLISHED=2026-01-01T00:00:00Z STUB_BETA_VERSION=0.1.9
release --promote 0.2.0 --dry-run
refused; says "offers another version"
done_case

start "a promote is the day's one ship"
export STUB_SHIPPED_TODAY=v0.1.99 STUB_BETA_PUBLISHED=2026-01-01T00:00:00Z
release --promote 0.2.0 --dry-run
refused; says "already released today (v0.1.99)"
release --promote 0.2.0 --dry-run --hotfix "the stable build loses drafts"
passed; says "hotfix, the stable build loses drafts"
done_case

start "a promote today counts as today's ship"
export STUB_PROMOTED_TODAY=v0.1.99
release 0.2.0 "Notes." --beta --dry-run
refused; says "already released today (v0.1.99)"
done_case

start "a build that fails leaves the checkout as it was, so trying again starts clean"
export STUB_BUILD_FAILS=1
release 0.2.0 "Notes."
refused; says "error: the build failed"
[ -z "$(cd "$REPO" && git status --porcelain)" ] || fail "the failed build left the tree changed"
grep -q '"0.1.86"' "$REPO/package.json" || fail "package.json has the bumped version"
[ "$(cd "$REPO" && git worktree list | wc -l | tr -d ' ')" = 1 ] || fail "the release's copy was left behind"
: >"$CALLS"
release 0.2.0 "Notes."
refused; says "error: the build failed"; called "npx tauri build"
grep -qF "commit: $(cd "$REPO" && git rev-parse HEAD), plus the version set to 0.2.0" "$REPO/dist/v0.2.0/release-record.txt" || fail "the record doesn't say the build is the commit plus the bump"
done_case

start "the build is a fresh copy of the commit: npm ci, --locked, no add-on, the version bumped there"
mkdir -p "$WORK/addon"; ln -s "$WORK/addon" "$REPO/src-tauri/ext"
export STUB_BUILD_FAILS=1 STUB_NO_NOTARY=1
release 0.2.0 "Notes."
refused; says "building in a fresh copy of $(cd "$REPO" && git rev-parse HEAD)"
called "npm ci"; called "build-host.sh --check --locked --sign"; called "-- --locked"
grep -q "^built-in .* ext=no$" "$CALLS" || fail "the checkout's add-on reached the build"
if grep -q "^built-in $(cd "$REPO" && pwd -P) " "$CALLS"; then fail "built in the checkout itself"; fi
grep -q '"0.1.86"' "$REPO/package.json" || fail "the checkout's version was changed"
done_case

start "an app built with an add-on is never released"
export STUB_NO_NOTARY=1 STUB_STRINGS="<cue-addon-commit=0123456789abcdef>"
release 0.2.0 "Notes."
refused; says "was built with an add-on (<cue-addon-commit=0123456789abcdef>)"
export STUB_STRINGS="no stamp here"
release 0.2.1 "Notes."
refused; says "can't find the add-on stamp"
# An empty stamp passes this check, and the run goes on to the next (the stand-in lipo names no chip type).
export STUB_STRINGS="<cue-addon-commit=>"
release 0.2.2 "Notes."
refused; says "not a universal build"
done_case

start "a stable or beta release must come after the stable one"
export STUB_STABLE_TAG=v0.2.0
release 0.2.0 "Notes." --publish --dry-run
refused; says "0.2.0 isn't newer than the stable release (v0.2.0)"; not_called "tests/run.sh"
release 0.1.99 "Notes." --beta --dry-run
refused; says "0.1.99 isn't newer than the stable release (v0.2.0)"
release 0.10.0 "Notes." --beta --dry-run
passed
done_case

start "a promote never takes stable back"
export STUB_STABLE_TAG=v0.3.0 STUB_BETA_PUBLISHED=2026-01-01T00:00:00Z
release --promote 0.2.0 --dry-run
refused; says "0.2.0 isn't newer than the stable release (v0.3.0)"; not_called "gh release upload"
done_case

start "a version already released is never built again, and its dist folder is kept"
mkdir -p "$REPO/dist/v0.2.0"; echo "symbols" >"$REPO/dist/v0.2.0/Cue.dSYM.zip"
export STUB_RELEASED=v0.2.0
release 0.2.0 "Notes."
refused; says "v0.2.0 is already released on GitHub"; not_called "tests/run.sh"; not_called "security"
[ -f "$REPO/dist/v0.2.0/Cue.dSYM.zip" ] || fail "the shipped version's dSYM was removed"
done_case

start "a version already tagged here is never built again"
(cd "$REPO" && git tag v0.2.0)
release 0.2.0 "Notes." --dry-run
refused; says "v0.2.0 is already tagged"
done_case

start "not knowing whether a version is out stops the run"
export STUB_VIEW_ERROR="HTTP 401: Bad credentials"
release 0.2.0 "Notes." --dry-run
refused; says "couldn't ask GitHub whether v0.2.0 is out: HTTP 401: Bad credentials"
done_case

start "a real build reaches signing and the build only through the stand-ins"
export STUB_BUILD_FAILS=1 STUB_NO_NOTARY=1
release 0.2.0 "Notes."
refused; says "error: the build failed"
called "security find-identity -v -p codesigning"; called "xcrun notarytool history"; called "npx tauri build"
# The profile is read from the login keychain's file, by name: one in the default store can't be read while the
# screen is locked, and a release left running stopped on it.
called "xcrun notarytool history --keychain-profile cue-notary --keychain $WORK/home/Library/Keychains/login.keychain-db"
says "store-credentials cue-notary --apple-id <you@example.com> --team-id <TEAM> --keychain $WORK/home/Library/Keychains/login.keychain-db"
not_called "gh release create"
done_case

start "a published release is tagged at the commit it was built from, not at whatever main is then"
# The publish steps alone, with the stand-ins: no case builds far enough to reach them.
mkdir -p "$WORK/pub/dist" "$WORK/pub/work"
OUT="$(cd "$REPO" && HOME="$WORK/home" PATH="$WORK/bin:$PATH" ROOT="$REPO" DIST="$WORK/pub/dist" WORK="$WORK/pub/work" \
  DMG="$WORK/pub/dist/Cue.dmg" VERSION=0.2.0 NOTES="Notes." SKIP_GATES="" SKIP_MACHINE="" HOTFIX="" \
  RELEASE_COMMIT=0123456789abcdef0123456789abcdef01234567 bash -c '
  . scripts/release/common.sh; . scripts/release/preflight.sh; . scripts/release/record.sh; . scripts/release/publish.sh
  printf "{\"version\":\"0.2.0\",\"notes\":\"n\",\"pub_date\":\"2026-01-01T00:00:00Z\",\"platforms\":{}}" >"$DIST/update.json"
  publish_stable && publish_beta' 2>&1)"
STATUS=$?
passed
[ "$(grep -c "^gh release create v0.2.0 --repo spacegrowth/cue --target 0123456789abcdef0123456789abcdef01234567 " "$CALLS")" = 2 ] \
  || fail "a stable and a beta release aren't both tagged at the release commit"
# The website (it serves the latest stable dmg) redeploys from main, once, for the stable one only.
[ "$(grep -c "^gh workflow run pages.yml --repo spacegrowth/cue --ref main$" "$CALLS")" = 1 ] \
  || fail "the stable release didn't start the website deploy on main exactly once"
done_case

if [ "$FAILED" = 0 ]; then echo "release gates: all cases passed"; else echo "release gates: FAILED"; exit 1; fi
