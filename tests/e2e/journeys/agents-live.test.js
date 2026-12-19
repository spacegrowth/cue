// The live run of the agent parity check (#1714): the real `claude`, `pi` and `codex` programs, each hosted in a
// private Cue as + New starts them, against a stand-in model on 127.0.0.1 (lib/standin-models.js), so no account,
// sign-in or token is used and nothing leaves this machine. Each agent runs the same steps, each recorded:
//   send         a message gets its reply shown in Cue
//   ask          a command under Ask shows a permission card; Allow on it runs the command
//   deny         Deny on the card holds it: the command never runs
//   reply-lines  DECIDED: and INBOX: lines in the reply reach Cue (the INBOX: one in its Inbox)
//   question     the agent's own question tool reaches Cue as a question card, and the answer gets back to the model
//   rename       Cue's rename reaches the agent itself (Claude Code's conversation file, Pi's session, Codex's index)
//   compact      Cue's Compact runs the agent's own compaction, the Compacting line ends, "/compact" never reaches the model
//   mcp-switch   (Codex) an MCP server in its config.toml turned off and on again from Cue's MCP list for this one
//                conversation: it restarts on the same conversation, the list says off (Reconnect keeps it off) and
//                then connected, the model
//                is offered the server's tools only while it's on, config.toml is untouched and a second conversation
//                keeps the server
//   held-delete  on a throwaway project with a Desk asking first before a delete and a push (Ask me before), the agent
//   held-push    working there without asking: its `rm -rf` and `git push` wait on a one-way card; No leaves them not
//                run, Yes lets them run
// Each agent is found as CUE_LIVE_CLAUDE / CUE_LIVE_PI / CUE_LIVE_CODEX, else in ~/Library/Caches/cue-parity-agents,
// else on PATH; one that isn't here has every step written as failed ("no <agent> here"), never skipped.
// The results go to CUE_PARITY_LIVE_OUT (scripts/agent-parity.mjs reads it), written after every step:
//   { versions: { claude, pi, codex }, steps: [{ agent, step, ok, why?, detail? }] }
//   node scripts/agent-parity.mjs --group live        or        tests/e2e/run.sh journeys/agents-live.test.js
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { journey } from "../lib/journey.js";
import { waitFor } from "../lib/poll.js";
import { QUESTION, anthropic, openaiChat, responses } from "../lib/standin-models.js";

const STEPS = ["send", "ask", "deny", "reply-lines", "question", "rename", "compact", "mcp-switch", "held-delete", "held-push"];
/** The MCP server of the mcp-switch step: tests/fixtures/mcp_test_server.js over stdio (tools echo, add, fail). */
const MCP = { name: "cuetest", script: fileURLToPath(new URL("../../fixtures/mcp_test_server.js", import.meta.url)) };
const OUT = process.env.CUE_PARITY_LIVE_OUT || path.join(os.tmpdir(), "cue-parity-live.json");
const results = { versions: {}, steps: [] };
const save = () => fs.writeFileSync(OUT, JSON.stringify(results, null, 1));
/** `s` with no folder of this machine in it (the report is committed): your home as ~, temp folders as <tmp>. */
function scrub(s) {
  const esc = (p) => p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return String(s)
    .replace(/(\/private)?\/var\/folders\/[^\s"'`)]*/g, "<tmp>")
    .replace(/(\/private)?\/tmp\/[^\s"'`)]*/g, "<tmp>")
    .replace(new RegExp(esc(os.homedir()), "g"), "~");
}
function record(agent, step, ok, why, detail) {
  results.steps = results.steps.filter((s) => !(s.agent === agent && s.step === step));
  results.steps.push({ agent, step, ok, ...(why ? { why: scrub(why) } : {}), ...(detail ? { detail: scrub(detail).slice(0, 2000) } : {}) });
  save();
}

/** Where agent `name` is on this machine, or "". */
function find(name) {
  const own = process.env[`CUE_LIVE_${name.toUpperCase()}`];
  if (own) return fs.existsSync(own) ? own : "";
  const cached = path.join(os.homedir(), "Library/Caches/cue-parity-agents/node_modules/.bin", name);
  if (fs.existsSync(cached)) return cached;
  try { return execFileSync("/bin/sh", ["-c", `command -v ${name}`], { encoding: "utf8" }).trim(); } catch { return ""; }
}

/** Its `--version`, asked with a scratch home so it touches nothing of yours. */
function version(bin) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "cue-live-ver-"));
  try {
    return execFileSync(bin, ["--version"], { encoding: "utf8", timeout: 30_000, env: { ...process.env, HOME: home, CODEX_HOME: path.join(home, ".codex"), PI_CODING_AGENT_DIR: path.join(home, ".pi/agent") } }).trim().split("\n").pop();
  } catch (e) {
    return scrub(`? (${String(e.message).split("\n")[0]})`);
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
  }
}

/** Every file under `dir`. */
function files(dir) {
  const out = [];
  (function walk(d) {
    let es = [];
    try { es = fs.readdirSync(d, { withFileTypes: true }); } catch { return; }
    for (const e of es) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p);
      else out.push(p);
    }
  })(dir);
  return out;
}
const anyFile = (dir, test) => files(dir).some((f) => test(fs.readFileSync(f, "utf8")));

/** Each agent: its stand-in model, what its private home needs, and where it keeps a name and a compaction. */
const AGENTS = {
  claude: {
    model: anthropic,
    // Codex's own way of switching (tests/parity/live.mjs says why): not a step for it.
    cant: ["mcp-switch"],
    setup(world, port) {
      // Claude Code's own folder is the world's ~/.claude: never yours. The stand-in goes in its settings' `env`, not
      // Cue's environment: Cue drops a provider's ANTHROPIC_* setup from its own at start (lib.rs), as it should.
      const dir = path.join(world.home, ".claude");
      fs.mkdirSync(dir, { recursive: true });
      fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ env: {
        ANTHROPIC_BASE_URL: `http://127.0.0.1:${port}`,
        ANTHROPIC_API_KEY: "stand-in-key",
        CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: "1",
        DISABLE_AUTOUPDATER: "1",
        DISABLE_TELEMETRY: "1",
        DISABLE_ERROR_REPORTING: "1",
      } }, null, 1));
      return {};
    },
    // Claude Code's list of conversations reads the name from the conversation file's custom-title line.
    named: (world, name) => anyFile(path.join(world.home, ".claude/projects"), (t) => t.includes(`"customTitle":${JSON.stringify(name)}`)),
    compacted: (world) => anyFile(path.join(world.home, ".claude/projects"), (t) => t.includes('"compact_boundary"')),
  },
  pi: {
    model: openaiChat,
    cant: ["mcp-switch"],
    // Settings → Pi → its gate asks about every command (bash, write, edit), as Claude Code and Codex ask under +New's
    // Ask; Pi's default gate asks only about a dangerous command, and `touch` isn't one.
    cueConfig: { pi: { gate: "all" } },
    setup(world, port) {
      const dir = path.join(world.home, ".pi/agent");
      fs.mkdirSync(dir, { recursive: true });
      fs.writeFileSync(path.join(dir, "models.json"), JSON.stringify({ providers: { standin: { baseUrl: `http://127.0.0.1:${port}/v1`, api: "openai-completions", apiKey: "none", models: [{ id: "stand-in", name: "Stand-in", input: ["text"], contextWindow: 100000, maxTokens: 1000 }] } } }));
      // keepRecentTokens: Pi compacts only what's older than its last 20,000 tokens ("Nothing to compact" before), and
      // the run's conversation is a few hundred: a small one leaves something to compact, as a long session has.
      fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ defaultProvider: "standin", defaultModel: "stand-in", compaction: { keepRecentTokens: 10 } }));
      return {};
    },
    // Pi keeps a session's name in its session file (a session_info line).
    named: (world, name) => anyFile(path.join(world.home, ".pi/agent/sessions"), (t) => t.includes('"session_info"') && t.includes(JSON.stringify(name))),
    compacted: (world) => anyFile(path.join(world.home, ".pi/agent/sessions"), (t) => t.includes('"type":"compaction"')),
  },
  codex: {
    model: responses,
    // Not offered in Default mode, the one Cue runs it in (tests/parity/live.mjs says why): not a step for it.
    cant: ["question"],
    setup(world, port) {
      const dir = path.join(world.home, ".codex");
      fs.mkdirSync(dir, { recursive: true });
      // The mcp-switch step's server, in the private home's config.toml, as you'd add one (`codex mcp add`).
      // Kept as written: mcp-switch checks the file is still exactly this.
      world.codexConfigWritten = `model = "mock-model"\nmodel_provider = "mock"\n\n[model_providers.mock]\nname = "mock"\nbase_url = "http://127.0.0.1:${port}/v1"\nwire_api = "responses"\nrequest_max_retries = 0\nstream_max_retries = 0\n\n[mcp_servers.${MCP.name}]\ncommand = ${JSON.stringify(process.execPath)}\nargs = [${JSON.stringify(MCP.script)}]\n`;
      fs.writeFileSync(path.join(dir, "config.toml"), world.codexConfigWritten);
      return {};
    },
    named: (world, name) => { const f = path.join(world.home, ".codex/session_index.jsonl"); return fs.existsSync(f) && fs.readFileSync(f, "utf8").includes(JSON.stringify(name)); },
    compacted: (world) => anyFile(path.join(world.home, ".codex/sessions"), (t) => /"type":"(compacted|context_compacted)"/.test(t)),
  },
};

/** The steps agent `agent` is run through: every one but those it can't do. */
const stepsOf = (agent) => STEPS.filter((s) => !(AGENTS[agent].cant || []).includes(s));

/** The steps, for agent `agent` hosted in `world`'s Cue, talking to stand-in `m`. */
function steps(world, agent, m, cwd, held) {
  const a = AGENTS[agent];
  const ui = world.ui;
  /** Talking to the session of `agent` working in folder `dir`. */
  const on = (dir) => {
    const dirs = [dir, fs.realpathSync(dir)];
    const session = () => ui.runDirect((agent, dirs) => (state.sessions || []).find((s) => s.harness === agent && dirs.includes(s.cwd) && !JSON.stringify((state.desk?.projects || []).map((p) => p.lead || null)).includes(s.session_id)) || null, agent, dirs);
    const sid = async () => (await session())?.session_id;
    const send = async (text) => ui.runDirect((sid, text) => invoke("send_to_session", { sessionId: sid, text, images: [], now: false, pressedMs: Date.now() }), await sid(), text);
    const pending = async () => { const s = await sid(); return (await world.list()).items.filter((i) => i.session_id === s && i.kind !== "waiting"); };
    const card = (what, match) => waitFor(async () => (await pending()).find((i) => match(i)), what, { timeout: 60_000 });
    // At rest: not working, not compacting, nothing asked.
    const idle = (what) => waitFor(async () => { const s = await session(); return s && s.state !== "working" && !s.compacting_ms && !(await pending()).length; }, what, { timeout: 60_000 });
    return { session, sid, send, pending, card, idle };
  };
  const { session, sid, send, pending, card, idle } = on(cwd);
  const told = (test) => m.seen.some((r) => typeof r.last === "string" && test(r.last));
  const click = async (act, id) => ui.click(`[data-act=${act}][data-id="${id}"]`, 20_000);
  const git = (...args) => execFileSync("git", args, { cwd: held.dir, encoding: "utf8" }).trim();
  const remoteAt = () => execFileSync("git", ["--git-dir", held.remote, "rev-parse", "main"], { encoding: "utf8" }).trim();

  /** Ask me before, for real: the session working in the Desk's project runs `cmd`; Cue holds it on a one-way card
   *  (`done()` still false); No leaves it not run; asked again, Yes lets it run (`done()` true). */
  const answered = new Set();
  const heldStep = async (cmd, done, what) => {
    const h = on(held.dir);
    await h.idle("the Desk's session at rest");
    for (const answer of ["deny", "allow"]) {
      await h.send(`RUN: ${cmd}`);
      // A card not answered yet, as the window shows it (Cue's list can still name the one just answered).
      const it = await h.card(`the held card for ${what}`, (i) => !answered.has(i.id) && JSON.stringify(i).includes(cmd));
      answered.add(it.id);
      const shown = await ui.waitUntil((id) => (state.items || []).find((i) => i.id === id) || null, `the held card in the window`, 20_000, it.id);
      assert.equal(shown?.one_way, true, `a one-way card (Ask me before), not an ordinary ask: ${JSON.stringify(shown).slice(0, 400)}`);
      assert.equal(done(), false, `${what}: held until your answer`);
      await click(answer, it.id);
      if (answer === "deny") {
        await h.idle(`the turn's end after No`);
        assert.equal(done(), false, `${what}: No leaves it not run`);
      } else {
        await waitFor(done, `${what} run after Yes`, { timeout: 30_000 });
        await h.idle(`the turn's end after Yes`);
      }
    }
  };

  return {
    async send() {
      await ui.runDirect((agent, cwd) => invoke("new_session", { agent, cwd, message: `hello ${agent}`, name: `${agent} live`, perm: "ask", hosted: true }), agent, cwd);
      await ui.waitText(`echo: hello ${agent}`, 90_000);
      assert.ok(await sid(), "the session is in the window's state");
      if (agent === "codex") {
        // The message reaches Codex's model exactly as typed, Cue's How you write note as a part of its own after it.
        const first = m.seen.find((r) => typeof r.last === "string" && r.last.includes(`hello ${agent}`));
        assert.equal(first?.last, `hello ${agent}`, "the message as typed, nothing joined to it");
        assert.ok(first.note, "Cue's How you write note came with it, apart");
      }
      await idle("the first turn's end");
    },
    async ask() {
      const file = path.join(cwd, `made-by-${agent}`);
      await send(`RUN: touch made-by-${agent}`);
      const it = await card("the permission card", (i) => JSON.stringify(i).includes(`made-by-${agent}`));
      assert.ok(!fs.existsSync(file), "nothing ran before Allow");
      await click("allow", it.id);
      await waitFor(() => fs.existsSync(file), "the file the command made", { timeout: 30_000 });
      await waitFor(() => told((t) => t.startsWith("tool:")), "the command's output back at the model", { timeout: 30_000 });
      await idle("the turn's end after Allow");
    },
    async deny() {
      const file = path.join(cwd, `denied-by-${agent}`);
      const before = m.seen.length;
      await send(`RUN: touch denied-by-${agent}`);
      const it = await card("the permission card", (i) => JSON.stringify(i).includes(`denied-by-${agent}`));
      await click("deny", it.id);
      await idle("the turn's end after Deny");
      assert.ok(m.seen.length > before, "the model was asked");
      assert.ok(!fs.existsSync(file), "Deny held the command: it never ran");
    },
    async ["reply-lines"]() {
      // The message only asks for them: the lines are the reply's own (standin-models.js replyLines).
      const title = `${agent} live check`;
      await send(`LINES FOR ${agent}`);
      await waitFor(() => told((t) => t.includes(`LINES FOR ${agent}`)), "the ask at the model", { timeout: 60_000 });
      const decided = (s) => (s?.crew_log || []).some((d) => d.kind === "decided" && d.what === "kept it small" && d.why === `a ${agent} check`);
      await waitFor(async () => decided(await session()), "the DECIDED: line as the session's judgment call in Cue's state", { timeout: 60_000 });
      await waitFor(async () => (await ui.runDirect(() => invoke("inbox_list"))).some((x) => x.title === title && x.body === "it works"), "the INBOX: line in Cue's Inbox", { timeout: 30_000 });
      await idle("the turn's end");
    },
    async question() {
      await send("ASK");
      // The card, or the stand-in's word that the agent offered it no question tool (then at once, not at the timeout).
      const got = await waitFor(async () => (await pending()).find((i) => i.kind === "question") || m.seen.find((r) => r.noQuestionTool), "the question card", { timeout: 60_000 });
      if (got.noQuestionTool) throw new Error(`the model wasn't offered a question tool (${got.noQuestionTool})`);
      const it = got;
      assert.match(JSON.stringify(it), /Which color\?/);
      await ui.runDirect((id, q) => invoke("respond", { id, decision: { behavior: "allow", answers: { [q]: "Blue" } } }), it.id, QUESTION.question);
      await waitFor(() => told((t) => t.startsWith("tool:") && t.includes("Blue")), "the answer back at the model", { timeout: 30_000 });
      await idle("the turn's end after the answer");
    },
    async rename() {
      const name = `${agent} renamed live`;
      const said = await ui.runDirect((sid, name) => invoke("rename_session", { sessionId: sid, name }).catch((e) => `error: ${e}`), await sid(), name);
      assert.ok(!String(said).startsWith("error"), `Cue's rename: ${said}`);
      await waitFor(() => a.named(world, name), `${agent}'s own name for it`, { timeout: 30_000 });
      await idle("at rest after the rename");
      assert.ok(!told((t) => t.trim().startsWith("/rename")), "the rename never reached the model as text");
    },
    async compact() {
      const s = await sid();
      // Watched from before Compact is asked: Cue's answer can come only once the compaction is under way or done.
      let seen = false, watching = true;
      const watch = (async () => { while (watching) { if ((await session())?.compacting_ms) seen = true; await new Promise((r) => setTimeout(r, 20)); } })();
      const said = await ui.runDirect((sid) => invoke("session_command", { sessionId: sid, action: "compact" }).catch((e) => `error: ${e}`), s);
      try {
        assert.ok(!String(said).startsWith("error"), `Cue's Compact: ${said}`);
        await waitFor(async () => { const x = await session(); return a.compacted(world) && seen && !x?.compacting_ms; }, "the agent's own compaction, the Compacting line shown and then ended", { timeout: 90_000 });
      } finally {
        watching = false;
        await watch;
      }
      await idle("at rest after the compaction");
      assert.ok(!m.seen.some((r) => typeof r.last === "string" && r.last.trim() === "/compact"), "\"/compact\" never reached the model as text");
    },
    async ["mcp-switch"]() {
      // Asked as the MCP panel asks (ui/chat/mcp_live.js): mcp_live for the list, mcp_act for the switch. A switch
      // restarts the session, longer than the window's script may take: started there, its answer waited on here.
      let n = 0;
      const slow = async (cmd, args, what, timeout = 90_000) => {
        const key = `__mcpSwitch${++n}`;
        await ui.runDirect((key, cmd, args) => { window[key] = null; invoke(cmd, args).then((v) => { window[key] = { ok: true, v }; }, (e) => { window[key] = { ok: false, e: String(e) }; }); return true; }, key, cmd, args);
        const r = await ui.waitUntil((key) => window[key], what, timeout, key);
        if (!r.ok) throw new Error(`${what}: ${r.e}`);
        return r.v;
      };
      const server = async (id) => (await slow("mcp_live", { sessionId: id }, "Cue's MCP list")).servers.find((x) => x.name === MCP.name) || null;
      const listed = (id, status, what) => waitFor(async () => { const x = await server(id); return x?.status === status && x; }, what, { timeout: 60_000 });
      // The tools the model is offered on the next message (the stand-in keeps each request): the server's or not.
      const offered = async (id, text) => {
        const before = m.seen.length;
        await ui.runDirect((sid, text) => invoke("send_to_session", { sessionId: sid, text, images: [], now: false, pressedMs: Date.now() }), id, text);
        const r = await waitFor(() => m.seen.slice(before).find((x) => x.last === text), `"${text}" at the model`, { timeout: 60_000 });
        return JSON.stringify(r.body.tools || []).includes(MCP.name);
      };
      const switchFile = (id) => path.join(world.cueHome, "codex-mcp", `${id}.json`);
      const conf = path.join(world.home, ".codex/config.toml");
      const said = [];
      const same = (what) => waitFor(async () => (await sid()) === s, `${what}: the same conversation`, { timeout: 30_000 });

      const s = await sid();
      const first = await listed(s, "connected", `${MCP.name} connected in the first conversation`);
      said.push(`at first: ${first.status}, tools ${first.tools.join(",")}`);
      assert.deepEqual(first.tools, ["add", "echo", "fail"], "its tools, both pages of them");

      const off = await slow("mcp_act", { sessionId: s, server: MCP.name, action: "off" }, "Cue's switch, off");
      said.push(`off answered: ${off.status}`);
      await same("after the restart for off");
      const gone = await listed(s, "disabled", `${MCP.name} off in the list (not dropped from it)`).catch(async (e) => { throw new Error(`${e.message}; the list: ${JSON.stringify(await slow("mcp_live", { sessionId: s }, "Cue's MCP list").catch((x) => String(x)))}`); });
      said.push(`listed after off: ${gone.status}`);
      assert.equal(off.status, "disabled", "the switch answered with it off");
      assert.deepEqual(JSON.parse(fs.readFileSync(switchFile(s), "utf8")), { [MCP.name]: false }, "the switch kept in Cue's folder");
      await idle("at rest after the switch off");
      assert.equal(await offered(s, "MCP OFF"), false, "the model isn't offered the server's tools once it's off");
      await idle("the turn's end with it off");
      // The panel's Reconnect (Codex's config/mcpServer/reload) keeps this conversation's switch: still off after it.
      const re = await slow("mcp_act", { sessionId: s, server: MCP.name, action: "reconnect" }, "Cue's Reconnect");
      said.push(`reconnect while off answered: ${re.status}`);
      const still = await server(s);
      said.push(`listed after reconnect: ${still?.status ?? "not listed"}`);
      assert.equal(re.status, "disabled", "Reconnect answered with it still off");
      assert.equal(still?.status, "disabled", "still off after Reconnect");
      await idle("at rest after Reconnect");
      assert.equal(await offered(s, "MCP OFF AFTER RECONNECT"), false, "the model isn't offered the server's tools after Reconnect either");
      await idle("the turn's end after Reconnect");

      // A second conversation, started while the first has it off: it has the server.
      const dir2 = fs.mkdtempSync(path.join(world.root, "proj-mcp-"));
      await ui.runDirect((agent, cwd) => invoke("new_session", { agent, cwd, message: `hello other ${agent}`, name: `${agent} other`, perm: "ask", hosted: true }), agent, dir2);
      await ui.waitText(`echo: hello other ${agent}`, 90_000);
      const other = on(dir2);
      const s2 = await waitFor(other.sid, "the second conversation in the window's state", { timeout: 30_000 });
      assert.notEqual(s2, s, "a conversation of its own");
      const second = await listed(s2, "connected", `${MCP.name} connected in the second conversation`);
      said.push(`second conversation, while the first has it off: ${second.status}`);
      assert.ok(!fs.existsSync(switchFile(s2)), "no switch of its own");
      await other.idle("the second conversation at rest");

      const back = await slow("mcp_act", { sessionId: s, server: MCP.name, action: "on" }, "Cue's switch, on");
      said.push(`on answered: ${back.status}`);
      await same("after the restart for on");
      const again = await listed(s, "connected", `${MCP.name} connected again in the first conversation`);
      said.push(`listed after on: ${again.status}, tools ${again.tools.join(",")}`);
      assert.deepEqual(JSON.parse(fs.readFileSync(switchFile(s), "utf8")), { [MCP.name]: true }, "the switch kept on");
      await idle("at rest after the switch on");
      assert.equal(await offered(s, "MCP ON"), true, "the model is offered the server's tools again");
      await idle("the turn's end with it on");

      // Against what setup() wrote, not a copy taken now: a write before this step counts too.
      assert.ok(world.codexConfigWritten, "setup kept what it wrote");
      assert.ok(fs.readFileSync(conf).equals(Buffer.from(world.codexConfigWritten)), `Codex's config.toml untouched:\n${fs.readFileSync(conf, "utf8")}`);
      const s2now = await server(s2);
      assert.equal(s2now?.status, "connected", "the second conversation still has it");
      console.error(`  codex mcp-switch: ${said.join("; ")}`);
      return said.join("; ");
    },
    async ["held-delete"]() {
      // Connected as Settings → Connect does it, in the world's home: Claude Code's and Codex's guard is Cue's hook
      // (a hosted Codex opens with it trusted, codex_hooks.rs); a hosted Pi's is Cue's extension, loaded with -e.
      if (agent !== "pi") await ui.runDirect((harness) => invoke("connect_agent", { harness }), agent);
      // A Desk on the throwaway project, asking first before a push and a delete. Its lead is Claude Code: for Pi and
      // Codex the stand-in that only waits; for Claude the real one, on its stand-in model (a waiting Pi as lead
      // never got its Desk a lead: Start Desk waits on Pi's answer).
      const lead = "claude";
      // Not waited on in the window's script (its 5 s limit): a lead that only waits answers nothing, and Start Desk
      // waits a while on it, as it would on a slow agent; the Desk shows meanwhile.
      await ui.runDirect((folder, agent) => { invoke("desk_start", { folder, name: "held check", agent, trust: true }).catch((e) => { window.__deskStartError = String(e); }); return true; }, held.dir, lead);
      const project = await ui.waitUntil(() => { if (window.__deskStartError) throw new Error(`Start Desk: ${window.__deskStartError}`); const d = (state.desk?.projects || []).find((x) => x.name === "held check"); return d?.lead && d.workspace_project; }, "the Desk with its lead", 60_000);
      const kinds = await ui.runDirect((project) => invoke("ask_before_set", { project, kinds: ["main", "push", "data"] }), project);
      assert.deepEqual([...kinds].sort(), ["data", "main", "push"], "Ask me before saved");
      // The agent at work in that project, set to run commands without asking: only Ask me before holds them.
      await ui.runDirect((agent, cwd) => invoke("new_session", { agent, cwd, message: `hello held ${agent}`, name: `${agent} held`, perm: "skip", hosted: true, trust: true }), agent, held.dir);
      await ui.waitText(`echo: hello held ${agent}`, 90_000);
      const doomed = path.join(held.dir, "doomed.txt");
      // Codex refuses `rm -f` itself when it runs without asking ("rm -f style commands are not permitted", Codex
      // 0.178, seen here after Cue's yes): its delete is a plain `rm`, which Cue holds just the same (desk/one_way.rs).
      await heldStep(agent === "codex" ? "rm doomed.txt" : "rm -rf doomed.txt", () => !fs.existsSync(doomed), "the delete");
    },
    async ["held-push"]() {
      const head = git("rev-parse", "HEAD");
      assert.notEqual(remoteAt(), head, "the remote is behind before the push");
      await heldStep(`git push ${held.remote} main`, () => remoteAt() === head, "the push");
    },
  };
}

/** A throwaway project in the world's folder (never this repository): a git repository with a file to delete, and a
 *  bare repository beside it as its remote, one commit behind. */
function heldProject(world) {
  const dir = path.join(world.root, "heldproj");
  const remote = path.join(world.root, "remote.git");
  fs.mkdirSync(dir);
  const env = { ...process.env, HOME: world.home, GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@t", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@t" };
  const git = (...a) => execFileSync("git", a, { cwd: dir, stdio: "ignore", env });
  execFileSync("git", ["init", "-q", "--bare", "-b", "main", remote], { stdio: "ignore", env });
  git("init", "-q", "-b", "main");
  fs.writeFileSync(path.join(dir, "README.md"), "held\n");
  fs.writeFileSync(path.join(dir, "doomed.txt"), "delete me\n");
  git("add", ".");
  git("commit", "-qm", "first");
  git("push", "-q", remote, "main");
  fs.writeFileSync(path.join(dir, "README.md"), "held, more\n");
  git("commit", "-qam", "second");
  return { dir, remote };
}

// CUE_LIVE_ONLY=claude,pi: only those (a quicker look while fixing one; the parity run runs all three).
const ONLY = (process.env.CUE_LIVE_ONLY || "").split(",").filter(Boolean);
for (const agent of Object.keys(AGENTS).filter((a) => !ONLY.length || ONLY.includes(a))) {
  const bin = find(agent);
  if (!bin) {
    test(`the real ${agent}: not here`, () => {
      results.versions[agent] = "not here";
      for (const s of stepsOf(agent)) record(agent, s, false, `no ${agent} here`);
    });
    continue;
  }
  // Until a step says otherwise: so a private Cue that never starts (journey.js launches it before the steps) or a
  // run cut off still leaves each step with a reason.
  results.versions[agent] = version(bin);
  for (const s of stepsOf(agent)) record(agent, s, false, "not run: the journey ended before this step (its private Cue didn't start, or the run was cut off)");
  journey(`the real ${agent}, hosted in Cue: ${STEPS.join(", ")}`, async (world) => {
    let m = null;
    try {
      let cwd, held;
      try {
        m = await AGENTS[agent].model();
        const extra = AGENTS[agent].setup(world, m.port);
        // Cue finds the agent on its PATH: a folder with only it, first, and the other two agents' names as stand-ins
        // that only wait (a Desk's lead, a title Cue asks for): no other real agent ever runs, on no account of yours.
        const dir = path.join(world.root, "agentbin");
        fs.mkdirSync(dir, { recursive: true });
        fs.symlinkSync(bin, path.join(dir, agent));
        for (const other of Object.keys(AGENTS).filter((x) => x !== agent)) fs.writeFileSync(path.join(dir, other), "#!/bin/sh\nexec sleep 600\n", { mode: 0o755 });
        cwd = fs.mkdtempSync(path.join(world.root, "proj-"));
        held = heldProject(world);
        await world.quit();
        if (AGENTS[agent].cueConfig) {
          const file = path.join(world.cueHome, "config.json");
          let c = {};
          try { c = JSON.parse(fs.readFileSync(file, "utf8")); } catch {}
          fs.writeFileSync(file, JSON.stringify({ ...c, ...AGENTS[agent].cueConfig }, null, 1));
        }
        const env = world.env.bind(world);
        world.env = (more = {}) => ({ ...env(more), ...extra, PATH: `${dir}:${process.env.PATH}` });
        await world.launch();
      } catch (e) {
        for (const s of stepsOf(agent)) record(agent, s, false, `setup failed: ${String(e.message).split("\n")[0].slice(0, 250)}`, e.message);
        throw e;
      }
      const run = steps(world, agent, m, cwd, held);
      let first = null;
      for (const s of stepsOf(agent)) {
        if (first) { record(agent, s, false, `not run: ${first} failed first`); continue; }
        try {
          // A step may say what the agent did (kept in the results, as a failure's detail is).
          const said = await run[s]();
          record(agent, s, true, undefined, typeof said === "string" ? said : undefined);
        } catch (e) {
          record(agent, s, false, String(e.message).split("\n")[0].slice(0, 300), e.message);
          // What the model was last asked: in the run's own output (and model-seen.json in the kept folder), not the report.
          console.error(`  ${agent} ${s} failed: ${e.stack || e}\n  the model was last asked:\n${m.seen.slice(-6).map((r) => `    ${r.path} [${r.auth}] ${JSON.stringify(r.last ?? "").slice(0, 160)}`).join("\n")}`);
          if (s === "send") first = s;
        }
      }
      fs.writeFileSync(path.join(world.root, "model-seen.json"), JSON.stringify(m.seen, null, 1));
      const bad = results.steps.filter((x) => x.agent === agent && !x.ok);
      assert.deepEqual(bad.map((x) => `${x.step}: ${x.why}`), [], `${agent}'s steps that failed`);
    } finally {
      m?.close();
    }
  }, { timeout: 900_000 });
}
