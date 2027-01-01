# Releasing Cue

`scripts/release.sh` builds, signs, notarizes and (when asked) publishes a release. It refuses to build
until every gate below passes. The script's parts are in `scripts/release/` (`preflight.sh`, `gates.sh`,
`build.sh`, `publish.sh`, `record.sh`, `channel.py`), and their tests are `tests/release/gates.test.sh`,
which `tests/run.sh unit` runs.

The usual way: a beta first, then a promote a day later.

```sh
scripts/release.sh 0.1.90 "What changed, for the update card." --beta --dry-run   # the gates only
scripts/release.sh 0.1.90 "What changed, for the update card." --beta             # build, publish to beta
# … use it for a day (Settings → General → Get beta builds) …
scripts/release.sh --promote 0.1.90                                                 # everyone gets it
```

`scripts/release-next.sh [--beta] [--dry-run] [--hotfix "<why>"] [--skip-gates "<why>"]` does the same with
the next patch version, notes from `.release-notes`, and commits and pushes the version bump. A dry run
commits nothing.

## Gates

Run in this order. The first one that fails stops the release, and its log is in
`dist/v<version>/gates/` (or `dist/dry-run-v<version>/gates/` for a dry run).

1. **clean tree:** `git status --porcelain` is empty, untracked files included. The record names the commit,
   so the build must be that commit.
2. **private words:** `scripts/check-private-words.sh` finds none of this repo's private words (names, hosts, private
   projects) in the code at HEAD (vendored libraries and lock files aside), in the release's notes, nor in the message
   or added lines of any commit not yet on `origin/main`, since a word taken out later is still in the pushed history.
   The words are one per line in `~/.cue/private-words/<owner>/<name>.txt`, outside the repo, so a fresh clone uses the
   same ones. **A missing or empty list stops the release.** It runs even with `--skip-gates`, and works as a pre-push
   hook too. Cue checks each item for the same words as it lands: its title and the lines it adds.
3. **xtask check:** `cargo run -p xtask -- check` (lints, function and file sizes, lock order).
4. **inventory current:** `cargo run -p xtask -- inventory`, then `git diff --exit-code` on
   `docs/dev/inventory.md` and `docs/dev/lock-graph.dot`. A stale one is left regenerated in the tree to commit.
5. **swift helpers:** cue-listen (`swiftc`), and cue-speak and cue-voice (`swift build`), each built into a new
   scratch folder, so a half-purged build cache can't hide a broken build.
6. **node packages, then unit, ui, e2e tests:** `npm ci` first, since a fresh clone has no `node_modules` and the
   window's check needs Playwright from it (a `node_modules` that is a link, as in a Desk copy, is used as it is:
   `npm ci` through it would empty the folder it points at; with no Playwright there the gate fails); then `tests/run.sh unit`, `ui`, `e2e`, one gate each.
7. **desk e2e:** `tests/run.sh desk-e2e`, the Desk's bugs on a Linux machine in Docker (docs/dev/desk-e2e.md): any bug
   that fails, or no Docker, stops the release.
8. **other machine (last night):** the Desk's end-to-end rig on a real Linux machine isn't run at release time.
   The nightly report loop runs it every night against that night's main (`scripts/loop-checks.sh nightly --machine
   <ssh alias>`, `scripts/machine-nightly.sh`), and this gate reads its latest result in
   `~/Library/Logs/Cue/other-machine/history.log`: it must be a pass, at most 36 hours old, at a commit the release
   holds. A night it couldn't run is passed over. A failure there is already an item on the Desk, naming the commit
   that broke it: fix that, or wait for a night that passes. Don't run the rig on the machine by hand for a release.
   With no machine to run it on, `--skip-machine "<why>"` skips this gate alone (every other gate still runs); the
   reason goes in the record and, as "Not checked on another machine: …", in the notes on GitHub.
9. **long day 15 min:** `scripts/test-long-day.sh 15`, full days of made-up Desk work with new seeds, and the rules that
   must always hold (docs/dev/long-day.md). One that breaks a rule stops the release, its seed and shortest steps in the
   gate's log: file it, or, when it's a fault already on the Desk, list it by its item (`long_day/known.rs`).
10. **soak 10 min:** `tests/run.sh soak 10` (docs/dev/soak.md).

Before the gates and before anything in `dist/` is removed, every build (dry or not, published or not)
checks that its version isn't tagged here or released on GitHub: a released version's `dist/v<version>` holds
the dSYM for its hang reports, so it's never built over. Then a run that ships (`--publish`, `--beta`, `--promote`) checks that its version comes after
the latest stable release (stable never goes back, and a beta older than stable would never be offered) and
the one-ship rule (below). A real run (not a dry run) also
checks the signing key, the update key and notarytool before the gates, so a missing key doesn't wait
out a soak.

The notarytool profile is read from the login keychain's file (`--keychain`, `NOTARY_KEYCHAIN` names another), so
save it there: `xcrun notarytool store-credentials cue-notary --apple-id … --team-id … --keychain
~/Library/Keychains/login.keychain-db`. A profile saved without `--keychain` goes to the store macOS locks with
the screen: it works while you're at the Mac and reads as "No Keychain password item found" once the screen
locks, which looks like the profile was deleted. It wasn't; the system log says so (`log show --predicate
'process == "secd"'` around the failure: "Access to item attempted while keychain is locked").

`--skip-gates "<why>"` runs only the clean-tree gate. The reason is required and recorded.

The build is the commit plus the version written into `package.json`, `tauri.conf.json`, `Cargo.toml` and
`Cargo.lock`, made in a fresh copy of that commit (a git worktree in a scratch folder, removed after): `npm ci`,
empty `src-tauri/host-builds` and `src-tauri/binaries` (cue-host and the Swift helpers built there), its own
target folder, every cargo build `--locked`, and no add-on link. Nothing git ignores in your checkout (an add-on,
builds, `node_modules`) goes into a release. The run stops if HEAD moves during the gates. The app is then
checked (`check_app`): no add-on code, no home folder path, no debug-only code, and the add-on commit stamped in
it (`<cue-addon-commit=…>`, set by build.rs only with the `ext` feature) empty.

`release.sh` never commits: once the build is done it copies the version files back into your checkout, and
`release-next.sh` commits the bump only once the release is published. A run that stops after that (a failed
upload) puts those files back as committed, so the next try passes the clean-tree gate. The clean tree is checked first, so this
never touches your own edits. A run that fails after GitHub already has the release is refused next time
(the version is out): finish it by hand with `gh`, or release the next version.

## Dry run

`--dry-run` runs the one-ship check (when publishing) and every gate, writes the record, prints it, and
stops. Nothing is built, the version isn't bumped, nothing goes to GitHub, and no keychain item is read.
An example (the timings left out):

```
  gates (logs in …/dist/dry-run-v0.1.90/gates)
  passed  clean tree (… s)
  passed  xtask check (… s)
  passed  inventory current (… s)
  passed  swift helpers (… s)
  passed  unit tests (… s)
  passed  ui tests (… s)
  passed  e2e tests (… s)
  passed  desk e2e (… s)
  passed  other machine (last night) (0 s)
  passed  long day 15 min (… s)
  passed  soak 10 min (… s)
  dry run: Cue 0.1.90 (beta) would be built now; nothing built, nothing published
    Cue 0.1.90 (beta), 2026-11-08 09:12 PST
    commit: …
    gates passed: clean tree, xtask check, inventory current, swift helpers, node packages, unit tests, ui tests, e2e tests, desk e2e, other machine (last night), long day 15 min, soak 10 min
    …
```

`--promote <version> --dry-run` makes every check a promote makes and changes nothing on GitHub.

Run by a session, a dry run isn't held by Ask me before (it's no release), and neither is `git push --dry-run`. A
real release asks once: your yes to its first step (the push, or the script) stands for its push, its publish and
any run again, for as long as that session holds the release item (docs/allow-prompts-2026-12-02.md).

## One ship a day

A run that ships (`--publish`, `--beta`, `--promote`) reads the releases on GitHub (`gh api …/releases`) and
refuses when a `v*` release already shipped today (your Mac's date): published today, stable or beta, or
promoted today. A promote's date is when its `latest.json` was uploaded, which only a stable publish or a
promote does. A build that isn't published isn't a ship. `--hotfix "<why>"` allows the second one; the
reason is recorded. A promote also waits a day on beta, sooner only with `--hotfix`.

## What gets recorded

`dist/v<version>/release-record.txt`: the version and channel, the date, the commit (plus the version bump), the gates passed and
where their logs are (or `gates: SKIPPED (all but the clean tree and private words), <why>`), `hotfix: <why>` when given, Cargo.lock's sha256 and
`rustc --version`. The release's notes on GitHub end with "Released without its gates: <why>" or
"Hotfix: <why>" when either applies, so they stay visible after `dist/` is gone. A promote with `--hotfix`
adds "Promoted after N h on beta, a hotfix: <why>" to the release's notes.

## Beta and stable channels

Cue's updater asks one file: stable reads `releases/latest/download/latest.json` (the endpoint in
`src-tauri/tauri.conf.json`); with Settings → General → **Get beta builds** on (`updates.beta`, off by
default), it reads `latest-beta.json` beside it (`src-tauri/src/ipc/updates.rs`). Both files live on the
latest stable release, and each is a copy of some release's own `update.json` (its signed `Cue.app.tar.gz`
and that file's URL).

- `--publish`: a stable release with the dmg, the update, `update.json`, `latest.json`, and
  `latest-beta.json` (this release, unless a newer beta is out).
- `--beta`: a GitHub prerelease with the dmg, the update and `update.json` (GitHub's latest stays the stable
  one), and `latest-beta.json` on the latest stable release replaced to point at it.
- `--promote <version>`: refuses unless that version is a prerelease whose `update.json` offers it and is a
  day old (or `--hotfix`). Uploads its `update.json` as `latest.json` (and `latest-beta.json`, unless a newer
  beta is out) to that release, then makes it GitHub's latest. Same signed build, nothing rebuilt.

`latest-beta.json` is never older than `latest.json`, so beta users get every stable release too.

## The website

The site (`site/`, `.github/workflows/pages.yml`) serves the latest stable `Cue.dmg`. A stable publish and a promote
start its deploy with `gh workflow run pages.yml --ref main`: the github-pages environment deploys only from main,
and a run started by the release event itself is on the tag and refused. If it didn't start, run that by hand.

## Symbols (dSYMs)

Each build keeps `dist/v<version>/Cue.dSYM.zip` (both chips' symbols joined, checked to have the app's UUIDs)
and `dSYM-uuids.txt`. They aren't published. Keep them: they are what resolves a hang report from that
build (`atos -o Cue.dSYM/Contents/Resources/DWARF/cue -arch arm64 -l <load address> <addresses>`).

## Manual checks

The suites can't reach the real microphone, speaker or Notification Center. On the build about to ship
(the beta, before promoting), go through `docs/dev/manual-checks.md`: talk and hear the answer, dictate into a
text box, and a notification that comes and goes.

## Testing the script itself

`tests/release/gates.test.sh` runs `scripts/release.sh` in a throwaway git repo with stand-ins for the
suites, `cargo`, `swift`, `swiftc` and `gh`: every gate green, a failing suite, a dirty tree, an untracked
file, a stale inventory, a failing xtask check, no soak harness, a second stable or beta release the same
day, a hotfix, a build that isn't published, skipped gates, missing reasons, and promotes (too soon, a day
old, the wrong version). It never builds or publishes anything. Never test the script by running a real
release.
