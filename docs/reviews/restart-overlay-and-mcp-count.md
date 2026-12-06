# Restart overlay and the MCP count (#1438)

Findings only. Nothing in the app was changed. Screenshots are from the window tests' fake data (the same window code as
today's build), in `restart-overlay-and-mcp-count/`.

## 1. The restart overlay

### How it looked

A card over the session's chat: "Restarting <name>", a progress bar, three steps (Stop, Start, Load N MCP servers, or
"Load skills and settings" for a plain restart), and "Usually a few seconds. The conversation carries on where it was."
Nothing can be typed until it's back. When it's back, the chat gets a "Restarted with …" line.

![The overlay, on the Load MCP servers step](restart-overlay-and-mcp-count/1-overlay-load-step.png)

![The overlay for a plain restart, on the Stop step](restart-overlay-and-mcp-count/2-overlay-plain-restart.png)

### It wasn't removed

No commit removed or broke it. It was added in e06ff4e (MCP servers from a session's ⋯ menu) and has looked the same
since. The only later change is #1319 (92a244c, 2026-12-04), which redrew the chat under the cover the way every chat
is drawn. The cover itself didn't change. The window test "a session restarting shows its steps where its pane was"
(tests/ui/specs/world.spec.mjs) still passes on it.

### Why you don't see it any more

Only one path still shows it: **⋯ → Restart session** (and the Restart session / "Use all of the folder's servers"
links in the MCP list). Code: `ipc/chat.rs restart_with` → `hub/sessions.rs restart_begin / restart_step / restart_end`
→ `ui/chat/pane.js` (the `state.restarting` branch) → `ui/chat/parked.js restartCover`.

The restarts you see now take other paths, and none of them ever had a cover:

1. **Changing MCP servers no longer restarts anything.** The overlay mostly appeared after you ticked servers and pressed
   "Restart session with these" (`mcp_apply`, which says "Load N MCP servers"). Since 2026-11-24 every session Cue starts
   runs in Cue (6a91b20, #892). For those sessions ⋯ → MCP servers opens Claude Code's own live list (99a6eab,
   2026-11-08, `ui/chat/mcp_live.js`), where turning a server on or off applies at once: "Changes apply now; nothing
   restarts." The ticked-list-plus-restart panel (`ui/chat/mcp.js mcpPicker`) only opens for a Claude Code session in
   your own terminal, and Cue no longer starts any of those.
2. **Cue now restarts sessions by itself.** Since 2026-12-05 (#1361, 37c8a65 / 78f854a), a session that stops reading
   its input is closed and started again on its conversation (`hub/not_reading.rs` → `hub/hosted_again.rs
   start_again_with_unread`). Send again does the same. This path never calls `restart_begin`, so no cover appears.
   All you see is a quiet line under your message, "Starting it · your message goes in once it's up". Cue's send log
   has 6 of these, all on the Desk lead's session, each about 10 s idle and then 3–4 s to start.

![Today: Cue starting a session again shows only a line under the message](restart-overlay-and-mcp-count/3-today-started-again.png)

3. Resuming a parked or closed session shows "Resuming…" in the parked page, not the cover. That's unchanged.

Not verified on the real app: a hand-pressed ⋯ → Restart session on a session running in Cue. By the code it should
still show the cover until the new Claude Code shows up in Claude Code's list of running sessions. Those sessions do
appear in that list (checked on this one), so the cover should show for a few seconds. If you pressed exactly that and
saw no cover, that's a separate bug, and I'd need the session's name and the time to trace it.

## 2. "3 of 5" in the menu, 9 in the list

### Where each number comes from

Both come from the same answer: Claude Code's own MCP status for the running session (`ipc/mcp_live.rs mcp_live_of`,
Claude Code's `mcp_status` control request). They count different things.

- **⋯ menu line** (`ui/chat/mcp_live.js mcplItem`): "MCP servers · **3 connected** · **5 need sign-in**". It counts only
  servers in the states *connected*, *needs sign-in* and *didn't connect*. Servers that are **off** or still
  **connecting** aren't counted anywhere, and the line never says a total. Read quickly, "3 connected · 5 need sign-in"
  sounds like "3 of 5".
- **The list** (`mcpLivePanel`): every server Claude Code has, with the total beside the title ("MCP SERVERS 9").

### A real example (this project's folder, today)

Claude Code has 9 servers for this folder:

| State | Servers | In the menu line? |
|---|---|---|
| connected | claude-artifacts, claude.ai Claude Docs, claude.ai TradingView | yes: "3 connected" |
| needs sign-in | claude.ai Gmail, Google Calendar, Google Drive, Linear, Microsoft 365 | yes: "5 need sign-in" |
| off | linear (your own server, turned off for this folder) | **no** |

3 + 5 = 8 named in the menu, 9 in the list. The one missing is the server that's off. Five of the nine are claude.ai
connectors that come with your claude.ai account and appear in every folder whether or not you use them. The count can
move by itself, too: a connector still *connecting* just after a start is in neither number.

![⋯ menu: 3 connected · 5 need sign-in](restart-overlay-and-mcp-count/4-mcp-menu-count.png)

![The list: 9 servers](restart-overlay-and-mcp-count/5-mcp-list-nine.png)

(The screenshots use the fake session's page with this folder's nine servers and states put in. The menu and the list
draw exactly what Claude Code answers.)

## What's open for you to decide

- **Overlay:** whether Cue's own restarts (not reading, Send again) should show the cover too, or a smaller version
  of it, and whether turning an MCP server on or off, which doesn't restart, should show anything while it connects.
- **Count:** what the ⋯ line says. For example "9 servers · 3 connected · 5 need sign-in · 1 off", or only what needs
  you. Also whether claude.ai connectors you never signed in to should be listed apart or folded away.
