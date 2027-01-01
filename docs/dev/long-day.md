# A long day on a Desk

Short tests each look at one thing. Some faults only show when a day is long and mixed: a helper goes quiet, then Cue
restarts, then you write to the lead (#2128). This test plays such days, by chance, and after every step holds what Cue
shows to rules that must always be true. It is in `src-tauri/src/testing/tests/desk_setups/long_day/`, in tests only: the
app you install has none of it, and it collects, saves and sends nothing.

## What a day is

One Desk, its lead, and sessions, all made up, on a clock that runs fast: about five hours of Desk time in some seconds.
A seeded dice picks each next step among those that can happen as things stand. The steps, with how often each is picked,
are the table in `steps.rs`: things asked for (one, two at once, the same again), added on the Desk, answered, sent
back, dropped, paused and taken back; work written, finished, failing the project's check, on a file every item changes;
questions, permissions, and you writing to a session directly; helpers started, reporting, stopped, replaced, gone quiet;
the lead and the sessions with their memory shortened and handed off; a session dying; Cue restarted; the connection
dropped, the other machine away, and both back; Away, and the whole Desk stopped.

A day is played in one of three places, by its seed: `here` (all on this Mac), `check` (the project has a check of its
own) and `box` (sessions on this Mac and another machine, a stand-in for one).

**The same seed plays the same day**, as long as the steps and the code are the same: each run prints its seeds. What Cue does
at one and the same moment may come in either order, so play a fault that hangs on that twice. A day that breaks a rule is
cut down to the fewest steps that still break the same rule, and those are printed, ready to play again.

## Running it

| What | How |
| --- | --- |
| The short run: one fixed day in each place, and the days that found something before | `cd src-tauri && cargo test --lib -- desk_setups::long_day`; it's in the full run on main too |
| The long run: new seeds for that many minutes | `scripts/test-long-day.sh 15` (the release checks run this) |
| Certain seeds again | `scripts/test-long-day.sh --seed 12,13` |
| One day written down, each step and each message sent shown | `scripts/test-long-day.sh --play "here: file 1/0; restart 0/0; wait 0/20"` |

A step is written `name on/with`: the item it's about, by the order you asked for it (0: none), and what varies it (for
`wait`, the minutes). `CUE_DAY_STEPS` sets how long a day is (200 steps), `CUE_DAY_SHRINK_SECS` how long cutting one down may
take (300), and `CUE_DAY_KNOWN=0` counts the known faults as new.

It uses one processor core or so and the disk of a small test project, never real data, a real machine or a model.

## The rules (`rules.rs`)

- Nobody is told the same thing again with nothing new about it.
- One message of yours never becomes the same item twice.
- An item's number is never given to another.
- What the Desk shows is what Cue's record says, or differs only where that's meant (below).
- An item that says it needs you has something for you to answer.
- A message you send reaches its session once, or Cue says why not.
- Nothing says working with nothing running, and nothing at work is shown as stopped.
- A stopped helper isn't counted.
- A finished item lands, or says what it waits for.
- A question you answered doesn't come back; one you haven't is there to answer.
- No item sits with nobody on it and no reason.
- No session is told of a pause that isn't.
- The lead's chat has no more notices than things happened.
- What a session wrote is never gone.

### Where what's shown may differ from the record

Cue's record keeps how far an item is in its work. Three of the states the Desk shows are worked out each time it's
drawn, and never kept (`DeskItem::state`, desk/model.rs), so the record says something else, and that's meant:

| Shown | The record says | Only when |
| --- | --- | --- |
| Needs you | working | its session ended its turn on a question for you |
| Needs you | new, queued, working or finishing | a permission of its session's, or its lead's question about it, is open |
| Needs you | finishing | a step of its landing stopped and says what it asks |
| Needs a resume | working | its session ended, or sits at its prompt having said nothing |
| Paused | working, finishing or queued | you, its lead or the whole Desk paused it |

Each holds only while what it names is so: once the question is answered or withdrawn, or the step has moved on, an item
that still says it needs you is a fault. The table `MEANT` in `rules.rs` holds this. Any other difference is a fault, and
so is "needs you" with nothing asked.

## Adding a rule

1. Write a function in `rules.rs`: it gets what Cue shows (`Seen`) and what really happened (`Truth`), and returns each thing
   that's wrong in plain words. For something that may be so for a moment, ask `Truth::minutes` how long it has been.
2. Put it in `RULES`, with a name.
3. In `rules_tests.rs`, show it a moment that breaks it and the same moment put right. A rule that can't fail proves nothing.
4. Play some days: `scripts/test-long-day.sh 15`. What it finds at first is often the made-up people being wrong: play the
   short steps and read who was told what before calling it a fault.

A new kind of step is a row in `steps.rs`, when it can happen in `look.rs` (`may`), and what it does in `play.rs`,
`lead.rs` or `helpers.rs`. A new row changes which day each seed plays; the days in `FOUND` are written out, so they stay.

## When it finds a fault

File it with its seed and its short steps. Until it's fixed, give it rows of its own in `known.rs`, by its item (an item
with several faults has each on its own line) and with words that tell it from others of the same rule: it's printed as
known, doesn't fail the day, and the day goes on, so a new fault behind it is still found. The long run plays each open
fault's own short day first and says when one is gone.

Whoever fixes a fault, and nobody else, does this once its short day passes:

1. Take its lines out of `known.rs` (its name, its `OPEN` day, its `KNOWN` rows) and its row out of the table below.
2. Add its short day to `FOUND` in `long_day/mod.rs`, where it's played in every run from then on.

## What it has found

In the code before their fixes, it finds both by itself: the notice that a helper is stuck, said every minute for ever
(#2125), and the same message filed twice after the lead's memory was shortened (#2127). Their short days are in `FOUND`.

In the code it was first played on, it found these too, fixed since, their days in `FOUND` as well: Cue restarted, and a
session waiting on its helper shown as stopped, the lead's open question gone with the lead shown as stopped, and the lead
told once more that an item looks stuck (#2174); the Desk paused, and a session told of the pause once it was over, an
answered question asked still, and Resume pressed twice told twice (#2175); an item added with the lead's question to you
open, or one of Cue's own in its chat, left new with nobody on it and no word (#2181); your message held for the
connection to a session on this Mac, never sent once Cue restarted (#2177).

"Needs you" while the record says working was no fault: see the table above.

Open when this was written, by item. The short days are in `known.rs` (`OPEN`):

| Item | What you see | Short day |
| --- | --- | --- |
| #2176 | You send an item back with every copy in use: your words go to its session at once, and again when a copy is free (or, the Desk paused and the connection down, as it resumes) | `here: file 2/0; done 2/0; file 4/0; file 6/0; file 8/0; back 2/0; done 4/0; quiet 2/0; wait 0/2` |
| #2199 | The newest item is dropped and Cue restarts: the next item gets the dropped one's number | `here: file 1/0; drop 1/0; restart 0/0; file 2/0` |
| #2196 | A message of yours that didn't go says so, with Send again; after about five more entries in its chat it's shown as any other | `box: file 3/0; file 4/0; ask 4/0; box-away 0/0; answer 4/0; box-back 0/0; start 4/0; talk 4/0; quiet 4/0; talk 4/0; quiet 4/0; wait 0/15` |
| #2200 | Cue restarts: the lead is told once more that build files can't be cleared on a machine | `box: two 3/0; done 3/0; done 4/0; restart 0/0; two 5/0; done 5/0; done 6/0; wait 0/2` |
| #2198 | You send an item back while its machine is away: the lead is told at once that it's stuck, with the minutes from before | `box: file 8/0; file 9/0; done 9/0; talk 9/0; wait 0/25; box-away 0/0; back 9/0; wait 0/2` |
| #2174 | Cue restarts while it asks you something itself in the lead's chat (an old copy to remove): the lead shows as stopped until you write to it, and as working for good once its memory is shortened | `box: file 3/0; file 4/0; done 4/0; right 4/0; wait 0/30; restart 0/0; lead-compacts 0/0; wait 0/10` |
| #2195 | You answer an item's question with the Desk paused, and its session is handed off before the Desk resumes: your answer never gets to anyone | `here: file 1/0; ask 1/0; stop 0/0; answer 1/0; hands-off 1/0; go 0/0; wait 0/15` |
| #2174 | Cue restarts while a machine is away: a session there shows as stopped and its item as working, with nothing saying the machine is away | `box: file 4/0; file 5/0; box-away 0/0; restart 0/0; wait 0/5` |
| #2125 | A session told that one helper is stuck has a second one go quiet: it's told of the first again, by name | `here: file 2/0; helper 2/9; wait 0/18; helper 2/22; wait 0/24; helper-stops 2/33; wait 0/34` |
| #2194 | An item moved off a session on another machine is started again while that machine is away: it starts here without the work done there, and nothing says so | `box: file 9/0; file 11/25; start 11/0; write 11/25; wait 0/12; lead-compacts 0/10; box-away 0/0; start 11/0; wait 0/3` |

Seen on those days too, with no rule that covers it, so it has no lines in `known.rs`: you start a waiting item by hand, and
the lead, its memory shortened, repeats its old route, which stops that session and queues the item again (#2197).

## What it doesn't play

Codex and Pi sessions, pull requests, and helpers that are named teammates: the days in
[desk-setups.md](desk-setups.md) go through those.
