# More than one way to land on a Desk

Written 2026-11-28 for #954. A recommendation only: nothing is built. It was written after reading how landing works
today (`src-tauri/src/desk/lands.rs`, `docs/landing-to-check-flow.md`, and the Desk settings as #943 left them).

## The short answer

Give each Desk a short list of **named ways to land**. Each way is small: a name, one line saying when to use it,
its steps before landing and its steps after landing. One way is the default. Every item lands by exactly one way,
and the item shows which.

Build it in that order: the list first, picked by hand. Rules like "docs only → Quick" come second. A fixed
Quick/Full pair and "let one script decide" are both worse, for reasons below.

## What landing is today

A Desk has one setting. It says where an item works, how it reaches main, the check before landing (your own steps),
what runs after landing (your own steps), whether it's sent to GitHub, and a few more. Every item on the Desk goes
through the same check and the same steps after.

There is already one exception, written into the code: an item that changed nothing the app runs (mocks, notes,
plans) skips the install and goes to check at once. That is a quick way to land in all but name. Nobody can see it
in settings, change it, or add a second one. Named ways turn that hidden special case into something you own.

## What a way is, and what it is not

A way holds only the two things that really differ between "quick" and "full":

- the steps that run before the item reaches main (the check)
- the steps that run once it is on main (build, deploy, restart, whatever the project needs)

Everything else stays one setting for the whole Desk: where an item works, one commit or a merge or a pull request,
sending to GitHub, the crew choices, how many items at once. Those are decided when an item starts, or are about
the Desk and not the item, so letting each way change them would make ways hard to reason about for no gain.

So "Quick" is a way with no check and nothing after. "Full" is today's setting, unchanged. "Medium" is a copy of
Full with the slow step taken out. "Deploy" is Full plus a deploy step after landing.

### What you type into one

You write prose. Cue keeps commands. Both are there, and the prose comes first.

1. You describe the way in plain words: "Quick: for notes and small text fixes, skip the tests, don't build."
2. Cue reads the project (its scripts, its test setup, what the other ways already run) and works out the steps.
3. It shows you those steps and tries them once, so a wrong command is caught here and not on a real item.
4. You say yes. The steps are saved next to your words, and the same steps run every time after.

To change a way you change its words and Cue proposes the steps again. You can also open the steps and edit a line
by hand, but you never have to.

What gets worked out once is the steps. What is not done is working them out again on every item: then the same way
could run different things on two days, and "checked" would stop meaning anything. Figured out once, shown to you,
then fixed, gives you prose to write and the same result every time.

A saved way then has four parts:

- **Name**: "Quick".
- **When to use it**: one plain sentence, "Notes and small text fixes." This is the only prose. It is there for you
  and for the lead to read; Cue runs nothing from it.
- **Before it goes in**: commands, one per line, exactly as the Desk's check takes them today. A line can start
  with a name in square brackets.
- **After it's in**: commands, one per line, the same.

For example, on a web project:

```
Quick     When: notes and small text fixes
          Before: (nothing)
          After:  (nothing)

Full      When: anything that changes how it works   (default)
          Before: [Lint] npm run lint
                  [Tests] npm test
          After:  [Build] npm run build

Deploy    When: it should go live now
          Before: [Lint] npm run lint
                  [Tests] npm test
          After:  [Build] npm run build
                  [Go live] ./scripts/deploy.sh
```

If a project changes so a saved step stops working (a script renamed, say), the step fails, and Cue can offer new
steps from the same words instead of leaving you to fix the command.

Later, if a step truly needs judgment ("read the change and make sure no customer text is left in English"), a way
could hold a step a session carries out. It should be marked as that kind on the item, so it never reads as a
check that passed mechanically. Not in the first version.

## Why this and not the simpler options

**One setup whose own script decides.** You can do this today: make the check a script that looks at what changed
and skips the slow parts. It costs nothing to build, and it is fine for a project where the choice is always
mechanical. But the choice lives where Cue can't see it. The item can't say how it landed, you can't say "land this
one quick", the lead can't tell you what will run, and a step that was skipped looks the same as one that passed.
That last one is the real problem: you lose the ability to trust the word "checked".

**A fixed Quick/Full pair.** Easier to explain, and almost the same work to build as a list. But you already expect
a medium and a deploy, and each project's "quick" skips different things. A pair would be rebuilt as a list within
weeks.

**Named ways.** A little more to build and one more thing to look at in settings. In return the choice is visible
on every item, changeable per item, and can grow without Cue changing.

## How an item gets its way

In this order, the first that applies wins:

1. **You said so.** On the item, or in words to the lead ("land #12 quick"). Always wins.
2. **A rule matched.** Second version. A rule is a way's own line: "use this when only these files changed", for
   example `docs/**`. Cue checks it against the files the item really changed, at the moment it finishes. Cue
   decides it, not the lead, so it is the same every time.
3. **The lead named one when filing the item.** It is a suggestion you can see on the item and change until it
   lands.
4. **The Desk's default.**

The way is settled when the item finishes, not when it is filed. What an item ends up touching is often not what
its title promised, and the decision should rest on the real change.

Two guards worth having from the start:

- The item always says how it landed: "Landed · Quick, not checked". A lighter way must never look like a full one.
- A way that deploys or releases is still stopped by "Ask me before". Picking a way never switches that off.

## What changes in settings and in New Desk

**Settings.** The "Tests and checks" and "When it's done" tabs today each hold one list of steps. They become one
tab, "Ways to land": a row per way with its name, when it's used, and its steps before and after. One is marked as
the default. "Add a way" starts as a copy of an existing one, since most ways are another way with a step or two
removed. What you tell sessions about tests stays where it is, one choice for the Desk.

**New Desk.** Nothing new to answer. A new Desk starts with one way, holding whatever it would have had today.
Asking "which ways do you want?" before the first item has landed is asking too early; ways get added once you feel
the default is too slow or too thin.

**By telling the lead.** "Add a quick way for this Desk that skips the tests." The lead proposes it, you see what it
would save, and only your yes saves it. This is how the lead already proposes changes to the landing setting, so it
is not a new mechanism.

## What to avoid

- **Ways built on other ways** ("Medium is Full without step 3"). Change Full and Medium quietly changes too. Each
  way owns its whole list; copying is how you start one.
- **A way that changes where items work or how they reach main.** Covered above.
- **The lead making up a way, or picking a lighter one silently.** It may suggest; the item shows it.
- **A rule language.** "These files" is enough. "If the diff is under 40 lines and it is Friday" is a script, and
  belongs inside a step.
- **Many ways.** Past four or five nobody remembers what each skips. Settings should push back, softly.
- **Treating a later, grouped deploy as a way to land.** "Deploy the last ten items together" is not something one
  item does when it lands. A way with a deploy step covers "this item goes live now". The grouped kind is a
  separate thing to design if you need it, closer to how Cue's own install collects several items.

## Trade-offs to know about

- Items that landed Quick have run nothing. The safety net is the next Full landing, or a run of all the tests after
  landing as Cue's own project already does. On a Desk with no such net, a week of Quick landings can hide a break.
  Worth showing on the Desk: "5 landed without a check since the last full one".
- One more decision per item. The default and, later, rules should make that decision for almost every item; if you
  find yourself picking by hand often, the default is wrong.
- Items still land one at a time, in order. A Quick item behind a slow Full one waits for it. Letting it jump the
  line is possible later but is not part of this.

## Smallest first version

1. A Desk can hold several ways: name, when to use it, steps before, steps after. Today's setting becomes its one
   way, so nothing changes for a Desk that never adds another. You add a way by describing it in plain words; Cue
   works out the steps, tries them and saves them on your yes.
2. One is the default.
3. You pick a way on an item, any time before it lands, or by telling the lead. The lead can name one when filing.
4. The item shows its way while it waits and after it lands.

Left for later, in this order: rules by files changed (and folding today's hidden "nothing the app runs changed"
case into one); the count of unchecked landings; a grouped deploy.

## What the first version has (built 2026-11-29)

- Desk settings have a "Ways to land" tab. The Desk's own setup is its first way, named "Standard" until you rename
  it; its steps are still the ones on "Tests and checks" and "When it's done". Up to five more can be added, each
  with a name, when to use it, steps before and steps after. One is the default.
- An item's page shows its way once the Desk has more than one, and you can change it there until it is in. A
  finished item names the way it used.
- The lead reads the ways, can pick one for an item, and can propose adding, changing, removing or defaulting a way
  from your plain words. Only your yes saves it.

Not in it: trying a new way's steps before saving (steps after could really deploy), rules by files changed, the
count of unchecked ones, and the way shown on rows in the item list.
