// Cue UI chat — background work: a session's agents, teammates and scripts, and their full views.
// ---------- background work: agents, teammates and scripts a session runs in the background ----------
// An agent (Claude Code's Agent tool, run in the background) runs inside its session's process, with no
// terminal and no way to message it: not a session, so no card of its own. A teammate is an agent started
// with a name that stays after its task. A script is a shell command run in the background. Each is one row
// (bgRow): in the list above the message box while it runs, so chatting on doesn't scroll it away; under
// the step that started it once it's over; and all of it in the session's Agents tab (background.js).
let helperView = null;          // { sid, id }: the agent whose full view fills the chat area (helperPane); id null: the newest still running, once its feed is in
const helpersOf = (sid) => stepFeeds.get(sid)?.helpers || [];
const helperRunning = (h) => !!h.running;
/** "1m 12s" of work: until it finished (an agent whose log ended without its notice: its last step), or so far. */
const helperSpan = (h) => { const ms = (h.finished_ms || (h.running === false && h.last_ms) || Date.now()) - h.started_ms; const m = Math.floor(ms / 60000), sec = Math.floor((ms % 60000) / 1000); return m ? `${m}m ${sec}s` : `${sec}s`; };
const helperModel = (h) => (h.model || "").replace(/^claude-/, "").replace(/-\d.*$/, "");
/** "12k tokens" an agent has used so far; "" until it has used any (a script uses none). */
const helperTokens = (n) => !(n > 0) ? "" : n < 1000 ? `${n} tokens` : n < 1e6 ? `${(n / 1000).toFixed(n < 10000 ? 1 : 0)}k tokens` : `${(n / 1e6).toFixed(1)}M tokens`;
/** Quiet (src-tauri/src/sessions/quiet.rs, as the feed judged it): stuck (nothing open, nothing said), shown amber
 *  with how long; or a long tool call open ("running npm test for 20m"), left to it. Minutes since it last did
 *  anything (a long run reads as its step: "Running: npm test for 20m"). */
const helperStuck = (h) => helperRunning(h) && !!h.stuck;
const helperMins = (h) => Math.max(1, Math.floor((Date.now() - (h.last_ms || h.started_ms)) / 60000));
const helperQuiet = (h) => `<span class="bg-quiet">quiet for ${helperMins(h)}m — looks stuck</span>`;
const helperLongRun = (h) => `${esc(h.quiet_what || "running a tool")} for ${helperMins(h)}m`;
/** The live dot: pulsing, or amber and still when it's quiet. */
const liveDot = (h) => `<span class="dot-live ${helperStuck(h) ? "stuck" : ""}"></span>`;
/** Where an agent's steps end and its reply begins: a finished one's last words are its reply. */
const helperTail = (h) => { let end = h.items.length; if (!helperRunning(h)) while (end && h.items[end - 1].t === "say") end--; return end; };
/** A finished agent's reply, into the session's message box (after what's typed there): nothing is sent,
 *  the text is in the box for you to send. Closes the agent's view. */
function helperReplyToBox(sid, id) {
  const h = helpersOf(sid).find((x) => x.id === id);
  if (!h || helperRunning(h) || h.script) return;
  const reply = h.items.slice(helperTail(h)).map((x) => x.text).join("\n\n").trim();
  if (!reply) return;
  const key = `s:${sid}`, d = draft(key);
  const text = `From the ${h.kind || "agent"} agent (${h.desc}):\n\n${reply}`;
  d.text = d.text.trim() ? `${d.text.replace(/\s+$/, "")}\n\n${text}` : text;
  saveDrafts();
  closeHelperView();
  focusComposer();
}
/** Back from an agent's or script's full view (‹ Back, Esc, "Put reply in the box"): the chat again, at its
 *  end (the newest message), not wherever a fresh chat element happens to start. The draw lands it there
 *  (`chatToEnd`, the path a newly opened chat takes in app/render.js renderMain), then it's pinned again a frame
 *  later and once more when settled: whatever grows after the draw (the box growing to a draft, an image,
 *  a table laid out late) would otherwise leave the end just out of view. */
let chatToEnd = false;    // the next chat draw lands at its end; app/render.js renderMain consumes it
function closeHelperView() {
  helperView = null;
  drawAtChatEnd();
}
/** Draw, landing the chat at its end (and keeping it there while what's below settles). Also after you
 *  send: your message is the newest, wherever you had scrolled to. */
function drawAtChatEnd() {
  chatToEnd = true;
  renderMain();
  chatToEnd = false;
  boxStickToEnd(document.querySelector("[data-chat]"));
}
/** The agent whose full view is open in this session's chat area, if it's still in the feed. Opening
 *  another session's chat ends the view: coming back lands in the chat, not the agent. */
function helperViewed(sid) {
  if (!helperView) return null;
  if (helperView.sid !== sid) { helperView = null; return null; }
  if (!helperView.id) {
    const newest = helpersOf(sid).filter(helperRunning).sort((a, b) => b.started_ms - a.started_ms)[0];
    if (newest) helperView.id = newest.id;
    else if (stepFeeds.has(sid)) helperView = null;   // nothing running any more: the chat
    if (!newest) return null;
  }
  // Not in the live feed: an earlier one opened from the Agents tab, once it's read.
  if (helperView.id === CUE_INSTALL_ID) return cueInstallHelper(true);
  return helpersOf(sid).find((h) => h.id === helperView.id) || bgFull(sid, helperView.id, helperView.from);
}
/** The line Claude Code ends a background command's output file on: "[exited with code N]", or
 *  "[killed]" when it was stopped. */
const SCRIPT_END = /^\[(exited with code -?\d+|killed)\]$/;
/** A script's newest line that says something (not its end line). */
const scriptTail = (h) => [...(h.output || [])].reverse().map((l) => l.trim()).find((l) => l && !SCRIPT_END.test(l)) || "";
/** How a script ended, in a word; "" while it runs. */
const scriptEnd = (h) => helperRunning(h) ? "" : h.stopped ? "stopped" : h.failed ? "failed" : "finished";
/** Its mark, from the step lines' vocabulary: a script $ on dark (as "Ran"), an agent A on moss, a teammate a
 *  person in a ring. */
const PERSON_ICON = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="8" r="4"/><path d="M4 21c1.5-4 4.5-6 8-6s6.5 2 8 6"/></svg>`;
const bgIcon = (h) => h.cue ? `<i class="stx-ic k-cue">C</i>` : h.script ? `<i class="stx-ic k-run">$</i>` : h.teammate ? `<i class="stx-ic k-team">${PERSON_ICON}</i>` : `<i class="stx-ic k-bgagent">A</i>`;
/** What it goes by: a teammate its name; an agent or a script the task it was given. */
const bgName = (h) => (h.teammate && h.name) || h.desc || h.kind || "agent";
/** The newest thing it did, in a few words: a script's last line, an agent's last step (else the first line of what it said). */
function bgLatest(h) {
  if (h.latest != null) return h.latest;   // an earlier one from the session's history comes with it said
  if (h.script) return scriptTail(h);
  const x = h.items.at(-1);
  return !x ? "" : x.t === "step" ? `${x.verb} ${x.subject || ""}`.trim() : String(x.text || "").split("\n")[0];
}
/** A past moment as a clock time, "2:41pm"; with its weekday this week ("Fri 2:41pm"), else its date ("Oct 29 2:41pm"). */
function bgClock(ms) {
  const d = new Date(ms), h = d.getHours() % 12 || 12, ap = d.getHours() < 12 ? "am" : "pm";
  const t = `${h}:${String(d.getMinutes()).padStart(2, "0")}${ap}`;
  if (d.toDateString() === new Date().toDateString()) return t;
  return `${d.toLocaleDateString(undefined, now() - ms < 6 * 86400000 ? { weekday: "short" } : { month: "short", day: "numeric" })} ${t}`;
}
/** One piece of background work as one row, drawn like a step line. An agent or a teammate is an agent's row
 *  (agents.js agentRow); a script: its mark, what it ran, how long (or how it ended) in grey, the live dot (amber,
 *  with how long it's been quiet), and its newest line in grey at the right. A click opens it in full. `times`:
 *  when it started, when it ended, and how long it took. */
function bgRow(sid, h, times = false) {
  if (!h.script) return agentRow(helperAgent(sid, h), times);
  const running = helperRunning(h), end = scriptEnd(h);
  const span = running ? `<span data-helper-span="${h.started_ms}">${helperSpan(h)}</span>` : helperSpan(h);
  const endWord = end === "failed" ? `<span class="bad">failed</span>` : end;
  const when = !times
    ? (running ? span : `${endWord} · ${span}`)
    : `started ${bgClock(h.started_ms)} · ${running ? `running ${span}` : `${endWord} ${bgClock(h.finished_ms || h.last_ms || h.started_ms)} · took ${span}`}`;
  return `<button class="stx-line bg-row ${end === "failed" ? "bad" : ""}" data-key="h:${esc(h.id)}" data-helper="${esc(`${sid}|${h.id}`)}">${bgIcon(h)}<span class="bg-name">${esc(bgName(h))}</span><span class="bg-meta">${times || end === "failed" ? "" : "· script "}· ${when}${helperStuck(h) ? ` · ${helperQuiet(h)}` : ""}</span>${running ? liveDot(h) : ""}<span class="bg-tail">${esc(bgLatest(h))}</span><span class="stx-chev">›</span></button>`;
}

// ---------- what still runs once a session's turn is over (#867): its scripts, its agents, Cue's own update ----------
/** A session's background work as its card and Desk row count it: `scripts` running, `agents` running (the
 *  backend's `background`, every running helper in its feed, teammates too (steps running_background), less its
 *  scripts and its crew at work, who have their own rows), and `failed`: a script of
 *  it that failed since its turn ended (`task_failed_ms`, kept by Cue till its next turn starts). */
function bgCounts(s) {
  if (!s) return { scripts: 0, agents: 0, failed: false };
  const scripts = +s.scripts || 0;
  const crew = (s.team || []).filter((t) => t.agent_id && (t.state === "working" || t.state === "reviewing")).length;
  // At its prompt waiting on its own agents ("agent", `helpers`): those count whatever `background` says (#1867).
  // Cue reads `background` as 0 for a session it hosts but doesn't see running from here (on another machine, before
  // it's picked up again), while `helpers` still has them at work: the session fell under Idle with its crew busy.
  const waitedOn = s.state === "agent" ? Math.max(0, (+s.helpers || 0) - crew) : 0;
  const agents = Math.max(waitedOn, s.background != null ? Math.max(0, (+s.background || 0) - scripts - crew) : 0);
  const failed = !!s.task_failed_ms && s.state !== "working" && (!s.since_ms || s.task_failed_ms >= s.since_ms);
  return { scripts, agents, failed };
}
/** How many of session `s`'s crew and own agents are at work while its turn is over (#1867): its crew members at work
 *  or in review, and the agents it runs in the background besides them. 0 while it's in a turn itself. */
function sessCrewAtWork(s) {
  if (!s || s.state === "working") return 0;
  const busy = (s.team || []).filter((t) => t.state === "working" || t.state === "reviewing");
  return Math.max(busy.length, busy.filter((t) => t.agent_id).length + bgCounts(s).agents);
}
/** sessCrewAtWork in words, for a row that says why the session is still working: "its crew member is at work". */
function sessCrewWords(s) {
  const n = sessCrewAtWork(s);
  return n ? `${n === 1 ? "its crew member is" : `${n} of its crew are`} at work` : "";
}
/** Session `sid`'s scripts that failed since its turn ended (its chat's full rows): they stay in its tray, red, and
 *  the Agents tab counts them, till its next turn starts. */
function bgFailedScripts(sid) {
  const s = sessionOf(sid);
  if (!s || s.state === "working") return [];
  const since = s.since_ms || 0;
  return helpersOf(sid).filter((h) => h.script && !helperRunning(h) && h.failed && !h.stopped && (h.finished_ms || h.last_ms || h.started_ms || 0) >= since);
}
/** Its pills, on a Board card and a Desk row: red "1 failed", "1 script" / "N scripts", "2 agents" (running only: they
 *  go when they're done). Never Cue's update: that's the Desk's own row (#891). `button`: each opens
 *  its session on that tab (a card); a Desk row is a button itself, so there they're plain. "" when it has none. */
function bgPills(s, button = true) {
  if (!s?.session_id) return "";
  const sid = s.session_id, c = bgCounts(s), out = [];
  const pill = (text, tab, bad = false) => button && tab
    ? `<button class="bg-pill${bad ? " bad" : ""}" data-bg-open="${esc(sid)}" data-bg-open-tab="${tab}">${text}</button>`
    : `<span class="bg-pill${bad ? " bad" : ""}">${text}</span>`;
  // Cue updating itself is no session's background work: it shows only in the Desk's own update row (#891).
  if (c.failed) out.push(pill("1 failed", "scripts", true));
  if (c.scripts) out.push(pill(`${c.scripts} script${c.scripts === 1 ? "" : "s"}`, "scripts"));
  if (c.agents) out.push(pill(`${c.agents} agent${c.agents === 1 ? "" : "s"}`, "agents"));
  return out.join("");
}
/** "2 failed · 410 passed" said short, for the status line: "2 of 412"; any other line cut to a few words. */
function bgFailShort(line) {
  const t = String(line || "").trim(), f = t.match(/(\d+)\s+failed/i), p = t.match(/(\d+)\s+passed/i);
  if (f && p) return `${f[1]} of ${+f[1] + +p[1]}`;
  return t.length > 40 ? t.slice(0, 40).replace(/\s+\S*$/, "") + "…" : t;
}
/** The status line of a session whose turn is over while its own work runs on (#867), "" otherwise: "Your turn ·
 *  npm test runs on · 4m" (live, from the script's start). Failed since its turn ended, nothing running: "Your turn · npm test failed · 2 of 412 ·
 *  2:08pm", red, with the waiting stripe. Its background agents keep their own line ("Waiting on …"). */
function bgWaitLine(it, s) {
  // Only for a turn that's simply over: a question or a permission it waits on keeps its own line.
  if (s?.state !== "waiting" || !s.session_id || waitingFor(it, s) !== "your reply") return "";
  const sid = s.session_id, tip = tipFor(it, s, "waiting");
  const live = (what, n, from) => `<div class="mg-status cv-status"><span class="dot-live"></span><span class="cv-what">Your turn · ${esc(what)} ${n > 1 ? "run" : "runs"} on</span>${from ? `<span class="dim"> · <span data-ago="${from}">${ago(from)}</span></span>` : ""}${tip}</div>`;
  const failed = (what, tail, at) => `<div class="mg-status cv-status"><i class="sw z live"></i><span class="cv-what">Your turn · <span class="bg-bad">${esc(what)} failed</span></span><span class="dim">${tail ? ` · ${esc(tail)}` : ""}${at ? ` · ${clockAt(at)}` : ""}</span>${tip}</div>`;
  const run = helpersOf(sid).filter((h) => h.script && helperRunning(h)).sort((a, b) => a.started_ms - b.started_ms);
  const n = Math.max(run.length, +s.scripts || 0);
  if (n) return live(run[0] ? `${bgName(run[0])}${n > 1 ? ` and ${n - 1} more` : ""}` : `${n} script${n === 1 ? "" : "s"}`, n, run[0]?.started_ms || s.since_ms);
  if (bgCounts(s).failed) return failed(s.task_failed || bgFailedScripts(sid)[0]?.desc || "A script", bgFailShort(s.task_failed_line), s.task_failed_ms);
  return "";
}

/** Cue updating itself (`state.desk.install`: built from main, swapped in, restarted), while it builds, installs or
 *  restarts (`run`). Null otherwise: how it ended is in the Desk's Activity. */
const CUE_INSTALL_STEPS = { building: "Building", installing: "Installing", starting: "Restarting" };
function cueInstallNow() {
  const x = state.desk?.install;
  if (!x?.step) return null;
  // Only while it runs: once it's installed or failed it's a row of the Desk's Activity instead (#867).
  return x.step in CUE_INSTALL_STEPS ? { ...x, run: true } : null;
}
/** The update as session `sid` shows it: every chat shows it, as one of its background rows (#963). */
const cueInstallFor = (sid) => (sid && cueInstallNow()) || null;
/** Its id among a chat's background work: its row's and its full view's (helperView). */
const CUE_INSTALL_ID = "cue-install";
/** A log's lines as a terminal shows them (#991, as the hub reads it: install_shown.rs readable): a progress line
 *  redrawn with carriage returns is its last text; a line with nothing to read (blank, or only a compiler's ^ ~ | -
 *  markers) is left out. */
const cueLogLines = (text) => String(text || "").split("\n")
  .map((l) => l.split("\r").map((p) => p.trimEnd()).filter((p) => p.trim()).at(-1) || "")
  .filter((l) => /[^\^~|\-\s]/.test(l));
/** What it's doing right now: its newest readable log line, else the step it's at. */
const cueInstallLatest = (x) => cueLogLines(x.line).at(-1) || cueLogLines(x.log).at(-1) || (x.run ? `${CUE_INSTALL_STEPS[x.step]}…` : "");
/** Its whole log (the end of it the hub keeps, desk_install_log) for its view in the Scripts tab: read when the view
 *  opens and again each time the update says a new line or step. `key`: what it was read at. */
let cueInstallLog = { key: "", lines: null };
function cueInstallLogFor(x) {
  const key = `${x.tag || ""}|${x.step}|${x.line || ""}|${x.at || 0}`;
  if (cueInstallLog.key !== key) {
    cueInstallLog = { key, lines: cueInstallLog.lines };
    invoke("desk_install_log").then((lines) => { if (cueInstallLog.key === key) { cueInstallLog.lines = (lines || []).flatMap(cueLogLines); renderMain(); } }, () => {});
  }
  return cueInstallLog.lines;
}
/** The update as one of a chat's scripts, for its view in the Scripts tab (scriptPane): `full`, its output the whole log
 *  (desk_install_log) once read. Null when none runs. */
function cueInstallHelper(full = false) {
  const x = cueInstallNow();
  if (!x) return null;
  const output = (full && cueInstallLogFor(x)) || cueLogLines(x.log || x.line);
  return { id: CUE_INSTALL_ID, cue: x, script: true, desc: "Cue update", running: !!x.run, failed: !!x.bad, started_ms: x.began || x.at, finished_ms: x.run ? 0 : x.at, last_ms: x.at, output, latest: cueInstallLatest(x) };
}
/** The step it failed at, in a word ("build"); a rolled-back one failed at its restart. */
const cueInstallFailStep = (x) => ({ building: "build", installing: "install", starting: "restart" })[x.failed_step] || (x.step === "rolled_back" ? "restart" : "");
/** Its row, drawn as a script's (bgRow), in every chat's list on the box and its Scripts tab: the C mark, "Cue update",
 *  what it carries and the step it's at ("· #805, #807 · Building · 3m"), the live dot, its newest log line; failed: red,
 *  "· failed at build · 7m", its last log line, Show why. A click opens it in the Scripts tab, its steps and log in
 *  full (scriptPane). "" when no update runs. */
function cueInstallRow(sid) {
  const x = cueInstallFor(sid);
  if (!x) return "";
  const items = (x.items || []).map((i) => `#${i}`).join(", ");
  const took = tookText(Math.max(0, (x.at || now()) - (x.began || x.at || now())));
  let meta, live = "", why = "";
  if (x.run) {
    const from = x.began || x.at;
    meta = `${items ? `· ${esc(items)} ` : ""}· ${CUE_INSTALL_STEPS[x.step]} · <span data-ago="${from}">${ago(from)}</span>`;
    live = `<span class="dot-live"></span>`;
  } else if (x.ok) {
    meta = `· installed · ${took}`;
  } else {
    const at = cueInstallFailStep(x);
    meta = `· <span class="bad">failed</span>${at ? ` at ${at}` : ""} · ${took}`;
    why = `<button class="bg-go" data-cue-install-why>Show why</button>`;
  }
  const tail = x.ok ? (x.items?.length ? `Cue restarted on #${x.items.at(-1)}` : x.commit ? `Cue restarted on ${String(x.commit).slice(0, 7)}` : "Cue restarted") : cueInstallLatest(x);
  return `<div class="stx-line bg-row cu-row ${x.bad ? "bad" : ""}" data-key="cue-install" role="button" data-cue-install-open="${esc(sid)}"><i class="stx-ic k-cue">C</i><span class="bg-name">Cue update</span><span class="bg-meta">${meta}</span>${live}<span class="bg-tail">${esc(tail)}</span>${why}<span class="stx-chev">›</span></div>`;
}
/** A click on its row: its chat's Scripts tab opens (the Board's, a Desk session's, or the Desk lead's), with the update
 *  open in it as any script opens there (scriptPane): its output the update's whole log, at its end. */
function cueInstallOpen(sid) {
  // The Desk lead's own chat keeps its tab as `deskTab` (desk/page.js deskBgTabName reads it the same way).
  const lead = view === "desk" && !deskOpen && deskLead(deskOf(deskSelection()))?.sid === sid;
  if (lead) deskTab = "scripts";
  else if (view === "desk") chatTabOf.set(sid, "scripts");
  else chatTabSetBoard(sid, "scripts");
  helperView = { sid, id: CUE_INSTALL_ID };
  renderMain();
}
/** The lead's tray where no other tray is drawn (the Desk's own chat of its lead): just the update's row. */
const cueInstallTray = (sid) => { const r = cueInstallRow(sid); return r ? `<div class="bg-rows" data-key="bg-rows">${r}</div>` : ""; };
/** The Desk's top line chip while Cue updates: "● Updating Cue · build · 3m"; failed: red "Cue update failed · Show
 *  why". Either opens the update's sheet (cueInstallSheet). "" on other views, and once it's installed. */
function cueInstallChip() {
  const x = view === "desk" ? cueInstallNow() : null;
  if (!x || x.ok) return "";
  if (x.bad) return `<button class="hchip cu-chip bad" data-cue-install-why>Cue update failed<span class="hsub"> · Show why</span></button>`;
  const from = x.began || x.at;
  return `<button class="hchip cu-chip" data-cue-install-why><span class="dot-live"></span>Updating Cue<span class="hsub"> · ${CUE_INSTALL_STEPS[x.step]} · <span data-ago="${from}">${ago(from)}</span></span></button>`;
}
/** Show why: the update's log in a plain sheet (as Settings' are), its newest lines in view. Esc, a click on Esc or
 *  outside closes it. */
let cueInstallWhy = false;
function cueInstallSheet() {
  const x = cueInstallWhy ? cueInstallNow() : null;
  if (!x) { cueInstallWhy = false; return ""; }
  const at = x.bad ? cueInstallFailStep(x) : "";
  const title = x.run ? `Updating Cue · ${CUE_INSTALL_STEPS[x.step]}` : x.ok ? "Cue updated" : `Cue update failed${at ? ` at ${at}` : ""}`;
  const meta = [(x.items || []).map((i) => `#${i}`).join(", "), x.commit ? String(x.commit).slice(0, 7) : "", x.began ? `started ${clockAt(x.began)}` : "", !x.run && x.at ? `${x.bad ? "ended" : "done"} ${clockAt(x.at)}` : ""].filter(Boolean).join(" · ");
  const log = cueLogLines(x.log || x.line).join("\n");
  return `<div class="scrim cu-scrim" data-cue-install-scrim><div class="sheet cu-sheet" role="dialog" aria-labelledby="cu-title">
    <div class="sheet-head"><h3 class="move-title" id="cu-title">${esc(title)}</h3><span class="grow"></span><kbd class="ld-esc" data-cue-install-close role="button" aria-label="Close">Esc</kbd></div>
    <div class="sheet-body">${meta ? `<div class="dim cu-meta">${esc(meta)}</div>` : ""}${log ? `<pre class="dk-flog open cu-log">${esc(log)}</pre>` : `<div class="dim">No log yet.</div>`}</div></div></div>`;
}
document.addEventListener("click", (e) => {
  const t = e.target;
  const open = !t.closest?.("[data-cue-install-why]") && t.closest?.("[data-cue-install-open]");
  if (open) { e.stopPropagation(); e.preventDefault(); return cueInstallOpen(open.dataset.cueInstallOpen); }
  if (t.closest?.("[data-cue-install-why]")) {
    e.stopPropagation(); e.preventDefault();
    cueInstallWhy = true;
    renderMain();
    requestAnimationFrame(() => { const l = document.querySelector(".cu-log"); if (l) l.scrollTop = l.scrollHeight; });
    return;
  }
  if (cueInstallWhy && (t.closest?.("[data-cue-install-close]") || t.matches?.("[data-cue-install-scrim]"))) {
    e.stopPropagation(); e.preventDefault();
    cueInstallWhy = false;
    renderMain();
  }
}, true);
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !cueInstallWhy) return;
  e.stopPropagation(); e.preventDefault();
  cueInstallWhy = false;
  renderMain();
}, true);
/** The leads' briefs opened in full (agentChatHtml), each "sid|agent". */
const agentBriefOpen = new Set();
/** A brief's first sentence, as one plain line: where it starts, what it's asked to do (a first sentence of a word or
 *  two, "Read-only task.", takes the next one with it). A dot inside a path or "e.g." doesn't end it. */
function briefLine(text) {
  const p = plain(text), END = /[.!?](?=\s+["'(`A-Z0-9]|\s*$)/g;
  let m, cut = p.length;
  while ((m = END.exec(p))) {
    if (/\b(?:e\.g|i\.e|etc|vs|cf)\.$/i.test(p.slice(0, m.index + 1))) continue;
    if (m.index + 1 < 24) continue;
    cut = m.index + 1;
    break;
  }
  return p.slice(0, cut).trim();
}
/** A lead's brief as markdown that reads like a short document, its words unchanged: a run of "(1) … (2) …" steps in
 *  a line becomes a numbered list; a paragraph that starts with a label ("Steps:", "Rules:", "Your files (only
 *  these):") gets the label as its head, and under Steps / Rules / Report its "; "-parted or sentence-parted body
 *  becomes a list. Fenced code stays as it is. */
const BRIEF_LIST = /^(steps?|rules?|report|reporting|don'?t|do not|done when|constraints?|requirements?|checks?|notes?)$/i;
function briefMd(text) {
  // Split outside `code` only: a "; " or ". " inside a command isn't a break between items.
  const parts = (s, re) => {
    const out = [];
    let at = 0, code = false;
    for (let i = 0; i < s.length; i++) {
      if (s[i] === "`") code = !code;
      if (code) continue;
      re.lastIndex = i;
      const m = re.exec(s);
      if (m && m.index === i && !/\b(?:e\.g|i\.e|etc|vs|cf)$/i.test(s.slice(at, i))) { out.push(s.slice(at, i + (m[1] || "").length).trim()); at = i + m[0].length; i = at - 1; }
    }
    out.push(s.slice(at).trim());
    return out.filter(Boolean);
  };
  const steps = (l) => {
    // "(1) a (2) b (3) c": numbered in order from 1, at least two, else it's a plain line.
    const at = [...l.matchAll(/(^|\s)\((\d{1,2})\)\s+/g)];
    if (at.length < 2 || at.some((m, n) => +m[2] !== n + 1)) return null;
    const lead = l.slice(0, at[0].index).trim();
    const items = at.map((m, n) => l.slice(m.index + m[0].length, n + 1 < at.length ? at[n + 1].index : l.length).trim());
    return [...(lead ? [lead] : []), ...items.map((x, n) => `${n + 1}. ${x}`)];
  };
  const para = (p) => {
    const lines = p.split("\n"), first = lines[0];
    const lab = /^\s*([A-Za-z][A-Za-z' ]{0,28}?)(\s*\([^)]{1,40}\))?:(?:\s+(.*))?$/.exec(first);
    const words = lab ? lab[1].trim().split(/\s+/).length : 0;
    const out = [];
    let body = lines;
    if (lab && words <= 4 && !/^(https?|file)$/i.test(lab[1])) {
      out.push(`**${lab[1].trim()}${lab[2] || ""}:**`);
      body = [lab[3] || "", ...lines.slice(1)].filter((l) => l.trim());
      // Under a list label, one line of items parted by "; " or by sentences becomes a list.
      if (BRIEF_LIST.test(lab[1].trim()) && body.length === 1 && !steps(body[0]) && !/^\s*([-*•]|\d+[.)])\s/.test(body[0])) {
        const semi = parts(body[0], /;\s+/g), sent = parts(body[0], /([.!?])\s+(?=["'(`A-Z])/g);
        const items = semi.length > 1 ? semi : sent.length > 1 ? sent : null;
        if (items) return [...out, ...items.map((x) => `- ${x}`)].join("\n");
      }
    }
    for (const l of body) out.push(...(steps(l) || [l]));
    return out.join("\n");
  };
  return String(text ?? "").replace(/\r/g, "").split(/```/).map((chunk, i) => (i % 2 ? chunk : chunk.split(/(\n\s*\n)/).map((p, n) => (n % 2 ? p : para(p))).join(""))).join("```");
}
/** A brief drawn whole (md over briefMd): a long run of code (a command, a path) set apart in a box of its own
 *  instead of running on in the sentence. */
const briefHtml = (text, runIn = null) => md(briefMd(text), { pathsOf: runIn }).replace(/<code>([\s\S]*?)<\/code>/g, (all, c) => (c.replace(/<[^>]+>/g, "").length > 48 ? `<code class="brief-long">${c}</code>` : all));
/** What a lead asked its crew member, at the head of its chat: folded to its first sentence with Show the full brief
 *  under it; opened, the whole brief (briefHtml), which stays open (#1009). A brief of one sentence shows whole, with no button. */
function agentBriefHtml(sid, key, ask, by, at = 0) {
  const k = `${sid}|${key}`, open = agentBriefOpen.has(k), line = briefLine(ask);
  const whole = line.length >= plain(ask).length;
  const body = whole || open ? `<div class="msg ag-brief-md">${briefHtml(ask, sid)}</div>` : `<p class="ag-brief-line">${esc(line)}</p>`;
  const btn = whole || open ? "" : `<button class="mt-lk ag-brief-tg" data-agent-brief="${esc(k)}" aria-expanded="false">Show the full brief</button>`;
  return `<div class="bg-view-reply ag-ask ag-brief${open ? " open" : ""}" data-key="ask:${open ? 1 : 0}">${agentHeadLineHtml(by || "Its lead", "asked it", at)}${body}${btn}</div>`;
}
/** The line over its lead's brief and over its answer (#1173, option A of #1164), in a session chat's head-line style
 *  (messages.css .mg-th, drawn by .ag-hl): the mark, who, what ("asked it", "its answer") and how long ago; no ground under either. */
const agentHeadLineHtml = (who, what, at) => `<div class="ag-hl"><i class="ag-hm" aria-hidden="true">C</i><span class="mg-who">${esc(who)}</span> <span>${esc(what)}${at ? ` · ${ago(at)} ago` : ""}</span></div>`;
/** Crew member `t`'s kept last words, never Claude Code's "This agent's report was delivered to you as a message …
 *  Read it there" (a report handed back by a tool, #1149): "" for that, its report is in its own steps. */
const crewLastWords = (t) => { const w = t?.summary || ""; return /report was delivered to you as a message/i.test(w) ? "" : w; };
/** A member's decisions in the crew's log, oldest first: by its Agent call when the entry has one (a member started
 *  again under the same name is another call), else by its name. */
const crewEntriesOf = (sid, t) => (sessionOf(sid)?.crew_log || []).filter((d) => d.call ? d.call === t.call : d.who === t.name).sort((a, b) => (a.at_ms || 0) - (b.at_ms || 0));
/** A step's words with what it runs or edits as code: "Running: npm test" → "Running `npm test`", "Editing a/b.js" →
 *  "Editing `a/b.js`". */
const crewStepCode = (step) => String(step || "").replace(/^Running:\s*(.+)$/, "Running `$1`").replace(/^(Editing|Writing|Reading|Creating) (\S+)$/, "$1 `$2`");
/** Crew member `t`'s steps, oldest first, each { at, html, now, ask }: its own feed when the lead's chat has it (each
 *  step's time and words), else what Cue keeps (started, its lines in the crew's log, what it's on now); its ask last. */
function crewMateSteps(sid, t) {
  const h = t.agent_id && typeof helpersOf === "function" ? helpersOf(sid).find((x) => x.id === t.agent_id) : null;
  const steps = (h?.items || []).filter((x) => x.t === "step").map((x) => ({ at: x.at_ms, html: `${esc(x.verb || "")} ${x.subject ? (x.mono ? `<code>${esc(x.subject)}</code>` : esc(x.subject)) : ""}`.trim(), now: x.done === false }));
  if (!steps.length) {
    if (t.started_ms) steps.push({ at: t.started_ms, html: "Started" });
    for (const d of crewEntriesOf(sid, t)) steps.push({ at: d.at_ms, html: crewCode(d.what || d.head || "") });
    if (t.step) steps.push({ at: t.step_ms, html: crewCode(crewStepCode(t.step)), now: t.state === "working" });
    else if (t.ended_ms && t.state !== "working") steps.push({ at: t.ended_ms, html: esc(crewLastWords(t) ? `Finished: ${crewLastWords(t)}` : "Finished") });
    steps.sort((a, b) => (a.at || 0) - (b.at || 0));
  }
  const ask = mateAsk(sid, t);
  if (ask) steps.push({ at: ask.created_ms, html: `${esc(verb(ask).replace(/^./, (c) => c.toUpperCase()))} <code>${esc(summary(ask))}</code>`, ask: true });
  return steps;
}
/** A crew member of lead `sid` by its agent id, if the agent is one. */
const crewMateById = (sid, id) => (sessionOf(sid)?.team || []).find((t) => t.agent_id === id) || null;
/** An agent's chat: the one chat both the board's view of it (helperPane) and the Desk's crew page (desk/thread.js
 *  deskCrewPane) draw, so the two read the same. What its lead asked it first (`ask`, under `by`'s name); then what it
 *  did in order: its words as messages, and each run of steps between them folded into one line ("6 steps · 4
 *  commands, 2 reads ▸") that opens them; the run it's on now with the live dot and its newest step under it; once it
 *  finished, its last words as its answer at the end (else `answer`, what Cue kept of it). `h`: its helper from the
 *  steps feed, or null when Cue has no feed of it (`steps` then: crewMateSteps' lines, one fold). `key`: its fold's. */
function agentChatHtml(sid, h, { ask = "", by = "", answer = "", steps = [], key = h?.id || "", done = null, name = "", askAt = 0, answerAt = 0 } = {}) {
  const running = h ? helperRunning(h) : false, items = h?.items || [];
  // "Its answer" only once it has finished (#1149): while it works, no line from the middle of its work (nor what Cue
  // kept of it so far) reads as its answer. `done`: the caller's word for a crew member, whose state is its own.
  const over = done ?? !running;
  const end = h && !running && over ? helperTail(h) : items.length;
  // Its answer is only its own words (chat/who.js): anything else in its last run is drawn among its runs below.
  const own = (x) => chatPlace({ role: "agent", ...x }, "crew") === "reply";
  // Cue's messages to it are no part of its chat (#1440, docs/reviews/notice-flow-review.md fix 6): it has no Activity
  // tab, and its lead's has them. Only its words, its steps and yours.
  const notCue = (x) => x.t === "step" || chatFrom({ role: "agent", ...x }) !== "cue";
  const tail = h ? items.slice(end).filter(notCue) : [], words = tail.filter(own), before = items.slice(0, end).filter(notCue);
  // Its own last words; else the report it handed back by message (h.report, from its lead's log, #1149); else what Cue kept.
  const reply = !over ? "" : h ? words.map((x) => x.text).join("\n\n").trim() || (h.report || "").trim() || answer : answer;
  // Anything else in that last run, by its time: what came before its answer among its runs, what came after it under
  // it (`later`), as every chat places a row.
  const replyAt = words.length ? words[0].at_ms : Infinity;
  const others = tail.filter((x) => !own(x)), sooner = others.filter((x) => !(x.at_ms >= replyAt)), later = others.filter((x) => x.at_ms >= replyAt);
  const out = [];
  // Send to… on a right-click on its words and its answer (render.js fwdMark), keyed under its lead's id so it lasts as the lead does.
  const from = sessionOf(sid)?.project || by || "crew member";
  const fwd = (id, text) => fwdMark(`${sid}:${`ag-${key}-${id}`.replace(/:/g, "-")}`, text, from, sid);
  if (ask) out.push(agentBriefHtml(sid, key, ask, by, askAt || h?.started_ms || 0));
  // Its work opens with the quiet line every chat's turn does (#1156, option D of #1155, render.js turnHeads): its name
  // and when it started, no mark (as every turn's head line, "just show claude code"); under it its steps,
  // words and answer, none on a ground (only the brief, its lead's words to it, is tinted, as your bubble is).
  const th = h ? `<div class="mg-th ag-th" data-key="th"><span class="mg-who">${esc(bgName(h))}</span> · ${ago(h.started_ms || h.last_ms || now())} ago</div>` : "";
  // Its steps and words, a run of steps at a time between its words.
  const runs = [];
  if (h) before.concat(sooner).forEach((x) => (x.t === "step" ? (runs.at(-1)?.steps || runs[runs.push({ steps: [] }) - 1].steps).push(x) : runs.push({ say: x })));
  else if (steps.length) runs.push({ lines: steps });
  // Who said it, from its tags (chat/who.js, #837): its own words (no role: the agent's), or yours as your bubble (Cue's
  // were taken out above). "" for its own words.
  const notOwn = (x) => (chatPlace({ role: "agent", ...x }, "crew") === "bubble" ? `<div class="cv-you mg-you" data-key="${esc(x.id || `y:${x.at_ms}`)}">${yourBubble(x, `${sid}:ag:${key}:${x.at_ms}`)}</div>` : "");
  // Settings → Chat → "Bullets with a clock" (#1027): its steps as every chat's bullets (render.js bulletsBlock), one
  // for each thing it said with the steps after it; your and Cue's words between them, in place.
  const bul = !!h && stepsBullets() && before.concat(sooner).length > 0;
  if (bul) out.push(...agentBullets(sid, h, key, before.concat(sooner), running, notOwn));
  if (!bul) runs.forEach((r, n) => {
    const theirs = r.say && notOwn(r.say);
    if (theirs) { out.push(theirs); return; }
    if (r.say) { const id = r.say.id || `s:${r.say.at_ms}`; out.push(`<div class="stx-say msg" data-key="${esc(id)}"${fwd(id, r.say.text)}>${md(r.say.text)}</div>`); return; }
    // Its steps as 0.1.86 listed an agent's (#897): one row each, in place between its words.
    const list = r.steps || r.lines, first = r.steps ? r.steps[0].id : `l${n}`;
    const line = (x) => (r.steps ? stepLine(sid, x, false, true) : `<div class="stx-line ${x.ask ? "bad" : ""}"><span class="stx-what">${x.html}</span></div>`);
    out.push(`<div class="stx" data-key="run:${esc(first)}"><div class="stx-steps">${list.map(line).join("")}</div></div>`);
  });
  if (th && (runs.length || reply || bul)) out.splice(ask ? 1 : 0, 0, th);
  if (!runs.length && !reply && !bul) out.push(`<div class="dim" data-key="none">${running ? "Starting…" : "No steps were kept for it."}</div>`);
  const ansAt = words.at(-1)?.at_ms || answerAt || h?.last_ms || 0, ansWho = name || (h ? bgName(h) : "") || "Crew member";
  if (reply) out.push(`<div class="bg-view-reply ag-answer" data-key="reply"${fwd("reply", reply)}>${agentHeadLineHtml(ansWho, "its answer", ansAt)}<div class="msg">${md(reply)}</div></div>`);
  for (const x of later) if (x.t !== "step") out.push(notOwn(x));
  return `<div class="ag-chat">${out.join("")}</div>`;
}
/** An agent's steps and words as every chat's bullets (render.js bulletsBlock, #1027): one for each thing it said with
 *  the steps after it; your and Cue's words between them, in place (`notOwn` draws those, "" for its own words). */
function agentBullets(sid, h, key, list, running, notOwn) {
  const segs = [], out = [];
  list.forEach((x, i) => {
    const theirs = x.t !== "step" && notOwn(x);
    if (theirs) { segs.push({ html: theirs }); return; }
    if (!segs.length || segs.at(-1).html != null) segs.push({ items: [] });
    segs.at(-1).items.push([x, i]);
  });
  const tk = `${sid}|ag:${key}`, open = turnOpen(tk, true), all = turnAllOpen(tk), at = h.started_ms || h.items[0]?.at_ms || 0;
  const last = segs.findLastIndex((g) => g.items);
  segs.forEach((g, n) => {
    if (g.html != null) { out.push(g.html); return; }
    const turn = { at_ms: at, items: g.items.map(([x]) => x), more: h.more || 0 };
    out.push(bulletsBlock(sid, turn, { live: running, open, all, key: tk, bk: `ag:${n}`, items: g.items, steps: turn.items.filter((x) => x.t === "step"), first: n === segs.findIndex((y) => y.items), fold: "", say: null, now: running && n === last, plain: true, whole: true }));
  });
  return out;
}
/** One agent in full, in place of the chat: who it is, and its chat (agentChatHtml: what it was asked, what it did,
 *  its answer). Read-only: there's no messaging a background agent, so no box; the foot says whose turn it runs in,
 *  and ‹ Back (or Esc) returns to the chat. Patched in place while it runs (chatBox keeps the element; each part has
 *  a key). */
function helperPane(sid, h, tab = bgTabName(sid)) {
  if (h.script) return scriptPane(sid, h, tab);
  const running = helperRunning(h);
  const model = helperModel(h);
  const tok = helperTokens(h.tokens);
  // A crew member: what its lead asked it heads its chat, as on the Desk's crew page.
  const t = crewMateById(sid, h.id);
  const tail = !running && h.items.slice(helperTail(h)).length;
  // The head every agent's view has (agents.js agentHead): ‹ Back, its mark, name, kind, state, whose it is.
  let bar = agentHead(helperAgent(sid, h), helperBack(sid, tab));
  // A crew member (#1149): its failed steps' count, red, opens its Scripts tab.
  const bad = t ? agentRuns(h).filter((x) => x.bad).length : 0;
  const meta = `<div class="bg-view-meta" data-key="meta">${h.teammate ? `<span>${esc(h.desc)}</span>` : ""}${model ? `<span>${esc(model)}</span>` : ""}${tok ? `<span>${tok}</span>` : ""}<span>${running ? `<span data-helper-span="${h.started_ms}">${helperSpan(h)}</span> so far` : h.teammate ? "idle" : `${AGENT_WORDS[agentState(h)]} · ${helperSpan(h)}`}</span>${helperStuck(h) ? `<span>${helperQuiet(h)}</span>` : ""}<span>${h.items.filter((x) => x.t === "step").length + (h.more || 0)} steps</span>${bad ? `<button class="ag-failed bad" data-ag-tab="scripts" data-ag-key="${esc(agentTabKey(sid, h))}">${bad} failed</button>` : ""}</div>`;
  const busy = t && ["working", "queued", "reviewing"].includes(t.state);
  const chat = `${meta}
    ${h.more ? `<div class="stx-more dim" data-key="more">${h.more} earlier steps not shown</div>` : ""}
    ${agentChatHtml(sid, h, { ask: (t?.asked || "").trim(), by: nameOf(sid, sessionOf(sid)?.project), answer: crewLastWords(t), name: t?.name || "", askAt: t?.started_ms || 0, answerAt: t?.ended_ms || 0 })}`;
  // A crew member: Stop at its foot while it works; what it changed is its Files tab (no Diff button, #1149).
  const crewBtns = busy ? `<button class="btn deny" data-mt-act="stop" data-mt-sid="${esc(sid)}" data-mt-agent="${esc(t.agent_id || t.call)}">Stop</button>` : "";
  // A crew member's view has a session page's tab row, with only its own part (#1149): Chat, Decisions, Scripts, Files.
  const tabs = t ? agentTabs(sid, h, t, chat) : null;
  if (tabs) bar = `${bar}<div class="ag-tabs" data-key="tabs">${tabs.row}</div>`;
  const body = tabs ? tabs.page() : chat;
  // Files: the one diff page (diff.js), in the view's place rather than in its scrolling chat.
  const page = tabs?.id === "files" ? body : null;
  // Finished with a reply: a button puts it in the session's message box (only there; you send it).
  if (h.teammate && h.name) return { bar, body, page, foot: teammateFoot(sid, h, crewBtns) };
  const toBox = !running && tail && !busy ? `<button class="btn" data-helper-reply="${esc(`${sid}|${h.id}`)}">Put reply in the box</button>` : "";
  const foot = helperViewFoot(running, running ? `Running inside this session's turn. It reports to the session, not to you.` : `What it reported went into the session's next reply.`, (t ? crewBtns : helperStopBtn(sid, h)) + toBox);
  return { bar, body, page, foot };
}
/** A crew member's view's open tab, by its lead and agent id (chat/tabs.js chatTabOf). */
const agentTabKey = (sid, h) => `agent:${sid}:${h.id}`;
/** The commands agent `h` ran (its "run" steps), oldest first. */
const agentRuns = (h) => (h?.items || []).filter((x) => x.t === "step" && x.kind === "run");
/** A crew member's view's tab row and pages (#1149), as a session page's (chat/tabs.js chatTabs, its look and
 *  classes), with only its own part: Chat (`chat`: what it was asked, its steps, its answer once it's over), Decisions
 *  (its own DECIDED lines from its lead's crew log), Scripts (the commands it ran, how each ended, a failed one red;
 *  its count red "N failed" when one did) and Files (what it changed, the one diff page on its files). No Activity:
 *  its Desk lines are its lead's. */
function agentTabs(sid, h, t, chat) {
  const key = agentTabKey(sid, h);
  const ctx = { sid, d: typeof deskForSession === "function" ? deskForSession(sid) : null, item: null, files: deskCrewFilesFor(sid, t),
    calls: () => chatTabSessCalls({ sid, d: ctx.d, item: null }).filter((x) => x.by === t.name) };
  const tabs = chatTabs(key, [
    { id: "chat", page: () => `<div class="ag-tabbed" data-key="chat" data-ag-key="${esc(key)}">${chat}</div>` },
    { id: "decisions", page: (c) => `<div data-key="decs">${CHAT_TABS.decisions.page(c)}</div>` },
    agentScriptsTab(sid, h, (html) => `<div data-key="scripts">${html}</div>`),
    "files",
  ], ctx, { look: "agent" });
  return tabs;
}
/** A crew member's Scripts tab, on both its pages (this view and the Desk's crew page, desk/c_item.js deskCCrewPage):
 *  the commands it ran (its "run" steps; `h` null when Cue has no feed of it: none), how each ended, a failed one red;
 *  its count red "N failed" when one did. `wrap(html)`: the surface's own box round the page. */
function agentScriptsTab(sid, h, wrap) {
  const runs = agentRuns(h), bad = runs.filter((x) => x.bad).length;
  const page = () => {
    if (!runs.length) return `<div class="dim" data-key="none">${h && helperRunning(h) ? "It hasn't run a command yet." : "It ran no commands."}</div>`;
    const line = (x) => stepLine(sid, { ...x, result: x.result || (x.bad ? "failed" : "") }, false, true);
    return `<div class="bg-view-meta" data-key="meta"><span>${runs.length} command${runs.length === 1 ? "" : "s"}</span>${bad ? `<span class="bad">${bad} failed</span>` : ""}</div><div class="stx ag-runs" data-key="runs"><div class="stx-steps">${runs.map(line).join("")}</div></div>`;
  };
  return { id: "scripts", badge: () => (bad ? `<span class="stab-n bad">${bad} failed</span>` : runs.length ? `<span class="stab-n">${runs.length}</span>` : ""), page: () => wrap(page()) };
}
/** A click on a crew member's view's tab, or on its red "N failed" (the steps' count, its chat's bullets' too): that tab. */
if (typeof document !== "undefined") document.addEventListener("click", (e) => {
  const tab = e.target.closest?.("[data-ag-tab]"), bad = !tab && e.target.closest?.(".ag-tabbed .bul-bad");
  if (!tab && !bad) return;
  e.stopPropagation();
  e.preventDefault();
  const key = tab ? tab.dataset.agKey : bad.closest(".ag-tabbed").dataset.agKey;
  const id = tab ? tab.dataset.agTab : "scripts";
  if (id === "chat") chatTabOf.delete(key); else chatTabOf.set(key, id);
  renderMain();
}, true);
/** The way back from a full view: ‹ Agents, to the Agents tab it was opened from, else ‹ Chat (opened from a row on
 *  the box). `tab` is the open tab's name on the surface it's drawn on: the Board's (bgTabName) unless the surface
 *  says its own (the Desk's, desk/page.js deskReader). It's the view's only way back (Esc too): no Go to chat at its
 *  foot. */
const helperBack = (sid, tab = bgTabName(sid)) => `<button class="bg-back" data-helper-back="1"><span class="bg-back-ch">‹</span>${tab || "Chat"}</button>`;
/** A teammate's foot: its messages reach its lead by themselves (and show in the lead's chat), so there's
 *  nothing to send from here. */
function teammateFoot(sid, h, extra = "") {
  return helperViewFoot(helperRunning(h), `Its messages go to ${esc(nameOf(sid, sessionOf(sid)?.project))} by themselves.`, extra);
}
const helperViewFoot = (live, text, extra = "") => `<div class="foot bg-view-foot">${live ? `<span class="dot-live"></span>` : ""}<span class="dim">${text}</span><span class="grow"></span>${extra}</div>`;
/** Stop on a running background agent's or script's view: its session is asked to stop it (agents.js agentWake). */
const helperStopBtn = (sid, h) => helperRunning(h) ? `<button class="btn deny" data-ag-wake="stop" data-ag-sid="${esc(sid)}" data-ag-id="${esc(h.id)}" data-ag-name="${esc(bgName(h))}"${h.script ? ` data-ag-script="1"` : ""}>Stop</button>` : "";
/** A background script in full: the command it ran and its output at full height (the tail Cue has of
 *  it, following the newest line), and once it ended, how. */
function scriptPane(sid, h, tab = bgTabName(sid)) {
  const running = helperRunning(h);
  const shown = h.output.length, all = h.lines || shown;
  // The head every agent's view has (agents.js agentHead): ‹ Agents, its mark, what it ran, SCRIPT, how it is.
  const end = scriptEnd(h), st = running ? `<span class="pill soft ${helperStuck(h) ? "stuck" : "busy"}">${liveDot(h)}running</span>` : `<span class="${h.failed ? "bad" : "dim"}">${end}</span>`;
  const bar = `<div class="bg-view-head ag-view-head" data-key="head">${helperBack(sid, tab)}${bgIcon(h)}<b class="ag-view-name script">${esc(h.desc)}</b><span class="role ag-kind">SCRIPT</span>${st}</div>`;
  const body = `<div class="bg-view-meta" data-key="meta">${running ? `<span><span data-helper-span="${h.started_ms}">${helperSpan(h)}</span> so far</span>` : `<span class="${h.failed ? "bad" : ""}">${scriptEnd(h)} · ${helperSpan(h)}</span>`}${helperStuck(h) ? `<span>${helperQuiet(h)}</span>` : ""}<span>${all} line${all === 1 ? "" : "s"}${all > shown ? ` · last ${shown} shown` : ""}</span></div>
    ${h.command && h.command !== h.desc ? `<div class="bg-cmd" data-key="cmd">${esc(h.command)}</div>` : ""}
    ${shown ? `<div class="bg-out bg-view-out" data-key="out" data-bg-scroll="${esc(`${sid}|${h.id}|full`)}">${h.output.map((l) => `<div>${esc(l)}</div>`).join("")}</div>` : `<div class="dim" data-key="none">${running ? "No output yet." : "It wrote nothing."}</div>`}`;
  const whose = esc(nameOf(sid, sessionOf(sid)?.project));
  // Cue updating itself (#991): no session's, so nothing to stop from here and no one told.
  if (h.cue) return { bar, body, foot: helperViewFoot(running, running ? "Cue is updating itself from main. It restarts when it's built and installed." : h.failed ? "The update failed. Cue keeps running the version it had." : "Cue restarted on the new version.") };
  const foot = helperViewFoot(running, running ? `Running in the background. Its output goes to ${whose} when it ends.` : h.stopped ? `It was stopped before it ended. Its output up to then is here.` : h.failed ? `It ended with an error. The session was told, and its output is here.` : `It finished. The session was told, and its output is here.`, helperStopBtn(sid, h));
  return { bar, body, foot };
}
/** The chevron on a reply's "Full reply" button: pointing right while it's folded, down once open (messages.css .rf-ch). */
const REPLY_FOLD_CHEVRON = `<svg class="rf-ch" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6"/></svg>`;
/** A reply's full part under its short lines (How they write's Short + full): "▸ Full reply · N lines" (N its lines with
 *  words), which opens `html` (`full` drawn) under a hairline. `key` says it's open (openAsks, as a voice note's +), so it
 *  stays open across redraws. Closed, it's in the page but hidden: a Desk line it took out still goes with the reply. */
/** The key a reply's Full reply fold is open by (#1762): its session and its short lines (written first, whole before the
 *  fold line), so the words it's writing (a step's) and the reply its turn ends with share it: opened while it wrote,
 *  it stays open once the turn ends. With no short lines, the start of its full part. */
function replyFoldKey(sid, fold) {
  const t = fold.short || String(fold.full || "").slice(0, 200);
  let h = 0;
  for (let i = 0; i < t.length; i++) h = (h * 31 + t.charCodeAt(i)) | 0;
  return `${sid}:full:${(h >>> 0).toString(36)}`;
}
/** The page the chat being drawn now belongs to, while its steps are drawn (chatHtml): what its words being written
 *  are drawn with (stepSayHtml). Null outside a draw. */
let chatSayPage = null;
/** Words the agent is writing (a turn's step, `text`; `say` the page's take on them), drawn as its reply will be once the
 *  turn ends (#1762), so nothing shrinks or vanishes then: the lead's chat takes its Desk lines out as its replies do
 *  (Activity has them), and a Short + full reply shows its short lines with the same Full reply fold, open by the same
 *  key. Elsewhere, as the chat draws any words. */
function stepSayHtml(sid, text, say = null) {
  const t = say ? say(text) : text, p = chatSayPage;
  const takes = !!p?.lines && typeof dkReplyTake === "function";
  const draw = (x) => {
    const run = (r) => md(x, { runIn: sid, lines: p?.lines, refs: p?.refs, run: r });
    // Its taken lines are Activity's once the reply is in: not drawn here meanwhile.
    return takes ? dkReplyTake(run).html.replace(/<template class="dk-taken">[\s\S]*?<\/template>/g, "") : run(null);
  };
  const fold = replyFold(t);
  if (!fold.full || !replyShortSays(fold.short, p)) return draw(fold.full ? replyWhole(t) : t);
  return draw(fold.short) + replyFoldHtml(replyFoldKey(sid, fold), fold.full, draw(fold.full));
}
/** Whether a reply's short lines `short` say anything once a page's Desk lines are out (`page.lines`: the lead's chat):
 *  with none (#1762: the fold line first, or only Desk lines above it), the reply shows whole, never just a Full reply
 *  button. */
const replyShortSays = (short, page) => !!String(short || "").trim() && (!page?.lines || typeof dkPlainWords !== "function" || !!dkPlainWords(short));
// ---------- a session's full replies stay open once you open one (#1793) ----------
// Opening one reply's Full reply in a session opens every reply's there, new ones too, until you close one, which folds
// that session's again. Per session, kept across restarts (this window's storage), whatever How they write says.
const REPLY_FULL_STORE = "cue.fullRepliesOpen";
const replyFullOpen = (() => { try { return new Set(JSON.parse(localStorage.getItem(REPLY_FULL_STORE) || "[]").filter((x) => typeof x === "string")); } catch { return new Set(); } })();
/** The session a Full reply fold's key (replyFoldKey) is of. */
const replyFoldSid = (key) => String(key).split(":full:")[0];
/** Fold `key` is open now: by its own key, or its session's full replies all open. */
const replyFoldOpen = (key) => openAsks.has(key) || replyFullOpen.has(replyFoldSid(key));
/** Fold `key` clicked: opened, its session's full replies all open from here on; closed, they all fold again. */
function replyFoldFlip(key) {
  const sid = replyFoldSid(key), pre = `${sid}:full:`;
  if (replyFoldOpen(key)) { replyFullOpen.delete(sid); for (const k of [...openAsks]) if (k.startsWith(pre)) openAsks.delete(k); }
  else { replyFullOpen.add(sid); openAsks.add(key); }
  try { localStorage.setItem(REPLY_FULL_STORE, JSON.stringify([...replyFullOpen])); } catch { /* open for this run only */ }
}
function replyFoldHtml(key, full, html) {
  const open = replyFoldOpen(key), n = String(full).split("\n").filter((l) => l.trim()).length, lines = n === 1 ? "1 line" : n + " lines";
  return `<div class="rf${open ? " open" : ""}"><button class="rf-btn" data-ask-open="${esc(key)}" aria-expanded="${open ? "true" : "false"}">${REPLY_FOLD_CHEVRON}Full reply<span class="rf-n">· ${esc(lines)}</span></button>`
    + `<div class="msg mg-text cv-text rf-full"${open ? "" : " hidden"}>${html}</div></div>`;
}
/** What session `s` is doing now, in its line under the chat: Cue's words for its latest step ("Editing desk.js"),
 *  but a command it runs by what it said the command does (the step's description: "Run the node tests"), never the
 *  raw shell text, when its step feed has it (#985). Cue's own word stays "Running: <command>" (the Desk reads it). */
function doingWords(s) {
  const d = String(s?.doing || "");
  if (!d.startsWith("Running: ")) return d;
  // The command still running in its latest turn (the feed sends a step's description, not its command).
  const x = (stepFeeds.get(s.session_id)?.turns?.at(-1)?.items || []).findLast((y) => y.t === "step" && y.kind === "run" && !y.done);
  return x?.desc ? x.desc.replace(/^./, (c) => c.toUpperCase()) : d;
}
/** How long it has been at that (since `at`), after its words; quiet for a while (Cue says when, hub/doing.rs), how
 *  long nothing has come from it (#2038). */
function doingForHtml(s, at) {
  const from = s.quiet_ms || at;
  return `<span class="dim"> · ${s.quiet_ms ? "nothing new for " : ""}<span data-ago="${esc(from)}">${ago(from)}</span></span>`;
}
/** At work as far as Cue knows, but it can't hear it: the connection to its machine is lost, or its log's copy stopped
 *  (#2038). What it was last seen doing is said as that. Or Cue's go-ahead for its step isn't getting there (#2079). */
function unheardLine(s) {
  const atHtml = `<span data-ago="${s.unheard_ms}">${ago(s.unheard_ms)}</span> ago`, machHtml = esc(machName(s.machine));
  if (s.unheard === "answer") {
    const lateHtml = `Cue's go-ahead hasn't reached ${esc(machName(s.machine))} for <span data-ago="${s.unheard_ms}">${ago(s.unheard_ms)}</span>.`;
    return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span><b>${lateHtml}</b> Cue keeps trying.</span></div>`;
  }
  // No internet here (#2126): that's why, not its machine.
  if (s.unheard === "connection" && state.offline) return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span><b>This Mac is offline.</b> It may still be working on ${machHtml}. Last seen: ${esc((doingWords(s) || "Thinking").replace(/…$/, ""))}, ${atHtml}.</span></div>`;
  const whatHtml = s.unheard === "log" ? `The copy of its log from ${machHtml} stopped ${atHtml}.` : `Lost the connection to ${machHtml} ${atHtml}.`;
  return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span><b>${whatHtml}</b> It may still be working. Last seen: ${esc((doingWords(s) || "Thinking").replace(/…$/, ""))}.</span></div>`;
}
/** Claude retrying a request that doesn't get through (#2043): "No connection · try 4 of 10", or for how long when no
 *  try number is sent, and Stop beside it. Its turn given up for it (#2126), Cue sends it on once it's back: it says
 *  it goes on by itself. Nothing more: no hover, no longer words. */
function retryLine(s) {
  const r = s.retry, label = r.label || "No connection";
  const whenHtml = r.attempt && r.max ? `try ${esc(r.attempt)} of ${esc(r.max)}` : `<span data-ago="${esc(r.since_ms || s.since_ms)}">${ago(r.since_ms || s.since_ms)}</span>`;
  return `<div class="mg-status cv-status stuck cv-retry"><span class="lim-dot"></span><span class="cv-what">${esc(label)} · ${whenHtml}${s.no_link?.held ? " · goes on by itself" : ""}</span><button class="btn small deny" data-act="interrupt" data-sid="${esc(s.session_id)}">Stop</button></div>`;
}
/** Its agents silent with nothing open (#2049): "Its agent looks stuck · 20m", in the stuck colour, no live dot.
 *  Nothing more: no hover, no longer words. */
function agentsStuckLine(s) {
  const at = s.helpers_stuck_ms;
  return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span class="cv-what">${s.helpers > 1 ? "Its agents look stuck" : "Its agent looks stuck"} · <span data-ago="${esc(at)}">${ago(at)}</span></span></div>`;
}
/** Working, but nothing new from it in a while: a command waiting for input in its terminal, or hung. One Cue runs in
 *  the background has no terminal to look in: Stop ends the turn (messages kept for it go then). Handed to an agent
 *  that went silent (#2049): "Its agent looks stuck · 16m", and Stop. */
function stuckLine(s) {
  if (/^Delegating/.test(s.doing || "") && !s.stuck_no_log) {
    const stopHtml = s.hosted ? `<button class="btn small deny" data-act="interrupt" data-sid="${esc(s.session_id)}">Stop</button>` : "";
    return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span class="cv-what">Its agent looks stuck · <span data-ago="${esc(s.stuck_ms)}">${ago(s.stuck_ms)}</span></span>${stopHtml}</div>`;
  }
  // Its log was never written (a full disk, #2051): said, since that's likely why.
  const noLogHtml = s.stuck_no_log ? " No log written." : "";
  const headHtml = `<span class="lim-dot"></span><span><b>No new output for <span data-ago="${s.stuck_ms}">${ago(s.stuck_ms)}</span>.</b>${noLogHtml}${esc((doingWords(s) || "Thinking").replace(/…$/, ""))}.`;
  if (!s.hosted) return `<div class="mg-status cv-status stuck">${headHtml} If it's waiting for input, it's in its terminal.</span></div>`;
  return `<div class="mg-status cv-status stuck">${headHtml} If it stays quiet, Stop ends its turn.</span><button class="btn small deny" data-act="interrupt" data-sid="${esc(s.session_id)}">Stop</button></div>`;
}
