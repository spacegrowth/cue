// Stand-in models for the live run (tests/e2e/journeys/agents-live.test.js): each speaks one API as a real agent CLI
// asks it, on 127.0.0.1, so no account, sign-in or token is ever used. They all decide the same way, from the last
// user text: "RUN: <cmd>" calls the agent's shell tool, a line "ASK" its question tool, else they say back the Cue
// reply lines they were sent (DECIDED:, INBOX: …) or "echo: …". After a tool's output they say "done: <output>".
// `seen` keeps every request (its path, body, and the last user text or tool output it ended with).
import http from "node:http";

const REPLY_LINE = /^(DONE|DECIDED|INBOX|ATTACH|ITEM|CHECK|PREVIEW):/;
/** Cue's How you write note to a Codex (reply_style.rs `note`): a part of its own after the message's words. */
export const isNote = (part) => part.startsWith("(How you write (Cue's setting, ");

/** What the model says to `text`, the last thing it was sent: a call of one of `tools`, or words. */
function decide(text, tools) {
  const run = text.match(/RUN: (.*)/);
  if (run) return { run: run[1].trim() };
  if (text.split("\n").some((l) => l.trim() === "ASK")) return { ask: true, offered: tools.join(",") };
  // Reply lines of its own, not in what it was sent: Cue can only have them from the reply.
  const lines = text.match(/^LINES FOR (\w+)$/m);
  if (lines) return { say: replyLines(lines[1]).join("\n") };
  const said = text.split("\n").filter((l) => REPLY_LINE.test(l.trim())).map((l) => l.trim());
  return { say: said.length ? said.join("\n") : "echo: " + text.trim().slice(-200) };
}

/** The reply lines a stand-in says when asked "LINES FOR <agent>": a judgment call and an Inbox message. */
export const replyLines = (agent) => [`DECIDED: kept it small — a ${agent} check`, `INBOX: ${agent} live check | it works`];

/** The question every stand-in asks, and the answer the journey gives. */
export const QUESTION = { question: "Which color?", header: "Color", options: [{ label: "Red", description: "the red one" }, { label: "Blue", description: "the blue one" }] };

/** A compaction's request (Claude Code's summary prompt, Pi's summarization, Codex's compact): its last words ask for a
 *  summary of the conversation. */
const compaction = (r) => typeof r.last === "string" && /summar|compact/i.test(r.last) && !r.last.startsWith("tool:");

function serve(handle) {
  const seen = [];
  const server = http.createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      let j = {};
      try { j = JSON.parse(body); } catch {}
      const r = { path: req.url, body: j, auth: req.headers["x-api-key"] ? "x-api-key" : req.headers.authorization ? "bearer" : "none" };
      seen.push(r);
      // A compaction's answer is held a second, as a real model takes a while: Cue's Compacting line is up meanwhile.
      const hold = (fn) => (compaction(r) ? setTimeout(fn, 1000) : fn());
      const write = res.write.bind(res), end = res.end.bind(res), head = res.writeHead.bind(res);
      const queue = [];
      let held = null;
      res.writeHead = (...a) => { queue.push(() => head(...a)); return res; };
      res.write = (...a) => { queue.push(() => write(...a)); return true; };
      res.end = (...a) => { queue.push(() => end(...a)); if (!held) held = hold(() => queue.forEach((f) => f())) ?? true; return res; };
      try { handle(req, res, j, r); } catch (e) { head(500); end(String(e)); }
    });
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve({ server, seen, port: server.address().port, close: () => server.close() })));
}

/** The Anthropic Messages API, as Claude Code asks it (ANTHROPIC_BASE_URL): streamed when asked, plain JSON when not. */
export function anthropic() {
  let n = 0;
  return serve((req, res, j, r) => {
    if (req.url.includes("count_tokens")) { res.writeHead(200, { "content-type": "application/json" }); return res.end('{"input_tokens":100}'); }
    if (!req.url.includes("/v1/messages")) { res.writeHead(404, { "content-type": "application/json" }); return res.end('{"type":"error","error":{"type":"not_found_error","message":"stand-in"}}'); }
    const id = `msg_${++n}`;
    const msgs = j.messages || [];
    // Claude Code can put a system message after yours (its environment): the last of yours is what it was sent.
    const last = msgs.filter((x) => x.role === "user").pop() || {};
    const content = typeof last.content === "string" ? [{ type: "text", text: last.content }] : last.content || [];
    const tools = (j.tools || []).map((t) => t.name);
    const result = content.find((c) => c.type === "tool_result");
    const text = content.filter((c) => c.type === "text" && !c.text.startsWith("<system-reminder>")).map((c) => c.text).join("\n");
    let blocks;
    let stop = "end_turn";
    if (result && !text.trim()) {
      const out = typeof result.content === "string" ? result.content : (result.content || []).map((c) => c.text || "").join("");
      r.last = `tool: ${out}`;
      blocks = [{ type: "text", text: "done: " + out.slice(-200) }];
    } else {
      r.last = text;
      const d = tools.length ? decide(text, tools) : { say: "echo: " + text.trim().slice(-200) };
      if (d.run && tools.includes("Bash")) {
        blocks = [{ type: "tool_use", id: `toolu_${n}`, name: "Bash", input: { command: d.run, description: "Run it" } }];
        stop = "tool_use";
      } else if (d.ask && tools.includes("AskUserQuestion")) {
        blocks = [{ type: "tool_use", id: `toolu_${n}`, name: "AskUserQuestion", input: { questions: [{ ...QUESTION, multiSelect: false }] } }];
        stop = "tool_use";
      } else if (d.ask) blocks = [{ type: "text", text: (r.noQuestionTool = `no question tool offered: ${d.offered}`) }];
      else blocks = [{ type: "text", text: d.say || "echo" }];
    }
    const usage = { input_tokens: 100, output_tokens: 10, cache_read_input_tokens: 0, cache_creation_input_tokens: 0 };
    const model = j.model || "stand-in";
    if (!j.stream) {
      res.writeHead(200, { "content-type": "application/json" });
      return res.end(JSON.stringify({ id, type: "message", role: "assistant", model, content: blocks, stop_reason: stop, stop_sequence: null, usage }));
    }
    res.writeHead(200, { "content-type": "text/event-stream" });
    const ev = (type, data) => res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`);
    ev("message_start", { message: { id, type: "message", role: "assistant", model, content: [], stop_reason: null, stop_sequence: null, usage: { ...usage, output_tokens: 1 } } });
    blocks.forEach((b, index) => {
      if (b.type === "text") {
        ev("content_block_start", { index, content_block: { type: "text", text: "" } });
        ev("content_block_delta", { index, delta: { type: "text_delta", text: b.text } });
      } else {
        ev("content_block_start", { index, content_block: { type: "tool_use", id: b.id, name: b.name, input: {} } });
        ev("content_block_delta", { index, delta: { type: "input_json_delta", partial_json: JSON.stringify(b.input) } });
      }
      ev("content_block_stop", { index });
    });
    ev("message_delta", { delta: { stop_reason: stop, stop_sequence: null }, usage: { output_tokens: 10 } });
    ev("message_stop", {});
    res.end();
  });
}

/** An OpenAI-style chat completions endpoint, as Pi asks one named in its models.json. */
export function openaiChat() {
  let n = 0;
  return serve((req, res, j, r) => {
    if (!req.url.includes("chat/completions")) { res.writeHead(200, { "content-type": "application/json" }); return res.end('{"data":[]}'); }
    const id = `c${++n}`;
    const msgs = j.messages || [];
    const last = msgs[msgs.length - 1] || {};
    const tools = (j.tools || []).map((t) => t.function?.name || t.name);
    const textOf = (c) => (typeof c === "string" ? c : (c || []).map((x) => x.text || "").join(""));
    let delta;
    let finish = "stop";
    if (last.role === "tool") {
      r.last = `tool: ${textOf(last.content)}`;
      delta = { role: "assistant", content: "done: " + textOf(last.content).slice(-200) };
    } else {
      const text = last.role === "user" ? textOf(last.content) : "";
      r.last = text;
      const d = tools.length ? decide(text, tools) : { say: "echo: " + text.trim().slice(-200) };
      const call = (name, args) => ({ role: "assistant", tool_calls: [{ index: 0, id: `call_${n}`, type: "function", function: { name, arguments: JSON.stringify(args) } }] });
      if (d.run && tools.includes("bash")) { delta = call("bash", { command: d.run }); finish = "tool_calls"; }
      else if (d.ask && tools.includes("ask_user")) { delta = call("ask_user", { question: QUESTION.question, options: QUESTION.options }); finish = "tool_calls"; }
      else if (d.ask) delta = { role: "assistant", content: (r.noQuestionTool = `no question tool offered: ${d.offered}`) };
      else delta = { role: "assistant", content: d.say || "echo" };
    }
    const usage = { prompt_tokens: 100, completion_tokens: 10, total_tokens: 110 };
    if (!j.stream) {
      res.writeHead(200, { "content-type": "application/json" });
      const message = { role: "assistant", content: delta.content ?? null, ...(delta.tool_calls ? { tool_calls: delta.tool_calls.map(({ index, ...c }) => c) } : {}) };
      return res.end(JSON.stringify({ id, object: "chat.completion", created: 0, model: "stand-in", choices: [{ index: 0, message, finish_reason: finish }], usage }));
    }
    res.writeHead(200, { "content-type": "text/event-stream" });
    const chunk = (d, f, u) => res.write(`data: ${JSON.stringify({ id, object: "chat.completion.chunk", created: 0, model: "stand-in", choices: [{ index: 0, delta: d, finish_reason: f ?? null }], ...(u ? { usage: u } : {}) })}\n\n`);
    chunk(delta);
    chunk({}, finish, usage);
    res.end("data: [DONE]\n\n");
  });
}

/** The Responses API, as Codex asks it (its config's model provider). */
export function responses() {
  let n = 0;
  return serve((req, res, j, r) => {
    if (!req.url.includes("responses")) { res.writeHead(200, { "content-type": "application/json" }); return res.end('{"data":[]}'); }
    const input = j.input || [];
    const last = input[input.length - 1] || {};
    const tools = (j.tools || []).map((t) => t.name || t.type);
    const id = `resp_${++n}`;
    const out = (items) => {
      res.writeHead(200, { "content-type": "text/event-stream" });
      const events = [{ type: "response.created", response: { id } }, ...items.map((item) => ({ type: "response.output_item.done", item })),
        { type: "response.completed", response: { id, usage: { input_tokens: 1000, input_tokens_details: { cached_tokens: 500 }, output_tokens: 10, output_tokens_details: { reasoning_tokens: 0 }, total_tokens: 1010 } } }];
      for (const e of events) res.write(`event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`);
      res.end();
    };
    const say = (t) => ({ type: "message", role: "assistant", id: `msg_${n}`, content: [{ type: "output_text", text: t }] });
    const call = (name, args) => ({ type: "function_call", id: `fc_${n}`, call_id: `call_${n}`, name, arguments: JSON.stringify(args) });
    if (last.type === "function_call_output") {
      const o = typeof last.output === "string" ? last.output : JSON.stringify(last.output);
      r.last = `tool: ${o}`;
      return out([say("done: " + o.slice(-200))]);
    }
    // Cue's How you write note comes as a part of its own after the message (hosted/codex.rs), as Claude Code's comes
    // in a system reminder: kept apart, so `last` is the message as typed and `note` what came with it.
    const parts = last.role === "user" ? (last.content || []).map((c) => c.text || "") : [];
    const note = parts.filter(isNote);
    if (note.length) r.note = note.join("");
    const text = parts.filter((p) => !isNote(p)).join("");
    r.last = text;
    const d = decide(text, tools);
    if (d.run) {
      const name = tools.includes("exec_command") ? "exec_command" : "shell";
      return out([call(name, name === "exec_command" ? { cmd: d.run } : { command: ["bash", "-lc", d.run] })]);
    }
    if (d.ask && tools.includes("request_user_input")) return out([call("request_user_input", { questions: [{ id: "color", ...QUESTION }] })]);
    if (d.ask) return out([say((r.noQuestionTool = `no question tool offered: ${d.offered}`))]);
    out([say(d.say)]);
  });
}
