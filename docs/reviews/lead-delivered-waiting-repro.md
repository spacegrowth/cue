# The two "Delivered · waiting for it to read it" waits, made to happen

Desk item #1472. Builds on `lead-delivered-waiting.md` (#1466), which found the two waits in the records of
2026-12-06. Here each is made to happen on purpose, on the headless World, the real hook program against a stand-in
Cue, and one real Claude in a folder of its own. The running app was never touched. Nothing is fixed here.

## Result

| Wait | Happens on purpose? | How |
| --- | --- | --- |
| 1. A session slow to read is started again, and your message sits at "Delivered" meanwhile | Yes, every time | Three World tests |
| 2. The step before the turn runs long and your message waits | Yes, every time | One real-Claude test, one hook test, one World test |
| What made Cue's hook slow that morning | Not settled. A busy Mac alone doesn't do it; a program file just written does | Timings below |

Five tests fail as Cue is now and are left out of the usual run (`#[ignore]`, each with its reason). The fix takes
the mark off each as it turns green. One more passes: it shows Claude Code's side of wait 2.

## Wait 1: started again though only slow

`src-tauri/src/testing/tests/hosted_wake.rs`, run with
`cargo test --lib -- testing::tests::hosted_wake::<name> --ignored`:

| Test | What it does | How it fails now |
| --- | --- | --- |
| `a_session_that_reads_its_input_twelve_seconds_on_is_not_started_again` | The morning's timings: a message all in an idle session's input, read 12.6 s on | Cue closes the session at 10 s: "10.3 s on it hasn't read it yet, and Cue closed it" |
| `a_session_whose_log_has_the_message_is_not_started_again_while_its_turn_is_slow_to_start` | The session's own log has the message (`enqueue`) 0.2 s on; its turn starts 14.3 s on | Cue closes it at 10 s though its log says it has the message |
| `a_message_sent_while_its_session_is_started_again_says_starting_not_delivered` | Cue starts the session again; 36 s into its load you send a message | The message's step is `delivered`, which the chat shows as "Delivered · waiting for it to read it"; the test wants `starting` ("Starting it") |

Two things this adds to the report:

- **Reading the session's log alone would not have saved the lead that morning.** The report's first fix is to look
  for the message's `enqueue` line before starting a session again. That line was written at 07:49:52.3; Cue decided
  at 07:49:50.2. At the moment of the look there was nothing to find. The first test is that case, and only a longer
  wait turns it green. The second test is the case the log check does cover.
- **Wait 2 was a second near miss of the same rule.** Its message took 14.3 s to be taken, also past the 10 s. The
  lead wasn't started again only because Cue had started it again 2.5 minutes earlier and doesn't twice in five
  (`AGAIN_AFTER_MS`). On a day without wait 1, wait 2 would have ended in a restart too. The second test is exactly
  that.

## Wait 2: the step before the turn runs long

**Claude Code's side, with real Claude.** `compat_a_prompt_hook_that_runs_long_holds_the_turn_start_up_for_its_limit`
in `src-tauri/src/hosted/compat_tests.rs` (opt-in like its neighbours:
`CUE_CLAUDE_COMPAT=1 cargo test --lib -- hosted::compat_tests::compat_a_prompt_hook --ignored --nocapture`). A hosted
Claude with one prompt hook, limit 5 s, that sleeps as long as a file says. Measured from the message handed over to
the turn starting:

| Prompt hook | Turn starts after |
| --- | --- |
| Returns at once | 41 ms |
| Sleeps 30 s (cut off at its 5 s limit) | 5.10 s |

So the turn waits on the hook for as long as it runs, up to its limit, and then goes ahead. This test passes: it
pins what Claude Code does, which Cue can't change.

**Cue's side.** `a_prompt_hook_that_runs_long_in_a_hosted_session_says_how_long_it_took_and_where` in
`src-tauri/tests/hook_events.rs` (`cargo test --test hook_events -- a_prompt_hook_that_runs_long --ignored`). It runs
the real `cue hook prompt claude` as a hosted session does and holds one of its reads up for 1.5 s. The hook takes
that long, the turn would wait on it, and nothing is written anywhere about it. It fails with "it ran 2.9 s and no
log in Cue's folder says so". It turns green when the hook leaves a line naming the prompt hook and its milliseconds
in a log in Cue's folder (the report's fourth fix). Which log and what counts as long are the fix's to choose; the
test accepts any `.log` there.

**What the code rules out.** In a session Cue hosts, as the lead is, the prompt hook never talks to Cue: it starts,
reads the settings, looks in `voice-said`, and ends (`hook/mod.rs`, the `CUE_HOSTED` return). The test checks this
(nothing reaches the stand-in Cue). So the report's open question, "slow in itself or waiting on the app", is
answered: it was not waiting on the app. In other sessions it only writes to Cue's socket and never waits for an
answer.

## What made the hook slow: tried, not settled

The report's reading was a Mac loaded by an install build and a full test run. Timed here with the debug program
(162 MB), run exactly as a hosted session's Claude runs it:

| Condition | Runs | Middle | 90th | Longest |
| --- | --- | --- | --- | --- |
| Mac as it was (load average 11 to 16 from other sessions' work) | 40 | 25 ms | 33 ms | 2.9 s, once: the first run of that program file |
| The same, during a full build of Cue in this copy | 240 | 20 ms | 42 ms | 121 ms |
| First run from a program file just written, 10 copies | 10 | 1.46 s | | 2.53 s |
| Runs after that first one, same file | 30 | 12 ms | | 29 ms |

- **Load from a build did not slow the hook.** 240 runs across a full build, none over 121 ms. The 7.2 s of that
  morning did not come back under the one kind of load tried here. Memory pressure, a full test run starting
  hundreds of programs, and both together were not tried: they need the Mac pushed harder than a shared Mac
  should be.
- **A program file just written makes the hook slow, every time.** The first run from a newly written copy took 1.4
  to 2.5 s in all ten tries, during the build or not; every run after it is back to about 15 ms. macOS checks a
  program the first time it runs, and the whole of Cue is that program. An install writes Cue's program anew
  (`install.sh`: `cp -R` then `codesign`), so the first hook of every session after an install pays this once.
- **Whether that was the cause on the morning is not shown.** An install was building then, but the app's program is
  stamped 07:54 and the slow hook ran at 07:52:28, before it. The records don't hold enough to say more, which is
  what the hook test above is for: with the hook writing down its own time, the next slow one names its cause.

## What the fix needs, test by test

Fixed in #1468, the three World tests run as usual now: a session idle with a message all in its input and not in its
log is looked at twice, 10 s apart, before it's started again (so about 20 s, not 10), never while its log has the
message; one whose host hasn't got the message all in (or says the line isn't going in) is still started again at
the first look. A message all in a session Cue is starting again says "Starting it" until it's read (a wake from rest
keeps its usual lines). The hook test
runs as usual too: #1469's hooks.log already records a slow prompt hook. The real-Claude test stays opt-in, as its
neighbours are.

1. A session only slow to read: wait longer than 10 s before calling it not reading (first test), and read its log
   for the message first (second test).
2. A message sent while its session is started again: say "Starting it" (third test).
3. The hook writes down a long run (hook test).
4. Not tested here, worth doing with 3: keep the first run after an install off your messages (run the hook once at
   the end of `install.sh` and when Cue starts), and give a hosted session's prompt hook less to start, since all it
   does there is look for a voice message.

## Running them

All from `src-tauri`. Each failing test passes its set-up and fails on the one line that states the wait.

```
cargo test --lib -- testing::tests::hosted_wake::a_session_that_reads testing::tests::hosted_wake::a_session_whose_log testing::tests::hosted_wake::a_message_sent_while --ignored
cargo test --test hook_events -- a_prompt_hook_that_runs_long --ignored
CUE_CLAUDE_COMPAT=1 cargo test --lib -- hosted::compat_tests::compat_a_prompt_hook --ignored --nocapture
```
