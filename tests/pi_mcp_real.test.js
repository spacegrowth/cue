// Run: node tests/pi_mcp_real.test.js  (#1712: a real Pi calls a tool on an MCP server, through Cue's Pi extension)
// Needs Pi: `pi` on PATH, or PI_BIN naming it (skipped without). Pi runs as Cue hosts it (RPC mode, Cue's extension
// with -e, CUE_HOSTED and the session Cue names), in a folder whose Claude Code config has the test MCP server
// (tests/fixtures/mcp_test_server.js). Its model is a stand-in on this machine (an OpenAI-style endpoint in Pi's
// models.json, nothing leaves it): asked once, it calls `mcp__echo__echo`; given the answer, it says it back.
// Checked: the server's state comes out on Pi's status line `cue:mcp` (and before Pi's "done" for Cue's `/cue-mcp`
// ask, which is how Cue reads it, hosted/pi.rs); the model was offered the server's tools; the call reached the
// server and its answer reached the model.
const assert = require("assert");
const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");
const readline = require("readline");
const { spawn, execFileSync } = require("child_process");

function piBin() {
  if (process.env.PI_BIN) return process.env.PI_BIN;
  try {
    return execFileSync("/bin/sh", ["-lc", "command -v pi"], { encoding: "utf8" }).trim();
  } catch {
    return "";
  }
}
const PI = piBin();
if (!PI) {
  console.log("pi_mcp_real: skipped (no pi here; set PI_BIN to run it)");
  process.exit(0);
}

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "cue-pi-mcp-real-"));
const home = path.join(dir, "home"), agent = path.join(dir, "agent"), work = path.join(dir, "work"), log = path.join(dir, "calls.log");
for (const d of [home, agent, path.join(work, ".git")]) fs.mkdirSync(d, { recursive: true });
fs.writeFileSync(path.join(home, ".claude.json"), JSON.stringify({ mcpServers: { echo: { command: process.execPath, args: [path.join(__dirname, "fixtures/mcp_test_server.js")] } } }));

/** The stand-in model: what it was asked, each time. */
const asked = [];
function chunk(delta, finish) {
  return `data: ${JSON.stringify({ id: "c1", object: "chat.completion.chunk", created: 0, model: "stand-in", choices: [{ index: 0, delta, finish_reason: finish ?? null }] })}\n\n`;
}
const model = http.createServer((req, res) => {
  let body = "";
  req.on("data", (d) => (body += d));
  req.on("end", () => {
    const b = JSON.parse(body || "{}");
    asked.push(b);
    res.writeHead(200, { "content-type": "text/event-stream" });
    const result = (b.messages || []).find((m) => m.role === "tool");
    if (!result) {
      res.write(chunk({ role: "assistant", tool_calls: [{ index: 0, id: "call_1", type: "function", function: { name: "mcp__echo__echo", arguments: JSON.stringify({ text: "hello" }) } }] }));
      res.write(chunk({}, "tool_calls"));
    } else {
      const said = typeof result.content === "string" ? result.content : (result.content || []).map((c) => c.text).join("");
      res.write(chunk({ role: "assistant", content: `The tool said: ${said}` }));
      res.write(chunk({}, "stop"));
    }
    res.end("data: [DONE]\n\n");
  });
});

model.listen(0, "127.0.0.1", async () => {
  const port = model.address().port;
  fs.writeFileSync(path.join(agent, "models.json"), JSON.stringify({ providers: { standin: { baseUrl: `http://127.0.0.1:${port}/v1`, api: "openai-completions", apiKey: "none", models: [{ id: "stand-in", name: "Stand-in", input: ["text"], contextWindow: 100000, maxTokens: 1000 }] } } }));
  const ARGS = ["--mode", "rpc", "-e", path.join(__dirname, "../pi/cue.ts"), "--session-id", "S1", "--model", "standin/stand-in"];
  const OPTS = { cwd: work, env: { ...process.env, HOME: home, PI_CODING_AGENT_DIR: agent, CUE_HOSTED: "1", CUE_PI_SESSION: "S1", CUE_HOME: path.join(dir, "cue"), MCP_TEST_LOG: log } };
  const pi = spawn(PI, ARGS, OPTS);
  let err = "";
  pi.stderr.on("data", (d) => (err += d));
  const lines = [];
  const waiters = [];
  readline.createInterface({ input: pi.stdout }).on("line", (l) => {
    let m;
    try { m = JSON.parse(l); } catch { return; }
    lines.push(m);
    for (const w of [...waiters]) if (w.test(m)) { waiters.splice(waiters.indexOf(w), 1); w.ok(m); }
  });
  const until = (test, what, ms = 30000) => {
    const seen = lines.find(test);
    if (seen) return Promise.resolve(seen);
    return new Promise((ok, no) => {
      const t = setTimeout(() => no(new Error(`no ${what} in ${ms} ms\nPi said:\n${lines.map((l) => JSON.stringify(l)).join("\n").slice(-4000)}\n${err.slice(-2000)}`)), ms);
      waiters.push({ test, ok: (m) => { clearTimeout(t); ok(m); } });
    });
  };
  const send = (m) => pi.stdin.write(JSON.stringify(m) + "\n");
  const mcpState = (m) => m.type === "extension_ui_request" && m.method === "setStatus" && m.statusKey === "cue:mcp" ? JSON.parse(m.statusText) : null;
  try {
    // Its servers' state on its status line, once the server is up.
    await until((m) => mcpState(m)?.servers?.[0]?.status === "connected", "connected server on the status line");
    // Cue's ask: the state is said before Pi's "done" for it.
    const before = lines.length;
    send({ id: "cue-1", type: "prompt", message: '/cue-mcp {"action":"status"}' });
    const done = await until((m) => m.type === "response" && m.id === "cue-1", "answer to /cue-mcp");
    assert.strictEqual(done.success, true, JSON.stringify(done));
    const said = lines.slice(before, lines.indexOf(done)).map(mcpState).filter(Boolean);
    assert.ok(said.length >= 1, "the state comes before the answer");
    assert.deepStrictEqual(said.pop().servers[0].tools, ["echo", "add", "fail"]);
    assert.ok(!lines.slice(before).some((m) => m.type === "agent_start"), "Cue's ask starts no turn");

    // A message: the model calls the server's tool, and gets its answer.
    send({ id: "cue-2", type: "prompt", message: "Say hello through the echo tool" });
    const ran = await until((m) => m.type === "tool_execution_end" && m.toolName === "mcp__echo__echo", "the MCP tool's run");
    assert.strictEqual(ran.isError, false, JSON.stringify(ran));
    assert.match(JSON.stringify(ran.result), /echo: hello/);
    await until((m) => m.type === "agent_end", "the turn's end");
    const offered = (asked[0].tools || []).map((t) => t.function?.name);
    assert.ok(offered.includes("mcp__echo__echo") && offered.includes("mcp__echo__fail"), "the model was offered the server's tools: " + offered.join(","));
    assert.ok(asked.some((b) => JSON.stringify(b.messages).includes("echo: hello")), "the answer reached the model");
    assert.deepStrictEqual(JSON.parse(fs.readFileSync(log, "utf8").trim().split("\n")[0]), { name: "echo", args: { text: "hello" } }, "the call reached the server");

    // #2070: turned off, then a new Pi on the same conversation: still off, and on again stays on after another.
    // `turn`: what Cue asks of the server first, if anything; the state the server settles in.
    const again = async (turn) => {
      const p = spawn(PI, ARGS, OPTS);
      try {
        return await new Promise((ok, no) => {
          setTimeout(() => no(new Error("the new Pi never said its servers")), 30000).unref();
          let asked = !turn, sent = false, last = "";
          readline.createInterface({ input: p.stdout }).on("line", (l) => {
            let m;
            try { m = JSON.parse(l); } catch { return; }
            const s = mcpState(m)?.servers?.[0]?.status;
            if (m.type === "response" && m.id === "cue-turn") asked = true;
            else if (!asked && !sent && s && s !== "pending") return (sent = true), p.stdin.write(JSON.stringify({ id: "cue-turn", type: "prompt", message: `/cue-mcp {"action":"${turn}","server":"echo"}` }) + "\n");
            if (s) last = s;
            if (asked && last && last !== "pending") ok(last);
          });
        });
      } finally {
        const gone = new Promise((r) => p.once("exit", r));
        p.stdin.end();
        setTimeout(() => p.kill(), 3000).unref();
        await gone;
      }
    };
    pi.kill();
    assert.strictEqual(await again("off"), "disabled");
    assert.strictEqual(await again(), "disabled", "still off in a new Pi on the conversation");
    assert.strictEqual(await again("on"), "connected");
    assert.strictEqual(await again(), "connected", "and on again after that");
    console.log("pi_mcp_real: ok");
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    pi.kill();
    model.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
