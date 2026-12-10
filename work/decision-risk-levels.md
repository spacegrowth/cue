# What makes a decision High, Medium or Low risk (#1563)

Your words, which this starts from:

> "A high is something that is irreversible decision. Or like something which is very hard to go back because you
> have to be spending so much money"

So risk is one question: **if this call turns out wrong, what does it cost to go back?** Cost means your time,
money, tokens, and anything that has already left the Mac and can't be called back.

It is not about whether the call's item has landed, and not about what kind of call it is. A landed change that one
small item can put back is Low. A one-line call that publishes something is High.

## The three levels

**High: can't be undone, or going back costs a lot.**
Either the step can't be taken back at all, or taking it back costs more than about a day of work or real money.

- It does, or allows, a step that leaves the Mac for good: a push to the public main line, a release, a publish, a
  delete of files or data, something sent to other people, money spent.
- It decides what goes out with such a step (what text a public pull request carries, what a release includes).
- It decides when such a step may go ahead without asking you again.
- It changes saved data in a way the old data can't come back from.
- A lot is built on it: three or more landed items would have to be redone.

**Medium: can be undone, but it costs real rework.**
Going back is possible and safe, but it takes an hour or more of a session, or touches more than one item.

- It sets what a whole item is (a change to its "done when"): going back means building that item again.
- One or two other items are built on it, or a plan that later items follow.
- It sets a place or format that other things now write to or read (where a setting lives, a line sessions write).
- It changes how work reaches GitHub or another machine, short of the one-way steps above.

**Low: one small change puts it back.**
Wording, placement, a default number, a key, what a row shows. Something left out (adding it later redoes nothing).
How the work was done (folders, tests, copies, files). Anything on mocks. Anything on an item that hasn't landed.

Two rules on top:

1. **Risk moves.** A call is Low while its item is unbuilt, and rises as things are built on it or as it goes out.
   Cue should work the level out fresh each time the list is drawn, as it does today.
2. **When unsure, pick the higher level.** A wrong High costs you a glance. A wrong Low hides the one that matters.

## What Cue can read for each level

High, any one of:

- The call's own words, or its item's held steps, match your "Ask me before" kinds (push to main, release, delete).
  Cue already reads commands for these.
- The call is about what a push, pull request, release or message contains, or about when a held step counts as
  answered ("a yes for a push", "private words", "without asking").
- Its item changed the saved-data layout (the database's layout file is among the item's changed files).
- Three or more landed items are built on its item.

Medium, any one of:

- The call is a change to an item's "done when".
- One or two landed or working items are built on its item (queued after it, built from its pick, split from it), or
  its item is a plan or a pick that a build followed.
- Its item touched how items land (the landing and pull-request code) or the lines sessions write to Cue.
- Its item is large: 25 or more files changed.

Low: everything else.

Two gaps in what Cue records today, found while classifying:

- **"Built on it" is under-recorded.** The Inbox build (#1513) shows nothing built on it, yet five later items
  (#1514, #1521, #1523, #1528, #1532) plainly were. They were filed fresh, not queued after it. A fair stand-in:
  later items that changed the same files.
- **Cue doesn't record which items are in a release.** It can work it out (is the item's commit inside the latest
  release tag), and it does record that an item was pushed.

## The last two days of Desk decisions, classified

152 decisions, from 7 December 17:58 to 9 December 17:27. Of them 80 are key calls and 72 are housekeeping.

| Level  | Today's rule (#1559) | By cost to go back |
| ------ | -------------------- | ------------------ |
| High   | 44                   | 2                  |
| Medium | 2                    | 10                 |
| Low    | 106                  | 140                |

Today's rule tags a call High when its item has landed and isn't checked yet. That made 44 Highs, and almost all are
things like "the smallest time shown is 1m, never seconds" (#1543) or "Limits is its own page under Crew" (#1551).
Each is one small change to put back. A list with 44 red tags tells you nothing.

**The 2 Highs**

- #1552: "A quote can turn a message into a yes for a push, release or delete only if nothing like don't or wait
  comes just before the quoted words." It decides when a one-way step goes ahead without asking you again. If it's
  wrong, the cost is a release or a delete you didn't mean.
- #1538: "The pull request's text still includes the item's Done when line, and it is checked for private words."
  That text goes to a public place on every pull request. What's out can't be taken back.

**The 10 Mediums**

- #1559: its "done when" was changed to "risk by kind of call" while it was at work (now replaced by this write-up).
- #1553, twice: "done when" changed to editing in place, then to "both". Going back rebuilds a 16-file feature.
- #1552: "done when" widened to every "only you" check on the lead's lines.
- #1550: "done when" changed so the install wait is a per-Desk setting.
- #1537: the plan adds "GitHub's merge queue" as a new choice beside "A pull request". Four builds followed it.
- #1537: Cue keeps pushing the branch and opening the pull request, not the session as you dictated.
- #1541: with the merge queue, a Desk's own check doesn't run on this Mac; GitHub tests it.
- #1548: the list of rebuilt files lives in each project's own file, not in a Desk setting.
- #1513: a session sends you a message by writing an `INBOX:` line, capped at 3 a turn. Five items now rely on it.

Five of these ten are filed as housekeeping today, so they sit behind "Show all". Housekeeping isn't the same as
cheap to go back on: the "done when" changes are filed that way, and they are the costliest ordinary calls.

**The 140 Lows**, a few to show the range

- Landed, not checked, nothing built on them: the wait-time wording (#1543), the Read tab's link click and plain
  paste (#1553), the Gmail-style Inbox rules (#1528), the loop pin rules (#1516).
- Left out on purpose: no Enter and Esc keys on an Inbox permission (#1513), only markdown files are editable (#1553).
- How the work was done: test files, scratch copies, which session got what, one page on the canvas.
- One that is Low only because of a safety step: #1513 reset another session's unsaved edit to a file, after saving
  it as a patch. Without the patch that would have been High.

**What's missing from the list.** Nothing truly irreversible showed up as a decision in these two days, because Cue
holds pushes, releases and deletes and asks you. But the yes you give to those is the most irreversible call on the
Desk, and it isn't in the Decisions list at all. Neither is the Desk's standing choice to push each landed item to
GitHub (nearly every landed item in these two days was pushed).

## What #1559 should change

1. **Replace the rule.** Drop "landed = High". Use the signals above: one-way steps and what they carry, saved-data
   changes and many items built on it for High; "done when" changes, a few items built on it, landing and
   session-line changes and large items for Medium; the rest Low.
2. **Housekeeping no longer means Low.** A "done when" change is Medium even when it's filed as housekeeping, and a
   Medium or High call never hides behind "Show all".
3. **Say why on the row.** Next to the tag, a few plain words for the reason: "decides when a release goes ahead",
   "5 items built on it", "changes what the item is". A bare colour can't be checked; a reason can.
4. **Undo's preview states the cost.** For High it says plainly what can't come back ("already public: Undo changes
   what happens from now on, not what went out"). For Medium it names the items to redo, as it does now.
5. **Add the one-way yeses.** Each push, release or delete you allowed shows as a High row with no Undo, marked
   "can't be undone". The decision record already has a place for this; nothing sets it yet.
6. **Count "built on it" better**: also count later landed items that changed the same files.
7. **Keep as built:** the time on each row, the Sort switch, "Riskiest first", the "After it:" line, the preview
   before Undo.

Later, not for #1559: when a call's words are the only signal (the two Highs above were found by reading them), the
session that writes the call could state the level itself, the way it marks housekeeping today, with Cue raising it
when its own signals say higher.
