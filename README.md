<p align="center"><img src="site/icon.png" width="112" height="112" alt="Cue"></p>

<h1 align="center">Cue</h1>

<p align="center">
  <b>Hand your coding agents a to-do list, and answer every one that needs you in one window.</b><br>
  <a href="https://spacegrowth.github.io/cue/">Website</a> ·
  <a href="https://github.com/spacegrowth/cue/releases/latest">Download for Mac</a>
</p>

<p align="center"><img src="site/shots/board.png" width="860" alt="Cue's Board: the session that needs you, everything waiting, and live sessions."></p>

One window for every coding agent that needs you. When a Claude Code, Codex or Pi session finishes
its turn, asks permission, or asks a question, it shows up in Cue — so you stop cycling through
tabs to find who's waiting. A Mac app (macOS 13 or later, Apple silicon and Intel).

- **Finished, your turn** — see the agent's last message and **reply from Cue**: it types your
  message into that session's terminal (iTerm or tmux) and presses Enter. Or jump to the tab.
- **Permission** — Allow, Deny, Always allow, or "tell it what to do instead".
- **Question** — pick an option (1–4) or type your own answer.

The terminal keeps working too: answer there or in Cue, whichever is first wins, and Cue clears
the card either way.

## The Desk, Loops and Machines

- **The Desk** — a project's list of items in plain words, run by a lead: a session you chat with like
  any other. Add an item and the lead gives it to a session (a free one, or a new one); two items that
  change the same files wait for each other. Each item is worked in its own copy of the repository;
  when it's done Cue runs the project's checks and lands it on main as one commit, and you check it:
  **Looks right** or **Send back**. Decisions lists the judgment calls sessions made on their own; Away
  lets the lead keep the Desk moving within rules you set; Pause stops every session on it at a safe point.
- **Try first** — a way of landing that waits for your Looks right: the finished item stays on its
  own copy, not on main yet. When its session says its app runs on a port, the item has **Open
  preview**, which opens it in your browser (from this Mac or another machine).
- **Loops** — a goal and a check: the loop works in rounds (do, check, review, fix) until the check
  passes or it reaches the rounds, time or money you allowed. It asks before anything it can't take
  back, can run daily, weekly or each time your branch moves, or only look and report what it finds to
  the Desk as items.
- **Machines** — add a server or another Mac by its SSH address; Cue checks it, opens Terminal once if
  it needs you, shows which agents it has, and its sessions show up beside this Mac's. New sessions and
  Desk items can run there. Cue uses your own SSH.

<p align="center"><img src="site/shots/desk.png" width="860" alt="A Desk for a made-up shop: the lead's chat, and its items at work, waiting on you, up next and done today."></p>
<p align="center"><img src="site/shots/loops.png" width="860" alt="A loop in round 2 of 3, asking before it pushes a branch, with the rounds, time and money it has spent."></p>

## Also in Cue

- **Talk to it** — hold right ⇧ in any app, say what you want, and let go: it goes to the chat open in
  Cue (else the session that moved last). When the answer is back, Cue's island at the top of the screen
  says so, small, and waits for you: Listen reads it out, Read shows it there, Later puts it away. Live
  captions can show both sides along the bottom of the screen instead, the answer waiting as a small tab
  in its corner. Off until you turn it on (Settings → Voice). What you say is written down on your Mac,
  by Apple's recognizer or, if you pick it, NVIDIA's Parakeet (Apple silicon), so nothing you say leaves it.
- **Mini window** — Cue at the edge of your screen while you work in another app (Settings → General →
  Mini window: Right edge or Notch). At the edge it works like picture in picture: a small dark tab tucked
  into the side of every display, its dot red while something asks, amber when it's your turn, breathing while
  sessions work. Drag one anywhere: let go and that display's tab takes the nearer side edge there, at that
  height, and stays there. Point at it (or click) and a panel in Cue's theme springs out with the chat, ready to type:
  tabs across its top (two rows when they don't fit) for the first five in the Waiting column's order (in
  conversation first, then newest first), the whole chat (code, tables, earlier messages), your quick phrases,
  Allow or Deny an ask, ⤢ to open it in Cue, ⇥ to tuck it away; drag it by its top bar too. The tab on the
  display Cue's own window is on steps aside while that window is in front. Off until you turn it on.
- **Listen and Read** — Listen reads a reply out loud, in your Mac's voice or a natural voice that runs
  on your Mac (Settings → Voice); Read opens a long reply full width.
- **Insights** — what your sessions cost, by day and by model, and the part that was avoidable: caches
  written again after a session waited on you, and long conversations read again past their hand-off
  point. A waiting session counts down its cache and can write its hand-off note before it runs out,
  or start fresh from its last reply once it has.
- **Steps, Files and background agents** — what a session read, edited and ran between your message and
  its reply; what it changed; and the agents it sent off, each at work under it.
- **Projects** — sessions group by repository, with a color and a pin each; move a session to another
  project from its ⋯ menu (Settings → General → Reset projects… undoes every change).

<p align="center"><img src="site/shots/voice-island.png" width="860" alt="The island at the top of the screen: an answer is back, with Listen, Read it here, Open the chat and Later."></p>
<p align="center"><img src="site/shots/voice-captions.png" width="860" alt="Live captions along the bottom of the screen: the answer read out, the word being heard marked."></p>

<p align="center"><img src="site/shots/insights.png" width="860" alt="Insights: where the dollars went, the avoidable part in amber, each day and each model."></p>

## Install

1. Download `Cue-<version>.dmg` from the [latest release](https://github.com/spacegrowth/cue/releases/latest),
   open it, and drag **Cue** to Applications. It's signed and notarized by Apple.
2. Open Cue and click **Connect Claude Code** (Settings has Connect for Codex and Pi too). That adds
   Cue's hooks to `~/.claude/settings.json`; the file is backed up first and your other settings stay.
   In a session that was already open, type `/hooks` once (or restart it; `claude --resume` keeps the
   conversation).
3. The first time Cue jumps to or types into a tab, macOS asks to let Cue control iTerm or
   Terminal: allow it.

Cue updates itself: it checks for a new version now and then, and Settings has
**Check for updates**.

From source instead: `./install.sh` builds the app and connects Claude Code, Codex and Pi;
`./install.sh --uninstall` removes it all again.

To uninstall (hooks, status line, Pi extension; your other settings stay, backed up first):
`curl -fsSL https://raw.githubusercontent.com/spacegrowth/cue/main/install.sh | bash -s -- --uninstall`,
then drag **Cue** from Applications to the Trash. Deleting the app alone leaves its hooks in Claude Code's settings.

## Your own usage meters

Behind a proxy or on a team budget? Keep a small CSV up to date (a cron job, a script, whatever you
like) and Cue shows it in the usage pill, beside Claude Code's own limits. The default path is
`~/.cue/usage.csv` (Settings → Usage file changes it):

```csv
label,spent,limit,unit,resets_at
Team,42.60,50,$,2026-10-12T00:00:00Z
Credits,1200,,credits,
```

Only `spent` is required. An empty `limit` shows the amount without a bar; `unit` defaults to `$`;
`resets_at` is an ISO date-time or Unix milliseconds. Up to 3 rows. Cue only reads the file, whenever
it changes, and never runs anything. If it doesn't match this format, the pill says what's wrong.

## Extensions

An extension brings a page of its own, as a tab beside a session's chat or in the Extensions panel
(the button beside the terminal's in the top bar). To add one, copy its folder in from there (**Open the
folder**). Nothing in an extension runs until you switch it on.
To make one, see [docs/extensions.md](docs/extensions.md).

## Privacy

Cue collects nothing and sends nothing anywhere. Everything it keeps (what's waiting, history,
drafts, settings) stays on your Mac, in the folder below. It talks to your agents through a local
socket that only processes on your Mac can reach, and it reads their transcripts on your disk. The
one time it goes online is to check GitHub for a newer version of Cue, and, only when you pick them,
to download a voice model once (a natural voice for Listen, or NVIDIA's listening model for talking
to it); after that they run on your Mac, and what you say never leaves it.

An extension you switch on can't reach the network. It can have Cue read git, read-only, in the open
session's folder. It can run programs only if it asks to and you approve it: then only the installed
programs it lists, never one it brings, a shell, or a script interpreter. Settings shows what each one may do and every command it ran.

## Using it

| Key | |
|---|---|
| `A` / `D` | allow / deny |
| `1`–`4` | pick an answer |
| `R` | reply / redirect (type, then Enter) |
| `G` | go to the session's tab |
| `←` `→` | flip through what's waiting |
| `H` | history |

Everything Cue keeps is in `~/Library/Application Support/dev.spacegrowth.cue/` (the standard place
for a Mac app's data; `CUE_HOME` overrides it), in one SQLite file, `cue.db`, so a restart or crash
loses nothing:

| Table | What |
|---|---|
| `items` | decisions and finished turns, pending and answered (the history) |
| `sessions` | every session, live or ended, with who drives it (`driven_by`) |
| `exchanges` | each session's full back-and-forth, append-only |
| `drafts` | what you typed and haven't sent, per session |

Images you send stay as files in `uploads/` there (rows hold their paths).

Settings stay in `config.json` there (the Pi extension reads it). How much history to keep is
set in Settings or there:

```json
{ "history": { "keep": 300 }, "pi": { "gate": "dangerous" } }
```

Pi has no permission prompts of its own; Cue's extension adds them for risky commands —
`pi.gate` is `"dangerous"` (default), `"all"` (every bash/write/edit), or `"off"`.

### Agents that run other agents

If a tool starts agent sessions on behalf of another agent (a lead handing work to helpers), it can
set `CUE_DRIVEN_BY` in each helper's environment, e.g. `CUE_DRIVEN_BY="its lead (billing)"`. Cue
then keeps that helper out of Waiting: its finished turns are the lead's to handle, so it shows as
idle, "waiting on its lead", with no notification. (Settings can show them anyway.)

## How it works

```
Claude Code ──hook──┐                       ┌── window (spotlight card)
                    ├──► cue.sock ─────────► Cue ──┤
Pi ──extension──────┘    (one JSON line)    └── notification
```

Each harness has a hook that waits for an answer: Claude's `PermissionRequest`, Pi's `tool_call`.
The hook asks Cue over a local Unix socket and waits. Turn-end events (`Stop`, `agent_end`) put a
"finished" card up; the next prompt (`UserPromptSubmit`, `agent_start`) takes it down.

- **Cue not running?** Hooks exit silently and the agent asks in its terminal as usual.
- **Answered in the terminal?** Claude doesn't tell the hook, so Cue watches the session
  transcript and clears the card. Pi's extension tells Cue directly.
- **Cue restarted?** Waiting hooks reconnect and ask again.

The hook is built into Cue itself (`cue hook <event> <harness>`, see `src-tauri/src/hook.rs`), so
it needs nothing installed: no Python, no Node. Adding another harness means one small hook that
speaks the same socket protocol.

## Develop

```sh
npm install
npm run dev                      # run the app
./tests/run.sh unit              # Rust tests, the protocol tests, release.sh's gate tests
./tests/run.sh ui                # node tests, then the real UI in headless Chromium (npm ci once)
./tests/run.sh e2e               # the real app over WebDriver (docs/dev/e2e.md)
./tests/run.sh soak 10           # the stress run, 10 minutes
./tests/run.sh                   # all of them
python3 -m http.server 8765      # then open /tests/preview.html — the real UI with sample data
hooks/cue-ctl list               # poke a running Cue from the shell (needs python3)
```

The tests never touch the Cue you're using: each run has its own home (`CUE_HOME`), socket and tmux
server, and starts no notifications or windows. Run them through `tests/run.sh` only, never
`tests/test_protocol.py` on its own (it refuses to run without the private home `tests/run.sh unit` sets
up). If you work inside tmux, start the tests with `env -u TMUX -u TMUX_PANE` so nothing reaches your
session's server.
Releases: `docs/dev/releasing.md`.

## License

MIT. See [LICENSE](LICENSE).
