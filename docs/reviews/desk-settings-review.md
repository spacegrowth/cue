# Why Desk settings keep breaking, and how to make them dependable

Written 5 December 2026 for item #1330, by a session that built none of it. Nothing in the repo was changed except
this report. It builds on the 2 December review (#1279, work/desk-review.md) and does not repeat it: that one said
the Desk grew too wide; this one says exactly where the width hurts in settings and landing, and what to do.

## The short answer

The settings are not badly built one by one. The trouble is that **there is no single place that answers "how does
this item land?"**. Each setting is saved on its own, and every step of landing looks up the bits it needs by itself.
So a new setting works in the steps its builder remembered and is silently ignored in the rest. All three of today's
bugs are that one failure:

- **Branch Desks (#1329).** "Put finished work on another branch" was added on 30 November. The question "has this
  landed?" was asked in about a dozen places, each of them written to look at main. The lead's close was taught the
  new branch on 1 December (#1223); the Looks right button, the "is it committed?" check, the leftover-work check and
  the copy clean-up were not. #1329 is now moving them all to one shared check, which is the right fix.
- **Batched installs (#1326).** "Run my steps together" was added for every Desk on 2 December (#1264), but only the
  half that holds items back. The half that lets them go (the half-hour timer) lived in the installer for Cue's own
  app, so on every other project items waited forever.
- **Cue-only steps on other projects.** Whether a Desk is "Cue's own" is worked out again each time from whichever
  folder that step happens to have, in about fifteen places. Give it a different folder (a copy, another machine, a
  repository kept inside Cue's folder, as in #1126) and it gets a different answer.

Fix the shape, not the next bug: **work the answer out once per item, in one place, save it on the item, and have
every step read that.** Then test that one place across the combinations, and remove the choices nobody uses.

## How I checked

- Read the settings code (how a Desk lands, named ways, the lead's proposals, the plain-words rows, the "What runs"
  tab), the 41 landing files' notes, #1326's commit, #1329's change in progress, docs/plans/desk-ways.md (#1327) and
  the 2 December review.
- Counted where settings are looked up, and what the seven Desks with saved settings on this machine actually use
  (read-only, counts only).
- Ran nothing. Where I say "risk" below I read the code and did not reproduce it.

## What the code looks like today

- **About 25 dials.** Eleven multiple-choice settings, three numbers, two step lists, up to five extra ways to land
  (four fields each), the branch for finished work, the landing machine, the start machine and its folders, the
  model, Ask me before, Away, and one hidden one (which machine runs the full test run).
- **Kept in six separate places** in Cue's settings file (how it lands, model, machines, ask-before, away, paused),
  each with its own save, its own checks and its own undo.
- **Looked up in about 50 places** across 25 files. Each place decides for itself three things: which Desk's settings
  to read (the item's Desk, the Desk of the repository the item really changed, or the Desk in view), which folder
  to judge by (the main folder, the item's copy, the holder's folder, or none), and whether to apply the item's way.
- **Changed three ways** (the Settings window, the lead's lines, the new-Desk card) and **described four ways** (the
  window's own labels, the lead's labels, the plain-words rows, the "What runs" tab).

## Root causes

### 1. No single answer to "how does this item land?"

Fifty look-ups, each making its own three choices, cannot stay in step. Examples from reading:

- Several steps look up the settings with no folder at all. With no folder, the code assumes "an ordinary
  repository", so on Cue's own Desk those steps get the ordinary defaults, not Cue's. Harmless while everything is
  saved explicitly; a risk the day it isn't.
- The answer is read live at every step, so changing a setting while an item is half way through landing means its
  check ran under the old setting and its after-steps under the new one.
- A saved combination that can't work is quietly swapped for the default when read (for example Merge in the shared
  folder becomes one commit per item). The window shows what runs, but nothing says "you saved X, this is running Y".

### 2. "Main" was built in as a fact, then made a setting

About thirty Desk files reason about "main" directly. Once the target became a choice (another branch, another
machine, another repository), every one of those became a possible bug, found one at a time by using it: #1222,
#1223, #1245 and now #1329 are all this. The same happened to "this Mac" when landing machines arrived (#1238 to
#1246).

### 3. Cue's own install is a special path beside the general one, not on top of it

There are two machines for "things that run after an item lands": the installer for Cue's own app (half-hourly,
with its own timers and screens), and the general "your steps" runner. New general features get built by copying
from the special one, and the copy misses a part (#1326), or the special one's words and rows show on other Desks
(#1126, #1238). The check for "is this Cue's own?" is spread across both.

### 4. Tests cover each setting alone, never the combinations

There are over 200 tests around landing, but each sets up one Desk by hand for one case. Nothing runs the same
simple story (finish → check → land → after-steps → Looks right → closed) across the supported combinations. Both
of today's bugs would have failed such a run on the first try: "other project + batch" and "branch + Looks right".
And nearly all landing tests use an ordinary-repository Desk or Cue's own, rarely the same test on both.

### 5. More choices than anyone uses

Of the seven Desks with saved settings here, as saved today: all that say where they work use "own copy" with "one
commit per item"; none uses the shared folder, a branch per item, Merge, Pull request, "You commit", an extra way to
land, batching, or another branch. Five of seven have their own check steps; four have their own after-steps; six
never push. So the paths that carry real work are few, and most of the combination space is untested *and* unused.
Each unused choice still costs: every new feature has to work with it, or breaks on it.

A smaller sixth thing: the words. The window and the lead each have their own label table, and they have already
drifted. Since #1326 the window calls the batch choice "Together, in a batch" while the lead is still told "When
you say install", which no longer describes what happens.

## The plan

Seven steps, in order. S is under an hour, M a few hours, L most of a day. Each is written so it can be filed as
its own item. Steps 1 to 3 are the cure; 4 to 7 keep it cured and make it simpler.

1. **One answer per item, worked out once and kept** (L). One function takes an item and returns everything about
   how it lands: whose settings apply, whether it's the app's own source, where it works, how it lands, the line
   it lands on (main or the Desk's branch), the machine, the check steps, the after-steps and when they run, the
   push rule, and its way. It's worked out when the item says done, saved on the item, and shown on its page. A
   change to settings applies to items that finish afterwards.
   *Done when:* an item's page says how it will land, and changing a setting mid-landing doesn't change that item.

2. **Every landing step reads that answer** (L, can be split by file group: finishing, copies, push and pull
   requests, other machines, the window's view). The ~50 look-ups go through step 1's answer; a small check in the
   code check fails the build if a landing file looks settings up directly or names "main" itself. #1329's shared
   "has it landed?" check becomes part of this.
   *Done when:* the check passes with no exceptions listed, and the related tests pass.

3. **One "run after landing" machine** (L). Cue's own build, install and restart become ordinary after-steps that
   only the app's own source may have, run by the same batch runner every Desk uses (#1326's), with one timer and
   one Install now. The separate installer path keeps only what is truly special: replacing the running app and
   putting the old one back if the new one doesn't start. This is step 8 of docs/plans/desk-ways.md, moved earlier.
   *Done when:* a batch on Cue's Desk and on a throwaway project's Desk run through the same code, and nothing on
   the other Desk mentions an app update.

4. **A combinations test** (M). One story, run from a table: for each supported combination of (ordinary project /
   Cue's own) × (where it works) × (how it lands) × (main / another branch) × (after-steps: none / each / batch),
   finish an item and follow it to closed, and check nothing of Cue's own shows on the ordinary project. With the
   list trimmed by step 5 this is about twenty rows. Rule from then on: a new setting isn't done until it has a
   column in this table.
   *Done when:* the table runs in the related tests, and removing #1326's or #1329's fix makes a row fail.

5. **Fewer choices** (M, needs a product decision, see below). Hide the unused ones behind "More" or remove them, so
   the supported list is what's tested. My suggestion: keep "own copy" + "one commit per item" as the path, keep
   Pull request (for other repositories) and "You commit" (for folders that aren't repositories, where it's
   automatic anyway); retire "a branch per item", "Merge" and the shared folder as choices for new Desks.
   *Done when:* a new Desk's settings offer only the kept choices, and existing Desks keep working as saved.

6. **One table of words** (S). The window, the lead and the plain rows read each setting's name and each choice's
   label from one place. Fixes the "When you say install" drift at once.
   *Done when:* a test fails if the window and the lead name a choice differently.

7. **Say so when a saved setting can't apply** (S). Where today a saved choice is quietly replaced (wrong kind of
   folder, a pair that can't go together), Settings shows one line: what was saved, what runs instead, and why.
   *Done when:* a Desk with such a pair shows the line, and the lead reads it too.

### How this sits with the ways plan (#1327)

docs/plans/desk-ways.md adds two things that multiply combinations: picking a way from the files an item changed
(its steps 3 and 4), and a batch choice per way (its step 5). Both are good ideas and both are exactly the kind of
change that has been breaking. Do its display-only steps (1, 2 and 7) whenever you like. Do its steps 3 to 6 only
after steps 1, 2 and 4 here: then "which way, and why" is just one more field in the one answer, with a column in
the table, instead of a fifty-first look-up.

### What I would not do

- Add more settings, or more places to change them, until step 4's table exists.
- Fix the next "works on Cue's Desk, not on others" bug by hand without adding its row to the table.
- Rewrite landing. Steps 1 and 2 are a re-plumbing, not a redesign: the same behaviour, read from one place.

## The numbers to watch

Two, weekly: bugs whose title has "other project", "another branch" or "another machine" in it (today: three in one
morning), and rows in the combinations table (today: none). The first should fall as the second grows.
