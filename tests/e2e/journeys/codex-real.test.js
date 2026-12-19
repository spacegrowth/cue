// A real Codex in a private Cue (#1713): Cue runs `codex app-server` hosted, and Codex talks to a stand-in model
// (scripts below), so every step is Codex's own. Runs only when CUE_E2E_CODEX names a codex program; the rest of
// the journeys never need one.
//   CUE_E2E_CODEX=/path/to/codex tests/e2e/run.sh journeys/codex-real.test.js
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { test } from "node:test";
import { journey } from "../lib/journey.js";
import { waitFor } from "../lib/poll.js";
import { isNote } from "../lib/standin-models.js";

const CODEX = process.env.CUE_E2E_CODEX;

/** A stand-in model on a free port, speaking the Responses API as Codex asks it. The last user text decides:
 *  "RUN: <cmd>" calls Codex's shell tool, "ASK" its question tool, else it says back the Cue reply lines it was sent
 *  (or "echo: …"). After a tool's output it says "done: <output>". `seen` keeps every request's input. */
function model() {
  const seen = [];
  let n = 0;
  const server = http.createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      let j = {};
      try { j = JSON.parse(body); } catch {}
      seen.push(j);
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
      if (last.type === "function_call_output") return out([say("done: " + String(last.output).slice(-200))]);
      // Cue's How you write note is a part of its own after the message: the message is the rest.
      const text = last.role === "user" ? (last.content || []).map((c) => c.text || "").filter((p) => !isNote(p)).join("") : "";
      const run = text.match(/RUN: (.*)/);
      if (run) {
        const name = tools.includes("exec_command") ? "exec_command" : "shell";
        const args = name === "exec_command" ? { cmd: run[1] } : { command: ["bash", "-lc", run[1]] };
        return out([{ type: "function_call", id: `fc_${n}`, call_id: `call_${n}`, name, arguments: JSON.stringify(args) }]);
      }
      const lines = text.split("\n").filter((l) => /^(DONE|DECIDED|INBOX|ATTACH|ITEM|CHECK|PREVIEW):/.test(l));
      out([say(lines.length ? lines.join("\n") : "echo: " + text.slice(-200))]);
    });
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve({ server, seen, port: server.address().port })));
}

/** Codex's config in the world's home: the stand-in model, no retries. */
function configure(world, port) {
  const dir = path.join(world.home, ".codex");
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "config.toml"), `model = "mock-model"\nmodel_provider = "mock"\n\n[model_providers.mock]\nname = "mock"\nbase_url = "http://127.0.0.1:${port}/v1"\nwire_api = "responses"\nrequest_max_retries = 0\nstream_max_retries = 0\n`);
  // Cue finds `codex` on its PATH: a folder with only it.
  const bin = path.join(world.root, "codexbin");
  fs.mkdirSync(bin, { recursive: true });
  fs.symlinkSync(CODEX, path.join(bin, "codex"));
  return bin;
}

if (!CODEX) {
  test("a real Codex in Cue (set CUE_E2E_CODEX to run)", { skip: true }, () => {});
} else {
  journey("a hosted Codex: chat, a command it asks for, the reply lines, rename, compact", async (world) => {
    const m = await model();
    try {
      const bin = configure(world, m.port);
      const cwd = fs.mkdtempSync(path.join(world.root, "proj-"));
      await world.quit();
      const launch = world.launch.bind(world);
      const env = world.env.bind(world);
      world.env = (extra = {}) => ({ ...env(extra), PATH: `${bin}:${process.env.PATH}` });
      await launch();
      const started = await world.ui.runDirect((cwd) => invoke("new_session", { agent: "codex", cwd, message: "hello codex", name: "codex check", perm: "ask", hosted: true }), cwd);
      await world.ui.waitText("echo: hello codex", 30_000);
      const sid = await world.ui.run(() => state.sessions.find((s) => JSON.stringify(s).includes("codex"))?.session_id);
      assert.ok(sid, "the Codex session is in the window's state");
      const send = (text) => world.ui.runDirect((sid, text) => invoke("send_to_session", { sessionId: sid, text, images: [], now: false, pressedMs: Date.now() }), sid, text);
      const report = { started, sid };

      // A command: Ask is Codex's "untrusted", so it asks first; Allow on the card runs it.
      await send("RUN: touch made-by-codex");
      const card = await world.ui.waitUntil((sid) => (state.items || []).find((i) => JSON.stringify(i).includes(sid) && JSON.stringify(i).includes("made-by-codex")), "the permission card", 30_000, sid);
      report.card = card;
      await world.ui.runDirect((id) => invoke("respond", { id, decision: { behavior: "allow" } }), card.id);
      await waitFor(() => fs.existsSync(path.join(cwd, "made-by-codex")), "the file Codex made", { timeout: 30_000 });
      await world.ui.waitText("done:", 30_000);

      // Reply lines in its message.
      await send("DECIDED: kept it small — a check\nINBOX: codex check | it works");
      await world.ui.waitText("kept it small", 30_000);

      // Rename reaches Codex itself: its own index of names has it.
      report.rename = await world.ui.runDirect((sid) => invoke("rename_session", { sessionId: sid, name: "codex renamed" }).catch(String), sid);
      const index = path.join(world.home, ".codex", "session_index.jsonl");
      await waitFor(() => fs.existsSync(index) && fs.readFileSync(index, "utf8").includes("codex renamed"), "Codex's own name for it", { timeout: 30_000 });

      // Compact is Codex's own: its conversation file notes a compaction, and "/compact" never reaches the model.
      report.compact = await world.ui.runDirect((sid) => invoke("session_command", { sessionId: sid, action: "compact" }).catch(String), sid);
      const rollout = await world.ui.run((sid) => state.sessions.find((s) => s.session_id === sid)?.transcript_path, sid);
      report.rollout = rollout;
      await waitFor(() => rollout && fs.existsSync(rollout) && /"type":"(compacted|context_compacted)"/.test(fs.readFileSync(rollout, "utf8")), "the compaction in Codex's file", { timeout: 60_000 });
      const texts = () => m.seen.flatMap((j) => (j.input || []).flatMap((i) => (i.content || []).map((c) => c.text || "")));
      assert.ok(!texts().some((t) => t.trim() === "/compact"), "Compact isn't sent as a message");
      // Its process is Cue's: started by Cue's host, never taken for a Codex you run in a terminal.
      const pid = await world.ui.run((sid) => state.sessions.find((s) => s.session_id === sid)?.pid, sid);
      if (pid) {
        const parent = execFileSync("ps", ["-o", "ppid=", "-p", String(pid)], { encoding: "utf8" }).trim();
        report.parent = execFileSync("ps", ["-o", "comm=", "-p", parent], { encoding: "utf8" }).trim();
        report.self = execFileSync("ps", ["-o", "comm=", "-p", String(pid)], { encoding: "utf8" }).trim();
      }
      report.modelSaw = m.seen.map((j) => { const i = j.input || []; const l = i[i.length - 1] || {}; return l.type || (l.content || []).map((c) => c.text || c.type).join("").slice(0, 120); });
      report.state = await world.ui.run(() => ({ sessions: state.sessions, items: state.items, inbox: state.inbox, decisions: state.decisions }));
      fs.writeFileSync(path.join(process.env.CUE_E2E_REPORT || path.join(world.root, "report.json")), JSON.stringify(report, null, 1));
    } finally {
      m.server.close();
    }
  });
}
