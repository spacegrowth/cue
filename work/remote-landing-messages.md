# #1564: messages to a session on the other machine sit at "received" while an item lands

Written 2026-12-09. Read-only: nothing live was changed.

## Short answer

- **Not reproduced, and not in the records.** You said "It's not happening on this machine but on a different
  machine": the session was on the iMac, and Cue ran on this Mac (the iMac has no Cue app, only the host that runs
  sessions for this Mac). Neither Mac has a record of it:
  - this Mac's `sends.log` has no send to any iMac session after 2026-12-08 08:04, and every one before then reached
    "taken";
  - this Mac's database has no message to an iMac session since then;
  - on the iMac, no session transcript has changed since 2026-12-08 12:00. The host's records for today hold no
    `delivered` or `in` record for a message, only the agents' own startup lines at 16:34.
  So whatever you saw left no trace in either Mac's records.
- **Why there's no live reproduction:** it needs a new session on the iMac, an item from it landing, and messages sent
  during the build, install and restart. That lands a real item on main, which changes live data. And the iMac's data
  disk has 6.4 GB free, which a build in the item's copy there can use up on its own (see cause A). Freeing space is
  your call, so this stops at the code and the records.
- So the cause below comes from the code and the records, not from the moment it happened. Three things in the code
  leave a message at "received" with nothing happening. One is ruled out for this case, and two fit what you saw.
- **Are held messages delivered or lost?** Not lost. The host keeps a "received" message in that session's inbox and
  hands it over the next time the session runs (`src-tauri/host/src/server.rs:512-550`). One exception: if the session
  is closed while its messages are still waiting, Cue says they weren't taken and offers Send again
  (`server.rs:631-645`, `remote.rs` `close`).
- **Why nothing shows which step is running:** the landing step ("after landing: <command>") is shown only on the
  item's row on the Desk (`ui/desk/now_line.js:7-14`, shortened to "Updating the app" at `ui/desk/c.js:347`). The
  session's chat never gets it: nothing under `ui/chat/` reads `landing_now`. The chat shows the session's own turn,
  and that turn has ended (it said DONE), so its bottom stays empty while Cue lands.

## What "received" means

Cue sets a message's steps as follows (`src-tauri/src/hub/message_step.rs:11-19`, `src-tauri/src/hub/hosted.rs:339-353`):

| Step | Meaning | Set by |
|---|---|---|
| received | the host on that machine has it in the session's inbox | Cue, as soon as the host accepts it (`handed_step`) |
| delivered | all of it is in the agent's input | the host's `Delivered` record (`server.rs:572-575`), read back by Cue (`remote.rs:315-318`) |
| taken | the agent started reading it | the agent's own echo of it, or its prompt hook |

Stuck at "received" means one of two things. Either the host never put the message into the agent's input, or it did
and Cue never heard about it.

## Causes the code allows

### A. The host can't save its records because the iMac's disk is full (fits: likely)

- The host on the iMac writes every record (`In`, `Delivered`, and each line the agent prints) to
  `~/.cue/host/<build>/sessions/<id>/log.jsonl`, and Cue reads them from there. When a write fails, the host keeps
  the record in memory "to write later" and Cue hears nothing.
- This has happened before. The iMac host's log has 28 lines like "couldn't write …'s record 937 yet, held to write
  later: No space left on device (os error 28)", and its last line is cut off mid-word because the disk was full.
- The iMac's data disk is **99% full right now: 6.4 GB free of 460 GB.** When an item from a session on the iMac
  lands, its checks and build run in that item's copy on the iMac. A Rust build writes several GB to `target/`, so
  the build step alone can fill the disk.
- What you would see: messages handed to the host show "received". The host's `Delivered` record, and everything the
  session says after it, can't be saved, so Cue never moves the messages on and the session seems to do nothing. The
  session may in fact be working. Once space comes back, the held records go out and the messages move on together.
- This fits "during the build or install step" and "three messages all stuck".

### B. Cue restarts after landing and forgets which message the host means (fits: messages sent just before the restart)

- Cue matches the host's "delivered" record to your message through an id it keeps only in memory
  (`src-tauri/src/hosted/remote.rs:40-56`, `sent_as` / `sent_words`).
- The after-landing steps build, install and **restart** Cue. After the restart that memory is empty. A `Delivered`
  record that arrives then is thrown away with "a message Cue no longer knows" (`remote.rs:317`), so the message keeps
  showing "received" even though it reached the session.
- It moves on only once the session takes it (the agent's echo still matches by its words). If the session is
  mid-turn, or the message joined an earlier one, it can stay at "received" for good.
- What you would see: messages sent during the build or install stay at "received" after the app comes back. The
  session might answer them anyway. If it didn't, cause A or C is the reason.

### C. The session isn't running on the host, but Cue thinks it is (doesn't fit: ruled out for the iMac)

- A message for a session that isn't running stays in the host's inbox until the session next starts
  (`server.rs:531-536`), and stays at "received".
- Cue puts only its own sessions on this Mac to rest, never one on another machine (`src-tauri/src/hub/rest.rs:7-8,
  21-22`). For the iMac this happens only if the session ended and Cue missed it. Cue's regular check with the host
  catches that (`remote.rs` `match_host`) and says the session stopped.

## What was checked

- `~/Library/Logs/Cue/sends.log` on this Mac (send timing is on). It has every send to an iMac session from
  2026-12-05 to 2026-12-08 08:04, and each reached "taken" within a few seconds. The two sends to iMac sessions that
  were never taken (2026-12-06 21:44 and 2026-12-07 21:56) stalled before their turn to be typed, which is a different
  problem. Two sends on 2026-12-08 (00:36 and 18:11) stopped at "received" or "delivered", but both went to sessions
  on this Mac.
- The iMac's session transcripts and the host's per-session records (`~/.cue/host/<build>/sessions/<id>/log.jsonl`).
- Cue's database, read-only: the steps of every message in each session's recent messages. All of today's reached
  "taken".
- On the iMac: the host is up (pid from 2026-12-05). The second `cue-host` process is this Mac's connection to it,
  started 13:46, right after this Mac's 13:45 install. The disk is 99% full, and the host log shows the earlier
  disk-full errors. There is no Cue app or Cue data there.

## Proposed fix (nothing changed yet; agree first)

1. **Free space on the iMac and warn before it's full again (cause A).** Have the host say when it can't save records,
   using the `Note` record it already sends Cue, so the session's chat shows "Its machine is out of disk space: what
   it says is held until there's room". Also have the landing steps refuse to build on a machine with less than about
   10 GB free, with that reason. Right now the host only writes this into its own log, which nobody sees.
2. **Keep the message ids across a restart (cause B).** Save `sent_as` ids with the session's messages, the way their
   words and steps are already saved, so a `Delivered` record that arrives after Cue restarts still finds its message.
   A test: send to a session through a real host, restart Cue before the record is read, and check the message
   reaches "delivered" and then "taken" (`src-tauri/src/hosted/hosts_tests.rs` already restarts Cue this way at
   `:147` and `:213`).
3. **Show the landing step in the session's chat.** When the session holds an item that is landing, show the Desk's
   own line ("Landing: build · Building Cue", the same words as `deskNowLineFor`) at the bottom of its chat, where a
   running command would show. Then "Updating the app" says what is running, and a message sent meanwhile reads as
   "it reads this after landing" rather than a bare "received".

## To pin the cause down

From the Mac where it happened, the next time it happens: that Mac's `~/Library/Logs/Cue/sends.log`, filtered to the
session's first 8 characters (see `docs/dev/send-timing.md`), and the free space on the session's machine. If it was
the iMac and the disk was full, the cause is A.
