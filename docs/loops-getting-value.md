# Loops: getting real value from them (#1001)

Written 2026-11-29 by Fable. Nothing was run and nothing was changed.

**What this is based on.** Two passes. The first read the loop code and docs on the main line as of this morning
(through #978) and the then-unlanded #986; sections 1, 3 to 6, 8 and 9 come from it. The second read Cue's own
records, read-only: the five loop runs it has kept, the sweep session's chat log, the full run's state and logs,
and what landed today (#971, #983, #985, #994). Sections 2 and 7 come from the records, and where the records
correct the first pass, they say so.

## 1. The short answer

A loop earns its cost when three things are true: **Cue can tell "done" by running a command**, the work is
**many small tries toward that command passing**, and it runs **in a folder nobody else is using**. Fix-until-green
on a branch is the model case. Today's sweep had none of the three: its "done" was a report, its work was one long
wait, and it ran in the folder every other session was committing into.

For the sweep itself: **don't re-run the tests. Read the full run's result.** Cue already runs every test once
after each landing, in a clean copy, and writes down what failed, which commit broke it and what is flaky. A sweep
that runs the suite again pays an hour and a session to learn less than that file already says.

**None of this is a limit on what you may loop.** What a loop does, where it runs and how long it takes are your
choice. Everything below is a default and a price tag: what works cheaply today, what costs more, and what Cue
should change so the costly kinds work too (section 10). Cue and the Desk lead should say the cost and then do
what you asked, never refuse or swap in something else.

## 2. What went wrong with today's sweep

Run r1795962687353-0, "Pre-release test sweep". Started 06:31, stopped 07:35 with "Ran 60 minutes, its time
limit". One round, no check command, $2.90 of a $20 limit, 7.2 million tokens. Its goal: run the Rust tests, the
protocol suite and the window specs in the project's main folder, sort the failures into real bugs and
out-of-date tests, and write at most three FOUND lines.

### Where the hour went

| Time | What happened |
|---|---|
| 06:31 to 06:35 | Its lead was asked for a check command and said, rightly, that none would work: nothing can prove the report was sent, and "nothing changed" would trip on other sessions' work in the same folder. Three minutes waiting for the answer (not counted against the limit). |
| 06:35 | Started the Rust tests, the node tests and all 1,369 window specs on two browsers, in the main folder. |
| 06:35 to 06:52 | Waited 17 minutes for the Rust build and run: 25 failed of 2,386. |
| 06:52 to 06:58 | **The only six minutes of the job it was started for.** It read the failing tests against the code: 11 in the update checker (flagged as possibly serious, no verdict reached), 2 add-on tests out of date, four named as possible real bugs (the install hold, the reopen after a full run, an answer to a question on another machine, "send now" to a lead), two window specs judged out of date. |
| 06:58 | Stopped the window run (each failing spec waits 30 seconds to time out) and started it again with more workers. Started the protocol suite. |
| 06:58 to 07:27 | Three sleeps of about nine minutes each, waiting. The protocol suite's Rust step alone took 23 minutes and gave a different count: 11 failed. |
| 07:27 to 07:35 | Started a build for the protocol suite's next step. Cut off mid-command by the time limit. |

About six minutes of judging, about fifty of waiting, and **no FOUND line was ever written**, though by 06:58 it
had four candidates in hand.

### What the records add

**It wasn't running as a report loop.** Its record says `report: false`. It was drafted at 06:31; the fix that
lets a drafted loop keep "report: yes" (#971) landed at 06:41. So it ran as an ordinary fix-it loop that had been
told in words not to fix: it was asked for a check, it had a reviewer waiting at the end, and Cue keeps FOUND
lines only for a run marked as reporting. Even a turn that ended on time, with three good FOUND lines, would have
sent the Desk lead nothing. The first pass of this doc assumed a report loop cut short; it was worse than that.

**The folder moved under it 28 times.** Twenty-eight commits landed on the main line, in the folder it was
testing, between 06:32 and 07:30. Its two Rust counts (25 at 06:52 with the add-on, 11 at about 07:20 without)
are from different commits and different builds; neither is the count for any commit you could release. From
07:12 two of those sessions were #992 and #993, repairing the very tests it was sorting.

**Cue's own full run was competing with it.** A full run started at 07:11 and another queued at 07:33, in the
copy kept for them. The sweep's lead noticed ("the other browser runs belong to Cue's own full run") and carried
on. Two Rust builds and two sets of browsers on one Mac is part of why everything took so long.

**Every "change" it was shown was someone else's.** The record lists 80 files, +2,163 and -410 lines, as what the
run changed. It edited none. That is the 28 commits. The Files tab now lists only what the run's own session
edited (#983, landed during the run); Commit and Discard still take the folder's whole difference until #986 is
checked.

**Spend.** $0.27 for the check question, $2.63 for the round. The round's figure was written once, at the end.
#985 (landed 07:52) makes Money and Time move while a turn runs.

**Cue already had the list.** The full run's state says the last commit that passed is 94de4c15, from
2026-11-23 18:51: the main line has not passed a full run in over five days. Its record of the latest failure
(at c53d2d2b, the evening before) names the code check, ten Rust tests, three node tests and a long list of
window specs, and that list had already gone to the Desk lead. All four of the sweep's "could be real"
candidates are on it. So the sweep spent fifty minutes making a worse copy of a list Cue held, and six on the
only thing it could add: reading each failure and saying "real" or "out of date". By 07:12 the lead had filed the
repair items from the full run's list anyway, and the sweep's answer was overtaken while it was still waiting.

### The same symptoms, with causes

| What you saw | Why | Fixed yet? |
|---|---|---|
| 60 minutes, then stopped | The run's clock counts all the time the lead's turn is open, and waiting on a test run is time. Only waiting on *you* is left out. Three suites in a busy folder don't fit in 60. | No |
| No FOUND lines | None was written: the goal asked for them at the end, after all three suites, and the end never came. And the run wasn't marked as reporting, so Cue wasn't listening for them. For a real report run, Cue reads FOUND lines only when the turn ends. | The mark: #971. The rest: no |
| The Desk lead heard nothing | A stopped run tells nobody. A report run tells the lead only at a normal round end. | No |
| Waited on full test runs in the shared folder | The goal said to run them there. Nothing in the loop rules or the lead's LOOP rule says "a folder of its own" for a testing loop. | No |
| Other sessions' commits counted as its changes | "What the run changed" was the folder's difference from the commit it started at. | Files tab: #983. Commit and Discard: #986, to check |
| Spend looked stuck | One turn, one figure, written at the end. | #985 |

The pattern: this loop was **one long turn whose only output was due at the very end**. Everything Cue knew about
it would have arrived then. Make the turn long, share its folder, and cut it off, and the run is an hour of
nothing.

## 3. What kinds of work loops suit here

**Good fits**

- **Fix until a command passes**, on a side branch in its own copy: a failing test file, a lint or type-check
  cleanup, a flaky spec run twenty times, a dependency bump.
- **Tuning against a number**, when a script prints the number and the check compares it to a bar. The loop
  tries, measures, tries again. (This is what the uptrend loop should be; see section 7.)
- **The same narrow job over many files**: one rule applied file by file, with a check that counts what's left.
- **Short scheduled look-and-tell jobs** that read something that already exists (a result file, a log, a
  diff) and tell the Desk lead. Minutes, not an hour.

**Costly today (still yours to choose; section 10 says what would make each work)**

- **Running the whole suite.** The full run already does it, in a clean copy, and names the commit that broke
  it. A loop that runs it again works when the suite is the loop's check, in a folder of its own, with a time
  limit sized for it.
- **Anything in the main folder while the Desk is busy.** It slows every item, and the folder changes under the
  loop. Sometimes that is what you want tested; then the loop should say which commit each result is from.
- **Work where "done" is a judgment** (a design, a doc like this one, a review). There's no command to loop on,
  so the check has to be a reviewer, and each round costs a second session.
- **One long step.** If the plan is "start X, wait, read the result", there's one round, and its value depends
  on the result being kept even when the run is cut short.

A quick way to see the price before starting: *can I write the check command now, and will a round take under
ten minutes?* Two yeses: cheap. Otherwise it still runs, with the costs above.

## 4. How to write one

**Goal.** Say what to do, where, and what never to do. Name the files or the area. Give the one command that
shows progress. For a report loop, say what a useful FOUND line holds (the test's name, the last lines, the
commit) and say: **write each FOUND line as soon as you find it, and end your turn within N minutes with what
you have**. A partial report beats none.

**Done when.** One sentence a stranger could check. "Every spec in tests/ui/specs/loops passes three times in a
row", not "the loop tests are solid".

**Check.** A command that is quick (under five minutes), runs in the loop's folder, and exits 0 only when done.
Not the whole suite: the narrowest command that proves this job. For a report loop the check can be the whole
job: Cue runs it itself, at no session cost, and a failing check's names and last 40 lines go to the lead.

**Limits.** Size them from the rounds: (one round's work + the check) × rounds, plus a third. If one check takes
40 minutes, a 60-minute limit allows one round, which isn't a loop. Typical here: 3 to 5 rounds, 30 to 45
minutes, $5 to $10 for a fixing loop; **1 round, 15 minutes, $2** for a look-and-tell loop.

**Decisions.** "one-way" for fixing loops. "none" for a report loop that changes nothing.

## 5. Should a sweep read the full-run result instead of re-running tests? Yes.

What exists already: after each landing on Cue's main line, Cue starts `scripts/full-run.sh` at the new head, in
a clean copy kept for it, on the machine picked for it. The result file holds: passed or not, each step's time,
the failing names, the commit that broke it, what was flaky, and the last 60 lines. Cue keeps the last commit
that passed. A failure already goes to the Desk lead and reopens the item that caused it.

So for tests, a pre-release sweep has **one question to answer: is the commit about to be released the last one
that passed?**

- **Yes:** tests are covered. Say so in one line.
- **A run is still going, or the head hasn't been run:** ask for the same run (`scripts/full-run.sh --at <head>`).
  It is built for this: it waits behind the run in progress and returns that run's result, without running twice.
  Best as the loop's **check command**, so Cue waits on it, not a session.
- **Failed:** the result file already names what and who. The lead already knows. Nothing to add.

That is seconds of reading and cents of spend. The session's time is then free for what tests can't see, which
is where a pre-release sweep is worth having: open the built app and click through the main screens, compare
what landed since the last release against what the tests cover, list items closed without a check, read the
flaky list across the last few runs.

One gap to close first: **a session can't easily find that result.** The state file is in Cue's own folder and the
result is in the full run's work folder, possibly on another machine. See change 3 below.

## 6. Its own copy, or the shared folder?

**Its own copy, nearly always.**

- **Any loop that changes files:** its own copy on its own branch. Then "what it changed" is true, Discard is
  safe, and the check tests only its work. The loop draft's setup step (`git worktree add`, from the project's
  local main) is there for this; the lead should always write it.
- **Any loop that runs tests:** its own copy too. Builds in the shared folder are what slowed and froze the Mac
  before, and tests there run against whatever half-done work other sessions have.
- **The shared folder is fine only for a loop that reads and runs nothing heavy**: reading a result file, a
  log, git history.

#986 makes a shared folder safer (Commit and Discard take only the run's own files). It doesn't make it a good
place to build or test.

## 7. The uptrend tuning loop, and #994

### The uptrend tuning loop (run r1795165160314-0)

The best run on record, and the cheapest: **three rounds, 2.3 minutes of work, $1.68** of a 45-minute, $5 limit.
In its own copy, on its own branch, with a check (`python3 score.py`) that takes two seconds and prints the
numbers.

| Round | When | Work | Result |
|---|---|---|---|
| 1 | Nov 20, 00:59 | 12 seconds, $0.83 | Couldn't start: the folder the goal named wasn't in the copy. Its lead said so and left a note for the next run. Nothing more happened for nine days. |
| 2 | Nov 29, 00:42 | 0.6 minutes, $0.54 | Failed. Tuning stretch 30.8 points ahead of the index (bar: 30), but 3.5 behind on the later stretch. |
| 3 | Nov 29, 00:43 | 1.6 minutes, $0.24 | Passed. 35.3 ahead on tuning, 30.0 ahead on the later stretch. Now waiting for your yes before the model is saved. |

The four questions the first pass wanted answered:

- **Did the check print a number, and did it move?** Yes. The check's last lines give both stretches, the
  drawdown and the swaps, so each round started from the last one's score. This is why it was fast.
- **How long was a round against the limit?** A minute or two against 45. The limits were twenty times too big,
  which costs nothing. Sizing from the check's length would have said 5 rounds, 10 minutes, $3.
- **Did it stop on a pass or a limit?** A pass.
- **Did notes carry over?** Yes: three notes from its lead, each a real finding (for example, that ranking by
  steadier returns cuts the worst drop but loses the later-stretch lead).

What the record shows that is worth changing:

- **Its first round was lost to setup.** The check couldn't even run, and the loop only learned that by starting
  a session. Cue should run the check once before round 1 and tell "can't run here" (no such folder, no such
  command) apart from "runs and fails". The first is a setup problem to show on the Start card, not a round.
- **The loop tuned against its own safety test.** The later stretch was meant to show the rule holds on prices it
  wasn't tuned on. But it is part of the check, so the loop tuned on it too: the pass is at exactly the bar, and
  the lead's own note on round 3 says nearby values miss by under a point. The lead flagged this honestly as a
  decision for you. The fix is in how the loop is written: **a tuning loop needs a slice the check never
  shows**, scored once after the pass, by you or by a second command Cue runs at the end.
- **"Done when" said more than the check checks.** It asked that the saved best basket be the passing round's.
  The check passed while that file still held an older, failing basket; the lead caught it and left a note. If a
  clause matters, it has to be in the check, or the check's pass isn't "done".
- **A round isn't a try.** The scorer's own counter reads "round 11" on the loop's round 3: most tries happened
  inside a round or before the loop. With a two-second check that is fine and cheap, but "one change per round"
  in the goal wasn't what happened, and the round list under-reports the work.

The value here came from the scorer, written before the loop started. With a fast, honest scorer the loop itself
is nearly free.

### All five runs Cue has kept

| Run | Check | Outcome |
|---|---|---|
| Nov 9, "make the sync show green" (dictated goal) | none | Discarded after 17 minutes |
| Nov 10, a tuning loop in another project | a regression test on a scorer, minutes | One round, 32 minutes, $7.22; committed |
| Nov 20, uptrend tuning | a scorer, 2 seconds | Passed in 3 rounds, $1.68 |
| Nov 21, sector tuning | a scorer | Paused; its note is the result ("tops out near 71 to 73% whatever the rule") |
| Nov 29, pre-release sweep | none | 60 minutes, $2.90, nothing |

Small as it is, the record agrees with section 3: the three runs with a script that prints a number each
produced something to keep. The two with no check produced nothing.

### #994: findings become items

What it does (landed 07:23, twelve minutes before the sweep stopped, too late for it): a report loop tells the
Desk it was drafted on, so a project with several Desks no longer stops it. A file another session changed in
its folder no longer stops it either; the lead is told about it beside the findings. The message carries the
run's id, the lead ends each ITEM line it files with `| loop: <id>`, and the item's row and page show "from loop:
<name>", which opens the run.

What the records say about it:

- **No run has ever reported.** Of the five runs, none ended as "reported". The whole path from #946 through #971
  to #994 has passed its tests and has never carried a real finding. The next sweep is its first real use;
  expect something to snag, and keep that run small so the snag is cheap.
- **It still starts only at a normal round end.** A run stopped by a limit reports nothing (change 1 in section 8
  stands, and is the one that matters most).
- **The link depends on the lead copying the run id** onto each ITEM line. If the lead merges a finding into an
  item it already has, there is no line to carry it. Worth watching on the first real run, not worth building
  for yet.
- **Nothing on the Start card says where a report will go.** Today's sweep lost its "report" mark and nothing
  showed it. The card should say in words "Reports to the Desk lead of <Desk>; changes nothing" or "Fixes until
  the check passes", so a loop of the wrong kind is plain before Start.

### What the records add to sections 5, 8 and 9

- **Section 5:** the question "is the head the last commit that passed?" has had the answer "no" since Nov 23.
  Until the main line passes again, a sweep's test work is to take the full run's failing list as given and sort
  it, real or out of date, writing a FOUND line the moment it is sure of one. That is the six useful minutes of
  today's run, without the fifty.
- **Section 8:** change 5 (spend moves during a turn) landed today as #985, and the Files tab half of change 6 as
  #983. Add: run the check once before round 1 and separate "can't run" from "fails"; say on the Start card
  whether the loop fixes or reports, and to which Desk.
- **Section 9:** for a tuning loop, the draft names a slice the check never sees and says who scores it at the
  end. And every clause of "done when" is something the check tests.

## 8. Changes for Cue, in order

1. **A stopped report-only run still reports.** On a time, spend or usage stop, read FOUND lines from the
   cut-off turn's words and send the lead what there is, marked "stopped early at its time limit". Small.
   This alone would have turned today's run into a result.
2. **Keep FOUND lines as they're written, not at turn end.** Cue already reads the turn's chat as it goes for
   spend. Show the count on the run's Now tab ("3 found so far"). Small to medium.
3. **Give sessions the full-run result.** One small read-only command or file a session can read on any
   machine: last commit passed, the head's result, failing names, culprit, flaky, when. Then put one line in
   the report loop's first message: "the full run's result is at …; read it before running any test". Small.
   **Built (#1014):** `full-run-result.json` in Cue's own folder, rewritten each time Cue keeps the full run's
   state: `last_passed` (commit, when), `latest` (commit, passed, failed, flaky, culprit, culprit_note, steps,
   tail, started, ended) and `running` (commit, since, began). A report loop in that project's folder, or a
   worktree of it, is told its path in its first message. On this Mac only: a session on another machine can't
   read it yet.
4. **Check first, session second, for report loops.** Run the check before starting a session; green means
   "Nothing failed" at no cost. Planned in #946, listed there as not built. Medium.
5. **Show spend while a turn runs.** Save the figure the half-minute watch already works out. Small.
6. **Land #986**, and until a run has its own copy, label the count "changes in this folder since it started",
   not "its changes".
7. **A report loop in a folder other sessions are using gets a warning on its Start card**: "This folder is in
   use by N sessions. Run in a copy?" with the setup step offered. Small to medium.
8. **Don't count a long wait as work without saying so.** When the lead is waiting on a background job, show
   "waiting on: cargo test (22 min)" on the Now tab, so a run that is only waiting is plain to see. Small.

1, 3 and 5 are each small and together would have made today's hour either short or useful.

## 9. Changes for the lead's LOOP drafts

Add to the lead's LOOP rule, in this spirit:

- **Draft what was asked, and say its price in one line.** If no quick check command exists, or a round would
  take over ten minutes, say so beside the draft ("one round of about 40 minutes"); don't turn it into an item
  or a smaller loop unasked.
- **By default, read the full run's result instead of running the suite.** When you ask for a fresh run, draft
  it so it works: the suite as the loop's `check:`, a folder of its own, limits sized for one full run.
- **By default, give the loop a folder of its own** for anything that edits or tests, with the setup step. When
  you name the main folder, draft that, and have the goal note the commit each result is from.
- **Report loops: one round, a short time limit, and the "FOUND as you go, end within N minutes" sentence in
  the goal.** Put the expensive part in `check:`, so Cue runs it.
- **Size the limits from the check's length** and say the sum in the draft ("check ≈ 4 min × 4 rounds").
- **Done when is one checkable sentence.**

A sweep drafted that way:

```
LOOP: cue | name: Pre-release check | goal: Read the full run's result for the head of main. Don't run any
tests and don't change files. If the head passed, say so. If it failed, write one FOUND line per failing name
with its last lines and the culprit commit. Then open the built app and click through Board, Desk, Loops and
Read; write a FOUND line for anything broken, as soon as you see it. End your turn within 10 minutes with what
you have. | done when: the head of main is the last commit that passed a full run, and the four screens open
without errors | check: scripts/full-run.sh --at "$(git rev-parse main)" | rounds: 1 | time: 15 min |
spend: $2 | decisions: none | folder: <a copy of its own> | report: yes
```

(The check line assumes the time limit doesn't count a full run still in progress against the loop; until
change 8 or a longer limit, set time to cover one full run.)

## 10. Not limiting ourselves: what would make any loop you choose work

The advice above describes what is cheap with Cue as it is. The kinds that are costly today are costly because of
gaps in Cue, not because they are bad ideas. Closing these gaps removes the limits:

| You choose | What goes wrong today | What Cue needs |
|---|---|---|
| A loop whose check takes an hour | The session sits waiting, and the wait counts against its time limit | Cue runs the check itself with no session open; time waiting on a check isn't charged to the loop (changes 4 and 8) |
| A loop in the folder everyone uses | Results mix commits; "its changes" are everybody's | Each result says which commit it is from; changes are the run's own (#983, #986) |
| A loop where "done" is a judgment | No command to loop on | The reviewer is the check: it reads the round against "done when" and says pass or what's missing |
| One long look-and-tell run | Cut short, it says nothing | Findings kept as they're written, and sent when it stops for any reason (changes 1 and 2) |
| A loop with no check at all | Runs as one open-ended turn | The Start card says so in words, with the time and money it may use, and lets you start it anyway |

The rule for Cue and for the lead: **show the cost on the Start card, then run what you chose.** A warning is
fine; a refusal, or a quiet rewrite into something smaller, is not.
