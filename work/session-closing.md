# When should a session close, and should cold sessions get their own group (#1601)

Read from the code and from the running app's own records (read-only) on 2026-12-10.

## Short answer

- Your idea is right: the list should show warm sessions, and cold ones should sit in a folded Cold group,
  still open and still usable by the Desk.
- It is not enough by itself. Today almost nothing ever closes a session. The Cold group would grow without end.
- So: Cold group, plus one new rule that really closes a cold session nobody needs after a few days.

## What closes a session today

Two different things happen, and only one of them is closing.

**1. Resting (not closing).** `src-tauri/src/hub/rest.rs` (`rest_idle`, `can_rest`), on the 10-second tick.
After 30 minutes idle (Settings → Agents), and once its cache is cold, Cue ends the session's process to free
memory. The session stays open in every list, and the next message starts it again. Only for sessions Cue runs
on this Mac. Never for a session on another machine, never for one in a terminal.

**2. Closing (the session moves to Closed).** Everything goes through the "ended" event
(`src-tauri/src/hub/events.rs`, `on_ended`, then `drop_session` in `hub/sessions.rs`). It fires only when:

- you press Close on the session (`ipc/sessions.rs` `close_session` → `hub/resuming.rs` `end_session`);
- you press "Close N idle over a day" in the Desk's Older group (`ui/desk/sessions.js`). It is a button, not a rule;
- you close a whole Desk (`desk/hub/core/close.rs`);
- a hand-off replaces the session (`hub/hand_off_note.rs`);
- a terminal session's own process exits, or Cue notices it gone for 45 seconds (`hub/sessions.rs` `sweep`).
  This never applies to sessions Cue runs itself.

There is no rule that closes an idle session by age. Nothing in the tick does it.

Two more pieces look like they close things but don't:

- `desk_retire_idle` (`desk/hub/core/members.rs`) takes a session off its Desk after a day, but only one whose
  state is "stopped". A rested session keeps the state "waiting", so this almost never fires. And it only takes
  the session off the Desk; it doesn't close it.
- The relaunch filter "sessions heard from within the last day" (`db/live.rs` `live`) never drops anything:
  each save marks every open session as heard from just now (`end_the_rest`, its last line).

## Is it working well? No.

From the app's own records right now:

| | Open | Idle under 8h | 8 to 20h | Over 20h |
|---|---|---|---|---|
| This Mac | 958 | 19 | 31 | 908 |
| The other machine | 147 | 10 | 0 | 137 |

- 1,105 sessions are open. The oldest has been idle 21 days. 8 sessions were closed in the last 7 days.
- Resting works: 927 of this Mac's 958 hold no process. So memory is mostly fine.
- But 31 on this Mac still hold a process, and 22 of those have been idle over 3 days. Something keeps
  `can_rest` saying no for them (most likely an unanswered question or a background command it thinks is still
  going). I did not find which. That is a few gigabytes held for nothing and is worth a look inside this item.
- All 1,105 are sent to the window on every change and saved on every save. That is weight the app carries
  every second for sessions nobody will open again.

So today's path frees memory at the right time, and closes nothing at any time.

## Why the other machine's list fills with old sessions

Proven from the code:

- Resting skips sessions on another machine (`can_rest`: this Mac only). They keep their process for good.
- The Desk's sessions column calls a session "Closed" when it has no process and no open item. A rested session
  on this Mac matches, so it drops into the folded Closed group about 30 minutes after it goes cold. A session
  on the other machine never matches, because it is never rested.
- So on this Mac old sessions slide out of sight by themselves, and on the other machine they stay in Idle (if
  they hold an item, including one waiting for your check) or Older, until you close them by hand.
- In the Sessions tab it is plainer still: each machine's section lists every open session, with no fold by age.

Not proven: the exact 8 to 19 hour figure. The other machine could not be reached, so I could not look at its
rows as you saw them. The likely reading is sessions that finished work the evening before and still hold an
item waiting for your check: those stay under Idle whatever their age.

## Your idea against how the Desk reuses sessions

How the Desk picks (`docs/desk-routing-rules.md`, sizes from `desk/hub/lead/run.rs`):

- It goes first to the session that last finished work in the same area. Warm only breaks a tie.
- A cold session still takes new work in its own area when it holds under 200k. From 200k up the Desk shows it
  as "cold: no new work" and starts a fresh session instead.
- A closed session can't take work at all.

What that means for the idea:

- **It fits.** Warm is exactly "cheap to continue now", which is what you want in front of you. Cold is "still
  mine to wake, costs one re-read". A folded group says that correctly.
- **Cold must not look dead.** The Desk will keep waking cold sessions. When it does, the row should move back
  up to the list by itself. The Cold group needs its count on the header and each row its size ("142k"), since
  size decides whether the Desk will use it.
- **Today's words get in the way.** The Desk column already has Older (cold, no item) and Closed (rested, no
  item). That "Closed" is wrong: those sessions are open and the Desk can wake them. The Sessions tab uses
  Closed for sessions that really ended. One word, two meanings. Resting should not be shown at all; it is
  memory housekeeping.
- **A session holding an item stays in the list**, cold or not, while the item is open or waiting for your
  check. Otherwise the thing you need to check hides in a folded group.

## Recommendation

Three plain states, the same in the Desk column and the Sessions tab, on every machine:

1. **In the list:** working, asking you, warm, or holding an item that isn't done.
2. **Cold** (folded, count on its header): cache gone, no open item. Still open; the Desk wakes it when the
   work is in its area. Rested or not makes no difference to where it shows.
3. **Closed:** really ended, chat kept, resumable as today.

And one new rule that moves Cold to Closed without you:

- a cold session with no open item, not starred, not a Desk's lead, with no question waiting, closes after
  3 days idle;
- one the Desk already won't give new work to (cold and 200k or more) closes after 1 day;
- on the other machine too. When that machine can't be reached, the close waits until it can.

Closing keeps the chat and the record, so a wrongly closed session costs one Resume.

**Cost.** About a day of one session's work:

- one new routine beside `rest_idle` with its tests, plus the close path for a session on another machine;
- the two lists regrouped under the same rule, and the Desk column's "Closed" and "Older" folded into Cold;
- the lead's text updated so it reads Cold as usable;
- the first run closes about 1,000 sessions at once. The Closed list shows the newest 30; the rest stay
  reachable from History and search. Worth doing that first run with a count shown to you before it goes.

The Cold group alone is about half that, but it leaves 1,100 sessions open and growing.
