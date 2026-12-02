# Is the Desk the right approach? An honest review

Written 2 December 2026 for item #1279, by a session that built none of it. Nothing in the repo was changed.

## The short answer

The idea is right. The ground it stands on is wrong, and it has grown too wide too fast.

What is right: you say what you want in plain words, it becomes an item with "you'll see" and "done when", you watch
it move, and done means it is in your app. That part works, and you use it hard. It is worth keeping exactly as it is.

What is wrong is underneath:

1. **Sessions still work side by side in one folder, and Cue guesses whose change is whose.** This was named as the
   root cause on 17 November. Fifteen days and hundreds of fixes later it broke the app's build again this morning,
   the same way. It cannot be fixed by more fixes. It has to be replaced.
2. **The Desk mostly works on itself.** About two of every three items ever filed are about the Desk's own
   machinery. The machine eats most of what it produces.
3. **It grew sideways before the middle was solid.** Other machines, other repositories, Away, ways to land, pull
   requests, loops: all added inside two weeks, each one multiplying the paths an item can take to "done".
4. **Bookkeeping is done in prose.** The lead and Cue talk through about twenty-five kinds of special lines. A line
   written slightly wrong, or at the wrong moment, does nothing and nobody is told. Rules that should be fixed
   behaviour live in instructions an AI has to remember.

The simpler shape: **one item is one chat with its own copy of the code.** It comes back by an ordinary merge, and
only after the merged result has been built. Cue does the bookkeeping by fixed rules. The lead becomes someone you
talk to, not something the Desk depends on. Most of this already exists as a setting. Cue's own Desk is just not
using it.

## How I checked

- I read the Desk's records in Cue's database, read-only: 1,068 items on Cue's own Desk since 16 November, the
  lead's 1,370 recorded moves, and the saved settings.
- I read the commits (about 1,560 in 17 days), the earlier reviews (17, 18, 19 and 25 November), the design notes
  for landing, routing, tokens, Away and other machines, and the latest full test run.
- I did not read session logs this time, and I did not run anything.

Two limits. "About the Desk itself" is counted from words in item titles, so it is rough; the true figure could be
ten points either side. And Cue is being built with the Desk, so some of that share is expected. Not two thirds.

## What today's evidence says

**It moves a lot of work.** 1,068 items in 16 days, 50 to 160 a day. Since 26 November half of all items went from
picked up to ready for you in 76 minutes or less. Once ready, you close half of them within 6 minutes. As a place to
say what you want and see where it is, the Desk does its job.

**Most of the work is on itself.** 669 of 1,068 item titles are about the Desk: items, the lead, landing, installs,
routes, copies. Among bugs it is 342 of 554. Ninety-three bugs name landing, installing, commits or main. This has
improved lately (134 of the last 307), but that is still close to half.

**One item in three comes back.** Of the last 307 items, 110 were sent back at least once. Over the whole period
there were 667 send-backs on 284 items. Some of that is taste, which is healthy. But the lead's own record also
shows about 150 reopens, many of them "main doesn't build" or "your landing left files out".

**More than half the wait is after the session says done.** The middle item takes 44 minutes from committed to ready
to check, and one in ten takes over three hours. That time is the landing line, the wait for a full test run, and
the half-hour install batch. The work itself is the smaller part.

**This morning, in order** (all from the lead's record):

- 07:11. An item's landing took five of its nine files and left the rest behind. Its session added them by hand.
  The lead's note begins "It happened again".
- 07:54. Another landing took eight files and left one out. Main stopped building.
- 07:59. The install of four finished items failed at the build.
- 08:06. A session committed straight onto main to unblock three other items' installs.
- 08:16. A bug was started because sending to GitHub had turned itself on and sent 40 commits to the public
  repository.
- Since last night, 22:19, no full test run has passed on main. Right now eight finished items sit under "Waiting
  to install" because of it.
- Three of the items open as I write (#1253, #1254, #1271) are all the same subject: Cue working out which lines
  in a shared file belong to which item.

Away was on through all of this. Away is only as safe as the landing underneath it.

**Why this is the same failure as 17 November.** That day's review found that many sessions in one folder was the
cause of nearly everything, and its first fix was "one working copy per item". That was built. But the saved
setting for Cue's own Desk today says the shared folder. As far as I can tell it went back there because copies
were capped at five, each copy needs its own slow build, and working straight on main felt faster. So the Desk went
on reading other sessions' logs to guess who wrote what, first file by file, now line by line. Every guess that is
wrong either leaves work behind or takes someone else's half-done work. No amount of care makes a guess into a
fact.

## The core model, part by part

**One lead dispatching to many sessions. Half right.**
The lead is good at one thing: turning what you say into clear items, with your words quoted, and answering you at
once. It is not expensive (under a tenth of the tokens when measured). But as the thing that runs the Desk it is
weak. Its name says it is the twenty-eighth lead, and the database lists eleven earlier ones for this Desk alone. What it
knows lives in instructions and dozens of saved notes on how it should behave, and each new lead has to absorb them. Its judgment on routing is mostly unused: nearly every item
now gets a fresh session named after it. Where a rule mattered (send-backs go to the session that did the work, no
more than three at once, who waits behind whom), you already moved it into Cue. That direction is right. Finish it.

**A shared folder where sessions edit side by side. Wrong.**
This is the one part I would call a mistake rather than a rough edge. It gives fast starts and one build, and in
exchange every landing depends on a guess. It also means a session's tests run against other sessions' half-done
work, so "tests passed" means little, and one session's unfinished file can break everyone's build, which happened
at 08:06 today.

**Landing one commit per item. Right.**
One item, one change on main, with the item's title as its message, is clean and easy to undo. It only becomes hard
because the change has to be cut out of a shared folder. From an item's own copy it is one plain step.

**The full run after landing. Right idea, wrong place.**
A complete test run that names the change that broke things is valuable. But it runs after main has already moved,
so main is broken first and repaired second. Then installs are held, and three separate time limits (45 minutes, 2
hours, 4 hours) exist to let installs through anyway. A gate with three ways around it is not a gate. The quick
check, that the merged result builds and the window opens, belongs before main moves. The long run can stay after,
with one rule: install the newest change that passed.

**Installs. The hardest part, and it only exists for Cue.**
The app rebuilding and restarting itself while it runs the sessions doing the work is special to this one project.
The 25 November review counted seven stacked timers, three ways to start an install and three separate tests for
"nothing to install". Of 173 install attempts in the lead's record since 17 November, 10 failed at the build. This deserves to be made small:
a list of what is waiting, one rule for when it goes, one "Install now" button.

**Other machines and other repositories. Too early.**
They were added to get past the five-copy limit, which is a fair reason. But each one doubled the paths through
landing, and the evidence is ten open bugs (#1238 to #1246, #1258) that needed their own test rig, work started in
the wrong repository on the other Mac, and a release that was offered before any of it had been tried for real.
The landing code alone is now 41 files. Keep what is built, but stop growing it until the one-Mac, one-repository
path has gone a week without breaking main.

**Away mode. Fine, but resting on the rest.**
The idea is sound and it is a thin layer: the lead decides by your rules, and one-way steps are held for you. Its
problems are the base's problems. With nobody watching, a landing that leaves files behind costs hours instead of
minutes.

**The line protocol between lead and Cue. Wrong tool.**
Special lines in a reply are read once, when the turn ends. A misspelled line is just text. A correct line for an
item in the wrong state is dropped. There are about twenty-five kinds now, and the brief each session gets is
mostly a manual for them. The fix is not better lines. It is letting a session call Cue directly and get an answer
at once: taken, or refused and why.

## Another shape, compared honestly

**Shape A: each item in its own copy and branch, landing by merge.** (My pick.)

- Gains: a landing can only ever hold that item's work, so nothing is guessed. Tests in the copy mean something.
  "In the folder but not on main" cannot be mistaken for done. All of the who-wrote-what code, the waits on other
  sessions' files and the partial landings stop being needed.
- Costs, and they are real: each copy needs disk and its own build, and Cue's build is slow. Two items that touch
  the same lines now clash openly at the merge, and one of them has to redo its part. Starting an item takes a
  minute or two longer.
- Why the costs are bearable: you already hold the Desk to three items at once, and three copies is not five.
  Items that only change the window need no build at all. An open clash that someone resolves is better than a
  silent one that leaves files out. And this is where other machines truly help: more room for copies.

**Shape B: no lead at all.** Items go into a list; Cue starts a fresh session for each by rule.

- Gains: one less layer where your words can be lost, no hand-offs between leads, no protocol.
- Costs: nobody to talk to. You would write every item yourself, and nobody would notice two items colliding or
  bring a stuck session's question to you.
- Verdict: go halfway. Keep the lead as the voice of the Desk. Make sure everything still works by buttons if the
  lead is slow, wrong or gone.

**Shape C: don't build landing; use pull requests.** Each item is a branch and a pull request; an outside service
runs the tests; merging is the landing.

- Gains: almost no landing code of Cue's own. Everyone understands it.
- Costs: slower per item, needs the network, and it cannot install the app on your Mac, which is the whole point
  of "done means it's in your app" for Cue itself.
- Verdict: the right default for other repositories. Not for Cue's own Desk.

## The top changes, in order

1. **Move Cue's own Desk to one copy per item. Do it first, before any other fix.** The setting exists. Stop work
   on telling sessions' edits apart; those three open items go away with the shared folder.
2. **Main only moves to something that built.** The merged result is built and the window opened before main
   changes. A failure goes back to the item's session. Main never needs repairing.
3. **One path to done, and a freeze on the others.** Own copy, merge, check, install. Other machines, other
   repositories, pull requests and partial landings stay as they are, with no new work, until main has gone a week
   unbroken.
4. **Make installs one rule and one button.** Install the newest change whose full run passed; "Install now" is
   yours alone. Remove the other timers.
5. **Replace the special lines with direct calls that answer at once,** and move the remaining bookkeeping rules
   out of the lead's instructions into Cue. Do this after 1 to 4; it is the largest piece of work and the least
   urgent.
6. **Watch three numbers each week:** how many items were about the Desk itself, how many times main broke, how
   many items came back. If the first is not under one in three within two weeks of step 1, the shape is still
   wrong and it is time for shape C.

## If I were starting over

- An item is a chat with its own copy of the code. Nothing is ever shared while it is being worked on.
- Three states you can see: at work, ready to check, done. Everything else is detail inside the item.
- Landing is an ordinary merge, after the merged result builds. No guessing, no partial landings.
- Cue keeps the books with fixed rules: who has what, what waits on what, what is installed. An AI is used for the
  work and for talking with you, never for the bookkeeping.
- The lead is optional: a helpful voice that files items and answers questions. Every action is also a button.
- One Mac and one repository until that has been boring for a month. Then other machines, as more room for copies.
  Then other repositories, by pull request.
- Installing Cue is its own small thing, apart from landing: a waiting list, one rule, one button.
- Each new ability gets tried for real, the way you would use it, before the next one starts.

What I would keep from today without change: the item itself (plain title, "you'll see", "done when", how to
check), your words quoted in every brief, one change on main per item, "done means it's in your app", the three-at-
once limit, and the full test run that names what broke.
