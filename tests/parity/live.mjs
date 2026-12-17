// The live run: what only a real agent CLI shows. tests/e2e/journeys/agents-live.test.js runs the real `claude`, `pi`
// and `codex` hosted in a private Cue against a stand-in model on this machine, each step recorded. See checks.mjs.
import { cant, feature, live } from "./checks.mjs";

const each = (step) => ({ claude: live(step), pi: live(step), codex: live(step) });

export default {
  group: "Live run on this Mac",
  features: [
    feature("Real agent: send and reply", each("send")),
    feature("Real agent: a command under Ask shows a card, Allow runs it", each("ask")),
    feature("Real agent: Deny holds the command", each("deny")),
    feature("Real agent: DECIDED: and INBOX: lines reach Cue", each("reply-lines")),
    feature("Real agent: its own question tool asks in Cue, the answer gets back", {
      ...each("question"),
      // Seen in the live run: Codex 0.178's tools in Default mode are exec_command, write_stdin, message_user,
      // view_image, list_agent_models, multi_agent_v1, goals, web_search. Cue answers request_user_input
      // (hosted/codex.rs) once Codex asks it.
      codex: cant("Codex 0.178 offers its question tool (request_user_input) only in Plan mode; in Default mode, the one Cue runs it in, it's an unfinished feature that's off (`codex features list`: default_mode_request_user_input, under development, false)"),
    }),
    feature("Real agent: a rename in Cue reaches the agent itself", each("rename")),
    feature('Real agent: Compact is its own compaction, "/compact" never sent', each("compact")),
    feature("Real agent: Codex's per-conversation MCP switch, by reopening the conversation, its config file untouched", {
      // Codex keeps one switch for every session, in your config.toml; Cue switches a server for one conversation by
      // opening it again with the setting (ipc/mcp_codex.rs). Claude Code and Pi switch a server for one conversation
      // in the running session itself, so this reopening step isn't theirs; their switch is checked under "MCP
      // servers on, off and reconnect" (machines.mjs).
      claude: cant("Claude Code switches a server for one conversation in the running session, with no restart, so this reopening step doesn't apply; its switch is checked under \"MCP servers on, off and reconnect\""),
      pi: cant("Pi (Cue's extension) switches a server for one conversation in the running session, with no restart, so this reopening step doesn't apply; its switch is checked under \"MCP servers on, off and reconnect\""),
      codex: live("mcp-switch"),
    }),
    feature("Real agent: a delete held for your yes", each("held-delete")),
    feature("Real agent: a push held for your yes", each("held-push")),
  ],
};
