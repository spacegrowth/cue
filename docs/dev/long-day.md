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
the lead moving an item on purpose; the lead and the sessions with their memory shortened and handed off; a session dying; Cue restarted; the connection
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
- No session is told of a pause that isn't, or that it named another commit than it last did.
- The lead's chat has no more notices than things happened.
- What a session wrote is never gone.
- An item you started while it waited goes on, until its lead moves it on purpose.
- A session that runs is never said not to have woken for a message.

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
`lead.rs` or `helpers.rs`. A new row changes which day each seed plays, unless its weight is 0: then it's only in days
written out, as `reroute` and `log-stops` are. The days in `FOUND` are written out, so they stay.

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
Later it found a session told of its first stuck helper again, by name, once a second went quiet (#2125, fixed since;
its day is in `FOUND` too).

In the code it was first played on, it found these too, fixed since, their days in `FOUND` as well: Cue restarted, and a
session waiting on its helper shown as stopped, the lead's open question gone with the lead shown as stopped, and the lead
told once more that an item looks stuck, the lead shown as stopped (then as working for good once its memory was
shortened) with a question of Cue's own open in its chat, and a session on a machine away shown as stopped while its
item said working (#2174); the Desk paused, and a session told of the pause once it was over, an
answered question asked still, and Resume pressed twice told twice (#2175); an item added with the lead's question to you
open, or one of Cue's own in its chat, left new with nobody on it and no word (#2181); your message held for the
connection to a session on this Mac, never sent once Cue restarted (#2177); your words on an item sent back with every
copy in use, sent to its session at once and again with its copy (#2176); an item whose work is on another machine, started
again while that was away, begun on this Mac without it and no word (#2194); the newest item dropped and Cue restarted,
the next item given the dropped one's number (#2199); your answer with the Desk paused, its session handed off before
Resume, sent to the one handed off and lost (#2195).

A day written from what happened on a real Desk, its rule added with it: Cue's copy of a session's log on another machine
fell behind, and the session's old finished version was looked for each time it named the newer one (#2206). Cue restarted
with a machine not answering, and a message to a session at work there said it didn't wake, its lead told to hand the item
to someone else (#2203).

A finished item asked for again, and the Desk resumed with the connection to its session down: what told the session to
carry on waited for the connection, and the item said working, with nothing at work and no reason (#2209).

"Needs you" while the record says working was no fault: see the table above.

Open when this was written, by item. The short days are in `known.rs` (`OPEN`):

| Item | What you see | Short day |
| --- | --- | --- |
| #2196 | A message of yours that didn't go says so, with Send again; after about five more entries in its chat it's shown as any other | `box: file 3/0; file 4/0; ask 4/0; box-away 0/0; answer 4/0; box-back 0/0; start 4/0; talk 4/0; quiet 4/0; talk 4/0; quiet 4/0; wait 0/15` |
| #2200 | Cue restarts: the lead is told once more that build files can't be cleared on a machine | `box: two 3/0; done 3/0; done 4/0; restart 0/0; two 5/0; done 5/0; done 6/0; wait 0/2` |
| #2198 | You send an item back while its machine is away: the lead is told at once that it's stuck, with the minutes from before | `box: file 8/0; file 9/0; done 9/0; talk 9/0; wait 0/25; box-away 0/0; back 9/0; wait 0/2` |

Seen on those days too, and fixed since, with a rule of its own and its day in `FOUND`: you start a waiting item by hand, and
the lead, its memory shortened, repeats its old route, which stopped that session and queued the item again (#2197).

## What it doesn't play

Codex and Pi sessions, pull requests, and helpers that are named teammates: the days in
[desk-setups.md](desk-setups.md) go through those.
