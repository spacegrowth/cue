---
name: cue-live-state
description: How to see what the running Cue shows - read its state over the socket, read its database read-only, replay that state in the UI harness, and find a screenshot that was attached - without changing anything or taking over the screen. Use when an item is about something seen in the real app, or to check data behind a bug.
---

# Reading the live Cue (read-only)

The installed app keeps its data in `~/Library/Application Support/dev.spacegrowth.cue/`. Never write there, never start a
second Cue on it, never restart the app to test something. Screen capture and clicking the real window don't work from a
session: use the routes below.

## State, as the window gets it
```sh
D="$HOME/Library/Application Support/dev.spacegrowth.cue"
printf '{"type":"list"}\n' | nc -U "$D/cue.sock" > <scratchpad>/live.json
```
That is `hub.state()`: desk (items, lead, settings), sessions, settings, theme. Read it with `python3 -c 'import json…'`,
not by dumping it.

## Replay it in the UI harness
Copy it to `tests/ui/scenarios/zz-live.json`, open it in a throwaway spec (`cue.open("zz-live")`, then e.g. click
`[data-desk-project="<project>"]`), screenshot (see the cue-ui-tests skill). Delete both files right after: they hold live,
private data and must never be committed.

## Database
`sqlite3 -readonly "$D/cue.db" ".tables"`; table layouts in `src-tauri/src/db/schema.rs`. `exchanges` holds every chat
message (`session_id`, `role`, `at_ms`, `by_cue`, `text`). Always `-readonly`; select narrow columns with `substr()`.

## Other places
- Attached screenshots: the item brief names a path under `$D/uploads/`; open the image once and note what it shows.
- Logs: `~/Library/Logs/Cue/`, and `*.log` files in `$D` (approvals, machines, notifications…); `src-tauri/src/logs/` says what writes them.
- Session transcripts: `~/.claude/projects/<folder with / as ->/<session id>.jsonl`, one JSON event per line.
- Which build is installed: `~/Applications/Cue.app`; `strings <app>/Contents/MacOS/cue | grep -c "<ui words>"` tells whether a
  change is in it.

## Don't
- Don't `kill`/`pkill` the app or its helpers; don't edit `bin/cue-hook` or `install/running.json`.
- Don't stat or list a remote session's folder on this Mac: paths from another machine can hang a lookup.
- Don't copy anything from live data into the repo, a commit or an outside service.
