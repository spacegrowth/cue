# Why messages to sessions get stuck

Review for Desk item #1342, 2026-12-05. Investigation only: no code was changed, nothing was sent to a real session.

## What is wrong, in plain words

You are right: the Board's chat never did this, and it started when the Desk lead, item chats and loops came in.

- **Before**, a session was a program running in your own terminal window. It was always on. Cue typed your message
  into it and waited. If it was slow, Cue kept waiting and said so. Nothing was ever shut down.
- **Now**, Cue runs every session itself, out of sight, so the Desk and loops can start and use sessions without you.
  That switch was made for all sessions at once, the Board's too. Since then:
  1. Sessions are put to sleep when idle, so your message often has to start one first.
  2. Cue can't tell for sure that a session read your message. It guesses with a stopwatch. When the stopwatch runs
     out, it shuts the session down and tells you the message didn't go. Often the session was fine, just slow.
  3. Cue itself now sends sessions more messages than you do. Yours wait in the same line as Cue's. One Cue
     announcement once woke about 250 sessions together; the Mac choked and 188 messages were marked failed.
  4. On the Desk, a session marked "didn't wake" makes the lead move its item to a fresh session. That is the "sent
     to a fresh session" you see, and the work the old session had in its head is lost.
- Every repair so far added another stopwatch. That is why it keeps coming back.

**Sessions with no terminal are not the problem.** The Board chat ran them from Nov 7 and they sent fine. Back then
there was no 50-second rule (added Nov 24), no 15-second or 5-minute rule (Dec 2), and Cue wrote to them hardly at
all. What broke sending is what was piled on top since, not running Claude without a terminal. The fix gets that
Board chat back, for every chat.

**The one fix:** sending goes back to how the Board's chat worked, for every chat: hand the message over once, show
honestly where it is, keep waiting, and never shut a session down on a stopwatch. The steps are at the end.

## The old Board chat against each newer chat

All of them still enter the same code (see "One path for everything"). What differs is what happens to the session.

| | Old Board chat (terminal) | Session chat now | Item chat | Desk lead chat | Loop chat |
|---|---|---|---|---|---|
| Is the session running when you send? | Always | Asleep after 30 idle minutes; restarted after 5 idle minutes | Same | Same | Same |
| How the message goes in | Typed into its terminal | Written to a hidden program Cue started | Same | Same, after a Desk summary is put in front; a parked lead is started first | Same |
| How Cue knows it was read | Watches for up to 10 minutes; says "hasn't seen it take this yet" | 15 or 50 second stopwatch | Same | Same | Same |
| When the watch runs out | Nothing is shut down; your message stays, with Send again | Session shut down, message marked failed | Same, then the lead is told to move the item to another or a fresh session | Same | Same; the round stalls |
| Who else writes to it | Almost nobody | Cue's notices now and then | Cue: routes, send-backs, notes, settings changes | Cue: every Desk change | Cue: every round |

Where each row is in the code:

- Old path: `hub/send.rs:417-453` (typing), `hub/typed_watch.rs:10-18` (30 s then a 10 minute watch, no closing).
- Sleep and restart: `hub/rest.rs`, `config.rs:257` (30 minutes), `hub/hosted.rs:35, 370` (5 minutes).
- Stopwatches and shutdown: `hub/hosted.rs:27, 32, 414-499`.
- Desk moving the item: `desk/hub/lead/feed.rs:128-129` ("didn't wake… ROUTE it to another session, or to new").
- Desk lead extras: `desk/hub/lead/send.rs:53-72` (summary in front, start if parked, messages held while it starts).
- Loops: `hub/loops/runner.rs:339-344`.
- Cue as sender: of messages still on record about 940 are Cue's and about 670 yours.

### Why the old Board chat never got stuck

It did almost nothing, so there was almost nothing to go wrong:

- **The session was always on.** Your terminal kept it alive. No message ever had to start one.
- **Sending was typing.** Cue typed your words into the terminal and pressed Enter, as you would by hand. Claude
  Code's own box took it from there, and queued it itself when the session was busy.
- **Cue only watched.** No sign of a turn starting: Enter once more, then a 10 minute watch with "Cue hasn't seen it
  take this yet" on the bubble.
- **Nothing was shut down, ever.** The worst case was a bubble saying it may not have gone, with Send again. The
  session, and what it had in its head, stayed.
- **Only you wrote to it.** No Desk, so no routes, notices or announcements from Cue in the same line.
- **No sleeping.** Cue didn't own the program, so it couldn't end it to save memory.

It was not flawless: a message could now and then stay in the terminal's box, or run as a command. Those failures
were visible and cost nothing. It had no safeguards and needed none, because the terminal and Claude Code did the
hard parts. Once Cue ran sessions itself it took on three jobs it had never had: starting them, keeping them alive,
and knowing whether a message was read. Every stuck message on record comes from how it does those three.

So the newer chats did not add a different way to send. They added: sessions that sleep, a guess in place of
waiting, a shutdown when the guess says no, an automatic move to a fresh session on the Desk, and a lot of Cue's own
traffic in the same line.

## The short answer

Every message, from every place in the app, goes down one path. That path now has three timers on it that **kill the
session** when it is slow, and each was added as a stopgap for a hang nobody found the cause of. So one real fault
(Claude Code sometimes ignores a message handed to it) has been covered by rules that turn "slow" into "failed":

1. A session that sat idle 5 minutes is closed and started again before your message goes to it.
2. A running session that doesn't echo your message within 15 seconds is closed and started again.
3. A session started again has 50 seconds to pick the message up, or it is closed and the message is marked
   "it started but didn't pick up your message within 50 seconds".

None of these timers looks at whether the session is actually alive and busy, whether the Mac is overloaded, or
whether the connection to the other machine is up. When any of those is true, healthy sessions get killed and good
messages get marked failed.

What the stored data says, plainly:

- The "50 seconds" failure is **almost entirely one event**: 188 of the 197 on record happened on Dec 3 between 08:16
  and 08:28, when one settings change made Cue message about 185 sessions at once. 180 of those 197 were false alarms:
  the session did take the message, minutes later.
- **Today's real problem is the 15-second restart.** It fired on the Desk lead at 09:50 today and on item sessions
  on Dec 4 and 5. Each costs about 20 seconds of "Sending…", and Claude Code's own log shows the process really did sit
  on the message. This is the one true bug underneath; its cause is still unknown.
- For the other machine, the record shows **no failures at all** (0 of 142 messages), and wakes there take half a
  second. But the ways a message stalls there (below) leave no record, and Cue keeps no log of the connection, so "no
  record" is not "no problem". This part is the least proven.

## One path for everything

This is why it feels "across the board": it is.

| Where you type | How it enters | Then |
|---|---|---|
| A session's chat (Board, mini window) | `ui/box/send.js:82` → `ipc/chat.rs:142` `send_to_session` | `hub/send.rs:334` `send_saved` |
| An item's chat | same call (`boxToSession`, with "About #n" in front) | same |
| The Desk lead's chat | `ui/desk/act.js:147` → `desk_send` → `desk/hub/lead/send.rs:17` (starts the lead first if parked) | same |
| Cue's own words (notices, routes, hand-offs) | `hub/send.rs:314` `tell` | same |
| A card's Reply | `hub/send.rs:116` `reply` | same gate, then `deliver` |

From `send_saved` on:

1. **The gate** (`hub/send.rs:51` `wait_turn`): one message at a time per session, in order. A message waits up to 45
   seconds for the one before it, then fails.
2. **Deliver** (`hub/send.rs:395`): every session Cue starts is hosted since Nov 24 (#892), so nearly all go to
   `send_saved_hosted` (`hub/send.rs:461`). If the session is at work the message is kept in Cue until its turn ends.
3. **Hand over** (`hub/hosted.rs:237` `send_to_hosted_held`), still holding the gate:
   - idle 5 minutes? close it (`fresh_if_long_idle`, line 370);
   - not running? start it again on its conversation (`wake_hosted`, line 395);
   - copy pictures to its machine if it's on one;
   - write the message to it.
4. **Wait for "taken"**: nothing in Cue waits; the agent's own output settles it. Claude prints a start-of-turn line
   when it reads a message (`hosted/translate.rs:65-70`) and echoes the message (`translate.rs:105-113`). Either marks
   the message taken (`hub/hosted.rs:716-765`).
5. **The timers** (`hub/hosted.rs:346-357`): 50 seconds if it was started for this message (`wake_check`, line 414),
   15 seconds if it was already running (`take_check`, line 449).

On another machine the only difference is step 3's transport: one ssh connection per machine to a small host program
there (`hosted/on_machines.rs:24`, `hosted/hosts.rs:426-440`). The same three timers apply
(`hosted/running.rs:49` says yes for every kind of host).

## Causes, most important first

Each says what is proven and what is a guess.

### 1. Claude Code sometimes ignores a message handed to it right after a turn ends (the real bug)

**Proven it happens. Cause unknown.**

- Today, Desk lead: Claude Code's debug log shows its turn's Stop hooks finishing at 09:50:01.8. Cue handed it your
  message at about 09:50:02.5. For the next 18 seconds the log shows no sign of reading it (only a settings file write
  and an "idle" line), until Cue closed it at 09:50:20. The fresh process took the message 1.5 seconds later.
- Same pattern on item sessions on Dec 4 (07:31) and Dec 5; one per day on record, but threads only keep recent
  messages so the real count is higher.
- First seen Dec 2 on a Desk lead (commit `c8304831862`: "stayed alive but stopped reading its input after a turn").
- **Guess:** it is tied to the moment just after a turn ends, not to sitting idle a long time. In today's case the
  process had been up 58 seconds. If so, the 5-minute rule (cause 2) aims at the wrong thing.
- **Guess:** hooks that run in the background at turn end may be involved; the lead's log shows one being put in the
  background 0.7 seconds before the message arrived. Not tested.

#### What step 6 found (#1348, 2026-12-05)

Investigation only; nothing in Cue changed. Cue's host program keeps a record of every line it writes into a
session and everything the session prints (`host/<id>/sessions/<session>/log.jsonl`), and hosted Claudes keep a
debug log (`agent-debug/`). Both were read, not changed. The tests ran throwaway Claudes in a scratch folder, never
through Cue and with no Cue hooks.

**It is almost only the Desk lead.** Every message written into a session right after its turn's result, before it
printed anything else, across all host records (Nov 20 – Dec 5):

| Session | Taken | Never taken before Cue closed it |
|---|---|---|
| This project's Desk lead | 256 | 24 (about 1 in 12) |
| The loops Desk's lead | 149 | 4 |
| Every other session together | about 4,950 | 8 |

Slash commands, which Claude never echoes, are left out. The lead's lost lines run from 87 bytes to 64 KB; most are
the full Desk summary (12 to 64 KB).

**What the stuck moments have in common** (Dec 4 02:07, Dec 4 14:06, today 16:36, 17:50, 18:44 UTC):
- The lead had been started again (resumed on its long conversation) seconds to a few minutes before.
- Often it went: started with a message; a second message came in right at that turn's end and ran a short turn;
  a third came in right at that short turn's end and was never read (Dec 4 02:07 and today 17:50 exactly).
- Claude's debug log shows the turn ending, its Stop hooks finishing, then nothing about the new message: no
  UserPromptSubmit hook, no new turn, until Cue closes it about 19 seconds later. A fresh start takes the same line
  in about a second.
- After a normal turn end Claude starts a small "prompt suggestion" request (Cue turns suggestions on), and a
  message that comes in cancels it. In two hangs that request never started; in the other two it ran to its end
  instead of being cancelled. So Claude wasn't reading its input during that time.

**Ruled out by tests** (a throwaway Claude, each next message written 0 to 1 second after the turn's result; every
one taken in 0.8 to 1.8 seconds, about 150 hand-overs in all):
- no turn-end hooks; a normal Stop hook; a background (`async`) Stop hook; the relay plugin's kind of background
  hook (`asyncRewake`), both one that ends at once and one that keeps polling;
- prompt suggestions on, as Cue starts sessions;
- fast mode on while it's refused for credits (the lead runs with `{"fastMode":true}`; every one of its requests
  now gets that refusal and a retry; the same refusal shows in turns that went fine, so it isn't the cause);
- a resumed conversation of about 75k tokens, several messages per process, as the lead gets them;
- your own Claude settings, plugins, connectors and Cue's Desk skills folder, with hooks off;
- 42 KB messages written the way Cue's host writes them (the line, then its newline as a second write).

**Not tested, so still open:** a conversation as big as the lead's (160k to 360k tokens, 1M window), the live
hooks (they report to the running Cue), and Cue's host program itself in place of the test's direct pipe.

**One thing in Cue makes the record weaker than it looks:** the host notes a line as written once it's queued, not
once Claude has read it. `host/src/child.rs:118-135` returns "written" after 500 ms even when the line still sits in
the pipe because Claude isn't reading, and at once when a line is queued behind another (`write_lines`, line 361).
So "the host wrote it" doesn't yet prove Claude received the bytes. A 12 to 64 KB Desk summary doesn't fit in a pipe
at once, so if Claude stops reading, the lead's line is exactly the one left half in the pipe.

**What follows:**
- Cue side (filed as its own item): the host records a line as written only once all of it is in the pipe, and
  logs any write still waiting after 500 ms. The next hang then says whether Claude stopped reading its input
  (its side) or read the line and dropped it (also its side, but a different bug).
- Report for Claude Code, ready to send once the next hang is caught with that log: "In `-p --input-format
  stream-json` mode with prompt suggestions on, a resumed session with a large conversation sometimes doesn't read
  a user line written within a second of its `result`. The debug log shows Stop hooks finishing, then no
  UserPromptSubmit and no new turn for 19+ seconds; the prompt-suggestion request after that turn either doesn't
  start or isn't cancelled. A fresh process given the same line takes it at once. About 1 in 12 such lines on one
  long-running session, almost never on others." Include one debug log and the matching host record.
- Until then, step 1 of the fix (stop closing sessions on a stopwatch) leaves the line in the pipe; whether Claude
  then reads it late or never is the question the new log answers.

### 2. The 5-minute rule turns most of your messages into a full restart

**Proven in code; cost partly measured.**

- `hub/hosted.rs:35, 370-391` (commit `7cdb7f57b06`, Dec 2, shipped in 0.1.91): any Claude idle 5 minutes is closed
  and started again before your message goes. You rarely write to a session within 5 minutes of its last reply, so
  this is the normal case now, not the exception.
- The Desk lead was started 8 times between 08:33 and 09:50 today (its debug logs).
- A restart alone is cheap when the Mac is calm (median 1.6 s, 9 in 10 under 6 s). But it puts every such message
  under the 50-second kill rule, and a fresh start can open with an automatic compaction: today's 09:49 start spent 45
  seconds compacting before doing anything else.
- It applies to sessions on another machine too, where the restart goes over ssh.

### 3. The 50-second rule kills sessions that are only slow

**Proven, with numbers.**

- `hub/hosted.rs:27, 414-440` (#857, Nov 24). The clock starts when the process is launched, not when Claude is up:
  for Claude, "ready" is always true (`hosted/protocol.rs:45`), so its whole start-up counts against the 50 seconds.
- Dec 3: 271 sessions were started at once. Start-up to first prompt went from 1.6 s to a median of 127 s (max 188 s).
  188 messages were marked failed; 180 of the 197 ever recorded were later taken anyway.
- The rule closes the process when it fires. On Dec 3 that meant killing sessions that were halfway through starting,
  making the pile-up worse.
- 17 messages from that day are still marked failed, and those bubbles still show the "50 seconds" text today. That
  is likely part of why you "keep seeing" it.

### 4. One settings change messaged every session, including sleeping ones

**Proven.**

- 186 of the 188 failed messages on Dec 3 are the same Cue notice: "Ask me before, changed by the user just now…"
  (`desk/one_way.rs:536-544`), sent to every Desk session (`desk/hub/core/members.rs:101`).
- A message to a sleeping session starts it. So one click started about 250 Claude processes, twice (08:15 and 08:26).
- It was not needed for sleeping sessions: each start already gives a session the rule as it stands then
  (`hub/hosted.rs:110-118`).
- Nothing limits how many sessions Cue starts at once.

### 5. One jam blocks every session on this Mac

**Proven it happened; exact mechanism not traced.**

- All sessions on this Mac share one connection to Cue's host program. On Dec 3 Cue's lock log shows waits of 142,
  196 and 438 seconds on that connection's outgoing side, and a 60-second hold released in the same second 65
  failure verdicts landed (08:19:17).
- Two messages that day failed with "cue-host didn't answer" (the 20-second limit, `hosted/host_link.rs:21`).
- Today: an 8-second lock wait at 09:44 delayed one hand-over to 19 seconds.

### 6. Other machine: a dropped connection is treated as a hung session

**Proven in code. Not seen in the record, because nothing records it.**

- While the connection is down Cue assumes the session is running (`hosted/hosts.rs:501-506`) and holds your message
  for when it's back (`hosted/remote.rs:159-162`), reporting it as handed over. The window shows "Sending…".
- 15 seconds later the hung-session rule fires, sees "running, not taken", and closes it. That throws away the held
  message (`hosted/hosts.rs:492-496`). The restart then fails because the machine can't be reached, and the message
  ends as "didn't wake".
- A silently dead ssh connection takes about 45 seconds to be noticed (`machines/mod.rs:109`), and each request waits
  20 seconds meanwhile.
- If the connection drops inside the 50 seconds, the "taken" news arrives late and Cue has already declared failure
  and closed (or failed to close) a session that had your message.
- After a failed close, Cue sends the pending messages again under new ids (`hub/hosted.rs:488-492`); if the old
  process is still alive it can get the message twice.
- Before the hand-over there are up to four ssh calls with a 5-minute limit each (`hosted/agent_check.rs:77`,
  `hub/hosted.rs:906-921`, uploads, host set-up). During these the window only says "Sending…".

### 7. A second message can fail while the first one is still starting the session

**Proven in code; small.**

- The gate is held through the whole restart (step 3 above). A second message waits at most 45 seconds
  (`hub/send.rs:12`) and then fails with words about "typed into its terminal", which is wrong for these sessions.

### 8. Cue can't show what happened

**Proven.**

- The send timing from #1331 is switched on (the switch file was made at 08:40 today) but the installed app was built
  at 08:39 from the commit before it, so no `sends.log` exists.
- Cue's own error lines (restarts, held lines, connection drops) go to standard error, which is kept nowhere.
- No log records the other machine's connection going down or coming back.
- Chats keep only recent messages' delivery steps (26 of today's 89), so older failures can't be counted.

## What regressed, and when

| Date | Change | Effect |
|---|---|---|
| Nov 24 | #857: 50-second wake limit, closes the process | First 9 failures the same day |
| Nov 24 | #892: every session Cue starts is hosted | All sends now depend on this path |
| Dec 2 08:09 | `c8304831862`: idle session that takes nothing in 45 s is restarted | Stopgap for cause 1 |
| Dec 2 11:01 | `61e95c93577`: 45 s cut to 15 s | Fires on real hangs and on any 15 s stall or dropped connection |
| Dec 2 12:10 | `7cdb7f57b06`: restart after 5 idle minutes | Most messages now restart the session first |
| Dec 3 08:15 | Settings notice to ~185 sessions | The 188-failure burst |
| Dec 3 19:10 | 0.1.91 released with all three stopgaps | |

## What this review could not see

- Any other computer's own Cue data. If "a different machine" means Cue running on another Mac, none of its records
  were read.
- What happened to messages already dropped from chats.
- Whether cause 1 also happens on the other machine.

## The one structural fix: every chat sends the way the old Board chat did

The rule: **hand the message over once, show where it really is, keep waiting, never shut a session down on a
stopwatch.** One piece of code does this for every chat, on this Mac and on another machine. Nothing is built yet.

**This is not a move away from sessions that Cue runs itself.** They stay: the Desk, loops, sessions on another
machine and sessions that keep going while Cue restarts all depend on them, and terminals can't do any of that. What
comes back from the old Board chat is only its manners: wait, say where the message is, never shut a session down.
Cue keeps running the sessions; it stops guessing about them.

In order, each step usable on its own:

1. **Take the shutdowns out.** Remove the 5-minute restart and make the 15 and 50 second watches only change what the
   bubble says ("still starting", "hasn't read it yet", with Stop and Send again). They close nothing. On the Desk, a
   slow session no longer makes the lead move its item to a fresh one; only a session that has really ended does.
   This alone removes almost every failure on record (causes 2, 3, and the Desk's fresh-session moves).
   Cost until step 3: the rare real hang (cause 1) waits for you to press Send again instead of restarting itself.
2. **Cue's own messages stop competing with yours.** A notice to a sleeping session waits and is read when that
   session next starts; it never wakes one. Yours go ahead of Cue's in the line. Cue starts at most a few sessions
   at a time, the rest shown as waiting (causes 4, 5, 7).
   *Done (#1344):* `hub/quiet.rs`. A notice (kinds Notice and Saved, and Desk news to a session that isn't a lead)
   to a resting hosted session is held and handed over right after the next message that reaches it. Work for it
   (briefs, routes, answers, nudges…) still starts it; two Desk-kind messages that ask for work ("the Desk is
   resumed: carry on", answers to held steps) were re-kinded so they still do. A session's line puts yours ahead of
   Cue's and other sessions' (`send.rs wait_turn_cue`). At most 3 resting sessions start at once for messages; a place
   is held until the session takes its message, 50 s at most; the rest say "Waiting to start". A message behind
   one that is starting the session waits on instead of failing after 45 s.
3. **A receipt in place of the guess.** The small program that runs each session keeps an inbox for it. Cue hands
   the message over and gets "received" back; that program starts the session if needed, delivers it, and reports
   each step as a fact: received, starting, delivered, read. If the session has truly died it restarts it with the
   inbox intact, so nothing is lost or sent twice. The stopwatches from step 1 are then deleted (cause 1's 20 second
   waits, cause 3).
   *Done (#1345, with #1349 folded in):* cue-host keeps an inbox per session (`host/src/server.rs`: a `write` with a
   `text` is a message of yours). It answers once it has the message (received), records `delivered` only once the
   last byte is in the session's input, and notes in the session's log any line still not all in after 500 ms and
   when it finally went (`host/src/child.rs`), so the next hang says whether Claude stopped reading its input. A
   message stays in the inbox until Cue says it was read (`took`): a session whose agent exits first gets it again
   when it starts, and Cue starts it again for it (`hub/hosted.rs restart_for_kept`); ending again before reading
   it says it didn't wake. A close of a running session empties its inbox; Cue empties it too whenever it says a
   message didn't go, so Try again and Send again send it once. The bubble says where the message is
   (`Exchange.step`: waiting, starting, received, delivered; read is taken). The 15 and 50 second watches are gone;
   Stop and Send again show on a message still on its way after 15 seconds, by the window alone; on one delivered
   (all of it in the session's input, so a slow session reads it when its turn starts) only after 3 minutes.
   Seen live the same day: a 41 KB Desk summary to the lead was answered "written" after the old 500 ms wait without
   all of it going in, and nothing came back until Send again started it afresh; with receipts that message stays at
   "received", the host's log notes it isn't all in, and Send again is offered, which is right for it. Cue's own children
   (when cue-host can't be reached) have no inbox: theirs say delivered once written, and an exit before reading
   says it didn't go, as before. The inbox lives in the host's memory: a host that dies takes it with its sessions.
4. **The same on another machine.** The inbox lives beside the session there. A dropped connection only changes what
   you see ("waiting for the connection"); the message is safe and goes once (cause 6).
   *Done (#1346):* the other machine's cue-host is the same program, so step 3's inbox already lives beside its
   sessions. What was left was the gap before a message reaches it: with the connection down, Cue holds the message
   in the session's outbox (`hosted/remote.rs`) and now says so (`Exchange.step` "connection": "Waiting for the
   connection", no Stop or Send again, since it goes on its own). When the connection is back the outbox goes in
   order, under the same ids (the host skips a line it already has, so it goes once), and each message the host took
   is said received (`HostedEvent::Received`), then delivered and read as in step 3. No stopwatch looks at it, so a
   drop no longer reads as a hung session or closes it (step 1 took those out). Still open: the outbox lives in Cue's
   memory, so a Cue that quits while the connection is down loses what it held (said on its next launch as any
   unsettled message), and a silently dead connection still takes about 45 s to notice (cause 6's other points;
   step 5's log will show how often).
5. **A record of every send.** Each step of each message, and every connection drop, written to a log, in every
   build. The next problem is read from the log, not guessed (cause 8). Clear the 17 stale "didn't wake" bubbles.
   *Done (#1347), development only as #1331 was:* #1331's `sends.log` (`send_timing.rs`, docs/dev/send-timing.md) now
   lists each send's steps in the order they came, with steps 2 to 4's facts (waiting, starting, connection, received,
   delivered, queued) beside handed, stuck, restarted and taken, and how one that wasn't taken ended (didn't wake, not
   sent, stopped). Each cue-host connection that drops, on this Mac or a machine, is a line, and another when it's
   back with how long it was down (`hosted/host_link.rs lost`). On launch, a message still marked "didn't wake" by the
   50-second stopwatch #1343 took out is cleared to an ordinary message, its record saying why
   (`sessions/delivery.rs clear_stopwatch_no_wake`); one that really didn't wake (its agent exited, or wouldn't start)
   stays.
6. **Find the real hang** (cause 1) off the live app: hand a message to a session within a second of its turn
   ending, with and without turn-end helpers running. Fix it or report it to Claude Code. With step 3 in place this
   no longer costs you anything while it is looked for.
