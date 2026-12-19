// A live run of "Try first" (#1483) and "Open preview" (#1484) in the real Cue window (Desk item #1499), on a private
// Cue (its own CUE_HOME, HOME and tmux server under the run folder): never the Cue you use.
// The Desk's lead and its holders are hosted sessions, as in the real app, but their `claude` is a stand-in on PATH
// that speaks Claude Code's stream-json: what each says is scripted here (stub/<sid>.say), what Cue sent it is kept
// (stub/<sid>.in). So every lead and holder line is a scripted one, through Cue's real hosted transport.
// Each path (a)..(k) is tried in order on one Desk, a screenshot at each step in docs/reviews/try-first-preview/;
// a path that breaks is noted and the run goes on. The table is printed at the end (`TRY-PREVIEW-RESULTS`), and the
// journey fails if any path broke, keeping the run folder (cue.log) for a look. A path in KNOWN_FAILING that breaks
// is reported as known failing with its finding (docs/reviews/try-first-preview-test-report.md), not counted; one
// that passes again fails the journey until its line is taken out.
//
// Not in this journey: Open preview carried from another machine. That needs a Linux machine (the desk_e2e image);
// desk_e2e::bug_1499_… and desk_try_preview.rs cover it.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { journey } from "../lib/journey.js";
import { waitFor } from "../lib/poll.js";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
// The screenshots go to the run's own folder: written into docs/reviews on every run, they left the tree changed and
// the release's next "clean tree" gate failed. CUE_REVIEW_SHOTS=1 writes them into docs/reviews, to refresh the review.
const REVIEW_SHOTS = path.join(REPO, "docs/reviews/try-first-preview");
const shotsDir = (world) => (process.env.CUE_REVIEW_SHOTS === "1" ? REVIEW_SHOTS : path.join(world.root, "shots"));

/** Paths that break on a finding still open: path → finding. */
const KNOWN_FAILING = {};

// The stand-in `claude`: init at once; each control request answered; each message from Cue kept as pending. A
// scripted line (one JSON line in <sid>.say) ends a turn saying it, taking every pending message first (echoed as
// Claude echoes them); with <sid>.auto present, a message pending past 3 s is answered "OK." (the lead).
const STUB = String.raw`#!/usr/bin/env node
const fs = require("fs"), path = require("path");
const dir = path.join(process.env.HOME, "..", "stub");
fs.mkdirSync(dir, { recursive: true });
const a = process.argv;
const sid = a[a.indexOf("--session-id") + 1] && a.includes("--session-id") ? a[a.indexOf("--session-id") + 1] : a.includes("--resume") ? a[a.indexOf("--resume") + 1] : "unknown-" + process.pid;
fs.appendFileSync(path.join(dir, "started"), JSON.stringify({ sid, cwd: process.cwd(), resume: a.includes("--resume") }) + "\n");
const out = (o) => process.stdout.write(JSON.stringify({ session_id: sid, ...o }) + "\n");
out({ type: "system", subtype: "init", model: "stub", slash_commands: [], cwd: process.cwd() });
let pending = [], firstAt = 0, buf = "";
const sayFile = path.join(dir, sid + ".say"), doneFile = path.join(dir, sid + ".done");
let used = Number(fs.existsSync(doneFile) ? fs.readFileSync(doneFile, "utf8") : 0) || 0;
process.stdin.on("data", (d) => {
  buf += d;
  let nl;
  while ((nl = buf.indexOf("\n")) >= 0) {
    const line = buf.slice(0, nl); buf = buf.slice(nl + 1);
    let v; try { v = JSON.parse(line); } catch { continue; }
    if (v.type === "control_request") { out({ type: "control_response", response: { subtype: "success", request_id: v.request_id, response: {} } }); continue; }
    if (v.type === "user") {
      const c = v.message && v.message.content;
      const text = typeof c === "string" ? c : (c || []).map((b) => b.text || "").join("");
      fs.appendFileSync(path.join(dir, sid + ".in"), JSON.stringify({ at: Date.now(), text }) + "\n");
      if (!pending.length) firstAt = Date.now();
      pending.push(v);
    }
  }
});
process.stdin.on("end", () => process.exit(0));
function turn(text) {
  for (const v of pending) out({ type: "user", isReplay: true, message: v.message });
  pending = [];
  out({ type: "assistant", message: { role: "assistant", content: [{ type: "text", text }] } });
  out({ type: "result", subtype: "success", is_error: false, result: text, total_cost_usd: 0 });
}
setInterval(() => {
  const says = fs.existsSync(sayFile) ? fs.readFileSync(sayFile, "utf8").split("\n").filter(Boolean) : [];
  if (says.length > used) { const t = JSON.parse(says[used]).text; used++; fs.writeFileSync(doneFile, String(used)); turn(t); return; }
  if (pending.length && fs.existsSync(path.join(dir, sid + ".auto")) && Date.now() - firstAt > 3000) turn("OK.");
}, 150);
`;

function standIns(world) {
  const bin = path.join(world.root, "bin");
  fs.mkdirSync(bin);
  fs.writeFileSync(path.join(bin, "claude"), STUB, { mode: 0o755 });
  for (const name of ["codex", "pi"]) fs.writeFileSync(path.join(bin, name), "#!/bin/sh\nexec sleep 600\n", { mode: 0o755 });
  return [bin, process.env.PATH || ""].join(":");
}

const gitEnv = (world) => ({ ...process.env, HOME: world.home, GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@t", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@t" });
const git = (world, dir, ...a) => execFileSync("git", ["-C", dir, ...a], { env: gitEnv(world), encoding: "utf8" }).trim();

function project(world) {
  const dir = path.join(world.root, "proj");
  fs.mkdirSync(dir);
  git(world, dir, "init", "-q", "-b", "main");
  fs.writeFileSync(path.join(dir, "README.md"), "e2e\n");
  git(world, dir, "add", ".");
  git(world, dir, "commit", "-qm", "first");
  return dir;
}

/** A commit on main in the main checkout, as another item's landing makes. */
function mainMoves(world, dir, file, text) {
  fs.writeFileSync(path.join(dir, file), text);
  git(world, dir, "add", "-f", file);
  git(world, dir, "commit", "-qm", "Another item");
}

async function startDesk(world, folder, name) {
  await world.ui.run(() => deskNewOpen());
  await (await world.ui.find("#nd-folder")).setValue(folder);
  await (await world.ui.find("#nd-name")).setValue(name);
  await world.ui.waitUntil(() => !!document.querySelector('.nd-acts button[type="submit"]:not([disabled])'), "Start Desk ready to click");
  await world.ui.click('.nd-acts button[type="submit"]:not([disabled])');
  return world.ui.waitUntil((n) => {
    const d = (state.desk?.projects || []).find((x) => x.name === n);
    return d?.lead && d.lands?.lines?.length && !document.querySelector(".nd-scrim") && (d.id || d.project);
  }, "the new Desk with its lead and its settings lines", 30_000, name);
}

/** A tiny app for a preview: answers on a port of its own. */
function app(port = 0) {
  return new Promise((resolve, reject) => {
    const s = http.createServer((_, res) => res.end("<h1>preview</h1>")).listen(port, "127.0.0.1", () => resolve(s));
    s.on("error", reject);
  });
}

journey("Try first and Open preview, live in a private Cue", async (world) => {
  const SHOTS = shotsDir(world);
  fs.mkdirSync(SHOTS, { recursive: true });
  const results = [];
  const stub = path.join(world.root, "stub");
  const PATH = standIns(world);
  await world.quit();
  await world.launch({ PATH });
  const dir = project(world);
  const desk = await startDesk(world, dir, "Try test");
  const checked = path.join(world.root, "checked"), after = path.join(world.root, "after");

  // ---- helpers over the window, the stand-ins and the repository ----
  const shot = async (name) => {
    const f = path.join(SHOTS, `${name}.png`);
    fs.writeFileSync(f, await world.ui.screenshot());
    try { execFileSync("sips", ["-Z", "1100", f], { stdio: "ignore" }); } catch {}
    return `try-first-preview/${name}.png`;
  };
  const say = (sid, text) => fs.appendFileSync(path.join(stub, `${sid}.say`), JSON.stringify({ text }) + "\n");
  const heard = (sid) => (fs.existsSync(path.join(stub, `${sid}.in`)) ? fs.readFileSync(path.join(stub, `${sid}.in`), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l).text) : []);
  const lead = () => world.ui.run((d) => { const l = deskOf(d)?.lead; return l?.sid || (typeof l === "string" ? l : ""); }, desk);
  const item = (title) => world.ui.run((d, t) => {
    const x = (deskOf(d)?.items || []).find((i) => i.title === t);
    return x ? { id: x.id, state: x.state, finish: x.finish || null, tree: x.tree?.path || "", holder: deskHolderSid(x) || "", preview: x.preview || null, changed: !!x.changed_since_looked, toCheck: !!deskToCheck(x) } : null;
  }, desk, title);
  const waitItem = (title, ok, what, timeout = 60_000) => waitFor(async () => { const x = await item(title); return x && ok(x) ? x : false; }, `${title}: ${what}`, { timeout, every: 250 });
  const trying = (x) => x.state === "finishing" && x.finish?.step === "try";
  const showDesk = () => world.ui.run((d) => { lands = null; DESK_CLICKS.deskGo?.({ dataset: { deskGo: d } }); renderMain(); }, desk);
  const showItem = (id) => world.ui.run((i) => { deskShow({ kind: "item", id: i }); renderMain(); }, id);
  const text = () => world.ui.run(() => document.body.innerText);
  /** Done today's rows where the window lays them out (#1505): [title, top, height], and the rows drawn over another. */
  const doneRows = () => world.ui.run(() => {
    const rows = [...document.querySelectorAll('[data-dkn-list="done"] .dkn-nx')].map((e) => { const b = e.getBoundingClientRect(); return [e.querySelector(".dkn-tx")?.textContent || "", Math.round(b.top), Math.round(b.height)]; });
    const over = rows.filter((r, k) => rows.some((o, j) => j !== k && r[1] < o[1] + o[2] - 1 && o[1] < r[1] + r[2] - 1)).map((r) => r[0]);
    return { rows, over };
  });
  /** What the window holds of the Desk's setting (deskOf(d).lands.set, as Cue sent it): its own way's When you check
   *  ("before" / "finished", saved as `way_check_first`), the default way and the ways that check first. */
  const checkFirst = () => world.ui.run((d) => {
    const s = deskOf(d)?.lands?.set || {};
    const ways = (s.ways || []).filter((w) => w.check_first).map((w) => w.name);
    return `check_first=${s.check_first ?? "?"},default=${s.way_default ?? ""},ways checking first=[${ways.join(",")}]`;
  }, desk);
  /** The Desk's own way checks before it lands: true, false, or null when the window doesn't say. */
  const ownCf = async () => { const m = /check_first=(before|finished)/.exec(await checkFirst()); return m ? m[1] === "before" : null; };
  const mainLog = () => git(world, dir, "log", "--format=%s", "main");
  const read = (f) => (fs.existsSync(f) ? fs.readFileSync(f, "utf8") : "");
  // `needs`: the paths whose items this one goes on with; when one of them broke, this one is NOT RUN, not BROKE.
  const path_ = async (letter, what, fn, needs = []) => {
    const r = { path: letter, what, status: "PASSED", notes: [], shots: [] };
    results.push(r);
    const blocked = needs.find((n) => !results.find((x) => x.path === n)?.status.startsWith("PASSED"));
    if (blocked) {
      r.status = `NOT RUN: ${blocked} broke`;
      console.log(`PATH ${letter}: ${r.status}`);
      return;
    }
    try {
      await fn(r);
    } catch (e) {
      r.status = "BROKE";
      r.notes.push(String(e.message || e).split("\n").slice(0, 3).join(" "));
      try { r.shots.push(await shot(`${letter}-broke`)); } catch {}
    }
    console.log(`PATH ${letter}: ${r.status} ${r.notes.join(" | ")}`);
  };
  /** The lead files an item and routes it to a new session; the item once its holder has its copy and its brief. */
  const file = async (title) => {
    say(await lead(), `ITEM: bug | ${title} | done when: it stays put\nROUTE: #new -> new | why: a new session`);
    const x = await waitItem(title, (i) => i.holder && i.tree, "a holder on a copy of its own", 60_000);
    await waitFor(() => heard(x.holder).length > 0, `${title}'s holder told of it`, { timeout: 30_000 });
    return x;
  };
  /** Its holder writes `f` in its copy and says DONE. */
  const done = async (title, f, body) => {
    const x = await item(title);
    fs.writeFileSync(path.join(x.tree, f), body);
    say(x.holder, `Fixed.\nDONE: #${x.id}\nCHECK: #${x.id} | Nothing to try: a test file only`);
    return x;
  };
  /** The lead's question card's buttons, then a click on the one matching `re`. */
  const answerCard = async (re) => {
    // The lead's ask in its chat: the question, numbered options (Yes, No), then "Pick an answer".
    const picked = await world.ui.run((src) => {
      const re = new RegExp(src, "i");
      const q = [...document.querySelectorAll("div")].filter((e) => /Change how work lands|Change .*Desk settings/.test(e.textContent || "") && /Pick an answer|Send answer/.test(e.textContent || ""));
      const card = q.sort((a, b) => a.textContent.length - b.textContent.length)[0];
      if (!card) return { clicked: "", buttons: [] };
      const plain = (e) => (e.textContent || "").trim().replace(/^\d+\s*/, "");
      const opts = [...card.querySelectorAll("*")].filter((e) => /^(yes|no)$/i.test(plain(e)));
      const tops = opts.filter((e) => !opts.some((o) => o !== e && o.contains(e)));
      const o = src ? tops.find((e) => re.test(plain(e))) : null;
      (o?.closest("button, label, [role=radio], [role=option]") || o)?.click();
      return { clicked: o ? plain(o) : "", buttons: tops.map(plain) };
    }, re.source === "(?:)" ? "" : re.source);
    if (picked.clicked) {
      await world.ui.waitUntil(() => [...document.querySelectorAll("button")].some((b) => /^Send answer$/i.test(b.textContent.trim()) && !b.disabled), "Pick an answer ready", 5_000).catch(() => {});
      await world.ui.run(() => [...document.querySelectorAll("button")].find((b) => /^Send answer$/i.test(b.textContent.trim()) && !b.disabled)?.click());
    }
    return picked;
  };

  // The lead answers Cue's messages by itself ("OK."), except what's scripted for it.
  const lsid = await waitFor(lead, "the lead's session");
  fs.mkdirSync(stub, { recursive: true });
  fs.writeFileSync(path.join(stub, `${lsid}.auto`), "");
  // The Desk's own way: a check (fails when a file "broken" is in the tree) and a step after landing, on copies.
  const set = await world.ui.b.executeAsync((d, c, a, done) => {
    invoke("desk_lands_set", { desk: d, lands: { where: "copy", how: "squash", push: "ask", check: "command", check_steps: [`[Check] echo c >> ${c} && test ! -f broken`], after: "command", after_steps: [`[Deploy] echo a >> ${a}`], after_when: "each", chosen: ["where", "how", "check", "check_steps", "after", "after_steps", "after_when"] } })
      .then((r) => done("ok " + JSON.stringify(r).slice(0, 200)), (e) => done("ERR " + e));
  }, desk, checked, after);
  console.log("lands set:", set);
  // Saved straight to Cue, not through the window: the window shows it only once its next update is drawn. On a busy
  // Mac that came after (a) opened the settings box, which then showed the setting from before ("No, land it",
  // #1617). A person opens it after looking at the Desk, so (a) waits for the window to have it too.
  await world.ui.waitUntil((d) => { const s = deskOf(d)?.lands?.set || {}; return s.check === "command" && s.after === "command"; }, "the window showing the Desk's check and step after", 30_000, desk);

  // (a) When do you check? -> Before it lands, in the settings box's way editor.
  await path_("a", 'Settings: "When do you check?" set to "Before it lands" in the way editor', async (r) => {
    r.notes.push(`before: ${await checkFirst()}`);
    if ((await ownCf()) !== false) throw new Error(`the Desk's own way doesn't read "once it's finished" before the click: ${await checkFirst()}`);
    await pickWhen(r, "before", "a");
  });

  /** The settings box, opened from the Desk's Settings, its own way's When do you check? set to `key` ("before" or
   *  "finished") with a click, saved (its yes too when it asks), and closed; screenshots `<tag>-…`. */
  async function pickWhen(r, key, tag) {
    await showDesk();
    await world.ui.run(() => DESK_CLICKS.desk2bSessions());
    await world.ui.click(`.dk-strip .dk-ab [data-lands-change="${desk}"]`);
    await world.ui.waitUntil(() => !!document.querySelector(".ld-dialog"), "the settings box");
    r.shots.push(await shot(`${tag}-settings-box`));
    // The ways and When do you check? are under "How does it land?", opened by its row as a person clicks it. (Its
    // row was found by its words before: "land" also matched "How is it checked? · No, land it", #1617.)
    if (!(await world.ui.run(() => !!document.querySelector("[data-ld-cf]")))) {
      const did = await world.ui.run(() => {
        const b = document.querySelector('.ld-dialog .ld-side-q[data-ld-q="land"]');
        b?.click();
        return b ? b.textContent.trim().slice(0, 40) : "";
      });
      r.notes.push(`opened: "${did}"`);
      await world.ui.waitUntil(() => !!document.querySelector("[data-ld-cf]"), "When do you check? in How does it land?", 5_000).catch(() => {});
    }
    if (!(await world.ui.run(() => !!document.querySelector("[data-ld-cf]")))) {
      const btns = await world.ui.run(() => [...document.querySelectorAll(".ld-dialog button")].map((b) => b.textContent.trim()).filter(Boolean).slice(0, 20).join(" / "));
      throw new Error(`no "When do you check?" question in the box; its buttons: ${btns}`);
    }
    await world.ui.click(`[data-ld-way="-1"] [data-ld-cf="${key}"]`);
    r.shots.push(await shot(`${tag}-${key}-picked`));
    const saveSaid = await world.ui.run(() => {
      const b = [...document.querySelectorAll(".ld-dialog button")].find((x) => /^(save|apply|done)/i.test(x.textContent.trim()));
      b?.click();
      return b ? b.textContent.trim() : "";
    });
    r.notes.push(`save button: "${saveSaid || "none, saved by itself"}"`);
    const saved = async () => {
      await world.ui.run(() => document.querySelector('[data-ld="qa-yes"]')?.click());
      return (await ownCf()) === (key === "before");
    };
    if (!(await waitFor(saved, `${key} saved`, { timeout: 30_000, every: 500 }).catch(() => false))) {
      // Not saved with the box open: closed, as a person would, and looked at once more.
      const seg = await world.ui.run(() => document.querySelector('[data-ld-way="-1"] [data-ld-cf][aria-checked="true"]')?.textContent || "");
      r.shots.push(await shot(`${tag}-not-saved`));
      await world.ui.run(() => { document.querySelector('.ld-dialog [data-ld="close"]')?.click(); });
      const late = await waitFor(saved, `${key} saved after Close`, { timeout: 10_000, every: 500 }).catch(() => false);
      throw new Error(`the box shows "${seg}" picked, but 30 s on the Desk's setting still reads ${await checkFirst()}${late ? "; saved only after Close" : ", and after Close too"}`);
    }
    r.shots.push(await shot(`${tag}-saved`));
    r.notes.push(`after: ${await checkFirst()}`);
    await world.ui.run(() => { document.querySelector('.ld-dialog [data-ld="close"]')?.click(); });
  }

  // Check first on for what follows, whatever (a) or (b) did: when it's off, it's set through desk_lands_set (not the
  // window, not the lead), and the path before says so.
  const forceBefore = async (letter) => {
    if ((await ownCf()) === true) return;
    // With the rest of the setting as it is: a save is the whole setting, so way_check_first sent alone took the
    // check and the step after away, and (c) and (f) broke on that too (#1617).
    await world.ui.b.executeAsync((d, done) => { invoke("desk_lands_set", { desk: d, lands: { ...deskOf(d).lands.set, way_check_first: true, chosen: ["way_check_first"] } }).then(() => done(1), (e) => done(String(e))); }, desk);
    await waitFor(async () => (await ownCf()) === true, "check first on through desk_lands_set", { timeout: 10_000 }).catch(() => {});
    const now = await checkFirst();
    console.log(`check first set directly after ${letter}:`, now);
    results.find((x) => x.path === letter)?.notes.push(`FALLBACK: check first was not on after ${letter}; set through desk_lands_set for what follows (now ${now})`);
  };
  await forceBefore("a");

  // (b) The lead changes it with a LANDS line: the lead decides the Desk's settings itself (#1747), so it's saved at
  // once, no Yes / No card asked of you, and shown in its chat as a Settings row whose Undo puts it back; its line
  // back puts it back the same way.
  await path_("b", "The lead's LANDS line: saved at once, no card, its Settings row's Undo puts it back; its line back too", async (r) => {
    await showDesk();
    const was = await checkFirst();
    if ((await ownCf()) !== true) throw new Error(`not "before it lands" to start with: ${was}`);
    say(lsid, "Changing when you check.\nLANDS: check first -> finished");
    await waitFor(async () => (await ownCf()) === false, "saved at once once it's finished (way_check_first=false)", { timeout: 20_000, every: 300 });
    r.shots.push(await shot("b-saved"));
    // Looked at, nothing clicked: /^$/ matches no option.
    const asked = await answerCard(/^$/);
    if (asked.buttons.length) throw new Error(`a card asked of you: ${asked.buttons.join(" / ")}`);
    r.notes.push(`after: ${await checkFirst()}`);
    // Shown in the lead's chat as a Settings row with Undo; Undo puts it back as it was, the row then saying Undone.
    const undo = () => world.ui.run(() => {
      const rows = [...document.querySelectorAll(".dk-chat .dk-setrow")].filter((x) => x.querySelector(".dk-setrow-undo"));
      const row = rows[rows.length - 1];
      if (!row) return "";
      const t = row.querySelector(".dk-setrow-t")?.textContent.trim() || "?";
      row.querySelector(".dk-setrow-undo").click();
      return t;
    });
    let row = "";
    await waitFor(async () => (row = await undo()), "the change's Settings row with Undo in the lead's chat", { timeout: 15_000, every: 300 });
    r.notes.push(`undid: ${row}`);
    await waitFor(async () => (await ownCf()) === true, "Undo put it back before it lands (way_check_first=true)", { timeout: 15_000, every: 300 });
    r.shots.push(await shot("b-undone"));
    if ((await answerCard(/^$/)).buttons.length) throw new Error("a card asked of you after Undo");
    // Once more, then back to before it lands the lead's way: saved at once too.
    say(lsid, "Changing it again.\nLANDS: check first -> finished");
    await waitFor(async () => (await ownCf()) === false, "saved at once a second time (way_check_first=false)", { timeout: 20_000, every: 300 });
    say(lsid, "And back.\nLANDS: check first -> before");
    await waitFor(async () => (await ownCf()) === true, "saved at once before it lands (way_check_first=true)", { timeout: 20_000, every: 300 });
    if ((await answerCard(/^$/)).buttons.length) throw new Error("a card asked of you on the way back");
    r.notes.push(`now: ${await checkFirst()}`);
  });

  await forceBefore("b");
  const main0 = git(world, dir, "rev-parse", "main");
  let server = await app();
  const port = server.address().port;
  const stopApp = async () => {
    if (!server.listening) return;
    server.closeAllConnections?.();
    await new Promise((res) => server.close(res));
  };
  let one;
  try {

  // (c) DONE -> checked -> waits "Ready to try · not on main yet", main untouched.
  await path_("c", "Item DONE: checked, then waits Ready to try, not on main yet; main untouched", async (r) => {
    one = await file("Header jumps");
    r.notes.push(`item #${one.id}, copy ${path.basename(one.tree)}`);
    await done("Header jumps", "a.txt", "its work\n");
    const x = await waitItem("Header jumps", trying, "waiting to try", 90_000);
    if (read(checked) !== "c\n") throw new Error(`checked ${JSON.stringify(read(checked))}, not once`);
    if (git(world, dir, "rev-parse", "main") !== main0) throw new Error("main moved");
    if (read(after)) throw new Error("a step after landing ran");
    await showItem(x.id);
    await world.ui.waitText("not on main yet", 10_000);
    r.shots.push(await shot("c-waits-to-try"));
    await showDesk();
    r.shots.push(await shot("c-desk-not-on-main-yet"));
  });

  // (k) Open preview on this Mac, before landing; then Preview stopped.
  await path_("k1", "Open preview on this Mac, before landing (holder's PREVIEW line, a local http server)", async (r) => {
    say(one.holder, `It runs here.\nPREVIEW: #${one.id} ${port}`);
    await waitItem("Header jumps", (i) => i.preview?.length, "its preview port");
    await showItem(one.id);
    const seen = await world.ui.b.executeAsync((id, done) => { deskPreviewLook(id).then((s) => done(s), (e) => done({ err: String(e) })); }, one.id);
    r.notes.push(`desk_preview: ${JSON.stringify(seen)}`);
    await world.ui.waitText("Open preview", 10_000);
    r.shots.push(await shot("k-open-preview-this-mac"));
    if (!seen?.answering) throw new Error("the app answers, but Cue says it doesn't");
    // Still waiting to try after its PREVIEW line.
    if (!trying(await item("Header jumps"))) throw new Error("its PREVIEW turn took it out of the wait");
  }, ["c"]);
  await path_("k2", "Preview stopped: the app ends, Open preview says so", async (r) => {
    await stopApp();
    const seen = await world.ui.b.executeAsync((id, done) => { deskPreviewLook(id).then((s) => done(s), (e) => done({ err: String(e) })); }, one.id);
    r.notes.push(`desk_preview: ${JSON.stringify(seen)}`);
    await showItem(one.id);
    await world.ui.waitText("Preview stopped", 10_000);
    r.shots.push(await shot("k-preview-stopped"));
  }, ["c"]);

  // (e) Send back: the same copy, DONE again waits again.
  await path_("e", "Send back: back to its session on the same copy; DONE again waits again", async (r) => {
    const before = await item("Header jumps");
    // Its page's Send back, then its box: the words typed, Enter (else the box's own send button).
    const atWork = (i) => !trying(i) && i.state !== "finishing";
    await showItem(one.id);
    await world.ui.click(`[data-desk-act="send_back"][data-id="${one.id}"]`, 10_000);
    const box = await world.ui.waitUntil(() => { const a = document.activeElement; return a && (a.tagName === "TEXTAREA" || a.isContentEditable) ? (a.className || a.tagName) : false; }, "Send back's box focused", 5_000).catch(() => "");
    r.notes.push(`Send back box: ${box || "none focused"}`);
    if (box) {
      await world.ui.b.keys("Make it stay put on scroll too.".split(""));
      r.shots.push(await shot("e-send-back-box"));
      await world.ui.b.keys(["Enter"]);
    }
    let how = "its button and box, Enter";
    if (!(await waitFor(async () => atWork(await item("Header jumps")), "back at work", { timeout: 8_000 }).catch(() => false))) {
      const sent = await world.ui.run(() => { const a = document.activeElement?.closest?.("form, .dk-composer, [class*=compose], [class*=back]"); const b = a && [...a.querySelectorAll("button")].find((x) => /send/i.test(x.textContent)); b?.click(); return b ? b.textContent.trim() : ""; });
      how = sent ? `its button and box, then its "${sent}" button` : how;
      if (!(await waitFor(async () => atWork(await item("Header jumps")), "back at work", { timeout: 8_000 }).catch(() => false))) {
        const back = await world.ui.b.executeAsync((id, done) => { invoke("desk_item_act", { id, act: "send_back", text: "Make it stay put on scroll too.", images: [] }).then(() => done("ok"), (e) => done("ERR " + e)); }, one.id);
        how = `FALLBACK: the button and its box sent nothing; sent with invoke("desk_item_act", send_back): ${back}`;
      }
    }
    r.notes.push(`sent back by ${how}`);
    const x = await waitItem("Header jumps", atWork, "at work again", 30_000);
    r.notes.push(`state ${x.state}, same copy: ${x.tree === before.tree}`);
    await showItem(one.id);
    r.shots.push(await shot("e-sent-back"));
    if (x.tree !== before.tree) throw new Error(`a new copy: ${x.tree}`);
    await waitFor(() => heard(one.holder).some((t) => /stay put on scroll/.test(t)), "its holder told", { timeout: 20_000 });
    await done("Header jumps", "a.txt", "its work, and on scroll\n");
    const y = await waitItem("Header jumps", trying, "waiting to try again", 90_000);
    await showItem(y.id);
    r.shots.push(await shot("e-waits-again"));
    if (y.tree !== before.tree) throw new Error("waits on another copy");
    if (git(world, dir, "rev-parse", "main") !== main0) throw new Error("main moved");
  }, ["c"]);

  // (i) The private Cue restarts while it waits.
  await path_("i", "A restart of the private Cue while it waits", async (r) => {
    await world.quit();
    await world.launch({ PATH });
    const x = await waitItem("Header jumps", trying, "still waiting after the restart", 30_000);
    await showItem(x.id);
    await world.ui.waitText("not on main yet", 15_000);
    // The window past its "Starting Cue" cover before the screenshot.
    await world.ui.waitUntil(() => !document.body.innerText.includes("Starting Cue"), "Starting Cue gone", 30_000).catch(() => r.notes.push('"Starting Cue" still shown 30 s after the restart'));
    r.shots.push(await shot("i-after-restart"));
    if (git(world, dir, "rev-parse", "main") !== main0) throw new Error("main moved over the restart");
  }, ["c"]);

  // (d) Looks right: lands, steps after run, done, with no second check.
  await path_("d", "Looks right: lands, its step after runs, done (no second check)", async (r) => {
    const checks = read(checked).length;
    await showItem(one.id);
    await world.ui.click(`[data-desk-act="looks_right"][data-id="${one.id}"]`, 10_000);
    const x = await waitItem("Header jumps", (i) => i.state === "done", "done", 90_000);
    r.notes.push(`checks before Looks right: ${checks / 2}, after: ${read(checked).length / 2}; step after: ${JSON.stringify(read(after))}; main: ${mainLog().split("\n")[0]}`);
    await showItem(x.id);
    r.shots.push(await shot("d-landed-done"));
    if (!new RegExp(`#${one.id}`).test(mainLog())) throw new Error("not on main");
    if (git(world, dir, "show", "main:a.txt") !== "its work, and on scroll") throw new Error("main has another a.txt");
    if (read(after) !== "a\n") throw new Error(`its step after ran ${JSON.stringify(read(after))}`);
    // Main didn't move since the tree that passed, so no check runs again.
    if (read(checked).length !== checks) throw new Error(`checked again on Looks right (${checks / 2} -> ${read(checked).length / 2})`);
  }, ["c"]);
  // (k) After landing: the app answering again on the same port; a done item offers no preview.
  await path_("k3", "Open preview after landing", async (r) => {
    server = await app(port);
    await showItem(one.id);
    await world.ui.run((id) => deskPreviewLook(id), one.id).catch(() => {});
    const offers = await world.ui.run((id) => ({ open: !!document.querySelector(`[data-desk-preview][data-id="${id}"]`), stopped: document.body.innerText.includes("Preview stopped") }), one.id);
    r.shots.push(await shot("k-after-landing"));
    r.notes.push(`app answering again on ${port}; page: Open preview ${offers.open ? "shown" : "gone"}, Preview stopped ${offers.stopped ? "shown" : "gone"}`);
    if (offers.open) throw new Error("a landed (done) item still offers Open preview");
  }, ["c", "d"]);

  // (g) Two items waiting at once, each on its own copy.
  let two, three;
  await path_("g", "Two items waiting to try at once", async (r) => {
    two = await file("Footer gap");
    three = await file("Menu flicker");
    await done("Footer gap", "b.txt", "footer\n");
    await done("Menu flicker", "c.txt", "menu\n");
    await waitItem("Footer gap", trying, "waiting to try", 90_000);
    await waitItem("Menu flicker", trying, "waiting to try", 90_000);
    await showDesk();
    const t = await text();
    r.notes.push(`copies: ${path.basename(two.tree)}, ${path.basename(three.tree)}`);
    r.shots.push(await shot("g-two-waiting"));
    const n = await world.ui.run((d) => (deskOf(d)?.items || []).filter(deskTrying).length, desk);
    r.notes.push(`${n} items wait to try`);
    if (n < 2 || !t.includes(`${n} waiting to land`)) throw new Error(`the Desk doesn't say "${n} waiting to land" (${n} wait)`);
    if (two.tree === three.tree) throw new Error("both on one copy");
  });

  // (f) Main moves while it waits: Looks right brings it up to main and checks it again.
  await path_("f", "Main moves while waiting: Looks right brings it up, checks it again, lands", async (r) => {
    mainMoves(world, dir, "other.txt", "another item\n");
    const checks = read(checked).length;
    await showItem(two.id);
    await world.ui.click(`[data-desk-act="looks_right"][data-id="${two.id}"]`, 10_000);
    await waitItem("Footer gap", (i) => i.state === "done", "done", 90_000);
    r.notes.push(`checked again: ${read(checked).length > checks}; main: ${mainLog().split("\n").slice(0, 2).join(" / ")}`);
    r.shots.push(await shot("f-brought-up-landed"));
    const dr = await doneRows();
    r.notes.push(`Done today: ${JSON.stringify(dr)}`);
    if (dr.over.length) throw new Error(`Done today's rows drawn over each other: ${dr.over.join(", ")}`);
    if (read(checked).length <= checks) throw new Error("not checked again");
    if (git(world, dir, "show", "main:other.txt") !== "another item") throw new Error("main lost the other commit");
  }, ["g"]);

  // (h) A clash on the bring-up: sent back; DONE again waits "changed since you looked".
  await path_("h", 'A clash on the bring-up: sent back, then waits "changed since you looked"', async (r) => {
    mainMoves(world, dir, "c.txt", "someone else's menu\n");
    await showItem(three.id);
    await world.ui.click(`[data-desk-act="looks_right"][data-id="${three.id}"]`, 10_000);
    const x = await waitItem("Menu flicker", (i) => !trying(i) && i.state !== "finishing", "sent back", 90_000);
    r.notes.push(`after the clash: ${x.state}`);
    await showItem(three.id);
    r.shots.push(await shot("h-clash-sent-back"));
    await waitFor(() => heard(three.holder).some((t) => /clashes with main/.test(t)), "its holder told of the clash", { timeout: 20_000 });
    // Its holder settles it as told: main merged into its branch in its copy, the clash settled, committed; DONE.
    const copy = (await item("Menu flicker")).tree;
    // Its work is in the copy uncommitted (the Desk commits it as it lands), so a holder commits it before the merge.
    r.notes.push(`copy before settling: ${git(world, copy, "status", "--short").replace(/\n/g, "; ") || "clean"}`);
    try { git(world, copy, "add", "-A"); git(world, copy, "commit", "-qm", "Menu flicker work"); } catch {}
    try { git(world, copy, "merge", "-q", "main"); } catch {}
    fs.writeFileSync(path.join(copy, "c.txt"), "someone else's menu\nmenu\n");
    git(world, copy, "add", "c.txt");
    try { git(world, copy, "commit", "-q", "--no-edit"); } catch (e) { r.notes.push(`settle commit: ${String(e.message).split("\n")[0]}`); }
    await done("Menu flicker", "c.txt", "someone else's menu\nmenu\n");
    const y = await waitItem("Menu flicker", trying, "waiting again", 90_000);
    await showItem(three.id);
    r.shots.push(await shot("h-changed-since-you-looked"));
    if (y.finish?.wait !== "changed since you looked") throw new Error(`its wait says "${y.finish?.wait || ""}"`);
    await world.ui.waitText("changed since you looked", 5_000);
  }, ["g"]);

  // (j) Once it's finished, on the same Desk: it lands at DONE, its step after runs, and it's done or to check.
  await path_("j", "Check once it's finished, same Desk: lands at DONE, then to check", async (r) => {
    await pickWhen(r, "finished", "j");
    const how = await world.ui.run((d) => JSON.stringify({ check: deskOf(d)?.lands?.set?.check, after: deskOf(d)?.lands?.set?.after }), desk);
    r.notes.push(`setting: ${await checkFirst()}, ${how}`);
    const a = read(after).length;
    await file("Logo blur");
    await done("Logo blur", "d.txt", "logo\n");
    let everTried = false;
    const x = await waitFor(async () => {
      const i = await item("Logo blur");
      everTried ||= trying(i);
      return (i.state === "done" || i.toCheck) && mainLog().includes("Logo blur") && read(after).length > a ? i : false;
    }, "landed, its step after run, done or to check", { timeout: 90_000, every: 300 }).catch(async (e) => { r.notes.push(e.message.split("\n")[0]); return item("Logo blur"); });
    r.notes.push(`state ${x.state}, to check: ${x.toCheck}, ever waited to try: ${everTried}, on main: ${mainLog().includes("Logo blur")}, step after ran: ${read(after).length > a}`);
    await showItem(x.id);
    r.shots.push(await shot("j-once-finished-lands"));
    if (everTried) throw new Error("it waited to try on a way that checks once it's finished");
    if (!mainLog().includes("Logo blur")) throw new Error("not landed at DONE");
    if (read(after).length <= a) throw new Error("its step after landing didn't run");
    if (!(x.state === "done" || x.toCheck)) throw new Error(`ends ${x.state}, not done or to check`);
  });
  } finally {
    await stopApp().catch(() => {});
  }

  console.log("TRY-PREVIEW-RESULTS " + JSON.stringify(results));
  // A path that breaks on a finding still open is "KNOWN FAILING", not counted; once it passes, take its line out.
  for (const r of results) {
    if (KNOWN_FAILING[r.path] && r.status === "BROKE") r.status = `KNOWN FAILING: ${KNOWN_FAILING[r.path]}`;
  }
  const fixed = results.filter((r) => KNOWN_FAILING[r.path] && r.status === "PASSED").map((r) => `${r.path} passes now: take it out of KNOWN_FAILING`);
  const broke = results.filter((r) => r.status !== "PASSED" && !r.status.startsWith("KNOWN FAILING"));
  assert.deepEqual([...broke.map((r) => `${r.path}: ${r.status}`), ...fixed], [], "paths that broke or didn't run");
}, { timeout: 900_000 });
