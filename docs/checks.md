# Checks

What must work in Cue, one check a line: its short name, then what must work in one plain sentence, whether it's
tested against the real thing or a stand-in, and whether a command can test it or it needs a session.

"Real" means real Claude under Cue's real host program, real git, or your own Cue's logs. "Stand-in" means Cue's fast
tests, where a pretend Claude reads anything at once, so a stand-in check can pass while real sending is broken.
"Session" means no command tests it today: someone has to try it or read the day's record.

This page covers sending, the lead's chat, routing and landing. A loop set to tell the Desk lead reads it and reports
each problem under one of these names (docs/reviews/bug-loop-approach.md, B1).

## Sending

- send-short: a short message to an idle session is read within a few seconds | real | command
- send-long: a message over 8,000 characters to an idle session is read within a few seconds | real | command
- send-in-order: two messages sent close together are both read, in the order you sent them | real | command
- send-compacting: a message sent while a session compacts is read when it finishes, or shows as not sent with Send again | real | command
- send-install: a message on its way while Cue installs reaches the session, or shows Send again | real | command
- send-restart: a message not yet read when Cue restarts goes in exactly once | real | command
- send-read-is-true: a message never shows as read before Claude has it | real | command
- send-while-busy: a message sent while a session works says Queued, goes in when its turn ends, and never offers Send again | stand-in | command
- send-says-stuck: a message that isn't going in says so within 10 seconds and is never left at Sending | stand-in | command
- send-resting: your message to a resting session starts it and goes in, and Cue's own notices never start one or get ahead of yours | stand-in | command
- send-day-clean: over a day of your own use, no message was never taken, taken later than 10 seconds, or shown twice, and Cue restarted no session by itself | real | command
- send-other-machine: a message to a session on another machine is read as fast as one on this Mac, and its reply comes back | real | session

## The lead's chat

- lead-answers-you: every message you send the lead gets its answer in the lead's chat, also when Cue's notices arrived in the same turn or your message reached it late | stand-in | command
- lead-cue-in-activity: Cue's own messages to the lead, and a lead's reply of only Desk lines, show in Activity, never in the chat | stand-in | command
- lead-your-words: your bubble holds only what you typed, never the Desk update Cue sends with it | stand-in | command
- lead-shown-once: a reply or message shows once in the chat, never again after a compaction or after Cue restarts | stand-in | command
- lead-no-summary: a compaction's summary never shows as the lead's reply or as your message | real | session
- lead-not-held: your message to the lead never waits while the lead compacts | stand-in | command
- lead-yes-covers: a yes you give the lead counts as your Allow for that one thing and for nothing else | stand-in | command
- lead-note-once: a note from the lead reaches its session once and never goes again later | stand-in | command
- lead-quick: the lead answers a plain question within a minute and gives the number of any item it files | real | session

## Routing

- route-in-line: an item waiting behind another starts by itself when the one ahead is done, dropped or parked, also after Cue restarts | stand-in | command
- route-not-behind-check: nothing waits behind an item that waits for your check | stand-in | command
- route-at-once: no more items are at work at once than the Desk's number, and the rest wait for a free place and start in order | stand-in | command
- route-named-stays: an item given to a named session stays with that session | real | command
- route-one-holder: an item moved to another session stops its old holder and tells it, so two sessions never work one item | real | command
- route-send-back: Send back and Reopen go to the session that did the item, or to a fresh one with a hand-off when that one is closed | stand-in | command
- route-note-kept: a note to a busy session is kept and goes in when its turn ends, and a second note doesn't replace the first | stand-in | command
- route-own-desk: another project's Desk hears nothing of this Desk's items, notes or words | real | command
- route-fits: new work in an area goes to the free session that last finished work there, and its brief carries your own words | real | session

## Landing

- land-one-commit: a finished item lands on main as one commit holding its own files and no file another session changed | stand-in | command
- land-quick-checks: the quick checks run on exactly the commit main moves to, and a failure leaves main where it was | stand-in | command
- land-failed-not-ready: an item whose check failed or that clashed with main keeps its work and never shows as ready to check | stand-in | command
- land-main-builds: after every landing main builds and passes its code check | real | command
- land-blame: a failing full run opens again the item whose commit broke each test, never one item for everything | stand-in | command
- land-installed-first: an item that changes the app is yours to check only once the Cue you run has it | stand-in | command
- land-check-line: every item to check says what to try, in plain words | stand-in | command
- land-looks-right: Looks right closes an item and leaves main as it is, and Send back keeps its commit and lands the fix as a second | stand-in | command
- land-asks-first: a landing never pushes main by itself, and a push, a release or a delete waits for your yes | stand-in | command
- tests-pass: the fast tests pass | stand-in | command

## Which command tests what

The fast tests (tests/run.sh unit and ui) test every check marked stand-in and command. The real-Claude tests
(tests/real/run.sh send) test the first seven sending checks, send-short to send-read-is-true. The Desk's end-to-end run (tests/run.sh desk-e2e, and nightly on
a real machine) tests route-named-stays, route-one-holder and route-own-desk. A build and code check of main tests land-main-builds.

send-day-clean is tested by the log watcher over Cue's send log (`~/Library/Logs/Cue/sends.log`, written while the
send log is on), with the rules below (B3 in the plan). Each rule is one problem a run at most, listing when it
happened; its name is a kind of send-day-clean failure.

## The two loops

Two report loops on the cue project's Desk read this page (B4 in the plan). Each works in a detached worktree of its
own beside the checkout, which `scripts/loop-checks.sh` moves to local main before each check, so it tests what
landed last:

- **Cue daily checks** (`cue-loop-daily`, every day at 06:00): check `scripts/loop-checks.sh daily`, the fast tests
  (build, code check, Rust, node and window tests; about 10 minutes warm), plus the watcher rules below over the send
  log. Its session reads the day's send log problems and the check's failures and tells the Desk lead.
- **Cue nightly real sends** (`cue-loop-nightly`, every day at 02:00): check `scripts/loop-checks.sh nightly`, the
  real-Claude send scenarios (`tests/real/run.sh send`), each scenario capped at 2 dollars (`CUE_REAL_CAP`), so at
  most 10 dollars a night, twice that when a failure is run again. That spend is the tests' own: the loop's spend
  limit covers only its session. With `--machine <ssh alias>` it first runs the Desk's end-to-end rig on that real
  Linux machine (route-named-stays, route-one-holder, route-own-desk), in scratch folders there, and on a failure
  names the commit that broke it (docs/dev/desk-e2e.md). A release reads that night's result instead of running it.

A check command is cut off at 20 minutes. Each loop's setup warms its worktree (`--warm`: packages and the build) so
the first check, which Start runs once, isn't cut off by a cold build.

## Watcher rules

Paste these into a report loop's Log rules, with `~/Library/Logs/Cue/sends.log` as its log. A test runs them over
5 December's send log (`src-tauri/src/hub/loops/loop_watch_cue.rs`).

```text
# A message the session never took (60 s, then given up on).
never-taken: \(never taken\)
# One taken, but more than 10 seconds after Cue began sending it.
taken-late: total=(\d+)ms .*taken=\+ > 10000 ms
# The same message read twice by the session: it went in twice.
read-again: read again:
# Cue restarted a session by itself because it wasn't reading its input.
self-restart: restarted=
# A send left at "Sending…" over 10 s with no answer, when the next one to that session began (logs before #1373).
left-sending: total=(\d+)ms .*\(another send to it began\) > 10000 ms
# The host's own record: a large line written to a session that isn't going in (Cue may have marked it read).
host-big-line-stuck: host: a line of (\d+) bytes to its input isn't all in > 8192 bytes
```
