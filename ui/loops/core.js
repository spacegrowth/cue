/** Loops: the state (saved loops, runs, the open form), a run's words and pills, its result, decisions, stop and check cards. */
// Cue UI loops. The Loops view: the loops you saved, their runs (Cue drives each round by round: src-tauri/src/hub/loops/runner.rs), one
// run's rounds and its result, and the New loop form. A loop is a goal plus a check command and how many rounds it may
// take (src-tauri/src/db/loops.rs). It reaches the rest of the window through core/addon.js's `addOn` (the end of this file).

/** What a loop (or a draft) is called, for a person: its `name`, or for a loop saved before names, the start of its
 *  goal: the first sentence's first 6 words, with "…" when that cut words off. The one place a loop is named. */
function lpName(l) {
  const name = String(l?.name || "").trim();
  if (name) return name;
  const goal = String(l?.goal || "").trim();
  const first = goal.split(/(?<=[.!?])\s|\n/)[0].replace(/[.!?:;,]+$/, "").trim();
  const words = first.split(/\s+/).filter(Boolean);
  return words.length > 6 ? `${words.slice(0, 6).join(" ").replace(/[.,;:]+$/, "")}…` : first || "Untitled loop";
}
/** A run's name: its loop's (by run.loop_id); its own goal's start when the loop is gone. */
const lpRunName = (r) => lpName((loopsList || []).find((l) => l.id === r?.loop_id) || r);
/** The loop a run is of, when it's still saved. */
const lpLoopOf = (r) => (loopsList || []).find((l) => l.id === r?.loop_id) || null;

/** Things behind a "show" (the AI's instructions, a command), by key: shown until hidden again. */
const lpShown = new Set();
/** A "show" link for `key`, and what it shows once open. */
const lpShowLink = (key, label = "show") => `<button class="lp-link lp-show" data-lp-show="${esc(key)}" aria-expanded="${lpShown.has(key)}">${lpShown.has(key) ? "hide" : label}</button>`;
const lpShowBody = (key, html) => (lpShown.has(key) ? html : "");

/** The saved loops (null until read), and whether a read is under way. */
let loopsList = null;
let loopsAsking = false;
/** The New loop form while it's open: its fields as typed, whether Save was pressed (then its problems show), and
 *  the checks the project's folder suggested. Null: closed. */
let lp = null;
/** The loop whose Delete was pressed once (the second press does it). */
let lpDelArm = null;
/** The limits every way of starting a loop begins with (New loop, Make this a loop, a chat's loop card): rounds,
 *  minutes of work, dollars. The Mac's are db::DEFAULT_ROUNDS, DEFAULT_TIME_MIN, DEFAULT_SPEND_USD; a test there
 *  holds these equal to them. A template fills in its own. */
const LP_ROUNDS = 5, LP_TIME = 45, LP_SPEND = 10, LP_MAX_ROUNDS = 10;

/** Every run, the newest first (null until read): read once, then each change comes from Cue ("loop-runs"). */
let loopRuns = null;
/** The run whose view is open (its rounds and result), the run whose Send fixes box is open with what's typed, and
 *  the run whose Discard was pressed once. */
let lpFix = null, lpDiscArm = null;
/** A proposed check command being edited before Use this: { id, text }. */
let lpCheckEdit = null;
/** Your answer to a question its lead ended its turn on, as typed: { id, text }. */
let lpAnswer = null;

const LP_ACTIVE = ["working", "checking", "reviewing", "limited", "committing"];
const lpNeeds = (r) => r.status === "green" || r.status === "stopped";
const lpLive = (r) => LP_ACTIVE.includes(r.status) || r.status === "paused" || r.status === "held";
const lpEnded = (r) => !lpLive(r);

/** How many runs wait on you (green with nobody to commit, or stopped): the red count on the Loops tab. */

/** The runs as Cue has them, now and from each change on (boot, app.js). */
function loopsListen() {
  invoke("loop_runs").then((r) => { loopRuns = r || []; renderMain(); }).catch(() => { loopRuns ||= []; });
  T?.event?.listen("loop-runs", (e) => { loopRuns = e.payload || []; renderMain(); });
  // A loop's notes changed (its lead left one for next time): the loops, which carry them, read again.
  T?.event?.listen("loop-notes", () => loopsRead());
}

/** The templates New loop starts from (read once), and the loop whose own page is open. */
let lpTemplates = null;
/** The new branch box under Commit on a run on main: { id, name }. */
let lpBranch = null;
/** The loop whose Start found no folder on this Mac: its row offers Choose folder… */
let lpNoFolder = null;
/** What Start says when it can't find the loop's folder (src-tauri/src/ipc/loop_folder.rs NO_FOLDER). */
const LP_NO_FOLDER = "no folder: ";
/** What Start says when a run of the loop is under way or paused (src-tauri/src/ipc/loops.rs RUNNING). */
const LP_RUNNING = "It's already running: Open it";
/** Loop `id`'s run that's under way or paused, if any. */
const lpLiveRun = (id) => (loopRuns || []).find((r) => r.loop_id === id && lpLive(r));

/** What's typed in a spend stop's "Raise spend to" box. */
let lpRaise = "";

/** The loops read from Cue (again on every visit to the tab, and after a save or a delete). */
function loopsRead() {
  if (loopsAsking) return;
  loopsAsking = true;
  invoke("loops_list").then((l) => { loopsList = l; }).catch((e) => { loopsList ||= []; toast(`Couldn't read the loops: ${e}`); }).finally(() => {
    loopsAsking = false;
    const go = lpGotoAfterRead;
    lpGotoAfterRead = null;
    if (go && view === "loops") return lpGoto(go);
    renderMain();
    if (lpAskFocusAfterRead) { lpAskFocusAfterRead = false; lpAskFocus(); }
  });
}
/** A run lpGoto was asked for before the saved loops were read: opened once they are. */
let lpGotoAfterRead = null;

/** The folder a project's sessions on this Mac run in ("" when it has none here): a remote session's folder is never looked up here. */
const lpCwd = (p) => state.sessions.find((s) => s.project === p && !s.machine && s.cwd)?.cwd || "";

/** What the form still needs, as { field: sentence } (nothing when it's ready). */
function lpProblems(f) {
  const out = {};
  if (!f.goal.trim()) out.goal = "Say what the loop is for.";
  if (!f.done.trim()) out.done = "Say when it's done, in plain words.";
  // A sentence in the command box is never run (Cue checks a command for real when it's saved).
  if (lpWords(f.check)) out.check = "That reads as words, not a command: say it under Done when, and leave this empty or write a command.";
  const n = Number(f.rounds);
  if (!/^\d+$/.test(f.rounds.trim()) || n < 1 || n > LP_MAX_ROUNDS) out.rounds = `Rounds: 1 to ${LP_MAX_ROUNDS}.`;
  const t = Number(f.time);
  if (!/^\d+$/.test(f.time.trim()) || t < 1 || t > 1440) out.time = "Time: 1 minute to 24 hours.";
  const d = Number(f.spend.replace(/^\$/, ""));
  // On Codex no Spend (#1713): it reports no cost, so its field is off and nothing in it is checked.
  if (!lpOnCodex(f) && !(d > 0 && d <= 1000)) out.spend = "Spend: more than $0, up to $1000.";
  if (f.every && !(f.cwd || lpCwd(f.project))) out.every = "A scheduled loop needs a folder on this Mac: start a session in its project once.";
  const named = f.mates.filter((m) => m.name.trim());
  if (named.some((m) => !lpList(m.files).length)) out.mates = "Give each one in the crew the files it owns.";
  return out;
}

/** Plain words, not a command line, at a glance (src-tauri/src/loop_check.rs looks_like_words). */
const lpWords = (t) => { const s = String(t || "").trim(); return /^\p{Lu}/u.test(s) && s.split(/\s+/).length >= 3 && !/[|&;<>$`\\=*]/.test(s); };
/** A text box's rows for `t`: its lines, long ones wrapped at about 100 characters (it grows as you type). */
const lpRows = (t, min = 2) => Math.max(min, String(t || "").split("\n").reduce((n, l) => n + Math.max(1, Math.ceil(l.length / 100)), 0));

/** A box of paths (commas, spaces or lines between them) as a list. */
const lpList = (t) => String(t || "").split(/[\s,]+/).map((x) => x.trim()).filter(Boolean);
const lpMins = (hhmm) => { const [h, m] = String(hhmm || "0:0").split(":").map(Number); return (h || 0) * 60 + (m || 0); };
const lpHhmm = (min) => `${String(Math.floor(min / 60)).padStart(2, "0")}:${String(min % 60).padStart(2, "0")}`;
const LP_DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/** What a loop usually spends in this project (the middle of its runs' spend), for the 4×-usual warning. */
function lpUsual(project) {
  const spent = (loopRuns || []).filter((r) => r.spent_usd > 0 && (!project || r.project === project) && !LP_ACTIVE.includes(r.status)).map((r) => r.spent_usd).sort((a, b) => a - b);
  return spent.length ? spent[Math.floor(spent.length / 2)] : 0;
}

/** The agents a loop's lead can be (#1683, Codex #1713): a session of any of them, or a new one ("Runs on"). */
const LP_LEADS = ["claude", "pi", "codex"];
const LP_AGENTS = [["", "Claude Code"], ["pi", "Pi"], ["codex", "Codex"]];
/** Whether form `f`'s loop runs on Codex (#1713): picked under Runs on, or its session is a Codex. */
const lpOnCodex = (f) => (f.session ? sessionOf(f.session)?.harness === "codex" : f.agent === "codex");
/** Why a loop on Codex has no Spend (#1713): said under Runs on, and the field is off (ipc/loops.rs CODEX_NO_SPEND). */
const LP_CODEX_NO_SPEND = "Codex doesn't report cost, so a Codex loop stops on rounds and time, not spend.";
/** A loop's saved agent as "Runs on" has it: "pi", "codex", or "" for Claude Code. */
const lpAgentOf = (a) => { const v = String(a || "").toLowerCase(); return v === "pi" || v === "codex" ? v : ""; };

/** The form's fields for a loop (a template, a draft from a chat, or none). */
function lpFields(l = {}, project = "") {
  const sch = l.schedule || null;
  return {
    id: l.id || "", schedPaused: !!sch?.paused, name: l.name || "", summary: l.summary || "", plan: Array.isArray(l.plan) ? l.plan : [],
    project: l.project || project, session: l.session_id || "", goal: l.goal || "", done: l.done_when || "", judge: !!l.judge, check: l.check_cmd || "", rounds: String(l.max_rounds || LP_ROUNDS), green: l.on_green || "wait",
    reviewer: l.reviewer_model || "", time: String(l.time_min || LP_TIME), spend: String(l.spend_usd || LP_SPEND), scope: (l.scope || []).join(", "), signoff: (l.signoff || ["**/migrations/**", "migrations/**", "**/*.sql", "**/schema.prisma"]).join(", "),
    every: sch?.every || "", at: lpHhmm(sch?.at_min ?? 120), day: String(sch?.day ?? 1), mates: (l.mates || []).map((m) => ({ name: m.name || "", what: m.what || "", files: (m.files || []).join(", ") })),
    template: l.template || "", sources: l.sources || {}, cwd: l.cwd || "", setup: l.setup || [], tried: false, found: [], pickedCheck: !!l.check_cmd, decide: l.decide || "oneway", report: l.report ? "tell" : "fix", checks: l.checks || "", watchLog: l.watch_log || "", watchRules: l.watch_rules || "", agent: lpAgentOf(l.agent),
  };
}

/** + New loop: the form opens on the project being looked at, with the check its folder suggests. */
function lpOpen(from = null) {
  const known = projectsKnown().map(([p]) => p);
  lp = lpFields(from || {}, projFilter && known.includes(projFilter) ? projFilter : known[0] || "");
  if (from?.project && !known.includes(from.project)) lp.project = from.project;
  view = "loops";
  lpFind();
  renderMain();
  document.getElementById(lp.goal ? "lp-name" : "lp-goal")?.focus();
}

/** The checks the project's folder suggests, asked for; the first fills the check box while it's empty. */
function lpFind() {
  const f = lp, cwd = lpCwd(f.project);
  f.found = [];
  if (!cwd) return;
  invoke("loop_checks", { cwd }).then((found) => {
    if (lp !== f || f.project === "" || lpCwd(f.project) !== cwd) return;
    f.found = found;
    if (!f.check.trim() && !f.pickedCheck && found[0]) f.check = found[0].cmd;
    renderMain();
  }).catch(() => {});
}

async function lpSave() {
  const f = lp;
  f.tried = true;
  // A failed Save shows its errors in the form; bring the first one into view (the form keeps its scroll across a
  // redraw, and Save sits at its foot).
  if (Object.keys(lpProblems(f)).length) { renderMain(); document.querySelector(".lp-f.bad, .bad .lp-f, .lp-err")?.scrollIntoView({ block: "center" }); return; }
  if (f.pop?.kind === "draft") { lpDraftSaveForm(f); toast("Saved: Start loop uses these"); return lpPopClose(f); }
  if (f.pop?.kind === "run") {
    // While its run is under way: the round going on keeps what it started with; the next one uses these.
    let res;
    try { res = await invoke("loop_save_live", { l: lpFormLoop(f) }); } catch (e) { return toast(`Couldn't save it: ${e}`); }
    toast(res?.said || "Saved: applies from the next round");
    lpPopClose(f);
    return loopsRead();
  }
  try { await invoke("loop_save", { l: lpFormLoop(f) }); } catch (e) { return toast(`Couldn't save it: ${e}`); }
  if (lp === f) lp = null;
  toast(f.id ? "Saved your changes" : "Saved the loop");
  loopsRead();
}
/** The form's values as a loop (what loop_save and loop_save_live take). */
function lpFormLoop(f) {
  const schedule = f.every ? { every: f.every, at_min: lpMins(f.at), day: Number(f.day), at_ms: f.every === "once" ? lpOnceAt(f.at) : 0, paused: f.schedPaused } : null;
  return {
    ...(f.id ? { id: f.id } : {}), name: f.name.trim(), summary: f.summary.trim(), plan: f.plan, project: f.project, session_id: f.session || null, goal: f.goal.trim(), done_when: f.done.trim(), judge: f.judge && !f.check.trim(), check_cmd: f.check.trim(), max_rounds: Number(f.rounds), on_green: f.green,
    reviewer_model: f.reviewer || null, time_min: Number(f.time), spend_usd: lpOnCodex(f) ? 0 : Number(f.spend.replace(/^\$/, "")), scope: lpList(f.scope), signoff: lpList(f.signoff), schedule,
    mates: f.mates.filter((m) => m.name.trim()).map((m) => ({ name: m.name.trim(), what: m.what.trim(), files: lpList(m.files) })), cwd: f.cwd || lpCwd(f.project), template: f.template, sources: f.sources, decide: f.decide, report: f.report === "tell", checks: f.report === "tell" ? (f.checks || "").trim() : "",
    watch_log: f.report === "tell" ? (f.watchLog || "").trim() : "", watch_rules: f.report === "tell" ? (f.watchRules || "").trim() : "", agent: f.session ? (lpOnCodex(f) ? "codex" : "") : f.agent || "",
  };
}

/** "Once" at HH:MM: the next time the clock says it. */
function lpOnceAt(hhmm) {
  const t = new Date(now()), m = lpMins(hhmm);
  t.setHours(Math.floor(m / 60), m % 60, 0, 0);
  if (t.getTime() <= now()) t.setDate(t.getDate() + 1);
  return t.getTime();
}

// ---------- the view ----------
/** A loop's schedule in words ("every day 02:00 · next in 7h"). */
function lpWhen(l) {
  const sc = l.schedule;
  if (!sc?.every) return "";
  const at = lpHhmm(sc.at_min || 0);
  const what = sc.every === "head" ? "when HEAD changes" : sc.every === "daily" ? `every day ${at}` : sc.every === "weekly" ? `every ${LP_DAYS[sc.day % 7]} ${at}` : `once at ${at}`;
  return sc.paused ? `${what} · paused` : what;
}

/** Start found no folder for loop `l` on this Mac: what to do, in place (Choose folder…). */
const lpNoFolderLine = (l) => (lpNoFolder === l.id ? `<div class="lp-nofolder"><span>Cue couldn't find ${l.project ? `${esc(projLabel(l.project))}'s` : "its"} folder on this Mac. Choose it, and the loop starts there and keeps it.</span><button class="btn small primary" data-lp-choose="${esc(l.id)}">Choose folder…</button></div>` : "");

/** A loop can be edited while no run of it is under way (running or paused: Pause or Stop it first). */
const lpEditable = (id) => !(loopRuns || []).some((r) => r.loop_id === id && lpLive(r));

/** Edit: New loop's form, filled with the loop as it's kept; Save changes updates the same loop. */
function lpEdit(id) {
  const l = (loopsList || []).find((x) => x.id === id);
  if (!l || !lpEditable(id)) return;
  lp = lpFields(l, l.project);
  lp.cwdTyped = !!l.cwd;
  view = "loops"; lpDelArm = null;
  lpFind();
  renderMain();
  document.getElementById("lp-goal")?.focus();
}

// ---------- the loop's mark and its rounds ----------
/** The loop icon, the only copy of it on the Mac and the one Loops mark everywhere (#697: the Loops list, its page,
 *  loop cards in the Desk chat, a run's chip; the mocks' icon 2, "ring with a dot"): a closed thin ring (radius 5.2, stroke 1.3) with a filled dot (radius 2.5) on it at its upper
 *  right, 45°. 16 units, in the text's own color. Closed, so it never reads as a round arrow at 12-13px; unlike Cue's
 *  mark (a heavy open ring round a centered dot) its stroke is light, its middle empty and its dot on the ring.
 *  `moving`: a run is doing a round, so the dot travels slowly round the ring (styles/loops.css .lp-ic.run; still under
 *  prefers-reduced-motion). */
const lpIcon = (size = 14, moving = false) => `<svg class="lp-ic${moving ? " run" : ""}" width="${size}" height="${size}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><g><circle cx="8" cy="8" r="5.2"/><circle cx="11.68" cy="4.32" r="2.5" fill="currentColor" stroke="none"/></g></svg>`;
/** Past this many rounds the dots give way to the words alone ("round 9 of 12"). */
const LP_DOTS_MAX = 8;
/** A run's rounds as round dots: filled = done, ringed = the one under way, open = still to go. "" past LP_DOTS_MAX. */
function lpDots(r) {
  const live = lpLive(r);
  // Once it ended, its rounds are the ones it took: no open dots that read as rounds still to come.
  const n = live ? Math.max(r.max_rounds || 0, r.round || 0) : r.round || 0;
  if (!n || n > LP_DOTS_MAX) return "";
  const done = live ? Math.max(0, r.round - 1) : r.round;
  const cur = live && r.round ? r.round - 1 : -1;
  return `<span class="lp-dots" aria-hidden="true">${Array.from({ length: n }, (_, i) => `<i class="${i < done ? "d" : i === cur ? "c" : ""}"></i>`).join("")}</span>`;
}
/** Where its rounds stand, in words beside the dots. */
const lpRoundWords = (r) => (r.status === "stopped" && r.stop === "rounds" ? `used all ${r.max_rounds} rounds` : !r.round ? "before round 1" : lpLive(r) || r.stop === "decide" ? `round ${r.round} of ${r.max_rounds}` : lpPlural(r.round, "round"));

// ---------- runs ----------
const lpPlural = (n, w) => `${n} ${w}${n === 1 ? "" : "s"}`;
const lpDur = (ms) => { const m = Math.round(ms / 60000); return m < 1 ? `${Math.max(1, Math.round(ms / 1000))}s` : m < 60 ? `${m}m` : `${Math.floor(m / 60)}h ${m % 60}m`; };
const lpClock = (ms) => { const t = new Date(ms); return `${t.getHours()}:${String(t.getMinutes()).padStart(2, "0")}`; };
const lpSha = (s) => (s || "").slice(0, 7);
const lpUsd = (v) => `$${Number(v || 0) >= 100 || Number.isInteger(Number(v || 0)) ? Math.round(v || 0) : Number(v).toFixed(2)}`;
const lpTokens = (n) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : String(n || 0));
/** What it has used of its limits: "12m of 45m work · $1.20 of $10". Its time limit is work time (the run's clock,
 *  which stops while it waits on you), never the time on the wall. */
/** What run `r` has spent: its counted turns, and while it runs, what its lead's turn under way has used so far
 *  (src-tauri/src/hub/loops/loop_spend.rs live_usd, priced each half minute), so Money moves during a round. */
const lpSpent = (r) => (r?.spent_usd || 0) + (LP_ACTIVE.includes(r?.status) ? r?.live_usd || 0 : 0);
const lpUsed = (r) => `${lpDur(r.clock_ms || 0)} of ${r.time_min || LP_TIME}m work · ${lpRunOnCodex(r) ? `${lpTokens(r.tokens)} tokens` : `${lpUsd(lpSpent(r))} of ${lpUsd(r.spend_usd || LP_SPEND)}`}`;
/** A run led by a Codex (#1713): no cost to show (Codex reports none) and no spend limit, its tokens instead. */
const lpRunOnCodex = (r) => !r.spend_usd && (sessionOf(r.session_id)?.harness === "codex" || lpLoopOf(r)?.agent === "codex");
/** How long it waited on you, to now for a wait still open (src-tauri/src/db/loops.rs Run.waited_ms, wait_from, ask_from). */
const lpWaitedMs = (r) => (r.waited_ms || 0) + (r.wait_from ? Math.max(0, now() - r.wait_from) : 0) + (r.ask_from ? Math.max(0, now() - r.ask_from) : 0);
/** Its time, each kind named: "32m working · waited 36h for you". A run from before its waits were kept (books 0) says
 *  the time from its start to its end instead, as that, since nobody knows how much of it was waiting. */
function lpTimeWords(r) {
  const work = r.clock_ms > 0 ? `${lpDur(r.clock_ms)} working` : "";
  if ((r.books || 0) >= 1) { const w = lpWaitedMs(r); return [work, w >= 60000 ? `waited ${lpDur(w)} for you` : ""].filter(Boolean).join(" · "); }
  const span = (r.ended_ms || 0) - r.created_ms;
  return [work, r.ended_ms && span - (r.clock_ms || 0) >= 60000 ? `${lpDur(span)} start to end` : ""].filter(Boolean).join(" · ");
}
/** How many times it needed you (each decision that asked, each other wait: src-tauri/src/db/loops.rs Run::asked_you), or null for a
 *  run from before its waits were kept: then nothing is said, rather than "didn't need you" on a guess. */
const lpAskedYou = (r) => ((r.books || 0) >= 1 ? (r.decisions || []).filter((d) => d.asked).length + (r.waits || 0) : null);
/** An ended run's word on needing you: "Didn't need you." only when nothing asked you and On green didn't wait for you
 *  (SPEC v5 §8); "Asked you 3 times · waited 36h for you."; "" when Cue can't say. */
function lpNeededWords(r) {
  const n = lpAskedYou(r), old = (r.decisions || []).filter((d) => d.asked).length;
  if (n === 0) return r.on_green === "wait" ? "" : "Didn't need you.";
  if (n == null) return old ? `Asked you about ${lpPlural(old, "decision")}.` : "";
  const w = lpWaitedMs(r);
  return `Asked you ${n === 1 ? "once" : `${n} times`}${w >= 60000 ? ` · waited ${lpDur(w)} for you` : ""}.`;
}

/** Where a run stands, as one word and one color, the same on every surface (Loops, the band, the Board and Waiting
 *  cards, the chat's card): [color, word]. Colors: run (dark) under way, wait (dashed) held up, ok (green) ready to
 *  review or committed, bad (red) stopped for you, off (grey) set aside or discarded. */
function lpState(r) {
  switch (r.status) {
    case "working": case "checking": case "reviewing": return ["run", "running"];
    case "committing": return ["run", "committing"];
    case "limited": return ["wait", "usage limit"];
    case "paused": return ["wait", "paused"];
    case "held": return ["wait", "waiting"];
    case "green": return ["ok", "ready to review"];
    case "committed": return ["ok", "committed"];
    case "stopped": return ["bad", r.stop === "decide" ? "asks you first" : r.stop === "check" ? "choose its check" : r.stop === "ask" ? "asks you" : lpStopped(r)];
    case "aside": return ["off", "set aside"];
    case "reported": return ["ok", lpReportWord(r)];
    default: return ["off", "discarded"];
  }
}
/** A run that only reports, ended: told the Desk lead, or nothing failed. */
const lpReportWord = (r) => (/^Told/.test(r.why || "") ? "told the Desk lead" : "nothing failed");
/** A state's pill (off is the plain grey one). */
const lpStatePill = (r, words = lpState(r)[1]) => `<span class="lp-pill ${lpState(r)[0] === "off" ? "" : lpState(r)[0]}">${esc(words)}</span>`;
/** The pill after a run's goal: its state, and while it runs its round and step. */
function lpPill(r) {
  const of = r.round ? `round ${r.round} of ${r.max_rounds}` : "before round 1";
  if (LP_ACTIVE.includes(r.status) && r.status !== "limited") return lpStatePill(r, `${of}${r.step ? ` · ${r.step}` : ""}`);
  if (lpLive(r)) return lpStatePill(r, `${of} · ${r.status === "limited" ? r.step || "paused: usage limit" : r.status === "held" ? r.step || "waiting" : "paused"}`);
  return lpStatePill(r);
}

/** A round's check, as a mark and its counts. */
function lpCheckMark(rd, r) {
  // No check command: the reviewer's verdict is the round's.
  if (!r.check_cmd && rd.pass != null) return `<span class="lp-mark ${rd.pass ? "ok" : "bad"}">${rd.pass ? "done" : "not done"}</span><span class="lp-hint">the reviewer</span>`;
  if (rd.pass === true) return `<span class="lp-mark ok">pass</span>${rd.passed != null ? `<span class="lp-hint">${lpPlural(rd.passed, "test")}</span>` : ""}`;
  if (rd.pass === false) return `<span class="lp-mark bad">${rd.failed ? `${rd.failed} failing` : "fail"}</span>${rd.passed != null && rd.failed ? `<span class="lp-hint">${rd.passed} of ${rd.passed + rd.failed} pass</span>` : rd.exit == null ? `<span class="lp-hint">ended</span>` : `<span class="lp-hint">exit ${rd.exit}</span>`}`;
  if (rd.n === r.round && r.status === "checking") return `<span class="lp-mark run">checking</span>`;
  if (rd.n === r.round && LP_ACTIVE.includes(r.status)) return `<span class="lp-mark run">working</span>`;
  return `<span class="lp-mark wait">not run</span>`;
}

/** Minutes, by a run's own clock : "31 min", "65 min"; "" before the first. */
const lpMinWords = (ms) => (ms > 0 ? `${Math.max(1, Math.round(ms / 60000))} min` : "");
/** A stop in plain words: the list and the chat line say these. */
const LP_STOP_WORDS = {
  decide: "A decision waits for you", rounds: "Out of rounds", time: "Out of time", spend: "Out of budget", progress: "No progress", tests: "Tests changed",
  scope: "Out of scope", outside: "Changed files outside its folder", shared: "Files another loop or team is changing",
  premise: "The reviewer doubts the premise", reviewer: "The reviewer couldn't run", error: "Something went wrong",
  you: "You stopped it", mate: "Someone in the crew went quiet", check: "Its check needs choosing", ask: "It asks you",
};
/** "stopped" and what stopped it, in those words: just "stopped" when Cue doesn't know why,
 *  never "stopped · stopped". `sep` goes between the two (" · " on the list and its pill, ": " for an outcome). */
const lpStopped = (r, sep = " · ") => (LP_STOP_WORDS[r.stop] ? `stopped${sep}${LP_STOP_WORDS[r.stop].toLowerCase()}` : "stopped");
/** What a run that waits on you asks, in a few words: a decision's own text,
 *  the check to choose, or "stopped · " and what stopped it. */
function lpAsks(r) {
  if (r.status === "green") return "ready to review";
  if (r.stop === "decide") return (r.decisions || []).find((x) => x.status === "asking")?.text || "a decision waits";
  if (r.stop === "check") return "which check proves it’s done?";
  if (r.stop === "ask") return lpQuestion(r);
  return lpStopped(r);
}
/** The question its lead ended its turn on (src-tauri/src/hub/loops/runner.rs asks_you), without "It asks you: ". */
const lpQuestion = (r) => (r.why || "").replace(/^It asks you: /, "") || "a question waits";
/** What a live run is doing, in a few words: "setting up", "round 2 of 5", "paused", "waiting",
 *  "usage limit", "committing". */
const lpDoing = (r) => ({ paused: "paused", held: "waiting", limited: "usage limit", committing: "committing" })[r.status] || (r.round ? `round ${r.round} of ${r.max_rounds}` : "setting up");
/** How an ended run came out, in a few words. */
const lpOutcome = (r) => (r.status === "stopped" ? lpStopped(r, ": ") : lpState(r)[1]);

/** What changed since the run started, file by file. */
function lpChanged(r) {
  const c = r.changes, out = r.outside || [];
  // Files it changed outside its folder, each with its whole path: Discard never puts these back.
  const outside = out.length ? `<div class="lp-cap lp-out-cap">Outside its folder · ${lpPlural(out.length, "file")} · Discard doesn't undo these</div>${out.map((p) => `<div class="lp-file"><span class="lp-mono">${esc(p)}</span><span class="lp-hint">outside</span></div>`).join("")}` : "";
  if (!r.base) return `<div class="lp-box"><div class="lp-cap">What changed</div><div class="lp-hint">Its folder isn't a git repo with a commit, so Cue can't say.</div>${outside}</div>`;
  if (!c?.files?.length) return `<div class="lp-box"><div class="lp-cap">What changed</div><div class="lp-hint">Nothing in the folder changed.</div>${outside}</div>`;
  return `<div class="lp-box"><div class="lp-cap">What changed · ${lpPlural(c.files.length, "file")} +${c.add} −${c.del}</div>
    ${c.files.slice(0, 12).map((f) => `<div class="lp-file"><span class="lp-mono">${esc(f.path)}</span><span class="lp-mono">+${f.add}${f.del ? ` −${f.del}` : ""}</span></div>`).join("")}${c.files.length > 12 ? `<div class="lp-hint">and ${c.files.length - 12} more</div>` : ""}${outside}</div>`;
}

/** The last checked round's output, when it failed. */
function lpLastOut(r) {
  const rd = [...r.rounds].reverse().find((x) => x.pass != null);
  return rd && rd.pass === false && rd.tail ? `<div class="lp-box"><div class="lp-cap">Round ${rd.n} · the end of its output</div><pre class="lp-out">${esc(rd.tail)}</pre></div>` : "";
}

/** Send fixes: the box for your notes, open under the card's buttons. */
const lpFixBox = (r) => (lpFix?.id === r.id ? `<div class="lp-fix"><input id="lp-fix" class="lp-f" data-lp-fix="1" placeholder="What to fix: it goes to the lead as another round" value="${esc(lpFix.text)}" autocomplete="off" spellcheck="false"/>
  <div class="lp-acts"><button class="btn primary small" data-lp-act="fixes" data-lp-id="${esc(r.id)}">Send</button><button class="btn small" data-lp-fix-close="1">Cancel</button></div></div>` : "");

/** Your answer to its lead's question: a box under the question. */
const lpAnswerBox = (r) => `<input class="lp-f" data-lp-answer="${esc(r.id)}" value="${esc(lpAnswer?.id === r.id ? lpAnswer.text : "")}" placeholder="Your answer: it goes to its lead and the round carries on" aria-label="Your answer" autocomplete="off" spellcheck="false"/>`;
const lpBtn = (r, act, label, cls = "") => `<button class="btn ${cls}" data-lp-act="${act}" data-lp-id="${esc(r.id)}">${label}</button>`;
/** Whether a later run changed run `r`'s folder since (its own files, once it kept them): then it can't be discarded. */
function lpDiscardLater(r) {
  const own = lpOwnFiles(r);
  return (loopRuns || []).some((x) => x.id !== r.id && x.cwd === r.cwd && x.created_ms > r.created_ms && x.status !== "discarded" && (lpLive(x) || x.changes?.files?.length)
    && (!r.own_kept || lpTheirs(x).some((f) => own.includes(f))));
}
/** Discard's second press, in words: what it undoes. */
const lpDiscardLabel = (r) => { const n = lpOwnFiles(r).length; return n ? `Discard: undo ${lpPlural(n, "file")} in its folder (kept in git first)` : "Nothing to undo — end this run"; };
/** Discard, and its second press saying what it does: what it undoes in the folder (kept in git first), or that there's
 *  nothing to undo; never the files outside the folder, named when there are any. */
function lpDiscard(r) {
  if (lpDiscardLater(r)) return `<span class="lp-hint">Can't discard: a later run changed this folder since. Set it aside instead.</span>`;
  if (lpDiscArm !== r.id) return `<button class="btn deny" data-lp-disc="${esc(r.id)}">Discard</button>`;
  const n = lpOwnFiles(r).length, out = r.outside?.length || 0, left = (r.changes?.files?.length || 0) - n;
  const label = lpDiscardLabel(r);
  const hint = (t) => `<span class="lp-hint">${t}</span>`;
  return `${left > 0 ? hint(left === 1 ? "Leaves the file another session changed there as it is" : `Leaves the ${left} files other sessions changed there as they are`) : ""}${out ? hint(out === 1 ? "Leaves the file outside its folder as it is" : `Leaves the ${out} files outside its folder as they are`) : ""}<button class="btn deny" data-lp-act="discard" data-lp-id="${esc(r.id)}">${label}</button>`;
}
/** The files changed in run `r`'s folder since it began that are its own (#986): the ones its lead or a teammate
 *  wrote; every one for a run from before Cue kept them. The rest are another session's: Commit and Discard leave them. */
const lpOwnFiles = (r) => (r.changes?.files || []).map((f) => f.path).filter((p) => !r.own_kept || (r.own || []).includes(p));
/** The files run `x` works on: its own, or all it saw changed (a run from before Cue kept its own). */
const lpTheirs = (x) => (x.own_kept ? x.own || [] : (x.changes?.files || []).map((f) => f.path));
/** Diff: the run's own changes since it began, over the page (lpShowFile). */
const lpDiffBtn = (r) => `<button class="btn" data-lp-diff="${esc(r.id)}">Diff</button>`;
const lpFixBtn = (r, primary) => `<button class="btn ${primary ? "primary" : ""}" data-lp-fix-open="${esc(r.id)}">Send fixes</button>`;

/** The reviewer's last pass (E13): blocking first, each with its file:line; or why it couldn't run. */
function lpReview(r) {
  const rv = [...r.rounds].reverse().find((x) => x.review)?.review;
  if (!rv) return r.reviewer_model === "off" ? "" : "";
  const order = { blocking: 0, "should-fix": 1, note: 2 };
  const list = [...rv.findings].sort((a, b) => order[a.severity] - order[b.severity]);
  const blocking = list.filter((f) => f.severity === "blocking").length;
  return `<div class="lp-box lp-review"><div class="lp-cap">Reviewer's ${lpNeeds(r) || lpEnded(r) ? "final " : ""}pass · ${esc(rv.model || "the lead's model")}${rv.usd ? ` · ${lpUsd(rv.usd)}` : ""}</div>
    ${rv.error ? `<div class="lp-hint">It couldn't review: ${esc(rv.error)}</div>` : `<div class="lp-li"><b>${blocking ? `${lpPlural(blocking, "blocking finding")}.` : "No blocking findings."}</b></div>`}
    ${list.map((f) => `<div class="lp-li"><span class="lp-sev ${f.severity === "blocking" ? "bad" : ""}">${esc(f.severity)}</span><span>${f.file ? `<span class="lp-mono">${esc(f.file)}</span> · ` : ""}${esc(f.text)}</span></div>`).join("")}
    ${rv.premise && !rv.error ? `<div class="lp-li"><span class="lp-sev">premise</span><span>${esc(rv.premise)}</span></div>` : ""}</div>`;
}

/** A name for the new branch a run on main commits on: loop/<goal's first words>-MMDD. */
function lpBranchName(r) {
  const words = r.goal.toLowerCase().replace(/[^a-z0-9 ]/g, " ").split(/\s+/).filter(Boolean).slice(0, 3).join("-") || "fix";
  const d = new Date(r.ended_ms || now());
  return `loop/${words}-${String(d.getMonth() + 1).padStart(2, "0")}${String(d.getDate()).padStart(2, "0")}`;
}
/** Its folder is on main (or master): commit goes on a new branch. */
const lpOnMain = (r) => ["main", "master"].includes(r.branch) || /^It's on (main|master)/.test(r.why || "");

/** The result, once a run has ended (E13 green, E14 committed, E15 not green). */
function lpResult(r) {
  const rounds = [lpPlural(r.round, "round"), lpTimeWords(r), lpSpent(r) ? lpUsd(lpSpent(r)) : ""].filter(Boolean).join(" · ");
  if (r.status === "green") {
    const last = [...r.rounds].reverse().find((x) => x.pass);
    const main = lpOnMain(r);
    const branchBox = lpBranch?.id === r.id ? `<div class="lp-fix"><label class="lp-hint" for="lp-branch">A new branch for it, from here</label><input id="lp-branch" class="lp-f lp-mono" data-lp-branch="1" value="${esc(lpBranch.name)}" autocomplete="off" spellcheck="false"/>
      <div class="lp-acts"><button class="btn primary small" data-lp-act="commit" data-lp-id="${esc(r.id)}">Make it and commit there</button><button class="btn small" data-lp-branch-close="1">Cancel</button></div></div>` : "";
    const commit = !r.base ? "" : main ? `<button class="btn primary" data-lp-branch-open="${esc(r.id)}">Commit on a new branch</button>` : lpBtn(r, "commit", `Commit${r.branch ? ` on ${esc(r.branch)}` : ""}`, "primary");
    return `<div class="lp-result">
      <div class="lp-res-t">${r.check_cmd ? `Done: <span class="lp-mono">${esc(r.check_cmd)}</span> passes${last?.passed != null ? ` · ${lpPlural(last.passed, "test")}` : ""}.` : `Done: the reviewer says ${esc(r.done_when || "it's done")}.`}</div>
      <div class="lp-hint">${esc(rounds)}${r.why ? ` · ${esc(r.why)}` : ""}</div>
      ${lpReview(r)}${lpChanged(r)}
      <div class="lp-res-acts">${commit}${lpDiffBtn(r)}${lpFixBtn(r)}${lpBtn(r, "aside", "Set aside")}<span class="grow"></span><span class="lp-hint">Pushing stays yours.</span>${lpDiscard(r)}</div>${branchBox}${lpFixBox(r)}
    </div>`;
  }
  if (r.status === "committed") {
    return `<div class="lp-result">
      <div class="lp-res-t">Committed on green${r.commit ? `: <span class="lp-mono">${esc(lpSha(r.commit))}</span>` : ""}${r.branch ? ` on <span class="lp-mono">${esc(r.branch)}</span>` : ""}, not pushed.</div>${r.committed_ms && r.ended_ms && r.committed_ms - r.ended_ms >= 60000 ? `<div class="lp-hint">Green ${esc(lpPast(r.ended_ms))}; committed ${esc(lpPast(r.committed_ms))}.</div>` : ""}
      <div class="lp-hint">${esc(rounds)} · ${r.check_cmd ? `<span class="lp-mono">${esc(r.check_cmd)}</span> passes` : "the reviewer judged it done"}</div>
      ${lpReview(r)}${lpChanged(r)}
      <div class="lp-res-acts">${lpDiffBtn(r)}${lpFixBtn(r)}</div>${lpFixBox(r)}
    </div>`;
  }
  if (r.status === "discarded") {
    const out = r.outside || [];
    const left = r.left || [], mono = (ps) => ps.map((p) => `<span class="lp-mono">${esc(p)}</span>`).join(", ");
    const said = !lpOwnFiles(r).length ? "Ended: there was nothing of its own in its folder to undo." : out.length ? "Discarded: its folder is reset to where the loop started." : left.length ? "Discarded: the files it changed are back as they were when the loop started." : "Discarded: the folder is back as it was when the loop started.";
    return `<div class="lp-result"><div class="lp-res-t">${said}</div>${left.length ? `<div class="lp-hint">Left as they are, changed by another session: ${mono(left)}</div>` : ""}${out.length ? `<div class="lp-hint">Not undone, outside its folder: ${mono(out)}</div>` : ""}${r.kept ? `<div class="lp-hint">What it changed, its new files too, is kept in git: <span class="lp-mono">git checkout ${esc(lpSha(r.kept))} -- .</span> brings it back.</div>` : ""}</div>`;
  }
  if (r.status === "stopped") return lpStopCard(r, rounds);
  if (r.status === "reported") {
    // What it found (#1061): the same short list as Now's, at the chat's own size, no box of its own.
    const found = lpvFindings((r.rounds || []).flatMap((x) => x.found || []));
    return `<div class="lp-result"><div class="lp-res-t">${esc(r.why || "Finished.")}</div><div class="lp-hint">${esc(rounds)} · it finds and reports; nothing is changed or committed</div>
      ${found.length ? `<div class="lp-found" data-lp-found><div class="lp-cap">What it found</div>${lpvFoundList(found, LPV_FEW, "lpv-fl-chat")}</div>` : ""}${lpLastOut(r)}</div>`;
  }
  return `<div class="lp-result">
    <div class="lp-res-t">Set aside: its changes stay in the folder.</div>
    <div class="lp-hint">${esc(rounds)} · not green; nothing here is committed</div>
    ${lpLastOut(r)}${lpChanged(r)}
    <div class="lp-res-acts">${lpFixBtn(r, true)}${lpDiffBtn(r)}<span class="grow"></span>${lpDiscard(r)}</div>${lpFixBox(r)}
  </div>`;
}

// ---------- Decisions it made ----------
/** When something fails: its lead fixes it, or it tells the Desk lead (a loop that only finds and reports). */
const LP_REPORT = [["fix", "Fix it"], ["tell", "Tell the Desk lead"]];
/** The loop's decisions setting: which of its lead's calls wait for you before it acts. */
const LP_DECIDE = [["oneway", "Ask me about one-way decisions"], ["every", "Ask me about every decision"], ["none", "Decide everything and log it"]];
const LP_DECIDE_HINT = {
  oneway: "Reversible calls go ahead and are logged here. One-way ones (a push, a deploy, deleting data, anything outside its folder) wait for you before it acts.",
  every: "Every call waits for you before it acts: for a project where nothing can be undone.",
  none: "For a project where everything can be undone: it decides and logs each call. Cue still stops it before a push, a deploy, deleting data or a file outside its folder.",
};
/** A decision's kind as a small capsule: reversible, or one-way (why is said in words beside it, never a tooltip). */
function lpKind(d) {
  if (d.kind !== "one-way" && d.kind !== "reversible") return "";
  return `<span class="lp-kind ${d.kind === "one-way" ? "ow" : "rev"}">${d.kind}</span>`;
}
/** The run whose long decision list is unfolded, and the Change box open on one decision ({ id, did, text }). */
let lpDecOpen = null, lpChange = null;
/** More decisions than this fold to their count. */
const LP_DEC_FOLD = 4;
/** Its work is committed or thrown away: a change becomes a new loop, not a round. */
const lpSealed = (r) => r.status === "committed" || r.status === "discarded";
/** Thrown away or set aside: its decisions are what it was, read only (nothing to keep or change). */
const lpDecRO = (r) => r.status === "discarded" || r.status === "aside";

/** What became of a decision you changed. */
function lpDecFate(r, d) {
  if (d.status === "asking") return `<div class="lp-dec-fate"><span class="lp-mark wait">waits for you</span><span class="lp-hint">it hasn't acted on this: answer it above</span></div>`;
  if (d.status === "approved") return `<div class="lp-dec-fate"><span class="lp-sev">you</span><span>approved</span>${d.told ? "" : `<span class="lp-hint">· goes to it when its turn ends</span>`}</div>`;
  if (d.status === "declined") return `<div class="lp-dec-fate"><span class="lp-sev">you</span><span>stopped it here</span></div>`;
  if (d.status !== "changed") return "";
  if (d.asked) return `<div class="lp-dec-fate"><span class="lp-sev">you</span><span>${esc(d.change)}</span><span class="lp-hint">· ${d.told ? "sent instead, before it acted" : "goes to it when its turn ends"}</span></div>`;
  const fate = d.applied_round ? `sent with round ${d.applied_round}` : lpSealed(r) ? "not redone here: it's committed" : lpLive(r) ? "will apply next round" : "waits for its round";
  return `<div class="lp-dec-fate"><span class="lp-sev">you</span><span>${esc(d.change)}</span><span class="lp-hint">· ${fate}</span></div>`;
}

/** The Change box on decision `d`: what you want instead, and what changing it costs. */
function lpChangeBox(r, d) {
  if (lpChange?.id !== r.id || lpChange?.did !== d.id) return "";
  const later = r.round - d.round;
  if (d.status === "asking") {
    return `<div class="lp-fix lp-change"><input id="lp-change" class="lp-f" data-lp-change-text="1" placeholder="What it should do instead" value="${esc(lpChange.text)}" autocomplete="off" spellcheck="false"/>
    <div class="lp-hint">It hasn't done it: your words go to its lead now, and it carries on with round ${r.round}.</div>
    <div class="lp-acts"><button class="btn primary small" data-lp-decide="change" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">Do this instead</button><button class="btn small" data-lp-change-close="1">Cancel</button></div></div>`;
  }
  const cost = lpSealed(r) ? "Its work is committed: this starts a new loop with your change; history stays as it is."
    : later > 0 ? `made in round ${d.round} of ${r.round} — later rounds built on it may be redone`
    : `made in round ${d.round}, the round ${lpLive(r) ? "under way" : "it ended in"} — only that round's work is redone`;
  const go = lpSealed(r) ? "New loop from this" : lpLive(r) ? "Change next round" : "Change and redo";
  return `<div class="lp-fix lp-change"><input id="lp-change" class="lp-f" data-lp-change-text="1" placeholder="What you want instead" value="${esc(lpChange.text)}" autocomplete="off" spellcheck="false"/>
    <div class="lp-hint">${esc(cost)}</div>
    <div class="lp-acts"><button class="btn primary small" data-lp-decide="change" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">${go}</button><button class="btn small" data-lp-change-close="1">Cancel</button></div></div>`;
}

/** One decision: its round, who made it, what and why, the files, the reviewer's flag, Keep and Change. */
function lpDecision(r, d) {
  if (lpDecRO(r) || d.asked) return lpDecLine(r, d, "");
  const kept = d.status === "kept";
  const keep = d.status === "changed" ? "" : `<button class="btn small ${kept ? "lp-kept" : ""}" data-lp-decide="keep" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}" aria-pressed="${kept}">${kept ? "✓ Kept" : "✓ Keep"}</button>`;
  const change = lpChange?.did === d.id && lpChange?.id === r.id ? "" : `<button class="btn small" data-lp-change="${esc(d.id)}" data-lp-id="${esc(r.id)}">Change</button>`;
  return lpDecLine(r, d, keep + change);
}

/** A decision's lines, with `acts` (Keep, Change; none when read only). */
function lpDecLine(r, d, acts) {
  const why = [d.why, d.files?.length ? d.files.join(", ") : ""].filter(Boolean);
  return `<div class="lp-dec ${esc(d.status || "open")}" data-dec="${esc(d.id)}">
    <div class="lp-dec-top"><span class="lp-sev">round ${d.round} of ${d.of || r.max_rounds}</span>${d.by ? `<span class="lp-sev">${esc(d.by)}</span>` : ""}${lpKind(d)}<span class="lp-dec-t">${esc(d.text)}</span><span class="grow"></span>${acts}</div>
    ${why.length ? `<div class="lp-hint lp-dec-why">${d.why ? esc(d.why) : ""}${d.why && d.files?.length ? " · " : ""}${d.files?.length ? `<span class="lp-mono">${esc(d.files.join(", "))}</span>` : ""}</div>` : ""}
    ${d.cue && d.status !== "asking" ? `<div class="lp-hint">Cue counts it one-way: ${esc(d.cue)}</div>` : ""}
    ${d.risky ? `<div class="lp-li"><span class="lp-sev bad">risky</span><span>the reviewer: ${esc(d.risky)}</span></div>` : ""}
    ${lpDecFate(r, d)}${d.status === "asking" ? "" : lpChangeBox(r, d)}
  </div>`;
}

/** "Decisions it made": the calls its lead (and its teammates) made that the goal didn't settle, newest first; a long
 * list folds to its count. */
function lpDecisions(r) {
  const all = [...(r.decisions || [])].reverse();
  if (!all.length) return "";
  const open = all.filter((d) => d.status === "open").length, ow = all.filter((d) => d.kind === "one-way").length, risky = all.filter((d) => d.risky).length;
  const counts = [lpPlural(all.length, "decision"), open && !lpDecRO(r) ? `${open} open` : "", ow ? `${ow} one-way` : "", risky ? `${risky} risky` : ""].filter(Boolean).join(" · ");
  if (all.length > LP_DEC_FOLD && lpDecOpen !== r.id) {
    return `<div class="lp-box lp-decs"><button class="lp-cap lp-fold" data-lp-decs="${esc(r.id)}" aria-expanded="false">▸ Decisions it made · ${esc(counts)}</button></div>`;
  }
  const head = all.length > LP_DEC_FOLD ? `<button class="lp-cap lp-fold" data-lp-decs="${esc(r.id)}" aria-expanded="true">▾ Decisions it made · ${esc(counts)}</button>` : `<div class="lp-cap">Decisions it made · ${esc(counts)}</div>`;
  return `<div class="lp-box lp-decs">${head}${all.map((d) => lpDecision(r, d)).join("")}</div>`;
}

/** Keep or Change a decision; on a committed run, Change opens New loop with your change in its goal. */
async function lpDecide(id, did, act) {
  const r = (loopRuns || []).find((x) => x.id === id), d = r?.decisions?.find((x) => x.id === did);
  const text = act === "change" ? (lpChange?.text || "").trim() : "";
  if (act === "change" && !text) return toast("Say what you want instead");
  try {
    const said = await invoke("loop_decide", { id, decision: did, act, text });
    if (act === "change") lpChange = null;
    if (act === "change" && r && lpSealed(r) && d.status !== "asking") {
      const l = (loopsList || []).find((x) => x.id === r.loop_id) || {};
      return lpOpen({ ...l, id: "", schedule: null, project: r.project, goal: `${r.goal} — not ${d.text}: ${text}`, check_cmd: r.check_cmd, max_rounds: r.max_rounds, on_green: r.on_green, cwd: r.cwd, sources: { goal: "New loop from this: your change to its decision" } });
    }
    toast(said);
  } catch (e) { toast(`Couldn't ${{ keep: "keep it", approve: "approve it", stop: "stop it" }[act] || "change it"}: ${e}`); }
  renderMain();
}

/** The other side of a shared-files stop, by name ("Lint sweep", "rows"). */
const lpOther = (r) => (r.stop_with || "the other").split(" · ")[0];

/** A budget's meter (D10): its name, how full, and in words. */
const lpMeter = (name, part, words) => `<div class="lp-bud"><span class="lp-hint">${name}</span><div class="lp-meter"><b class="${part >= 1 ? "full" : ""}" style="width:${Math.round(Math.min(1, part) * 100)}%"></b></div><span class="lp-mono">${esc(words)}</span></div>`;
const lpTakeOver = (r, primary) => `<button class="btn ${primary ? "primary" : ""}" data-lp-act="takeover" data-lp-id="${esc(r.id)}">Take over</button>`;

/** Where a stopped run got to: what still fails, and the reviewer's word. */
function lpGotTo(r) {
  const last = r.rounds.find((x) => x.n === r.round) || {};
  const rv = last.review;
  const fails = last.failing?.length ? `Still failing: ${last.failing.slice(0, 4).map((n) => `<span class="lp-mono">${esc(n)}</span>`).join(", ")}${last.failing.length > 4 ? ` and ${last.failing.length - 4} more` : ""}.` : last.pass === false ? "The check still fails." : last.pass ? "The check passes." : "Its round hadn't reached the check.";
  return `<div class="lp-got"><b>Where it got to:</b> ${fails}${rv ? ` The reviewer's last pass had ${rv.findings.some((f) => f.severity === "blocking") ? lpPlural(rv.findings.filter((f) => f.severity === "blocking").length, "blocking finding") : "no blocking findings"}.` : ""}</div>`;
}

/** A stop's card (D9 no progress, D10 a budget, D12 files it shouldn't touch, the premise, the rest): why, what it
 *  did, and the choices that fit. */
function lpStopCard(r, rounds) {
  const kind = r.stop || "you";
  if (kind === "check") return lpCheckCard(r);
  if (kind === "decide") return lpDecideCard(r);
  if (kind === "ask") return `<div class="lp-result stop"><div class="lp-res-t">${esc(lpQuestion(r))}</div><div class="lp-hint">${esc(rounds)} · its lead asks you before it goes on · nothing here is committed</div>${lpAnswerBox(r)}<div class="lp-res-acts">${lpBtn(r, "answer", "Send answer", "primary")}${lpTakeOver(r)}${lpDiffBtn(r)}<span class="grow"></span>${lpDiscard(r)}</div><div class="lp-hint">Send answer: your words go to its lead and the round carries on. Take over: you type to its lead.</div></div>`;
  const head = `<div class="lp-res-k">${esc(lpStopHead(r))}</div><div class="lp-res-t">${esc(r.why || "Stopped.")}</div><div class="lp-hint">${esc(rounds)} · nothing here is committed</div>`;
  const tail = (btns, note = "") => `<div class="lp-res-acts">${btns}<span class="grow"></span>${lpDiscard(r)}</div>${note ? `<div class="lp-hint">${note}</div>` : ""}${lpFixBox(r)}`;
  if (kind === "rounds" || kind === "time" || kind === "spend") {
    const more = kind === "time" ? "15 more minutes" : "One more round";
    const raise = kind === "spend" ? `<span class="lp-raise"><button class="btn" data-lp-act="more" data-lp-id="${esc(r.id)}" data-lp-raise="1">Raise spend to</button><input class="lp-f" data-lp-raise-to="1" value="${esc(lpRaise || lpUsd((r.spend_usd || LP_SPEND) * 1.6))}" aria-label="New spend budget" autocomplete="off"/></span>` : "";
    const perRound = r.round ? lpSpent(r) / r.round : 0;
    return `<div class="lp-result stop">${head}
      ${lpMeter("Spend", (lpSpent(r) || 0) / (r.spend_usd || LP_SPEND), `${lpUsd(lpSpent(r))} of ${lpUsd(r.spend_usd || LP_SPEND)} · ${lpTokens(r.tokens)} tokens`)}
      ${lpMeter("Rounds", r.round / r.max_rounds, `${r.round} of ${r.max_rounds}`)}
      ${lpMeter("Work time", (r.clock_ms || 0) / ((r.time_min || LP_TIME) * 60000), `${lpDur(r.clock_ms || 0)} of ${r.time_min || LP_TIME}m`)}
      ${lpGotTo(r)}${lpLastOut(r)}${lpChanged(r)}
      ${tail(kind === "spend" ? `${raise}${lpDiffBtn(r)}` : `${lpBtn(r, "more", more, "primary")}${lpDiffBtn(r)}`, kind === "spend" ? "" : `${more} raises its limit and sends what still fails back as the next round${perRound ? ` (about ${lpUsd(perRound)} a round so far)` : ""}. Diff shows what is there now.`)}
    </div>`;
  }
  if (kind === "progress") {
    const two = r.rounds.slice(-2);
    const box = (x) => `<div class="lp-box"><div class="lp-cap">Round ${x.n}${x.notes ? " · your notes" : ""}</div>${x.said ? `<div class="lp-said">${esc(x.said)}</div>` : ""}${x.review?.findings?.some((f) => f.severity === "blocking") ? `<div class="lp-hint">blocking: ${esc(x.review.findings.find((f) => f.severity === "blocking").text)}</div>` : ""}<pre class="lp-out">${esc((x.failing?.length ? x.failing.map((n) => `✗ ${n}`).join("\n") : x.tail || "(no output)").slice(-1200))}</pre></div>`;
    return `<div class="lp-result stop">${head}
      <div class="lp-hint">Going round again is unlikely to help, so the loop stopped instead of using its budget. Here is what each round tried.</div>
      <div class="lp-two">${two.map(box).join("")}</div>${lpChanged(r)}
      ${tail(`${lpTakeOver(r, true)}<button class="btn" data-lp-fix-open="${esc(r.id)}">Change the plan</button>${lpDiffBtn(r)}`, "Take over: you type to the loop's lead; Resume when you're done. Change the plan: your notes go to it as the next round. Discard puts the folder back as it was when the loop started.")}
    </div>`;
  }
  if (kind === "tests" || kind === "scope" || kind === "shared" || kind === "outside") {
    const files = (r.stop_files || []).filter((f) => !f.startsWith("@"));
    const table = files.length ? `<div class="lp-ft-wrap"><div class="lp-ft h"><span>File</span><span>${kind === "shared" ? "Also being changed by" : kind === "tests" ? "Why" : kind === "outside" ? "Where" : "Scope"}</span></div>${files.map((f) => `<div class="lp-ft"><span class="lp-mono">${esc(f)}</span><span>${kind === "shared" ? esc(r.stop_with) : kind === "tests" ? "a test file it edited" : kind === "outside" ? "outside its folder" : r.stop_with ? `${esc(r.stop_with)}'s file` : "outside its scope"}</span></div>`).join("")}</div>` : "";
    const acts = kind === "tests" ? `${lpBtn(r, "allow", "Fine, continue", "primary")}${lpTakeOver(r)}${lpDiffBtn(r)}`
      : kind === "scope" ? `${lpBtn(r, "allow", "Allow for the loop", "primary")}${lpBtn(r, "leave", "No: put them back")}${lpTakeOver(r)}${lpDiffBtn(r)}`
      : kind === "outside" ? `${lpBtn(r, "allow", "They're fine: carry on", "primary")}${lpBtn(r, "leave", "Ask it to put them back")}${lpTakeOver(r)}${lpDiffBtn(r)}`
      : `${r.stop_with_id ? lpBtn(r, "wait", `Wait for ${esc(lpOther(r))}`, "primary") : ""}${r.stop_with_id && !r.stop_with_id.startsWith("team:") ? lpBtn(r, "pause_other", `Pause ${esc(lpOther(r))}`) : ""}${lpBtn(r, "leave", "Leave those files out", r.stop_with_id ? "" : "primary")}${lpTakeOver(r)}${lpDiffBtn(r)}${lpBtn(r, "allow", "Go ahead anyway")}`;
    const note = kind === "shared" && r.stop_with_id ? `Wait: it starts again when ${esc(lpOther(r))} ${r.stop_with_id.startsWith("team:") ? "is committed or set aside" : "ends its round"}. Leave those files out: it puts them back as the next round. Go ahead anyway: both change them; the second commit will need a merge.` : kind === "tests" ? "Fine, continue: those edits were right; the round is looked at again. Take over: you type to its lead." : kind === "scope" ? "Allow: those files are the loop's from now on. No: it puts them back as the next round." : kind === "outside" ? "Carry on: those edits stand and the round is looked at again. Ask it to put them back: its lead undoes them as the next round. Discard resets only its folder; it can't undo these." : "Leave those files out: it puts them back as the next round. Go ahead anyway: both change them; the second commit will need a merge.";
    return `<div class="lp-result stop">${head}${table}${lpChanged(r)}${tail(acts, note)}</div>`;
  }
  if (kind === "reviewer") {
    const main = lpOnMain(r) || r.branch === "main" || r.branch === "master";
    const commit = main ? `<button class="btn" data-lp-branch-open="${esc(r.id)}">Commit anyway…</button>` : lpBtn(r, "commit", "Commit anyway");
    const branchBox = lpBranch?.id === r.id ? `<div class="lp-fix"><label class="lp-hint" for="lp-branch">A new branch for it, from here</label><input id="lp-branch" class="lp-f lp-mono" data-lp-branch="1" value="${esc(lpBranch.name)}" autocomplete="off" spellcheck="false"/>
      <div class="lp-acts"><button class="btn primary small" data-lp-act="commit" data-lp-id="${esc(r.id)}">Make it and commit there</button><button class="btn small" data-lp-branch-close="1">Cancel</button></div></div>` : "";
    return `<div class="lp-result stop">${head}
      <div class="lp-hint">The check passed, but nobody has reviewed the change. A review that couldn't run never counts as a pass, so nothing was committed.</div>${lpChanged(r)}
      ${tail(`${lpBtn(r, "rereview", "Retry review", "primary")}${commit}${lpDiffBtn(r)}${lpBtn(r, "aside", "Stop here")}`, "Stop here keeps its changes in the folder, uncommitted.")}${branchBox}
    </div>`;
  }
  if (kind === "premise") {
    return `<div class="lp-result stop">${head}${lpReview(r)}${lpChanged(r)}
      ${tail(`${lpTakeOver(r, true)}<button class="btn" data-lp-fix-open="${esc(r.id)}">Adjust the goal</button>${lpDiffBtn(r)}`, "The checks pass, but the reviewer says the work isn't what the goal meant. Adjust the goal: your words go to it as the next round.")}
    </div>`;
  }
  return `<div class="lp-result stop">${head}${lpLastOut(r)}${lpChanged(r)}${tail(`${lpFixBtn(r, true)}${lpDiffBtn(r)}${lpBtn(r, "aside", "Set aside")}`)}</div>`;
}

/** A decision that waits for you before it's acted on (a "decide" stop): what it would do and why, Approve (it goes
 *  ahead in this same round), Change (what to do instead) or Stop (it ends here, its changes kept). */
function lpDecideCard(r) {
  const asks = (r.decisions || []).filter((d) => d.status === "asking");
  const one = (d) => {
    const kindWhy = d.cue ? `Cue counts it one-way: ${d.cue}${d.kind_why && d.kind_why !== d.cue ? ` (its lead: ${d.kind_why})` : ""}` : d.kind === "one-way" ? `One-way: ${d.kind_why || "it can't be undone from its folder"}` : d.kind === "reversible" ? `Reversible${d.kind_why ? `: ${d.kind_why}` : ""} · this loop asks about every decision` : "This loop asks about every decision";
    const changing = lpChange?.id === r.id && lpChange?.did === d.id;
    return `<div class="lp-ask" data-dec="${esc(d.id)}">
      <div class="lp-dec-top">${lpKind(d)}${d.by ? `<span class="lp-sev">${esc(d.by)}</span>` : ""}<span class="lp-dec-t">${esc(d.text)}</span></div>
      ${d.why ? `<div class="lp-kv"><span class="lp-lab">Why</span><span>${esc(d.why)}</span></div>` : ""}
      ${d.does ? `<div class="lp-kv"><span class="lp-lab">It would run</span><div class="lp-code">${esc(d.does)}</div></div>` : ""}
      ${d.files?.length ? `<div class="lp-kv"><span class="lp-lab">Files</span><span class="lp-mono">${esc(d.files.join(", "))}</span></div>` : ""}
      <div class="lp-hint">${esc(kindWhy)}</div>
      ${changing ? lpChangeBox(r, d) : `<div class="lp-res-acts"><button class="btn primary" data-lp-decide="approve" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">Approve</button><button class="btn" data-lp-change="${esc(d.id)}" data-lp-id="${esc(r.id)}">Change</button><button class="btn deny" data-lp-decide="stop" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">Stop</button></div>`}
    </div>`;
  };
  return `<div class="lp-result stop"><div class="lp-res-t">${esc(asks.length > 1 ? `${asks.length} decisions wait for you before it acts on them` : "It wants to do this, and waits for you first")}</div>
    <div class="lp-hint">Round ${r.round} of ${r.max_rounds} · it hasn't done ${asks.length > 1 ? "these" : "this"} · nothing here is committed</div>
    ${asks.map(one).join("")}
    <div class="lp-hint">Approve: it goes ahead, in this same round. Change: it does what you say instead. Stop: it doesn't, and the run ends here with its changes kept in the folder.</div>
    ${lpChanged(r)}
  </div>`;
}

/** Before round 1, its lead's proposed check command (a "check" stop): Use this, Edit, or Let the reviewer judge. With
 *  none proposed, the box to write one is open. */
function lpCheckCard(r) {
  const editing = lpCheckEdit?.id === r.id || !r.proposed;
  const box = editing
    ? `<input id="lp-check-use" class="lp-f lp-mono" data-lp-check-use="${esc(r.id)}" value="${esc(lpCheckEdit?.id === r.id ? lpCheckEdit.text : r.proposed || "")}" placeholder="A command that exits 0 once it's done" aria-label="Check command" autocomplete="off" spellcheck="false"/>`
    : `<div class="lp-code">${esc(r.proposed)}</div>`;
  return `<div class="lp-result stop"><div class="lp-res-t">${esc(r.why || "Choose how Cue tells it's done.")}</div>
    ${box}
    <div class="lp-res-acts">${lpBtn(r, "usecheck", "Use this", "primary")}${editing ? "" : `<button class="btn" data-lp-check-edit="${esc(r.id)}">Edit</button>`}${lpBtn(r, "judge", "Let the reviewer judge")}<span class="grow"></span>${lpDiscard(r)}</div>
    <div class="lp-hint">Use this: Cue runs it after each round; exit 0 means done. Let the reviewer judge: no command; a fresh agent reads the work each round and decides from your words. Either is kept on the loop for next time.</div>
  </div>`;
}

/** How a run is told it's done, for its view's header line (the command itself behind "show command", below). */
const lpDoneLine = (r) => (r.check_cmd ? `checks itself with a command${r.reviewer_model === "off" ? "" : " · reviewer"}` : r.round === 0 ? (r.status === "stopped" ? "no check command yet: yours to choose below" : "its lead is proposing a check command") : "no check command: the reviewer judges each round");

/** A round's time, each kind named: its work time once kept ("14m working"), else only when it ran by the clock
 *  ("16:20–16:26"), never a duration that may hold waits on you. */
function lpRoundTime(r, rd, live) {
  if ((r.books || 0) >= 1) return `${lpClock(rd.started_ms)} · ${lpDur(rd.work_ms || 0)} working${!rd.checked_ms && live && rd.n === r.round ? " · now" : ""}`;
  return rd.checked_ms ? `${lpClock(rd.started_ms)}–${lpClock(rd.checked_ms)}` : live ? `${lpClock(rd.started_ms)} · now` : `${lpClock(rd.started_ms)} · ended before its check`;
}

/** A run's whole record: done when, how it checks itself, its limits and folder, the AI's instructions, what it used,
 *  its result (`result`: the run view's), its decisions (Keep,
 *  Change), each round (its time, check, reviewer, your notes), and while it runs the last output and review. The run
 *  view is this under its head. */
function lpRunDetails(r, result) {
  const live = lpLive(r);
  const rows = r.rounds.map((rd) => {
    const when = lpRoundTime(r, rd, live);
    const rv = rd.review, nb = rv?.findings?.filter((f) => f.severity === "blocking").length || 0;
    const review = rv ? `<span class="lp-mark ${rv.error ? "wait" : nb ? "bad" : "ok"}">${rv.error ? "reviewer: couldn't" : nb ? `reviewer: ${nb} blocking` : "reviewer: clean"}</span>` : rd.n === r.round && r.status === "reviewing" ? `<span class="lp-mark run">reviewing</span>` : "";
    return `<div class="lp-round ${rd.n === r.round && live ? "now" : ""}"><span class="lp-rn">Round ${rd.n}</span><span class="lp-rw lp-mono">${esc(when)}</span><span class="lp-rc">${lpCheckMark(rd, r)}${review}</span><span class="lp-hint">${rd.checked_ms ? `check ${lpDur(rd.check_ms)}` : ""}</span>${rd.notes ? `<span class="lp-hint lp-rnote">your notes: ${esc(rd.notes)}</span>` : ""}</div>`;
  }).join("");
  const left = Math.max(0, r.max_rounds - r.rounds.length);
  // An ask of its lead's (a permission auto mode didn't cover, a question) waits on you as a card: said here too.
  const asks = (state.items || []).some((i) => i.origin?.session_id === r.session_id && i.kind !== "waiting");
  const spent80 = r.spend_usd && lpSpent(r) >= 0.8 * r.spend_usd ? ` It has spent ${Math.round((100 * lpSpent(r)) / r.spend_usd)}% of its ${lpUsd(r.spend_usd)}.` : "";
  const quiet = live ? (r.status === "paused" ? esc(r.why || "Paused.") : r.status === "limited" ? `Paused on a usage limit; it carries on by itself${r.resume_ms ? ` at ${lpClock(r.resume_ms)}` : ""}.` : asks ? "Its lead is asking you something: Open chat to answer it. Its work clock is paused meanwhile." : `Nothing needs you.${spent80}`) : "";
  return `${r.done_when ? `<div class="lp-done"><span class="lp-lab">Done when</span>${esc(r.done_when)}</div>` : ""}
    <div class="lp-hint">${lpDoneLine(r)}${r.check_cmd ? ` · ${lpShowLink(`rcmd:${r.id}`, "show command")}` : ""} · up to ${lpPlural(r.max_rounds, "round")} · ${r.on_green === "commit" ? "commits on green" : "waits for you on green"} · <span class="lp-mono">${esc(r.cwd)}</span></div>
    ${lpShowBody(`rcmd:${r.id}`, `<div class="lp-code">${esc(r.check_cmd)}</div>`)}
    <div class="lp-hint lp-instr-line">The AI's instructions · ${lpShowLink(`rgoal:${r.id}`)}</div>${lpShowBody(`rgoal:${r.id}`, `<div class="lp-instr">${esc(r.goal)}</div>`)}
    ${r.time_min ? `<div class="lp-hint lp-used">${esc(lpUsed(r))} · ${lpTokens(r.tokens)} tokens${lpEnded(r) ? ` · ${esc(lpTimeWords(r))}` : ""}${r.mates?.length ? ` · crew: ${esc(r.mates.map((m) => m.name).join(", "))}` : ""}${r.scheduled ? " · started by its schedule" : ""}</div>` : ""}
    ${result && lpEnded(r) ? lpResult(r) : ""}
    ${lpDecisions(r)}
    <div class="lp-box"><div class="lp-cap">Rounds · ${r.check_cmd ? "Cue runs the check" : r.round === 0 ? "none yet: its check is being chosen" : "the reviewer judges each"}</div>${rows}${live && left ? `<div class="lp-round"><span class="lp-rn">${lpPlural(left, "round")} left</span><span class="lp-hint">if needed</span></div>` : ""}</div>
    ${live ? lpLastOut(r) + lpReview(r) : ""}
    ${quiet ? `<div class="lp-quiet">${quiet}</div>` : ""}`;
}
