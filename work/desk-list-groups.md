# The Desk list's groups: a simpler setup (#1579)

You said: "if they're waiting for a room they are sitting up next right if they need waiting for a working copy they
are up next right".

Yes. And that is already what the list does: an item that hasn't started, whatever it waits for (room on a machine,
a working folder, a slot, another item, its session, the lead), sits in Up next. The mix-up is the "Not at work"
group. It doesn't hold waiting items. It holds items a session already has, at any moment that session isn't
typing. So items hop between Working and Not at work all day, and the group reads like a second queue. Nobody asked
for it.

## The proposal in one breath

Drop "Not at work". Fold "Waiting to install" into Landing. Rename the two "on you" groups so they don't sound alike.
Five groups in the card instead of eight, and one rule each:

1. **Asking you**: it can't move till you answer.
2. **Working**: a session has it and it isn't finished.
3. **Landing**: finished, on its way in.
4. **Paused**: stopped; Resume picks it up.
5. **Ready to check**: done; yours to look at.

Under the card, as today: **Up next** (not started yet, whatever it waits for), **Parked**, **Done today**.

Nothing changes until you say yes.

## What the list has today

In the card, top to bottom:

- **Blocked on you** ("nothing moves till you answer"): steps held for your OK, the lead's question, questions asked
  while you were away.
- **Working** ("at work · nothing for you"): items whose session is busy this very moment.
- **Landing** ("finished · waiting its turn or landing"): finished items in the landing line. On a Desk with no
  steps after landing, also items on main.
- **Not at work** ("open · nobody at it right now"): items a session has, when that session is quiet, waiting on
  its machine, or stopped; and items that need a resume.
- **Paused** ("stopped at a safe point · Resume picks them up"): items paused by you, the Desk's Pause or the lead.
- **Waiting on you** ("done · ready for you to check"): items to check, and questions from sessions. Inside it, a
  sub-heading **Not on main yet** for items to try before they land.
- **Waiting to install** ("on main · nothing for you"): on main, waiting for the Desk's steps after landing. Named
  by those steps.
- **Kept copies** ("copies of dropped work").

Under the card: **Up next** (new and queued items, whatever they wait for), **Parked**, **Done today**.

## Why each group was added

- **Working, Landing, Waiting on you** (#1444, 6 Dec). Your reason, said to the lead that day about six items,
  four of them finished and waiting to land: "They are all in the working and the top left ... shows one working
  two machines but here we are seeing six why is this disparity?" The lead offered three headings, "Working (a
  session is at it now), Landing (finished, waiting its turn or landing) and Waiting on you", with the Working
  count matching the top left and the top left left as it is. You said: "Okay, let's do that."
- **Not at work**: you never asked for it. Neither your words nor the item's name it. It came in with the build of
  #1444, as the place for whatever was left once Working meant "busy right now": items a session has while that
  session is quiet or stopped. The reason given for it since, "make stalled items visible", is a real need, but a
  group that fills up every time a session pauses between steps doesn't meet it.
- **Blocked on you** (23 Nov, after #749): "a step Cue holds for your OK shows at the very top, above everything
  else".
- **Paused** (#969): "items whose sessions stopped show as Paused, not Working".
- **Waiting to install** (#824, 22 Nov): "right under Waiting on you, a group called Waiting to install". Landing
  didn't exist yet; these items sat inside Working.
- **Not on main yet** (#1483): so "on main, check it" and "not on main yet, try it" don't read as one.
- **Parked** (#385): "held items show in their own quiet group, never started by Cue or the lead".

## Where each kind of item goes, and why

- **Hasn't started** (new, or queued for room, a folder, a slot, another item, its session, the lead): Up next, as
  today. The row keeps saying what it waits for. This becomes a rule: nothing that waits to start shows anywhere
  else.
- **A session has it and is busy**: Working, as today.
- **A session has it but is quiet or waiting on its machine**: stays in Working. The row says so in amber ("Quiet ·
  12m", "Machine not answering"), and those rows sort to the bottom of Working, uncounted. That is the stall signal, on the
  row where you'd look, without a group that items hop in and out of.
- **Stopped, needs a resume**: Paused. Its caption already fits: Resume picks it up.
- **Paused by you, the Desk or the lead**: Paused, as today.
- **Finished, in the landing line**: Landing, as today.
- **On main, waiting for the install**: Landing, at its end. The row says "On main · waiting for the install", and
  the Install now button sits at the head of Landing when something waits for it.
- **Asks you something, or a step held for your OK**: Asking you, at the top (today's "Blocked on you"; session
  questions move up here from "Waiting on you").
- **Done, to check**: Ready to check (today's "Waiting on you").
- **Finished, to try before it lands**: Ready to check, with a small "not on main yet" tag on the row instead of a
  sub-heading.
- **Parked, done today, kept copies**: as today.

Two things to know:

- Your reason for the groups still holds: the Working number and the "N working" at the top left stay the same
  number, counting only sessions busy right now, and the top left doesn't change. Quiet rows sit in Working but
  aren't counted; the heading says them apart: "Working 3 · 1 quiet". Finished items are in Landing, never in
  Working, which was the six-against-one you saw.
- "Waiting to install" was your own ask. It goes only because Landing now exists and says the same thing.

## Today's Desk, old way and new way

The Cue Desk as it stood on 9 Dec in the evening. Nothing was waiting to start, so Up next was empty both ways.

Old way:

- Blocked on you: none
- Working: whichever of #1576, #1578, #1579 was busy that second
- Landing: #1577
- Not at work: #1423 (stopped, its machine not answering), #1544 (quiet), and any of #1576, #1578, #1579 each time
  its session paused between steps
- Paused: none
- Waiting on you: #1565, #1568, #1569, #1570, #1571, #1572, #1573, #1574, #1575
- Waiting to install: #1567
- Up next, Parked: none

New way:

- Asking you: none
- Working 3 · 1 quiet: #1576, #1578, #1579, then #1544 in amber ("Quiet")
- Landing: #1577, then #1567 ("On main · waiting for the install")
- Paused: #1423 ("Stopped")
- Ready to check: the same nine
- Up next, Parked: none

Same items, nothing hidden. Three groups fewer, and no item changes group just because its session took a breath.

## Fixed, or flexible per Desk?

You asked: "should we make it flexible or should we just like you know be rigid like this because uh what if some
other desk wants to do something else and give it more control?"

Keep the groups fixed. Let each Desk change only what is really its own: the names of its steps.

Why fixed:

- The groups aren't a layout. They are the answer to "where is this item right now?" Each of the five is one
  question with one answer: is it asking me, is someone on it, is it on its way in, is it stopped, is it mine to
  check. That is the same on every Desk, whatever the project.
- You look at several Desks. If each grouped its own way you would have to relearn the list every time you
  switched, which is the confusion that started this write-up.
- A lot reads these groups: the counts at the top, the lead's words to you, All items, the add-on's list, and the
  tests. One set keeps them in step. "Not at work" showed how one extra group gets out of step with all of them.

What another Desk really wants to do differently is almost always its steps, not its groups: one deploys, one
opens a pull request, one has nothing after landing. That is already flexible, and stays so: each Desk names its
own steps in Desk settings, and the rows in Landing say them ("On main · waiting for Deploy"). You can also fold
any group, and it stays folded.

What each kind of flexibility would cost, smallest first:

- **Its own names for groups**: small to build (one setting, drawn in two places). The lasting cost is that the
  lead, the notes and you stop sharing words: "Ready to check" on one Desk is "Review" on another.
- **Its own order, or hiding a group**: medium. Order is harmless but makes Desks look different. Hiding is risky:
  an item in a hidden group is an item you don't see. Folding already covers this safely.
- **Choosing which items go in which group**: large. It is a rule builder on the Mac and again in the add-on, a
  test for every combination, and counts that can disagree again. It would bring back the problem you first
  reported in #1444, one Desk at a time.

If it is ever wanted, how a lead would change it: the same way ways of landing work today. A setting in Desk
settings, and the lead can propose a change in a line you say yes to. Plain words in chat alone are too easy to
get wrong for something that moves every item on the screen.

So: fixed groups now. If a real Desk asks for something specific later, start with names only, and only for that
ask.

## The add-on's Desk list

The add-on draws its own copy of these groups (#1571 matched it to today's Mac list, names and all, "Not at work"
included). It would need the same regrouping and the same names, as one item of its own after the Mac change is on
main. It needs nothing new from Cue: the item states don't change, only how they are grouped.
