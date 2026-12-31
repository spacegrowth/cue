# Turning an MCP server on or off (#2070)

What each agent really does, checked on Claude Code 2.1.358 (2.1.334 on the Docker machine), Codex 0.180.0-alpha.5 and
Pi with Cue's extension, always with test servers and test sessions. "Before" is Cue until this change.

## Causes

1. **One session's switch was every session's.** Claude Code keeps an "off" for the whole project (its main folder;
   subfolders and Desk copies share it). A running session keeps what it has, so nothing showed, until each was started
   again (a rest, a restart, a Cue update) and came back with whatever another session had set last. Cue now keeps each
   session's switches itself and gives them to it at every start (`hosted/claude_mcp.rs`, `hub/mcp.rs`).
2. **A resting session couldn't be asked or switched.** Cue ends an idle session's process after a while; its list then
   said "it's paused", and a switch was refused.
3. **One slow server froze the rest.** While it connects to a server just turned on (30 s at most) Claude Code answers
   nothing else: no other switch, no list. Cue gave up at 20 s and said "no answer", and a message sent meanwhile could
   make Cue take the session for stuck and restart it.
4. **On, but not working, read as refused.** Turning on a server that wants a sign-in or can't start is answered with an
   error, though it is on. Cue showed the error's raw words.
5. **A server still connecting as the list opened stayed "connecting…"** until Refresh.
6. **Cue's own reading of the settings** (+ New session, terminal sessions) ignored servers turned off in Claude Code,
   looked under a Desk copy's own folder instead of the main one, and showed unapproved `.mcp.json` servers as off
   though a session Cue runs does load them. A server picked in "just these" stayed off if its project had it off.
7. **Pi** started from the same project-wide "off", so a Claude session's switch changed a Pi conversation too. A switch
   of a server Pi no longer had was passed over in silence.

A session whose connectors go and come back within a few seconds has been started again: each start connects to every
server afresh, and Claude Code lists them as connecting meanwhile. That's Cue resting it and your next message starting
it, not the network.

## Cases

| Case | Expected | Before | Now | Checked by |
|---|---|---|---|---|
| Claude: off, on, off again | the session has it at once | right | right | real Claude Code |
| off, then restart, resume, rest or a Cue update | still off | off, unless another session of the project was switched meanwhile | off from its first line | real; `mcp_switches` |
| another session of the project | unchanged | changed at its next start | unchanged | real; `mcp_switches` |
| a new session, or a fork | the project's last switch; a fork, its original's | last writer's | as expected | `mcp_switches` |
| mid-turn | the tools go or come at the next step | right | right | real, one turn |
| compaction, then resume | unchanged | right | right | real |
| server from your settings, `.mcp.json`, claude.ai, a plugin | all switch alike | right | right | real, one of each |
| just these servers | only those, on | one the project had off stayed off | on | real; `logs::mcp` |
| blocked in a settings file | not there, says blocked before a start | right | right | real; `logs::mcp` |
| refused `.mcp.json` server | not listed by Claude Code | right | right | real |
| unapproved `.mcp.json` server, + New | ticked, as it loads | unticked | ticked | real; `logs::mcp` |
| needs signing in, turned on | on, "needs sign-in", Sign in | raw error | as expected | real; `mcp-truth` |
| fails to start, turned on | on, why in a few words | raw error | as expected | real; `mcp-truth` |
| hangs as it starts | "turning on…", then why | "no answer in 20 s" | as expected | real, here and on the Docker machine |
| list or switch at rest | starts it, then shows it | "it's paused" | as expected | `mcp_switches`, `mcp-truth` |
| on a machine | as here | as above | as here | Docker machine, real Claude Code |
| Codex: off, on, resume | that conversation only; your config untouched | right | right | real; `parity_machines` |
| Codex mid-turn | refused, says to wait: it takes a switch only as it opens | right | right | `parity_machines` |
| Codex at rest | starts with it | refused | as expected | `parity_machines` |
| Pi: off, on, a new Pi on the conversation | kept | kept | kept | real Pi, `pi_mcp_real` |
| Pi, after a Claude session's switch | unchanged | changed at its next start | unchanged | `pi_mcp` |
| Claude in your own terminal | ticks as it will start; restarts with them | wrong ticks (6) | right | `logs::mcp` |

## Not checked, or left as it is

- A sign-in finished in a browser with real Claude Code, and Claude Code in a real terminal window: read from the code and
  covered by unit tests only.
- Codex and Pi on the Docker machine: they go through the same path as Claude Code there; tested with stand-ins.
- Pi writes its conversation from its first reply on: a switch made before that is lost if it's restarted before it.
- Pi doesn't load a `.mcp.json` server nobody approved, though Claude Code run by Cue does. Safer, so left.
- Claude Code itself still holds everything up to 30 s for a server that hangs; Cue can only say "turning on…".
- A switch made outside Cue (`/mcp` in a terminal) reaches sessions Cue has no switch of its own for.

## Second round: the machines in real use

The first round was proven on a test machine with no claude.ai account. On two real ones (a Mac and a Linux box reached
over SSH, Claude Code 2.1.319 and 2.1.337, throwaway sessions only) four more faults showed, none of which that test
machine could:

1. **Connectors listed late.** A machine's Claude Code lists its claude.ai connectors 0.5 to 6 s after it starts (longest
   while it renews its own sign-in). A list opened meanwhile showed none and never asked again; a switch was refused
   ("Server not found"); an "off" sent as it started was refused too, and the connector came on.
   Now: the list asks again for 15 s after a start; a switch waits for the server to be listed; the session's own
   switches are given again once it is (`hub/mcp.rs` `mcp_give`).
2. **"Connected" without a sign-in** (on this Mac as well). A connector nobody signed in to reads "connected", tools and
   all, once it's turned off and on or reconnected; every call is refused. `claude mcp list` says the same. Only a
   starting session has it right, so one turned on is checked with a Claude Code started for a moment, with no message
   (`hosted/connectors.rs`, 2 to 7 s), and stays "needs sign-in" until that finds it signed in to; then it's connected
   by itself (`hub/mcp_truth.rs`).
3. **Servers only this Mac has** weren't in a machine's list at all. Now they're last in it, with what's missing. One
   with no key and no path of this Mac's can be set up there with a click (`claude mcp add` there, then the session
   starts again); any other says why it's left to you (`logs/mcp/there.rs`, `hub/mcp_there.rs`). One that's there as a
   claude.ai connector at the same address isn't missing.
4. **Signing in from here** ended on an address this Mac's browser can't reach, to be copied and pasted. Now Cue answers
   at that address on this Mac, once, and hands it to the agent there (`ipc/mcp_catch.rs`). Pasting stays where the port
   is taken, or from another device.

| Case, on both machines | Before | Now | Checked by |
|---|---|---|---|
| list opened just after a start | some or all connectors missing | fills by itself | real timing; `mcp_switches`, `mcp-machine` |
| off as it starts, or a switch at once | refused where it lists late | done once it's listed | the requests, real; `mcp_switches` |
| off, then on, a signed-in connector | under 1 s | the same, and up to 7 s more to check it, at most every 10 min | real |
| off, then on, one not signed in to | "connected", calls refused | "needs sign-in" | the check, real; `mcp_switches` |
| a tool of each connected server | answers | answers | real, one harmless call each |
| a server only this Mac has | not mentioned | what's missing, Set it up there | `claude mcp add` in a scratch home there; `mcp_switches`, `mcp-machine` |
| a server's own sign-in on a Mac over SSH | "unlock your Mac's keychain" | says it's that machine's, and what works | real words |

Not checked: a sign-in finished for real, on claude.ai or a server's own page (it's the account's owner to do; a made-up
answer reached the machine's Claude Code and was refused by it, as it should). `.mcp.json` servers and plugins missing on
a machine aren't listed as missing: they come with the project's files, or the plugin.
