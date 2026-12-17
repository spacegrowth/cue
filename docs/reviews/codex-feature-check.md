# Codex feature check (#1713)

Every Cue feature, checked on Codex, with what was found and what changed.
Crew members and MCP are left to their own items (#1711, #1712).

Legend for "Now": ✔ works · ◐ works with a stated limit · ✖ not done (with why).
"Checked" says how: **real** = run on a real Codex (the journey below), **tests** =
Cue's own tests against a stand-in Codex that answers as Codex 0.178 does.

## How it was checked

- 2026-12-16 and 2026-12-17, Codex 0.178.0, installed on its own (not the copy on
  the Mac), pointed at a stand-in Responses model on 127.0.0.1, so every reply and
  every tool call is known in advance.
- The app server (`codex app-server`) was driven request by request to learn
  what it really sends and accepts.
- The private-Cue journey `tests/e2e/journeys/codex-real.test.js` starts a
  hosted Codex in a test Cue (its own home), sends messages, answers the
  permission card, sends reply lines, renames and compacts, and checks Codex's
  own files: the name in `session_index.jsonl`, the compaction in the rollout,
  and that "/compact" never went to the model as text. It runs only when
  `CUE_E2E_CODEX` names a Codex to use.
- Cue's own tests for each fix: unit tests next to the code, World tests (a real
  hub driven headless with a stand-in Codex), and the window's specs.

## The two kinds of Codex session

- **Hosted Codex**: Cue starts `codex app-server` and talks to it over JSON
  lines. Cue owns the chat, the permission cards, the questions.
- **Terminal Codex**: you run `codex` yourself. Cue sees it through the hooks
  in `~/.codex/hooks.json` that Connect writes. Codex runs those hooks only
  once you trust them (`/hooks` in Codex, once).

## What a real Codex showed

- `thread/start` returns the thread id and the path of its rollout file.
- Cue's own lines (reply lines, Ask me before, crew lines) reach the model as
  `-c developer_instructions=…` on the command line (#1711's route, one route
  for every hosted Codex).
- Pictures go in as `localImage` or `image` (a data URL) input items.
- Compact is `thread/compact/start`; it takes no instructions. A turn follows
  with a `contextCompaction` item started and completed.
- A `turn/start` sent while a turn runs joins that turn: several messages sent at
  once are one turn.
- Fork is `thread/fork`; with `ephemeral` and `excludeTurns` the fork is not
  saved, which is what /btw needs.
- Rename is `thread/name/set`, kept in `~/.codex/session_index.jsonl`.
- `skills/extraRoots/set` makes a project's `.claude/skills` visible to Codex.
- Questions (`request_user_input`) have no multiple choice: one answer each.
- Token use and limits come as `thread/tokenUsage/updated` and
  `account/rateLimits/updated`. Codex reports no cost.
- Hooks: the app server runs `~/.codex/hooks.json` hooks only once trusted.
  `hooks/list` gives each hook's key, hash, source and command (as written,
  quotes kept). A conversation opened with
  `config: { hooks: { state: { <key>: { trusted_hash: <hash> } } } }` runs that
  hook: a guard hook answering "deny" then held the command, and `config.toml`
  was not changed. A dotted key (`"hooks.state.…"`) is ignored. A hook given on
  the command line (`-c hooks.PreToolUse=…`) did not run even once trusted
  that way.
- Hook payloads carry the session id, turn id, transcript path and folder;
  shell commands come as tool `Bash`, edits as `apply_patch` with the patch
  text.
- Approval policy `untrusted` asks before commands; `never` asks nothing.
- Codex reads AGENTS.md, not CLAUDE.md, unless
  `project_doc_fallback_filenames` names CLAUDE.md.

### Before the fixes (real run)

- Chat worked: the reply showed in Cue.
- The permission card showed for a command and Allow answered it, but under Ask
  the command ran in Codex's read-only sandbox, so one that writes failed.
- Reply lines (DECIDED:, INBOX:) were read from the Codex reply.
- Compact sent "/compact" to the model as a message (it answered
  "echo: /compact") and the "Compacting" line stayed on.
- Rename stayed in Cue only; Codex kept no name.

## Chat

| Feature | Before | Now | Checked |
|---|---|---|---|
| Send and read messages | works | ✔ | real |
| Several messages sent at once | counted as several turns, so Compact waited for ever | ✔ one turn, as Codex runs them | tests |
| Pictures and files attached | text only, pictures dropped | ✔ pictures sent as image input items | tests |
| Compact | sent as a message, "Compacting" stuck | ✔ `thread/compact/start`; the line follows the compaction; a failure or a compact that never starts within 60 s shows | real |
| Compact's "keep" note | Claude only | ◐ not passed: Codex's compact takes no instructions | tests |
| Messages sent while compacting | lost | ✔ wait, then go as a new turn | tests |
| "/" menu | Claude commands offered that Codex can't run | ✔ only commands Codex runs; /model lists Codex's own models | tests |
| Rename | Cue only | ✔ `thread/name/set`; a resting Codex gets the name when it next starts | real |
| /btw (side question) | missing | ✔ an ephemeral fork that can't run or change anything | tests |
| Steer (a message while it works) | missing | ✔ joins the running turn | tests |
| Load earlier messages | missing for Codex | ✔ pages through the rollout | tests |
| Project instructions (CLAUDE.md) | not read | ✔ read through the fallback file names | tests |
| Project skills | not seen | ✔ seen through extra skill roots, forks too | tests |
| Reply lines (DECIDED:, INBOX:, ITEM:) | read | ✔ read, Cue's lines given once through `developer_instructions` | real |

## Steps, edits and Insights

| Feature | Before | Now | Checked |
|---|---|---|---|
| Steps list | Codex lines not read | ✔ Codex rollout lines read as steps | tests |
| Files changed | missed `apply_patch` edits | ✔ read from the patch text, failed calls skipped; a session at the top folder `/` kept | tests |
| Stopped turn | not marked | ✔ marked where Codex was interrupted | tests |
| Context use | missing | ✔ from token use | tests |
| Cost | Claude only | ◐ Codex reports no cost: tokens are shown instead | tests |
| Activity (working / waiting) | Claude only | ✔ watches Codex too | tests |

## Questions and permission prompts

| Feature | Before | Now | Checked |
|---|---|---|---|
| Questions | single choice | ◐ single choice: **Codex has no multiple choice**, so the option is hidden | tests |
| Permission card for commands | works | ✔ the whole compound command is shown, not its first part | real |
| A command you allowed under Ask | refused by Codex's read-only sandbox ("Operation not permitted"): found by the real run | ✔ Ask is `untrusted` with a workspace-write sandbox: it asks before every command and edit, and what you allow can write in its folder | real |
| "Always…" on a card | missing | ✔ lists Codex's own choices and sends the one picked | tests |
| A command asking to leave its sandbox, or for the network | answered like any other | ✔ always a card, with Codex's reason | tests |
| Allowed commands kept | missing | ✔ kept per session; never used for a sandbox or network ask | tests |
| Edits outside the folder | not guarded | ✔ guarded through the `apply_patch` paths | tests |
| Ask me before (push, release, delete), terminal Codex | through Connect's hooks | ✔ once you trust the hooks | tests |
| Ask me before, hosted Codex | told only: Codex runs no hook it hasn't been told to trust, and a hosted Codex has no `/hooks` | ✔ held under Ask, Edits and Skip: each conversation opens with Cue's own guard (from Connect's hooks file, its exact command) trusted for it; a project's hooks or a look-alike never are; your Codex config is left as it is. Needs Codex connected (Settings → Connect), as for Claude Code | real (trust and hold, probe) + tests |

## Sessions

| Feature | Before | Now | Checked |
|---|---|---|---|
| New Codex from + New | works | ✔ with a Model menu from Codex's model list; a model is matched by its shown name too | tests |
| Resume, fork | resume only | ✔ resume and fork | tests |
| Archive search | Claude only | ✔ Codex rollouts indexed; forks Codex doesn't mark as yours hidden | tests |
| Move a terminal Codex into Cue | missing | ✔ moves into a hosted Codex | tests |
| One-shot questions (titles, summaries) | Claude only | ✔ Codex can answer them | tests |
| A Codex started by Cue seen as Cue's | its hook counted it as a terminal Codex | ✔ marked hosted, by its own process | real |

## Desk items, loops, the lead role

| Feature | Before | Now | Checked |
|---|---|---|---|
| Desk item on Codex | missing | ✔ `agent: codex` routes the item to Codex | tests |
| Codex as Desk lead | missing | ✔ with the lead's rules, again on a fresh start | tests |
| The lead's model list for routes | Claude only | ✔ asks a Codex on the same machine, never the lead itself | tests |
| Loops on Codex | missing | ◐ "Runs on" offers Codex; **no spend limit** (Codex reports no cost), tokens shown instead | tests |
| A loop's teammates on Codex | missing | ✔ crew members (#1714, `hub/loops/loop_crew.rs`): each owns its files, the check waits for all, another's file, a write outside the folder or gone quiet twice stops it (Pi the same) | tests |
| A Codex chat's loop card | ran on Claude Code | ✔ runs on Codex in that chat | tests |
| Lead skills and Desk block | Claude and Pi only | ✔ say what Codex does: splits its own work, asks before commands as its approval settings say | tests |
| Crew members | — | left to #1711 | — |
| MCP | — | left to #1712 | — |

## Other machines

| Feature | Before | Now | Checked |
|---|---|---|---|
| Codex on another machine | hosted not marked | ✔ the hosted session is marked there too | tests |
| Cue's messages read back from a machine's log | counted twice, so Compact waited for ever | ✔ counted once | tests |

## What was run for this page

- Rust: the tests for every changed module (hosted, hub, hook, ipc, desk, logs)
  and the World tests (`testing::tests::`).
- Window: the specs for every changed screen (btw, Codex model and Always…,
  crew, Desk, loops, + New, earlier messages, usage, screenshots).
- Real Codex: `codex-real.test.js`, as above.
- Not run: the full suite (`tests/run.sh card` in a Desk copy runs it all; it
  runs after landing).
