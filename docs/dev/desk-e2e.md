# Desk end to end (#1247)

The Desk's bugs #1238–#1246, #1258 and #1270, each proved fixed or not by one test that runs the real thing: a Cue hub, sessions on a
Linux machine reached with real ssh, real git, real branches. The tests are ignored Rust tests in
`src-tauri/src/testing/tests/desk_e2e/`, one per bug, named `desk_e2e::bug_<n>_<words>`.

## What it proves

- **#1238** another project's Desk hears nothing of Cue's own Desk: no item, note or word reaches its lead, its Desk
  summary, or its holder on the machine.
- **#1239** a session started with Permissions "Ask" on the machine follows that machine's own default mode (real
  Claude Code there reports "auto", "plan" for Plan, "default" when the machine sets none).
- **#1240** an item routed to a named session stays with it, even when this Mac's folders are full and the machine
  has room: nothing starts on the machine, nobody is told it moved.
- **#1241** an item moved mid-turn from the machine to a session here stops its old holder and tells it, so two
  sessions never work one item.
- **#1242** an item `after:` a check-only item (a plan, no code) starts once that one waits for your check, also when
  it was already waiting when the item was filed; an item after one with code still waits for Looks right.
- **#1243** a route to a session whose only item waits for your check starts within a minute, not after the 20-minute
  fallback.
- **#1244** the lead can drop, route to a new session, or close (with a commit) an item whose holder stopped without
  DONE; each stopped holder is told.
- **#1245** a one-commit item on a Desk branch lands as one commit on top of it, with no clash or flag for a file it
  never touched.
- **#1246** a machine's first Desk session gets the commands this Mac's project settings allow (no ask), or Cue shows a
  note listing what's missing; a secret in this Mac's settings never reaches the machine.
- **#1258** a new Desk starts calm (no questions, the lead's two-sentence summary of how it runs); a change that
  stays on this Mac applies at once with Undo; one that sends work to GitHub or a deploy waits for your yes.
  Known open (Dec 2026): its later steps fail on a Cue bug still being fixed (a lead on another machine: its reply to
  your second message never reaches Cue while a Yes/No card is open). Its table line says "known open bug"; it is
  still a FAIL, never counted as passing. `KNOWN_OPEN` in the script lists such checks; take the line out once it lands.
- **#1270** an item routed to another repository on the machine is checked by its own Desk's Ask me before, not that
  repository's: a delete its Desk doesn't ask about runs, a push to main still waits.

## The one command

    scripts/test-desk-e2e.sh                     # or: tests/run.sh desk-e2e

It checks Docker, builds cue-host for Linux (`scripts/build-host.sh`) and the test machine image (from
`tests/machines/`, shared with `scripts/test-machines.sh` through `scripts/machine-images.sh`), runs the tests one at
a time on a container of this Mac's architecture, and ends with one line per bug:

    desk e2e: 11 bugs, 5 passed, 6 failed
      #1238  PASS  desk_e2e::bug_1238_…
      #1239  FAIL  desk_e2e::bug_1239_…
      #1240  FAIL  no check

"no check" means no test names that bug. A bug passes only when every line of its tests ends in `ok`: one cut off
partway (killed, hung, crashed) fails. Exit 0 when every bug passed, 1 when any failed or something else did (then the
last line is `desk e2e: failed: <why>`: cue-host or the image didn't build, `cargo test` failed, another `desk_e2e`
test failed; in the full run that is the step's `note`), 3 when it can't run here
(nothing ran; the last line says why): Docker isn't usable, or a full run is going on this Mac (the two at once once
ran the Mac out of processes; the full run's own step is let through with `CUE_FULL_RUN_STEP=desk-e2e`).

It cleans up after itself, however it ends: the tests run in a process group of their own, and whatever they left
running (a `tail`, a `cat`, an `ssh`) is ended with that group. Each test container carries the label
`cue.desk-e2e=<pid of the test process>`; those whose process is gone are removed, so a run going beside it keeps its
own. `tests/release/desk_e2e.test.sh` checks all of this against stand-ins for `docker` and `cargo`.

## What it needs

Docker, through colima, sharing your home folder and `/var/folders` (where `mktemp -d` puts folders on a Mac; without
it the containers see those folders empty):

    colima start --mount <your home folder>:w --mount /var/folders:w

The script checks both before building anything and says this command when either is missing.

## In the full run: advisory

`scripts/full-run.sh` runs it as its last step, `desk e2e`. It never makes the run fail: a failed full run holds every
install, and most of these bugs are still open. Its step in the result file has `advisory: true`, `failed` (each
failing bug as `#<n> <test's name, or no check>`) and `note`. It is not in the run's `failed` or `tail`, and is never
searched for a culprit. Without Docker the step is skipped: `note` says `skipped: Docker not running` (or why else).
Stopped at the step limit, it still has its leftover containers removed when the step ends.
Cue's `result_file()` shows the same fields for the step.

## In a release: a gate

`scripts/release.sh` runs `tests/run.sh desk-e2e` as the `desk e2e` gate, after the e2e tests and before the soak.
Any bug that fails, or no Docker, stops the release. `--skip-gates "<why>"` skips it with the others.

## Against a real machine

    scripts/test-desk-e2e.sh --machine <ssh alias>

points the tests at that ssh machine (`CUE_DESK_E2E_MACHINE`) instead of a container; Docker isn't needed. Run it
against an Ubuntu VM only with its owner's go: it starts sessions and makes branches on that machine. Never against a
machine's real projects: the tests make their own throwaway ones. Everything they run there gets a scratch home folder
of its own (`/tmp/cue-e2e-h-<pid>`), so the account's real home (its Claude Code settings, `~/.cue`, a cue-host and
sessions already running) is never read or changed; at the end the cue-host started from that folder is stopped by its
own pid file and the folder removed.
