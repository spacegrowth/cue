# Third look: the stuck sends are Cue's own input pipe, not Claude

Follows [send-reliability-review.md](send-reliability-review.md) and
[send-reliability-review-2.md](send-reliability-review-2.md), after their fixes (#1343 to #1347, #1361, #1362) shipped.
Review only: nothing in Cue was changed. Read without changing them: the send log, the host program's record of the
Desk lead's session, the lead's own conversation file, three screenshots, and the code from the window to the session's
input. One test was run outside Cue (below).

## In plain words

- **The cause is in Cue, and it is one line of plumbing.** Since Dec 1 (#1251) Cue hands each session its input through
  a kind of pipe that holds only 8 KB on a Mac. A message bigger than that, written to a session that is already
  running, never goes in. Not slowly: never. The ordinary pipe Cue used before holds 64 KB and takes any size.
- **Claude did not "stop reading".** The first two reviews concluded that, and every fix since was built on it. It was
  wrong. The same sessions read every small message fine, seconds before and after. Only the big line could not get in.
- **The Desk lead is hit because it is the only session Cue sends 33 to 43 KB lines to:** the whole Desk summary, after
  it starts and after it compacts. That is why it was "almost only the lead" in both earlier reviews.
- **Today's 53 minutes:** at 16:45 Cue compacted the lead between turns (the new #1362) and at once sent it the 42 KB
  summary. That line stuck. Cue wrongly marked it as read, so the new self-restart (#1361) had nothing to act on. Every
  message after it, yours and Cue's, queued behind it and the host said nothing more. Nothing reached the lead until it
  was restarted by hand at 17:38.
- **The fix that makes this impossible:** give sessions an ordinary pipe again. Then no size of message can stick, and
  the restarts, Send again and "isn't reading" notes have nothing left to recover from.

## The proof

### 1. A test outside Cue

A throwaway Claude (small model, hooks off, nothing saved, never through Cue), given its input two ways: the way Cue's
host makes it on a Mac (`src-tauri/host/src/child.rs:253-296`), and through an ordinary pipe. Each time: one small
message, wait for the answer, then one bigger message.

| Input made as | Holds, nobody reading | Second message | Result |
|---|---|---|---|
| Cue's host does (a FIFO) | 8,192 bytes | 6.9 KB | in at once, answered |
| Cue's host does (a FIFO) | 8,192 bytes | 9.4 KB | **never all in** (25 s, then stopped) |
| Cue's host does (a FIFO) | 8,192 bytes | 40 KB | **never all in** (25 s, then stopped) |
| ordinary pipe | 65,536 bytes | 40 KB | in at once, answered |
| ordinary pipe | 65,536 bytes | 150 KB | in at once, answered |

The line breaks exactly at what the FIFO holds. An ordinary pipe takes a line more than twice its own size, because
Claude drains it as it is written; through the FIFO Claude does not drain it. Why the two differ inside macOS and
Claude's input reading was not traced, and does not need to be for the fix.

The first review tested 42 KB lines too and all went in, but through a direct pipe; it listed "Cue's host program
itself in place of the test's direct pipe" as not tested. That gap was the answer.

### 2. The host's own records, before and after the change

Lines over 8 KB written to a session that was already running, and whether the session answered:

| Host program in use | Answered | Never answered |
|---|---|---|
| Nov 23 to Dec 1 (ordinary pipes) | 617 | 29 |
| Dec 1 to Dec 3 (FIFO) | 1 | 12 |
| Dec 5, since 13:27 (FIFO) | 1 | 6 (each one a "isn't reading its input" note) |

(The counts are rough: "running" means it had printed more than a dozen lines since starting, and "never answered" also
counts a line that something else was written after before any answer. The change in direction is not rough.)

- #1251 landed Dec 1 at 20:18. The first sighting of "a lead that stayed alive but stopped reading" is the next
  morning, Dec 2 at 08:09. The first review's table of what regressed did not include #1251.
- A session that is just starting usually does take the big line (after 1 to 5 seconds), which is why a restart
  "fixed" it each time and made it look like a Claude fault that a fresh process cures.
- The other machine runs Linux, where the host uses an ordinary pipe. The first review found no failed sends there at
  all. That fits.
- Today the lead was killed and started again six times for this, each on a 33 to 43 KB summary.

## What happened from 16:45 to 17:38

Times are this Mac's. Sources: `sends.log` lines for 937b2bc1, the host's record seq 1030 to 1098, the lead's
conversation file.

| When | What |
|---|---|
| 16:45:05 | Cue compacts the lead between turns (#1362, landed at 16:32), at 245k. |
| 16:45:40 | Compaction ends. Cue at once sends the whole Desk summary: one line of 42,284 bytes. Host: "isn't all in after 500 ms". It never goes in. |
| 16:45:40 | The send log shows that send as taken 22 ms after it was handed over. It was not: the lead's conversation file has no such message. |
| 16:55 to 17:26 | Five more sends (four of Cue's Desk updates, your "How far? I don't see anything moving" at 17:12; your "Hello" is in the screenshots but has no line of its own in the log). Each: handed over, then nothing. No "stuck" step, no restart. Your screenshots show "Sending… · Cue hasn't seen it take this yet". |
| 17:26 | Cue is installed and restarts. The host and the lead's process carry on, the 42 KB line still stuck. |
| 17:38:06 | Another message of yours: received by the host, queued behind the stuck line. |
| ~17:38:26 | The lead's process is ended by hand. The host notes the stuck line and nine lines behind it "didn't go in". |
| 17:38:36 | "are you working" goes to the fresh process and is answered in 0.7 s. It is the first thing the lead has read in 53 minutes. |
| 17:38:42 | Cue sends the summary again (39 KB) to the now running lead. Stuck again. This time #1361 sees it, restarts the lead after 10 s, and the summary goes in while it starts. |

None of the messages from 16:55 to 17:38:06 ever reached the lead: its conversation file goes straight from the
compaction to "are you working".

## Why #1361's restart did not fire

Two separate holes, both real after the pipe is fixed too:

1. **Cue marked the stuck summary as read.** A message counts as taken when the session says a turn started
   (`hub/hosted.rs:767-775`, set off by Claude's start line, `hosted/translate.rs:65-71`). A compaction ends with that
   same start line and a few lines of its own. Cue sends the summary the instant the compaction is done
   (`desk/hub/lead/feed.rs:361-371`), so the compaction's own closing lines arrived with the summary already on its
   way and settled it. With nothing on its way, the host's "isn't reading" found no message to mark
   (`hub/not_reading.rs:17-23`) and the restart check returned at its first line (`not_reading.rs:35`). Read from the
   code and the timings; not replayed.
2. **The host only speaks about the first stuck line.** One thread writes a session's lines in order
   (`child.rs:361-387`). While it is blocked on the first, later lines wait in its queue: no "isn't reading" for
   them, no "delivered", and the host still answers "received" after half a second (`server.rs:542-554`). So every
   later send looked healthy to Cue, and #1361, which acts only on the host's note, never heard anything.

Even where it does fire, #1361 is a kill and restart for a fault Cue causes itself, on every compaction and every
big summary.

## Why a newer send "drops" an older one

Two different things share that wording:

- **In the log it is only bookkeeping.** The send log keeps one open send per session (`send_timing.rs:96-111`). When
  a second begins, the first is written out as "(another send to it began)". Nothing is dropped by that.
- **The real loss is the restart.** Closing a running session empties its inbox (`server.rs:637-645`), on the idea that
  Cue sends again whatever was still on its way (`hub/hosted.rs:434-469`). Cue's list of what was on its way did not
  have these messages any more: the app had been restarted at 17:26 and the summary had been marked read. So the
  restart threw away the 17:38:06 message and everything queued before it, and on the Mac they were left looking like
  ordinary sent messages (third screenshot). What exactly happens to "on its way" messages across an app restart was
  not traced.

## 18:06: a short message stuck too. Same cause.

A one-line message of yours at 18:06:05 sat at "Received · on its way into the session" and never went in. It was not
over 8 KB, and it did not need to be: it was waiting behind a line that was. From the host's record of the lead
(seq 1379 to 1419) and the send log:

| When | What |
|---|---|
| 18:01:26 | Cue sends the lead a Desk update carrying the whole summary: 33,540 bytes. Stuck. #1361 restarts the lead 10 s later and the line goes in while it starts (3.9 s). |
| 18:05:21 | Cue sends the next Desk update, again with the whole summary: 33,431 bytes, to the lead now running. Host: "isn't all in after 500 ms". Stuck. |
| 18:05:31 | #1361 looks, and leaves it: it restarted this session under 5 minutes ago and will not do so twice in that time (`hub/not_reading.rs`, `AGAIN_AFTER_MS`). |
| 18:06:05 | Your message (about 100 bytes). The host has it ("received") and queues it behind the stuck line. |
| ~18:07 | Restarted by hand. The host notes the 33 KB line "didn't go in", and two lines behind it "an earlier line didn't go in". One of those two is yours. |
| 18:07:07 | Your next message goes into the fresh process in 0.1 s. |

- The host writes a session's lines strictly in order through one writer. One big line that cannot go in holds every
  line after it, whatever its size. That is the "short message stuck" every time so far.
- The restart at 18:01 did not "bring back" anything: every start makes a new input the same 8 KB way, so each new
  process has the same limit from its first second.
- **The restart feeds the next stuck send.** After a start, Cue's next Desk update to the lead carries the whole
  summary again (seen at 18:01 and 18:05, and at 17:38:42 after the hand restart). That is another 33 to 43 KB line into
  a running session, so it sticks, and this time inside the 5 minutes in which #1361 will not restart again. Recovery by
  restart cannot settle; only the pipe fix ends it.

## Why the earlier fixes did not catch it

- All of them (#1343 to #1346, #1361) took "Claude sometimes stops reading" as given and worked on waiting better,
  showing it better, and restarting. None looked at how the input itself is made.
- #1345's honest receipts ("received", "isn't all in") were what made the pattern visible: every note is a line over
  32 KB.
- #1362 moved the lead's compaction to a quiet moment, which was right, but it also sends the big summary straight
  after, to a running session. That made a stuck send certain after every compaction instead of likely.

## The fixes, ranked

1. **Sessions get an ordinary pipe for their input again.** This is the one that makes stuck sends of this kind
   impossible rather than recovered. What #1251 needed (no other child may hold a copy of the pipe) is kept another
   way: the host already starts each session passing on only its three streams (`child.rs:224`), so an ordinary pipe
   made for it cannot leak into a session started at the same moment. A test to go with it: a line several times
   larger than 8 KB into a child that is already reading goes in. Sessions already running keep their old pipe until
   they are next started.
2. **Nothing counts as read before it is delivered.** A turn start settles a message only if that message is all in the
   session's input; and Cue waits for the compaction's closing lines before sending the summary. This closes hole 1
   for any future cause.
3. **The host says so for every line waiting behind a stuck one,** not only the first, and Cue shows those as "waiting
   behind a message that isn't going in". Closes hole 2.
4. **A restart never loses what was on its way without saying so.** What the host still held when a session is closed
   comes back to Cue as "didn't go", with Send again, including after an app restart.
5. **The send log keeps every open send,** so "(another send to it began)" stops reading like a loss.
6. **Do not send the report drafted for Claude Code in #1348 as written.** Its claim is not what happened. If one is
   sent, it is: "a line larger than a FIFO's 8 KB written to a running session's input on macOS never drains, while the
   same line through a pipe does".

After fix 1, #1361's restart stays as a net and should almost never fire. If it still does, that is a new fact worth
a look, not noise.

## What this review could not see

- Why macOS and Claude between them do not drain a FIFO that a pipe drains. Measured, not explained.
- Which control ended the lead at 17:38, and what each of the lost messages showed afterwards beyond the screenshots.
- Whether any stuck send on record was not this. Every "isn't reading" note the host has written is a line over 32 KB;
  the first review's lost small lines fit "queued behind a big one", but that was not checked line by line.

## Later: "shown read a second before Claude had it" (#1417)

Scenario 17 of the real-Claude send tests (`tests/real/loops.mjs`, a 39 KB message sent during a `/compact`) sometimes
said a message was read about a second before Claude's conversation file held it. It is not Cue marking it early.

- **Shown on purpose:** the scenario now looks every 100 ms instead of every second. In 5 runs, 3 showed it read for one
  look (≤100 ms) while the file didn't have it yet. Each time Cue had marked it read through Claude's prompt hook.
- **The order, to the ms, from each kept run** (the host's record, Cue's record of the message, Claude's own timestamp
  on the message in its conversation):

  | Run | All in Claude's input | Claude stamps the message | Cue marks it read (prompt hook) | In Claude's file |
  |---|---|---|---|---|
  | 1 | 08:23:03.298 | 08:23:03.303 | 08:23:03.314 (+11 ms) | within 100 ms after |
  | 2 | — | 08:24:43.411 | 08:24:43.424 (+13 ms) | within 100 ms after |
  | 4 | — | 08:25:20.321 | +11 ms | — |
  | 5 | — | 08:25:42.514 | +12 ms | within 100 ms after |

- **Cause:** Claude Code stamps the message when it takes it, runs its prompt hook (which tells Cue), and writes its
  conversation file a little later. Cue's mark always came 11 to 13 ms after Claude had the message. The old 1 s look
  read the file alone, so the file's write delay showed up as a whole second.
- **Fix:** none needed in Cue. The scenario's check is now exact and strict: a read message must be in Claude's
  conversation exactly once, and Cue's "read" must come no earlier than Claude's own timestamp on it, to the ms. The
  file's delay is kept as a note on the run.
