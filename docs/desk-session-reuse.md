# When the Desk should reuse a session

A review of what happened on Cue's own Desk from 16 to 29 November 2026, and what to change. It
was written from a read-only copy of Cue's records: 802 items, the lead's 813 first routes, each
session's turns with their sizes and token counts, and the lead's own chat for 29 November. No
live data or setting was touched.

## The short answer

- The Desk went from reusing sessions for nine items in ten to starting a new one for nine in ten.
  That is what you noticed, and it is real.
- Reuse does not save tokens. For the same amount of work a reused session costs about the same as
  a new one, and a cold one costs about 40% more. Time and send-backs are about the same too.
- So "reuse more" is the wrong goal. The right one is narrow: **a follow-on goes to the session
  that just did that work, while it is still warm.** That is the case that feels wasteful when it
  goes to a new session, and Cue blocks it today in three ways.
- About half of the new sessions since 21 November went to code a recent session had touched. Only
  one in six of those had a session that was still warm. The rest were cold, and a new session was
  the right call for them.
- A chat about one thing is worth more than reuse. Since reuse saves nothing, a session should
  never hold two open items: one item per chat stays. A follow-on waits for nothing: it goes to
  the same session only once the first item has your Looks right, and otherwise to a fresh session
  that starts from the old one's notes. A fix to the thing you are checking is a Send back, not a
  new item.
- Three things to change: start a follow-on's fresh session from the earlier item's notes; show
  the lead each idle session's size, warmth and last work; and have the lead read that list
  instead of trusting its memory. On 29 November it gave a wrong reason at least four times.

## What happened

Share of items whose first route started a new session:

| Days | Items routed | To a new session | Items per session |
| --- | --- | --- | --- |
| 16 to 20 Nov | 470 | 9% rising to 42% | 3.6 |
| 21 to 24 Nov | 284 | 39% rising to 82% | 1.1 |
| 25 to 29 Nov | 59 | 91 to 100% | 1.1 |

Since 21 November, 286 sessions have held work on this Desk and 89% of them held one item, ever.
The lead's list on 29 November ended with "338 cold sessions too big for new work, holding
nothing".

The turn came on 21 November, when one item per session until Looks right was built (#576). Two
other rules joined it. Together they do this:

1. **A new session is over the cold limit after its first item.** A new session starts at about
   51k and ends its first item at about 128k (middle value). Cue tells the lead a cold session
   over 60k takes "no new work". So one hour after its last reply, every session is off the list
   for good.
2. **Your check usually comes after that hour.** From a session's DONE to your Looks right took
   72 minutes in the middle case, and 167 minutes on 21 to 24 November. Fewer than half were
   checked within the hour, and about three in ten within 20 minutes.
3. **So a session is free and warm only for a short while, if at all.** It is held until your
   check, and by then it is usually cold.
4. **Queueing for it rarely works.** Since 21 November the lead queued 84 items for a named
   session. 21 started there, after a middle wait of 93 minutes. The other 63 ended up in another
   session, most through the 20-minute move to a fresh one.

## How often a session that knew the code was passed over

For every item started in a new session I looked at the files it ended up changing, then for a
session that had changed one of the same files in the 24 hours before. This is hindsight: the
lead could not see an item's files before it was worked on. Since 21 November:

| What was true when the item was routed | Items |
| --- | --- |
| Sent to an existing session | 107 |
| New session: no code files (mocks, docs, work in another repository) | 86 |
| New session: no session had touched those files in 24 hours | 18 |
| New session: a session had, but it was cold (over an hour since its last prompt) | 87 |
| New session: a session had, and it was free and warm | 15 |
| New session: a session had, but it held an item waiting for your check | 10 (4 warm) |
| New session: a session had, but it was at work on another item | 9 |
| New session: a session had, but it was closed | 1 |

So 122 of 226 new starts had a session that knew the files. 87 of those were cold. That leaves
19 real pass-overs under today's rules: 15 free and warm, and 4 warm but held for your check.

Of the cold ones (counted over the whole period, 126 cases), 41 were held for your check until
after their cache ran out, so they never had a free, warm moment. The other 85 were freed while
warm and nothing related arrived within the hour.

No session came near the 400k hand-off mark. The sessions passed over held 140k in the middle
case, and 86% of all Desk sessions ended under 200k. Size was never the real reason.

## The case: items #959 to #980 on 29 November

20 of 22 went to a new session. You were working one area in a burst (loops, the lead chat,
Read), so this was the best case for reuse.

- **#972, #973, #976, #977, #979** all changed `ui/loops.js`, which cue-959 had changed in #959.
  cue-959 was free from 06:06, at 134k, and 32 to 44 minutes idle. The lead's list showed it as
  idle. The lead's reasons for #973 and #976 were "cue-959 still holds #959 until you check it",
  and for #979 that the sessions that know the code hold unchecked items. #959 had been closed
  half an hour earlier. Five sessions were started for one file in 11 minutes.
- **#970 and #974** changed `ui/desk/lead.js` and `ui/desk/c.js`, which cue-965 had changed.
  cue-965 was free, at 111k, 29 to 34 minutes idle. The reason for #974 was "cue-965 is near its
  hand-off". The hand-off mark is 400k.
- **#978** was queued for cue-977, which had just changed the same card. In the same minute it
  was started in a new session instead: "cue-977 holds #977 until you check it; no reason to
  wait".
- **#980** was a one-line change to Read. cue-968 had built that screen 29 minutes before, held
  94k, and was waiting for your check. You gave it two minutes later. This is the one the
  one-item rule blocked.
- **#959, #961, #965, #968, #971** had a session that knew the files, but it was 5 to 9 hours
  cold. New was right.
- **#966** went to cue-963, free and warm. The one clean reuse.

Seven of the twenty could have gone to a warm session under today's rules, and #978 and #980
with the first change below. The lead's list is part of the cause: it shows an idle session's name and nothing
else. No size, no time since its last reply, no word on what it built. Most routes arrived as
short messages with no list at all, so the lead went from memory.

## What a new session costs against a reused one

274 code items done by one session, start to DONE. Cost is in units of one input token: a fresh
token is 1, a cache write 2, a cache read 0.1, an output token 5. All but four ran on the same
model.

| | New session | Reused, warm | Reused, cold |
| --- | --- | --- | --- |
| Small item (under 10k written) | 268k units, 2 min | 233k, 8 min | too few |
| Middle item (10 to 30k) | 683k, 20 min | 631k, 18 min | 951k, 38 min |
| Big item (over 30k) | 1.74M, 75 min | 1.62M, 99 min | 2.20M, 156 min |
| Units per token written | 38 | 40 | 50 |
| Sent back by you or the lead | 17% of items | 21% | |
| Route to first prompt | 3 s | 15 s | |

- **Tokens: a draw.** A new session reads about 77k of code to do its item. A reused one adds
  about 13k. But every step re-reads the whole chat at a tenth of the price, and a reused session
  starts with 113k already in it. The two cancel out.
- **A new session's start is cheap.** Its first reply reads 29k from a cache every session shares
  and writes 22k. That is about 73k units, against 683k for a middle item.
- **Cold reuse loses.** Waking a cold session writes its whole chat to the cache again at double
  price: 280k units for a 140k session, before any work. The 17 cold cases are few, but they all
  point the same way.
- **Bigger costs more per step.** Warm sessions under 100k cost 35 units per token written; from
  100k to 200k, 41.
- **Quality: no gain shows.** Reused sessions were sent back a little more often, and follow-ons
  in the same files most of all (25%). That is likely because follow-ons are the work being
  argued over, not because reuse is worse. But the records give no sign that a session that
  "knows the code" gets it right more often.

What reuse does buy: fewer sessions on the Mac and in the list, one chat that holds a run of
related changes, and a session that knows what it just decided and why. Those are worth having
for a follow-on. They are not worth a wait, or a cold wake.

## Clarity against reuse

A second item in a chat while the first waits for your check makes that chat hard to read: two
items in one conversation, and no way to tell which reply, check or send-back belongs to which.
The first version of this review proposed exactly that. I withdraw it. The four ways to go:

| Way | Chat stays clear | Reuse it gives | Cost to build |
| --- | --- | --- | --- |
| A. One item per chat, ever | Fully | None | Nothing |
| B. Two open items in one chat, with a divider or a thread each | No. A send-back of the first lands in the middle of the second, and the session itself mixes them | The most | Large: threads in every chat view |
| C. Same session only after the first has Looks right | Yes. Items follow one another, never overlap, with a line between them | The warm, free cases | Small: the line between items |
| D. Fresh session started from the old one's notes | Fully | The knowledge, not the session | Small: Cue writes the notes into the brief |

**My pick: C and D together, and never B.**

- B is the only way that buys much more reuse, and reuse buys nothing measurable: the same
  tokens, the same time, no fewer send-backs. It would trade a clear chat for no gain. The cases
  it alone would have caught are few: 4 since 21 November, and #978 and #980 on the 29th.
- C is how the Desk already works when a session is free. One item at a time, in order. It needs
  one thing to read well: a line in the chat where the next item starts ("#973 starts here"), as
  a reopened item already gets. Each item's page keeps showing only its own part of the chat.
- D covers every other follow-on with no wait. A new session costs about a tenth of a middle
  item to start, and most of what it then spends is reading code to find its way. Notes from the
  earlier item cut that reading: its commit, its files, the choices its session made and its last
  reply. That is the useful part of "it knows the code", without the old chat.
- A is too strict only for the free, warm case, where C costs nothing in clarity.

One more rule keeps chats clean without building anything. **If the new ask is about the thing
you are checking, it is a Send back on that item, not a new item.** "Recent keeps 10 files, not
40" (#980) was a change to what #968 had just built and was still waiting for your check. As a
Send back it goes to the same session, in the same chat, under the same item, and there is
nothing to mix up. A new item is for something separate that happens to be nearby.

## What I would change

### For the lead, now (nothing to build)

Rules 1 to 5 are now in the instructions Cue gives every Desk's lead, in short form, so a lead
that starts later follows them too (29 November 2026).

1. **Read the list before saying "new".** Never give "it holds #N" or "near its hand-off" as a
   reason from memory. If the latest Desk summary doesn't say it, it isn't a reason.
2. **A change to something waiting for your check is a Send back on that item,** with your words.
   Don't file it as a new item. Ask if it isn't clear which it is.
3. **A separate follow-on goes to the session that did the work only when that session holds
   nothing, is warm and is under 200k.** A follow-on is the same screen or files as an item it
   finished in the last hour.
4. **Otherwise it goes to a new session at once, with notes.** Put the earlier item in the
   done-when: its number, its commit and its files ("builds on #968, commit …, ui/read.js"), so
   the new session reads those first. This covers a session that is cold, at work, or holding an
   item you haven't checked.
5. **Never queue behind an item that waits for your check.** Three in four of those ended up in a
   fresh session anyway, after a wait.
6. **Unrelated work goes to a new session.** A warm session that doesn't know the area saves
   nothing.
7. **Two items in the same files at the same moment go one after the other,** the second after
   the first (`after:`), so they don't undo each other. Five sessions in one file is five chances
   to.

This replaces rule 3 in docs/desk-routing-rules.md (wake a cold session under 150k). That rule
was written before these costs were measured. Rule 4 there, one item per session at work or
waiting for your check, stays.

### For Cue

1. **Start a follow-on's session from notes.** When a route to new names an earlier item
   ("builds on #968"), Cue adds to the brief that item's commit, its files, the choices its
   session made and its last reply. The lead names the item; Cue writes the notes.
2. **A line in the chat where a session's next item starts,** with the item's number and title.
3. **Show the lead what it needs, for each idle session:** its size, how long its cache has left,
   and the last one or two items it finished with their files. For example "cue-959: 134k, warm
   for 26 more min, did #959 (ui/loops.js, loops.css)". Finished items keep their files already.
4. **Put the session list on every routing message.** Short ones carry none today.
5. **Check the lead's reason.** When a route to new says a session holds an item and it doesn't,
   Cue says so and asks for the route again, as it does after a route it couldn't make.
6. **Keep the cold limit, and drop its number.** Today a cold session over 60k takes no new
   work, and a new session starts instead. That is right and it keeps things moving: nothing
   waits for a cold session to wake. The 60k itself does nothing, because every session is past
   it after one item: of 126 cold sessions that knew the files, 4 were under it. "A cold session
   takes no new work", at any size, says the same thing more simply. This is tidying. It changes
   almost nothing you would see, and it can be left as it is.
7. **Leave one item per session and the 20-minute move as they are.**
8. **Close a session by itself once it is cold and holds nothing.** Its items and their chat stay
   on the Desk. 338 cold sessions help no one.

### What to expect

Not a flip back to nine in ten, and not a smaller bill. Most items arrive more than an hour after
any related work, and a new session is right for those. From these records, the lead's rules
would have reused a session for about 7% of new starts since 21 November, and for 7 of 20 on a
burst day like the 29th. What changes is what you see: no five sessions in one file, a follow-on
that starts where the last one left off, and every chat still about one thing.

## Is picking a model per item worth it?

Your question: "is it worth or like you know the tokens are cheap? It's not worth to actually
like you know, try to send to different agents."

**No. Keep one model for the Desk's work, and keep the two exceptions it already has.** Tokens
are not free here, but sorting items by model would save little and risk the thing that is
scarce, which is your checking time.

### What the records say

356 code items, all but four on Opus. Cost is in the same units as above.

| Item size | Share of items | Share of cost | Sent back |
| --- | --- | --- | --- |
| Small (under 10k written) | 16% | 3% | 5% |
| Middle (10 to 30k) | 42% | 24% | 15% |
| Big (over 30k) | 41% | 72% | 29% |

- **The cheap items are already cheap.** Everything a smaller model could safely take, the small
  items, is 3% of the cost. The 26 truly tiny ones are under 1%. Haiku costs a fortieth of Opus
  per token, and a fortieth of 3% is still 3% saved at most.
- **The money is in the big items, and they are the ones that need judgment.** They are 72% of
  the cost and are already sent back three times in ten on the strongest everyday model.
- **Sonnet on every small and middle item would save about 13% of what the Desk's sessions
  spend,** since it costs half of Opus. The Desk's sessions are about half of all your Claude use,
  so that is 5 to 7% of the total. And only if Sonnet is sent back no more often.
- **A send-back costs more than the saving.** On a big item a send-back adds about a third to its
  cost. On any item it adds a round of your checking, and a check took 72 minutes to arrive in
  the middle case. One extra send-back in ten items wipes out the gain.
- **Nobody can tell the size in advance.** Size is known only when the work is done. The item's
  kind does not predict it: a bug costs 758k in the middle case, a task 858k, a feature 1.38M, and
  each kind spans small to big. The lead would be guessing, and a wrong guess starts a session on
  a model that can't be changed without starting again.
- **Where the tokens go is not the model's doing.** 60% of the spend is re-reading the chat at
  each step, 26% is writing it to the cache, 13% is what the session writes. That is driven by how
  big a session gets and how many steps it takes, on any model.

Tokens are not "cheap" in one sense: your plan has a weekly limit. The first day of this week
used a quarter of it, by Cue's own reading, and the busiest days last week used half as much
again. I can't see what else draws on that limit, so treat it as rough. But model choice is a
weak lever on it, for the reasons above.

### Against relay's rubric

Relay sorts work three ways: mechanical and checkable by a command goes to Haiku, bounded
features and bugfixes with a repro go to Sonnet, and unknown causes, cross-cutting changes and
anything where a wrong but plausible result would get past review go to Opus. It has three
settings for who decides: the lead per packet (auto), you at every start (manual), or whatever
the lead itself runs on (lead).

That works for relay and does not carry over, for three reasons:

- **A relay packet is already worked out.** Its lead names the files and the commands that prove
  it done, then reviews the result. A Desk item is your words, often one line. The session finds
  the cause, decides the design and reviews itself. That is the Opus row of relay's own rubric.
- **Relay's sign for a cheaper model is "a script could check it".** On this Desk tests are off
  and the check is your eyes. Almost nothing passes that sign.
- **The settings.** The Desk already has the useful one: a default model in its settings, and the
  lead may name another on a route. That is relay's auto with a short rubric. Manual would put a
  question to you on every item. Mirroring the lead's model changes nothing here.

One relay rule is worth taking: its sign to move up. When two rounds of fixes haven't landed it,
start again on a stronger model.

### The rule for the lead

1. **Every item starts on the Desk's default model.** No sorting by size or kind.
2. **Fable when you ask for it, or for a review or plan that later items will be built on.** It
   costs twice Opus per token, and the 14 items sent to it so far were all of that kind. That is
   right.
3. **An item sent back twice for the same thing goes to a new session on Fable,** started from
   the first session's notes.
4. **Sonnet or Haiku only when you ask.** Not for code while tests are off.

Cue should not pick by itself. It knows no more than the lead does before the work starts, and a
wrong pick is paid for in your time. Nothing needs building: rules 1, 2 and 4 are how the Desk
runs today, and rule 3 is one line for the lead.

Rule 3 is now in the instructions Cue gives every Desk's lead (29 November 2026).

### When to look again

If the weekly limit starts stopping work, pull these first, in this order. Each saves more than
model choice.

1. Keep sessions small. Cost per step grows with the chat's size, and re-reading is 60% of the
   spend.
2. No cold wakes, as above.
3. Then Sonnet for small and middle items, and only with tests back on, so a script catches what
   your eyes would have to.

## How this was measured, and its limits

- Routes are the lead's first decision per item ("Started … for", "Routed … to", "Queued …").
- "Knew the code" means it changed at least one of the same source files in the 24 hours before.
  Test files and docs don't count. The lead could not have known an item's files in advance.
- Warm means under an hour since the session's last prompt or DONE. Sessions here keep their
  cache for an hour.
- Costs compare different items, not the same item done twice. I grouped by how much the session
  wrote to make the groups alike, but a reused session's items are still not a random sample.
- Send-backs leave out your questions and Cue's own failed builds.
- The cold group is small (17 items), and 25 to 29 November has only 59 routes.
- Model prices are the public per-token prices on 29 November 2026. How a plan's weekly limit
  weighs each model may differ. The limit figures come from Cue's own reading of the plan and its
  turn records, and are rough.
