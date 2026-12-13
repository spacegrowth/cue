# Can Cue's Rust tests run on Ubuntu? (#1418)

Checked 2026-12-06 against main at 8327a6737ad, on an Ubuntu 24.04 VM (x86_64, 4 CPUs, 15 GB, other services
running on it), the same machine the Desk end-to-end rig ran on in #1387. Everything ran in one scratch folder
(`/tmp/cue-1418`: Rust, the code, a stand-in home folder), so the account's own home was never touched. The Mac
numbers are the same three steps in a Desk copy on an Apple silicon Mac (14 cores) with other sessions working.

## Answer

**Not as main stands today.** Cue's test program doesn't compile on Linux (119 errors from 5 causes, plus one
build-time file check). With those 6 fixed in a scratch copy, it builds, and the tests mostly pass. Of the
Desk tests, 244 of 246 pass. Of the World tests, 1586 of 1599 pass. Every one of the 15 failures has a known
cause: 14 are tests that assume a Mac, and 1 is a real bug in how Cue talks to Ubuntu machines. After the 6 build
fixes and the 5 test fixes below, items could run there.

| | Ubuntu VM | Mac |
|---|---|---|
| Build the test program, cold | about 5 min (315 s over three partial runs) | 280 s |
| Desk tests (`desk::`) | 24 s, 244 pass / 2 fail | 51 s, 246 pass |
| World tests (`testing::tests::`) | 578 s, 1586 pass / 13 fail | 832 s, 1599 pass |

The World tests were faster on the VM: they mostly wait (timers, child processes), and the Mac was busy with
other sessions. Neither machine was idle, so read these as "about the same", not as a benchmark.

## What stops the build (fix in the repo before anything else)

1. **The database library is Mac-only.** `rusqlite` sits under `[target.'cfg(target_os = "macos")'.dependencies]`
   in `src-tauri/Cargo.toml`. That causes 105 of the 119 errors (every `db/` file). Fix: move it to `[dependencies]`.
2. **Open at login** (`config/login.rs`) uses Apple's ServiceManagement framework, with no fallback. Fix: build
   the module only on macOS. Elsewhere, a stub says it's off (`enabled()` false, `set` errs, `first_run` does
   nothing).
3. **Memory reading** (`locking/stats.rs` `resident_bytes`) uses macOS's `proc_pidinfo`. Fix: on Linux, read
   `/proc/self/statm`.
4. **Process check** (`server/mod.rs` `alive`) reads errno with macOS's `libc::__error()`. Fix:
   `std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)` works on both. The test
   `a_login_shell_name_is_not_a_terminal` calls the macOS-only `program_of` and needs `#[cfg(target_os = "macos")]`.
5. **Dock reopen** (`startup/window.rs`) matches `RunEvent::Reopen`, which only exists on macOS. Fix:
   `#[cfg(target_os = "macos")]` on that match arm.
6. **Bundled helpers.** `tauri.conf.json`'s `externalBin` lists cue-host, cue-listen, cue-speak and cue-voice.
   Tauri's build stops when `binaries/<name>-x86_64-unknown-linux-gnu` is missing, and build.rs only makes
   them on a Mac. Fix: add a `tauri.linux.conf.json` with an empty `externalBin` (Tauri merges it on Linux only).
   Until then, empty placeholder files work.

The scratch fixes for 1 to 5 were about 25 lines; with them the test program built cleanly (warnings only).

## What fails once it builds

| Tests | Cause | Fix |
|---|---|---|
| `desk::hub::landing::inventory::tests::{what_lands_is_regenerated…, a_list_a_hand_commit_left_stale…}`, `testing::tests::desk_pr::a_push_that_hangs_is_cut_off` | Tests run with a home folder of their own (`testing/sandbox.rs`), so git has no name or email. On a Mac, git makes one up from the host name (`user@host.local`). On Ubuntu it refuses: "unable to auto-detect email address". | The sandbox writes a `.gitconfig` with a test name and email into its home. Mac tests then stop depending on the host name too. |
| `testing::tests::updater::*` (8 tests) | The fake release server lists only Mac downloads. On Linux the updater looks for `linux-x86_64` and finds none. | Build the fake release list for the platform the tests run on, or make these tests macOS-only (Cue ships only for the Mac). |
| `testing::tests::desk_served::an_item_whose_window_doesnt_load…` | The window check (`scripts/check-window.mjs`) found no Playwright: no `node_modules` in the clone. Also, the sandbox only points Playwright at its browsers under `~/Library/Caches/ms-playwright`, the Mac location; Linux keeps them in `~/.cache/ms-playwright`. | Setup: `npm ci` and the Playwright browser (below). Code: the sandbox also checks `~/.cache/ms-playwright`. |
| `testing::tests::loops::done_when::files_changed_outside_the_folder…` | Loops deliberately ignore files written under `/tmp` (`hub/loops/loop_outside.rs`: scratch). The test's own folder is under the system temp folder, which is `/tmp` on Linux and `/var/folders/…` on a Mac. So the outside files it plants look like scratch. | Test: plant the outside files somewhere not under `/tmp`. Or run the tests with `TMPDIR=/var/tmp/cue-tests`. |
| `testing::tests::machine_stream::a_test_cue_quitting_ends_the_tail…` | **A real bug, not the test.** A log copy over ssh (`machines/log_mirror.rs` `follow_script`) runs `cat <&0 >/dev/null &` under `/bin/sh`. On Ubuntu and Debian `/bin/sh` is dash, and dash gives a background job `/dev/null` as input even with `<&0`. So `cat` ends at once, its EXIT trap kills the `tail`, and the copy stops as soon as it starts. Shown directly: `echo x \| dash -c 'cat <&0 & wait'` prints nothing, while bash prints `x`. | `exec 3<&0; cat <&3 >/dev/null &` keeps the input in both shells (checked on the VM). Filed separately, because it affects real Ubuntu machines. |

Every other Desk and World test passed on the VM: the hub, routing, landing, loops, the fake Claude, the fake ssh
machines, and git.

## One-time setup on an Ubuntu 24.04 machine

What this check used, plus what the failures above showed is missing:

1. **Linux libraries** (needs sudo once):
   `sudo apt-get install -y build-essential curl git perl pkg-config libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev`
   The app has no tray icon, so `libayatana-appindicator3-dev` and `librsvg2-dev` aren't needed.
2. **Rust:** `curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal`. This check used rustc 1.100.1, stable.
3. **Node:** Node 22 and npm. The VM had 22.22.1 from apt; Ubuntu's own `nodejs` package is older, so use
   NodeSource or nvm for 22.
4. **Clone:** `git clone https://github.com/spacegrowth/cue.git`, then `npm ci` in it (the window check needs
   `node_modules`), then `npx playwright install --with-deps chromium`.
5. **Git identity** for the account: `git config --global user.name …` and `user.email …`. Items commit, and the
   tests need it until the sandbox fix above lands.
6. **Claude Code**, for running items, not for the tests (they use the fake Claude):
   `curl -fsSL https://claude.ai/install.sh | bash`, then sign in once with `claude`.
7. Until the fixes land: empty files `src-tauri/binaries/{cue-host,cue-listen,cue-speak,cue-voice}-x86_64-unknown-linux-gnu`,
   and `TMPDIR` set to a folder outside `/tmp`.

Then: `cd src-tauri`, `cargo test --lib --no-run` to build, `cargo test --lib desk::` and `cargo test --lib testing::tests::` to test.

## Done in #1544: the tests run on GitHub

`.github/workflows/tests.yml` runs on every pull request, merge-queue group and push to main. Nothing on a Mac waits
on it or starts it.

- **Rust tests on Ubuntu 24.04** (`scripts/ci-rust-tests.sh`). A test that fails is run once more on its own. If it
  passes then, it's named as flaky in the run's summary and doesn't fail the run.
- **Window specs on GitHub's macOS machines.** Their screenshot baselines were taken on a Mac, and Linux draws text
  differently. Playwright retries a failed spec once and lists it as flaky.
- **Not on GitHub:** the build with the add-on (its code isn't in this repository). That check stays on the Mac, so
  an item can pass GitHub and still break that build.

The 6 build fixes above are made. Other fixes, by what failed:

| What failed on Linux | Fix |
|---|---|
| No git name or email in the tests' home | The sandbox writes a test `.gitconfig` |
| The updater's fake release server listed only Mac downloads | It lists a Linux one too |
| Playwright's browsers are in `~/.cache` on Linux | The sandbox looks there too |
| Loops treat files under `/tmp` as scratch | The workflow sets `TMPDIR` outside `/tmp` |
| A fake ssh machine ran its script in the background under dash: no input, the #1431 problem | The fake passes its input through fd 3, as Cue's own script does |
| The self-install tests read a program's whole path from `ps`; Linux gives the first 15 letters | Mac-only (Cue installs itself only on a Mac) |
| `ls` is in `/usr/bin` first on Linux | The test takes either place |
| Memory read was Mac-only | Linux reads `/proc/self/statm` |
| Ubuntu's "To run a command as administrator" banner in shell output | The sandbox home has `.hushlogin` |
| Tests that run `/bin/zsh` or your shell | The workflow installs zsh and sets `SHELL=/bin/zsh`, as on a Mac |

Measured on the same Ubuntu VM (4 CPUs, like GitHub's standard Linux machine), 2026-12-12:

| Step | Time |
|---|---|
| Rust test build, cold | 297 s |
| Rust tests (about 3,160, 46 ignored) | 752 s; 888 s with the second run of the failures |
| Window specs (1,792) on a busy Mac, 2 at a time | 10.1 min |

So expect about 20 minutes for the first Rust run on GitHub and about 15 with the build cached. The window specs
run at the same time. No test failed once and then passed in the two Linux runs. On the VM, the three tests that
need `/bin/zsh` couldn't run (no zsh there); GitHub's first run checks them.

## Not covered

- The socket protocol tests (`tests/run.sh unit`'s second part), the UI specs and the release gates weren't run on
  Linux. This item was about the Rust Desk and World tests.
- `scripts/test-runner.sh` (cargo's runner, from the repo's `.cargo/config.toml`) ran on the VM too, with no
  changes.
- Only x86_64 was tried. The rig's Docker image is arm64, but this Mac's Docker has 2 CPUs and 2 GB, too small to
  link the test program alongside a full run, so the VM was used instead.
