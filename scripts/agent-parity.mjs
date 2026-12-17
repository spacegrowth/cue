#!/usr/bin/env node
// Every Cue feature, checked on Claude, Pi and Codex (#1714): runs each check the feature list names
// (tests/parity/*.mjs) and writes docs/reviews/agent-parity.md with the table and each agent's score.
//
//   node scripts/agent-parity.mjs                 everything, then the report
//   node scripts/agent-parity.mjs --list          what it would run, and what's wrong with the list; runs nothing
//   node scripts/agent-parity.mjs --group asks    only that group's checks (tests/parity/asks.mjs); no report written
//   node scripts/agent-parity.mjs --no-live       leave out the live run (its cells say "not run"); no report written
//   node scripts/agent-parity.mjs --out <file>    write the report there instead
//
// The checks: Rust tests (World tests on the stand-in agents, unit tests), UI specs on the fake bridge, node tests,
// and the live run: tests/e2e/journeys/agents-live.test.js drives the real `claude`, `pi` and `codex` in a private
// Cue against a stand-in model on this machine. A cell the agent truly can't do is listed with why and not counted.
// The score is passed / (cells - can't): a check that fails, isn't found or wasn't run counts against it.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { AGENTS, describe } from "../tests/parity/checks.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PARITY = path.join(ROOT, "tests/parity");
const ORDER = ["chat", "steps", "asks", "sessions", "desk", "machines"];
const NAMES = { claude: "Claude", pi: "Pi", codex: "Codex" };

function args(argv) {
  const o = { list: false, live: true, group: null, out: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--list") o.list = true;
    else if (a === "--no-live") o.live = false;
    else if (a === "--group") o.group = argv[++i];
    else if (a === "--out") o.out = argv[++i];
    else throw new Error(`unknown argument ${a}`);
  }
  return o;
}

async function groups(only) {
  // A path: a feature list of its own (a try-out kept out of the repo).
  if (only && only.includes("/")) return [{ key: path.basename(only, ".mjs"), ...(await import(pathToFileURL(path.resolve(only)).href)).default }];
  const files = fs.readdirSync(PARITY).filter((f) => f.endsWith(".mjs") && f !== "checks.mjs").map((f) => f.slice(0, -4));
  for (const f of files) if (!ORDER.includes(f)) ORDER.push(f);
  const out = [];
  for (const g of ORDER) {
    if (!files.includes(g) || (only && only !== g)) continue;
    const m = (await import(pathToFileURL(path.join(PARITY, `${g}.mjs`)).href)).default;
    out.push({ key: g, ...m });
  }
  if (only && !out.length) throw new Error(`no group ${only} in tests/parity`);
  return out;
}

/** Every check, with where it sits. */
function every(gs) {
  const all = [];
  for (const g of gs) for (const f of g.features) for (const a of AGENTS) for (const c of f.cells[a]) all.push({ g, f, a, c });
  return all;
}

/** What's wrong with the list, read from the files alone: a test or spec it names that isn't there. */
function lint(all) {
  const wrong = [];
  const rustSrc = new Map();
  const rustFiles = [];
  (function walk(d) {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith(".rs")) rustFiles.push(p);
    }
  })(path.join(ROOT, "src-tauri/src"));
  const fnIn = (name) => {
    for (const f of rustFiles) {
      if (!rustSrc.has(f)) rustSrc.set(f, fs.readFileSync(f, "utf8"));
      if (rustSrc.get(f).includes(`fn ${name}(`)) return true;
    }
    return false;
  };
  const where = (x) => `${x.g.key}: "${x.f.name}" (${x.a})`;
  for (const x of all) {
    const c = x.c;
    if (c.kind === "rust" && !fnIn(c.path.split("::").pop())) wrong.push(`${where(x)}: no Rust test ${c.path}`);
    if (c.kind === "spec") {
      const p = path.join(ROOT, "tests/ui/specs", c.file);
      if (!fs.existsSync(p)) wrong.push(`${where(x)}: no spec ${c.file}`);
      else if (!fs.readFileSync(p, "utf8").includes(c.title)) wrong.push(`${where(x)}: ${c.file} has no test "${c.title}"`);
    }
    if (c.kind === "node" && !fs.existsSync(path.join(ROOT, c.file))) wrong.push(`${where(x)}: no file ${c.file}`);
    if (c.kind === "cant" && !c.why) wrong.push(`${where(x)}: can't, with no reason`);
  }
  return wrong;
}

const tail = (s, n = 40) => String(s || "").trim().split("\n").slice(-n).join("\n");

/** The Rust checks, in one `cargo test` naming each exactly. */
function runRust(paths) {
  const res = new Map();
  if (!paths.length) return res;
  console.error(`agent-parity: ${paths.length} Rust tests`);
  const r = spawnSync("cargo", ["test", "--lib", "--", "--exact", ...paths], { cwd: path.join(ROOT, "src-tauri"), encoding: "utf8", maxBuffer: 1 << 28 });
  const out = `${r.stdout}\n${r.stderr}`;
  for (const m of out.matchAll(/^test (\S+) \.\.\. (ok|FAILED|ignored)/gm)) res.set(m[1], m[2] === "ok" ? { ok: true } : { ok: false, why: m[2] === "ignored" ? "ignored" : "failed" });
  for (const p of paths) {
    if (res.has(p)) {
      if (!res.get(p).ok) {
        const m = out.match(new RegExp(`---- ${p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} stdout ----\\n([\\s\\S]*?)(?=\\n---- |\\nfailures:\\n)`));
        if (m) res.get(p).detail = tail(m[1], 15);
      }
    } else res.set(p, { ok: false, why: r.status === 0 ? "not found" : "didn't run (build failed?)", detail: r.status === 0 ? "" : tail(out, 20) });
  }
  return res;
}

/** The specs, in one Playwright run, read from its JSON report. */
function runSpecs(files) {
  const res = new Map();
  if (!files.length) return res;
  console.error(`agent-parity: ${files.length} spec files`);
  const r = spawnSync("npx", ["playwright", "test", "-c", "tests/ui/playwright.config.mjs", "--reporter=json", ...files], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 });
  let report;
  try { report = JSON.parse(r.stdout); } catch { return { failed: tail(`${r.stdout}\n${r.stderr}`, 20) }; }
  // Playwright that couldn't start (its server's port taken by another run, a spec that won't load) lists no specs:
  // say why, not "not found" for each one.
  const broke = (report.errors || []).map((e) => (e.message || "").replace(/\x1b\[[0-9;]*m/g, "")).join("\n");
  if (broke) return { failed: tail(broke, 20) };
  (function walk(s) {
    for (const sp of s.specs || []) {
      const key = `${path.basename(sp.file)}\u0000${sp.title}`;
      const statuses = sp.tests.flatMap((t) => t.results.map((x) => x.status));
      const ok = sp.ok && statuses.every((st) => st === "passed");
      const err = sp.tests.flatMap((t) => t.results.flatMap((x) => (x.errors || []).map((e) => e.message || ""))).join("\n");
      const prev = res.get(key);
      res.set(key, { ok: ok && (!prev || prev.ok), why: ok ? undefined : statuses.includes("skipped") ? "skipped" : "failed", detail: tail(err.replace(/\x1b\[[0-9;]*m/g, ""), 12) });
    }
    for (const c of s.suites || []) walk(c);
  })({ suites: report.suites });
  return res;
}

function runNode(files) {
  const res = new Map();
  for (const f of files) {
    console.error(`agent-parity: node ${f}`);
    const r = spawnSync("node", [f], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 26 });
    const out = `${r.stdout}\n${r.stderr}`;
    res.set(f, r.status === 0 ? (/skipped/i.test(out.split("\n").slice(0, 3).join(" ")) && out.length < 400 ? { ok: false, why: "skipped", detail: tail(out, 5) } : { ok: true }) : { ok: false, why: "failed", detail: tail(out, 20) });
  }
  return res;
}

/** The live run: one journey for the three agents, each step's result written to a file. */
function runLive() {
  const out = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "cue-parity-")), "live.json");
  console.error("agent-parity: the live run (tests/e2e/journeys/agents-live.test.js)");
  const r = spawnSync(path.join(ROOT, "tests/e2e/run.sh"), ["journeys/agents-live.test.js"], { cwd: ROOT, encoding: "utf8", env: { ...process.env, CUE_PARITY_LIVE_OUT: out }, maxBuffer: 1 << 28 });
  const res = new Map();
  // { versions: { claude, pi, codex }, steps: [{ agent, step, ok, why?, detail? }] }, written as the journey goes.
  let got = {};
  try { got = JSON.parse(fs.readFileSync(out, "utf8")); } catch {}
  for (const s of got.steps || []) res.set(`${s.agent}\u0000${s.step}`, s.ok ? { ok: true } : { ok: false, why: s.why || "failed", detail: s.detail });
  return { res, versions: got.versions || {}, log: tail(`${r.stdout}\n${r.stderr}`, 30) };
}

function result(x, ran) {
  const c = x.c;
  if (c.kind === "cant") return { cant: true };
  if (c.kind === "todo") return { ok: false, why: "failing until one is written" };
  if (c.kind === "rust") return ran.rust.get(c.path) || { ok: false, why: "not run" };
  if (c.kind === "spec") return ran.specs.failed ? { ok: false, why: "specs didn't run", detail: ran.specs.failed } : ran.specs.get(`${c.file}\u0000${c.title}`) || { ok: false, why: "not found" };
  if (c.kind === "node") return ran.node.get(c.file) || { ok: false, why: "not run" };
  if (c.kind === "live") return ran.live ? ran.live.res.get(`${x.a}\u0000${c.step}`) || { ok: false, why: "not run" } : { ok: false, why: "live run left out" };
  return { ok: false, why: "unknown check" };
}

/** A cell: can't (any check says so), or passed when every check did. */
function cell(f, a, all) {
  const xs = all.filter((x) => x.f === f && x.a === a);
  const cant = xs.find((x) => x.r.cant);
  if (cant) return { cant: cant.c.why, xs };
  const bad = xs.filter((x) => !x.r.ok);
  return { ok: bad.length === 0, bad, xs };
}

function report(gs, all, ran, when) {
  const score = Object.fromEntries(AGENTS.map((a) => [a, { pass: 0, of: 0, cant: 0 }]));
  for (const g of gs) for (const f of g.features) for (const a of AGENTS) {
    const c = cell(f, a, all);
    if (c.cant) score[a].cant++;
    else { score[a].of++; if (c.ok) score[a].pass++; }
  }
  const pct = (s) => (s.of ? `${Math.floor((1000 * s.pass) / s.of) / 10}%` : "—");
  const L = [];
  L.push("# Every Cue feature on Claude, Pi and Codex (#1714)", "");
  L.push(`Written by \`node scripts/agent-parity.mjs\` on ${when}. Don't edit it by hand: change the feature list`);
  L.push("(`tests/parity/*.mjs`) or the code, and run it again.", "");
  L.push("Each feature has a check per agent: a Rust test (a real hub driven headless, the agent a stand-in that answers as");
  L.push("it does), a UI spec on the fake bridge, a node test, or a step of the live run, where the real `claude`, `pi` and");
  L.push("`codex` run in a private Cue against a stand-in model on this machine. A feature an agent truly can't do is listed");
  L.push("with why, and not counted.", "");
  if (ran.live?.versions && Object.keys(ran.live.versions).length) L.push(`Live run: ${AGENTS.map((a) => `${NAMES[a]} ${ran.live.versions[a] || "?"}`).join(", ")}.`, "");
  L.push("## Score", "", "| | Claude | Pi | Codex |", "|---|---|---|---|");
  L.push(`| Passed | ${AGENTS.map((a) => `**${pct(score[a])}** (${score[a].pass} of ${score[a].of})`).join(" | ")} |`);
  L.push(`| Can't do (below, not counted) | ${AGENTS.map((a) => score[a].cant).join(" | ")} |`, "");
  L.push("✔ passed · ✖ failed (below) · — the agent can't (below)", "");
  for (const g of gs) {
    L.push(`## ${g.group}`, "", "| Feature | Claude | Pi | Codex |", "|---|---|---|---|");
    for (const f of g.features) L.push(`| ${f.name} | ${AGENTS.map((a) => { const c = cell(f, a, all); return c.cant ? "—" : c.ok ? "✔" : "✖"; }).join(" | ")} |`);
    L.push("");
  }
  const fails = [], cants = [];
  for (const g of gs) for (const f of g.features) for (const a of AGENTS) {
    const c = cell(f, a, all);
    if (c.cant) cants.push(`- **${f.name}**, ${NAMES[a]}: ${c.cant}`);
    else if (!c.ok) for (const x of c.bad) fails.push(`- **${f.name}**, ${NAMES[a]}: ${describe(x.c)}: ${x.r.why}${x.r.detail ? `\n\n  \`\`\`\n${x.r.detail.split("\n").map((l) => `  ${l}`).join("\n")}\n  \`\`\`` : ""}`);
  }
  L.push("## What an agent can't do", "");
  L.push(...(cants.length ? cants : ["Nothing."]), "");
  L.push("## Failures", "");
  L.push(...(fails.length ? fails : ["None."]), "");
  L.push("## The checks", "");
  for (const g of gs) {
    L.push(`### ${g.group}`, "");
    for (const f of g.features) {
      L.push(`- **${f.name}**`);
      for (const a of AGENTS) L.push(`  - ${NAMES[a]}: ${f.cells[a].map(describe).join("; ")}`);
    }
    L.push("");
  }
  return { text: L.join("\n"), score, pct };
}

async function main() {
  const o = args(process.argv.slice(2));
  const gs = await groups(o.group);
  const all = every(gs);
  const wrong = lint(all);
  const uniq = (xs) => [...new Set(xs)];
  const rustPaths = uniq(all.filter((x) => x.c.kind === "rust").map((x) => x.c.path));
  const specFiles = uniq(all.filter((x) => x.c.kind === "spec").map((x) => x.c.file));
  const nodeFiles = uniq(all.filter((x) => x.c.kind === "node").map((x) => x.c.file));
  const liveSteps = all.filter((x) => x.c.kind === "live");
  if (o.list) {
    console.log(`${rustPaths.length} Rust tests, ${specFiles.length} spec files, ${nodeFiles.length} node tests, ${liveSteps.length} live steps`);
    const todo = all.filter((x) => x.c.kind === "todo");
    console.log(`${todo.length} cells with no test yet`);
    for (const w of wrong) console.log(`wrong: ${w}`);
    process.exit(wrong.length ? 1 : 0);
  }
  for (const w of wrong) console.error(`agent-parity: ${w}`);
  const ran = { rust: runRust(rustPaths), specs: runSpecs(specFiles.map((f) => `tests/ui/specs/${f}`)), node: runNode(nodeFiles), live: o.live && liveSteps.length ? runLive() : null };
  for (const x of all) x.r = result(x, ran);
  const when = new Date().toISOString().slice(0, 10);
  const r = report(gs, all, ran, when);
  const partial = o.group || !o.live;
  const out = o.out || (partial ? null : path.join(ROOT, "docs/reviews/agent-parity.md"));
  // The report is committed: no home folder (it names the person) and no temp paths in what a failure said.
  const scrub = (s) => s.split(os.homedir()).join("~").split(os.tmpdir()).join("<tmp>").replace(/\/(?:private\/)?(?:var\/folders|tmp)\/[^\s'"`)]*/g, "<tmp>");
  if (out) fs.writeFileSync(out, scrub(r.text));
  for (const a of AGENTS) console.log(`${NAMES[a]}: ${r.pct(r.score[a])} (${r.score[a].pass} of ${r.score[a].of}, ${r.score[a].cant} can't)`);
  for (const x of all) if (x.r && !x.r.ok && !x.r.cant) console.log(`✖ ${x.g.key}: ${x.f.name} (${x.a}): ${describe(x.c)}: ${x.r.why}`);
  if (ran.live && ![...ran.live.res.values()].length) console.log(`live run: no results. Its end:\n${ran.live.log}`);
  if (out) console.log(`wrote ${out}`);
  const all100 = AGENTS.every((a) => r.score[a].pass === r.score[a].of);
  process.exit(all100 && !wrong.length ? 0 : 1);
}

main().catch((e) => { console.error(e.stack || String(e)); process.exit(2); });
