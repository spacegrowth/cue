# A testing loop that files items on a Desk (#946)

**Short answer: yes, it's a good idea, and today's Loops can almost do it.** A loop can already run on a schedule,
and a loop's session can already add items to a Desk with an ITEM line. What's missing is small: a loop whose job is
to *find* problems rather than fix them, a way to stop the same problem being filed twice, and a cap on how much it
files. The smallest first version needs two small changes, not a new feature.

## The idea in plain words

You tell a loop what testing to do: "run the whole suite every night", "after each new commit on main, click through
the Desk in the test window", "once a week, read the chat code for locks held too long". It runs that on its own.
For each real problem it finds, it adds one item to a Desk, written the way the Desk's items are written: what you'll
see when it's fixed, and how to tell it's done. The Desk's lead then routes those items like any other. The loop
never fixes anything itself; it only finds and files.

This is a good split. The loop is good at doing the same check again and again; the Desk is good at deciding who
works on what and in which order. Neither has to learn the other's job.

## What today's Loops already give

- **Running on a schedule.** A loop can run once, daily, weekly, or each time the folder's latest commit moves. A
  missed time runs once at the next launch, and two runs of one loop never overlap.
- **Filing items.** Any session that isn't the Desk's lead can say an ITEM line, and Cue adds it to that project's
  Desk and tells the lead there's a new item to route. A loop's session is a session like any other, so its ITEM
  lines would be added today. The item shows the loop's session as who added it.
- **Budgets.** Each run has its own limits on rounds, time and spend, and stops when one runs out.
- **Safety.** A loop waits for you before anything it can't undo (a push, deleting data, a change outside its folder).
- **The Desk's test rule doesn't get in the way.** The Desk stops test runs only in sessions holding a Desk item. A
  loop's session holds none, so its tests run.

## What's missing

1. **Loops are built to fix, not to find.** A loop's round is "do the work, run the check, review the change, go
   again if red". A failing test is a reason to fix, and a round that changes no files counts as "no progress" and
   stops. A testing loop is the other way round: a red test is the *result*, and changing no files is right. So its
   check can't be the tests themselves. It has to be "every problem found has been filed", which is true even on a
   day with many failures.
2. **Nothing stops duplicates.** Cue only treats an ITEM line as the same item when its kind and title match an open
   item word for word. A scheduled run starts a fresh session each time, and a fresh session will word the same
   failure a little differently, so a failing test would be filed again every night.
3. **No limit on how much it files.** One bad commit can break forty tests. Forty items would bury the Desk.
4. **Every run costs a session, even a quiet one.** A scheduled run starts a session first and only then runs the
   tests. The "Keep a branch green" template in the Loops design meant to run the check first and start a session
   only when it's red; that part was never built.
5. **More than one Desk on a project.** When a project has several Desks, Cue refuses an ITEM line from a session
   that belongs to none of them, because it can't tell which Desk it's for. The loop has to say which Desk.

## How items reach the Desk lead without duplicates

- **A key per problem.** Each finding gets a short stable key, the thing that identifies it no matter how it's
  worded: the failing test's name, or the screen and step for a click-through. The ITEM line carries it
  (`| key: desk-layout › header stays at top`). Cue treats an open item with the same key as the same item: it adds a
  line to that item ("failed again on <date>") instead of filing a new one.
- **A done item that breaks again is new.** If the item with that key is done, the problem came back, so a new item is
  filed that links to the old one. That's a regression, and you want to see it.
- **One item per cause, not per test.** When many tests fail for one reason (one commit broke a shared file), the
  loop files one item naming them all. Its instructions say so, and the cap below backs it up.
- **The lead routes, the loop doesn't.** The loop never says who should fix it. The Desk lead gets the usual "new
  item" note and routes it by its own rules, including only three at work at a time.

## Cost and noise controls

- **Cap per run.** At most three new items a run (a setting). Anything over goes into one item: "N more failures,
  see the list".
- **Failing twice before filing.** A test that fails is run once more; one that then passes is noted as flaky in the
  run's result, not filed. Flaky tests can be filed as one item a week if you want them.
- **Run the tests first, start a session only when red.** On a green day Cue runs the command itself and stops, which
  costs nothing. A session starts only to read the failures and write items. This is the missing part of the "Keep a
  branch green" template, built at last.
- **A folder of its own.** Run the tests in a separate copy of the project, never the one other sessions work in.
  Tests rebuilt in the shared folder in the middle of a run is what froze the Mac before.
- **Its own spend limit.** Starting a fresh session and reading the failures costs roughly $0.75 to $1.25 a run
  (from docs/loop-as-desk-controller.md). Once a day with check-first, most days are free and a red day is about $1.
  After every commit on a busy day it could reach $10, so "after each commit" should come later, if at all.
- **No reviewer pass.** A reviewer reading an empty change says nothing useful. The run is judged by its check: every
  failure has an item, or is noted as flaky, or is over the cap.

## Risks

- **Duplicates.** The biggest one. Without the key, it's a new item for the same failure every night. The key is a
  must for the first version.
- **Noise.** A broken main can flood the Desk. The cap, the one-item-per-cause rule and "fail twice" handle most of it.
- **Items the lead can't route.** A vague item ("tests fail") wastes a session. Items need the failing names, the
  last lines of output and the commit it started at.
- **Mac load.** A suite running beside three Desk items slows everything. Run it at a quiet time, or only on a
  remote machine once those are ready.
- **Stale items.** A failure fixed by someone else's work stays open on the Desk. The next green run can say
  "passes again" on the item with that key, so the lead can close it.

## Does moving Loops public (#945) change the answer?

The yes stays the same. Today Loops live in the add-on and the Desk is public, so the two changes below would sit on
both sides of that line: the key for ITEM lines in public code, the finding loop's kind in the add-on. If #945 moves
Loops public first, both land in one place, and anyone using Cue gets the testing loop, not only builds with the
add-on. So: build after #945 if it's close; if it isn't, the first version still works across the line, because a
loop's session only needs to say ITEM lines, which public Cue already reads.

## Recommendation

**Yes. Build a small first version, after #945 if that's soon.**

The smallest first version:

1. **The key on ITEM lines** (Desk, public). `| key: <id>` on an ITEM line: an open item with that key gets a "seen
   again" line instead of a new item; a done one gets a new item that links to it.
2. **A "Find and file" kind of loop** (Loops). Its round is: run the testing you asked for, write one ITEM line per
   new problem with a key, at most three, for the Desk you choose. Its check is "every finding has an item or a note",
   so red tests don't send it off to fix them, and a round that changes no files isn't "no progress". No reviewer.
   Daily at a time you set, in its own copy of the project.

Later, only if the first version earns it: check-first runs (free green days), "passes again" lines on open items,
flaky tests rolled up weekly, and runs after each commit.
