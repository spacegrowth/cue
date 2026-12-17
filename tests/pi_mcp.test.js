// Run: node tests/pi_mcp.test.js  (#1712: MCP servers in Pi, through Cue's Pi extension, pi/cue.ts)
// The extension is run by node with a stand-in Pi, in a folder whose Claude Code config names test MCP servers
// (tests/fixtures/mcp_test_server.js):
// - it runs the servers Claude Code would (yours, this folder's, an approved .mcp.json one) and not the rest
//   (an unapproved .mcp.json one, one a settings file denies); one turned off in Claude Code is listed off;
// - each server's tools are Pi's, `mcp__<server>__<tool>`, every page of them, and calling one reaches the server,
//   over stdio and over the web (an answer as an event stream too); an error result fails the call;
// - a server that wants a sign-in says so; hosted, the state goes out on Pi's status line `cue:mcp`, and Cue's
//   `/cue-mcp` command turns one off (its tools off, kept in the conversation) and on again;
// - a terminal Pi on this Mac leaves the state in Cue's folder, and Cue's `mcp` message on its connection works too.
const assert = require("assert");
const fs = require("fs");
const net = require("net");
const os = require("os");
const path = require("path");
const { spawn } = require("child_process");

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "cue-pi-mcp-"));
const work = path.join(dir, "work");
const home = path.join(dir, "home");
const cueHome = fs.mkdtempSync(path.join("/tmp", "cpm-")); // short: a socket path has a length limit
fs.mkdirSync(path.join(work, ".git"), { recursive: true });
fs.mkdirSync(path.join(home, ".claude"), { recursive: true });
fs.writeFileSync(path.join(dir, "package.json"), JSON.stringify({ type: "module" }));
fs.mkdirSync(path.join(dir, "node_modules/typebox"), { recursive: true });
fs.writeFileSync(path.join(dir, "node_modules/typebox/package.json"), JSON.stringify({ name: "typebox", type: "module", main: "index.js" }));
const stub = (k) => `${k}: (...a) => ({ kind: "${k}", a })`;
fs.writeFileSync(path.join(dir, "node_modules/typebox/index.js"), `export const Type = { ${["Object", "String", "Array", "Optional", "Boolean"].map(stub).join(", ")} };`);
fs.copyFileSync(path.join(__dirname, "../pi/cue.ts"), path.join(dir, "cue.ts"));
const server = path.join(__dirname, "fixtures/mcp_test_server.js");
const log = path.join(dir, "calls.log");

/** A web server of the test's: its address once it's listening. */
function web(...flags) {
  const portFile = path.join(dir, `port-${flags.join("")}-${Math.random()}`);
  const p = spawn(process.execPath, [server, "--http", portFile, ...flags], { stdio: "ignore", env: { ...process.env, MCP_TEST_LOG: log } });
  return new Promise((resolve) => {
    const wait = setInterval(() => {
      if (!fs.existsSync(portFile)) return;
      clearInterval(wait);
      resolve({ url: `http://127.0.0.1:${fs.readFileSync(portFile, "utf8")}/mcp`, stop: () => p.kill() });
    }, 50);
  });
}

// The stand-in Pi: one scenario per process (the extension reads its environment as it loads); it prints what it saw.
fs.writeFileSync(
  path.join(dir, "run.mjs"),
  `import ext from "./cue.ts";
import * as fsx from "node:fs";
const on = {}, tools = {}, commands = {}, statuses = [], entries = [];
const fire = async (e, ctx) => { for (const f of on[e] ?? []) await f({}, ctx); };
let active = ["read", "bash", "edit", "write"];
const pi = {
  on: (e, f) => (on[e] ??= []).push(f), registerTool: (t) => { tools[t.name] = t; active.push(t.name); }, registerCommand: (n, c) => (commands[n] = c),
  getActiveTools: () => [...active], setActiveTools: (n) => (active = [...n]), appendEntry: (type, data) => entries.push({ type: "custom", customType: type, data }),
  setSessionName() {}, sendUserMessage() {},
};
ext(pi);
const ctx = {
  cwd: ${JSON.stringify(work)}, hasUI: true, isIdle: () => true, abort() {}, getCommands: () => [],
  sessionManager: { getSessionId: () => "S1", getSessionFile: () => "", getBranch: () => JSON.parse(process.env.BRANCH || "[]") },
  ui: { setStatus: (k, t) => statuses.push([k, t]), input: async () => undefined },
};
const out = {};
const last = () => JSON.parse(statuses.filter(([k]) => k === "cue:mcp").pop()?.[1] ?? "null");
const file = ${JSON.stringify(path.join(cueHome, "pi-mcp", "S1.json"))};
const state = () => { if (process.env.CUE_HOSTED) return last(); try { return JSON.parse(fsx.readFileSync(file, "utf8")); } catch { return null; } };
const settled = async () => { for (let i = 0; i < 200; i++) { const s = state(); if (s && s.servers.every((x) => x.status !== "pending")) return s; await new Promise((r) => setTimeout(r, 50)); } return state(); };
const run = async (name, args) => { try { const r = await tools[name].execute("c1", args, undefined, undefined, ctx); return r.content.map((c) => c.text).join("\\n"); } catch (e) { return "failed: " + e.message; } };
await fire("session_start", ctx);
out.first = await settled();
out.tools = Object.keys(tools).sort();
out.active = active.filter((n) => n.startsWith("mcp__")).sort();
if (process.env.SCENARIO === "hosted") {
  out.echo = await run("mcp__echo__echo", { text: "hi" });
  out.add = await run("mcp__web__add", { a: 2, b: 3 });
  out.fail = await run("mcp__echo__fail", {});
  out.hidden = await commands["cue-mcp"].handler(JSON.stringify({ action: "off", server: "echo" }), ctx);
  out.off = last();
  out.activeOff = active.filter((n) => n.startsWith("mcp__echo__"));
  out.callOff = await run("mcp__echo__echo", { text: "hi" });
  out.entries = entries;
  await commands["cue-mcp"].handler(JSON.stringify({ action: "on", server: "echo" }), ctx);
  out.on = last();
  out.echoAgain = await run("mcp__echo__echo", { text: "again" });
} else if (process.env.SCENARIO === "terminal") {
  // Cue's message on the session's connection (the stand-in Cue sends it once Pi subscribes).
  for (let i = 0; i < 100; i++) { const s = state(); if (s?.servers.find((x) => x.name === "shared")?.status === "disabled") break; await new Promise((r) => setTimeout(r, 50)); }
  out.after = state();
}
await fire("session_shutdown", ctx);
out.leftFile = fsx.existsSync(file);
console.log(JSON.stringify(out));
process.exit(0);
`,
);

/** The stand-in Cue: sends `first` to a session that subscribes, and keeps what it's told. */
function cue(first) {
  const got = [];
  const srv = net.createServer((s) => {
    let buf = "";
    s.on("error", () => {});
    s.on("data", (d) => {
      buf += d;
      let i;
      while ((i = buf.indexOf("\n")) >= 0) {
        const m = JSON.parse(buf.slice(0, i));
        buf = buf.slice(i + 1);
        got.push(m);
        if (m.type === "subscribe" && first) s.write(JSON.stringify(first) + "\n");
      }
    });
  });
  const sock = path.join(cueHome, "cue.sock");
  try { fs.unlinkSync(sock); } catch {}
  return new Promise((res) => srv.listen(sock, () => res({ got, close: () => new Promise((r) => srv.close(r)) })));
}

function run(scenario, env, args = []) {
  return new Promise((resolve, reject) => {
    const p = spawn(process.execPath, ["run.mjs", ...args], { cwd: dir, env: { ...process.env, HOME: home, CUE_HOSTED: "", CUE_PI_SESSION: "", CUE_HOME: cueHome, SCENARIO: scenario, MCP_TEST_LOG: log, TEST_SECRET: "from-env", ...env } });
    let out = "", err = "";
    p.stdout.on("data", (d) => (out += d));
    p.stderr.on("data", (d) => (err += d));
    const kill = setTimeout(() => p.kill(), 30_000);
    p.on("exit", () => {
      clearTimeout(kill);
      const line = out.trim().split("\n").pop();
      if (!line) return reject(new Error(`${scenario}: no output\n${err}`));
      resolve(JSON.parse(line));
    });
  });
}

(async () => {
  const site = await web();
  const locked = await web("--auth");
  const node = process.execPath;
  // Yours, this folder's (a web one, its address from the environment), one Claude Code has off here; a .mcp.json
  // with one approved and one not; a settings file denying one of yours.
  fs.writeFileSync(path.join(home, ".claude.json"), JSON.stringify({
    mcpServers: { echo: { command: node, args: [server] }, denied: { command: node, args: [server] }, locked: { type: "http", url: locked.url } },
    projects: { [work]: { mcpServers: { web: { type: "http", url: site.url.replace(/\d+\/mcp$/, "${TEST_PORT}/mcp") }, offhere: { command: node, args: [server] } }, disabledMcpServers: ["offhere"], enabledMcpjsonServers: ["shared"] } },
  }));
  fs.writeFileSync(path.join(work, ".mcp.json"), JSON.stringify({ mcpServers: { shared: { command: node, args: [server] }, unapproved: { command: node, args: [server] } } }));
  fs.writeFileSync(path.join(home, ".claude", "settings.json"), JSON.stringify({ deniedMcpServers: [{ serverName: "denied" }] }));
  const port = site.url.match(/:(\d+)\//)[1];

  // Hosted: its state on Pi's status line.
  let r = await run("hosted", { CUE_HOSTED: "1", CUE_PI_SESSION: "S1", TEST_PORT: port }, ["--mode", "rpc", "--session-id", "S1"]);
  const by = (s) => Object.fromEntries(s.servers.map((x) => [x.name, x]));
  const first = by(r.first);
  assert.deepStrictEqual(Object.keys(first).sort(), ["echo", "locked", "offhere", "shared", "web"], "the ones Claude Code runs here, no more");
  assert.strictEqual(first.echo.status, "connected", JSON.stringify(first.echo));
  assert.deepStrictEqual(first.echo.tools, ["echo", "add", "fail"], "every page of its tools");
  assert.strictEqual(first.web.status, "connected", "a web one, its address filled in from the environment: " + JSON.stringify(first.web));
  assert.strictEqual(first.shared.scope, "project");
  assert.strictEqual(first.offhere.status, "disabled", "off in Claude Code here: listed off, not started");
  assert.strictEqual(first.locked.status, "needs-auth");
  assert.match(first.locked.error, /sign-in/);
  assert.ok(r.tools.includes("mcp__echo__echo") && r.tools.includes("mcp__web__add") && r.tools.includes("mcp__shared__fail"), r.tools.join(","));
  assert.ok(!r.tools.some((t) => t.includes("offhere") || t.includes("unapproved") || t.includes("denied")), r.tools.join(","));
  assert.strictEqual(r.echo, "echo: hi");
  assert.strictEqual(r.add, "5", "over the web, its answer an event stream");
  assert.strictEqual(r.fail, "failed: it failed on purpose", "an error result fails the call");
  const calls = fs.readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  assert.deepStrictEqual(calls.slice(0, 2), [{ name: "echo", args: { text: "hi" } }, { name: "add", args: { a: 2, b: 3 } }], "the calls reached the servers");
  assert.strictEqual(by(r.off).echo.status, "disabled", "turned off from Cue");
  assert.deepStrictEqual(r.activeOff, [], "its tools are off for the model");
  assert.match(r.callOff, /isn't connected \(it's turned off\)/);
  assert.deepStrictEqual(r.entries.map((e) => e.data), [{ off: ["echo"], on: [] }, { off: [], on: [] }], "kept in the conversation: off, then on");
  assert.strictEqual(by(r.on).echo.status, "connected", "and on again");
  assert.strictEqual(r.echoAgain, "echo: again");
  assert.strictEqual(r.leftFile, false, "hosted: nothing in Cue's folder");

  // Off in this conversation before (a restart): it starts off.
  // And one Claude Code has off here, turned on from Cue, starts on.
  r = await run("hosted", { CUE_HOSTED: "1", CUE_PI_SESSION: "S1", TEST_PORT: port, BRANCH: JSON.stringify([{ type: "custom", customType: "cue-mcp-off", data: { off: ["web"], on: ["offhere"] } }]) }, ["--session-id", "S1"]);
  assert.strictEqual(by(r.first).web.status, "disabled");
  assert.strictEqual(by(r.first).offhere.status, "connected");
  assert.deepStrictEqual(r.active.filter((n) => n.startsWith("mcp__web__")), [], "its tools never on");

  // A terminal Pi on this Mac: its state in Cue's folder, and Cue's message on its connection turns one off.
  const c = await cue({ type: "mcp", action: "off", server: "shared" });
  r = await run("terminal", { TEST_PORT: port });
  assert.strictEqual(by(r.after).echo.status, "connected", "its state in Cue's folder: " + JSON.stringify(r.after));
  assert.strictEqual(by(r.after).shared.status, "disabled", "turned off by Cue's message: " + JSON.stringify(r.after));
  assert.ok(c.got.some((m) => m.type === "subscribe"), "it listens on its connection");
  assert.strictEqual(r.leftFile, false, "its file goes when it ends");
  await c.close();

  site.stop();
  locked.stop();
  fs.rmSync(dir, { recursive: true, force: true });
  fs.rmSync(cueHome, { recursive: true, force: true });
  console.log("pi_mcp: ok");
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
