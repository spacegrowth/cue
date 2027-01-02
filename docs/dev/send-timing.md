# Timing message sends (development only)

For finding sends that get stuck. Off unless this Mac turns it on; nothing in the window shows it, and releases never
turn it on (`src-tauri/src/send_timing.rs`).

## Turn it on or off

- On: create an empty file named `send-timing` in Cue's own folder (`~/Library/Application Support/dev.spacegrowth.cue` unless
  `CUE_HOME` says otherwise), or start Cue with `CUE_SEND_TIMING=1`.
- Off: remove the file. It's looked at on each send, so no restart is needed.

## Where it writes

`~/Library/Logs/Cue/sends.log` (Cue's own folder when `CUE_HOME` is set), one line per send, kept under 1 MB plus the
one before (`sends.log.1`). No message words are written: the session shows as the first 8 characters of its id.

## Reading a line

```
2026-12-05 10:11:12.345 abcdef12 from=you total=4300ms pressed cue=+5ms gate=+4000ms handed=+95ms taken=+200ms SLOW: stalled at gate (4000ms)
```

Steps are listed in the order they happened (a session's host can say delivered before Cue hears received), each timed
from the one before it. Only `cue` and `taken` happen to every send; a step can come back (started again after it
ended before reading):

| step       | reached when                                                                   |
|------------|--------------------------------------------------------------------------------|
| pressed    | Send pressed in the window (a message Cue sends itself has none)               |
| cue        | Cue took it                                                                     |
| gate       | its turn to type into that session (another message to it goes first)          |
| waiting    | a resting session waits for a place to start (Cue starts a few at a time)      |
| starting   | Cue is starting the session for it (or again, after it ended before reading it) |
| handed     | typed into its terminal, or handed to a session that listens or is hosted      |
| connection | held: the connection to its machine is down, or Cue can't tell yet whether its session runs (#2203); it goes once that's back |
| received   | its host has it                                                                |
| stuck      | the session isn't reading its input: its host said so, or it sat idle ~10 s without taking it (#1361) |
| restarted  | Cue started that session again by itself: not all in, or no answer (#1361, #2039) |
| delivered  | all of it is in the session's input                                            |
| queued     | handed to it mid-turn: it reads it at its next step                            |
| taken      | the session said it took it (its turn began)                                   |

- `from=` is `you` (your box) or `cue` (Cue's own words to a session).
- `(kept)`: the session was busy, so Cue kept it until its turn ends; the line stops there.
- `(failed)`: the send returned an error.
- `(never taken)`: nothing said the session took it within 60 s. A second send to a session while one is still open
  doesn't end the first (#1373): both stay open, each gets its own line, and a step goes on the message it's about, by
  its words (#2039). `starting`, `stuck` and `restarted` go to every open send.
- `SLOW: stalled at <step> (<ms>)`: the send took over 3 s; the step named is the one that took longest.
  `SLOW: stalled before <step>`: it never reached that step.

- `(didn't wake: …)`, `(not sent: …)`, `(you stopped it before it read this)`, `(you cancelled it)`: it ended without
  being taken, and why. `didn't wake` is never said of a session that may be running (#2203): that waits. Cancel (#1790) shows beside a message still on its way after 5 s.

`grep SLOW ~/Library/Logs/Cue/sends.log` lists the stuck ones.

## Connections

Every connection to a cue-host that drops (unless Cue let it go itself) is a line, and another when it's back:

```
2026-12-05 10:11:12.345 connection lost: cue-host on a machine (/home/x/.cue-host) (made again)
2026-12-05 10:11:58.001 connection back: cue-host on a machine (/home/x/.cue-host) after 45656ms down, 4 failed tries
```

`grep connection ~/Library/Logs/Cue/sends.log` lists them; a send's `connection=` step sits between the two.

A request the host doesn't answer in 20 s while its connection looks up, with no answer to a later request either
(nothing shows the host read it), is a line too, and the connection is then made again (#1790): before, a message
whose write went unanswered was held for a connection that never dropped, and said "Waiting for the connection" for
good. Records, and answers to earlier requests, don't count as the host having read it: they come back the other way,
and one can arrive just after the request was asked.

```
2026-12-05 10:11:12.345 no answer: cue-host on a machine (/home/x/.cue-host) didn't answer in 20000 ms, so its connection is made again
```

A `connection=` step with no `connection lost` line around it is a message held that way.

## The host's notes, and a message read twice (#1411)

Each note a session's host writes in its own record is a line, with the time (the record has none, and goes when
its host is replaced at an install). A note is written whatever Cue made of the message, so a line Cue wrongly marked
read still shows here:

```
2026-12-05 16:45:40.900 937b2bc1 host: a line of 42284 bytes to its input isn't all in after 500 ms: it isn't reading its input
```

When a session reads the same words twice within 10 minutes (20 characters or more; its own stream says what it
reads), that's a line too: the message went in twice.

```
2026-12-06 09:12:03.120 937b2bc1 read again: the same message, 4421 characters, went in a second time
```

The log watcher's rules for this log are on docs/checks.md ("Watcher rules").

## Whether a session reads its input (#2039)

When a message isn't taken about 10 s after a session has it, Cue asks the session something harmless on the same input
(hub/not_reading.rs). The question, its answer, and each restart or why there was none are a line each:

```
2026-12-27 18:04:10.500 937b2bc1 reading: a message not taken, not in its log, and it idle: asked whether it reads its input
2026-12-27 18:04:11.502 937b2bc1 reading: answered within 1 s: it reads its input, so it's left to it
2026-12-27 18:09:40.101 937b2bc1 reading: started again: no answer in 20 s, its connection up
```

These lines are written whether or not sends are timed (#2162): a few a day, never a message's words, on this Mac only.
Before a restart, and when a session is still starting after 30 s, one says what its process was last doing: how far it
was, the kind of line it printed last and when, this Mac's load, and the end of its error output.
A session still starting is never asked (docs/reviews/session-not-reading.md).

## Cue's hook, when it runs slow (#1469)

The step between a session having a message and its turn starting is where its prompt hooks run (#1466). When Cue's
own hook (`cue hook prompt`, and stop, end, compact, notice, failure) takes over a second, it writes a line to
`hooks.log` beside sends.log, always on: each step and how long it took, the one it waited on, and the Mac's load
average (1, 5, 15 minutes). One still going 4 s after it started is written then, as STILL GOING, since its agent
cancels it at 5 s and it would otherwise leave nothing. Runs under a second write nothing.

```
2026-12-06 07:52:35.000 prompt (claude, hosted, session 937b2bc1) took 7128 ms, waited on the voice note (7100 ms) · the program starting 20 ms, reading settings 5 ms, reading its input 3 ms, the voice note 7100 ms · load 12.0 6.5 3.0
```

"the program starting" is from the process starting to Cue's first line running (loading the program). No line at
all for a hook the agent says was slow means Cue's hook wasn't: another hook, or the agent itself, took the time.
