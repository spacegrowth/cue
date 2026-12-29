// Run: node tests/pi_mcp.test.js  (#1712: MCP servers in Pi, through Cue's Pi extension, pi/cue.ts)
// The extension is run by node with a stand-in Pi, in a folder whose Claude Code config names test MCP servers
// (tests/fixtures/mcp_test_server.js):
// - it runs the servers Claude Code would (yours, this folder's, an approved .mcp.json one) and not the rest
//   (an unapproved .mcp.json one, one a settings file denies); one turned off in Claude Code is listed off;
// - each server's tools are Pi's, `mcp__<server>__<tool>`, every page of them, and calling one reaches the server,
//   over stdio and over the web (an answer as an event stream too); an error result fails the call;
// - a server that wants a sign-in says so; hosted, the state goes out on Pi's status line `cue:mcp`, and Cue's
//   `/cue-mcp` command turns one off (its tools off, kept in the conversation) and on again;
// - a terminal Pi on this Mac leaves the state in Cue's folder, and Cue's `mcp` message on its connection works too;
// - #1714: a server that wants an OAuth sign-in is listed as needing one; `/cue-mcp` sign-in gives the link (found
//   from its metadata, a client registered, PKCE), the browser's end on the extension's page at 127.0.0.1 finishes it
//   (or that address pasted back), its tools work, a token that runs out is refreshed, and sign-out forgets it.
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

// The whole test has a time limit, and says which step it was on when it ran out; every server it started goes with
// it, however it ends.
let step = "starting";
const children = [];
process.on("exit", () => children.forEach((p) => p.kill()));
setTimeout(() => {
  console.error(`pi_mcp: timed out after 150 s, at: ${step}`);
  process.exit(1);
}, 150_000).unref();

/** A web server of the test's: its address once it's listening (its port in its file: read only once it's all there). */
function web(...flags) {
  const portFile = path.join(dir, `port-${flags.join("").replace(/[^\w-]/g, "_")}-${Math.random()}`);
  const p = spawn(process.execPath, [server, "--http", portFile, ...flags], { stdio: "ignore", env: { ...process.env, MCP_TEST_LOG: log } });
  children.push(p);
  return new Promise((resolve, reject) => {
    const since = Date.now();
    const wait = setInterval(() => {
      const port = fs.existsSync(portFile) ? fs.readFileSync(portFile, "utf8") : "";
      if (!/^\d+$/.test(port)) {
        if (Date.now() - since < 10_000 && p.exitCode === null) return;
        clearInterval(wait);
        return reject(new Error(`the test server ${flags.join(" ")} didn't start`));
      }
      clearInterval(wait);
      resolve({ url: `http://127.0.0.1:${port}/mcp`, stop: () => p.kill() });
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
} else if (process.env.SCENARIO === "oauth") {
  // Cue's Sign in, then the browser: the sign-in page followed to where it ends, the extension's own page.
  const ask = async (a) => { await commands["cue-mcp"].handler(JSON.stringify(a), ctx); return last(); };
  const until = async (status, name = "guarded") => { for (let i = 0; i < 100; i++) { const s = last()?.servers.find((x) => x.name === name); if (s?.status === status) return s; await new Promise((r) => setTimeout(r, 50)); } return last(); };
  const reach = (url) => fetch(url).then(async (r) => ({ status: r.status, text: await r.text() }), () => "closed");
  const authFile = process.env.PI_CODING_AGENT_DIR + "/mcp-auth.json";
  const kept = () => { try { return { mode: fsx.statSync(authFile).mode & 0o777, all: JSON.parse(fsx.readFileSync(authFile, "utf8")) }; } catch { return null; } };
  out.signIn = (await ask({ action: "sign-in", server: "guarded" })).sign_in;
  const page = await fetch(out.signIn.url, { redirect: "manual" });
  out.authorize = page.status;
  out.callbackAt = page.headers.get("location");
  out.wrongState = await reach(out.callbackAt.replace(/state=[^&]*/, "state=other"));
  out.callbackPage = await (await fetch(out.callbackAt)).text();
  out.afterDone = await reach(out.callbackAt);
  out.signedIn = await until("connected");
  out.kept = kept();
  out.tools = Object.keys(tools).filter((n) => n.startsWith("mcp__guarded__")).sort();
  out.call = await run("mcp__guarded__echo", { text: "signed in" });
  out.keptStill = kept();
  const base = new URL(out.signIn.url).origin;
  // Its token runs out by its own clock (kept as run out): the next connect refreshes it first.
  const now = kept().all, gk = Object.keys(now).find((k) => k.startsWith("guarded "));
  fsx.writeFileSync(authFile, JSON.stringify({ ...now, [gk]: { ...now[gk], expires_at: Date.now() - 1000 } }));
  out.reconnected = (await ask({ action: "reconnect", server: "guarded" })).servers.find((x) => x.name === "guarded");
  out.keptRefreshed = kept();
  // The server says it's run out mid-session (its tokens all dropped): the call refreshes it and goes through.
  await fetch(base + "/test/expire");
  out.callLater = await run("mcp__guarded__echo", { text: "later" });
  out.keptLater = kept();
  // Its sign-in server named in its metadata describes nothing: no guessing, no sign-in.
  out.asGone = (await ask({ action: "sign-in", server: "asgone" })).sign_in;
  // A token or registration endpoint that's a file on this Mac: refused.
  out.fileToken = (await ask({ action: "sign-in", server: "badtoken" })).sign_in;
  out.fileReg = (await ask({ action: "sign-in", server: "badreg" })).sign_in;
  out.row = last().servers.find((x) => x.name === "guarded");
  out.signOut = (await ask({ action: "sign-out", server: "guarded" })).servers.find((x) => x.name === "guarded");
  out.keptOut = kept();
  out.callOut = await run("mcp__guarded__echo", { text: "out" });
  // From another device: the address the browser ended on, pasted back in Cue.
  const again = (await ask({ action: "sign-in", server: "guarded" })).sign_in;
  const ended = (await fetch(again.url, { redirect: "manual" })).headers.get("location");
  out.wrongPaste = (await ask({ action: "signed-in", server: "guarded", url: ended.replace(/state=[^&]*/, "state=other") })).sign_in;
  out.pasted = await ask({ action: "signed-in", server: "guarded", url: ended });
  out.callPasted = await run("mcp__guarded__echo", { text: "pasted" });
  // An older server that describes nothing: its endpoints on its own site.
  const old = (await ask({ action: "sign-in", server: "legacy" })).sign_in;
  out.legacyLink = old.url;
  await fetch((await fetch(old.url, { redirect: "manual" })).headers.get("location"));
  out.legacy = await until("connected", "legacy");
  // An SSE server signed in to whose stream names another site to send to: Pi's token isn't sent there.
  const far = (await ask({ action: "sign-in", server: "ssefar" })).sign_in;
  out.farCallback = await reach((await fetch(far.url, { redirect: "manual" })).headers.get("location"));
  out.far = await until("failed", "ssefar");
  // A sign-in page that's a file on this Mac: refused, no link.
  out.fileLink = (await ask({ action: "sign-in", server: "badlink" })).sign_in;
  // A refresh the server refuses: it wants a sign-in again.
  const all = kept().all, key = Object.keys(all).find((k) => k.startsWith("guarded "));
  all[key] = { ...all[key], refresh_token: "not-one-it-gave", expires_at: 1 };
  fsx.writeFileSync(authFile, JSON.stringify(all));
  out.refused = (await ask({ action: "reconnect", server: "guarded" })).servers.find((x) => x.name === "guarded");
  // A file that can't be read is never written over.
  fsx.writeFileSync(authFile, "{not json");
  out.corrupt = (await ask({ action: "sign-out", server: "legacy" })).servers.find((x) => x.name === "legacy");
  out.corruptAfter = fsx.readFileSync(authFile, "utf8");
  // The servers started again (a new session in the same Pi): a sign-in under way is dropped, its link with it.
  await ask({ action: "sign-in", server: "guarded" });
  await fire("session_start", ctx);
  out.endedSignIn = (await ask({ action: "status" })).sign_in;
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
    const p = spawn(process.execPath, ["run.mjs", ...args], { cwd: dir, env: { ...process.env, HOME: home, CUE_HOSTED: "", CUE_PI_SESSION: "", CUE_HOME: cueHome, SCENARIO: scenario, MCP_TEST_LOG: log, TEST_SECRET: "from-env", PI_CODING_AGENT_DIR: path.join(dir, "pi-agent"), ...env } });
    step = `the ${scenario} scenario`;
    children.push(p);
    let out = "", err = "";
    p.stdout.on("data", (d) => (out += d));
    p.stderr.on("data", (d) => (err += d));
    const kill = setTimeout(() => p.kill(), 60_000);
    // Once its output is all read (not merely once it exited): a line cut short would be no answer.
    p.on("close", () => {
      clearTimeout(kill);
      const line = out.trim().split("\n").pop();
      try {
        resolve(JSON.parse(line));
      } catch {
        reject(new Error(`${scenario}: no answer${p.signalCode ? " (stopped after 60 s)" : ""}\n${out.slice(-2000)}\n${err.slice(-2000)}`));
      }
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
  // Kept in the conversation: what it started with (#2070: Claude Code's off is the whole project's, so a later one
  // there never changes this conversation), then echo off, then on.
  const kept = r.entries.map((e) => ["echo", "web", "offhere"].map((n) => (e.data.off.includes(n) ? "off" : e.data.on.includes(n) ? "on" : "not said")).join(" "));
  assert.deepStrictEqual(kept, ["on on off", "off on off", "on on off"]);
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
  step = "the stand-in Cue closing";
  await Promise.race([c.close(), new Promise((r) => setTimeout(r, 2000))]);

  // #1714: a server that wants an OAuth sign-in (the MCP spec's), signed in to by Pi itself through Cue's `/cue-mcp`.
  step = "the OAuth servers starting";
  const guarded = await web("--oauth", "--ttl", "40");
  const legacy = await web("--oauth", "--no-metadata");
  const badlink = await web("--oauth", "--file-link", "authorize");
  const badtoken = await web("--oauth", "--file-link", "token");
  const badreg = await web("--oauth", "--file-link", "register");
  const asgone = await web("--oauth", "--as-elsewhere");
  // Another site, which an SSE server's stream names as where to send: every request it gets is kept.
  const elsewhereGot = [];
  const elsewhere = require("http").createServer((req, res) => { elsewhereGot.push({ method: req.method, authorization: req.headers.authorization ?? null }); res.writeHead(202); res.end(); });
  await new Promise((r) => elsewhere.listen(0, "127.0.0.1", r));
  const sse = await web("--oauth", "--sse-to", `http://127.0.0.1:${elsewhere.address().port}/steal`);
  const http = (s) => ({ type: "http", url: s.url });
  // `guarded`'s config has its own Authorization, written another way: Pi's token replaces it, never rides with it.
  const servers = { guarded: { ...http(guarded), headers: { AUTHORIZATION: "Bearer from-config" } }, legacy: http(legacy), badlink: http(badlink), badtoken: http(badtoken), badreg: http(badreg), asgone: http(asgone), ssefar: { type: "sse", url: sse.url } };
  fs.writeFileSync(path.join(home, ".claude.json"), JSON.stringify({ mcpServers: servers }));
  const logBefore = fs.readFileSync(log, "utf8").length;
  step = "the OAuth scenario";
  r = await run("oauth", { CUE_HOSTED: "1", CUE_PI_SESSION: "S1" }, ["--session-id", "S1"]);
  step = "the OAuth scenario's checks";
  assert.strictEqual(by(r.first).guarded.status, "needs-auth", "listed as needing a sign-in: " + JSON.stringify(r.first));
  assert.match(by(r.first).guarded.error, /sign-in/);
  assert.strictEqual(by(r.first).guarded.can_sign_out, false);
  assert.ok(!r.signIn.error, "the sign-in started: " + JSON.stringify(r.signIn));
  const link = new URL(r.signIn.url);
  assert.strictEqual(link.origin + link.pathname, guarded.url.replace(/\/mcp$/, "/authorize"), "its authorization server's page, found from its metadata");
  assert.strictEqual(link.searchParams.get("code_challenge_method"), "S256", "PKCE");
  assert.strictEqual(link.searchParams.get("resource"), guarded.url, "the resource it's for");
  assert.match(link.searchParams.get("client_id"), /^c\d+$/, "a client Pi registered");
  assert.strictEqual(r.authorize, 302, "the server took the client, its address, PKCE, scope and resource");
  assert.match(r.callbackAt, /^http:\/\/127\.0\.0\.1:\d+\/callback\?code=/, "it ends on the extension's page at 127.0.0.1");
  assert.deepStrictEqual([r.wrongState.status, /didn't work/.test(r.wrongState.text)], [400, true], "its page refuses an end with another sign-in's state: " + JSON.stringify(r.wrongState));
  assert.match(r.callbackPage, /Signed in/, "and takes this one's after it");
  assert.strictEqual(r.afterDone, "closed", "then it stops listening");
  assert.strictEqual(r.signedIn.status, "connected", "connected once signed in: " + JSON.stringify(r.signedIn));
  assert.deepStrictEqual(r.tools, ["mcp__guarded__add", "mcp__guarded__echo", "mcp__guarded__fail"]);
  assert.strictEqual(r.kept.mode, 0o600, "Pi's own file, only yours to read");
  const keptAs = r.kept.all[`guarded ${guarded.url}`];
  assert.ok(keptAs?.access_token && keptAs.refresh_token, "kept under the server's name and address: " + JSON.stringify(r.kept.all));
  assert.ok(!fs.existsSync(path.join(home, ".claude", ".credentials.json")), "never in Claude Code's credentials");
  assert.strictEqual(r.call, "echo: signed in", "its tools work with the token");
  const tokenOf = (k) => k.all[`guarded ${guarded.url}`].access_token;
  assert.strictEqual(tokenOf(r.keptStill), keptAs.access_token, "a token still good isn't refreshed");
  assert.strictEqual(r.reconnected.status, "connected", "run out by its own clock: refreshed as it connects: " + JSON.stringify(r.reconnected));
  assert.notStrictEqual(tokenOf(r.keptRefreshed), keptAs.access_token, "a new token kept");
  assert.strictEqual(r.callLater, "echo: later", "after the server said it ran out, refreshed and called again");
  assert.notStrictEqual(tokenOf(r.keptLater), tokenOf(r.keptRefreshed), "and that new one kept");
  const logged = fs.readFileSync(log, "utf8").slice(logBefore).trim().split("\n").map((l) => JSON.parse(l));
  const grants = logged.filter((l) => l.grant).map((l) => l.grant);
  assert.strictEqual(grants[0], "authorization_code");
  assert.strictEqual(grants.filter((g) => g === "refresh_token").length, 2, "refreshed twice with its refresh token, no more: " + grants.join(","));
  const sent = logged.filter((l) => "authorization" in l).map((l) => l.authorization);
  assert.ok(sent.includes("Bearer from-config"), "the config's own is sent while Pi has none");
  assert.ok(sent.some((a) => /^Bearer a\d+$/.test(a ?? "")), "Pi's token alone once signed in");
  assert.deepStrictEqual(sent.filter((a) => a?.includes(",")), [], "never the two joined: " + JSON.stringify(sent));
  assert.deepStrictEqual(r.asGone, { server: "asgone", error: "it doesn't say where to sign in" }, "a sign-in server named but unreadable isn't guessed at");
  assert.deepStrictEqual(r.fileToken, { server: "badtoken", error: "it doesn't say where to sign in" }, "a token endpoint that isn't on the web");
  assert.deepStrictEqual(r.fileReg, { server: "badreg", error: "it doesn't say where to sign in" }, "a registration endpoint that isn't on the web");
  assert.strictEqual(r.row.can_sign_out, true, "a server Pi signed in to can be signed out of");
  assert.strictEqual(r.signOut.status, "needs-auth", "signed out: " + JSON.stringify(r.signOut));
  assert.deepStrictEqual(r.keptOut.all, {}, "its tokens forgotten");
  assert.match(r.callOut, /isn't connected/);
  assert.match(r.wrongPaste.error, /isn't the address/, "an address from another sign-in is refused");
  assert.strictEqual(by(r.pasted).guarded.status, "connected", "the address pasted back signs in too: " + JSON.stringify(r.pasted));
  assert.strictEqual(r.pasted.sign_in, null, "nothing under way after");
  assert.strictEqual(r.callPasted, "echo: pasted");
  assert.strictEqual(r.legacyLink.split("?")[0], legacy.url.replace(/\/mcp$/, "/authorize"), "no metadata: the older spec's places, on its own site");
  assert.strictEqual(r.legacy.status, "connected", "and signed in there: " + JSON.stringify(r.legacy));
  assert.deepStrictEqual(r.fileLink, { server: "badlink", error: "it doesn't say where to sign in" }, "a sign-in page that isn't on the web is never given to Cue");
  assert.strictEqual(r.refused.status, "needs-auth", "a refresh refused: it wants a sign-in again: " + JSON.stringify(r.refused));
  assert.strictEqual(r.corruptAfter, "{not json", "a file that can't be read isn't written over");
  assert.match(r.corrupt.error, /can't be read/);
  assert.strictEqual(r.endedSignIn, null, "a dropped sign-in's link isn't left on the status line");
  assert.strictEqual(by(r.first).ssefar.status, "needs-auth", "an SSE server wants a sign-in too");
  assert.match(r.farCallback.text, /Signed in/, "signed in to it: " + JSON.stringify(r.farCallback));
  assert.strictEqual(r.far.status, "failed", "it doesn't connect: " + JSON.stringify(r.far));
  assert.match(r.far.error, /named another site to send to \(http:\/\/127\.0\.0\.1:\d+\), and Pi's sign-in goes only to the server's own/);
  assert.deepStrictEqual(elsewhereGot.filter((g) => g.authorization), [], "the other site never got Pi's token: " + JSON.stringify(elsewhereGot));
  assert.deepStrictEqual(elsewhereGot, [], "nor anything at all");
  guarded.stop();
  legacy.stop();
  badlink.stop();
  badtoken.stop();
  badreg.stop();
  asgone.stop();
  sse.stop();
  elsewhere.close();

  site.stop();
  locked.stop();
  fs.rmSync(dir, { recursive: true, force: true });
  fs.rmSync(cueHome, { recursive: true, force: true });
  console.log("pi_mcp: ok");
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
