# Pi feature check (#1677)

Asked: "can we make sure all features on cue work on pi" and "if not file tickets to desk and fix comprehensively, can
only use chatgpt as claude doesnt allow".

How it was checked (2026-12-14, Pi 0.87.1):
- The code: `pi/cue.ts`, the hosted Pi driver (`hosted/pi.rs`, `hosted/launch.rs`) and every place Cue branches on
  `harness` (84 Rust files and the window).
- Cue's own Pi tests: `cargo test --lib -- pi` ran 246 tests, all passing. They run on a private Cue that drives a
  stand-in Pi.
- A real Pi run with Cue's extension, pointed at a stand-in Cue socket (never the live Cue), once as a terminal Pi
  and once with Cue's hosted flag set. **It couldn't use a ChatGPT model**: Pi on this Mac has no OpenAI or ChatGPT
  sign-in (`pi auth check --provider openai-codex` says not ready). The run used DeepSeek. Nothing in Cue's Pi path
  depends on which model Pi runs, so the results carry over. One exception: see "Default model" below.

Two kinds of Pi session:
- **Terminal Pi**: you start `pi` yourself, and Cue's extension (`~/.pi/agent/extensions/cue.ts`) talks to Cue.
- **Hosted Pi**: Cue starts Pi in RPC mode (+ New → Pi), on this Mac or on a machine.

## The cause behind most gaps

**Cue never knows where a Pi session's conversation file is.** The session's `transcript_path` is always empty:
- `pi/cue.ts` doesn't send it.
- `hosted/pi.rs` doesn't implement `transcript()` (only Codex does, `codex.rs:391`).
- `hub/starting.rs:122` fills it for Claude only.

Only the chat pane finds Pi's file, through `hub/log_paths.rs:11` (`pi_log`). Everything else that reads a session's
log gets nothing for Pi:
- the Desk's "whose edits are these" (theirs)
- committing only the holder's own lines
- the Diff "edits" scope
- Delete's file clean-up
- stuck and "wrote just now" checks
- the interrupted card
- the context and cache warnings
- the reply lines in earlier messages of a hosted Pi's turn

Fixing this first (item A below) fixes or unblocks about a third of the list.

## Feature by feature

✅ works · ◐ half works · ✖ doesn't work · — doesn't apply to Pi

### Chat and sending
| Feature | Pi | What breaks |
|---|---|---|
| Chat: replies, tool steps, edit diffs | ✅ | Grep, find and other tool results show as plain text (`logs/steps/pi.rs:47`). |
| Chat: images you sent | ◐ | Not shown when the chat is rebuilt from Pi's file (`logs/steps/pi.rs:16`, text blocks only). |
| Load earlier from its transcript | ◐ | The button is Claude-only (`ui/chat/thread.js:114`). Older steps still load. |
| Hosted Pi on another machine: chat history | ✅ | Since #1714: its conversation file is copied here as it's written and the chat reads the copy (`parity_machines::a_hosted_pis_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy`). |
| Send a message | ✅ | Tested for real. Terminal Pi: through the extension. Hosted: RPC prompt. |
| Send now (steer) | ✅ | Terminal: `deliverAs: "steer"`. Hosted: stop and send, like Claude. |
| Queued messages | ◐ | Terminal Pi: a message sent while busy isn't kept in Cue (`hub/send.rs:470`), so it can't be edited or taken back, and Cue can't tell when it was taken (`logs/transcript/queue.rs:70`, Claude only). |
| Stop | ✅ | |
| Images / uploads | ◐ | Terminal: sent as images ✅. Hosted: sent as file paths in the text (`hosted/pi.rs:138`, text-only prompt), so the model sees them only if it opens the file. |
| "/" menu | ◐ | Terminal ✅ (the extension lists its commands). Hosted: lists Pi built-ins like /model, /compact and /name that are refused when sent (`commands.rs:291` vs `hub/terminal_only.rs:52`). |
| `/btw` side question | ✖ | Claude only (`btw.rs:38`, `ui/chat/compose.js:239`). |
| Voice (talk, read aloud) | ✅ | The "answer briefly" line shows in Pi's message bubble. Claude gets it through a hook instead (`voice/talk.rs:95`). |
| Inbox (`INBOX:` lines) | ◐ | Cue reads the lines from any agent, but only hosted Claude is taught the format (`hub/team/out.rs:70`). Hosted Pi: only the last message of a turn is read. |
| Previews (`PREVIEW:`) | ✅ | Taught in the item brief, the same for every agent (not run). |
| Notifications, notch, blink | ✅ | No Claude-only check (not run). |
| Activity line ("Running: …") | ✅ | Tested for real. No stuck detection for Pi (`hub/activity.rs:169`). |

### Permissions and asks
| Feature | Pi | What breaks |
|---|---|---|
| Permission asks | ◐ | Tested for real. The default gate asks only for dangerous bash; edits never ask unless Settings → Pi gate is "all". There's no "Always allow" (`hosted/pi.rs:208`). |
| Permission modes at + New | ◐ | Only Ask and Skip all. No Auto, Accept edits or Plan (`terminal/focus/lines.rs:27`). Skip is lost when the session wakes again (`hub/hosted.rs:410`). |
| Questions (ask_user) | ◐ | Tested for real. Single choice only, and only the first answer is read (`pi/cue.ts:451`). |
| Ask me before (push, release, delete) | ◐ | Tested for real. Only bash commands that match a word list reach Cue (`pi/cue.ts:203`). Pi's write and edit tools are never held. |
| Hosted Pi on this Mac without "Connect" | ✖ | It runs with **no gate, no ask_user and no Ask me before**. Cue loads the extension with `-e` only on machines (`hosted/launch.rs:220` vs `:145`). |
| Pi started from inside a Cue-run session | ✖ | Found in the live run. Every hosted session's shell has `CUE_HOSTED=1`, and a Pi started there inherits it. It then calls itself hosted, sends no start or finish events, and sends its asks to a dialog that doesn't exist, so they're denied. This hits any Pi started by a tool from inside a hosted Claude session. |
| A one-shot Pi (`pi -p`) after a permission ask | ✖ | Found in the live run. The extension leaves a 10-minute timer running (`pi/cue.ts:417`), so Pi stays running up to 10 minutes after it said "ended". |

### Session life
| Feature | Pi | What breaks |
|---|---|---|
| + New → Pi | ◐ | No Model row (`ui/sessions.js:248`), so Pi uses its own default. **On this Mac that default is a Claude model** (`~/.pi/agent/settings.json`), which isn't allowed. The name typed at + New isn't passed to Pi (`hub/starting.rs:144`). |
| Default model / ChatGPT | ✖ | Nothing in Cue picks a ChatGPT model for Pi, and there's no ChatGPT sign-in check. A Pi with no signed-in provider fails on its first message. |
| Model switch mid-session | ✖ | Hosted: /model is refused. Pi's RPC has `set_model`, but Cue doesn't use it. Desk model pick is Claude only (`desk/model_pick.rs:149`). |
| Rename from Cue | ◐ | Works on this Mac. Fails for a hosted Pi on a machine ("isn't connected": it can't reach Cue's socket; works since #1714). A /name typed in Pi isn't picked up (`sessions/names.rs:61`). |
| Park, resume, restart | ✅ | |
| Fork | ✖ | Claude only (`ipc/sessions.rs:273`). Pi's RPC has `fork`. |
| Move to terminal | ✅ | |
| Move into Cue (terminal → hosted) | ✖ | Claude only (`ipc/sessions.rs:404`). |
| Search old sessions / Resume from search | ✖ | Only `~/.claude/projects` is searched (`logs/archive.rs:39`), and the resume is hard-coded to Claude (`ipc/sessions.rs:37`). |
| Delete | ◐ | "Its conversation file stays" (`ipc/sessions.rs:209`). |
| Compact (⋯ → Compact) | ✖ | Hosted: "/compact" goes to the model as a plain message (`hub/send.rs:722`), and the card shows Compacting for up to 15 minutes. Pi's RPC has `compact`, but Cue doesn't use it. Terminal: typing it works only in tmux. |
| Hand off, cache and context warnings | ✖ | Claude and Codex only (`hub/cache_tick.rs:185`, `:297`, `:323`; `ui/insights.js:46`). No "Compact now", "Fresh session" or cache countdown. |
| Hand off, by hand | ◐ | Works on this Mac. The model isn't carried over (`hub/hand_off_note.rs:169`). |
| Context, model and cost in the chat header | ✅ | Read from Pi's file (`logs/steps/observe.rs:146`). |
| Board usage and limits | ✖ | No Pi meter (`config.rs:121`). ChatGPT plan limits aren't read. |
| Insights tab | ✅ | |
| MCP servers | ✅ | #1712: Cue's Pi extension runs the servers Claude Code would in that folder (yours, the folder's, approved `.mcp.json` ones) and gives Pi their tools. ⋯ → MCP servers and `/mcp` list them with their state; on, off and reconnect work. No sign-in (see H). |
| Crew (teammates) | ✅ | Since #1711: a `CREW: <name> \| <what>` line starts a member as a Pi session of its own, shown in the crew drawer and on the Loops page; its reply comes back as a message; `CREW TO:` and `CREW STOP:` (`hub/team/members.rs`). Codex the same. |

### Desk and loops
| Feature | Pi | What breaks |
|---|---|---|
| Brief reaches a Pi holder | ◐ | It arrives, but **Pi doesn't load `.claude/skills`**: it reads `.pi/skills` and `.agents/skills`. So cue-desk-item, cue-rust-tests and the other skills are unknown to it. It does read CLAUDE.md. |
| Reply lines (DONE:, ITEM:, CHECK: …) | ◐ | Terminal Pi ✅. Hosted Pi: only the turn's last message is read (`hub/hosted.rs:574`), so a line in an earlier message is lost. |
| Item steps and progress | ◐ | The step marks work. Stuck detection, "wrote just now" and "tests still running" never fire (`hub/turn_end.rs:100`, `core/view.rs:239`). |
| Landing: committing only its own lines | ✖ | Cue can't tell which files a Pi holder changed (`logs/steps/edits.rs:107`, `:176`, `:319` read Claude logs only). Edits outside its copy go unseen. |
| Theirs (other sessions' edits) | ✖ | Pi sessions' edits are invisible (`desk/hub/theirs/theirs.rs:116`). The Pi parser at `theirs_log.rs:118` is never reached. |
| Copy guard and tests guard | ✖ | It matches "Bash/Edit/Write", and Pi's tools are "bash/edit/write" (`desk/hub/landing/copy_guard.rs:265`). Hosted Pi skips both guards (`hub/guard.rs:107`). pytest and `go test` never reach Cue (the `pi/cue.ts` word list). |
| Held steps and deletes | ◐ | As "Ask me before" above. |
| Pi as Desk lead | ◐ | It starts and routes. No compact or hand-off when it grows. Reopen and set-lead default back to Claude (`desk/hub/lead/mod.rs:146`). Earlier chats and a closed lead are drawn as "claude" (`ui/desk/earlier.js:80`, `ui/desk/lead.js:276`). |
| A Claude lead routing an item to a new Pi | ✖ | A new holder always takes the lead's agent (`desk/hub/lead/run.rs:264`). There's no `agent:` on a route. |
| Allowed-commands note to a Pi holder | ✖ | Claude only (`desk/hub/lead/run.rs:185`). |
| Model pick for items | ◐ | A Pi model isn't checked and is lowercased (`desk/model_pick.rs:84`). |
| Waking cold sessions, "too big" | ✖ | Pi is never seen as cold or too big (`hub/cache_tick.rs:185`). |
| Idle holder with a hidden ask | ✅ | |
| Loops | ✖ | Refused: "isn't a Claude session" (`ipc/loops.rs:496`). A new loop session is always Claude (`:525`), and "Make this a loop" is hidden for Pi. |

### Machines
| Feature | Pi | What breaks |
|---|---|---|
| Find Pi on a machine | ✅ | |
| Install Pi on a machine | ◐ | Only a hint ("run there: npm install -g …", `machines/mod.rs:658`). |
| Hosted Pi on a machine: gate | ✅ | Gets `cue.ts` through `-e`. |
| Terminal Pi on a machine | ✅ | Setup puts Cue's extension there, which reaches Cue through the machine's `cue-hook` (#1684). Replies, Stop and rename are typed into its tmux pane there, as Claude Code's (#1714: `/name`, Esc). |
| Hosted Pi on a machine: activity, rename, "/" refresh | ✅ | Since #1714: rename and the "/" list are Pi's own RPC requests (`set_session_name`, `get_commands`) through cue-host; activity is read from its steps. |

## Proposed items, in order

Items that touch the same files are grouped. **A goes first**: it shares files with every other item. After A lands,
B to G share no files and can run in any order, three at a time.

**A. Cue knows each Pi session's conversation file** (first) — done in #1678: the extension sends
`transcript_path`; a hosted Pi is asked with `get_state` at its start (`hosted/pi.rs`), and on a machine its file is
copied here like Claude's; the edit readers, the turn's reply lines, Delete and Load earlier read Pi's format.
Tested: `testing/tests/pi_conversation.rs`, `logs/steps/tests/pi_edits.rs`.
Files: `pi/cue.ts` (send the session file in its origin), `hosted/pi.rs` (`transcript()`), `hub/starting.rs`,
`hub/log_paths.rs`, `logs/steps/edits.rs`, `hook` (`read_tail` / `final_turn`), `desk/hub/theirs/theirs.rs`,
`hub/hosted.rs` (`turn_parts`), `ipc/sessions.rs` (Delete), `ui/chat/thread.js` (Load earlier), plus mirroring a
machine's Pi log.

**B. Pi's gate and asks are always there and always right** (after A) — done in #1679: Cue names the session it
started (`CUE_PI_SESSION`) and the extension is hosted only on that `--session-id`, so a Pi started inside a hosted
session reports its turns and asks over the socket; the 10-minute timer is cleared; a hosted Pi on this Mac loads
the bundled extension with `-e` unless Pi has it installed; Pi's edits (only their path) and test runs go to Cue's
guard; the copy and tests guards read Pi's lowercase tools and run for a hosted Pi too (`hub/guard.rs`
`claude_names`, `stopped_call`); `ask_user` takes `multiSelect`. Tested: `testing/tests/pi_gate.rs`,
`tests/pi_extension.test.js`, `hosted/launch.rs`.
Files: `pi/cue.ts`, `hosted/launch.rs`, `hub/guard.rs`, `desk/hub/landing/copy_guard.rs`.
- Trust `CUE_HOSTED` only when Cue started this Pi.
- Clear the 10-minute timer.
- Load the extension with `-e` for a local hosted Pi.
- Guard Pi's write and edit tools, and widen the tests word list.
- Match Pi's lowercase tool names in the copy guard, and run the copy and tests guards for hosted Pi.
- Multi-choice ask_user.

**C. Pi runs on ChatGPT, and you pick its model in Cue** (after A) — done in #1680: + New has a Model row for Pi
(Pi's own list, `pi --list-models`, read on the machine it starts on); a Pi with no model picked starts on ChatGPT
(the newest ChatGPT model Pi lists, by the version in its id, #1701), and is refused with how to sign in when Pi has
no ChatGPT sign-in there; the name typed at + New goes as `--name`; a Pi woken again keeps the model its
conversation used; a Pi Desk's `model:` takes Pi's names and skips a Claude default. Code: `hosted/pi_models.rs`.
Tested: `testing/tests/pi_model.rs`, `tests/ui/specs/new-session.spec.mjs`.
Files: `ui/sessions.js` (Model row for Pi, from `pi --list-models`), `hub/starting.rs` (`--model`, `--name`),
`hosted/agent_check.rs` (a ChatGPT sign-in check), `desk/model_pick.rs` and `desk/hub/turn/said/routing.rs`
(Pi model names).

**D. Compact, model switch and "/" commands work in a hosted Pi** (after A) — done in #1681: Compact (⋯, the box,
the Desk's) and `/model` are Pi's own requests (`compact`, `set_model`, `get_available_models`, `hub/pi_commands.rs`),
and the Compacting line follows Pi's `compaction_start` / `compaction_end`; the "/" menu leaves out the commands a
hosted Pi refuses and lists Pi's models for /model; pictures go in the prompt as image blocks; Skip all is kept for a
wake. Tested: `testing/tests/pi_commands.rs`, `hosted/pi_tests.rs`.
Files: `hub/send.rs` (`type_command`), `hosted/pi.rs` (RPC `compact`, `set_model`, image blocks), `commands.rs`,
`hub/terminal_only.rs`, `hub/hosted.rs` (keep Skip all on wake).

**E. Context, cache and hand-off warnings for Pi** (after A) — done in #1682: the Mac's size and cache tick reads Pi's
cards too (`hub/cache_tick.rs`), so the Desk compacts a Pi over its mark (Pi's own `compact`), hands it off when that
fails, and sees a big idle Pi as cold ("too big" for new work, Close cold sessions); a Pi reply that read or wrote a
cache counts as cached 5 minutes (Pi's log doesn't say; too short for a countdown or a note ahead); the Fresh session
chip and Hand off work as for Claude (Pi's "stop" reads as its turn's end, so Cue sees its note written and goes on), and
the fresh session starts on the model the old one used; a Pi on ChatGPT reports its plan's limits (headers or the
`codex.rate_limits` stream event, `pi/cue.ts`) to `chatgpt-usage.json` in Cue's folder, and the Board's meter shows
them as "ChatGPT" (the same plan Codex reports; newest wins). Tested: `logs/steps/tests/pi_edits.rs`,
`logs/codex_usage.rs`, `tests/pi_extension.test.js`, `tests/ui/specs/usage.spec.mjs`.
Not yet: a terminal Pi on a machine doesn't report its limits (no Cue folder there).
Files: `hub/cache_tick.rs`, `ui/insights.js`, `hub/hand_off_note.rs`, `config.rs` / `ui/board/usage.js`
(a ChatGPT usage meter).

**F. The Desk works with Pi holders and a Pi lead** (after A; it would also use C's Pi model names, so C first if both are waiting)
— done in #1683: a lead's `ROUTE: #id -> new | agent: pi` starts the item's session as Pi (`agent: claude` the other
way; kept on the item); a hosted Pi starts with Cue's lines appended to its prompt (DECIDED, INBOX/ATTACH, Ask me before;
`PI_SKILL`, `hub/team/out.rs`) and the project's `.claude/skills` (`--skill`); a hosted Pi's ask for a plain command
your allowed commands name (yours and the project's `permissions.allow`, no deny rule) is answered at once, as Claude
Code would run it (`hub/pi_allow.rs`); a Pi lead's view, earlier chats and a closed Desk's chat say Pi, and a new lead
or Reopen with no agent picked keeps the Desk on Pi (`last_lead_agent`); stuck detection covers Pi; a loop can lead
with a hosted Pi session, run a new Pi (New loop's "Runs on", a cue-loop `"agent": "pi"`, or Make this a loop on a Pi
chat). Tested: `testing/tests/desk_pi.rs`, `testing/tests/loops/loop_pi.rs`, `hub/pi_allow.rs`.
Left for E: cold and too-big checks for Pi (`hub/cache_tick.rs`).
Files: `desk/hub/lead/run.rs`, `desk/hub/lead/mod.rs`, `hub/team/out.rs` (teach Pi the INBOX and Desk lines),
`hub/turn_end.rs`, `hub/activity.rs`, `ui/desk/earlier.js`, `ui/desk/lead.js`, the skills Pi can read
(`.agents/skills`), `ipc/loops.rs` and the loop UI.

**G. Fork, btw, search and Move into Cue for Pi; Pi on machines** (any time after A) — done in #1684: Fork is Pi's
own (`--fork <id>` under the fork's id, on the model its conversation used); By the way asks a throwaway copy of the
conversation file (`pi -p --mode json --session <copy>`, no tools, no extensions), here or on its machine; search
indexes Pi's conversations (`~/.pi/agent/sessions`, its header, `/name` and last prompt) and Resume starts them hosted;
Move to Cue takes a terminal Pi (`/quit` if it won't take the signal); a machine's page installs Pi with npm, and setup
puts Cue's extension there, which reaches Cue through the machine's `cue-hook` (no Cue socket there). Replies, rename
and stop for a terminal Pi on a machine came in #1714: typed into its tmux pane there, as Claude Code's (`/name`, Esc;
`testing/tests/parity_pi_remote.rs`). Tested: `testing/tests/pi_session_actions.rs`,
`btw.rs` tests, `machines/hooks/tests_pi.rs`, `machines/install.rs`, `tests/ui/specs/btw-pi.spec.mjs`,
`tests/ui/specs/machine-install.spec.mjs`.
Files: `ipc/sessions.rs`, `btw.rs`, `ui/chat/compose.js`, `ui/chat/more_menu.js`, `logs/archive.rs`,
`ipc/restore.rs`, `ui/sheets.js`, `machines/hooks/setup.rs`, `machines/mod.rs`.

**H. MCP servers in Pi** — done in #1712. Pi has no MCP of its own, so Cue's Pi extension (`pi/cue.ts`, the MCP
section) is its MCP client:
- **Which servers**: the ones Claude Code runs for the folder, from the same files (`logs/mcp.rs` reads them too):
  `mcpServers` in `~/.claude.json` (yours), `projects[<repo>].mcpServers` (the folder's), and every `.mcp.json` from
  the folder up that Claude Code's settings approve. A settings file's `deniedMcpServers` leaves one out. One Claude
  Code has off there (`disabledMcpServers`) is listed off. `${VAR}` and `${VAR:-default}` are filled in from the
  environment.
- **How it reaches them**: a server it starts (stdio), Streamable HTTP (a reply as JSON or as an event stream), and
  the older SSE servers. It honours `MCP_TIMEOUT` and `MCP_TOOL_TIMEOUT`.
- **Tools**: each server's tools are Pi's as `mcp__<server>__<tool>`, as Claude Code names them, every page of them.
  A server's tools are on only while it's connected. Pictures in an answer are passed on, and a long answer is cut
  at 100,000 characters. With Settings → Pi gate "all", an MCP tool asks first, as Claude Code does.
- **Cue's list**: the same live list a hosted Claude Code session has (`ui/chat/mcp_live.js`). A hosted Pi (here or
  on a machine) says its servers' state on Pi's status line `cue:mcp`. Cue asks it with the extension's own command
  `/cue-mcp …`, which Pi runs at once, even mid-turn, and which starts no turn (`hosted/pi.rs`, `ipc/mcp_pi.rs`). A
  terminal Pi on this Mac leaves the state in `pi-mcp/<session>.json` in Cue's folder, and Cue asks down its
  connection.
- **On, off and reconnect**: nothing restarts. A switch is kept in the conversation, so Restart session keeps it.
  This includes turning one on that Claude Code has off.
- **Signing in** (#1714): Pi signs in to a server itself, since Claude Code's sign-ins are kept where Pi can't use
  them. It does this for a server on the web that answers 401, using the MCP spec's OAuth flow:
  - It finds the server's protected-resource metadata, then its authorization server's metadata. It registers a
    client for Pi when the server offers that; otherwise it uses `oauth.clientId` from the server's config.
  - It uses PKCE. The browser goes to the sign-in page, which ends on a page the extension listens on at 127.0.0.1.
    There the code is traded for tokens.
  - The tokens are Pi's own. They're kept per server in `mcp-auth.json` in Pi's agent folder (mode 0600) and sent as
    the Bearer token. One that has run out, or that the server refuses, is refreshed and the call is made again.
    Sign out forgets them.
  - Cue's list shows Sign in and Sign out for a Pi, as for Claude. Sign in asks the extension with `/cue-mcp`, which
    gives the link to open. When the sign-in finishes, the server connects and the list updates.
  - From another device, or for a Pi on another machine, the browser can't reach that 127.0.0.1 page. Cue asks for
    the address the browser ended on and hands it to the extension, as it does for Claude.
- **Not done**:
  - claude.ai connectors, which come through Claude's account.
  - A terminal Pi on another machine runs its servers, but Cue's list can't show them, since there's no Cue folder
    there.
  - Cue's "pick which it runs with" (the selection that restarts a terminal Claude Code session) isn't offered for
    Pi. Its switches do the same without a restart.
- **Tested**:
  - `tests/pi_mcp.test.js`: the extension against a test server over stdio and the web, which servers, switches, a
    hosted and a terminal Pi.
  - `tests/pi_mcp_real.test.js`: a real Pi in RPC mode with a stand-in model calls a tool on the test server. It's
    skipped without Pi; set `PI_BIN`.
  - `testing/tests/pi_mcp.rs`, `hosted/pi_tests.rs` and `tests/ui/specs/mcp-pi.spec.mjs`.

Crew for a Pi or Codex lead came after, in #1711 (`hub/team/members.rs`): members are sessions of their own, started
from the lead's `CREW:` lines.
