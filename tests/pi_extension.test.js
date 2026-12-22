// Run: node tests/pi_extension.test.js  (#1679: Cue's Pi extension, pi/cue.ts, run by node against a stand-in Cue socket)
// - a Pi started inside a hosted session (it inherits CUE_HOSTED) reports its turns and asks Cue over the socket;
//   only the Pi Cue started (CUE_PI_SESSION naming its --session-id) asks through Pi's dialog;
// - a one-shot Pi quits once its ask is answered (no ten-minute timer left running);
// - file edits and test runs go to Cue before they run, a no blocks them;
// - ask_user can be pick-any, and every pick comes back.
const assert = require("assert");
const fs = require("fs");
const net = require("net");
const os = require("os");
const path = require("path");
const { spawn } = require("child_process");

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "cue-pi-ext-"));
const home = fs.mkdtempSync(path.join("/tmp", "cpx-")); // short: a socket path has a length limit
fs.writeFileSync(path.join(dir, "package.json"), JSON.stringify({ type: "module" }));
fs.mkdirSync(path.join(dir, "node_modules/typebox"), { recursive: true });
fs.writeFileSync(path.join(dir, "node_modules/typebox/package.json"), JSON.stringify({ name: "typebox", type: "module", main: "index.js" }));
const stub = (k) => `${k}: (...a) => ({ kind: "${k}", a })`;
fs.writeFileSync(path.join(dir, "node_modules/typebox/index.js"), `export const Type = { ${["Object", "String", "Array", "Optional", "Boolean"].map(stub).join(", ")} };`);
fs.copyFileSync(path.join(__dirname, "../pi/cue.ts"), path.join(dir, "cue.ts"));

// One scenario per process (the extension reads its environment as it loads): it prints what it saw as one JSON line.
fs.writeFileSync(
  path.join(dir, "run.mjs"),
  `import ext from "./cue.ts";
const on = {}, tools = {}, dialogs = [];
ext({ on: (e, f) => (on[e] = f), registerTool: (t) => (tools[t.name] = t), registerCommand() {}, setSessionName() {}, sendUserMessage() {} });
const ctx = {
  cwd: ${JSON.stringify(dir)}, hasUI: false, isIdle: () => true, abort() {}, getCommands: () => [],
  sessionManager: { getSessionId: () => "S1", getSessionFile: () => "" },
  // Cue's answer to its dialog: an Ask me before check passes, anything else is allowed.
  ui: { input: async (title, placeholder) => { const ask = JSON.parse(placeholder); dialogs.push({ title, ask }); return JSON.stringify({ behavior: ask.kind === "guard" ? "pass" : "allow" }); } },
};
const call = (toolName, input) => on.tool_call({ toolName, input }, ctx);
const out = { dialogs };
const scenario = process.env.SCENARIO;
if (scenario === "turn") {
  await on.agent_end({}, ctx);
  out.gated = await call("bash", { command: "rm -rf build" });
} else if (scenario === "edits") {
  out.edit = await call("edit", { path: "src/a.rs", oldText: "a", newText: "b" });
  out.tests = await call("bash", { command: "pytest -q" });
  out.ls = await call("bash", { command: "ls" });
} else if (scenario === "ask") {
  const r = await tools.ask_user.execute("t", { question: "Which?", options: [{ label: "A" }, { label: "B" }, { label: "C" }], multiSelect: true }, undefined, undefined, ctx);
  out.answer = r.content[0].text;
} else if (scenario === "style") {
  // How they write (#1741): each turn's system prompt, from Cue's config.json as it is at that turn (none at first).
  const fs = await import("node:fs"), cfg = ${JSON.stringify(path.join(home, "config.json"))};
  const turn = (prompt) => on.before_agent_start({ prompt, systemPrompt: "BASE" }, ctx).then((r) => r?.systemPrompt ?? null);
  out.noConfig = await turn("hi");
  fs.writeFileSync(cfg, "{}");
  out.unset = await turn("hi");
  out.lead = await turn('<desk id="d">\\nx\\n</desk>\\n\\nhi');
  for (const s of ["short", "fold", "full"]) { fs.writeFileSync(cfg, JSON.stringify({ reply: { style: s } })); out[s] = await turn("hi"); }
  fs.writeFileSync(cfg, "{}");
} else if (scenario === "usage") {
  const file = ${JSON.stringify(path.join(home, "chatgpt-usage.json"))}, read = async () => { try { return JSON.parse((await import("node:fs")).readFileSync(file, "utf8")); } catch { return null; } };
  // Another provider's headers: nothing kept.
  await on.after_provider_response({ status: 200, headers: { "x-codex-primary-used-percent": "9" } }, { ...ctx, model: { provider: "anthropic" } });
  out.other = await read();
  ctx.model = { provider: "openai-codex" };
  await on.after_provider_response({ status: 200, headers: { "X-Codex-Primary-Used-Percent": "42", "x-codex-primary-window-minutes": "300", "x-codex-primary-reset-at": "1900000000", "x-codex-secondary-used-percent": "7", "x-codex-secondary-window-minutes": "10080", "x-codex-secondary-reset-after-seconds": "60" } }, ctx);
  out.headers = await read();
  await on.provider_stream_event({ provider: "openai-codex", data: { type: "codex.rate_limits", rate_limits: { primary: { used_percent: 55, window_minutes: 300, reset_at: 1900000000 } } } }, ctx);
  out.event = await read();
  await on.provider_stream_event({ provider: "openai-codex", data: { type: "codex.rate_limits", rate_limits: { limit_id: "gpt-x", primary: { used_percent: 99, window_minutes: 300 } } } }, ctx);
  out.bucket = await read();
}
console.log(JSON.stringify(out));
`,
);

/** The stand-in Cue: every message it got, answered by `reply(msg)` (a line to write back, or nothing). */
function cue(reply) {
  const got = [];
  const server = net.createServer((s) => {
    let buf = "";
    s.on("error", () => {});
    s.on("data", (d) => {
      buf += d;
      let i;
      while ((i = buf.indexOf("\n")) >= 0) {
        const m = JSON.parse(buf.slice(0, i));
        buf = buf.slice(i + 1);
        got.push(m);
        const r = reply(m);
        if (r) s.write(JSON.stringify(r) + "\n");
      }
    });
  });
  const sock = path.join(home, "cue.sock");
  try { fs.unlinkSync(sock); } catch {}
  return new Promise((res) => server.listen(sock, () => res({ got, close: () => new Promise((r) => server.close(r)) })));
}

/** One scenario run: what it printed, and how long it took to quit. */
function run(scenario, env, args = []) {
  return new Promise((resolve, reject) => {
    const started = Date.now();
    const p = spawn(process.execPath, ["run.mjs", ...args], { cwd: dir, env: { ...process.env, CUE_HOSTED: "", CUE_PI_SESSION: "", CUE_PI_GATE: "", CUE_HOME: home, SCENARIO: scenario, ...env } });
    let out = "", err = "";
    p.stdout.on("data", (d) => (out += d));
    p.stderr.on("data", (d) => (err += d));
    const kill = setTimeout(() => p.kill(), 20_000);
    p.on("exit", () => {
      clearTimeout(kill);
      const line = out.trim().split("\n").pop();
      if (!line) return reject(new Error(`${scenario}: no output\n${err}`));
      resolve({ ...JSON.parse(line), ms: Date.now() - started });
    });
  });
}

(async () => {
  // A Pi started inside a hosted session: it inherits CUE_HOSTED (and the session Cue named), but isn't on it.
  // `rm` may be a step Ask me before asks about: it goes by Cue first, which lets it pass.
  let c = await cue((m) => (m.type === "ask" ? { type: "decision", behavior: "allow" } : m.type === "guard" ? { type: "pass" } : null));
  let r = await run("turn", { CUE_HOSTED: "1", CUE_PI_SESSION: "H1", CUE_PI_GATE: "off" });
  assert.ok(c.got.some((m) => m.type === "event" && m.event === "stopped" && !m.hosted), "reports its turn: " + JSON.stringify(c.got));
  const ask = c.got.find((m) => m.type === "ask");
  assert.ok(ask && ask.tool_input.command === "rm -rf build", "asks Cue over its socket, its gate not turned off by the session it runs in");
  assert.deepStrictEqual(r.dialogs, [], "no dialog nobody answers");
  assert.strictEqual(r.gated, undefined, "allowed");
  assert.ok(r.ms < 8000, `a one-shot Pi quits once answered (${r.ms}ms)`);
  await c.close();

  // The Pi Cue started: its turns are read from its own output, its asks go through Pi's dialog.
  c = await cue(() => null);
  r = await run("turn", { CUE_HOSTED: "1", CUE_PI_SESSION: "H1" }, ["--mode", "rpc", "--session-id", "H1"]);
  assert.ok(!c.got.some((m) => m.event === "stopped"), "hosted: no turn events");
  assert.ok(r.dialogs.some((d) => d.title === "cue:ask" && d.ask.kind === "permission" && d.ask.tool_input.command === "rm -rf build"), JSON.stringify(r.dialogs));
  await c.close();

  // How they write (#1741): Short and Short + full go on each turn's system prompt, the setting read at that turn.
  c = await cue(() => null);
  r = await run("style", {});
  assert.strictEqual(r.noConfig, null, "no config.json (Pi on another machine): as it was");
  assert.ok(r.unset.startsWith("BASE\n\nHow you write (Cue's setting, Short + full)") && r.unset.includes("<!-- full reply -->"), "never set: Short + full");
  assert.strictEqual(r.lead, null, "a Desk lead's message: its Desk block says it");
  assert.ok(r.short.includes("(Cue's setting, Short)") && r.short.includes("the result first"), r.short);
  assert.ok(r.fold.includes("(Cue's setting, Short + full)"), r.fold);
  assert.strictEqual(r.full, null, "Full: nothing added");
  await c.close();

  // Edits and test runs go to Cue first; a no blocks them. Anything else isn't sent.
  c = await cue((m) => (m.type === "guard" ? { type: "decision", behavior: "deny", message: `stopped ${m.tool_name}` } : null));
  r = await run("edits", {});
  const guards = c.got.filter((m) => m.type === "guard");
  assert.deepStrictEqual(guards.map((g) => g.tool_name), ["edit", "bash"], JSON.stringify(guards));
  assert.deepStrictEqual(guards[0].tool_input, { path: path.join(dir, "src/a.rs") }, "only where it writes, as a whole path");
  assert.strictEqual(guards[1].tool_input.command, "pytest -q");
  assert.deepStrictEqual(r.edit, { block: true, reason: "stopped edit" });
  assert.deepStrictEqual(r.tests, { block: true, reason: "stopped bash" });
  assert.strictEqual(r.ls, undefined);
  await c.close();
  // Hosted, the same go through Pi's dialog.
  c = await cue(() => null);
  r = await run("edits", { CUE_HOSTED: "1", CUE_PI_SESSION: "H1" }, ["--session-id", "H1"]);
  assert.deepStrictEqual(r.dialogs.map((d) => [d.ask.kind, d.ask.tool_name]), [["guard", "edit"], ["guard", "bash"]]);
  await c.close();
  // Started with Ask picked at + New (CUE_PI_GATE=all): the edit and every command ask first, after Cue's check.
  c = await cue(() => null);
  r = await run("edits", { CUE_HOSTED: "1", CUE_PI_SESSION: "H1", CUE_PI_GATE: "all" }, ["--session-id", "H1"]);
  assert.deepStrictEqual(r.dialogs.map((d) => [d.ask.kind, d.ask.tool_name]), [["guard", "edit"], ["permission", "edit"], ["guard", "bash"], ["permission", "bash"], ["permission", "bash"]]);
  assert.strictEqual(r.dialogs[1].ask.tool_input.path, "src/a.rs", "the edit's card names its file");
  await c.close();

  // Pick any: the card is told so, and every pick comes back.
  c = await cue((m) => (m.type === "ask" ? { type: "decision", behavior: "allow", answers: { "Which?": "A, C" } } : null));
  r = await run("ask", {});
  const q = c.got.find((m) => m.type === "ask");
  assert.strictEqual(q.tool_input.questions[0].multiSelect, true);
  assert.strictEqual(r.answer, "User answered: A, C");
  await c.close();

  // A Pi on ChatGPT keeps its plan's limits in Cue's folder for the Board's meter (#1682): from headers or a stream event.
  r = await run("usage", {});
  assert.strictEqual(r.other, null, "another provider's limits aren't ChatGPT's");
  assert.deepStrictEqual(r.headers.windows[0], { pct: 42, minutes: 300, resets_ms: 1900000000000 });
  assert.strictEqual(r.headers.windows[1].minutes, 10080);
  assert.ok(Math.abs(r.headers.windows[1].resets_ms - (r.headers.at_ms + 60000)) < 5000, "reset in seconds from now");
  assert.deepStrictEqual(r.event.windows, [{ pct: 55, minutes: 300, resets_ms: 1900000000000 }]);
  assert.deepStrictEqual(r.bucket.windows, r.event.windows, "a model's own bucket isn't the plan's");

  // Pi's prefilter (#1864): what reaches Cue for a Desk lead's check, read from the file's text (its regexes aren't exported).
  const src = fs.readFileSync(path.join(__dirname, "../pi/cue.ts"), "utf8");
  const env = {};
  for (const name of ["COMMAND_AT", "MAYBE_GUARDED", "MAYBE_TESTS", "HANDED_OFF", "NAMES_OWN", "WRITES_FILE"]) {
    const m = src.match(new RegExp(`const ${name} = ([\\s\\S]*?);\\n`));
    assert.ok(m, name);
    env[name] = new Function(...Object.keys(env), `return ${m[1]}`)(...Object.values(env));
  }
  const sent = (c) => ["MAYBE_GUARDED", "MAYBE_TESTS", "HANDED_OFF", "NAMES_OWN", "WRITES_FILE"].some((n) => env[n].test(c));
  for (const c of [
    "git commit -am x", "npm install left-pad", "make", "A=\"a b\" make", "bash -c \"make\"", "if true; then make; fi", "time git push origin main",
    "sqlite3 db \"update t set a=1\"", "echo '{}' > ~/.cue/config.json", "echo '{}' > ~/.claude/settings.json", "tests/run.sh unit",
    "echo x > src/a.rs", "echo x>src/a.rs", "echo '{}'>src/a.json", "echo \"x\">src/a.rs", "cat a >> src/a.rs", "echo x >| src/a.rs",
    "echo x >& out.txt", "sed -i '' s/a/b/ src/a.rs", "sed -E -i s/a/b/ src/a.rs", "cp x src/b.rs", "mv x src/b.rs", "echo x | tee src/a.rs",
    "install -m 644 a src/b", "rsync -a x/ src/", "ditto a src/b", "if x; then cp a src/b; fi",
  ]) assert.ok(sent(c), `sent to Cue: ${c}`);
  for (const c of ["ls", "grep x f", "ls 2>/dev/null", "jq . f 2>&1 | head", "ls >/dev/null 2>&1", "ls &>/dev/null", "grep -rn install README.md", "grep -rn tee src", "rg 'sed -i' docs", "cat cp.txt", "echo makefile"])
    assert.ok(!sent(c), `not sent: ${c}`);

  fs.rmSync(dir, { recursive: true, force: true });
  fs.rmSync(home, { recursive: true, force: true });
  console.log("pi_extension: ok");
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
