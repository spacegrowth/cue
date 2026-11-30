// Run: node tests/team.test.js  (a hosted lead's team in its chat: ui/team.js)
const assert = require("assert");
const fs = require("fs");
const vm = require("vm");

const esc = (s) => String(s ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const NOW = 1793984400000, M = 60000;
// Settings as config.rs effective gives them: Ask me before (one_way.rs view), nothing set, so the default.
const ONE_WAY = { set: {}, asked: [], default: ["main"], ask_default: ["main", "release", "data"], kinds: [["main", "Pushing to main", true], ["push", "Pushing any branch", true], ["release", "Releasing", true], ["deploy", "Deploying", false], ["data", "Deleting files", true], ["outside", "Files outside the project", false]].map(([key, label, offered]) => ({ key, label, offered, why: offered ? "" : "Cue can't check it" })) };
const world = { sessions: {}, items: [], settings: { project: { oneway: ONE_WAY } } };
const ctx = {
  esc,
  get state() { return { items: world.items, settings: world.settings }; },
  document: { addEventListener() {} },
  sessionOf: (sid) => world.sessions[sid] || null,
  now: () => NOW,
  verb: () => "Allow",
  plain: (s) => s,
  summary: (it) => it.cmd,
  inTerminal: (it) => it.kind === "terminal",
  tool: () => "bash",
  requestBody: (it) => `<body ${it.cmd}>`,
  decisionButtons: (it) => `<buttons ${it.id}>`,
  md: (s) => s,
  crewMode: () => "",
  // Ask me (every review waits under Ready) unless a test says Handle it.
  crewCommit: () => world.commit || "wait",
  ago: (ms) => `${Math.round((NOW - ms) / M)}m`,
  renderMain() {},
  toast() {},
  hhmm: (ms) => `T${Math.round((NOW - ms) / M)}`,
  addOn: {},
  answering: new Map(),
  firstLine: (s) => String(s ?? "").split("\n").find((l) => l.trim()) || "",
  questions: () => [],
};
vm.createContext(ctx);
// The ask's own reason comes from board.js, which this test doesn't load whole: its askWhy, as written there.
vm.runInContext(/^function askWhy\(it\) \{[\s\S]*?^\}/m.exec(fs.readFileSync(__dirname + "/../ui/board/board.js", "utf8"))[0], ctx);
// The ask-line readers team.js uses live in window.js (its ask lines section): loaded as written there.
const win = fs.readFileSync(__dirname + "/../ui/window.js", "utf8");
const askLines = win.slice(win.indexOf("// ---------- ask lines:"), win.indexOf("\n", win.indexOf("const askLnSaid")));
vm.runInContext(askLines.replace(/^(const|let) /gm, "var "), ctx);
// The real crewLastWords (chat/helpers.js, #1149): what a crew member said last, never Claude Code's "report was delivered" line.
vm.runInContext(/^const crewLastWords = [^\n]*$/m.exec(fs.readFileSync(__dirname + "/../ui/chat/helpers.js", "utf8"))[0].replace(/^const /, "var "), ctx);
vm.runInContext(fs.readFileSync(__dirname + "/../ui/team.js", "utf8").replace(/^(const|let) /gm, "var "), ctx);
vm.runInContext(fs.readFileSync(__dirname + "/../ui/team_page.js", "utf8").replace(/^(const|let) /gm, "var "), ctx);
vm.runInContext(fs.readFileSync(__dirname + "/../ui/team_bar.js", "utf8").replace(/^(const|let) /gm, "var "), ctx);
vm.runInContext(fs.readFileSync(__dirname + "/../ui/agents.js", "utf8").replace(/^(const|let) /gm, "var "), ctx);
ctx.bgIcon = () => "<i></i>";
ctx.isBash = () => true;

const mate = (name, state, o = {}) => ({ call: `call-${name}`, agent_id: `id-${name}`, name, state, started_ms: NOW - 9 * M, files: [], ...o });
world.sessions.L = { session_id: "L", team: [
  mate("hub", "working", { step: "Running: cargo test" }),
  mate("rows", "working", { step: "Editing teamcard.js", files: ["ui/teamcard.js", "ui/core.js", "ui/x.js"], via_shell: ["ui/x.js"] }),
  mate("skill", "done", { ended_ms: NOW - 2 * M, summary: "team skill written, 12 tests pass", stat: "2 files +140 −0", files: ["skills/team/SKILL.md", "skills/team/review.md"] }),
  mate("handoff", "reviewed", { findings: ["1. hub/handoff.rs:40 — should-fix — the list is cut at 8", "2. ui/core.js:212 — note — commit after rows"], recommendation: "commit", stat: "3 files +88 −12", also: ["rows"] }),
  mate("gone", "committed", { ended_ms: NOW - 10 * M }),
  mate("old", "committed", { ended_ms: NOW - 61 * M }),
  mate("away", "aside"),
] };
world.items = [{ id: "a1", session_id: "L", kind: "permission", agent_id: "id-hub", agent_name: "hub", cmd: "cargo test --features ext" }];

// ---- the title line: who needs you; the tray on the box ----
let chips = ctx.mateChips("L");
assert.match(chips, /data-big="a1"><span class="tm-n">hub<\/span> <span class="tm-sub">· needs you/, "a chip for the crew member that asks, opening its ask");
assert.doesNotMatch(chips, /data-mt-open/, "the crew opens from its tray, not the title");
assert.equal(ctx.mateChips("nobody"), "");

// ---- in the agents list (agents.js crewAgentsOf, team.js crewRow): one row each, as any agent's ----
const crewRows = () => ctx.crewAgentsOf("L", []).map((x) => ctx.crewRow("L", x));
const crewRowOf = (name) => { const x = ctx.crewAgentsOf("L", []).find((y) => y.name === name); return x ? ctx.crewRow("L", x) : ""; };
const names = ctx.crewAgentsOf("L", []).map((x) => `${x.name}:${x.state}`);
assert.deepEqual(names, ["hub:needs", "rows:working", "skill:done", "handoff:ready", "gone:done"], "every member still in play, and one committed in the last hour; not an older one, not one set aside");
assert.equal(ctx.crewAgentsOf("L", [], true).length, 7, "the Agents tab: every member");
for (const r of crewRows()) {
  assert.doesNotMatch(r, /title="/, "no hover text");
  assert.doesNotMatch(r, /border-left|left:/, "no stripes");
  assert.match(r, /<span class="bg-meta">· crew · /, "its kind in grey, plain");
}
// hub asks: what it asks in one grey line under it, Deny and Allow on the row, a click on it opens its ask.
let r = crewRowOf("hub");
assert.match(r, /role="button" data-big="a1">.*<span class="bg-name">hub<\/span><span class="bg-meta">· crew · <span class="ag-need">needs you<\/span><\/span>/s);
assert.match(r, /<span class="bg-tail ag-sl">Allow <span class="mono">cargo test --features ext<\/span><\/span><span class="ag-acts"><button class="btn small deny" data-act="deny" data-id="a1">Deny<\/button><button class="btn small primary" data-act="allow" data-id="a1">Allow<\/button><\/span>/);
// rows works: one line, how long in grey and its live dot (no step under it); the row and its › open its own view, as
// every agent's do (no menu).
r = crewRowOf("rows");
assert.match(r, /data-helper="L\|id-rows">.*· crew · 9m<\/span><span class="dot-live "><\/span><button class="ag-chev" data-helper="L\|id-rows" aria-label="Open rows">›<\/button><\/div>/s);
assert.doesNotMatch(r, /data-mt-more/);
// handoff is reviewed: its review says commit but lists a should-fix, so it goes back: "2 findings · round 1"; a click
// opens them (no button on the row: Send fixes is in its findings).
r = crewRowOf("handoff");
assert.match(r, /data-mt-fx="L\|id-handoff">.*· crew · 2 findings · round 1<\/span>(?![^]*data-mt-act="fixes")/s);
assert.doesNotMatch(r, /mt-fx"|<ol/, "its findings folded until you click it");
ctx.mateFxOpen.set("L", "L|id-handoff");
r = crewRowOf("handoff");
assert.match(r, /<div class="ag-w open"/);
assert.match(r, /<ol class="mt-fx"><li><code>hub\/handoff\.rs:40<\/code> the list is cut at 8 <em>should fix<\/em><\/li><li><code>ui\/core\.js:212<\/code> commit after rows <em>note<\/em><\/li><\/ol>/, "numbered findings: where in mono, its words, its kind");
assert.match(r, /<div class="ag-fx-acts">.*>Send fixes<.*>Commit<.*data-mt-act="aside"[^>]*>Set aside</s);
ctx.mateFxOpen.clear();
// A clean review: Commit.
world.sessions.L.team.find((t) => t.name === "handoff").findings = [];
world.sessions.L.team.find((t) => t.name === "handoff").also = [];
assert.match(crewRowOf("handoff"), /· crew · clean review<\/span>(?![^]*data-mt-act="commit")/s);
// › opens its menu under its row: its steps, Diff, what it was asked, and Stop while it works.
ctx.mateMenu = "L|id-rows";
assert.match(crewRowOf("rows"), /mt-menu" data-mt-menu="L\|id-rows"><button data-helper="L\|id-rows">Its steps<\/button><button data-mt-act="diff"[^>]*>Diff<\/button><button data-mt-asked="L\|id-rows">What it was asked<\/button><button data-mt-act="stop" data-mt-sid="L" data-mt-agent="id-rows">Stop<\/button><\/div>/);
ctx.mateMenu = null;

// ---- asks titled with the teammate ----
assert.equal(ctx.mateOfAsk(world.items[0]), "hub");
assert.equal(ctx.mateTitle(world.items[0]), `<span class="mt-of">› <b>hub</b></span>`);
assert.equal(ctx.mateTitle({ session_id: "L", agent_id: "" }), "", "the lead's own ask: just its name");
assert.equal(ctx.mateTitle({ session_id: "L", agent_id: "someone-else" }), "", "an agent not in its team");

console.log("team ok");

// ---- Cue's own words to a lead, and a review's one line: every case both windows are held to ----
const cases = JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "fixtures/crew-review.json"), "utf8"));
for (const c of cases.said) {
  const got = ctx.cueSaid(c.text);
  if (c.words === null) assert.equal(got, null, `yours, not Cue's: ${c.text}`);
  else assert.deepEqual([got?.words, got?.name, got?.review], [c.words, c.name, c.review], c.text);
}
assert.match(ctx.cueSaid("Review your teammate docs's work with a fork").html, /Cue asked for <b>docs<\/b>'s review/, "the name in bold");
assert.equal(ctx.cueSaid("Review your teammate <img>'s work with a fork").html.includes("<img>"), false, "a name is escaped");
assert.match(ctx.cueSaid("Review your teammate docs's work with a fresh agent").html, /Cue asked for <b>docs<\/b>'s review/, "today's ask folds too");
// Drawn as the family's card (#501): Cue and CREW in its head, its words without "Cue", when it went in its foot, the
// exact text behind "+ What Cue sent", opened under the words.
ctx.openAsks = new Set();
const said = ctx.cueSaid("Review your teammate docs's work with a fork");
const bubble = ctx.cueSaidLine(said, "L:1", "Review your teammate docs's work with a fork", "2m ago");
assert.match(bubble, /^<div class="mg cue-you"><div class="mg-h"><span class="mg-who">Cue<\/span><span class="mg-tag">Crew<\/span><\/div><div class="mg-t">Asked for <b>docs<\/b>'s review<\/div><div class="mg-f"><span class="mg-st">2m ago<\/span><span class="mg-acts"><button class="mg-lk" data-ask-open="L:1" aria-expanded="false">\+ What Cue sent<\/button><\/span><\/div><\/div>$/);
ctx.openAsks.add("L:1");
assert.match(ctx.cueSaidLine(said, "L:1", "Review your teammate docs's work with a fork", "2m ago"), /<\/div><div class="mg-full">Review your teammate docs's work with a fork<\/div><div class="mg-f">.*− What Cue sent/, "opened: the text under its words");
assert.doesNotMatch(ctx.cueSaidLine({ html: "Cue will ask for <b>x</b>'s review" }, "", "", "waits"), /mg-lk/, "nothing sent yet: nothing to unfold");
for (const c of cases.reviews) assert.deepEqual(ctx.reviewSays(c.text), { verdict: c.verdict, counts: c.counts }, c.text);
for (const c of cases.lines) {
  const p = ctx.reviewLineParts(c.team, "docs", c.text);
  assert.deepEqual([p.words, p.button || null, p.open], [c.words, c.button, c.open], c.about);
}
for (const c of cases.replies) {
  const got = ctx.reviewReplies(c.chat, (name) => c.member?.name === name ? c.member.review : "");
  assert.deepEqual(Object.fromEntries([...got].map(([k, v]) => [String(k), v])), c.reviews, c.about);
}
// A review request's bubble folds the lead's review under its own line (the review isn't a message of its own).
world.sessions.L.team.push({ call: "c9", agent_id: "id-docs", name: "docs", state: "reviewed", findings: ["1. d.md:1 — note — fine"], recommendation: "commit", review: "1. d.md:1 — note — fine\nRecommendation: commit" });
const folded = ctx.cueSaidLine(ctx.cueSaid("Review your teammate docs's work with a fork"), "L:1", "Review your teammate docs's work with a fork", "2m ago", { name: "docs", text: "1. d.md:1 — note — fine\nRecommendation: commit", team: world.sessions.L.team });
// Its review behind its own fold in the card's foot (#501): after What Cue sent, labelled with the review's one line,
// closed till opened; opened, the review's whole text under the words, the fold marked "−".
assert.match(folded, /<button class="mg-lk" data-ask-open="L:1" aria-expanded="true">− What Cue sent<\/button><button class="mg-lk" data-ask-open="L:1:review" aria-expanded="false">\+ docs reviewed: commit · 1 note<\/button>/, "the review behind its one line");
assert.equal((folded.match(/class="mg-full"/g) || []).length, 1, "closed: only what Cue sent is open");
assert.doesNotMatch(folded, /Recommendation: commit/, "closed: the review's text isn't shown");
ctx.openAsks.add("L:1:review");
const opened = ctx.cueSaidLine(ctx.cueSaid("Review your teammate docs's work with a fork"), "L:1", "Review your teammate docs's work with a fork", "2m ago", { name: "docs", text: "1. d.md:1 — note — fine\nRecommendation: commit", team: world.sessions.L.team });
assert.match(opened, /<div class="mg-full">1. d.md:1 — note — fine\nRecommendation: commit<\/div>/, "opened: the review's whole text");
assert.match(opened, /data-ask-open="L:1:review" aria-expanded="true">− docs reviewed: commit · 1 note</, "opened: its fold marked open");
assert.doesNotMatch(folded, /data-mt-act|data-crew-open|Open ›/, "no buttons in the chat: they're on its row");

// ---- a finished member whose files Cue never saw (shell commands outside the lead's folder); one the hub says needs you ----
// Its row in the lead's agents list (agents.js crewAgentsOf, team.js crewRow), and the state it's grouped by.
const rowIn = (sid, name) => { const x = ctx.crewAgentsOf(sid, []).find((y) => y.name === name); return x ? ctx.crewRow(sid, x) : ""; };
const statesIn = (sid) => Object.fromEntries(ctx.crewAgentsOf(sid, []).map((x) => [x.name, x.state]));
{
  world.sessions.U = { session_id: "U", team: [
    { call: "c-u1", agent_id: "u1", name: "board", state: "reviewed", recommendation: "commit", started_ms: NOW - 9 * M, files: [] },
    { call: "c-u2", agent_id: "u2", name: "mock", state: "done", started_ms: NOW - 9 * M, ended_ms: NOW - M, files: [] },
    { call: "c-u3", agent_id: "u3", name: "fixer", state: "reviewed", recommendation: "send fixes", findings: ["1. a — should-fix — b"], started_ms: NOW - 9 * M, files: [] },
    { call: "c-u4", agent_id: "u4", name: "quiet", state: "stopped", started_ms: NOW - 9 * M, files: [] },
    { call: "c-u5", agent_id: "u5", name: "lint", state: "done", started_ms: NOW - 9 * M, files: ["a.js"], stat: "1 file +2 −0", needs: "Its lead didn't say it committed it" },
  ] };
  // Files Cue never saw alone don't wait on you (Cue handles them): done, no line.
  world.sessions.V = { session_id: "V", team: [{ call: "c-v", agent_id: "v1", name: "solo", state: "done", started_ms: NOW - 9 * M, files: [] }] };
  assert.deepEqual(statesIn("V"), { solo: "done" }, "files unknown: not waiting on you");
  assert.deepEqual(ctx.mateWaits("V"), []);
  assert.equal(ctx.crewWaitLine("V"), "");
  delete world.sessions.V;
  assert.deepEqual(statesIn("U"), { board: "ready", mock: "done", fixer: "ready", quiet: "stopped", lint: "needs" });
  assert.match(rowIn("U", "board"), /· crew · clean review · files Cue doesn't know<\/span><span class="ag-acts"><span class="ag-fx-lk">Review<\/span><\/span><button class="ag-chev/, "reviewed, files unknown: it says so on its one line; its Commit (its lead commits them) is in its review");
  assert.match(rowIn("U", "mock"), /· crew · [^<]* · Cue doesn't know which files it changed: Commit asks its lead to commit them<\/span><span class="ag-acts"><button class="mt-lk "[^>]*data-mt-act="commit"[^>]*>Commit</, "done, files unknown: Commit, not Diff");
  assert.doesNotMatch(rowIn("U", "mock"), /data-mt-act="diff"/);
  assert.match(rowIn("U", "fixer"), /· crew · 1 finding · round 1<\/span>/, "its review asks for fixes: a click opens them, Send fixes inside");
  assert.equal((rowIn("U", "fixer").match(/data-mt-act=/g) || []).length, 0, "no button on its row");
  assert.doesNotMatch(rowIn("U", "quiet"), /data-mt-act=/, "stopped having written nothing: no button (Cue clears it)");
  assert.match(rowIn("U", "lint"), /class="stx-line bg-row ag-row ag-two need"[^]*>lint<\/span><span class="bg-meta">· crew · <span class="ag-need">needs you<\/span><\/span><span class="bg-tail ag-sl">Its lead didn't say it committed it<\/span>/, "the hub's needs: needs you, what it needs under it");
  assert.match(rowIn("U", "lint"), /data-mt-act="diff"[^>]*>Diff</, "its files known: Diff");
  assert.doesNotMatch(ctx.crewAgentsOf("U", []).map((x) => ctx.crewRow("U", x)).join(""), /aside/i, "no Set aside on any row (only in a review opened)");
  delete world.sessions.U;
}

// ---- what Cue does for a member that waits on its lead: on the member's row, never in the chat ----
{
  world.sessions.W = { session_id: "W", team: [
    { call: "c-w1", agent_id: "w1", name: "queue", state: "queued", started_ms: NOW - 9 * M, ended_ms: NOW - M, files: ["a.js"] },
    { call: "c-w2", agent_id: "w2", name: "board", state: "reviewed", recommendation: "commit", commit_wait_ms: NOW - M, started_ms: NOW - 9 * M, files: [] },
    { call: "c-w3", agent_id: "w3", name: "site", state: "done", commit_asked_ms: NOW - M, started_ms: NOW - 9 * M, ended_ms: NOW - 2 * M, files: [] },
    { call: "c-w4", agent_id: "w4", name: "lost", state: "done", step: "Its review didn't come back", summary: "Board columns", started_ms: NOW - 9 * M, ended_ms: NOW - 2 * M, files: [] },
    { call: "c-w5", agent_id: "w5", name: "notes", state: "reviewed", recommendation: "commit", findings: ["1. a.md:1 — note — verified fine"], started_ms: NOW - 9 * M, files: ["a.md"] },
  ] };
  assert.match(rowIn("W", "queue"), / · review waits for the lead<\/span><span class="ag-acts"><button class="mt-lk" data-act="unqueue-review" data-exec="team:W:w1">Skip<\/button><\/span>/, "a queued review: its row says it waits, with Skip");
  assert.match(rowIn("W", "board"), / · Cue asks its lead to commit it when it's free<\/span><button class="ag-chev/, "a commit ask waiting for the lead: said on its row, no button");
  assert.match(rowIn("W", "site"), / · its lead commits it<\/span><button class="ag-chev/, "asked: its lead commits it");
  // Waiting on the lead is in play (listed with the ones at work), not on you; but nothing of its own runs: no live dot.
  const st = statesIn("W");
  assert.deepEqual([st.queue, st.board, st.site], ["working", "working", "working"], "all three wait on the lead, not on you");
  for (const n of ["queue", "board", "site"]) assert.doesNotMatch(rowIn("W", n), /dot-live/, `${n}: not at work itself, a still row`);
  assert.match(rowIn("W", "lost"), /<span class="bg-meta">· crew · [^<]* · Its review didn't come back · Board columns/, "a review that never came: its one line says so");
  assert.match(rowIn("W", "notes"), /· crew · 1 note<\/span>/, "a commit with only a note: a click opens it, Commit inside");
  assert.deepEqual(ctx.mateWaits("W").map((t) => t.name), ["notes"], "only the reviewed one Cue isn't committing waits on you");
  delete world.sessions.W;
}

// ---- fixes kept for a busy lead (hub/team/mod.rs send_fixes): it waits on the lead, not at work, not on you ----
{
  world.sessions.K = { session_id: "K", team: [
    { call: "c-k1", agent_id: "k1", name: "ops", state: "reviewed", recommendation: "send fixes", findings: ["1. a.js:1 — should-fix — x"], fixes_kept_ms: NOW - M, fix_rounds: 1, step: "Fixes go to its lead when its turn ends", started_ms: NOW - 9 * M, ended_ms: NOW - 2 * M, files: ["a.js"] },
    { call: "c-k2", agent_id: "k2", name: "docs", state: "queued", started_ms: NOW - 9 * M, ended_ms: NOW - M, files: ["b.md"] },
  ] };
  assert.notEqual(statesIn("K").ops, "ready", "kept fixes: not ready for you");
  assert.match(rowIn("K", "ops"), / · its fixes go to its lead when its turn ends<\/span>/, "its one line says its fixes wait for the lead");
  assert.doesNotMatch(rowIn("K", "ops") + rowIn("K", "docs"), /dot-live/, "neither at work: still rows");
  assert.equal(ctx.crewWaitLine("K"), "", "neither at work nor waiting on you: no 'Crew working', no 'Waiting on you'");
  assert.deepEqual(ctx.mateWaits("K").map((t) => t.name), []);
  delete world.sessions.K;
}

// ---- Handle it, the goal, and the crew's decisions and steps (crewGoalHtml, crewLogHtml) ----
{
  world.commit = "auto";
  world.sessions.H = { session_id: "H", project: "api", crew_job: "Rate limits on the public API, per key", team: [
    mate("auth", "reviewed", { recommendation: "send fixes", findings: ["1. a.rs:1 — should-fix — x"], files: ["a.rs"] }),
    mate("docs", "reviewed", { recommendation: "commit", files: ["d.md"], review: "1. d.md:1 — note — fine\nRecommendation: commit" }),
    mate("keys", "reviewed", { recommendation: "send fixes", findings: ["1. k.rs:1 — should-fix — y"], fix_rounds: 1, files: ["k.rs"] }),
  ], crew_log: [
    { id: "d1-0", at_ms: NOW - 40 * M, who: "lead", kind: "split", what: "Split the job into 3: auth, docs, keys", why: "", one_way: false, sha: "", back: "" },
    { id: "d2-0", at_ms: NOW - 4 * M, who: "docs", kind: "commit", what: "Reviewed: 1 note, left as is. Committed to `crew/docs`", why: "", one_way: false, sha: "3f2a1c", back: "" },
    { id: "d3-0", at_ms: NOW - M, who: "lead", kind: "merge", what: "Merged auth into main", why: "you said yes", one_way: true, sha: "", back: "" },
    { id: "d4-0", at_ms: NOW - 2 * M, who: "keys", kind: "hold", what: "Held until auth lands", why: "", one_way: false, sha: "", back: "asked" },
    { id: "d5-0", at_ms: NOW - 20 * M, who: "lead", kind: "decided", what: "Kept per-key limits over per-IP", why: "keys are what the docs promise", one_way: false, sha: "", back: "" },
  ] };
  // The goal (on the crew's page, team_page.js) and the decisions and steps (crewLogHtml); each member's row in the list.
  const tray = () => ctx.crewGoalHtml("H", ctx.crewHandles("H")) + ctx.crewLogHtml("H");
  let d = tray();
  const rows = () => ctx.crewAgentsOf("H", []).map((x) => ctx.crewRow("H", x)).join("");
  assert.match(d, /<div class="crew-goal"><div class="cg-box"><div class="cg-l">The job<\/div><div class="cg-t">Rate limits on the public API, per key<\/div>.*May do alone<\/div><div class="cg-t">Review, send fixes, commit to crew\/ branches<\/div>/s, "the goal on top: the job, and what Cue may do alone");
  assert.doesNotMatch(rows(), /data-mt-act="fixes" data-mt-sid="H" data-mt-agent="id-auth"|data-mt-act="commit" data-mt-sid="H" data-mt-agent="id-docs"/, "Handle it: no Send fixes or Commit for the ones Cue handles");
  assert.deepEqual(statesIn("H"), { auth: "working", docs: "working", keys: "ready" }, "Cue settles auth and docs; keys is left to you");
  assert.match(rowIn("H", "keys"), /· crew · 1 finding · round 2<\/span>/, "out of fix rounds: it waits on you, its findings a click away");
  assert.match(rowIn("H", "auth"), /· crew · reviewed · Cue sends its fixes back<\/span>/, "Cue handles auth: one line");
  assert.match(rowIn("H", "docs"), /· crew · reviewed · Cue commits it to its branch<\/span>/);
  assert.deepEqual(ctx.mateWaits("H").map((t) => t.name), ["keys"], "only keys waits on you");
  assert.match(d, /Asks you first<\/div><div class="cg-t">Pushing to main, real choices<\/div>/, "asks first: its project's one-way kinds (never set: the default)");
  assert.match(d, /Decisions and steps · 5<\/div><div class="cd-row[^"]*"[^>]*><b class="cd-who">lead<\/b><span class="cd-what">Merged auth into main <span class="cd-why">· you said yes<\/span><\/span><span class="cd-at">1m<\/span><span class="cd-one">one-way ·<\/span><button class="mt-lk" data-act="crew-back" data-sid="H" data-id="d3-0">Make a revert<\/button>/, "newest first; one-way offers a revert");
  assert.match(d, /Committed to <code>crew\/docs<\/code><\/span><span class="cd-at">4m<\/span><button class="mt-lk" data-act="crew-back" data-sid="H" data-id="d2-0">Undo this<\/button>/, "code in backticks; Undo this");
  assert.match(d, /<div class="cd-row  step  can"[^>]*><b class="cd-who">keys<\/b><span class="cd-what">Held until auth lands<\/span><span class="cd-at">2m<\/span><\/div>/, "activity: a quiet step, no Undo (an old log's \"asked\" too)");
  assert.match(d, /<div class="cd-row  step  "[^>]*><b class="cd-who">lead<\/b><span class="cd-what">Split the job into 3: auth, docs, keys<\/span><span class="cd-at">40m<\/span><\/div>/, "a teammate started: a step");
  assert.match(d, /<div class="cd-row  kinded  "[^>]*><b class="cd-who">lead<\/b><span class="cd-what">Kept per-key limits over per-IP <span class="cd-why">· keys are what the docs promise<\/span><\/span><span class="cd-at">20m<\/span><button class="mt-lk" data-act="crew-back" data-sid="H" data-id="d5-0">Undo this<\/button>/, "a judgment call: Undo this");
  assert.equal((d.match(/data-act="crew-back"/g) || []).length, 3, "Undo only on the commit, the merge and the call");
  // On the crew's page: what can be undone is a card saying what it is; activity a quiet line.
  const big = (id) => ctx.crewLogRow("H", world.sessions.H.crew_log.find((x) => x.id === id), true);
  assert.match(big("d5-0"), /^<div class="cd-row big kinded  "[^>]*><span class="cd-kind">Decided<\/span><div class="cd-main"><div class="cd-what">Kept per-key limits over per-IP<\/div><div class="cd-sub"><span class="cd-tag">lead<\/span><span class="cd-why">keys are what the docs promise · 20m<\/span><\/div><\/div><button class="btn small cd-back"[^>]*>Undo this<\/button><\/div>$/);
  assert.match(big("d2-0"), /<span class="cd-kind">Committed<\/span>.*>Undo this<\/button>/);
  assert.equal(big("d1-0"), '<div class="cd-row big step  " data-key="cd:H|d1-0" ><span class="cd-who">lead</span><span class="cd-what">Split the job into 3: auth, docs, keys</span><span class="cd-why">40m</span></div>');
  // A project that counts a push of any branch and a deploy one-way, and one that counts nothing.
  world.settings.project.oneway = { ...ONE_WAY, set: { api: ["push", "deploy"] } };
  assert.match(tray(), /Asks you first<\/div><div class="cg-t">Pushing any branch, deploying, real choices</);
  world.settings.project.oneway = { ...ONE_WAY, set: { api: [] } };
  assert.match(tray(), /Asks you first<\/div><div class="cg-t">Real choices</);
  world.settings.project.oneway = ONE_WAY;
  assert.doesNotMatch(d, /data-crew-log="H\|d1-0"/, "the lead's line has no member to open");
  ctx.crewLogOpen.add("H|d2-0");
  d = tray();
  assert.match(d, /data-crew-log="H\|d2-0" aria-expanded="true">.*<div class="mt-under cd-under" data-mt-for="log:H\|d2-0"><div class="mt-review msg">1\. d\.md:1[^]*Committed <code>3f2a1c<\/code> · 1 file<\/span><button class="mt-lk "[^>]*data-mt-act="diff"/s, "opened: its review, its commit and Diff");
  ctx.crewBackAsked.add("H|d2-0");
  assert.match(tray(), /crew\/docs<\/code><\/span><span class="cd-at">4m<\/span><span class="cd-going">undoing…/, "just clicked: undoing… at once");
  world.commit = "wait";
  d = tray();
  assert.match(d, /May do alone<\/div><div class="cg-t">Nothing: it asks you first/, "Ask me: it does nothing alone");
  assert.deepEqual(statesIn("H"), { auth: "ready", docs: "ready", keys: "ready" }, "Ask me: every review waits on you");
  assert.match(rowIn("H", "auth"), /data-mt-fx="H\|id-auth">.*· crew · [^<]*<\/span>/s, "Ask me: Ready, its findings (with their buttons) a click away");
  assert.match(d, /Decisions and steps · 5/);
  delete world.commit;
  delete world.sessions.H;
}

// ---- the crew's page: what a lane says a member does now, and its meter (team_page.js crewNow) ----
{
  world.sessions.N = { session_id: "N", team: [
    mate("auth", "working", { step: "Running: npm run migrate", step_ms: NOW - 2 * M }),
    mate("api", "working", { step: "Running: npm test -- keys", step_ms: NOW - 3 * M }),
    mate("web", "working", { step: "Editing ui/keys/usage.tsx", step_ms: NOW - M }),
    mate("docs", "working", { fix_rounds: 1, step: "Editing docs/limits.md", findings: ["1. docs/limits.md:12 — should-fix — Retry-After is in seconds, not ms", "2. docs/limits.md:30 — note — link the Keys page"] }),
    mate("cli", "committed", { commit: "3f2a9c1e", recommendation: "commit", ended_ms: NOW - 6 * M }),
    mate("hub", "reviewed", { findings: ["1. a.rs:1 — note — fine"], recommendation: "commit" }),
    mate("quiet", "working", { step: "", step_ms: 0 }),
    mate("gone", "done", { summary: "Wrote it; 3 tests pass" }),
    mate("held", "done", { needs: "Its review didn't come back" }),
  ], crew_log: [
    { id: `d${NOW - 9 * M}-0`, at_ms: NOW - 6 * M, who: "cli", call: "call-cli", kind: "commit", what: "Reviewed: clean. Committed", head: "reviewed: clean", steps: ["committed `crew/cli`"] },
    { id: `d${NOW - 5 * M}-0`, at_ms: NOW - 4 * M, who: "docs", call: "call-docs", kind: "fixes", what: "Reviewed: 1 should-fix, 1 note. Sent the fix back", head: "reviewed: 1 should-fix, 1 note", steps: ["sent back", "left the note as is"] },
  ] };
  world.items.push({ id: "q1", session_id: "N", kind: "permission", agent_id: "id-auth", cmd: "npm run migrate" });
  ctx.verb = () => "wants to run";
  const at = (n) => ctx.crewNow("N", world.sessions.N.team.find((t) => t.name === n));
  const pick = (n) => { const x = at(n); return [x.now, x.sub, x.at, x.look, x.word]; };
  assert.deepEqual(pick("auth"), ["Wants to run `npm run migrate`", "", 0, "need", "needs you"], "asks you: what it wants, red at its stage; no context the data doesn't have");
  assert.equal(at("auth").ask, true);
  world.sessions.N.team[0].step = "Running: npm test";
  assert.equal(at("auth").sub, "Running `npm test`", "asks you while on another step: that step, in the same form as elsewhere");
  world.sessions.N.team[0].step = "Running: npm run migrate";
  assert.deepEqual(pick("api"), ["Running `npm test -- keys`", "on it since T3", 1, "now", "checking"], "a test run is checking");
  assert.deepEqual(pick("web"), ["Editing `ui/keys/usage.tsx`", "on it since T1", 0, "now", "working"], "an edit is working");
  const docs = at("docs");
  assert.deepEqual([docs.now, docs.at, docs.word, docs.fix], ["Fixing what review found", 3, "fixing", ["should-fix", "docs/limits.md:12 — Retry-After is in seconds, not ms"]], "sent back: fixing its first should-fix");
  assert.deepEqual(pick("cli"), ["Committed `crew/cli` 3f2a9c1", "review: clean · ended T6", 4, "done", "committed"], "committed: its branch from the log, its commit, when it ended");
  assert.deepEqual(pick("hub"), ["Reviewed: 1 note", "waits for you", 2, "done", "reviewed"], "reviewed: what it found, who it waits on");
  assert.deepEqual(pick("quiet"), ["Working", "", 0, "now", "working"], "no step yet: just working");
  assert.deepEqual(pick("gone"), ["Done", "Wrote it; 3 tests pass", 0, "done", "done"], "done: its last words");
  assert.deepEqual(pick("held"), ["Its review didn't come back", "", 0, "need", "needs you"], "needs you: what the hub says");
  // The meter: stages before its own done, its own as it is.
  assert.equal(ctx.crewMeter(docs), '<span class="cp-meter"><span class="cp-m" aria-hidden="true"><b class="done"></b><b class="done"></b><b class="done"></b><b class="now"></b><b class=""></b></span><span class="cp-ml">fixing</span></span>');
  const t = world.sessions.N.team.find((m) => m.name === "docs");
  // Its row in the page's list, two lines: its name, its stage in a word and meter, how long, its one action beside the
  // row (mateOneAct: Stop at work, Resume first when stuck, Skip while its review waits); then one sentence of what
  // matters now. The row is one button: it picks it (the left shows its brief, steps, review and files).
  t.asked = "Document the limits"; t.files = ["docs/limits.md"];
  const row = ctx.crewListRow("N", t), top = row.slice(0, row.indexOf("</button>"));
  assert.doesNotMatch(row, /title=/, "no hover text");
  assert.match(row, /^<div class="cp-card [^"]*" data-key="cpc:N\|id-docs"><button class="cp-row" data-key="cp:N\|id-docs" data-cp-mate="N\|id-docs" aria-pressed="false">/, "its row is the one button: it picks it");
  assert.equal((top.match(/<button/g) || []).length, 1, "nothing else to press in it");
  assert.match(row, /<span class="cp-l1"><span class="cp-nm">docs<\/span><span class="cp-meter">.*<span class="cp-ml">fixing<\/span><\/span><span class="cp-tm">9m<\/span><\/span><span class="cp-now ">Fixing what review found<\/span><\/button>/, "line 1: name, stage, time; line 2: what it's on");
  assert.doesNotMatch(row, /Document the limits|cp-parts|limits\.md/, "its brief, steps, review and files are on its page, not its row");
  assert.match(row, /<\/button><span class="cp-act"><button class="mt-lk " data-mt-act="stop" data-mt-sid="N" data-mt-agent="id-docs" >Stop<\/button><\/span><\/div>$/, "at work: Stop beside it");
  assert.match(ctx.crewListRow("N", { ...t, quiet: "stuck" }), /data-mt-act="resume"[^>]*>Resume<\/button><button[^>]*data-mt-act="stop"/, "stuck: Resume, then Stop");
  assert.match(ctx.crewListRow("N", { ...t, state: "queued" }), /<span class="cp-act"><button class="mt-lk" data-act="unqueue-review"[^>]*>Skip<\/button><\/span>/, "its review waiting: Skip");
  assert.match(ctx.crewListRow("N", { ...t, state: "reviewed", fix_rounds: 0, findings: ["1. a.js:1 — should-fix — x"] }), /<span class="cp-now ">1 should-fix · [^<]+<\/span>/, "reviewed: what it found, who settles it");
  assert.match(ctx.crewListRow("N", { ...t, state: "done", summary: "Limits documented" }), /<span class="cp-now ">Limits documented<\/span>/, "done: its last words");
  assert.match(ctx.crewListRow("N", world.sessions.N.team[0]), /class="cp-card  q /, "one that asks you is marked to show red");
  assert.match(ctx.crewListRow("N", world.sessions.N.team[0]), /<span class="cp-ml">needs you<\/span>/, "its word: needs you");
  world.items = world.items.filter((i) => i.id !== "q1");
  delete world.sessions.N;
}

// ---- the crew's page: the list in the crew's order, whatever each one's state; the finished ones folded at its end;
// Needs you: one list of every ask, in the bar's order ----
{
  world.sessions.P = { session_id: "P", state: "working", since_ms: NOW - M, harness: "claude", team: [
    mate("api", "working", { step: "Editing api.rs" }),
    mate("web", "reviewed", { findings: [], recommendation: "commit" }),
    mate("auth", "working", { step: "Editing auth.rs", needs: "Out of fix rounds" }),
    mate("docs", "committed", { ended_ms: NOW - 2 * M }),
    mate("spike", "aside"),
  ] };
  const keys = () => [...ctx.crewRowsHtml("P").matchAll(/class="cp-row" data-key="cp:P\|id-(\w+)"/g)].map((m) => m[1]);
  ctx.mateDoneOpen.delete("P");
  assert.deepEqual(keys(), ["api", "web", "auth"], "the crew's own order: auth, which needs you, isn't pulled to the top");
  assert.match(ctx.crewRowsHtml("P"), /data-mt-done="P" aria-expanded="false">2 done ›<\/button><\/div>$/, "committed and set aside folded into one line at the list's end");
  ctx.mateDoneOpen.add("P");
  assert.deepEqual(keys(), ["api", "web", "auth", "docs", "spike"], "unfolded: the finished ones under it, in their order");
  assert.match(ctx.crewRowsHtml("P"), /class="cp-card past  "/, "dimmed");
  ctx.mateDoneOpen.delete("P");
  // A change of state moves nothing.
  world.sessions.P.team[0].state = "reviewed";
  assert.deepEqual(keys(), ["api", "web", "auth"], "a row never moves for its state");
  // The list's line: what needs you first, in red; no time since it started.
  assert.match(ctx.crewStatusLine("P", 2), /The crew · 5<\/span><span class="cp-count"><span class="cp-q">2 need you<\/span> · 1 working · 1 committed<\/span>/);
  assert.doesNotMatch(ctx.crewStatusLine("P", 0), /need|since/);
  // Needs you (team_bar.js): one list of every ask, the lead's own first, then one-way, then the oldest; an add-on's
  // in the same shape, or (an older add-on) only its html, drawn whole on the Needs you page.
  world.items = [
    { id: "t1", kind: "permission", session_id: "P", agent_id: "id-api", cmd: "npm test", created_ms: NOW - 3 * M },
    { id: "l1", kind: "permission", session_id: "P", agent_id: "", cmd: "git status", created_ms: NOW - 1 * M },
    { id: "t2", kind: "permission", session_id: "P", agent_id: "id-web", cmd: "git push origin main", one_way: true, created_ms: NOW - 2 * M },
  ];
  ctx.addOn.crewPageNeeds = () => ({ items: [{ html: "<gate/>", at_ms: NOW - 10 * M }, { id: "g2", who: "loop", what: "waits before it acts", cmd: "deploy", buttons: "<b2/>", at_ms: NOW - 8 * M }], count: 2 });
  const asks = ctx.crewAsks("P");
  assert.deepEqual(asks.map((x) => x.key), ["a:l1", "a:t2", "x:0", "m:P|id-auth", "x:g2", "a:t1"], "the lead's own, one-way, then the oldest");
  assert.deepEqual(asks.map((x) => x.who), ["The lead", "web", "", "auth", "loop", "api"]);
  assert.equal(asks[1].one_way, true);
  assert.doesNotMatch(asks[1].buttons, /data-bar-key/, "a one-way ask takes no key");
  assert.match(asks[5].buttons, /data-bar-key="a"/, "Allow takes ⌘⇧A");
  assert.match(asks[2].buttons, /data-cp-all/, "an older add-on's row: Open › to its whole row");
  assert.equal(asks[3].what, "Out of fix rounds", "what the hub says it needs");
  assert.equal(ctx.crewBarShown("P").x.key, "a:l1");
  ctx.crewBarStep("P", 1);
  assert.equal(ctx.crewBarShown("P").x.key, "a:t2");
  world.items = world.items.filter((i) => i.id !== "l1");
  assert.equal(ctx.crewBarShown("P").x.key, "a:t2", "an ask going doesn't swap the one shown");
  world.items = world.items.filter((i) => i.id !== "t2");
  assert.equal(ctx.crewBarShown("P").x.key, "x:0", "the shown one answered: the one after it takes its place");
  world.items = [];
  ctx.addOn.crewPageNeeds = undefined;
  delete world.sessions.P;
}
