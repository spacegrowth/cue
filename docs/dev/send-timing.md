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

Each step is timed from the one before it:

| step    | reached when                                                                   |
|---------|--------------------------------------------------------------------------------|
| pressed | Send pressed in the window (a message Cue sends itself has none)               |
| cue     | Cue took it                                                                     |
| gate    | its turn to type into that session (another message to it goes first)          |
| handed  | typed into its terminal, or handed to a session that listens or is hosted      |
| stuck   | only sometimes: its host said the session isn't reading its input (#1361)      |
| restarted | only sometimes: Cue started that session again by itself, idle ~10 s after stuck (#1361) |
| taken   | the session said it took it (its turn began)                                   |

- `from=` is `you` (your box) or `cue` (Cue's own words to a session).
- `(kept)`: the session was busy, so Cue kept it until its turn ends; the line stops there.
- `(failed)`: the send returned an error.
- `(never taken)`: nothing said the session took it within 60 s; `(another send to it began)`: the next send to the
  same session started first.
- `SLOW: stalled at <step> (<ms>)`: the send took over 3 s; the step named is the one that took longest.
  `SLOW: stalled before <step>`: it never reached that step.

`grep SLOW ~/Library/Logs/Cue/sends.log` lists the stuck ones.
