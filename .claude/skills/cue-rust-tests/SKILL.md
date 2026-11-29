---
name: cue-rust-tests
description: How to build Cue and run its Rust tests safely - which command for which test, the private test Cue, the headless World tests, the add-on build check, and the commands that hurt the Mac or the real app. Use before running cargo test, tests/run.sh unit, or building the app.
---

# Cue Rust tests and builds

Rust lives in `src-tauri/` (`src/` the app, `src/testing/` the headless World and its tests, `xtask/`).

## Which command
- Your change only: `tests/run.sh card --list` (what it would run), then `tests/run.sh card`. It picks tests from
  `tests/card-tests.map` by the files you changed. In a Desk copy (`.claude/worktrees/desk-<n>`) the full run is refused:
  it runs after landing.
- Named tests: `cd src-tauri && cargo test --lib -- <module::path_or_words>` (several filters allowed).
- World tests (a real hub driven headless, one at a time): files in `src/testing/tests/<name>.rs`, run as
  `cargo test --lib -- <name>::`.
- Everything: `tests/run.sh unit` (Rust, then the socket protocol tests against a private silent Cue in its own `CUE_HOME`,
  then the release gates against stand-ins). The protocol tests only ever through this script.
- Compile only: `cargo build` (or `cargo check`) in `src-tauri`. On a Desk whose Tests setting is None, Cue stops test
  commands; a build still runs.

## The add-on
Some code is built only with `--features ext` (a private add-on, git-ignored at `src-tauri/ext`). Before removing or
renaming a public function: `grep -rn <name> src-tauri/ext` and `cargo build --features ext`. Never name the add-on's
contents in this repo; call it "the add-on".

## Don't
- Don't set `CUE_QUIET=1` for `cargo test`: one test checks what it switches off.
- Don't run `target/debug/deps/cue-*` by hand: the newest can be the app itself, and it starts on the real data folder.
  For the lib test program use `cargo test --lib --no-run --message-format=json` and read its "executable".
- Don't remove the `.cargo/config.toml` runner (`scripts/test-runner.sh`): it runs test programs from a private copy, so a
  build during a run can't make macOS refuse processes and freeze the Mac. Full runs queue behind each other there.
- Don't `pkill -f <pattern>`; stop only an exact PID.
- Don't run many cargo builds in parallel copies; several sessions share the Mac.

## Known noise
- `shell::tests::a_line_runs_in_the_folder…` can fail when the login shell prints session lines on stderr: environmental.
- A compile error in a file you didn't touch is likely another session mid-edit in the shared checkout: `git diff <file>`,
  leave it, retry in a minute.
- Regenerate the `world-*` UI scenarios with
  `cargo test --no-default-features write_ui_scenarios -- --ignored` (see `tests/ui/scenarios/README.md`).
- Why some runs are slow and what each file costs: `docs/dev/test-speed.md`. Real-app journeys: `docs/dev/e2e.md`.
