# A testing loop that reports to a Desk lead (#946)

**Short answer: yes, it's a good idea, and today's Loops can almost do it.** A loop can already run on a schedule,
and a loop's session can already message the Desk lead with a TO LEAD line. The loop tells the lead what it found;
the lead adds the items, so it also keeps out duplicates. What's missing is a loop whose job is to *find* problems
rather than fix them.

## The idea in plain words

You tell a loop what testing to do: "run the whole suite every night", "after each new commit on main, click through
the Desk in the test window", "once a week, read the chat code for locks held too long". It runs that on its own.
When something fails, it tells that Desk's lead what it found, in one message. The lead turns that into items,
written the Desk's way (what you'll see when it's fixed, how to tell it's done), and routes them like any other. The loop
never fixes anything itself; it only finds and tells the lead.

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
   check can't be the tests themselves. It has to be "the lead has been told about every problem found", which is true even on a
   day with many failures.
2. **If the loop filed items itself, nothing would stop duplicates.** Cue only treats an ITEM line as the same item
   when its title matches an open one word for word, and each run's fresh session words things a little differently.
   That's why the loop should tell the lead instead of filing (next section).
3. **One message, not a flood.** One bad commit can break forty tests. The loop sends them all in one message, and the
   lead turns them into as few items as there are causes.
4. **Every run costs a session, even a quiet one.** A scheduled run starts a session first and only then runs the
   tests. The "Keep a branch green" template in the Loops design meant to run the check first and start a session
   only when it's red; that part was never built.
5. **More than one Desk on a project.** When a project has several Desks, Cue can't tell which lead a loop's message
   is for and doesn't send it. The loop has to say which Desk.

## How items reach the Desk lead without duplicates

**The loop tells the Desk lead what it found, and the lead adds the items.** That's how a session already asks for
something on a Desk: a TO LEAD line, which Cue delivers to whoever runs the Desk. A loop's session can say one today
(it reaches the lead when the project has one Desk). The lead can see every item on the Desk, so it decides:
- **Already an item:** it adds "failed again" to that item instead of filing another.
- **An item that's done and broke again:** a new item, linked to the old one.
- **New:** a new item, written the Desk's way, routed by its usual rules (three at work at a time).
- **Noise:** a flaky test or one cause behind many failures becomes one item, or none.

So no naming scheme is needed: telling two reports apart is a judgment, and the lead is the one who knows the Desk.
The loop never files items and never says who should fix what.

What the loop sends: **one message a run, with every finding in it** (the failing names, the last lines of output,
the commit it started at), never one message per failure. On a green day it sends nothing.

## Cost and noise controls

- **One message per run.** All findings go in one message to the lead; a green run sends none.
- **Failing twice before filing.** A test that fails is run once more; one that then passes is noted as flaky in the
  run's message, and the lead decides whether it's worth an item.
- **Run the tests first, start a session only when red.** On a green day Cue runs the command itself and stops, which
  costs nothing. A session starts only to read the failures and tell the lead. This is the missing part of the "Keep a
  branch green" template, built at last.
- **A folder of its own.** Run the tests in a separate copy of the project, never the one other sessions work in.
  Tests rebuilt in the shared folder in the middle of a run is what froze the Mac before.
- **Its own spend limit.** Starting a fresh session and reading the failures costs roughly $0.75 to $1.25 a run
  (from docs/loop-as-desk-controller.md). Once a day with check-first, most days are free and a red day is about $1.
  After every commit on a busy day it could reach $10, so "after each commit" should come later, if at all.
- **No reviewer pass.** A reviewer reading an empty change says nothing useful. The run is judged by its check: every
  failure is in its message to the lead.

## Risks

- **Duplicates.** The lead's judgment handles them, since it sees every item. It can still miss one on a crowded Desk;
  the loop's message names the failing tests exactly, so a match is easy to spot.
- **The lead's time and cost.** Each message is one lead turn: about 5 to 7 cents when the lead is warm, 60 to 80 when
  it has gone cold. One message a run keeps that to cents a day.
- **Noise.** A broken main can flood the Desk. One message a run, the lead's one-item-per-cause judgment and "fail twice" handle most of it.
- **Messages the lead can't act on.** A vague one ("tests fail") wastes a session. It needs the failing names, the
  last lines of output and the commit it started at.
- **Mac load.** A suite running beside three Desk items slows everything. Run it at a quiet time, or only on a
  remote machine once those are ready.
- **Stale items.** A failure fixed by someone else's work stays open on the Desk. The next run can tell the lead
  "these pass again", so it can close them.

## Does moving Loops public (#945) change the answer?

The yes stays the same. The Desk side needs no change: public Cue already delivers a session's TO LEAD line. The
finding loop is in the add-on today, so only builds with the add-on would have it. If #945 moves Loops public, anyone
using Cue gets it. Either way the first version works, so it needn't wait for #945.

## Recommendation

**Yes. Build a small first version: the loop tells the lead, the lead files.**

The smallest first version:

1. **A "find and file" kind of loop** (Loops). Its run: do the testing you asked for, then send the Desk lead one
   message with every failure (names, last lines of output, the commit). Its check is "the lead has been told", so red
   tests don't send it off to fix them and a run that changes no files isn't "no progress". No reviewer. Daily at a
   time you set, in its own copy of the project, for the Desk you pick.
2. **Nothing new on the Desk.** The lead gets the message as it gets any session's, checks it against the items it
   has, and adds, updates or drops.

## Built (2026-11-29)

The first version is built: a loop setting, **When something fails: Fix it / Tell the Desk lead**, on the New loop
form (and `"report": true` on a loop drafted in a chat).

- **Its lead's instructions:** do the testing the goal asks for, change nothing, and write one `FOUND:` line per
  problem. Every later message (a restart, a resume, an answer, your notes) says the same, never "fix until it passes".
- **When its turn ends:** Cue runs the loop's check, if it has one. Nothing found and the check passed: the run ends,
  "Nothing failed", and nothing is sent. Otherwise Cue sends the project's Desk lead one message: the loop's name, the
  FOUND lines, and, when the check failed, the failing tests, the last 40 lines and the commit. The run ends "Told the
  Desk lead: N problems". No reviewer, no second round, no commit.
- **Which Desk:** the project's only Desk. With no Desk, or several, the run stops and says so.
- **A loop with no check command** starts testing straight away instead of first asking you to choose a check.

Not in it yet: running the tests before a session starts (free green days), "these pass again" messages, picking one
of several Desks.
