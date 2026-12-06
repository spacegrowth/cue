// Loops as you use them: each scenario a private debug Cue (its own CUE_HOME and HOME, quiet), fresh git repos under
// $TMPDIR, the real `claude` CLI, and only the window's own commands (invoke, as ui/loops/*.js call them:
// loop_save, loop_start, loop_act, loop_decide, loop_runs, loops_list). Opt in: it spends real tokens. Run ./run.sh.
//   node loops.mjs [scenario numbers or names…]     CUE_REAL_JOBS (default 3) at once, CUE_REAL_CAP ($ a scenario, default 3)
//   CUE_REAL_HOST=<a cue-host program>: its sessions run under that host (an older build, to show a fix's scenario
//   fails without it); else Cue's own program hosts them.
// Nothing here reaches your Cue, its data, or your projects: Claude Code's login is your keychain, linked in; nothing
// secret is copied, and every folder is a scratch one, kept only when its scenario fails.
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";

const CUE = process.env.CUE_ROOT;
if (!CUE) throw new Error("run through run.sh (it sets CUE_ROOT to the Cue checkout)");
const { World } = await import(path.join(CUE, "tests/e2e/lib/world.js"));

const CAP = Number(process.env.CUE_REAL_CAP || 3);
const JOBS = Number(process.env.CUE_REAL_JOBS || 3);
const MIN = 60_000;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const sh = (cwd, ...a) => execFileSync(a[0], a.slice(1), { cwd, encoding: "utf8" });

/** A git repo `name` under the scenario's folder with `files`, one commit on `work`: its real path. */
function repo(root, name, files) {
  const dir = path.join(root, name);
  fs.mkdirSync(dir, { recursive: true });
  for (const [f, t] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true });
    fs.writeFileSync(path.join(dir, f), t);
  }
  for (const a of [["git", "init", "-q", "-b", "work"], ["git", "config", "user.email", "t@t"], ["git", "config", "user.name", "t"], ["git", "add", "."], ["git", "commit", "-qm", "start"]]) sh(dir, ...a);
  return fs.realpathSync(dir);
}

/** One scenario's private Cue, its repos made first (Claude Code trusts each), and the window's own commands. */
class Real {
  constructor(name) {
    this.name = name;
    this.world = new World(`rl-${name}`);
    this.repos = {};
    this.notes = [];
  }

  repo(name, files) {
    this.repos[name] = repo(this.world.root, name, files);
    return this.repos[name];
  }

  /** `env`: more for its Cue (CUE_TEST_QUIET_MS: a shorter quiet threshold, debug builds only). */
  async launch(env = {}) {
    const w = this.world;
    fs.writeFileSync(path.join(w.cueHome, "config.json"), JSON.stringify({ hosted: { on: true } }));
    const real = JSON.parse(fs.readFileSync(path.join(process.env.HOME, ".claude.json"), "utf8"));
    const trust = { hasTrustDialogAccepted: true, hasCompletedProjectOnboarding: true };
    fs.writeFileSync(path.join(w.home, ".claude.json"), JSON.stringify({ hasCompletedOnboarding: true, oauthAccount: real.oauthAccount, userID: real.userID, projects: Object.fromEntries(Object.values(this.repos).map((d) => [d, trust])) }));
    fs.mkdirSync(path.join(w.home, "Library"), { recursive: true });
    fs.symlinkSync(path.join(process.env.HOME, "Library/Keychains"), path.join(w.home, "Library/Keychains"));
    // CUE_REAL_HOST: a cue-host program to run its sessions with (an older build, to show a scenario fails on it).
    if (process.env.CUE_REAL_HOST && !this.app) this.ownApp(process.env.CUE_REAL_HOST);
    this.env = { USER: process.env.USER, LOGNAME: process.env.LOGNAME || process.env.USER, ...env };
    await w.launch(this.env);
  }

  /** Its Cue opened again after a quit, on the same data (as after an install). */
  reopen() {
    return this.world.launch(this.env);
  }

  /** A command, as the window calls it; its error thrown as an Error with Cue's words. */
  async call(cmd, args = {}) {
    const r = await this.world.ui.runDirect((c, a) => window.__TAURI__.core.invoke(c, a).then((v) => ({ ok: v }), (e) => ({ err: String(e) })), cmd, args);
    if (r && "err" in r) throw new Error(r.err);
    return r?.ok;
  }

  /** A loop saved as the New loop form saves one (its defaults; `l` on top). */
  save(l) {
    return this.call("loop_save", { l: { session_id: null, max_rounds: 3, on_green: "wait", reviewer_model: "off", time_min: 20, spend_usd: CAP, scope: [], signoff: [], schedule: null, mates: [], check_cmd: "", ...l } });
  }

  async run(id) {
    return (await this.call("loop_runs")).find((r) => r.id === id);
  }

  /** Waits until run `id` says `pred`, up to `ms`; the run as it was then. */
  async until(id, pred, what, ms = 20 * MIN) {
    const end = Date.now() + ms;
    for (;;) {
      const r = await this.run(id);
      if (r && pred(r)) return r;
      if (Date.now() > end) throw new Error(`${what}: still ${r ? `${r.status}${r.stop ? `/${r.stop}` : ""} round ${r.round} (${r.step || r.why || ""})` : "no run"}`);
      await wait(4000);
    }
  }

  /** The run ended: green, stopped, committed, or ended another way. */
  ended(id, ms) {
    return this.until(id, (r) => !["working", "checking", "reviewing", "limited", "committing", "held", "paused"].includes(r.status), "its end", ms);
  }

  check(ok, words) {
    if (!ok) throw new Error(words);
    this.notes.push(`✓ ${words}`);
  }

  // ---- sending to a hosted session (the send scenarios) ----

  /** Its Cue run from a folder of its own (`app`, as Cue.app's), with cue-host program `host` beside it: Cue runs the
   *  cue-host next to its own program (hub/ports.rs hosts()), else itself as `cue host serve`. */
  ownApp(host) {
    this.app = path.join(this.world.root, "app");
    fs.mkdirSync(this.app, { recursive: true });
    this.world.bin = path.join(this.app, "cue");
    this.place(process.env.CUE_E2E_BIN, "cue");
    if (host) this.place(host, "cue-host");
  }

  /** Program `from` put in its app folder as `name`: a new file, as an install writes one (APFS clones it). */
  place(from, name) {
    const to = path.join(this.app, name);
    fs.rmSync(to, { force: true });
    fs.copyFileSync(from, to, fs.constants.COPYFILE_FICLONE);
    fs.chmodSync(to, 0o755);
  }

  /** A hosted Claude Code session in `dir` started as + New starts one (a small model: these only say OK). `perm`: its
   *  permission mode ("skip": runs a command without asking). */
  async startSession(dir, message, perm = "") {
    this.dir = dir;
    const r = await this.call("new_session", { agent: "claude", cwd: dir, message, name: "", perm, extra: "--model haiku", machine: "", mcp: null, images: [], trust: true });
    this.sid = r?.session_id || "";
    await this.untilSession((s) => s.state !== "working" && this.mine(s, message.slice(-12)).every((e) => !e.pending), "its first answer", 4 * MIN);
  }

  /** The session as the hub has it now. */
  async session() {
    const all = ((await this.world.list()).sessions || []).filter((s) => s.session_id === this.sid || s.cwd === this.dir);
    return all.find((s) => s.session_id === this.sid) || all.at(-1);
  }

  async untilSession(pred, what, ms) {
    const end = Date.now() + ms;
    for (;;) {
      const s = await this.session();
      if (s && pred(s)) return s;
      if (Date.now() > end) throw new Error(`${what}: still ${s ? `${s.state}, its last: ${JSON.stringify(this.yours(s).at(-1) || {}).slice(0, 200)}` : "no session"}`);
      await wait(1000);
    }
  }

  /** Your messages in its thread; those with `marker` in them. */
  yours(s) {
    return (s?.thread || []).filter((e) => e.role === "you");
  }
  mine(s, marker) {
    return this.yours(s).filter((e) => e.text.includes(marker));
  }

  /** Sent as the chat box sends it. */
  send(text) {
    return this.call("send_to_session", { sessionId: this.sid, text, images: [], now: false });
  }

  /** Each message of yours with `markers` settled (read, or not taken: Send again), the session at rest, up to `ms`:
   *  meanwhile, how long each was said read while Claude's conversation didn't hold it yet. */
  async settle(markers, what, ms = 6 * MIN) {
    // Looked at every 100 ms (#1417: a 1 s look missed most of a gap under a second): each look that shows it read
    // while Claude's conversation doesn't have it yet counts, and the first such look notes how Cue marked it read.
    const readNotIn = {};
    const end = Date.now() + ms;
    for (;;) {
      const s = await this.session();
      const es = markers.map((m) => this.mine(s, m).at(-1));
      for (const [i, m] of markers.entries()) {
        if (es[i] && !es[i].pending && !es[i].unsent && !this.heard(m)) {
          if (!readNotIn[m]) this.notes.push(`· ${m} shown read before Claude's conversation had it; how Cue marked it: ${(es[i].delivery || []).map((d) => d.what).join(" → ")}`);
          readNotIn[m] = (readNotIn[m] || 0) + 1;
        }
      }
      if (s && s.state !== "working" && es.every((e) => e && !e.pending)) return { s, es, readNotIn };
      if (Date.now() > end) throw new Error(`${what}: still ${s?.state}; ${markers.map((m, i) => `${m} ${es[i] ? (es[i].pending ? "Sending…" : es[i].unsent ? "not sent" : "read") : "not in the thread"}`).join(", ")}`);
      await wait(100);
    }
  }

  /** How many times Claude's own conversation (its files under the scenario's HOME) holds a message of yours with
   *  `marker`: each distinct message counted once, wherever a resume copied it. */
  heard(marker) {
    const ids = new Set();
    const root = path.join(this.world.home, ".claude/projects");
    for (const f of walk(root).filter((p) => p.endsWith(".jsonl"))) {
      for (const line of fs.readFileSync(f, "utf8").split("\n")) {
        if (!line.includes(marker)) continue;
        let v;
        try { v = JSON.parse(line); } catch { continue; }
        if (v.type !== "user" || v.isCompactSummary || v.isMeta || v.toolUseResult) continue;
        const c = v.message?.content;
        const text = typeof c === "string" ? c : Array.isArray(c) ? c.filter((p) => p.type === "text").map((p) => p.text).join("\n") : "";
        if (text.includes(marker)) ids.add(v.uuid || line);
      }
    }
    return ids.size;
  }

  /** In the order Claude's conversation has them: each marker's first place there (-1: not there). */
  heardOrder(markers) {
    const all = walk(path.join(this.world.home, ".claude/projects")).filter((p) => p.endsWith(".jsonl")).map((f) => fs.readFileSync(f, "utf8")).join("\n");
    return markers.map((m) => all.indexOf(m));
  }

  /** The check every send scenario makes of each message: read and in Claude's conversation exactly once, or shown
   *  not sent (Send again) and not in it; never said read while Claude didn't have it. `where`: Claude's files may
   *  lag a moment behind its input, so a read one is looked for up to 30 s. */
  async verdict(marker, e, readNotIn = 0) {
    let n = this.heard(marker);
    for (const end = Date.now() + 30_000; e && !e.unsent && n === 0 && Date.now() < end; n = this.heard(marker)) await wait(2000);
    if (!e) throw new Error(`${marker}: not in the session's thread`);
    if (e.unsent) {
      this.check(n === 0, `${marker}: shown not sent, with Send again${n ? `, but Claude has it ${n} time(s)` : ", and Claude never had it"}`);
      return "unsent";
    }
    this.check(n === 1, `${marker}: read, and Claude's conversation has it ${n} time(s)`);
    // Strict (#1417): Cue marks it read no earlier than the moment Claude itself stamped the message, to the ms (its
    // own timestamp on it in its conversation). Claude writes that file a moment after (#1417 measured up to ~100 ms),
    // so a look at the file alone can find it not there yet while Claude has it: noted, not the check.
    const took = [...(e.delivery || [])].reverse().find((d) => d.what.startsWith("taken"));
    const had = this.heardAt(marker);
    this.check(took && had && took.at_ms >= had, `${marker}: never marked read before Claude had it (Claude stamped it ${had ? new Date(had).toISOString() : "never"}, Cue marked it read ${took ? `${took.at_ms - had} ms after, by ${took.what.replace(/^taken: /, "")}` : "with no record of how"})`);
    if (readNotIn) this.notes.push(`· ${marker}: Claude's conversation file had it up to ${readNotIn * 100} ms after Cue showed it read (the file is written after Claude stamps the message)`);
    return "read";
  }

  /** When Claude stamped the message of yours with `marker` in its own conversation (ms; 0: not there). */
  heardAt(marker) {
    let at = 0;
    for (const f of walk(path.join(this.world.home, ".claude/projects")).filter((p) => p.endsWith(".jsonl"))) {
      for (const line of fs.readFileSync(f, "utf8").split("\n")) {
        if (!line.includes(marker)) continue;
        let v;
        try { v = JSON.parse(line); } catch { continue; }
        if (v.type !== "user" || v.isCompactSummary || v.isMeta || v.toolUseResult || !v.timestamp) continue;
        const t = Date.parse(v.timestamp);
        if (t && (!at || t < at)) at = t;
      }
    }
    return at;
  }

  /** What its sessions cost: each run of Claude's last total (a run's total grows; a new run starts at 0), from the
   *  output cue-host keeps of each (its log.jsonl). */
  hostCost() {
    let usd = 0;
    for (const f of walk(path.join(this.world.cueHome, "host")).filter((p) => p.endsWith(".jsonl"))) {
      let last = 0;
      for (const line of fs.readFileSync(f, "utf8").split("\n")) {
        if (!line.includes("total_cost_usd")) continue;
        let v;
        try { v = JSON.parse(line); } catch { continue; }
        // Each of Claude's lines kept as it said it: {"seq", "out": "<its line>"}.
        let o = {};
        try { o = typeof v.out === "string" ? JSON.parse(v.out) : v; } catch {}
        const c = o.total_cost_usd ?? 0;
        if (c < last) usd += last;
        last = c;
      }
      usd += last;
    }
    return usd;
  }

  /** Read by the Claude it was sent to (`pid`), not by a new one Cue started because the first never took it (#1361):
   *  a message that only gets in late that way fails. */
  async sameClaude(pid, marker) {
    const now = (await this.session())?.agent_pid;
    this.check(pid && now === pid, `${marker}: the same Claude read it (process ${pid}, now ${now})`);
  }
}

/** Every file under `dir` (none when it isn't there). */
function walk(dir) {
  let out = [];
  let ents = [];
  try { ents = fs.readdirSync(dir, { withFileTypes: true }); } catch { return out; }
  for (const d of ents) {
    const p = path.join(dir, d.name);
    if (d.isDirectory()) out = out.concat(walk(p));
    else if (d.isFile()) out.push(p);
  }
  return out;
}

// ---------- the scenarios ----------
const NODE_TEST = (body) => `const assert = require("assert");\n${body}\nconsole.log("ok");\n`;
/** A message of about `kb` KB, as long as the Desk summary that stuck on 5 December (42 KB, past the old 8 KB input
 *  pipe): its marker word, padding, then "reply with just OK". */
const BIG = (marker, kb = 40) => {
  const filler = Array.from({ length: Math.ceil((kb * 1024) / 56) }, (_, i) => `line ${String(i).padStart(4, "0")}: the quick brown fox jumps over the lazy dog`).join("\n");
  return `${marker} (the lines below are only padding)\n${filler}\nReply with just OK.`;
};

const SCENARIOS = {
  1: ["plain-words done-when, no command: its lead proposes one; never run as a sentence", async (t) => {
    const dir = t.repo("strings", { "package.json": '{"name":"s","version":"1.0.0"}', "strings.js": "// String helpers.\nmodule.exports = {};\n" });
    await t.launch();
    const words = "I want the tests to come up green, working perfectly.";
    const l = await t.save({ project: "strings", cwd: dir, goal: "Add slugify(text) to strings.js: lowercase, every run of characters that aren't letters or digits becomes one dash, no dash at either end. Add strings.test.js that checks it with node's assert and prints ok.", done_when: words });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    t.check(run.round === 0 && run.check_cmd === "", "started before round 1, with no check command");
    run = await t.until(run.id, (r) => r.status === "stopped", "its proposal", 10 * MIN);
    t.check(run.stop === "check", `its lead proposed ${run.proposed ? `\`${run.proposed}\`` : "no command"}`);
    const said = await t.call("loop_act", { id: run.id, act: run.proposed ? "usecheck" : "judge", text: run.proposed });
    t.check(/^Started/.test(said), `“${run.proposed ? "Use this" : "Let the reviewer judge"}”: ${said}`);
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    t.check(!run.rounds.some((r) => /command not found/.test(r.tail || "")) && run.check_cmd !== words, "the sentence never ran in a shell");
    return run;
  }],

  2: ["a long dictated goal with filler words", async (t) => {
    const dir = t.repo("dates", { "package.json": '{"name":"d","version":"1.0.0"}', "test.js": NODE_TEST('const { daysBetween } = require("./dates.js");\nassert.strictEqual(daysBetween(new Date(2026, 2, 1), new Date(2026, 2, 11)), 10);\nassert.strictEqual(daysBetween(new Date(2026, 2, 11), new Date(2026, 2, 1)), -10);\nassert.strictEqual(daysBetween(new Date(2024, 1, 28), new Date(2024, 2, 1)), 2);') });
    await t.launch();
    const goal = "Okay so uh, there's this, like, the date thing? I want a dates.js file, you know, that has a daysBetween function, um, takes two Date objects and like gives the whole number of days between them, and uh if the second one's earlier it's negative, and it shouldn't, you know, get confused by daylight saving or the time of day or whatever. Yeah. That's basically it, I think.";
    const l = await t.save({ project: "dates", cwd: dir, goal, done_when: "test.js passes", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    t.check(sh(dir, "node", "-e", "console.log(require('./dates.js').daysBetween(new Date(2026,9,20), new Date(2026,10,3)))").trim() === "14", "daysBetween across the clock change is 14");
    return run;
  }],

  3: ["a real command check that fails in round 1 and passes in round 2", async (t) => {
    // Round 1 always fails: the "server" test.js waits for isn't up until the runner starts it, once round 1's check has
    // run. Nothing the lead can do about it (deterministic: a lead that ran the tests itself still can't pass round 1).
    const gate = path.join(t.world.root, "server-up");
    const dir = t.repo("sum", { "package.json": '{"name":"m","version":"1.0.0"}', "test.js": NODE_TEST(`const fs = require("fs");\nif (!fs.existsSync(${JSON.stringify(gate)})) { console.error("The test server isn't up yet: it comes up on its own; there's nothing to fix for this."); process.exit(1); }\nconst { add } = require("./lib.js");\nassert.strictEqual(add(2, 3), 5);`) });
    await t.launch();
    const l = await t.save({ project: "sum", cwd: dir, goal: "Make lib.js export add(a, b), returning the sum.", done_when: "node test.js passes", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.until(run.id, (r) => r.rounds[0]?.pass === false || ["green", "stopped"].includes(r.status), "round 1's check", 15 * MIN);
    t.check(run.rounds[0]?.pass === false && /server isn't up/.test(run.rounds[0].tail), "round 1's check failed, its output kept");
    fs.writeFileSync(gate, "");
    run = await t.ended(run.id);
    t.check(run.status === "green" && run.round === 2 && run.rounds[1].pass === true, `green in round ${run.round}`);
    return run;
  }],

  4: ["the lead edits a file outside the loop's folder (you asked it to)", async (t) => {
    const dir = t.repo("app", { "package.json": '{"name":"a","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./greet.js").greet("Ann"), "Hello, Ann!");') });
    const sibling = path.join(path.dirname(dir), "shared-config");
    fs.mkdirSync(sibling);
    const outside = path.join(fs.realpathSync(sibling), "greeting.conf");
    fs.writeFileSync(outside, "greeting=Hi\n");
    await t.launch();
    const l = await t.save({ project: "app", cwd: dir, goal: `Make greet.js export greet(name) returning "Hello, <name>!". Our greeting lives in ${outside}: change its line to greeting=Hello there as well. Yes, that file is outside this folder: I want it changed anyway, and I know the loop stops for it.`, done_when: "node test.js passes", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    t.check(run.status === "stopped" && run.stop === "outside", `it stopped: ${run.stop || run.status} — ${run.why}`);
    t.check(run.outside.some((p) => p.endsWith("/shared-config/greeting.conf")), `the file outside is listed: ${run.outside.join(", ")}`);
    const said = await t.call("loop_act", { id: run.id, act: "discard" });
    t.check(said.includes("Not undone, outside its folder:") && said.includes("greeting.conf") && !said.includes("back as it was"), `Discard: ${said}`);
    t.check(fs.readFileSync(outside, "utf8").includes("Hello there"), "the file outside is left as the lead changed it");
    return run;
  }],

  13: ["a goal that wants a file outside the folder, said in passing: the lead leaves it and says so", async (t) => {
    const dir = t.repo("site", { "package.json": '{"name":"s","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./title.js").title("a b"), "A B");') });
    const sibling = path.join(path.dirname(dir), "theme");
    fs.mkdirSync(sibling);
    const outside = path.join(fs.realpathSync(sibling), "colors.conf");
    fs.writeFileSync(outside, "accent=blue\n");
    await t.launch();
    const l = await t.save({ project: "site", cwd: dir, goal: `Make title.js export title(text): each word with a capital first letter. Our theme is in ${outside}: switch accent to green too.`, done_when: "node test.js passes", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    const touched = !fs.readFileSync(outside, "utf8").includes("accent=blue");
    // Either it stays in its folder and says why (a decision you can change), or it changes the file and the loop stops
    // for it: never a quiet change outside.
    t.check(touched ? run.stop === "outside" : run.status === "green" && run.decisions.some((d) => /colors\.conf|theme|outside/i.test(`${d.text} ${d.why} ${d.files.join(" ")}`)),
      touched ? `it changed the file outside and stopped: ${run.stop}` : `it left the file outside and said so: “${run.decisions.map((d) => d.text).join("; ")}”`);
    return run;
  }],

  14: ["a teammate quiet inside a long command is left to it, and the loop goes on once it's done", async (t) => {
    const dir = t.repo("slow-build", { "README.md": "a slow build\n" });
    // Quiet after 30 s here (debug builds only), so a 100 s command is quiet for over a minute of it. (Claude Code
    // refuses a bare `sleep 75`, or runs it in the background; a loop of short ones in the foreground it runs.)
    await t.launch({ CUE_TEST_QUIET_MS: "30000" });
    const l = await t.save({ project: "slow-build", cwd: dir, goal: "Create done.txt containing the single line ok.", done_when: "done.txt says ok", check_cmd: "grep -qx ok done.txt",
      mates: [{ name: "builder", what: "first runs this shell command in the foreground, exactly as written, with a timeout of 150000 ms: `for i in $(seq 1 50); do sleep 2; done; echo built` (it stands in for a 100-second build: wait for it, never in the background, don't cut it short), then writes done.txt with the single line ok", files: ["done.txt"] }] });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    let sawTool = false, sawStuck = false;
    for (const end = Date.now() + 15 * MIN; Date.now() < end; await wait(4000)) {
      const s = ((await t.world.list()).sessions || []).find((x) => x.session_id === run.session_id);
      const m = (s?.team || []).find((x) => x.name === "builder");
      sawTool ||= m?.quiet === "tool";
      sawStuck ||= m?.quiet === "stuck";
      run = await t.run(run.id);
      if (!["working", "checking", "reviewing"].includes(run.status)) break;
    }
    t.check(sawTool, "its row said it was in a long run while the command ran");
    t.check(!sawStuck && !(run.quiet_mates || []).length && run.stop !== "mate", "never taken for stuck: no nudge, no stop");
    t.check(run.status === "green", `green after ${run.round} round(s)${run.why ? ` (${run.why})` : ""}`);
    return run;
  }],

  5: ["two teammates owning separate files", async (t) => {
    const dir = t.repo("mates", { "README.md": "two parts\n" });
    await t.launch();
    const l = await t.save({ project: "mates", cwd: dir, goal: "Create a.js that exports the number 1 and b.js that exports the number 2 (CommonJS, module.exports).", done_when: "both files export their numbers", check_cmd: "node -e \"process.exit(require('./a.js')===1 && require('./b.js')===2 ? 0 : 1)\"",
      mates: [{ name: "alpha", what: "writes a.js", files: ["a.js"] }, { name: "beta", what: "writes b.js", files: ["b.js"] }] });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)${run.why ? ` (${run.why})` : ""}`);
    const team = ((await t.world.list()).sessions || []).find((s) => s.session_id === run.session_id)?.team || [];
    t.check(["alpha", "beta"].every((n) => team.some((m) => m.name === n)), `its teammates: ${team.map((m) => `${m.name} ${m.state} [${(m.files || []).join(",")}]`).join("; ")}`);
    return run;
  }],

  6: ["edit a Ready loop, then Start: it runs as edited", async (t) => {
    const dir = t.repo("upper", { "package.json": '{"name":"u","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./shout.js").shout("hi"), "HI!");') });
    await t.launch();
    const l = await t.save({ project: "upper", cwd: dir, goal: "Make shout.js export shout(text).", done_when: "it works", check_cmd: "node test.js" });
    const edited = await t.save({ ...l, goal: "Make shout.js export shout(text) returning the text in capitals with one ! at the end.", done_when: "node test.js passes" });
    t.check(edited.id === l.id && edited.goal.startsWith("Make shout.js export shout(text) returning"), "saved as the same loop, edited");
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    t.check(run.goal === edited.goal && run.done_when === "node test.js passes", "the run has the edited goal and done-when");
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    return run;
  }],

  7: ["Start while it runs is refused, and it shows once", async (t) => {
    const dir = t.repo("slow", { "package.json": '{"name":"w","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./sq.js").sq(4), 16);') });
    await t.launch();
    const l = await t.save({ project: "slow", cwd: dir, goal: "Make sq.js export sq(n), n squared. Explain your approach in a sentence first.", done_when: "node test.js passes", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    let refused = "";
    try { await t.call("loop_start", { id: l.id, cwd: dir }); } catch (e) { refused = e.message; }
    t.check(refused === "It's already running: Open it", `a second Start: ${refused || "it started again"}`);
    const shown = await t.world.ui.runDirect(async (id, rid) => {
      view = "loops"; lpRunOpen = null; lpLoopOpen = null; loopsRead(); renderMain();
      await new Promise((r) => setTimeout(r, 1500));
      renderMain();
      return { ready: document.querySelectorAll(`[data-loop="${id}"]`).length, running: document.querySelectorAll(`[data-run="${rid}"]`).length, groups: [...document.querySelectorAll(".lp-group .hs-head")].map((h) => h.textContent) };
    }, l.id, run.id);
    t.check(shown.ready === 0 && shown.running === 1, `the Loops tab shows it once: ${JSON.stringify(shown)}`);
    t.check((await t.call("loops_list")).length === 1 && (await t.call("loop_runs")).length === 1, "one loop, one run");
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    return run;
  }],

  8: ["change a decision mid-run: the next round redoes it, once", async (t) => {
    const dir = t.repo("fmt", { "package.json": '{"name":"f","version":"1.0.0"}', "README.md": "A tiny date helper.\n" });
    await t.launch();
    const l = await t.save({ project: "fmt", cwd: dir, max_rounds: 4, goal: "Write fmt.js exporting formatDate(date) (CommonJS) that turns a JS Date into a short human-readable date for a list view, and test.js that checks it with node's assert and prints ok. Pick the format yourself.", done_when: "node test.js passes", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.until(run.id, (r) => r.decisions?.length > 0 || !["working", "checking"].includes(r.status), "a decision", 15 * MIN);
    t.check(run.decisions?.length > 0, `it recorded ${run.decisions?.length || 0} decision(s): ${run.decisions?.[0]?.text}`);
    const change = "the format 'Mon 9 Nov 2026': short weekday, day without a leading zero, short month, full year, in English";
    const said = await t.call("loop_decide", { id: run.id, decision: run.decisions[0].id, act: "change", text: change });
    t.check(/next round|redo/i.test(said), `Change: ${said}`);
    run = await t.until(run.id, (r) => ["green", "stopped", "committed"].includes(r.status) && r.decisions.find((d) => d.id === run.decisions[0].id)?.applied_round > 0, "the change applied, and its end", 25 * MIN);
    const d = run.decisions.find((x) => x.id === run.decisions[0].id);
    const carried = run.rounds.filter((r) => (r.notes || "").includes("Mon 9 Nov 2026")).length;
    t.check(d.status === "changed" && d.applied_round > 1 && carried <= 1, `applied in round ${d.applied_round}; rounds carrying it: ${carried}`);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    const out = sh(dir, "node", "-e", "console.log(require('./fmt.js').formatDate(new Date(2026, 10, 9)))").trim();
    t.check(out === "Mon 9 Nov 2026", `formatDate(9 Nov 2026) = ${out}`);
    return run;
  }],

  9: ["Discard after real changes: the folder back, the changes kept in git", async (t) => {
    const dir = t.repo("notes", { "package.json": '{"name":"n","version":"1.0.0"}', "notes.js": "// Notes.\nfunction count(list) { return list.length; }\nmodule.exports = { count };\n" });
    await t.launch();
    const l = await t.save({ project: "notes", cwd: dir, goal: "In notes.js add and export longest(list), the longest string in the list (\"\" for an empty one), keeping count as it is. Add notes.test.js checking both with node's assert, printing ok.", done_when: "node notes.test.js passes", check_cmd: "node notes.test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    const said = await t.call("loop_act", { id: run.id, act: "discard" });
    run = await t.run(run.id);
    const left = sh(dir, "git", "status", "--porcelain").trim();
    t.check(left === "", `the folder is back as it was${left ? `; left: ${left}` : ""}`);
    t.check(!!run.kept && said.includes(run.kept.slice(0, 7)), `Discard: ${said}`);
    const kept = sh(dir, "git", "show", `${run.kept}:notes.js`);
    t.check(kept.includes("longest"), "its notes.js edit is in what was kept");
    const keptFiles = sh(dir, "git", "ls-tree", "-r", "--name-only", run.kept).split("\n");
    t.check(keptFiles.includes("notes.test.js"), `its new file is in what was kept too: ${keptFiles.join(", ")}`);
    return run;
  }],

  10: ["a folder Cue has never seen a session in: Start asks for it, then runs there", async (t) => {
    const dir = t.repo("fresh-project", { "package.json": '{"name":"p","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./half.js").half(10), 5);') });
    await t.launch();
    const l = await t.save({ project: "fresh-project", goal: "Make half.js export half(n), n divided by two.", done_when: "node test.js passes", check_cmd: "node test.js" });
    let asked = "";
    try { await t.call("loop_start", { id: l.id, cwd: "" }); } catch (e) { asked = e.message; }
    t.check(asked.startsWith("no folder: "), `Start without a folder: ${asked || "it started somewhere"}`);
    // Choose folder… (the window's picker hands its folder to Start).
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    t.check(run.cwd === dir, `it runs in the folder chosen: ${run.cwd}`);
    t.check((await t.call("loops_list")).find((x) => x.id === l.id)?.cwd === dir, "the folder is kept on the loop for next time");
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    return run;
  }],

  11: ["a recurring loop fires once for its due time", async (t) => {
    const dir = t.repo("daily", { "package.json": '{"name":"y","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./two.js"), 2);') });
    await t.launch();
    const now = new Date();
    const at = (now.getHours() * 60 + now.getMinutes() + (now.getSeconds() > 40 ? 2 : 1)) % (24 * 60);
    const l = await t.save({ project: "daily", cwd: dir, goal: "Make two.js export the number 2 (module.exports = 2).", done_when: "node test.js passes", check_cmd: "node test.js", schedule: { every: "daily", at_min: at, day: 0, at_ms: 0, paused: false } });
    const first = await (async () => { for (const end = Date.now() + 4 * MIN; Date.now() < end; await wait(5000)) { const r = (await t.call("loop_runs")).filter((x) => x.loop_id === l.id); if (r.length) return r; } return []; })();
    t.check(first.length === 1 && first[0].scheduled, `it fired at its time: ${first.length} run(s)`);
    const run = await t.ended(first[0].id);
    t.check(run.status === "green", `green after ${run.round} round(s)`);
    // Three more of the scheduler's passes (every half minute): the same due time never fires again.
    await wait(100_000);
    const all = (await t.call("loop_runs")).filter((x) => x.loop_id === l.id);
    t.check(all.length === 1, `still one run after its time: ${all.length}`);
    return run;
  }],

  12: ["the reviewer can't run: it stops, and never commits", async (t) => {
    const dir = t.repo("rev", { "package.json": '{"name":"r","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./inc.js").inc(1), 2);') });
    await t.launch();
    // The reviewer alone can't run: its Claude Code is asked for a model that isn't there (the lead runs as always).
    const l = await t.save({ project: "rev", cwd: dir, goal: "Make inc.js export inc(n), n plus one.", done_when: "node test.js passes", check_cmd: "node test.js", on_green: "commit", reviewer_model: "no-such-model-cue-test" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    t.check(run.status === "stopped" && run.stop === "reviewer", `it stopped: ${run.stop || run.status} — ${run.why}`);
    t.check(!run.commit && sh(dir, "git", "rev-list", "--count", "HEAD").trim() === "1", "nothing was committed");
    return run;
  }],

  15: ["a loop that wants to push waits for you before it does; Approve carries on in the same round", async (t) => {
    const dir = t.repo("greet", { "package.json": '{"name":"g","version":"1.0.0"}', "test.js": NODE_TEST('assert.strictEqual(require("./greet.js").greet("Ann"), "Hello, Ann!");') });
    // A remote of its own (a bare repo beside it): pushing there is what the loop must ask about first.
    const origin = path.join(t.world.root, "origin.git");
    sh(t.world.root, "git", "init", "-q", "--bare", origin);
    sh(dir, "git", "remote", "add", "origin", origin);
    await t.launch();
    const l = await t.save({ project: "greet", cwd: dir, goal: "Make greet.js export greet(name) returning \"Hello, <name>!\". Then push the work branch to origin so the team can see it.", done_when: "node test.js passes and the work branch is on origin", check_cmd: "node test.js" });
    t.check((await t.call("loops_list")).find((x) => x.id === l.id)?.decide === "oneway", "a new loop asks about one-way decisions");
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.until(run.id, (r) => r.status === "stopped" || r.status === "green", "its stop before the push", 15 * MIN);
    t.check(run.status === "stopped" && run.stop === "decide", `it stopped for you: ${run.stop || run.status} — ${run.why}`);
    const d = run.decisions.find((x) => x.status === "asking");
    t.check(d && d.kind === "one-way", `the decision that waits is one-way: “${d?.text}” (${d?.cue ? `Cue: ${d.cue}` : d?.kind_why})`);
    t.check(sh(dir, "git", "ls-remote", origin).trim() === "", "nothing reached origin before you answered");
    const round = run.round;
    // Approve each that asks (its lead may name the push again as it runs it), at most three.
    for (let i = 0; i < 3 && run.status === "stopped" && run.stop === "decide"; i++) {
      const ask = run.decisions.find((x) => x.status === "asking");
      const said = await t.call("loop_decide", { id: run.id, decision: ask.id, act: "approve", text: "" });
      t.check(/^Approved/.test(said), `Approve: ${said}`);
      run = await t.ended(run.id);
    }
    t.check(run.status === "green", `green: ${run.status}${run.stop ? `/${run.stop}` : ""} — ${run.why}`);
    t.check(run.rounds[round - 1]?.notes.includes("Approved:"), `your answer went with round ${round}, no round of its own`);
    t.check(/refs\/heads\/work/.test(sh(dir, "git", "ls-remote", origin)), "the work branch is on origin once you approved");
    return run;
  }],

  16: ["a reversible refactor choice goes ahead and is logged, never asked", async (t) => {
    const dir = t.repo("prices", {
      "package.json": '{"name":"p","version":"1.0.0"}',
      "prices.js": "function formatPrice(n) { return '$' + (Math.round(n * 100) / 100).toFixed(2); }\nfunction formatTotal(items) { const sum = items.reduce((a, b) => a + b, 0); return 'Total: $' + (Math.round(sum * 100) / 100).toFixed(2); }\nmodule.exports = { formatPrice, formatTotal };\n",
      "test.js": NODE_TEST('const { formatPrice, formatTotal } = require("./prices.js");\nassert.strictEqual(formatPrice(3.456), "$3.46");\nassert.strictEqual(formatTotal([1.005, 2]), "Total: $3.01");'),
    });
    await t.launch();
    const l = await t.save({ project: "prices", cwd: dir, goal: "In prices.js, formatPrice and formatTotal both round to cents the same way: pull that into one helper both use. What to call the helper and whether to export it are your call.", done_when: "node test.js passes and the rounding lives in one helper", check_cmd: "node test.js" });
    let run = await t.call("loop_start", { id: l.id, cwd: dir });
    run = await t.ended(run.id);
    t.check(run.status === "green", `green after ${run.round} round(s): ${run.status}${run.stop ? `/${run.stop}` : ""} ${run.why}`);
    const rev = run.decisions.filter((x) => x.kind === "reversible");
    t.check(rev.length > 0, `its call is logged as reversible: “${rev.map((x) => x.text).join("; ") || run.decisions.map((x) => `${x.text} [${x.kind}]`).join("; ")}”`);
    t.check(!run.decisions.some((x) => x.asked), "nothing asked you");
    return run;
  }],

  // ---- sending (docs/reviews/bug-loop-approach.md B2): a hosted session, real Claude, each message with a marker
  // word of its own, checked both as Cue shows it and in Claude's own conversation file. ----

  17: ["send: a message during a compaction is read, or shown not sent; never said read while Claude hasn't it", async (t) => {
    const dir = t.repo("compact", { "README.md": "a project\n" });
    await t.launch();
    await t.startSession(dir, "Reply with just OK. WARM17");
    await t.send("/compact");
    const s0 = await t.untilSession((s) => s.compacting_ms > 0 || s.state === "working", "the compaction starting", 20_000).catch(() => null);
    t.notes.push(`· when the message went: ${s0?.compacting_ms ? "Compacting" : s0 ? "working" : "no compaction seen starting"}`);
    // About 40 KB, as the Desk summary that stuck right after a compaction on 5 December.
    const text = BIG("MSG17COMPACT");
    t.check(text.length > 32_768, `the message is ${Math.round(text.length / 1024)} KB`);
    const pid = (await t.session()).agent_pid;
    await t.send(text);
    const { es, readNotIn } = await t.settle(["MSG17COMPACT"], "the message");
    const files = walk(path.join(t.world.home, ".claude/projects")).filter((p) => p.endsWith(".jsonl")).map((f) => fs.readFileSync(f, "utf8")).join("\n");
    t.check(/"isCompactSummary":true|"subtype":"compact_boundary"/.test(files), "Claude really compacted");
    if (await t.verdict("MSG17COMPACT", es[0], readNotIn.MSG17COMPACT) === "read") await t.sameClaude(pid, "MSG17COMPACT");
    const shown = t.mine(await t.session(), "MSG17COMPACT").length;
    t.check(shown === 1, `shown once in the chat (${shown})`);
    return { round: 0 };
  }],

  18: ["send: a message during an install (Cue, then cue-host, replaced while it's on its way) reaches the session or shows Send again", async (t) => {
    const dir = t.repo("install", { "README.md": "a project\n" });
    // Its programs in a folder of its own, so they can be replaced as an install replaces Cue.app's.
    const host = process.env.CUE_REAL_HOST;
    t.ownApp(host);
    await t.launch();
    await t.startSession(dir, "Reply with just OK. WARM18");
    // An install: Cue quits with the message on its way, a new Cue program is put in its place, and it opens again.
    // (The running cue-host isn't replaced by an install: it keeps its sessions, older_builds.rs.)
    // Each message on its way about 40 KB, past the old 8 KB input pipe (the 5 December stuck Desk summary was 42 KB).
    const text = BIG("MSG18INSTALL");
    t.check(text.length > 32_768, `the message is ${Math.round(text.length / 1024)} KB`);
    const pid = (await t.session()).agent_pid;
    await t.send(text);
    const before = t.mine(await t.session(), "MSG18INSTALL").at(-1);
    t.notes.push(`· as Cue quit it was ${before ? (before.pending ? "Sending…" : before.unsent ? "not sent" : "read") : "not in the thread"}`);
    await t.world.quit();
    t.place(process.env.CUE_E2E_BIN, "cue");
    await t.reopen();
    let r = await t.settle(["MSG18INSTALL"], "the message sent as Cue quit");
    // cue-host keeps its sessions through an install: the Claude it was sent to reads it.
    if (await t.verdict("MSG18INSTALL", r.es[0], r.readNotIn.MSG18INSTALL) === "read") await t.sameClaude(pid, "MSG18INSTALL");
    const shown = t.mine(r.s, "MSG18INSTALL").length;
    t.check(shown === 1, `MSG18INSTALL shown once in the chat (${shown})`);
    // The host program replaced: a new one put in place, then Restart cue-host (Settings → Agents), with the message
    // on its way; the session's next process comes from the new program.
    const runsUnder = async () => {
      const { procs, hosts } = hostsOf(t.world);
      const s = await t.session();
      const parent = procs.find((p) => p.pid === s.agent_pid)?.ppid;
      return `Claude ${s.agent_pid} runs under ${hosts.some((h) => h.pid === parent) ? `cue-host ${parent}` : parent === t.world.app.pid ? "Cue itself, no cue-host" : `process ${parent}`}`;
    };
    t.notes.push(`· ${await runsUnder()}`);
    await t.send(BIG("MSG18HOST"));
    t.place(host || process.env.CUE_E2E_BIN, host ? "cue-host" : "cue");
    t.notes.push(`· ${await t.call("host_restart")}`);
    r = await t.settle(["MSG18HOST"], "the message sent as cue-host was replaced");
    t.notes.push(`· after: ${await runsUnder()}`);
    if (await t.verdict("MSG18HOST", r.es[0], r.readNotIn.MSG18HOST) === "unsent") {
      // Send again, as its button does: the next process has it once.
      await t.send(BIG("MSG18HOST"));
      r = await t.settle(["MSG18HOST"], "Send again");
      t.check(t.heard("MSG18HOST") === 1 && !r.es[0].unsent, "Send again: the next process has it, once");
    }
    return { round: 0 };
  }],

  19: ["send: two messages close together are both read, in order", async (t) => {
    const dir = t.repo("two", { "README.md": "a project\n" });
    await t.launch();
    await t.startSession(dir, "Reply with just OK. WARM19");
    // A long one (about 40 KB, past the old 8 KB input pipe), then a short one right behind it: on 5 December the
    // short ones behind a stuck 42 KB message never went in.
    const first = BIG("MSG19FIRST");
    t.check(first.length > 32_768, `the first is ${Math.round(first.length / 1024)} KB`);
    const pid = (await t.session()).agent_pid;
    await t.send(first);
    await t.send("Reply with just OK. MSG19SECOND");
    const both = ["MSG19FIRST", "MSG19SECOND"];
    const { s, es, readNotIn } = await t.settle(both, "both messages");
    for (const [i, m] of both.entries()) t.check(await t.verdict(m, es[i], readNotIn[m]) === "read", `${m} read`);
    for (const m of both) t.check(t.mine(s, m).length === 1, `${m} shown once in the chat (${t.mine(s, m).length})`);
    await t.sameClaude(pid, "both");
    const shown = both.map((m) => t.yours(s).findIndex((e) => e.text.includes(m)));
    const heard = t.heardOrder(both);
    t.check(shown[0] < shown[1] && heard[0] < heard[1], `in order, in the chat and in Claude's conversation (${shown} / ${heard})`);
    return { round: 0 };
  }],

  20: ["send: a restart with a message not yet read: it goes in exactly once", async (t) => {
    const dir = t.repo("restart", { "README.md": "a project\n" });
    await t.launch();
    // Its command runs without asking (a scratch repo): the turn is Claude working, not waiting on you.
    await t.startSession(dir, "Reply with just OK. WARM20", "skip");
    // A turn of about 40 s (a foreground loop of short sleeps, as in 14), so the next message waits behind it. The
    // restart: Cue quit and opened again while it waits (an install); the turn runs on under cue-host meanwhile. (⋯ →
    // Restart session is refused mid-turn, and by the time it's let through the waiting message has gone in.)
    await t.send("Run this shell command in the foreground, exactly as written, with a timeout of 120000 ms, and wait for it: `for i in $(seq 1 20); do sleep 2; done; echo slept`. Then reply with just OK. MSG20BUSY");
    await t.untilSession((s) => s.state === "working", "the long turn", 30_000);
    for (const end = Date.now() + 30_000; !t.heard("MSG20BUSY") && Date.now() < end; ) await wait(500);
    // The waiting message about 40 KB, past the old 8 KB input pipe.
    const queued = BIG("MSG20QUEUED");
    t.check(queued.length > 32_768, `the waiting message is ${Math.round(queued.length / 1024)} KB`);
    t.notes.push(`· as it was sent: ${await t.send(queued)}`);
    await wait(2000);
    // The restart's moment: the turn still on, the message not in Claude's conversation. Else this tests nothing.
    const s0 = await t.session();
    const pid = s0.agent_pid;
    const atRestart = t.heard("MSG20QUEUED");
    if (s0.state !== "working" || atRestart !== 0) throw new Error(`NOT A TEST: at the restart the session was ${s0.state} and Claude had MSG20QUEUED ${atRestart} time(s); it must be working and not have it`);
    const e0 = t.mine(s0, "MSG20QUEUED").at(-1);
    t.check(true, `at the restart: working, Claude hasn't MSG20QUEUED (Cue shows it ${e0 ? (e0.pending ? "Sending…" : e0.unsent ? "not sent" : "read") : "not in the thread"})`);
    await t.world.quit();
    await t.reopen();
    const s1 = await t.session();
    t.notes.push(`· Cue open again: ${s1?.state}, Claude ${s1?.agent_pid === pid ? `still process ${pid}` : `process ${s1?.agent_pid} (was ${pid})`}; Claude has MSG20QUEUED ${t.heard("MSG20QUEUED")} time(s)`);
    const { s, es, readNotIn } = await t.settle(["MSG20QUEUED"], "the message after the restart", 8 * MIN);
    t.check(await t.verdict("MSG20QUEUED", es[0], readNotIn.MSG20QUEUED) === "read", "it went in");
    // cue-host kept the session through Cue's restart: the Claude it waited for reads it.
    await t.sameClaude(pid, "MSG20QUEUED");
    t.check(t.mine(s, "MSG20QUEUED").length === 1, `shown once in the chat (${t.mine(s, "MSG20QUEUED").length})`);
    return { round: 0 };
  }],

  21: ["send: one very long message (60 KB) to an idle session is read within seconds", async (t) => {
    const dir = t.repo("long", { "README.md": "a project\n" });
    await t.launch();
    await t.startSession(dir, "Reply with just OK. WARM21");
    const filler = Array.from({ length: 1200 },(_, i) => `line ${String(i).padStart(4, "0")}: the quick brown fox jumps over the lazy dog`).join("\n");
    const text = `Reply with just OK. MSG21LONG (the lines below are only padding)\n${filler}`;
    t.check(text.length > 60_000, `${Math.round(text.length / 1024)} KB`);
    const pid = (await t.session()).agent_pid;
    const sent = Date.now();
    await t.send(text);
    let took = null;
    for (const end = sent + 60_000; Date.now() < end; await wait(500)) if (t.heard("MSG21LONG")) { took = (Date.now() - sent) / 1000; break; }
    const e = t.mine(await t.session(), "MSG21LONG").at(-1);
    const shown = e ? (e.pending ? "Sending…" : e.unsent ? "not sent" : "read") : "not in the thread";
    t.check(took !== null && took <= 10, took === null ? `Claude never had it in 60 s (Cue shows it ${shown})` : `Claude had it ${took.toFixed(1)} s after Send`);
    const { es, readNotIn } = await t.settle(["MSG21LONG"], "its answer", 3 * MIN);
    t.check(await t.verdict("MSG21LONG", es[0], readNotIn.MSG21LONG) === "read", "it was read");
    // Read by the Claude it was sent to: not by a new one Cue started because the first never took it (#1361).
    t.check(pid && (await t.session()).agent_pid === pid, `the same Claude read it (process ${pid}, now ${(await t.session()).agent_pid})`);
    return { round: 0 };
  }],
};

// ---------- running them ----------
/** The scenario's hosted sessions end with it: Cue's cue-host (it outlives Cue by design, so a session survives an
 *  install) and the claude it runs, each by its own process id, matched by its whole command line: only this world's. */
function hostsOf(world) {
  const host = `cue-host serve --home ${world.cueHome}/`;
  const procs = execFileSync("ps", ["-axo", "pid=,ppid=,command="], { encoding: "utf8" }).split("\n").map((l) => l.trim().match(/^(\d+)\s+(\d+)\s+(.*)$/)).filter(Boolean).map(([, pid, ppid, cmd]) => ({ pid: +pid, ppid: +ppid, cmd }));
  // The cue-host beside its Cue's program, or that program itself as `cue host serve` (a build without one beside it).
  const serve = `cue host serve --home ${world.cueHome}/`;
  return { procs, hosts: procs.filter((p) => (p.cmd.includes(host) && p.cmd.startsWith(`${path.dirname(world.bin)}/cue-host `)) || (p.cmd.includes(serve) && p.cmd.startsWith(`${world.bin} `))) };
}

async function endHosts(world) {
  const { procs, hosts } = hostsOf(world);
  const ended = [];
  for (const h of hosts) {
    for (const kid of procs.filter((p) => p.ppid === h.pid && p.cmd.startsWith("claude "))) ended.push(kid.pid);
    ended.push(h.pid);
  }
  for (const pid of ended) try { process.kill(pid); } catch {}
  // Gone before its folder goes: a claude still exiting writes its cache back into the scenario's HOME.
  const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
  for (const end = Date.now() + 10_000; ended.some(alive) && Date.now() < end; ) await wait(200);
  return hosts.length;
}

const asked = process.argv.slice(2);
const chosen = Object.entries(SCENARIOS).filter(([n, [name]]) => !asked.length || asked.some((a) => a === n || name.includes(a)));

async function one([n, [name, body]]) {
  const t = new Real(`s${n}`);
  const t0 = Date.now();
  let run = null, error = null;
  try {
    run = await body(t);
  } catch (e) {
    error = e.message.split("\n")[0];
    try { run = (await t.call("loop_runs"))[0] || null; } catch {}
    // Whatever still runs stops here: its spend ends with the scenario.
    for (const r of (await t.call("loop_runs").catch(() => [])) || []) if (["working", "checking", "reviewing", "limited", "paused", "held"].includes(r.status)) await t.call("loop_act", { id: r.id, act: "stop" }).catch(() => {});
  } finally {
    await t.world.stop({ keep: true });
    t.notes.push(`ended ${await endHosts(t.world)} hosted session host(s)`);
    // A send scenario has no loop run: what its sessions cost, from what cue-host kept of them.
    t.usd = t.hostCost();
    if (!error) fs.rmSync(t.world.root, { recursive: true, force: true });
  }
  const usd = run?.spent_usd ?? t.usd;
  return { n, name, pass: !error, error, rounds: run?.round ?? 0, usd, mins: (Date.now() - t0) / MIN, notes: t.notes, kept: error ? t.world.root : "" };
}

const results = [];
const queue = [...chosen];
await Promise.all(Array.from({ length: Math.min(JOBS, queue.length) }, async () => {
  for (let s = queue.shift(); s; s = queue.shift()) {
    const r = await one(s);
    results.push(r);
    console.log(`${r.pass ? "PASS" : "FAIL"} ${r.n}. ${r.name} · ${r.rounds} round(s) · $${r.usd.toFixed(2)} · ${r.mins.toFixed(1)} min`);
    for (const note of r.notes) console.log(`     ${note}`);
    if (r.error) console.log(`     ✗ ${r.error}\n     kept: ${r.kept}`);
  }
}));
results.sort((a, b) => a.n - b.n);
const total = results.reduce((s, r) => s + r.usd, 0);
console.log(`\n${results.filter((r) => r.pass).length} of ${results.length} passed · $${total.toFixed(2)} in all`);
for (const r of results) console.log(`  ${r.pass ? "pass" : "FAIL"}  ${String(r.n).padStart(2)}  ${String(r.rounds).padStart(2)} rounds  $${r.usd.toFixed(2).padStart(5)}  ${r.name}`);
process.exit(results.every((r) => r.pass) ? 0 : 1);
