# Desk routing: one merged set of rules (#188)

This is a review of the cost-aware strategy from #187 (docs/desk-token-strategy.md) by the
session that wrote the routing rules for #180 (docs/desk-routing-rules.md). It says what holds
up, what to change, where the two disagree, and then gives one set of rules. The strategy file
has not been changed. The #180 rules file has had small fixes from its reviews, the last one
being what the lead can see. It now carries a pointer at the top to rule 17 here for the
sizes, but its ten rules are unchanged and still say 150 thousand. Nothing in Cue has been
changed for this. You pick.

**Superseded (2026-12-20, #1851): this is history, not the rules Cue runs.** The live rules are
in the lead's own text (`src-tauri/src/desk/lead_skills/core.md`) and the Desk's Limits. What
replaced the limits below: one item a session, at work or waiting for your check, kept until your
Looks right (not two, rule 6); a queued item waits 20 minutes for its busy session, then goes to a
new one with a hand-off, and the lead asks you nothing (not "ask after 30 minutes", rule 11); a
session under 200 thousand is never too big, and only a cold one at the Limits' cold size (200
unless you change it) takes no new work (no 340 or 370 thousand warm limits, rules 3 to 5). A
session that isn't on the Desk joins it when the lead routes to it, with Undo (#1747), not after
asking you.

**Sizes refitted 2026-11-21 (#687).** Sessions now compact near 500 thousand, not 166, and Cue's
hand-off mark is 400. Rules 3, 4, 5 and 17 below carry the new sizes: new work under 340, own
send-backs up to 370, hand-off at 400. The cold limits (50, 60, 100) are about the price of a
cold cache and did not move. The review above the rules still speaks of 110, 140 and 166; that
is how it stood when written.

## Do its numbers hold up?

Mostly yes. I counted again from the session logs for the same 28 hours, with Cue's own prices.

- Total: I get 453 dollars before the Fable sessions, which Cue has no price for. It says 464
  with them. That fits.
- Prices: a cold wake at 7 dollars 80 per million and a warm read at 20 cents per million match
  Cue's price list.
- Cold wakes: I find 23, costing 16 dollars 70. It says 25 and 16 dollars 50. Same picture.
- The second Desk lead: I get 12 dollars 85. It says 13 dollars 10.
- Sessions compact on their own at about 166 thousand: confirmed. The middle value in the logs
  is 168 thousand. So Cue's hand-off at 180 thousand never happens. My rules said it would. That
  was wrong, and the strategy is right.
- Compactions: I count 103 marks in the logs, it says 77. Mine include crew and helper logs, so
  its cost for compaction is, if anything, low.

Not checked: the split by kind of work, the "130 lead turns that decided nothing", and the
cost of an item in a fresh session against one in a session that worked nearby (1 dollar 74
against 64 cents). Those depend on how it sorted messages, which I did not redo.

## What I agree with

- Compaction in the middle of an item is the real waste, not cold wakes. The size limit should
  come from the 166 thousand mark, so a new item must fit under it.
- The usage limit caused nearly every cold wake. My review missed that. Routing can't fix it;
  slowing down before the limit can.
- A quieter Desk lead. It is woken for changes it does nothing about.
- Keep-warm pings only for a session with work promised to it, and built last.
- "Done?" sent once, one review and one re-check per crew, no second crew for the same work.
- The record of who built what should follow a hand-off to the session that took over.

## What I would change, and why

1. **The 110 thousand limit is right for new work, but not for a send-back or a small
   follow-on.** By its own numbers, knowing the area saves about a dollar ten per item. That is
   the 1 dollar 74 against 64 cents above, which I did not check, so the dollar ten is unchecked
   too. A cold wake costs that much only at about 140 thousand; that part is Cue's price list. So
   a session should keep its own send-backs and direct follow-ons up to 140 thousand, and take
   no new work over 110. If the dollar ten turns out smaller, 140 comes down with it.

2. **The biggest saving rests on something not yet seen working.** 18 dollars a day assumes a
   fresh session with a note does as well as the session that was there. The strategy itself
   says neither of Cue's two hand-off notes was written. Treat this as a trial: watch the cost
   of the first ten items after a hand-off before counting the saving.

3. **"No item waits longer" is not quite true.** Starting nothing new at 90 percent of the usage
   limit makes items wait. That is a fair trade against a two-hour stop, but it should be said.
   The lead also can't see how much of the limit is used today; Cue would have to show it.

4. **The lead handing itself off at 80 thousand must come after the record is shown.** Today the
   lead picks from memory, and this morning its memory was wrong. A fresh lead has no memory at
   all. That is fine once its list shows who built what, and harmful before.

5. **Drop the "50 thousand smaller wins" step in the tie-break.** It saves under a dollar a day
   and makes the pick harder to predict. Keep one fixed order.

6. **Its build order starts with the limits.** I would start with what the lead sees: each
   session's size, always, its open items, its idle time, and its finished items. Today the lead
   sees a session's size only while a hand-off is pending for it. Every rule in both files
   leans on these.

7. **Its rule 13 needs to be fitted to the other sizes.** It keeps Cue's hand-off when a cache
   runs out, from 100 thousand, for a session holding an item. Read alone, that hands off a
   session at 100 that rule 4 would keep for a send-back up to 140, and one that rule 3 would
   still give new work up to 110. Merged rule 17 says which comes first.

## Where it conflicts with the #180 rules

- **Size limit:** 110 thousand against 150. The strategy wins, with the exception in change 1.
- **Hand-off mark:** the #180 rules relied on the hand-off at 180 thousand. It never acts. Move
  it to about 140.
- **Tie-break order:** it puts size before recency. I keep recency first.
- **More fresh sessions:** the #180 rules start a new session only when nobody fits. The
  strategy starts one after every hand-off. These agree only if the note carries the record.
- **The lead's memory:** the #180 rules say "read the record, not memory". The strategy shrinks
  the lead's memory further. Same direction, but the order of building matters (change 4).

## The merged rules

"Open" means at work or waiting in line. An item waiting for your check does not count.
The lead picks among sessions on the Desk. For any other session, Cue asks you first.

**Who takes it**

1. The session that last finished work in this area goes first. Read it from the record, not
   from memory. If that session was handed off, the session that took over has its record.
2. When two sessions both have a record: the one with nothing open; then the one that finished
   there most recently; then a warm one over a cold one; then the smaller one.
3. *(Superseded: no warm limit; cold at 200.)* A session takes new work only under 340 thousand while its cache is warm, and only under 200
   thousand once it is cold (#1291): waking a cold session writes its whole context to the cache
   again, and from 200 thousand that costs more than a fresh session's first turn
   (work/handoff-numbers.md). Under 200 a session is never too big. Cue marks a session
   "cold: no new work" in the lead's list. A session Cue handed off (rule 17) is not woken. The
   session that took over has its record and takes the work.
4. A send-back, or a direct follow-on to an item it just finished, stays with the session up to
   370 thousand.
5. A session over 340 thousand finishes its item; the next item in that area goes to it once Cue
   has compacted it (rule 17), or to a fresh session if it is cold and over 200.
6. *(Superseded: one item a session.)* A session holds at most two open items: one at work, one waiting. If the best fit has two,
   take the next session with a record. Cue refuses a third and tells the lead to route it again.
7. Start a new session when no session passes rules 1 to 6, when you ask, or when the work
   needs fresh eyes. Never wake a cold session for work it has no record in.
8. When the match is unsure, the lead says so in its why line.

**Now, or after another item**

9. If the session picked has an item at work, the new one waits behind it.
10. If the item would change the same files as an open item in another session, it waits behind
    that item, and still goes to the session picked. If both waits apply, it waits behind the
    one that will finish later. If the clash is with an item waiting for your check, the item
    starts and the lead names the clash in the why line. It asks you first only if the two
    would plainly undo each other.
11. *(Superseded: it waits 20 minutes, then goes to a new session.)* If the item ahead has been open over 30 minutes, the lead asks you: wait, or start a smaller
    piece on other files. With no answer, it waits.
12. The why line names the record and the size. For example: "cue-125: built 160 and 165 on the
    item page, nothing open, 95 thousand."

**Running the Desk for less**

13. Near the usage limit, at about 90 percent, the lead starts no new item and no crew. Running
    items finish. After a stop, it wakes only sessions holding an open item, nearest to done
    first. This one does make items wait.
14. Cue wakes the lead only for what it acts on: a new item, your message, an ask, a DONE, a
    send-back, a crew report. Cue compacts the lead in place at 200 thousand (desk.lead_handoff_k,
    #1291) and sends it the whole Desk again; it is handed off only if compacting fails.
15. One review and one re-check per crew, then it comes to you. "Done?" is sent once per item.
    No second crew for work a crew already holds. A Fable review only when you ask for one.
16. Cue pings a session to keep it warm only when work is promised to it: an item queued behind
    another session's item, or an item waiting for your check. Only if the session is over 60
    thousand and idle. Up to four times. Never during a limit stop.
17. The sizes, in one place (#1291, work/handoff-numbers.md). Under 200 thousand, nothing
    happens: no note, no compaction; wake it for work in its area, cold or warm. From 200, a
    session holding an item not done, or the lead, is compacted in place as its cache runs out,
    with the checklist a hand-off note would follow; it keeps its name, chat and item. A worker
    at 400 (desk.handoff_k) and the lead at 200 (desk.lead_handoff_k) are compacted in place at
    their next pause, whatever the cache. Only when compacting fails does Cue ask for a hand-off
    note and start a fresh session with its record. Claude Code's own compaction at 500 stays as
    the backstop. A session takes new work up to 340 while warm, up to 200 once cold. Over 340 it
    takes only its own send-backs and follow-ons. Rule 4 holds while the session is there; once
    it is handed off, the send-back goes to the session that took over.

## Build order

1. Rewrite the lead's instructions to these rules, and show it each session's size, always, its
   open items, idle time and finished items with their files. Cue refuses a third open item.
2. The 110 thousand limit, the hand-off between items, and Cue's hand-off mark moved to 140.
   The hand-off at cache expiry from 100 stays, with no ask during a limit stop. Watch the first
   ten items after a hand-off.
3. The quieter lead, then its own hand-off at 80 thousand.
4. Show the lead how much of the usage limit is used, and the 90 percent rule.
5. "Done?" once, review rounds, no second crew, a Fable review only when asked.
6. Keep-warm pings, only for a session over 60 thousand and idle with work promised to it.
