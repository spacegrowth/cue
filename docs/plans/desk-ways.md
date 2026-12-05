# Plan: each Desk has its own Quick and Full ways to land

Item #1327, 5 Dec 2026. Builds on docs/flexible-landing.md (the first version of named ways, #954) and on #1326
(steps after landing gathered into a batch that runs by itself half an hour after the first item waits).

## The short answer

Most of this is already built. A Desk can already hold named ways (up to six, its own plus five more), each with a
name, a sentence on when to use it, steps before landing and steps after. You can describe a way to the lead in plain
words and it works out the steps and proposes them. An item's page shows its way and lets you change it until the
item is in, and a finished item names the way it used.

What's missing is the part that makes it run by itself:

1. **Cue picks the way from the files an item changed.** Today every item lands by the default unless you or the
   lead pick one by hand.
2. **Every item shows its way in the list,** not only on its page, and says who picked it (you, the lead, or its
   files).
3. **Each way says when its steps after landing run** (as each item lands, or in the half-hourly batch from #1326).
   Today that's one choice for the whole Desk.
4. **A one-step start:** "give this Desk a Quick and a Full way", read from the project by the lead, asked of you once.
5. **A count of what landed light:** "4 landed Quick since the last Full one".

Eight build steps below, each its own item, in order. Steps 1 to 3 are the core; the rest can wait.

## What you'd see when it's done

On a backend project's Desk, Settings → Ways to land shows:

- **Full** (default): before it lands: build the backend, deploy to staging, run the checks. After: nothing.
- **Quick**: use when only `web/**` or `docs/**` changed. Before it lands: deploy to local. After: nothing.

An item that changed only `web/` files finishes, Cue sees every file matches Quick's rule, and the row in the item
list reads `Quick · by its files`. An item that also touched `api/` lands Full. You can still open the tag and pick
the other way any time before it's in; your pick always wins.

## What exists today (the code, mapped)

### Where a way is kept

- `src-tauri/src/desk/ways.rs`: the `Way` (name, when, check_steps, after_steps), its limits (`WAYS_MAX` 5,
  `NAME_MAX` 24, `WHEN_MAX` 300), reading and saving them.
- Stored in config.json next to the Desk's own landing setting, `project.lands.<project>`:
  - `ways`: the list of extra ways, each `{ name, when, check_steps, after_steps }`;
  - `way_name`: the Desk's own way's name ("Standard" when left out);
  - `way_default`: the way items use unless one is picked ("" = the Desk's own).
- The Desk's own way is not in `ways`: its steps are the Desk's `check_steps` / `after_steps`, edited on the
  "Tests and checks" and "When it's done" tabs. `Lands::ways_json` lists it first with `"base": true` for the window.
- `Lands::for_way(way)` gives the setting an item on that way lands by: that way's check and after-steps, everything
  else (where it works, how it lands, push, when after-steps run) the Desk's. A way with no steps before lands
  "not checked"; with none after, it's done once it's on main.
- Each item keeps its way in `DeskItem::way` ("" = the default at the moment it lands). Once it's checked,
  `finish.way` keeps the name it landed by (`Hub::finish_way`, desk/hub/turn/way.rs), shown as `landed_way`.

### The lead's lines

All in `src-tauri/src/desk/ways.rs`, parsed from desk/parse/work.rs, handled in desk/hub/turn/said.rs:

- `WAY: #<id> -> <name>` picks an item's way (`parse_pick` → `Line::Way` → `set_way` in desk/hub/turn/way.rs).
  `default` puts it back. Refused once the item is being checked, landed, with you to check or done (`too_late`).
- `ITEM: … | way: <name>` names a way when filing (parse.rs, `Line::Item.way`).
- `LANDS: way <Name> -> add | when: … | before: a ;; b | after: c ;; d | why: …`, `-> remove`, `-> default`
  (`parse_lands` → `Line::LandsWay` → `ways::propose`). Saved at once with Undo, unless the way deploys: then a
  Yes / No card, saved only on your yes (`sends_off` / `way_deploys` in desk/hub/lead/lands.rs).
- The lead reads the ways in its `<desk>` block (`ways::lead_line`, under `lands_lead::lead_line`), and its rules in
  `src-tauri/src/desk/lead_skills/landing.md` (never pick a way lighter than the default unless you said so or the
  way's "when" plainly fits; say which way in the reply).

### How a way runs

- Before landing: `land_check_run` (desk/hub/landing/land_check.rs) calls `finish_way`, then
  `lands::check_of_way` → the way's steps in a clean copy of main plus the item, or "not checked".
  `land_scripts_missing` sends it back first if a step needs a script main doesn't have (#1128).
- After landing: `lands_of_way` in desk/hub/landing/lands_on.rs and finish.rs. With the Desk set to "Together, in a
  batch" (`after_when = queue`), the item waits under Waiting to install; `steps_queue.rs` `steps_run` groups waiting
  items by (folder, way) and runs each group's steps once.
- #1326 (in progress) adds `steps_due`: a Desk's batch runs by itself half an hour after its first item waited, or at
  once on Install now / the lead's `INSTALL: main`. The window counts down ("runs together at 14:30").

### In the window

- Settings → Ways to land tab: `ldwPane` in `ui/lands.js` (own way's name, each extra way's name, when, steps before
  and after, Make default, Remove, Add a way).
- Item page header: `deskWayTag` in `ui/desk/c.js`, a menu of the ways until it's in, then just the name; shown only
  when the Desk has more than one way.
- A finished item's commit line: "Quick · Committed 1a2b3c" (`ui/desk/commit.js`).
- What runs: `ui/lands.js` lists each way's steps before and after.

### A hidden way that already exists

`Hub::runs_nothing` (desk/hub/landing/main_line.rs) already looks at the files an item changed: on Cue's own Desk,
an item that changed nothing that goes into the app skips the install. That's a file rule in all but name; step 8
folds it in.

## What's missing, and how each piece works

### Picking by files (the main gap)

A way gets one more field: **"Use when only these files change"**, a short list of patterns (`docs/**`, `web/**`,
`*.md`). Plain patterns only, no other conditions (flexible-landing.md: a rule language is a script and belongs in a
step).

When an item finishes, before its check, Cue settles its way, first that applies wins:

1. **You picked one** (on its page, or "land #12 quick" to the lead). Always wins.
2. **Its files.** Cue lists the files the item changed (the same list `runs_nothing` uses,
   `desk_change_sources`). The first way, in the order Settings lists them, whose patterns cover every one of those
   files, wins. A way with no patterns never matches by files.
3. **The lead named one** when filing or later.
4. **The Desk's default.**

So the rule is settled by Cue on the real change, the same every time; the lead's pick is a suggestion until then.
No file at all (nothing changed) → the default.

This needs Cue to remember who picked: a new `way_by` on the item (`you`, `lead`, or empty), set in `set_way` from
where it came (`desk_item_way` = you, `WAY:` / `ITEM: | way:` = lead). At finish, a new `settle_way` in
desk/hub/turn/way.rs does the order above, writes `it.way`, and keeps `finish.way_why` = `you` / `files` / `lead` /
`default` for the tag.

The guard stays: a lighter way never looks like a full one. The tag says Quick and why.

### The tag on every item

- Item list rows (ui/desk/c.js rows, the Desk's item list) get the same tag as the page header: `Quick`, plain text
  like the machine tags (no border, no fill). On a Desk with one way, nothing.
- Before it finishes it shows the way it's set to, quiet: `Quick?` would be noise, so just the name, and "by the
  lead" on the page header's menu.
- Once settled: `Quick · by its files`, `Full · you picked`, `Quick · the lead picked`, or just `Full` for the
  default.

### When each way's steps after landing run

`after_when` (each / batch) moves from the Desk onto each way, the Desk's own way keeping today's setting. Quick could
run its local deploy as each item lands while Full gathers its deploy into #1326's half-hourly batch.

`steps_run` already groups by way, so a batch holding Quick and Full items runs each group's steps once, Full's
after Quick's. Each way's countdown is its own first item plus half an hour (`steps_due` keyed by Desk and way).
A way that deploys and moves from each to batch (or back) is asked of you, as the Desk-wide change is today.

### Starting a Desk with Quick and Full

A Desk with only its own way shows, on the Ways to land tab, **"Set up Quick and Full"**. It sends the lead a message;
the lead reads the project (package scripts, Makefile, CI, deploy scripts) and proposes both in one Yes / No card:
the Desk's own way renamed Full with the heaviest steps it finds, Quick with the light ones and file patterns for the
parts that don't need them. Nothing is saved before your yes. The same works by telling the lead in plain words.

This is two `LANDS: way` lines plus a rename. The card today asks one change at a time; it needs to hold the pair
as one question.

### Trying a way before saving

A new way's steps before landing run once on main as it is now, so a typo shows before an item depends on it.
Steps after landing are never tried (they could really deploy); the card says "not tried, runs once an item lands".
Left for later.

### Counting light landings

On the Desk's band: "4 landed Quick since the last Full one". A Quick item doesn't run Full's checks; the next Full
landing is the safety net. Counted from `finish.way` on done items, reset by a landing on the default way. Shown only
on a Desk with more than one way. Left for later.

## Settings, as it will look

Ways to land tab, one card per way, in the order that decides file rules (drag to reorder, or up/down):

- Name · Default / Make default · Remove
- When to use it (one sentence, read by the lead)
- **Use when only these files change** (new): patterns, one per line, empty = never by files
- Before it lands: steps
- Once it's on main: steps, and **When do they run?** As each item lands / Together, in a batch (new, per way)

The Desk's own way keeps its steps on Tests and checks and When it's done, as now; it gets the files field and its
own when-do-they-run on this tab too. Pushes, where items work and how they land stay one setting for the Desk.

## What to avoid (from flexible-landing.md, still true)

- Ways built on other ways. Each way owns its steps.
- A way changing where an item works, how it lands, or the push.
- The lead quietly picking a lighter way. It may suggest; files and you decide; the tag shows it.
- Rules past file patterns.
- More than a handful of ways (the cap stays five besides the Desk's own).

## Build steps, in order

Each is sized S (under an hour), M (a few hours), L (most of a day), and written to be filed as its own item.

1. **Every item shows its way in the item list** (S). Rows on a Desk with more than one way show the way's name as a
   plain tag, as the page header does. Files: ui/desk/c.js (row), its UI spec. Done when a Desk with Quick and Full
   shows the name on each row and a one-way Desk shows nothing.

2. **Cue remembers who picked an item's way** (S). New `way_by` on `DeskItem` (you / lead / empty), set by
   `desk_item_way` and the lead's `WAY:` / `ITEM: | way:`; kept in the store and db. The page header's menu says
   "picked by the lead" under the lead's pick. Files: desk/model.rs, desk/hub/turn/way.rs, db, ui/desk/c.js. Done
   when the tag's menu tells your pick from the lead's.

3. **A way can say which files it's for** (M). New `files` on `Way` (patterns, at most 20, each at most 100 letters),
   saved and checked in ways.rs, the "Use when only these files change" box on the Ways to land tab, `| files: a ;; b`
   on `LANDS: way … -> add`, listed in the lead's `<desk>` block. Nothing picks by it yet. Done when you can set and
   save patterns from Settings and from the lead.

4. **Cue picks the way from the files an item changed** (M). `settle_way` at the start of `land_check_run`: you >
   files > lead > default, as above; `finish.way_why` kept; the tag reads "Quick · by its files". Uses the files
   `runs_nothing` reads. Tests: an item touching only matched files lands by that way; one file outside → default;
   your pick wins over files; the lead's pick loses to files. Done when an item that changed only docs lands Quick by
   itself and says so.

5. **Each way says when its steps after landing run** (M, after #1326 lands). `after_when` per way (own way keeps the
   Desk's), `steps_due` keyed by Desk and way, the choice on each way's card, asked of you for a way that deploys.
   Done when Quick runs as each item lands while Full waits for the batch, on one Desk.

6. **"Set up Quick and Full" in one yes** (M). The button on a one-way Desk's Ways to land tab, the lead's
   instructions in lead_skills/landing.md, and the Yes / No card holding a rename plus a new way as one question.
   Done when one tap and one yes leave the Desk with Full (default) and Quick with file patterns.

7. **"N landed Quick since the last Full one" on the Desk** (S). Counted from done items' `finish.way`. Done when it
   shows after a light landing and clears after a default one.

8. **Cue's own "nothing in the app changed" becomes a way** (L, optional). `runs_nothing` on Cue's own Desk becomes a
   way with file patterns for everything outside the app, so the hidden skip shows as a tag like any other. Only once
   4 has run for a while. Done when Cue's own Desk has no hidden install skip left and its items say which way they
   took.

Trying a way's steps before saving is left out of this list; it can be filed later if typos in steps turn out to bite.

## Open questions

- When two ways' file patterns both cover an item, the first in the list wins. Is list order right, or should the
  lighter one (fewer steps) win?
- Should an item whose files match Quick still wait for your yes before landing light, the first few times? This plan
  says no: the tag tells you, and you can switch it before it's in.
