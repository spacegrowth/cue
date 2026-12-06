# Why messages to the Desk lead sat at "Delivered · waiting for it to read it"

Desk item #1466. Records read, nothing changed: `~/Library/Logs/Cue/sends.log`, the lead's transcript
(`937b2bc1….jsonl`), Cue's database (`exchanges`, `turns`, read-only) and the lead's host record. Day covered:
2026-12-06, 00:00 to 15:15 local. Times below are local; the transcript's are UTC (local + 8 h).

## Result

Of 88 messages you sent the lead that day, 2 waited more than 3 s between delivered and taken. The other 86 were
taken in under 1 s (most in about 0.1 s), except one at 05:40 that took 2.5 s.

| Sent | Waited at "Delivered" | What the lead was doing |
| --- | --- | --- |
| 07:50:26 | 19.1 s by the log, 24.3 s until it was really read | Being started again by Cue, then a turn on the Cue update "#1441 looks stuck" |
| 07:52:26 | 14.3 s | Nothing. It was idle; the wait was before its turn began |

Both fell inside one six-minute stretch, 07:49 to 07:54, while this Mac was building a Cue install (the app's
program file is stamped 07:54) and a full test run had been going for over 45 minutes (both stated in Cue's own
07:49:44 update to the lead). Neither wait was the lead being busy with a long turn.

## Wait 1: 07:50:26, 19 s

What the records show, in order:

| Time | Record | What happened |
| --- | --- | --- |
| 07:22 to 07:49 | turns: `waited_ms` 1,696,703 | The lead had been idle for 28 minutes |
| 07:49:39.7 | sends.log, from=cue | Cue sends the update "#1441 looks stuck"; all of it is in the lead's input 0.2 s later |
| 07:49:44.2 | sends.log, from=cue | Cue sends "#1408 finished… Cue is being installed from main at 0c65107…" |
| 07:49:50.2 | sends.log `stuck`, `restarted` | 10.3 s on, the lead hasn't taken the first update. Cue decides it isn't reading its input and starts it again |
| 07:49:52.3 | transcript, `enqueue` | The old process does read the first update, 12.6 s after it went in, and the second at 07:49:53.1. It was slow, not stuck |
| 07:49:56.4 | sends.log `starting=+6216ms` | Closing the old process took 6.2 s; the new one starts loading |
| 07:50:26.8 | sends.log, from=you | **Your message.** In its input 0.15 s later, so its line says "Delivered · waiting for it to read it" |
| 07:50:44.3 | transcript, three `enqueue` lines; host record lines 2 to 6 | The new process finishes loading, 48 s after it started, and reads all three messages at once |
| 07:50:44.9 to 07:50:50.8 | transcript, turns | A turn on the "#1441 looks stuck" update |
| 07:50:46.0 | sends.log `taken=+19079ms` | That turn's start is counted as your message being taken |
| 07:50:51.1 | transcript, turns (prompt of 2,424 characters) | The turn that really holds your message, joined with the #1408 update. Answered at 07:51:34 |

**Cause.** Cue's rule for "it isn't reading its input" is a fixed 10 s (`IDLE_MS` in
`src-tauri/src/hub/not_reading.rs`). The lead needed 12.6 s that time, so Cue closed a working lead and started it
again. Starting it again is what cost the time: 48 s to load, against 3.5 to 8 s for the same lead's restarts the day
before (sends.log, 2026-12-05 17:38 to 18:33). Your message arrived in the middle of that load.

Two smaller things the same records show:

- The line said "Delivered · waiting for it to read it" while the lead was in fact still starting. "Starting it" would
  have been the true line.
- The log counted your message as taken 5 s before it was read, because the two Cue updates ahead of it had been
  written off as "never taken" 1.5 s earlier (the 60 s give-up in `send_timing.rs`).

## Wait 2: 07:52:26, 14 s

| Time | Record | What happened |
| --- | --- | --- |
| 07:51:35 | transcript | The lead's previous turn ends. It is idle |
| 07:52:26.55 | sends.log, from=you | **Your message.** In its input by 07:52:26.72 (transcript `enqueue`) |
| 07:52:27.87 | transcript, user line | The lead has your message and runs its three prompt hooks before starting the turn |
| 07:52:35.34 | transcript, `hook_cancelled` | Cue's own prompt hook (`cue-hook prompt claude`) ran 7,198 ms and was cancelled at its 5 s limit |
| 07:52:41.06 | sends.log `taken=+14332ms` | The turn starts; Cue counts the message taken |
| 07:52:41.90 | transcript, first request | The lead begins answering; reply at 07:52:47 |

**Cause.** The lead was doing nothing. The 14 s went between it having your message and its turn starting, which is
where the prompt hooks run. Across the lead's 459 prompts that day this step took 0.11 s at the middle, 0.35 s at the
90th percentile, and 14.03 s here, the day's longest. Cue's hook normally answers in 14 to 46 ms (the same day's
`hook_success` records); this once it took over 7 s. The transcript doesn't record which of the other two hooks used
the remaining seconds, or whether Cue's hook was slow in itself or waiting on the app.

## What is proven and what isn't

Proven by the records: where each second went; that the lead was not on a long turn either time; that wait 1 was Cue
restarting a lead that was only slow; that wait 2 was the step before the turn, with Cue's hook over its limit.

Not measured: how loaded the Mac was. No record here holds CPU or memory. The build and the full run are the only
things the records show running then, and everything in those six minutes ran slow together (the lead reading its
input, closing it, loading it, the hook, and a dropped connection to another machine at 07:49:50), so load is the
reading that fits, but it stays a reading.

## Fixes this points to

1. **Don't restart a lead that is only slow.** Before starting a session again for not reading, check its transcript
   for the message's `enqueue` line (it was there 2 s after the restart was decided), and wait longer than 10 s when
   a build or full run is under way. This alone removes wait 1.
2. **Say "Starting it" on a message sent while its session is being started again**, not "Delivered".
3. **Run install builds and full test runs at low priority**, so sessions and Cue's hook stay quick while they run.
   No low-priority setting was found in `install.sh`, `scripts/` or the hub. This is the fix for wait 2, and it
   depends on the load reading above.
4. **Have Cue's prompt hook record how long it took and why when it runs long**, so the next slow one says whether it
   was the hook or the app.

## Also seen, not part of this

Every send in sends.log is followed by "read again: the same message… went in a second time". The transcript shows
each message once (one user line for the 07:52 message), so this is the log counting one read twice, not a second
delivery.
