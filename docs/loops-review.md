# Loops: a review of how it works today

Written 2026-11-17, from reading the design note, the code, the tests and the mocks. Nothing was run.
The aim: give you enough to pick a redesign.

**Picked: A, 2026-11-18.** The owner's rule for it: A cuts no features. Section 5 says what A is.

In one line: the engine is sound and honest. The trouble is around it. There are too many ways in, too
many settings, too many words, and a handful of moments where Cue surprises you.

## 1. How it works today

**What a loop is.** A saved job: what to do, when it counts as done, a check command (optional), three
limits (rounds, minutes of work, dollars), what to do when it passes, and when it runs. Each start is a
"run". Cue drives the run, not the AI.

**Making one. There are four ways in.**
- The card in a chat. You ask a session for a loop; it replies with a "Start this loop?" card: name,
  one-line summary, numbered plan, limits in one sentence. Buttons: Start, Details, Not now. If setup
  includes something that can't be undone, the button reads "Approve and start". After Start the card
  shrinks to one line that follows the run.
- "Make this a loop" from a chat's menu. Opens the big form, pre-filled from the chat. The loop then
  runs in that same chat, so it keeps what the chat already knows.
- New loop on the Loops page. The big form, or one of four templates.
- The "When" switch on the crew page. The crew page is one session's screen that lists its helpers
  and what each is doing. The words behind that: the lead is the AI session that does the work. Its
  crew is the helpers it starts; each helper is a teammate. The reviewer is a fresh AI that reads the
  changes and did none of the work. On the crew page, "Every day" or "On each PR" asks the lead to
  write a card.

The big form has twelve sections: name, instructions, done when, where, check, reviewer, decisions,
scope, crew, stops, runs, on green.

**The folder.** You rarely pick it. Cue takes the folder you gave, else the one saved on the loop, else
the folder of a session it knows in that project, else Claude Code's own history. If none is there on
this Mac, it offers "Choose folder…".

**A round.** The lead is a Cue-hosted Claude session on this Mac. It works one turn. When the turn ends, Cue
runs the check in the folder. If it fails, the lead gets the failing output and goes again. If it passes, a fresh reviewer reads the changes. Clean means done. Findings mean another round.

**No check command?** You can start with only "done when" in plain words. In its first turn the lead
proposes a check. You pick: use it, edit it, or let the reviewer judge alone. The form also suggests
the project's usual test command.

**Decisions.** The lead announces decisions as it goes. Ones that can't be undone (a push, a delete, a
live change) wait for you, with the exact command shown: Approve, Change, Stop. The others are listed
and you can undo them later.

**Guards after each round.** These are the loop's fences: rules about what it may touch. Cue stops the run if it edited outside its folder, touched shared files,
went outside its scope, a teammate wrote in another's files, or tests were removed or weakened.

**Limits.** Rounds, minutes of work (waiting on you doesn't count), dollars. Hitting one stops the run
with a card that says what it tried and offers a bit more: one more round, 15 more minutes, more spend.
A usage limit pauses the run and resumes when the limit resets. The Mac stays awake while a run is
active.

**Finishing.** A passed run waits for you: Commit, Diff, Send fixes, Set aside, Discard. Discard puts
the folder back and keeps the work recoverable. A loop set to commit by itself does so only on a side
branch. It never pushes.

**Schedules.** Once, daily, weekly, or "when the folder's latest commit changes".

**Where it shows.** The Loops page (a line of totals, a day strip, one big card, small cards). A page
per loop, and a record per run: the page that keeps what a finished run did. The lead's crew page, with
a band: a block at the top holding rules, past runs, this run's rounds, notes it carries, limits and
what happens on green. A one-line card in the chat. A chip on the Board, the main screen with a card per session.
The waiting list and notifications.

## 2. What's good. Keep these.

- **Cue runs the check and does the counting.** The AI can't declare itself done.
- **A reviewer that can't run never passes the work.** Failure is a stop, not a green.
- **Honest numbers.** Work time is separate from waiting time. Spend parts add up.
- **One-way decisions wait, with the exact command.** This is the feature people will trust it for.
- **Discard is safe.** It keeps the work in git and says what it can't undo.
- **Done-when in plain words, with a proposed check.** No need to know the test command up front.
- **The chat card.** One summary, one sentence of limits, one Start. The clearest thing to read
  before a loop starts.
- **"Make this a loop" keeps the chat.** The loop runs where the talk happened, with its context.
- **It never commits by itself on main and never pushes.** On main it waits; you can still press
  Commit.
- **Runs survive a restart and a usage limit.** Notes carry from one run to the next.
- **One word and one color per state** on every surface.

## 3. What's confusing or broken

**Things that surprise you** (1 to 4 go against what the screen or the design note says)

1. **Pause doesn't pause.** It only stops the next round. The current turn keeps working and spending,
   while the screen says "paused". "Take over" is the same thing with a hint.
2. **The spend limit is checked only when a turn ends.** One long turn can run well past it. The design
   note promises a warning at 80% of budget. There isn't one.
3. **A question from the lead isn't seen as a question.** If the lead ends its turn by asking you
   something in plain text, Cue runs the check anyway and uses up a round. The note lists "the lead
   asks" as a stop.
4. **Typing to the lead mid-run triggers the check.** Any finished turn counts as a round's end. So does
   pressing Resume when the lead is idle.
5. **The "Keep a branch green" template can't do its job on main.** It is set to commit by itself,
   nightly. Cue never commits by itself on main, so there it waits for you every morning (you can
   still press Commit). Cue says so plainly ("committing there waits for you") and offers "Commit on
   a new branch". Waiting on main is right. The template is what's wrong: it should ask for a branch
   when the loop is made, or wait by default.
6. **A run waiting for you blocks the schedule.** One unreviewed result holds back every later run of
   that loop. The page does say "next after your review". But there is no count of what was skipped
   and no way to let the next run go without reviewing first. A nightly job stops being nightly.
7. **"On each PR" isn't that.** It means "when the folder's latest commit changes". The line under the
   switch admits it: "(Cue has no PR trigger)". A label that needs a correction beside it is the wrong
   label. The design note also promises "every 30 minutes" for this template. That isn't built; drop
   the line when the note is trimmed (ranked 13).
8. **"Tests changed" fires on honest work.** Any existing test file with removed lines stops the run,
   even when updating tests is the job. You allow it file by file.
9. **The commit is done by asking the lead.** If it doesn't, you read "It was asked to commit but
   didn't." That's an odd thing to be told.
10. **Two small surprises in "more".** The stop card says that "One more round" raises the limit. Send
    fixes raises the round limit too, and doesn't say. And "15 more minutes" is a fixed amount; you
    can't choose it, though you can for spend.
11. **The one-way guard acts after it sees the command.** A fast push may already have gone. Known and
    written down in the code, but the card reads as if it were held.

**Things that are simply too much**

12. **Four ways in, three sets of defaults.** One: the form, 5 rounds, 45 minutes, $10. Two: "Make this
    a loop", 3 rounds, and it runs in the same chat. Three: the chat card, 5 rounds, in a new session,
    so the loop loses the chat's context, and it always waits on green. Each template has its own
    numbers on top of that.
13. **Four fences that overlap.** Scope, the decisions setting, sign-off paths and the folder fence. Plus
    "may do alone" and "asks you first", which live only on the band, not in the form.
14. **Too many words to learn.** About fifteen reasons to stop, twelve states, and loop, run, round,
    lead, crew, teammate, reviewer, band, record.
15. **Too many places to look.** Loops page, loop page, run page, crew page with band, round page, run
    details, chat card. Opening a run lands on the crew page, or on its record if the lead is gone.
16. **You can't edit a running loop.** The band takes rule changes, but only for the next run.
17. **Crew inside a loop is thin.** Teammates share one folder and the lead's model. The note still
    describes steps, separate copies and a model per step. None of that is built.
18. **Setup limits.** This Mac only, Claude only, hosted sessions on, folder trusted. A scheduled run
    that can't start only sends a notification.
19. **The design note is two notes.** Its first half describes an older, bigger design. Only the "Built"
    section is true.

## 4. What to change, ranked

| # | Change | Fixes | Cost |
|---|--------|-------|------|
| 1 | Pause stops the turn now. "Take over" stays and stops the turn the same way. | 3.1 | Small |
| 2 | Notice a plain-text question and wait, without using a round. | 3.3 | Small to medium |
| 3 | Typing to the lead mid-run holds the check until you say go. | 3.4 | Small |
| 4 | Watch spend during a turn. Warn near the limit, stop at it. | 3.2 | Medium |
| 5 | Count the results waiting ("3 waiting") and add a way to let the next run go without reviewing. | 3.6 | Medium |
| 6 | One set of defaults for every way in: 5 rounds, 45 minutes, $10. "Make this a loop" is the main way in. The chat card starts its loop in the same chat too. All four ways in stay. The form stays as it is, on New loop and as the card's Edit, with the templates. | 3.12 | Small to medium |
| 7 | The four fences shown together under the card's Edit, each in plain words, not merged: scope, the decisions setting, sign-off paths, the folder fence. | 3.13 | Small |
| 8 | "Keep a branch green" asks for a branch when the loop is made, or waits by default. Waiting on main stays as it is. | 3.5 | Small |
| 8b | Cue makes the commit itself, not by asking the lead. | 3.9 | Small to medium |
| 9 | Group the fifteen stop reasons on screen under five headings you can say aloud: needs your answer, out of budget, stuck, went out of bounds, broke. All fifteen stay; each shows under its heading. | 3.14 | Small |
| 10 | Send fixes says it adds a round. "More minutes" lets you choose how many. | 3.10 | Small |
| 11 | "Tests changed" stops only when tests are removed or weakened and the goal didn't ask for it. | 3.8 | Small |
| 12 | Reword the "On each PR" label to what it is ("On each new commit"), so it needs no correction beside it. | 3.7 | Small |
| 13 | Trim the design note to what's built. That drops "every 30 minutes" (3.7), among others. | 3.19 | Small |

Items 1 to 5 are bugs in the promise. Do them whichever direction you pick.

A, the picked direction, is items 1 to 7 and 9, plus the Loops page in two groups and plainer words
(section 5). Items 8, 8b and 10 to 13 are separate small fixes and are not in A's cost.

## 5. Three directions

**A. Fix and regroup in place. Picked: A, 2026-11-18.** Loops stays its own feature and its own page.

A cuts no features. Everything you can do today stays:
- all four fences (scope, the decisions setting, sign-off paths, the folder fence), shown together
  under the card's Edit, not merged;
- the templates;
- the separate run and round pages;
- "Make this a loop", and the other three ways in;
- all fifteen stop reasons, grouped on screen under five plain headings: needs your answer, out of
  budget, stuck, went out of bounds, broke.

What A does:
- It fixes the five broken things from section 3 (items 1 to 4 and 6). Pause stops the current turn.
  Spend is watched during a turn, with a warning near the limit. A question the lead asks in plain
  text is seen, and the run waits without using a round. Typing to the lead mid-run no longer sets
  off the check. One unreviewed result no longer blocks a schedule: the page counts what is waiting
  and you can let the next run go.
- "Make this a loop" is the main way in: it shows the card in that chat and the loop runs there, with
  what the chat already knows. Asking for a loop in a chat gives the same card and also starts in
  that chat. "Make this a loop" works only in a Claude chat that Cue runs on this Mac; other sessions
  use New or the chat card.
- One set of defaults, whichever way you came: 5 rounds, 45 minutes, $10. A template still fills in
  its own numbers, as today.
- The Loops page is grouped into "Needs you" (the question and its buttons right there) and
  everything else. The day strip stays above the groups.
- Plainer words on every screen.

Cost: medium, about one to one and a half weeks. This is an estimate from reading the code; nothing
was built or timed. Roughly a week for the five fixes, a few days for the defaults, the grouped page,
the stop headings and the words. It is a little less than
the first estimate (one to two weeks), because no page is folded into another and the form is not
rebuilt. Risk: low. It is still a second system next to Crew and Desk (a group of sessions run by one
lead), with its own words.

**B. A loop is a crew task that repeats.** No Loops page. Every crew task already has a lead, a review
and a result. A loop is that task with two extras: "keep going until the check passes" and "When". The
crew page is the one place; the "When" row is already there. A task that repeats shows a small tag on
its Board card (the session's card on the main screen). Results land where crew results land. It runs in the same chat, as "Make this a loop"
does today. Templates, scope and sign-off stay, under Change. Features B would drop: the Loops page
(its totals, its day strip, the one list of every loop), the page per loop, the band as a separate
block, and most of the loop words. Nothing shows the Loops page itself confuses
people, so losing the one place to see overnight work is this option's real cost. Cost: large. The runner stays, but every surface moves and
Crew gains limits and checks. "On each new commit" exists today,
under the label "On each PR": it runs when the folder's latest commit changes. A real PR trigger is
still missing and isn't part of this cost. Risk: Crew gets heavier for people who never loop, and overnight jobs
lose a home of their own.

**C. Loops only for things that repeat.** Rename to something like "Routines". A one-off "fix until
green" is just a crew task with a check; it never appears under Loops. The Loops page becomes a short
list of scheduled jobs: when each last ran, how it came out, what's waiting. A one-off still starts from "Make this a loop", in the
same chat. Templates, scope and sign-off stay, under Change. Features C would drop: one-off loops on
the Loops page (they would show only as crew tasks), the separate round pages (they fold into the
crew page), and the name Loops. Cost: medium to large. Risk: the "keep going until green" idea,
which is the engine's best part, becomes a hidden option on crew tasks and may go unused.

**Recommendation: A now, with B's direction kept open. Picked: A, 2026-11-18.** The engine is the
valuable part and it works. What hurts today is the wrapping and the moments in section 3 where it
surprises you. A fixes the five that break a promise, and it cuts no features: the fences, templates,
pages, ways in and stop reasons all stay. It also makes B cheaper later: once there is one set of
defaults and one set of plain words, moving a loop onto the crew page is less of a redesign. B and C
each give up features (listed above). C is tidy but hides the part worth keeping. Start with the five
fixes, then the single set of defaults.

## Appendix: where this came from

- Design note: `docs/cue-loops.md` (only section 8, "Built", matches the code).
- Runner: `src-tauri/src/hub/loops/runner.rs`; decisions and one-way watch: `hub/loops/loop_decisions.rs`,
  `loop_oneway.rs`; guards: `loop_outside.rs`; reviewer: `loop_review.rs`; check: `loop_check.rs`;
  schedule and "Make this a loop": `loop_sched.rs`; chat card: `loop_from_chat.rs`; spend:
  `loop_spend.rs`; quiet teammate: `loop_quiet.rs`.
- Saving and rules: `ipc/loops.rs`, `ipc/loop_folder.rs`; tables, defaults, templates:
  `db/loops.rs`.
- Screens: `ui/loops.js`; tests `loops.spec.mjs`, `loop-draft.spec.mjs`, `crew-page.spec.mjs`,
  `screens.spec.mjs`.
- Mocks: `mocks/loops-teams/` (A "a loop is one of the crew", B "a loop runs a crew", C "one place for
  work that runs without you", loop-journey, loop-from-chat, loops-board).
- Not found in code though the note mentions them: the 80% spend warning, the context hand-off, the
  30-minute trigger, steps and per-step models, "Edit as text".
