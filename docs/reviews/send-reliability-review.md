# Why messages to sessions get stuck

Review for Desk item #1342, 2026-12-05. Investigation only: no code was changed, nothing was sent to a real session.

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

## Plan, in order

1. **See it first.** Install a build with send timing in it. Also write Cue's own error lines and every connection
   drop and return to a log file. Without this each next step is a guess.
2. **Timers stop killing.** When 15 or 50 seconds pass, ask the host whether the process is alive and what it last
   printed. Alive and starting, compacting or working: keep waiting and say "still starting". Connection down: say
   "waiting for the connection to <machine>" and do nothing else. Close a process only when it is alive, idle and
   provably has the message unread.
3. **Start the 50 seconds when Claude is up**, not when it is launched.
4. **Remove the 5-minute restart.** Cause 1 does not look like long idling, and step 2 handles a real hang.
5. **Never wake sleeping sessions for a broadcast.** They get the current rules when they next start. Limit how many
   sessions Cue starts at once (a handful), with the rest shown as waiting.
6. **Find cause 1.** Reproduce it off the live app: hand a message to a hosted Claude within a second of its turn
   ending, with and without background turn-end hooks. If it reproduces, hold a message until the turn-end hooks are
   done, and report it to Claude Code.
7. **Other machine.** Short limits on the ssh calls before a send, with their step named in the bubble; keep the held
   message across a reconnect; send again under the same id so it can't arrive twice.
8. **Clean up.** Clear the 17 stale "didn't wake" bubbles when a message was in fact taken; fix the gate's wording.

Steps 2 to 5 remove nearly every failure on record. Step 6 removes the 20-second waits. Step 7 is the one that needs
step 1's logs to confirm.

## What this review could not see

- Any other computer's own Cue data. If "a different machine" means Cue running on another Mac, none of its records
  were read.
- What happened to messages already dropped from chats.
- Whether cause 1 also happens on the other machine.
