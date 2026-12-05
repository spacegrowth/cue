# Second look: why "Send again" still shows, and why the status line has gaps

A follow-up to [send-reliability-review.md](send-reliability-review.md), after its fixes #1343, #1344 and #1345 had
shipped (the app in use was built at 14:15 on Dec 5, so it had those three and not #1346). Review only: nothing in Cue
was changed. Everything below was read from Cue's records without changing them: the send log, the host program's
record of the Desk lead's session, the lead's own conversation file, and the code.

## In plain words

- **This time "Send again" was right.** Your message to the Desk lead at 14:37:40 reached the lead's machine at
  once, but the lead was not reading what came in. It had been sitting idle for 15 minutes, right after Claude
  squeezed its own long conversation down (compacted it). It would have sat there. You pressed Send again 37 seconds
  in, the lead started fresh, and it read your message 2 seconds later.
- **The lead is the only session this happens to.** Across every session's record since the new receipts shipped,
  the host program noted "it isn't reading its input" three times, all three on the Desk lead, all three on the long
  Desk summary Cue sends it after it starts or compacts (33 to 41 KB).
- **The lead keeps growing far past the size Cue means it to have.** Cue is meant to squeeze it down at 200k, but
  only once it has gone quiet long enough for its cache to run out. The lead is never quiet that long, so it grows
  to about 467k, where Claude squeezes it down itself, five times on Dec 5, each taking 33 to 62 seconds and each
  set off by the next message that arrives. That message waits the whole time.
- **The gaps and the stray dot are drawing mistakes.** Stop and Send again are hidden, not left out, for their first
  15 seconds, so they still take up room (the gap), and the dot in front of them is not hidden with them (the stray
  dot). Their 15 seconds also start over every time the chat is redrawn, so they blink in and out. Your two
  screenshots, taken the same minute, show both states.

**What to fix, in order:** Cue does what your Send again did, by itself, but only when the host says the session
isn't reading and the session is doing nothing else; the lead is squeezed down between turns once it passes its
size, not when it goes quiet; and the status line draws Stop and Send again only when they are meant to show, with
nothing in their place before.

## What happened at 14:37

Times are this Mac's. Sources: `~/Library/Logs/Cue/sends.log` (line 110), the host's record of the lead
(`host/<id>/sessions/937b2bc1…/log.jsonl`, seq 363 to 378), the lead's conversation file.

| When | What |
|---|---|
| 14:21:51 | A Desk update reaches the lead. Claude finds its conversation at 467k and compacts it before answering (46 s). |
| 14:22:42 | The lead answers and its turn ends. It is idle from here. |
| 14:37:40 | You send "You never answered me about the handoff…". Cue hands it to the host in 0.6 s. Because the lead compacted, Cue sends the whole Desk summary and rules with it: one line of 40,829 bytes. |
| 14:37:41 | Host: "a line of 40829 bytes to its input isn't all in after 500 ms: it isn't reading its input". The bubble says **Received · on its way into the session**, which is true: the host has it, the lead has not taken it in. |
| 14:37:55 | 15 s on: Stop and Send again appear (the window's own timer, #1345). |
| ~14:38:15 | Send again is pressed (inferred: no stopwatch closes sessions since #1343, and your first screenshot shows the button; the record itself doesn't say who stopped it). The lead's program is stopped (exit 143), the host notes the half-written line failed ("Broken pipe"), and the lead is started again with the message still in its inbox (#1345). |
| 14:38:17 | The new program takes the same 40 KB line in 2.1 s and starts answering ("Sorry, I missed that one…"). Send log: taken at +37,059 ms. |

So the session was not busy. Nothing was running, nothing was compacting. It had simply stopped reading its input, and
only a fresh start got it reading again. In that state Send again is the right button; the problem is that you had to
press it.

## The same thing, three times, only on the lead

The host program has written "it isn't reading its input" since #1345 shipped. Every session's record was searched:
one session has these notes, the Desk lead's, three times (seq 2, 83, 364). Each time the line was the whole Desk summary
(33 to 41 KB); twice the lead had to be started again for it (exit 143, then taken in 2 to 5 s once up).

This matches what #1348 found (one in twelve messages lost on the lead, almost none anywhere else) and now settles its
open question: Claude stopped reading its input; it did not read the message and drop it. The new fact from the
14:37 case: it is not only "a message sent just as a turn ends". The lead had ended its turn 15 minutes earlier, right
after an automatic compaction, and was still not reading.

**Guess, not proven:** something in Claude's program, after it compacts a very large conversation, or in a resumed
session of this size, stops it reading its input until it is restarted. The report #1348 drafted for Claude Code
holds; it can now include this host record, which proves it is the reading that stops.

## Why the lead grows to 467k

- Cue's mark for the lead is 200k (`config.rs:245-249`, `desk.lead_handoff_k`).
- But Cue only acts on the mark once the session's cache has run out (`desk/hub/lead/run.rs:523-527`: "Cue will
  compact it when its cache runs out"). That waits because squeezing a session whose cache is still warm costs more
  than waiting (#1291).
- The lead gets a message every minute or two, all day, so its cache never runs out. Cue never acts.
- Claude then compacts it itself at about 467k. On Dec 5 that happened five times, each taking 33 to 62 seconds
  (the conversation file's `compact_boundary` entries: 61.9, 43.1, 33.3, 44.7, 46.0 s), each started by an incoming
  message, which waits for it to finish.
- After each, Cue sends the whole Desk summary and rules again (`desk/hub/lead/block.rs:181-185`), the 33 to 41 KB
  line, which is the kind of line the lead then fails to read.

So the large size causes three things you see: a long wait on the message that sets off the compaction, a very large
next message, and the not-reading state that seems to come with it.

## Should "Send again" show while a session is merely busy?

No, and mostly it doesn't: a session at work or compacting that Cue knows about shows **Queued · goes in when it's
free** instead (`ui/chat/thread.js:229`). But two gaps remain:

1. **Claude's own compaction is not seen as busy.** Cue marks a session compacting when it sees the start (`compacting_ms`),
   but a compaction Claude starts on its own, set off by your message, shows only as "Received" for 33 to 62 seconds,
   and after 15 seconds Stop and Send again appear. Pressing Send again there throws away a compaction half done.
   *Proven in code; not seen in this case, which was later.*
2. **The 15 seconds counts from the last redraw, not from when you sent.** It is a style animation
   (`ui/styles/messages.css:76-79`), and the chat is redrawn often, so it restarts. On a busy chat the buttons may
   never appear; on a quiet one they appear 15 seconds after any redraw.

When should it show? Only when the host says the session isn't reading **and** Cue sees the session doing nothing
else (no turn running, not compacting). Better still, Cue does it itself in that case (below), and Send again stays for
the rare case where even that fails.

## Should a busy session compact between turns?

Yes, for the lead, once it is over its mark. The reason to wait for the cache to run out (#1291) is cost, and it
only holds for a session that goes quiet. The lead never does, so the waiting means Claude compacts it anyway, at
about twice the size, at the worst moment: holding your message. Compacting right after a turn ends, when no message
of yours is on its way, costs the same once and moves the wait to a moment nobody is waiting.

For other sessions the same rule can apply once one passes its mark (400k), but they rarely do; the lead is the one
that matters.

## The gap and the stray dot

From `ui/chat/thread.js:224` and `ui/chat/render.js:484`:

- **The gap at the right.** Stop and Send again are in the line from the start, only hidden
  (`visibility: hidden`). Hidden things keep their room, so "Received · on its way into the session" sits to the left
  of where it should, with an empty space to the right (second screenshot).
- **The stray "·".** The dot before the buttons belongs to the line's action area, not to the hidden part, so it shows
  on its own until the buttons do: "on its way into the session ·".
- **The blinking.** As above, the 15-second timer restarts on every redraw, so the same message shows the buttons, then
  not, then again (first and second screenshots, same minute).
- **The small gap before "Received".** That is the faint "◌" mark every "on its way" line starts with; at that size and
  colour it reads as a blank.

## What #1345 already covers, so nothing is done twice

#1345 (still at work on Dec 5) shipped the inbox, the receipts (received, delivered, read), the step words on the
bubble, the restart with the inbox kept when a session's program ends, and the 15 s / 3 min timers for Stop and Send
again. All of the drawing fixes below are to lines #1345 wrote, so they belong with #1345's session rather than a new one.
#1346 (the other machine) is not involved here.

## The fixes, in order

1. **Cue restarts a session that isn't reading, by itself.** When the host says a line isn't going in, and Cue sees
   the session idle (no turn, not compacting) for about 10 seconds more, Cue does what Send again does: stops the
   program and starts it again with the inbox kept (the restart path #1345 added). It is set off by the host's fact
   plus the session being idle, not by a stopwatch on a busy session, so it never closes a session at work. Log it
   in the send log as its own step.
2. **The lead compacts between turns once over its mark.** When the lead is over 200k, Cue compacts it right after a
   turn ends, if no message of yours is on its way, instead of waiting for its cache to run out. Then Claude never
   reaches its own 467k compaction, your messages never wait for one, and the full summary goes out at a quiet moment.
3. **Claude's own compaction shows as busy.** When Claude starts compacting on its own, the bubble says so
   ("Compacting · reads it after") and offers no Send again until it is done.
4. **The status line draws only what is meant to show.** Stop and Send again (and their dot) are left out until they
   should show, counted from when the message reached its step, not from the last redraw; no hidden room, no lone
   dot, no blinking. The faint mark before "Received" goes or is drawn so it does not read as a gap.
5. **Send the report to Claude Code** (drafted in #1348) with the three host records above. A fix on their side makes
   step 1 rarely needed.

Steps 1 and 3 need the window to know the host's "isn't reading" note as a step of its own; today the bubble only
knows "received" or "delivered".
