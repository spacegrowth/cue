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
  T?.event?.listen("loop-runs", (e) => { loopRuns = e.payload || []; lpRecordLive(); renderMain(); });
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
  if (!(d > 0 && d <= 1000)) out.spend = "Spend: more than $0, up to $1000.";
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

/** The form's fields for a loop (a template, a draft from a chat, or none). */
function lpFields(l = {}, project = "") {
  const sch = l.schedule || null;
  return {
    id: l.id || "", schedPaused: !!sch?.paused, name: l.name || "", summary: l.summary || "", plan: Array.isArray(l.plan) ? l.plan : [],
    project: l.project || project, session: l.session_id || "", goal: l.goal || "", done: l.done_when || "", judge: !!l.judge, check: l.check_cmd || "", rounds: String(l.max_rounds || LP_ROUNDS), green: l.on_green || "wait",
    reviewer: l.reviewer_model || "", time: String(l.time_min || LP_TIME), spend: String(l.spend_usd || LP_SPEND), scope: (l.scope || []).join(", "), signoff: (l.signoff || ["**/migrations/**", "migrations/**", "**/*.sql", "**/schema.prisma"]).join(", "),
    every: sch?.every || "", at: lpHhmm(sch?.at_min ?? 120), day: String(sch?.day ?? 1), mates: (l.mates || []).map((m) => ({ name: m.name || "", what: m.what || "", files: (m.files || []).join(", ") })),
    template: l.template || "", sources: l.sources || {}, cwd: l.cwd || "", setup: l.setup || [], tried: false, found: [], pickedCheck: !!l.check_cmd, decide: l.decide || "oneway", report: l.report ? "tell" : "fix",
  };
}

/** + New loop: the form opens on the project being looked at, with the check its folder suggests. */
function lpOpen(from = null) {
  const known = projectsKnown().map(([p]) => p);
  lp = lpFields(from || {}, projFilter && known.includes(projFilter) ? projFilter : known[0] || "");
  if (from?.project && !known.includes(from.project)) lp.project = from.project;
  view = "loops"; addOn.closeCrewPage?.();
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
    reviewer_model: f.reviewer || null, time_min: Number(f.time), spend_usd: Number(f.spend.replace(/^\$/, "")), scope: lpList(f.scope), signoff: lpList(f.signoff), schedule,
    mates: f.mates.filter((m) => m.name.trim()).map((m) => ({ name: m.name.trim(), what: m.what.trim(), files: lpList(m.files) })), cwd: f.cwd || lpCwd(f.project), template: f.template, sources: f.sources, decide: f.decide, report: f.report === "tell",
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
  view = "loops"; addOn.closeCrewPage?.(); lpDelArm = null;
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
const lpUsed = (r) => `${lpDur(r.clock_ms || 0)} of ${r.time_min || LP_TIME}m work · ${lpUsd(lpSpent(r))} of ${lpUsd(r.spend_usd || LP_SPEND)}`;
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
/** Discard, and its second press saying what it does: what it undoes in the folder (kept in git first), or that there's
 *  nothing to undo; never the files outside the folder, named when there are any. */
function lpDiscard(r) {
  const later = (loopRuns || []).some((x) => x.id !== r.id && x.cwd === r.cwd && x.created_ms > r.created_ms && x.status !== "discarded" && (lpLive(x) || x.changes?.files?.length));
  if (later) return `<span class="lp-hint">Can't discard: a later run changed this folder since. Set it aside instead.</span>`;
  if (lpDiscArm !== r.id) return `<button class="btn deny" data-lp-disc="${esc(r.id)}">Discard</button>`;
  const n = r.changes?.files?.length || 0, out = r.outside?.length || 0;
  const label = n ? `Discard: undo ${lpPlural(n, "file")} in its folder (kept in git first)` : "Nothing to undo — end this run";
  return `${out ? `<span class="lp-hint">${out === 1 ? "Leaves the file outside its folder as it is" : `Leaves the ${out} files outside its folder as they are`}</span>` : ""}<button class="btn deny" data-lp-act="discard" data-lp-id="${esc(r.id)}">${label}</button>`;
}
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
      <div class="lp-res-t">Committed on green: <span class="lp-mono">${esc(lpSha(r.commit))}</span>${r.branch ? ` on <span class="lp-mono">${esc(r.branch)}</span>` : ""}, not pushed.</div>${r.committed_ms && r.ended_ms && r.committed_ms - r.ended_ms >= 60000 ? `<div class="lp-hint">Green ${esc(lpPast(r.ended_ms))}; committed ${esc(lpPast(r.committed_ms))}.</div>` : ""}
      <div class="lp-hint">${esc(rounds)} · ${r.check_cmd ? `<span class="lp-mono">${esc(r.check_cmd)}</span> passes` : "the reviewer judged it done"}</div>
      ${lpReview(r)}${lpChanged(r)}
      <div class="lp-res-acts">${lpDiffBtn(r)}${lpFixBtn(r)}</div>${lpFixBox(r)}
    </div>`;
  }
  if (r.status === "discarded") {
    const out = r.outside || [];
    const said = !r.changes?.files?.length ? "Ended: there was nothing in its folder to undo." : out.length ? "Discarded: its folder is reset to where the loop started." : "Discarded: the folder is back as it was when the loop started.";
    return `<div class="lp-result"><div class="lp-res-t">${said}</div>${out.length ? `<div class="lp-hint">Not undone, outside its folder: ${out.map((p) => `<span class="lp-mono">${esc(p)}</span>`).join(", ")}</div>` : ""}${r.kept ? `<div class="lp-hint">What it changed, its new files too, is kept in git: <span class="lp-mono">git checkout ${esc(lpSha(r.kept))} -- .</span> brings it back.</div>` : ""}</div>`;
  }
  if (r.status === "stopped") return lpStopCard(r, rounds);
  if (r.status === "reported") {
    const found = (r.rounds || []).flatMap((x) => x.found || []);
    return `<div class="lp-result"><div class="lp-res-t">${esc(r.why || "Finished.")}</div><div class="lp-hint">${esc(rounds)} · it finds and reports; nothing is changed or committed</div>
      ${found.length ? `<div class="lp-box"><div class="lp-cap">What it found</div>${found.map((f) => `<div class="lp-li"><span>${esc(f)}</span></div>`).join("")}</div>` : ""}${lpLastOut(r)}</div>`;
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
 *  its result (`result`: the run view's; the crew page has it in Needs you or under its goal), its decisions (Keep,
 *  Change), each round (its time, check, reviewer, your notes), and while it runs the last output and review. The run
 *  view is this under its head; a lead's crew page has it behind Run details in its band. */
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

/** The four templates (A2): each fills New loop with what it says, leaving the goal to you. */
function lpTemplateCards() {
  if (lpTemplates === null) {
    lpTemplates = [];
    invoke("loop_templates").then((t) => { lpTemplates = t || []; renderMain(); }).catch(() => {});
  }
  const say = { "Fix until green": "The suite is red after a merge. One agent, no plan step; each round gets the failing tests.", "Build from a spec": "A lead splits the spec between teammates, each owning its files; the reviewer reads every round.", "Bug bash over a list": "Small issues, one round each, worked through until each one's test passes.", "Keep a branch green": "Runs on a schedule. Quiet when green; asks you only when a fix is needed." };
  return lpTemplates.map((t, i) => `<div class="lp-tpl"><b>${esc(t.template)}</b><p>${esc(say[t.template] || "")}</p><div class="lp-code">${t.schedule ? `every      ${esc(lpWhen(t).replace(/^every /, ""))}` : "runs       when you start it"}\ndone when  your check · reviewer\nstops      ${lpPlural(t.max_rounds, "round")} · ${t.time_min} min of work · ${lpUsd(t.spend_usd)}</div><div><button class="btn" data-lp-tpl="${i}">Use</button></div></div>`).join("");
}


/** How a loop or run checks itself, in plain words, with its command behind "show command". */
function lpChecks(key, cmd, judge, proposing) {
  if (cmd) return `<span>Runs a command after each round; it passes when it's done · ${lpShowLink(key, "show command")}</span>${lpShowBody(key, `<div class="lp-code">${esc(cmd)}</div>`)}`;
  return `<span>${judge ? "No command: a reviewer reads the work each round and judges it against Done when." : proposing}</span>`;
}
/** The AI's instructions (the goal), behind "show". */
const lpInstr = (key, goal) => `<span>${lpShowLink(key)}</span>${lpShowBody(key, `<div class="lp-instr">${esc(goal)}</div>`)}`;
/** A labelled line on a loop's page or the draft's Details. */
const lpSecRow = (label, body, cls = "") => `<div class="lp-dsec ${cls}"><div class="lp-dk">${label}</div><div class="lp-dv">${body}</div></div>`;
/** A loop's plan as numbered steps. */
const lpPlan = (plan) => (plan?.length ? `<ol class="lp-plan">${plan.map((p, i) => `<li><span class="lp-pn">${i + 1}</span><span>${esc(p)}</span></li>`).join("")}</ol>` : "");

// ---------- the loops, ranked and grouped; when each runs next ----------

/** When you last looked at Loops (kept across launches), and the time before that: what "since you looked" counts from. */
const LP_LOOKED_KEY = "cue.loops.looked";
let lpLookedPrev = (() => { try { return Number(localStorage.getItem(LP_LOOKED_KEY)) || 0; } catch { return 0; } })();
/** Loops opened: the last look becomes "before", and now is the new last look. */
function lpLookedNow() {
  try { lpLookedPrev = Number(localStorage.getItem(LP_LOOKED_KEY)) || 0; localStorage.setItem(LP_LOOKED_KEY, String(now())); } catch {}
}
/** The loop picked in the Loops view's list (its key: the loop's id, or a run's whose loop is gone); null: none. */
let lpPicked = null;

/** Every loop once, each with its runs newest first: the saved loops; then each run of a loop that's no longer
 *  saved (deleting a loop keeps its runs, src-tauri/src/db/loops.rs) as a card of its own, keyed by the run, so every one of them
 *  opens. `r` is the run that matters: one that needs you, else one under way, else its newest. */
function lpEntries() {
  const runs = loopRuns || [];
  const pick = (mine) => mine.find(lpNeeds) || mine.find(lpLive) || mine[0] || null;
  const out = (loopsList || []).map((l) => { const mine = runs.filter((x) => x.loop_id === l.id); return { key: l.id, loop: l, name: lpName(l), project: l.project, runs: mine, r: pick(mine) }; });
  const saved = new Set(out.map((e) => e.key));
  for (const x of runs) if (!saved.has(x.loop_id)) out.push({ key: x.id, loop: null, name: lpRunName(x), project: x.project, runs: [x], r: x });
  return out;
}
/** A run stopped on something that carries on once you answer: a decision before it acts, the check to choose, a
 *  question its lead asked. */
const lpWaitsOnYou = (r) => r.status === "stopped" && ["decide", "check", "ask"].includes(r.stop);
/** A run of loop `l` that holds its next scheduled one back: under way, or stopped on an answer it carries on from
 *  (src-tauri/src/db/loops.rs Run::holds_next; src-tauri/src/hub/loops/loop_sched.rs skips a due loop while one is open, and runs a time that passed
 *  meanwhile as soon as it closes). A result waiting for review doesn't hold it, nor a question you let the next go
 *  past (answered, it holds again). */
const lpHeldBy = (l) => (l ? (loopRuns || []).find((r) => r.loop_id === l.id && (lpLive(r) || (lpWaitsOnYou(r) && !r.lets_next))) || null : null);
/** On a card that waits on you and holds its loop's next scheduled run back: Let tonight's run go (it starts at its
 *  time anyway; src-tauri/src/hub/loops/loop_sched.rs loop_let_next). */
function lpLetNext(l, r) {
  const s = l?.schedule;
  if (!s?.every || s.paused || r.lets_next || !lpWaitsOnYou(r) || lpHeldBy(l)?.id !== r.id) return "";
  const at = lpNextAt(l), tonight = at && lpSoon(at).startsWith("tonight");
  return `<div class="lp-nc-f"><span class="lp-hint">Its next run waits for your answer.</span>${lpBtn(r, "let_next", tonight ? "Let tonight's run go" : "Let its next run go", "small")}</div>`;
}
/** How many of loop `l`'s results wait for your review without holding its next run: "2 results waiting". */
function lpWaitingWords(l) {
  const n = l ? (loopRuns || []).filter((r) => r.loop_id === l.id && lpNeeds(r) && !lpWaitsOnYou(r)).length : 0;
  return n ? `${n} ${n === 1 ? "result" : "results"} waiting` : "";
}
/** Where a loop ranks: 0 needs you, 1 under way, 2 ran since you looked, 3 ran before, 4 never ran. */
const lpRankOf = (e) => (!e.r ? 4 : lpNeeds(e.r) ? 0 : lpLive(e.r) ? 1 : (e.r.ended_ms || e.r.created_ms) > lpLookedPrev ? 2 : 3);
/** When it last did anything: its run's end (or start), or when the loop was saved. */
const lpLastAt = (e) => (e.r ? e.r.ended_ms || e.r.updated_ms || e.r.created_ms : e.loop?.created_ms || 0);
const lpRanked = () => lpEntries().sort((a, b) => lpRankOf(a) - lpRankOf(b) || lpLastAt(b) - lpLastAt(a));

/** The next time a loop's schedule starts it (0: no time: none, paused, on HEAD), as Cue's scheduler counts it
 *  (src-tauri/src/hub/loops/loop_sched.rs next_due): daily or weekly at its minute, once at its moment. */
function lpNextAt(l) {
  const s = l?.schedule;
  if (!s?.every || s.paused) return 0;
  if (s.every === "once") return s.at_ms > now() ? s.at_ms : 0;
  if (s.every !== "daily" && s.every !== "weekly") return 0;
  const t = now();
  for (let add = 0; add <= 8; add++) {
    const d = new Date(t);
    d.setDate(d.getDate() + add);
    d.setHours(Math.floor((s.at_min || 0) / 60), (s.at_min || 0) % 60, 0, 0);
    if (d.getTime() > t && (s.every === "daily" || d.getDay() === (s.day || 0) % 7)) return d.getTime();
  }
  return 0;
}
/** A moment soon, said as a person would: "today 18:00", "tonight 02:00", "tomorrow 09:00", "Sun 02:00". */
function lpSoon(ms) {
  const t = new Date(ms), n = new Date(now()), hm = lpHhmm(t.getHours() * 60 + t.getMinutes());
  const day = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(t) - day(n)) / 86400000);
  if ((days === 0 && t.getHours() >= 18) || (days === 1 && t.getHours() < 6)) return `tonight ${hm}`;
  if (days === 0) return `today ${hm}`;
  if (days === 1) return `tomorrow ${hm}`;
  return `${LP_DAYS[t.getDay()]} ${hm}`;
}
/** When it runs next, in a few words: "next Sun 02:00", "on the next commit", "paused"; "" for a loop you start. */
function lpNextWords(l) {
  const s = l?.schedule;
  if (!s?.every) return "";
  if (s.paused) return "schedule paused";
  const held = lpHeldBy(l);
  const and = (w) => [w, lpWaitingWords(l)].filter(Boolean).join(" · ");
  if (held) return and(lpLive(held) ? "next after this run" : "next after your answer");
  if (s.every === "head") return and("on the next commit");
  const at = lpNextAt(l);
  return and(at ? `next ${lpSoon(at)}` : "");
}

/** A run as a mark, the one mark wherever runs show (the strip, the cards' squares, the band, a loop's page): ok
 *  (green first time), fix (green after a fix), stop (stopped, waiting on you), now (under way), off (set aside or
 *  discarded). Its colors are lpState's. */
const lpMark = (r) => (lpLive(r) ? "now" : r.status === "stopped" ? "stop" : r.status === "green" || r.status === "committed" ? (r.round > 1 ? "fix" : "ok") : r.status === "reported" ? "ok" : "off");
/** "green, 1 round" / "green after 2 fixes". */
const lpGreenWords = (r) => (r.round > 2 ? `green after ${r.round - 1} fixes` : r.round === 2 ? "green after 1 fix" : "green, 1 round");
/** A run's few words on its mark. */
function lpMarkWord(r) {
  if (lpLive(r)) return lpDoing(r);
  if (r.status === "green") return `${lpGreenWords(r)} · ready to review`;
  if (r.status === "committed") return r.round > 1 ? `committed after ${lpGreenWords(r).replace("green after ", "")}` : "committed";
  return lpState(r)[1];
}

/** A text's first sentence, at most about 140 characters. */
function lpSentence(t) {
  const s = String(t || "").replace(/\s+/g, " ").trim();
  if (!s) return "";
  const one = (s.match(/^.*?[.!?](?=\s|$)/) || [s])[0];
  return one.length > 140 ? `${one.slice(0, 137).replace(/\s+\S*$/, "")}…` : one;
}
/** What its lead last said it did (a round's `said`), if anything. */
const lpSaid = (r) => [...(r?.rounds || [])].reverse().find((x) => x.said)?.said || "";
/** A sentence about a run from its state and checks, for when its lead said nothing. */
function lpBuilt(r) {
  const n = lpPlural(r.round, "round");
  const passes = r.check_cmd ? `${r.check_cmd} passes` : "The reviewer says it's done";
  if (lpLive(r)) return r.round ? `Round ${r.round} of ${r.max_rounds}${r.step ? `: ${r.step}` : ""}.` : `Before round 1${r.step ? `: ${r.step}` : ""}.`;
  if (r.status === "green") return `${passes} after ${n}. Nothing is committed yet.`;
  if (r.status === "committed") return `${passes} after ${n}, committed${r.branch ? ` on ${r.branch}` : ""}.`;
  if (r.status === "stopped" && r.stop === "decide") { const d = (r.decisions || []).find((x) => x.status === "asking"); return d ? `It wants to ${d.text}, and waits for you first.` : "A decision waits for you."; }
  if (r.status === "stopped" && r.stop === "check") return "Its lead proposes a check: choose how Cue tells it's done.";
  if (r.status === "stopped" && r.stop === "ask") return `Its lead asks you: ${lpQuestion(r)}`;
  if (r.status === "stopped") return lpSentence(r.why) || `${LP_STOP_WORDS[r.stop] || "Stopped"}.`;
  if (r.status === "discarded") return "Discarded: the folder is back as it was.";
  if (r.status === "reported") return r.why || "Finished.";
  return "Set aside: its changes stay in the folder.";
}

/** What waits for you, as the Desk's ask card (its "Claude Code asks" card: a quiet head, the question, numbered
 *  choices, a quiet why, the buttons at its right foot): a decision before it acts (Stop · Change · Approve), a check to
 *  choose, a question from its lead, a result to commit, or any other stop with its own choices. */
function lpvGate(r) {
  if (!lpNeeds(r)) return "";
  const card = (head, q, opts, why, btns, under = "") => `<div class="dk-ask"><div class="act-card"><div class="act-head">${esc(head)}</div>${q ? `<div class="qtext">${q}</div>` : ""}${opts ? `<div class="opts">${opts}</div>` : ""}${why ? `<div class="why">${why}</div>` : ""}${btns ? `<div class="row-btns">${btns}</div>` : ""}${under}</div></div>`;
  const files = (list) => (list?.length ? `${esc(lpPlural(list.length, "file"))} · <span class="lp-mono">${esc(list.slice(0, 3).join(", "))}${list.length > 3 ? "…" : ""}</span>` : "");
  if (r.stop === "decide") {
    return (r.decisions || []).filter((d) => d.status === "asking").map((d) => {
      const changing = lpChange?.id === r.id && lpChange?.did === d.id;
      const why = [d.why ? esc(d.why) : "", d.does ? `<span class="lp-mono">${esc(d.does)}</span>` : "", files(d.files)].filter(Boolean).join("<br>");
      const btns = changing ? "" : `<button class="btn deny flex" data-lp-decide="stop" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">Stop</button><button class="btn" data-lp-change="${esc(d.id)}" data-lp-id="${esc(r.id)}">Change</button><button class="btn primary flex" data-lp-decide="approve" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">Approve</button>`;
      const text = d.text.replace(/[.?!]\s*$/, "");
      return card("The loop asks before it acts", `${esc(text[0].toUpperCase() + text.slice(1))}?`, "", why, btns, changing ? lpChangeBox(r, d) : "");
    }).join("");
  }
  if (r.stop === "check") {
    const editing = lpCheckEdit?.id === r.id || !r.proposed;
    if (editing) {
      const box = `<input id="lp-check-use" class="lp-f lp-mono" data-lp-check-use="${esc(r.id)}" value="${esc(lpCheckEdit?.id === r.id ? lpCheckEdit.text : r.proposed || "")}" placeholder="A command that exits 0 once it's done" aria-label="Check command" autocomplete="off" spellcheck="false"/>`;
      return card("Which check proves it's done?", box, "", "", `${lpBtn(r, "judge", "Let the reviewer judge")}${lpBtn(r, "usecheck", "Use this", "primary flex")}`);
    }
    const opts = `<button class="opt" data-lp-act="usecheck" data-lp-id="${esc(r.id)}">1 · Use <span class="lp-mono">${esc(r.proposed)}</span></button><button class="opt" data-lp-act="judge" data-lp-id="${esc(r.id)}">2 · Let the reviewer judge</button>`;
    return card("Which check proves it's done?", `It suggests <span class="lp-mono">${esc(r.proposed)}</span>`, opts, "", `<button class="btn" data-lp-check-edit="${esc(r.id)}">Edit</button>`);
  }
  if (r.stop === "ask") return card("Its lead asks you", esc(lpQuestion(r)), "", "", `${lpBtn(r, "takeover", "Take over")}${lpBtn(r, "answer", "Send answer", "primary flex")}`, `<div class="lpv-under">${lpAnswerBox(r)}</div>`);
  const changed = (r.changes?.files || []).map((f) => f.path);
  if (r.status === "green") {
    const main = lpOnMain(r);
    const commit = !r.base ? "" : main ? `<button class="btn primary flex" data-lp-branch-open="${esc(r.id)}">Commit on a new branch</button>` : lpBtn(r, "commit", "Commit", "primary flex");
    const branchBox = lpBranch?.id === r.id ? `<div class="lp-fix"><label class="lp-hint" for="lp-branch">A new branch for it, from here</label><input id="lp-branch" class="lp-f lp-mono" data-lp-branch="1" value="${esc(lpBranch.name)}" autocomplete="off" spellcheck="false"/>
      <div class="lp-acts"><button class="btn primary small" data-lp-act="commit" data-lp-id="${esc(r.id)}">Make it and commit there</button><button class="btn small" data-lp-branch-close="1">Cancel</button></div></div>` : "";
    const said = lpSaid(r).replace(/\s+/g, " ").trim();
    return card("Ready to review", `Passed after ${esc(lpPlural(r.round, "round"))}.`, "", [said ? esc(said) : esc(lpBuilt(r)), files(changed)].filter(Boolean).join("<br>"),
      `${lpDiscard(r)}${lpDiffBtn(r)}${lpFixBtn(r)}${commit}`, branchBox + lpFixBox(r));
  }
  // Any other stop: its heading, what happened, and its own first choices (the Result tab has them all).
  const b = (act, label, primary) => lpBtn(r, act, label, primary ? "primary flex" : "");
  const take = (primary) => lpBtn(r, "takeover", "Take over", primary ? "primary flex" : "");
  const fix = (label, primary) => `<button class="btn${primary ? " primary flex" : ""}" data-lp-fix-open="${esc(r.id)}">${label}</button>`;
  const k = r.stop;
  const acts = k === "rounds" ? b("more", "One more round", true) : k === "time" ? b("more", "15 more minutes", true)
    : k === "progress" ? `${fix("Change the plan")}${take(true)}` : k === "premise" ? `${fix("Adjust the goal")}${take(true)}`
    : k === "tests" ? `${take()}${b("allow", "Fine, continue", true)}` : k === "scope" ? `${b("leave", "No: put them back")}${b("allow", "Allow for the loop", true)}`
    : k === "outside" ? `${b("leave", "Ask it to put them back")}${b("allow", "They're fine: carry on", true)}`
    : k === "shared" ? `${r.stop_with_id ? `${b("leave", "Leave those files out")}${b("wait", `Wait for ${esc(lpOther(r))}`, true)}` : b("leave", "Leave those files out", true)}`
    : k === "reviewer" ? b("rereview", "Retry review", true) : `${take()}${fix("Send fixes", true)}`;
  const q = lpBuilt(r), why = r.why && lpSentence(r.why) !== q ? esc(r.why) : "";
  return card(lpStopHead(r), esc(q), "", [why, files(changed)].filter(Boolean).join("<br>"), `${lpDiscard(r)}${r.base ? lpDiffBtn(r) : ""}${acts}`, lpFixBox(r));
}

/** Decisions, as the Desk lists them (deskDecList): each what it did (its age at the right), why under it, by whom,
 *  and Undo (the run's Change: its box opens under it). Yours first while one waits; then its own, newest first. */
function lpvDecs(r) {
  const all = [...(r.decisions || [])].filter((d) => d.status !== "asking").reverse();
  if (!all.length) return "";
  const row = (d) => {
    const ro = lpDecRO(r) || d.asked || d.status === "changed";
    const changing = lpChange?.id === r.id && lpChange?.did === d.id;
    const by = d.asked ? (d.status === "approved" ? "you approved" : d.status === "declined" ? "you stopped it" : "you changed it") : d.by || "its lead";
    const undo = ro || changing ? "" : `<button class="dk-undo-l" data-lp-change="${esc(d.id)}" data-lp-id="${esc(r.id)}" aria-label="Undo">${DESK_UNDO_ICON}</button>`;
    const fate = d.asked ? "" : lpDecFate(r, d);
    return `<div class="dk-lr dk-dec dk-dl" data-dec="${esc(d.id)}"><div class="dk-dl1"><span class="dk-d">${esc(d.text)}</span>${d.at_ms ? `<span class="dk-age">${esc(ago(d.at_ms))} ago</span>` : d.round ? `<span class="dk-age">round ${d.round}</span>` : ""}</div>${d.why ? `<div class="dk-w">${esc(d.why)}</div>` : ""}<div class="dk-dl3"><span class="dk-lby">by <b>${esc(by)}</b></span><span class="grow"></span><span class="dk-lu">${undo}</span></div>${fate || changing ? `<div class="lpv-under">${fate}${changing ? lpChangeBox(r, d) : ""}</div>` : ""}</div>`;
  };
  return `<div class="dk-decs">${all.map(row).join("")}</div>`;
}

/** The five headings every stop goes under, so a stop says first what kind of thing happened: "Stuck: out of
 *  rounds". Each of LP_STOP_WORDS is under one. */
const LP_STOP_HEAD = {
  decide: "Needs your answer", check: "Needs your answer", ask: "Needs your answer", you: "Needs your answer",
  time: "Out of budget", spend: "Out of budget",
  rounds: "Stuck", progress: "Stuck", premise: "Stuck", mate: "Stuck",
  scope: "Went out of bounds", outside: "Went out of bounds", shared: "Went out of bounds", tests: "Went out of bounds",
  reviewer: "Broke", error: "Broke",
};
/** A stop under its heading: "Stuck: out of rounds" ("Stopped" when Cue doesn't know why). */
const lpStopHead = (r) => {
  const w = LP_STOP_WORDS[r.stop], h = LP_STOP_HEAD[r.stop] || "Stopped";
  return !w ? "Stopped" : w === h ? h : `${h}: ${w.toLowerCase()}`;
};

/** When a run ran, as a person says it: "Today 14:02", "Last night", "Yesterday", "Mon". */
function lpRanWhen(r) {
  const t = new Date(r.ended_ms || r.created_ms), n = new Date(now());
  const day = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(n) - day(t)) / 86400000);
  if ((days === 0 && t.getHours() < 6) || (days === 1 && t.getHours() >= 22)) return "Last night";
  if (days === 0) return `Today ${lpClock(t.getTime())}`;
  if (days === 1) return "Yesterday";
  return LP_DAYS[t.getDay()];
}

// ---------- the Loops view: the Desk's three columns (#300, option G; #465 E; #951 option B, built in #952) ----------
// Built from the Desk's own parts and at the Desk's sizes (desk-c.css), so it looks and works as the Desk does. Left,
// the Desk's sessions column: the head (Loops, how many), the loops as its rows under their state (Needs you, Running,
// Scheduled, Not run; a once loop that ended, Ran), a + beside Loops (#987). Middle, as wide as the Desk's chat: the
// loop's session's chat as the Desk draws a session's, its own tabs (Chat · Files · Activity · Agents · Scripts), Cue's
// rounds in it as quiet divider lines. Right, This loop with its own tabs (Now · Rounds · Rules · Runs): the only place
// the loop's state is said. With nothing open, how the night went on the right. A loop never takes the whole window.

/** The picked loop's tab, and a run of it picked in its Runs tab (null: the run that matters, lpEntries `r`). */
let lpTab = "now", lpRunPick = null;
/** A loop picked: its first tab, its run that matters, nothing half typed carried over from another. */
function lpPick(key) {
  lpPicked = key; lpTab = "now"; lpRunPick = null;
  lpFix = null; lpDiscArm = null; lpChange = null; lpBranch = null; lpDelArm = null;
}
/** The row group a loop is under: needs you, running, scheduled, ran (once, done), not run. */
const lpGroupOf = (e) => (!e.r ? (e.loop?.schedule?.every ? "sched" : "new") : lpNeeds(e.r) ? "needs" : lpLive(e.r) ? "live" : e.loop?.schedule?.every ? "sched" : "ran");
// Option D: Needs you · Running · Scheduled · Not run, as the mock; a once loop that ran and ended (nothing to answer)
// keeps a Ran group last, so it stays reachable.
const LP_GROUPS = [["needs", "Needs you"], ["live", "Running"], ["sched", "Scheduled"], ["new", "Not run"], ["ran", "Ran"]];
/** Each group's row icon, as the Desk's items show where each stands (DESK_STATE_SVG); not run, a dashed ring. */
const LP_GROUP_IC = { needs: "you", live: "work", sched: "q", ran: "done" };
const lpvRowIc = (g) => `<span class="dk-ric lpv-ric"><svg class="dk-si" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${LP_GROUP_IC[g] ? DESK_STATE_SVG[LP_GROUP_IC[g]] : '<circle cx="7" cy="7" r="5.5" stroke="var(--muted)" stroke-width="1.5" stroke-dasharray="2 2.2"/>'}</svg></span>`;
/** What waits on you, in two or three words, for a row. */
const lpAskWords = (r) => (r.status === "green" ? "result waiting" : r.stop === "decide" ? "wants to act" : r.stop === "check" ? "which check?" : r.stop === "ask" ? "asks you" : lpStopped(r));
/** A row's quiet line: its project, then where it is. */
function lpRowWords(e) {
  const r = e.r, l = e.loop;
  const where = !r ? (l ? lpWhen(l) || "once" : "once") : lpNeeds(r) ? lpAskWords(r) : lpLive(r) ? lpDoing(r)
    : l?.schedule?.every ? lpNextWords(l) || lpWhen(l) : `${lpRanWhen(r).toLowerCase()} · ${lpOutcome(r)}`;
  return [e.project ? projLabel(e.project) : "", where].filter(Boolean).join(" · ");
}
/** The left column, as the new Desk's sessions (#739, desk-c.css .dkn-side): right on the green, light text. Its head
 *  (Loops, and one count line), then each group as the Desk's machine heading over its loops: the loop's mark (turning
 *  while it runs), its name, a red dot when it waits on you, and a quiet line under it; the open one lime. The + beside
 *  Loops opens the ask (#987); chats it started drafting a loop are Draft rows on top.
 *  A laptop's window keeps the names (styles/loops.css); only a small one goes to the
 *  Desk's strip of dots. */
function lpvList(list, asks = []) {
  const n = (g) => list.filter((e) => lpGroupOf(e) === g).length;
  const sum = [lpPlural(list.length, "loop"), n("live") ? `${n("live")} running` : "", n("needs") ? `${n("needs")} need${n("needs") === 1 ? "s" : ""} you` : ""].filter(Boolean).join(" · ");
  const row = (e, g) => {
    const on = e.key === lpPicked, ask = !!(e.r && lpNeeds(e.r));
    return `<div class="dkn-ss lpv-row${on ? " on" : ""}" role="button" tabindex="0" data-lp-sel="${esc(e.key)}" aria-pressed="${on}">
      <div class="dkn-n dk-s1"><span class="lpv-ric" aria-hidden="true">${lpIcon(14, g === "live" && e.r?.status !== "paused")}</span><span class="dkn-nm dk-nm">${esc(e.name)}</span>${ask ? '<span class="dk-st lpv-dot"><i class="ask"></i></span>' : ""}</div>
      <div class="dkn-s dk-s2"><span class="dk-w">${esc(lpRowWords(e))}</span></div></div>`;
  };
  const groups = LP_GROUPS.map(([g, label]) => { const es = list.filter((e) => lpGroupOf(e) === g); return es.length ? `<div class="dkn-mg dk-gh${g === "needs" ? " you" : ""}"><b>${label}</b> <span class="n">${es.length}</span></div>${es.map((e) => row(e, g)).join("")}` : ""; }).join("");
  const draftRow = (a) => {
    const on = LP_ASK + a.sid === lpPicked;
    return `<div class="dkn-ss lpv-row lpv-arow${on ? " on" : ""}" role="button" tabindex="0" data-lp-sel="${esc(LP_ASK + a.sid)}" aria-pressed="${on}">
      <div class="dkn-n dk-s1">${lpvRowIc("new")}<span class="dkn-nm dk-nm">${esc(lpAskName(a))}</span></div>
      <div class="dkn-s dk-s2"><span class="dk-w">${esc(lpDraftRowWords(a))}</span></div></div>`;
  };
  const drafts = asks.length ? `<div class="dkn-mg dk-gh"><b>Draft</b> <span class="n">${asks.length}</span></div>${asks.map(draftRow).join("")}` : "";
  const plus = `<button class="lpv-plus" data-lp-ask-open="1" aria-label="New loop"><svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M6 1.5v9M1.5 6h9"/></svg></button>`;
  return `<nav class="dkn-side lpv-left" aria-label="Loops"><div class="dkn-head"><div class="dkn-dn"><span class="lpv-ric" aria-hidden="true">${lpIcon(16)}</span><b>Loops</b>${plus}</div><div class="dkn-cnt dk-sub">${esc(sum)}</div></div>`
    + `<div class="dkn-rule" aria-hidden="true"></div><div class="dkn-list" data-scroll-key="lpv-list">${drafts}${groups}</div></nav>`;
}

// ---------- Starting a loop by saying what you need (#987, option C of #975) ----------
// With no loop open, the middle asks "What should a loop do for you?"; the + beside Loops and + New ▾ → New loop open the
// same ask. Draft it starts a hosted Claude chat in the folder picked, told to write the loop as a cue-loop block (one
// short question first only if it must); Loops shows that chat as a Draft row, its chat in the middle with the draft's
// card (Start loop · Edit · Not now). Start loop runs the loop in that same chat, and the row becomes the loop's.

/** The ask's folder (empty: the one it suggests) and whether Draft it is under way. Its words are draft("lp-ask"). */
let lpAskDir = "", lpAskBusy = false;
/** The chats the ask started, drafting a loop: { sid, words, project, at }, kept across launches (the newest 20). */
const LP_ASKS_KEY = "cue.loops.asks", LP_ASK = "ask:";
const lpDraftChats = (() => { try { const a = JSON.parse(localStorage.getItem(LP_ASKS_KEY)); return Array.isArray(a) ? a.filter((x) => x && x.sid) : []; } catch { return []; } })();
function lpDraftChatsKeep() { try { localStorage.setItem(LP_ASKS_KEY, JSON.stringify(lpDraftChats.slice(-20))); } catch {} }
/** The three starters under the ask: each puts its opening words in the box for you to finish. */
const LP_STARTERS = [["Keep fixing until the tests pass", "once", "Keep fixing until the tests pass: "], ["Check something every morning", "daily", "Every morning at 09:00, check "], ["Find problems and tell me", "a testing loop", "Find problems and tell me, without fixing them: "]];
/** The newest draft a chat wrote, or null. */
function lpAskDraft(sid) { let d = null; for (const x of lpDrafts.values()) if (x.sid === sid) d = x; return d; }
const lpAskName = (a) => { const d = lpAskDraft(a.sid); return d ? lpName(d.draft) : a.words.length > 42 ? `${a.words.slice(0, 41)}…` : a.words; };
/** A Draft row's quiet line: its project, then drafting, your turn, or the draft waiting to start. */
function lpDraftRowWords(a) {
  const s = sessionOf(a.sid);
  return [a.project ? projLabel(a.project) : "", lpAskDraft(a.sid) ? "draft · not started" : s?.state === "working" ? "drafting…" : "your turn"].filter(Boolean).join(" · ");
}
/** The Draft rows: each chat the ask started that's still open and hasn't started its loop. A chat whose loop started
 *  leaves the list, and if its row was open, its loop is picked in its place. */
function lpAskRows() {
  const runs = loopRuns || [];
  for (let i = lpDraftChats.length - 1; i >= 0; i--) {
    const a = lpDraftChats[i], run = runs.find((r) => r.session_id === a.sid || r.from === a.sid);
    const gone = !run && !sessionOf(a.sid) && state.sessions.length && now() - (a.at || 0) > 7 * 86400000;
    if (!run && !gone) continue;
    lpDraftChats.splice(i, 1); lpDraftChatsKeep();
    if (run && lpPicked === LP_ASK + a.sid) lpPick(lpEntries().find((e) => e.runs.some((x) => x.id === run.id))?.key || run.id);
  }
  return lpDraftChats.filter((a) => sessionOf(a.sid));
}
/** The folders the ask offers: recent ones, the one the window looks at first. */
function lpAskDirs() {
  const all = recentFolders().filter(Boolean).slice(0, 12);
  const here = projFilter && lpCwd(projFilter);
  return here ? [here, ...all.filter((f) => f !== here)] : all;
}
/** The ask, in the middle card. */
function lpvAsk() {
  lpvChatSid = null;
  const dirs = lpAskDirs(), dir = dirs.includes(lpAskDir) ? lpAskDir : dirs[0] || "";
  const opts = dirs.map((f) => `<option value="${esc(f)}"${f === dir ? " selected" : ""}>${esc(projOf(f))} · ${esc(homeless(f))}</option>`).join("");
  const starters = LP_STARTERS.map(([t, d], i) => `<button class="lpv-start" data-lp-ask-start="${i}">${esc(t)} <span class="d">· ${esc(d)}</span></button>`).join("");
  const words = draft("lp-ask").text;
  return `<div class="dk-card dk-right lpv-mid"><div class="dkn-sp lpv-sp" data-desk-page="ask"><div class="lpv-ask">
    <h2 class="lpv-ask-h">What should a loop do for you?</h2>
    <div class="lpv-ask-s">Say it in a line. Cue asks if it needs to, then drafts it for you to start.</div>
    <textarea class="lpv-ask-in" data-text="lp-ask" rows="3" aria-label="What the loop should do" placeholder="Keep fixing… · Every morning check… · Find problems in…" spellcheck="true">${esc(words)}</textarea>
    <div class="lpv-starts">${starters}</div>
    <div class="lpv-ask-f"><label class="lpv-ask-in-l"><span>in</span><select data-lp-ask-dir="1" aria-label="Folder it runs in">${opts || '<option value="">No folder yet</option>'}</select></label><span class="grow"></span><kbd class="lpv-kbd">⌘↵</kbd><button class="btn primary" data-lp-ask-go="1"${lpAskBusy || !dir ? ' aria-disabled="true"' : ""}>${lpAskBusy ? "Starting…" : "Draft it"}</button></div>
    <div class="lpv-ask-m">Also from + New ▾ → New loop, anywhere in Cue.</div>
  </div></div></div>`;
}
/** The ask opened (the + beside Loops, + New ▾ → New loop): Loops with nothing picked, the box ready to type in. */
function lpAskOpen() {
  if (typeof newMenuOpen !== "undefined") newMenuOpen = false;
  addOn.closeCrewPage?.();
  lp = null; view = "loops"; lpPick(null);
  if (loopsList === null) loopsRead();
  renderMain();
  document.querySelector('textarea[data-text="lp-ask"]')?.focus();
}
/** What the drafting chat is told: your words, and to write the loop as a cue-loop block (the team skill's rule,
 *  hub/loops/mod.rs team_rules!), asking one short question first only when it must. */
const LP_ASK_HEAD = "I need a loop: ", LP_ASK_TAIL = "\n\nDraft it for me as a cue-loop block";
const lpAskMessage = (words) => `${LP_ASK_HEAD}${words}${LP_ASK_TAIL} so I can start it from its card. Look at this folder only as much as you need to pick its check and limits. If one thing you can't work out matters (which check, how often, where), ask me one short question first; otherwise write the block now. Don't start on the work itself.`;
/** Draft it: a hosted Claude chat in the folder, told what you need; its Draft row opens. */
async function lpAskGo() {
  const words = draft("lp-ask").text.trim(), dirs = lpAskDirs(), cwd = dirs.includes(lpAskDir) ? lpAskDir : dirs[0] || "";
  if (lpAskBusy) return;
  if (!words) { document.querySelector('textarea[data-text="lp-ask"]')?.focus(); return toast("Say what the loop should do first"); }
  if (!cwd) return toast("Pick a folder first");
  lpAskBusy = true; renderMain();
  try {
    const name = `Loop: ${words.split(/\s+/).slice(0, 4).join(" ")}`.slice(0, 40);
    const r = await invoke("new_session", { agent: "claude", cwd, message: lpAskMessage(words), name, perm: savedPerm("claude"), extra: modelFlag() });
    if (!r?.session_id) throw new Error(r?.detail || "it started without a session");
    lpDraftChats.push({ sid: r.session_id, words, project: projOf(cwd), at: now() }); lpDraftChatsKeep();
    draft("lp-ask").text = "";
    lpPick(LP_ASK + r.session_id);
  } catch (e) {
    toast(String(e).startsWith(UNTRUSTED) ? "Cue hasn't started a session in that folder yet: start one there from + New first, then try again" : `Couldn't start it: ${e}`);
  }
  lpAskBusy = false;
  renderMain();
}
if (typeof BOX_OWNERS !== "undefined") BOX_OWNERS.push({ owns: (key) => key === "lp-ask", send: () => lpAskGo() });
/** A Draft row's chat, in the middle: its head, the chat (the draft's card comes after the reply that wrote it), its box. */
function lpvAskMid(a) {
  const s = sessionOf(a.sid), sid = a.sid;
  const head = `<div class="dkh lpv-dkh" data-desk-head="loop"><div class="dkh-r"><h1 class="dkh-t"><span class="lpv-hk">${lpIcon(16)}</span><span class="dkh-k">Loop</span><span class="dkh-sep">·</span><span class="dkh-n">${esc(lpAskName(a))}</span></h1><div class="dkh-acts"><button class="btn small" data-lp-chat="${esc(sid)}">Open its session</button></div></div><div class="dkh-m">${esc(lpDraftRowWords(a))}</div></div>`;
  const asking = state.items.find((i) => i.session_id === sid && actionableRequest(i));
  const rd = deskReader(s, asking || null);
  if (rd) return `<div class="dk-card dk-right lpv-mid">${rd}</div>`;
  if (lpvChatSid !== sid) { lpvChatSid = sid; lpvChatEnd = true; }
  // The message the ask sent shows as what you typed, without Cue's words to the chat after it.
  const you = (m, n) => {
    const t = String(m?.text ?? ""), at = t.indexOf(LP_ASK_TAIL);
    if (t.startsWith(LP_ASK_HEAD) && at > 0) return `<div class="cv-you lpv-you"><div class="cv-you-text">${esc(t.slice(LP_ASK_HEAD.length, at)).replace(/\n/g, "<br>")}</div><div class="mg-f"><span class="mg-st">You${m.at_ms ? ` · ${ago(m.at_ms)} ago` : ""}</span></div></div>`;
    return typeof deskCueNote === "function" ? deskCueNote(m, n) : null;
  };
  const rows = deskChatRows(s, { dkOut: false, you }), where = whereNow(null, s);
  const foot = asking ? `<div class="dk-ask">${askFoot(asking, sid, asking.harness || s.harness || "claude", deskBoxKey({ sid }))}</div>` : lpvBox(sid, s, "Answer it, or say what to change…", []);
  return `<div class="dk-card dk-right lpv-mid" data-loop-ask="${esc(sid)}"><div class="dkn-sp lpv-sp" data-desk-page="session">${head}<div class="dkn-spm"><div class="dk-chat lpv-chat" data-scroll-key="lpv-chat:${esc(sid)}">${rows || where ? `${rows}${where}` : `<div class="dk-empty">Starting…</div>`}</div>${foot}</div></div></div>`;
}
/** A Draft row's This loop: not started, where Start is, and Not now (the row goes; its chat stays on the Board). */
function lpvAskRight(a) {
  const d = lpAskDraft(a.sid);
  const said = d ? "Its draft is in the chat. Start loop on the card starts it; Edit opens the full form to change more." : "Cue is drafting it in the chat. It may ask you one thing first; then its card shows there with Start loop.";
  return `<div class="lpv-right lpv-col" data-loop-side="${esc(LP_ASK + a.sid)}"><div class="dk-card dkn-card lpv-rcard"><div class="lpv-rhd"><b>${lpIcon(15)}This loop</b></div>`
    + `<div class="dk-scroll lpv-rbody"><div class="lpv-body lpv-now"><div class="lpv-sec">${lpvRh("Now")}<div class="lpv-txt"><b>Not started.</b> ${esc(said)}</div></div>`
    + `<div class="lpv-rcb"><button class="btn small" data-lp-ask-drop="${esc(a.sid)}">Not now</button></div></div></div></div></div>`;
}

/** Pause and Stop while it runs (Resume while paused); Start or Run now when nothing runs. Quiet, top right. */
function lpvActs(l, r) {
  if (lpvResumable(r)) return lpBtn(r, "more", "Resume", "small");
  if (r && lpNeeds(r)) return "";
  if (r && lpLive(r)) return `${r.status === "paused" ? lpBtn(r, "resume", "Resume", "small") : r.status === "working" || r.status === "limited" ? lpBtn(r, "pause", "Pause", "small") : ""}${lpBtn(r, "stop", "Stop", "small deny")}`;
  return l ? `<button class="btn small" data-lp-start="${esc(l.id)}">${lpWhen(l) ? "Run now" : "Start"}</button>` : "";
}

/** A round's check in words: "Check failed: 2 failing, 10 of 12 pass", "Check passed". */
function lpvCheckWords(rd) {
  const of = rd.passed != null && rd.failed != null ? `${rd.passed} of ${rd.passed + rd.failed} pass` : "";
  if (rd.pass === false) return `Check failed${rd.failed ? `: ${rd.failed} failing` : ""}${of ? `, ${of}` : ""}`;
  if (rd.pass === true) return "Check passed";
  return "";
}
const lpvLine = (k, body, meta = "", more = "") => `<div class="lpv-rl"><span class="lpv-k">${esc(k)}</span><div class="lpv-rb"><span>${body}</span>${meta ? `<span class="lpv-meta">${esc(meta)}</span>` : ""}${more}</div></div>`;
/** The rounds whose "Cue sent" is open on the Steps tab ("run id:n"). */
const lpvSentOpen = new Set();
/** What Cue sent the lead to start round `rd`, rebuilt from the run (the chat shows it only as divider lines): round 1
 *  the goal; later, the round before's failed check and its output, the reviewer's blocking findings, your notes, and
 *  each decision you changed for it. A quiet "Cue sent" line under the round; it opens in place. */
function lpvSent(r, rd) {
  const prev = (r.rounds || []).find((x) => x.n === rd.n - 1), parts = [];
  if (rd.n === 1) parts.push(`<div>${esc(r.goal || "")}</div><div class="lpv-meta">With Cue's standing rules (the Rules tab).</div>`);
  else if (rd.notes) parts.push(`<div>Your notes: ${crewCode(rd.notes)}</div>`);
  else if (prev) {
    if (prev.pass === false) parts.push(`<div><span class="lp-mono">${esc(r.check_cmd || "The check")}</span> failed${prev.failed != null ? ` (${prev.failed} failing${prev.passed != null ? `, ${prev.passed} passing` : ""})` : ""}.${prev.tail ? " The end of its output:" : ""}</div>${prev.tail ? `<pre class="lp-out">${esc(prev.tail)}</pre>` : ""}`);
    const bl = (prev.review?.findings || []).filter((f) => f.severity === "blocking");
    if (bl.length) parts.push(`<div>The reviewer found ${bl.length} blocking:</div><ol class="lpv-sent-l">${bl.map((f) => `<li>${f.file ? `<span class="lp-mono">${esc(f.file)}</span> · ` : ""}${esc(f.text)}</li>`).join("")}</ol>`);
  }
  for (const d of (r.decisions || []).filter((x) => x.applied_round === rd.n && x.change)) parts.push(`<div>You changed a decision: not ${esc(d.text)}; ${esc(d.change)} instead.</div>`);
  if (!parts.length) return "";
  const key = `${r.id}:${rd.n}`, open = lpvSentOpen.has(key);
  return `<button class="mt-lk lpv-sent-k" data-lpv-sent="${esc(key)}">${open ? "Hide what Cue sent" : "Cue sent"}</button>${open ? `<div class="lpv-sent">${parts.join("")}</div>` : ""}`;
}
/** One step of the timeline: its word on the left ("setup", "round 2", "end"; "now" under the one under way), its
 *  lines on the right. */
const lpvStep = (k, lines, now_ = false, cls = "") => `<div class="lpv-rl lpv-step${cls ? ` ${cls}` : ""}"><span class="lpv-k">${esc(k)}${now_ ? '<i class="lpv-now">now</i>' : ""}</span><div class="lpv-rb">${lines.filter(Boolean).join("")}</div></div>`;
/** A line of a step: a quiet word for what it is ("change", "check", "reviewer", "asked"…) and what happened. */
const lpvSl = (k, body) => `<div class="lpv-sl"><span class="lpv-sk">${esc(k)}</span><div class="lpv-sv">${body}</div></div>`;
/** A command, in mono. */
const lpvCmd = (c) => `<span class="lp-mono">${esc(c)}</span>`;
/** What a decision came to, in a few words. */
function lpvDecFate(r, d) {
  if (d.status === "asking") return "waits for your answer";
  if (d.status === "approved") return "it asked you first: you approved it";
  if (d.status === "declined") return "it asked you first: you stopped it there";
  if (d.status === "changed") return `${d.asked ? "it asked you first: " : ""}you changed it to ${d.change}${d.applied_round ? ` (sent with round ${d.applied_round})` : ""}`;
  if (d.status === "kept") return "you kept it";
  return "";
}
/** The decisions made in round `n` (0: before round 1), each with what came of it. */
const lpvStepDecs = (r, n) => (r.decisions || []).filter((d) => (d.round || 0) === n).map((d) => {
  const fate = lpvDecFate(r, d);
  return lpvSl(d.status === "asking" ? "asks you" : "decided", `<span>${d.by ? `${esc(d.by)}: ` : ""}${esc(d.text)} ${lpKind(d)}${d.why ? `<span class="lpv-meta"> · ${esc(d.why)}</span>` : ""}</span>${fate ? `<div class="lpv-meta">${esc(fate)}</div>` : ""}${d.risky ? `<div class="lpv-meta">The reviewer flags it: ${esc(d.risky)}</div>` : ""}`);
}).join("");
/** The step before round 1: where it started (folder, branch, commit), a drafted loop's setup steps and its check as
 *  they were before it started, and a check its lead proposed (and what you chose). */
function lpvSetup(r) {
  const at = r.created_ms ? `${lpClock(r.created_ms)}${r.scheduled ? ", by its schedule" : ""}` : "";
  const where = `<span>${at ? `Started ${esc(at)} in ` : "Started in "}${lpvCmd(r.cwd || "its folder")}${r.branch ? ` on ${lpvCmd(r.branch)}` : ""}${r.head ? ` at ${lpvCmd(lpSha(r.head))}` : ""}</span>${r.base ? "" : `<div class="lpv-meta">Not a git repo with a commit: Cue can't say what each round changed.</div>`}`;
  const steps = (r.setup || []).map((x) => lpvSl(x.skipped ? "skipped" : "ran", `${lpvCmd(x.run)}${x.skipped ? `<span class="lpv-meta"> · ${esc(x.skipped)}</span>` : ""}`)).join("");
  const ready = r.ready ? lpvSl("ready", esc(r.ready[0].toUpperCase() + r.ready.slice(1))) : "";
  let check = "";
  if (r.proposed || (r.round === 0 && r.stop === "check")) {
    const chose = r.stop === "check" && lpWaitsOnYou(r) ? "waits for you to choose: the card on the right"
      : r.round === 0 ? "" : r.check_cmd === r.proposed ? "you used it" : r.check_cmd ? `you used ${r.check_cmd} instead` : "you let the reviewer judge";
    check = lpvSl("proposed", `${r.proposed ? `its check: ${lpvCmd(r.proposed)}` : "no check it could find"}${chose ? `<div class="lpv-meta">${esc(chose)}</div>` : ""}`);
  }
  const before = r.round === 0 && lpLive(r) ? lpvSl("now", esc(r.step || "proposing a check command")) : "";
  const cost = (r.books || 0) >= 1 && (r.before_ms || r.before_usd) ? lpvSl("spent", `<span class="lpv-meta">${esc([r.before_ms ? `${lpDur(r.before_ms)} working` : "", r.before_usd ? lpUsd(r.before_usd) : ""].filter(Boolean).join(" · "))}</span>`) : "";
  return lpvStep("setup", [lpvSl("started", where), steps, ready, check, lpvStepDecs(r, 0), before, cost], r.round === 0 && lpLive(r));
}
/** What round `rd` changed: what its lead said it did, and the files it first touched (or that it changed nothing). */
function lpvChange(r, rd, prev, now_) {
  const whole = String(rd.said || "").trim(), first = lpSentence(whole), key = `said:${r.id}:${rd.n}`;
  // Its first sentence; the rest of what it said behind "more" (the whole of it is in its chat too).
  const said = first ? `${crewCode(first)}${whole.replace(/\s+/g, " ") !== first ? ` ${lpShowLink(key, "more")}${lpShowBody(key, `<div class="lpv-said">${crewCode(whole)}</div>`)}` : ""}` : now_ ? esc(r.step || "Working.") : "";
  const before = new Set(prev?.files || []), added = (rd.files || []).filter((f) => !before.has(f));
  const same = !now_ && rd.diff && prev?.diff && rd.diff === prev.diff;
  const files = same ? "it changed nothing in the folder" : added.length ? `${added.slice(0, 6).join(", ")}${added.length > 6 ? ` and ${added.length - 6} more` : ""}${(rd.files || []).length > added.length ? ` · ${lpPlural(rd.files.length, "file")} changed so far` : ""}` : "";
  if (!said && !files) return "";
  return lpvSl(now_ ? "doing" : "change", `${said ? `<span>${said}</span>` : ""}${files ? `<div class="lpv-meta">${same ? "" : "files: "}${esc(files)}</div>` : ""}`);
}
/** Round `rd`'s check: passed or failed, its counts and time, the failing tests, and the end of its output (open when
 *  it failed; "show" when it passed). */
function lpvCheckStep(r, rd, now_) {
  if (!r.check_cmd) return "";
  if (rd.pass == null) return now_ && r.status === "checking" ? lpvSl("check", `<span>${lpvCmd(r.check_cmd)} <span class="lp-mark run">running</span></span>`) : "";
  const how = [rd.passed != null && rd.failed != null ? `${rd.passed} of ${rd.passed + rd.failed} pass` : "", rd.pass === false && rd.exit == null ? "it didn't finish" : rd.pass === false && rd.exit != null ? `exit ${rd.exit}` : "", rd.check_ms ? lpDur(rd.check_ms) : ""].filter(Boolean).join(" · ");
  const failing = rd.pass === false && rd.failing?.length ? `<div class="lpv-meta">failing: ${esc(rd.failing.slice(0, 6).join(", "))}${rd.failing.length > 6 ? ` and ${rd.failing.length - 6} more` : ""}</div>` : "";
  const key = `out:${r.id}:${rd.n}`;
  const out = !rd.tail ? "" : rd.pass === false ? `<pre class="lp-out lpv-out">${esc(rd.tail)}</pre>` : `<span>${lpShowLink(key, "show output")}</span>${lpShowBody(key, `<pre class="lp-out lpv-out">${esc(rd.tail)}</pre>`)}`;
  return lpvSl("check", `<span>${lpvCmd(r.check_cmd)} <span class="lp-mark ${rd.pass ? "ok" : "bad"}">${rd.pass ? "passed" : rd.failed ? `${rd.failed} failing` : "failed"}</span>${how ? `<span class="lpv-meta"> · ${esc(how)}</span>` : ""}</span>${failing}${out}`);
}
/** The reviewer's verdict on round `rd`: done or not (no check command: its verdict is the round's), what it found
 *  that blocks, what else, its doubt about the premise, and decisions it flags. */
function lpvReviewStep(r, rd, now_) {
  const v = rd.review;
  if (!v) return now_ && r.status === "reviewing" ? lpvSl("reviewer", `<span><span class="lp-mark run">looking</span></span>`) : !r.check_cmd && rd.pass != null ? lpvSl("reviewer", rd.pass ? "done" : "not done yet") : "";
  if (v.error) return lpvSl("reviewer", `couldn't run: ${esc(v.error)}`);
  const bl = (v.findings || []).filter((f) => f.severity === "blocking"), other = (v.findings || []).filter((f) => f.severity !== "blocking");
  const verdict = !r.check_cmd ? (rd.pass ? "done" : "not done yet") : bl.length ? `found ${bl.length} blocking` : "found nothing blocking";
  const list = (fs) => `<ol class="lpv-sent-l">${fs.map((f) => `<li>${f.file ? `${lpvCmd(f.file)} · ` : ""}${esc(f.text)}${f.severity && f.severity !== "blocking" ? `<span class="lpv-meta"> · ${esc(f.severity)}</span>` : ""}</li>`).join("")}</ol>`;
  const premise = v.premise_ok === false && v.premise ? `<div>It doubts the premise: ${esc(v.premise)}</div>` : "";
  const risky = (v.risky || []).length ? `<div class="lpv-meta">It flags ${lpPlural(v.risky.length, "decision")} as risky.</div>` : "";
  return lpvSl("reviewer", `<span>${esc(verdict)}${other.length ? `<span class="lpv-meta"> · ${other.length} more to look at</span>` : ""}</span>${bl.length ? list(bl) : ""}${other.length ? list(other) : ""}${premise}${risky}`);
}
/** The questions its lead asked in round `rd`, each with your answer; the one it waits on now. */
function lpvAsked(r, rd, now_) {
  const done = (rd.asked || []).map((a) => lpvSl("asked you", `<span>${esc(a.q || "a question")}</span><div class="lpv-meta">you answered: ${esc(a.answer)}</div>`)).join("");
  const open = rd.n === r.round && r.stop === "ask" && lpWaitsOnYou(r) ? lpvSl("asks you", `<span>${esc(lpQuestion(r))}</span><div class="lpv-meta">waits for your answer: the card on the right</div>`) : "";
  return done + open;
}
/** Steps: the run from top to bottom, as it went. Setup; then each round: what Cue sent, what it changed, what it asked
 *  you and decided, its check and its output, the reviewer's verdict, its time and cost; the rounds still to come; and
 *  how it ended. The round under way says "now". */
function lpvRounds(r) {
  if (!r) return `<div class="dk-empty">It hasn't run yet.</div>`;
  const rds = r.rounds || [], live = lpLive(r) || lpWaitsOnYou(r);
  const steps = [lpvSetup(r)];
  rds.forEach((rd, i) => {
    const now_ = i === rds.length - 1 && lpLive(r) && r.round === rd.n;
    const prev = i ? rds[i - 1] : null;
    const fixes = rd.notes && !(rd.asked || []).length ? lpvSl("your fixes", crewCode(rd.notes)) : "";
    const cost = now_ ? `${lpDur(rd.work_ms || 0)} so far` : lpRdCost(r, rd);
    const sent = lpvSent(r, rd);
    steps.push(lpvStep(`round ${rd.n}`, [fixes, lpvChange(r, rd, prev, now_), lpvAsked(r, rd, now_), lpvStepDecs(r, rd.n), lpvCheckStep(r, rd, now_), lpvReviewStep(r, rd, now_), cost ? lpvSl("spent", `<span class="lpv-meta">${esc(cost)}</span>`) : "", sent ? lpvSl("", sent) : ""], now_));
  });
  const next = (rds.at(-1)?.n || 0) + 1, max = r.max_rounds || LP_ROUNDS;
  if (live && next <= max) steps.push(lpvStep(next === max ? `round ${max}` : `${next} to ${max}`, [lpvSl("", `<span class="lpv-meta">Not yet.</span>`)], false, "lpv-yet"));
  if (!lpLive(r)) steps.push(lpvStep("end", [lpvSl(lpWaitsOnYou(r) ? "now" : "ended", lpvEnd(r))]));
  return steps.join("");
}
/** How the run ended (or what it waits on you for): in words, why, and what became of its work. */
function lpvEnd(r) {
  const head = lpWaitsOnYou(r) ? `Waiting on you: ${lpAsks(r)}` : r.status === "stopped" ? lpStopHead(r) : lpOutcome(r);
  const why = r.status === "stopped" && r.why && r.stop !== "ask" ? `<div class="lpv-meta">${esc(r.why)}</div>` : "";
  const work = r.status === "committed" ? `committed${r.branch ? ` on ${lpvCmd(r.branch)}` : ""}${r.commit ? ` as ${lpvCmd(lpSha(r.commit))}` : ""}` : r.status === "discarded" ? "its changes were thrown away" : r.status === "aside" ? "its changes were kept as they are" : r.status === "green" ? "nothing is committed yet" : "";
  const at = r.ended_ms ? `${lpClock(r.ended_ms)} · ${lpDur(r.clock_ms || 0)} working · ${lpUsd(lpSpent(r) || 0)}` : "";
  return `<span>${esc(head[0].toUpperCase() + head.slice(1))}</span>${why}${work ? `<div>${work}</div>` : ""}${at ? `<div class="lpv-meta">${esc(at)}</div>` : ""}`;
}
/** Rules: its four rules in words, its limits, what it does once it passes, where it runs; Edit rules, its schedule,
 *  Delete. */
function lpvRules(l, r) {
  const x = l || r;
  const rows = lpRulesOf(l, r || {}).filter(([, , t]) => t).map(([, label, t]) => lpvLine(label, crewCode(t)));
  const cmd = r ? r.check_cmd : x.check_cmd;
  const check = lpvLine("The check", cmd ? `<span class="lp-mono">${esc(cmd)}</span>` : "None: the reviewer judges each round.");
  const lim = lpvLine("Limits", esc(`${lpPlural(x.max_rounds || LP_ROUNDS, "round")} · ${x.time_min || LP_TIME} min · ${lpUsd(x.spend_usd || LP_SPEND)}. It stops when it's green and reviewed, or at a limit; waiting on you isn't work.`));
  const green = lpvLine("Once it passes", x.on_green === "commit" ? "It commits on its branch (a new branch when on main). Pushing stays yours." : "It waits for you to look before anything is committed.");
  const where = l ? lpvLine("Where", `${lpWhen(l) ? "A new hosted session each run" : l.session_id ? `In ${esc(nameOf(l.session_id, l.project))}` : "A new hosted session"}${l.cwd ? ` · <span class="lp-mono">${esc(l.cwd)}</span>` : ""}`) : "";
  const editable = l && lpEditable(l.id);
  const acts = !l ? "" : `<div class="lpv-acts">${editable ? `<button class="btn small" data-lp-edit="${esc(l.id)}">Edit rules</button>` : `<span class="lpv-meta">Edit once this run ends.</span>`}
    ${l.schedule?.every ? `<button class="btn small" data-lp-sched="${esc(l.id)}">${l.schedule.paused ? "Resume schedule" : "Pause schedule"}</button>` : ""}<span class="grow"></span>
    ${lpDelArm === l.id ? `<button class="btn small deny" data-lp-del="${esc(l.id)}">Delete it</button>` : `<button class="btn small" data-lp-del="${esc(l.id)}">Delete</button>`}</div>`;
  return `${rows.join("")}${check}${lim}${green}${where}${acts}`;
}
/** Crew: its lead and each teammate, with where each is. */
function lpvCrew(r) {
  const live = lpLive(r), quiet = r.quiet_mates || [];
  const word = (m) => (quiet.includes(m.name) ? "quiet" : live ? "working" : "done");
  return [lpvLine("lead", "Runs the rounds and asks you", live ? "working" : "done"), ...(r.mates || []).map((m) => lpvLine(m.name, esc(m.what || "A part of the job"), word(m)))].join("");
}
/** Runs: each run of the loop, newest first; one picked shows on the page. */
function lpvRuns(e, r) {
  return e.runs.map((x) => `<button class="lpv-run${x.id === r.id ? " on" : ""}" data-lpv-run="${esc(x.id)}"><span class="lpv-k">${esc(lpRanWhen(x))}</span><span class="lpv-rb"><span>${esc(lpLive(x) ? lpDoing(x) : lpOutcome(x))}</span><span class="lpv-meta">${esc([lpPlural((x.rounds || []).length, "round"), lpTimeWords(x), lpSpent(x) ? lpUsd(lpSpent(x)) : ""].filter(Boolean).join(" · "))}</span></span></button>`).join("");
}
/** The day's frame on the right, as the Desk's page (deskPage), without its Hide panel: back, the icon and name, Now,
 *  the body and the foot. */
const lpvFrame = ({ back, acts = "", title, moving = false, meta = "", now, panel = "", main, foot = "", attrs = "" }) => `<div class="dk-card dk-right lpv-right"${attrs}><div class="dk-pg" data-desk-page="loop"><div class="dk-ph"><div class="dk-ph1">${back}<span class="grow"></span>${acts}</div>`
  + `<h1 class="dk-ph2"><span class="dk-hk">${lpIcon(18, moving)}</span><span class="dk-tname">${title}</span></h1>${meta ? `<div class="dk-ph3">${meta}</div>` : ""}</div>`
  + `<aside class="dk-panel">${now}${panel}</aside><div class="dk-pgm">${main}${foot}</div></div></div>`;
/** The run a picked loop shows: one picked in its Runs tab, else the one that matters. */
const lpvRunOf = (e) => (e && ((lpRunPick && e.runs.find((x) => x.id === lpRunPick)) || e.r)) || null;

// ---------- Right (option D): "This loop", plain heads: Waiting on you, Finish line, Spend, Up next ----------
/** How many things wait on you on run `r`: each decision that asks, else the one stop. */
const lpvWaitN = (r) => (!r || !lpNeeds(r) ? 0 : r.stop === "decide" ? Math.max(1, (r.decisions || []).filter((d) => d.status === "asking").length) : 1);
/** A plain head over a part of the right column: small caps, and its count when it has one. */
const lpvRh = (label, n = null) => `<div class="lpv-rh${n === 0 ? " none" : ""}">${label}${n === null ? "" : ` <span class="n">${n}</span>`}</div>`;
/** One line of the Finish line: a quiet key, then its words. */
const lpvKv = (k, v, cls = "") => `<div class="lpv-kv"><span class="lpv-kk">${esc(k)}</span><span class="lpv-kvv${cls ? ` ${cls}` : ""}">${v}</span></div>`;
/** The last round whose check ran ("" before one ran). */
const lpvLastRd = (r) => [...(r?.rounds || [])].reverse().find((x) => x.checked_ms || x.pass != null) || null;
/** A check in a few words: "10 of 12 pass", "passed", "failed". */
const lpvCheckShort = (rd) => (rd.passed != null && rd.failed != null ? `${rd.passed} of ${rd.passed + rd.failed} pass` : rd.pass === true ? "passed" : rd.pass === false ? "failed" : "");
/** Spend: rounds, time and money, each used of its budget (before a run: its budget, none used); amber from 80%. */
function lpvSpend(l, r) {
  const x = r || l || {}, max = x.max_rounds || LP_ROUNDS, min = x.time_min || LP_TIME, usd = x.spend_usd || LP_SPEND;
  const used = r ? [r.round || 0, Math.round((r.clock_ms || 0) / 60000), lpSpent(r) || 0] : [0, 0, 0];
  const bar = (name, part, words) => { const p = Math.min(1, Math.max(0, part)); return `<div class="lpv-lim"><span class="lpv-kk">${name}</span><span class="lpv-bar"><i class="${p >= 0.8 ? "amb" : ""}" style="width:${Math.round(p * 100)}%"></i></span><b>${esc(words)}</b></div>`; };
  const strip = lpvStrip(r, max);
  const rounds = strip ? `<div class="lpv-lim lpv-rlim"><span class="lpv-kk">Rounds</span>${strip}<b>${esc(`${used[0]} of ${max}`)}</b></div>` : bar("Rounds", used[0] / max, `${used[0]} of ${max}`);
  return `<div class="lpv-sec">${lpvRh("Spend")}<div class="lpv-lims">${rounds}${bar("Time", used[1] / min, `${used[1]} of ${min} min`)}${bar("Money", used[2] / usd, `${lpUsd(used[2])} of ${lpUsd(usd)}`)}</div>`
    + "</div>";
}
/** Run `r`'s rounds as the new Desk's strip (#739, desk/c.js deskCStrip; desk-c.css .dkn-ks): a piece per round of its
 *  `max`, each done one as long as its work took (all alike when no time was kept); the round it's at in the Board's
 *  waiting stripes, moving while its lead works; rounds to come as stubs. Each round's time is in the panel's Activity.
 *  "" before a run, or past 12 rounds (the plain bar then). */
function lpvStrip(r, max) {
  if (!r || max > 12) return "";
  const at = r.round || 0, on = lpLive(r) || lpWaitsOnYou(r), live = r.status === "working";
  const ms = (k) => (r.rounds || []).find((x) => x.n === k)?.work_ms || 0;
  const timed = (r.rounds || []).some((x) => x.work_ms);
  const ps = Array.from({ length: max }, (_, i) => {
    const k = i + 1, st = k < at || (k === at && !on) ? "done" : k === at ? "cur" : "todo";
    const w = timed ? Math.max(Math.sqrt(ms(k) / 1000), 1) : 1;
    return `<span class="dkn-kp ${st}${st === "cur" && live ? " live" : ""}"${st === "todo" ? "" : ` style="flex-grow:${w.toFixed(2)}"`}><i></i></span>`;
  }).join("");
  return `<span class="dkn-ks lpv-ks" role="img" aria-label="${esc(`Round ${at} of ${max}`)}">${ps}</span>`;
}
/** A stop Resume carries on from with one more round (loop_acts.rs loop_more): you stopped it, it ran out of rounds,
 *  time or spend, made no progress, a teammate went quiet, or something went wrong. The rest wait on a choice on
 *  its card. */
const LP_RESUMABLE = ["", "you", "rounds", "time", "spend", "progress", "mate", "error"];
const lpvResumable = (r) => !!r && r.status === "stopped" && LP_RESUMABLE.includes(r.stop || "");
/** Its rounds as B's dots beside the word: done filled, the one under way lighter, the rest open rings; a passed
 *  run's only the rounds it took; a stopped one's still to go open (Resume goes on into them). "" past LP_DOTS_MAX. */
function lpvDots(r, max) {
  const passed = r.status === "green" || r.status === "committed", live = lpLive(r) || lpWaitsOnYou(r);
  const n = passed ? r.round || 0 : max;
  if (!n || n > LP_DOTS_MAX) return "";
  const done = live ? Math.max(0, (r.round || 0) - 1) : r.round || 0, cur = live && r.round ? r.round - 1 : -1;
  return `<span class="lp-dots" aria-hidden="true">${Array.from({ length: n }, (_, i) => `<i class="${i < done ? "d" : i === cur ? "c" : ""}"></i>`).join("")}</span>`;
}
/** Now, at the top of This loop's Now tab (option B), the same in every state: a dot, where it stands in a word, its
 *  rounds as dots and in words ("round 2 of 3"); the last check; stopped, why. The one place its state is said. */
function lpvNow(l, r) {
  const n = lpvWaitN(r);
  const word = !r ? "Not run yet" : r.status === "green" || r.status === "committed" ? "Passed" : lpLive(r) ? (r.status === "paused" ? "Paused" : n ? "Waiting on you" : "Working") : lpWaitsOnYou(r) ? "Waiting on you" : r.status === "stopped" ? "Stopped" : lpOutcome(r)[0].toUpperCase() + lpOutcome(r).slice(1);
  const passed = r && (r.status === "green" || r.status === "committed");
  const dot = passed ? "work" : n ? "ask" : r && lpLive(r) && r.status !== "paused" ? "work" : "stop";
  const max = r ? Math.max(r.max_rounds || LP_ROUNDS, r.round || 0) : 0;
  const sub = !r ? (l ? lpWhen(l) || "once" : "") : !r.round ? "before round 1" : passed ? `after ${lpPlural(r.round, "round")}` : `round ${r.round} of ${max}`;
  const rd = r && lpvLastRd(r), last = rd && lpvCheckShort(rd);
  const why = r && r.status === "stopped" && !lpWaitsOnYou(r) ? r.why || LP_STOP_WORDS[r.stop] || "" : r?.status === "paused" || r?.status === "reported" ? r.why || "" : "";
  return `<div class="lpv-sec lpv-now">${lpvRh("Now")}<div class="lpv-nowr"><i class="dk-pdot ${dot}" aria-hidden="true"></i><b>${esc(word)}</b>${r ? lpvDots(r, max) : ""}${sub ? `<span class="lpv-meta">${esc(sub)}</span>` : ""}</div>`
    + `${last ? `<div class="lpv-meta">Last check: ${esc(last)}</div>` : ""}${why ? `<div class="lpv-meta">${esc(why)}</div>` : ""}</div>`;
}
/** Up next, one quiet line (option B): the round after this one, or when it runs again. */
function lpvNext(l, r) {
  if (r && r.status === "stopped" && !lpWaitsOnYou(r)) return lpvResumeWords(r);
  if (r && r.status === "green") return "Commit it or send fixes, on its card at the end of the chat.";
  if (!r || (lpEnded(r) && !lpWaitsOnYou(r))) {
    const at = l && lpNextAt(l), s = l?.schedule;
    return !l ? "It won't run again." : s?.every && s.paused ? "Its schedule is paused." : s?.every === "head" ? "On the next commit." : at ? `Again ${lpSoon(at)}.` : "When you start it.";
  }
  const max = r.max_rounds || LP_ROUNDS;
  if (r.status === "paused") return `Paused before round ${r.round || 1}: Resume starts it.`;
  if (!r.round) return "Round 1, once the check is set.";
  if (lpNeeds(r)) return "It goes on once you answer.";
  return r.round >= max ? "Last round: if the check fails, it stops and asks you." : `Round ${r.round + 1} if the check fails.`;
}
/** What Resume does for stopped run `r` (loop_acts.rs loop_more: one more round, with 15 more minutes on a time stop
 *  and the spend raised on a spend stop); a stop Resume can't carry on from: where you choose. */
function lpvResumeWords(r) {
  if (!lpvResumable(r)) return "Choose what it does on its card at the end of the chat.";
  const k = (r.round || 0) + 1, max = Math.max(r.max_rounds || LP_ROUNDS, k), last = lpvLastRd(r);
  const of = `round ${k} of ${max}`;
  if (r.stop === "rounds") return `Resume gives it one more round, round ${k}.`;
  if (r.stop === "time") return `Resume gives it 15 more minutes and runs ${of}.`;
  if (r.stop === "spend") { const per = (lpSpent(r) || 0) / Math.max(1, r.round || 1); return `Resume raises spend to ${lpUsd(Math.round(((lpSpent(r) || 0) + Math.max(per, 1)) * 100) / 100)} and runs ${of}.`; }
  return last?.pass === false ? `Resume runs ${of}: it fixes what the check still fails.` : `Resume runs ${of}: it carries on with the goal.`;
}
/** The right column for a picked loop (#952, option B on #951): one white card, This loop, with its own tabs. Now:
 *  where it stands, Spend, Done when, Up next, Pause and Stop; once it ends, what changed (passed) or what still fails
 *  (stopped). A scheduled loop with nothing running: when it runs, its last run, Run now and Edit. Rounds: the run top
 *  to bottom, then what it decided. Rules: its rules, your notes, its crew. Runs: each run. Its result and what it
 *  asks you are at the end of its chat. */
function lpvRight(e) {
  const l = e.loop, r = lpvRunOf(e);
  const tabs = lpvTabs(e, r), tab = tabs.some(([t]) => t === lpTab) ? lpTab : "now";
  const row = `<div class="dkn-stabs lpv-tabs"><span class="tabtrk" role="tablist">${tabs.map(([t, label, k]) => `<button class="dkn-stab${t === tab ? " on" : ""}" role="tab" aria-selected="${t === tab}" data-lpv-tab="${t}">${label}${k ? ` <span class="n">${k}</span>` : ""}</button>`).join("")}</span></div>`;
  const sec = (head, body) => `<div class="lpv-sec">${lpvRh(head)}${body}</div>`;
  let body;
  if (tab === "rounds") body = r ? `${lpvRounds(r)}${(r.decisions || []).length ? sec("Decisions", lpvDecs(r) || "") : ""}` : `<div class="dk-empty">It hasn't run yet.</div>`;
  else if (tab === "rules") body = `${lpvRules(l, r)}${sec("Added", lpvAdded(l, r))}${r?.mates?.length ? sec("Crew", lpvCrew(r)) : ""}`;
  else if (tab === "runs") body = r ? lpvRuns(e, r) : `<div class="dk-empty">It hasn't run yet.</div>`;
  else if (l?.schedule?.every && !(r && (lpLive(r) || lpNeeds(r)))) {
    // A scheduled loop between runs: when it runs and how its last run went.
    const lastRun = r ? `${lpRanWhen(r)} · ${lpOutcome(r)}${lpSpent(r) ? ` · ${lpUsd(lpSpent(r))}` : ""}` : "Not yet.";
    body = `${lpNoFolderLine(l)}${sec("Runs", `<div class="lpv-txt">${esc(lpWhen(l)[0].toUpperCase() + lpWhen(l).slice(1))}${l.cwd ? `, in <span class="lp-mono">${esc(homeless(l.cwd))}</span>` : ""}</div>`)}`
      + `${sec("Last run", `<div class="lpv-txt">${esc(lastRun)}</div>`)}<div class="lpv-rcb">${lpvActs(l, null)}${lpEditable(l.id) ? `<button class="btn small" data-lp-edit="${esc(l.id)}">Edit</button>` : ""}</div>`;
  } else {
    const ended = r && lpEnded(r) && !lpWaitsOnYou(r);
    const rd = r && lpvLastRd(r);
    const after = !ended ? "" : r.status === "stopped" || r.status === "aside"
      ? (rd?.failing?.length ? sec("Still failing", `<div class="lpv-txt">${rd.failing.slice(0, 6).map((x) => `<span class="lp-mono">${esc(x)}</span>`).join("<br>")}</div>`) : "")
      : (r.changes?.files?.length ? sec("Changed", lpvChangedFiles(r)) : "");
    const x = r || l || {};
    const done = x.check_cmd ? `<span class="lp-mono">${esc(x.check_cmd)}</span> passes` : r?.stop === "check" ? "Not chosen yet" : `The reviewer says it's done${x.done_when ? `: ${esc(x.done_when)}` : ""}`;
    const acts = lpvActs(l, r);
    body = `${l ? lpNoFolderLine(l) : ""}${lpvNow(l, r)}${lpvSpend(l, r)}${after}`
      + `${sec("Done when", `<div class="lpv-txt">${done}</div>`)}${sec("Up next", `<div class="lpv-meta">${esc(lpvNext(l, r))}</div>`)}${acts ? `<div class="lpv-rcb">${acts}</div>` : ""}`;
  }
  return `<div class="lpv-right lpv-col" data-loop-side="${esc(e.key)}"><div class="dk-card dkn-card lpv-rcard"><div class="lpv-rhd"><b>${lpIcon(15)}This loop</b></div>${row}`
    + `<div class="dk-scroll lpv-rbody" data-scroll-key="lpv-right:${esc(e.key)}:${tab}"><div class="lpv-body lpv-${tab}">${body}</div></div></div></div>`;
}
/** At the end of the loop's chat (option B): what it asks you, each ask as its card; once it ends, its result card
 *  (Commit, Diff, Send fixes… or, stopped, what still fails and what you can do). */
function lpvEndCard(r) {
  if (!r) return "";
  // The round it ended on (or stopped at to ask you), as a band over its card, as Cue's messages band the rounds before.
  const last = (r.rounds || []).find((x) => x.n === r.round) || (r.rounds || []).slice(-1)[0];
  const rd = (lpEnded(r) || lpvWaitN(r)) && last;
  const band = !rd ? "" : rd.checked_ms || rd.pass != null ? lpvDoneBand(rd)
    : r.status === "stopped" ? `<div class="lpv-div"><span>Round ${rd.n} stopped${LP_STOP_WORDS[r.stop] ? ` · ${esc(LP_STOP_WORDS[r.stop].toLowerCase())}` : ""}</span></div>` : "";
  return band + lpvEndCardOwn(r);
}
function lpvEndCardOwn(r) {
  if (lpvWaitN(r)) return `<div class="lpv-endcard lpv-wait" data-key="lpv-end">${lpvGate(r)}${lpLoopOf(r) ? lpLetNext(lpLoopOf(r), r) : ""}</div>`;
  return lpEnded(r) ? `<div class="lpv-endcard" data-key="lpv-end">${lpResult(r)}</div>` : "";
}
/** Nothing picked: how the night went, what ran since you looked, and the oldest thing that waits on you, its card. */
function lpvDay(list) {
  const t = now(), dayName = new Date(t).toLocaleDateString(undefined, { weekday: "long" });
  const night = new Date(t); night.setHours(-2, 0, 0, 0);
  const runs = list.flatMap((e) => e.runs);
  const overnight = runs.filter((r) => r.created_ms >= night.getTime() && r.created_ms <= night.getTime() + 8 * 3600000).length;
  const since = lpLookedPrev ? runs.filter((r) => lpEnded(r) && (r.ended_ms || 0) > lpLookedPrev).length : 0;
  const needs = list.filter((e) => lpGroupOf(e) === "needs"), running = list.filter((e) => lpGroupOf(e) === "live").length;
  const title = overnight ? `${overnight} ran overnight` : since ? `${since} ran since you looked` : runs.length ? "Nothing ran overnight" : "Nothing has run yet";
  const now_ = deskPnow({ dot: needs.length ? "ask" : running ? "work" : "stop", word: needs.length ? `${needs.length} need${needs.length === 1 ? "s" : ""} you` : "Nothing needs you", fold: running ? `${running} running` : "" });
  const recent = list.filter((e) => e.r && (lpLive(e.r) || (e.r.ended_ms || e.r.created_ms) > Math.min(night.getTime(), lpLookedPrev || night.getTime()))).slice(0, 5);
  const line = (e) => `<div class="dk-srow lpv-drow" role="button" tabindex="0" data-lp-sel="${esc(e.key)}"><div class="dk-s1">${lpvRowIc(lpGroupOf(e))}<span class="dk-nm">${esc(e.name)}</span></div><div class="dk-s2"><span class="dk-w">${esc(lpNeeds(e.r) ? `${lpOutcome(e.r)} · waiting for you` : lpLive(e.r) ? `Still going · ${lpDoing(e.r)}` : `${lpRanWhen(e.r)} · ${lpOutcome(e.r)}`)}</span></div></div>`;
  const oldest = [...needs].sort((a, b) => (a.r.ended_ms || a.r.updated_ms) - (b.r.ended_ms || b.r.updated_ms))[0];
  const main = `<div class="dk-pane lpv-pane lpv-day" data-scroll-key="lpv-day">${recent.length ? recent.map(line).join("") : `<div class="dk-empty">Pick a loop on the left to see it.</div>`}</div>`;
  const foot = oldest ? `<div class="lpv-for"><button class="dk-back" data-lp-sel="${esc(oldest.key)}">${esc(oldest.name)} ›</button></div>${lpvGate(oldest.r)}` : "";
  return lpvFrame({ back: `<span class="dk-back dk-here">${esc(dayName)}</span>`, title: esc(title), now: now_, main, foot });
}

// ---------- Middle (option E): the lead's chat, with the loop's history as tabs over it ----------
/** The chat card's sid, and whether its chat sat at its end before this draw (it then stays at the end). */
let lpvChatSid = null, lpvChatEnd = true;
/** The box under the loop's chat: the Desk's own box to a session (desk/view.js, a session's chat box: two lines,
 *  pictures, the mic, its quick phrases and the suggested reply); Send (or Enter) goes to the session through the
 *  Desk's own send (deskSendBox). */
function lpvBox(sid, s, placeholder = "Tell its lead… it reads this at the next round", phrases = LP_PHRASES) {
  const key = deskBoxKey({ sid });
  const top = `<div class="quick">${phrases.map((p) => `<button class="qp" data-quick="${esc(key)}" data-phrase="${esc(p)}">${esc(p)}</button>`).join("")}</div>`;
  return `<div class="foot lpv-foot">${boxHtml({ key, look: "composer", rows: 2, drop: true, lpOwn: true, placeholder, top, extra: `<kbd class="lpv-kbd">⌘↵</kbd>`, send: { attrs: `data-desk-send="${esc(key)}"` } })}</div>`;
}
/** A loop's chat's quick phrases (option B), in place of yours: they go to its lead as any message does. */
const LP_PHRASES = ["Keep going", "Run the tests", "What's left?"];
/** Added: what goes to its lead at each run's start: your notes and what it learned, each whole with who and when,
 *  Edit and ×; + Add a note. */
function lpvAdded(l, r) {
  if (!l) return `<div class="dk-empty">The loop is gone: nothing carries on.</div>`;
  const notes = l.notes || [], adding = lpNoteEdit?.loop === l.id && !lpNoteEdit.id;
  const rows = notes.map((n) => lpPageNote(l, r || {}, n)).join("");
  return `<div class="lpv-hint">Your notes and what it learned go to its lead at the start of each run.</div>${rows || (adding ? "" : `<div class="dk-empty">Nothing yet.</div>`)}${adding ? lpNoteBox() : `<button class="mt-lk lb-add" data-lp-note-add="${esc(l.id)}">+ Add a note</button>`}`;
}
/** This loop's own tabs, in the right column (#952, option B on #951): Now (where it stands, what waits on you, its
 *  result, the finish line, spend, up next), Rounds (the run top to bottom, then what it decided), Rules (its rules,
 *  your notes, its crew) and Runs. */
const lpvTabs = (e, r) => [["now", "Now", 0], ["rounds", "Rounds", (r?.rounds || []).length], ["rules", "Rules", 0], ["runs", "Runs", e.runs.length > 1 ? e.runs.length : 0]];
/** Cue's message for round `n` of run `r`, taken apart (null when `t` isn't one of Cue's exact sends: a message you
 *  typed that starts "Round 3 of 5: …" stays yours). The templates are src-tauri/src/hub/loops/runner.rs (round_message, the reviewer's
 *  round, the notes round) and src-tauri/src/hub/loops/loop_decisions.rs (the change round, "Also, the user changed a decision"). */
function lpvRoundMsg(r, t) {
  const m = /^Round (\d+) of (\d+)[:,]/.exec(t), n = m ? +m[1] : 0;
  if (!m || n < 2 || +m[2] !== r.max_rounds || !(r.rounds || []).some((x) => x.n === n)) return null;
  const tail = "\n\nEnd your turn when that's done; Cue runs the check again.", also = "\n\nAlso, the user changed a decision:\n\n";
  let head = t.endsWith(tail) ? t.slice(0, -tail.length) : t, changes = "";
  const at = head.indexOf(also);
  if (at >= 0) { changes = head.slice(at + also.length); head = head.slice(0, at); }
  const pre = `Round ${n} of ${r.max_rounds}`, cmd = r.check_cmd || "", lit = (x) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const passes = cmd ? `\`${cmd}\` passes` : `it's done (${r.done_when || ""})`;
  if (head === `${pre}: ${passes}.`) return changes ? { n, changes } : null;
  if (t.endsWith(tail)) return null;
  let x;
  if (cmd && (x = new RegExp(`^${lit(pre)}: \`${lit(cmd)}\` failed \\([^\\n]*\\)\\. The end of its output:\\n\\n\`\`\`\\n[^]*\\n\`\`\`\\n\\nFix it, then end your turn; Cue runs it again\\.$`).exec(head))) return { n, changes };
  if (!cmd && (x = new RegExp(`^${lit(pre)}: the reviewer found \\d+ blocking \\(it judges whether it's done: [^]*\\):\\n\\n[^]*\\n\\nFix them, then end your turn; the reviewer looks again\\.$`).exec(head))) return { n, review: true, changes };
  if (cmd && (x = new RegExp(`^${lit(pre)}: \`${lit(cmd)}\` passes, but the reviewer found \\d+ blocking:\\n\\n[^]*\\n\\nFix them, then end your turn; Cue runs the check and the reviewer again\\.$`).exec(head))) return { n, review: true, changes };
  if (!changes && (x = new RegExp(`^${lit(pre)}, with these notes from me:\\n\\n([^]*)\\n\\nEnd your turn when they're done and you think [^]*; Cue looks then\\.$`).exec(head))) return { n, notes: x[1] };
  return null;
}
/** A round's message whose words aren't today's templates (an older loop's): "Round n of …" sent within a few minutes
 *  of when its saved round n began, so the chat still bands it. Only the band: what it carried is on the Rounds tab. */
function lpvRoundAt(r, t, at) {
  const m = /^Round (\d+) of \d+/.exec(t), n = m ? +m[1] : 0, rd = n >= 2 && (r.rounds || []).find((x) => x.n === n);
  return rd && at && rd.started_ms && Math.abs(at - rd.started_ms) < 5 * 60000 ? { n, changes: "", band: true } : null;
}
/** Your own words in a change Cue carried to round `n`: each decision you changed for it ("instead: …"), else the
 *  change paragraph as Cue sent it. */
function lpvChangeWords(r, n, changes) {
  const mine = (r.decisions || []).filter((d) => d.applied_round === n && d.change).map((d) => d.change);
  return mine.length ? mine.join("\n\n") : changes;
}
/** What Cue sent the lead for its loop, drawn as option D has it (null for anything else): the first message as your
 *  bubble with only the goal (Cue's standing rules left out: they're on the Rules tab); each later round's message as
 *  quiet divider lines ("Round 1 done · check failed, 10 of 12 pass · 8m · $0.70", "Round 2 started"), your fixes or
 *  your changed decisions as your bubble under them. What Cue sent each round is under it on the Steps tab. */
/** The quiet band for a round that's done (option B): "Round 1 done · check failed, 10 of 12 pass · 8m · $0.70", the
 *  check's words red when it failed, green-ink when it passed. `review`: the reviewer found more. */
function lpvDoneBand(rd, review = false) {
  const short = lpvCheckShort(rd), more = short && short !== "failed" && short !== "passed" ? `, ${esc(short)}` : "";
  const check = review ? "the reviewer found more" : rd.pass === true ? `<span class="lpv-ok">check passed</span>${more}` : rd.pass === false ? `<span class="lpv-bad">check failed</span>${more}` : "";
  const cost = [rd.work_ms ? lpDur(rd.work_ms) : "", (rd.usd || 0) + (rd.review_usd || 0) ? lpUsd((rd.usd || 0) + (rd.review_usd || 0)) : ""].filter(Boolean).map(esc);
  return `<div class="lpv-div"><span>Round ${rd.n} done${[check, ...cost].filter(Boolean).map((x) => ` · ${x}`).join("")}</span></div>`;
}
/** Briefs (a run's id) opened in full with Show all. */
const lpvBriefOpen = new Set();
/** Inline "1) … 2) … 3) …" steps (in order, from 1, at least two) each on a line of their own, so they draw as a list. */
function lpvBriefSteps(s) {
  const at = [];
  for (const m of s.matchAll(/(^|[\s:;,.])(\d{1,2})\)\s+/g)) if (+m[2] === at.length + 1) at.push(m.index + m[1].length);
  if (at.length < 2) return s;
  let out = "", from = 0;
  for (const i of at) { out += `${s.slice(from, i).replace(/\s+$/, "")}\n`; from = i; }
  return (out + s.slice(from)).replace(/^\n/, "");
}
const LPV_CMD = /(^|[\s(])((?:npm (?:run|test|ci|install|start|exec)|npx|pnpm|yarn|cargo (?:test|build|run|check|clippy|fmt)|git (?:status|diff|log|commit|push|pull|checkout|switch|merge|rebase|worktree|add|fetch|branch|show|reset)|pytest|python3? -m|bash|\.\/[\w./-]+)(?: [^\s,;:()`]+)*?)(?=[,;:)]|\.(?:\s|$)|\s+(?:and|then|or|passes|pass|fails|until|to|so|with|in|from|on|before|after|is|are)\b|$)/gm;
const LPV_PATH = /(^|[\s(])((?:~|\.{1,2})?\/[\w.@-]+(?:\/[\w.@-]+)*\/?|[\w.@-]+(?:\/[\w.@-]+){2,}\/?|[\w.@-]+(?:\/[\w.@-]+)*\/|(?:[\w.@-]+\/)*[\w.@-]+\.(?:rs|js|mjs|cjs|ts|tsx|jsx|json|md|css|html|sh|py|toml|ya?ml|lock|txt|swift|go|sql))(?=$|[\s),;:]|\.(?:\s|$))/gm;
/** Commands, paths and --flags outside `code` set as `code`. */
function lpvBriefCode(s) {
  const wrap = (x, re) => x.split(/(`[^`\n]*`)/).map((p, i) => (i % 2 ? p : p.replace(re, (_, pre, c) => `${pre}\`${c}\``))).join("");
  return wrap(wrap(wrap(s, LPV_CMD), LPV_PATH), /(^|\s)(--[\w-]+(?:=[^\s,;)]+)?)/gm);
}
/** A loop's goal as the brief that started it (#972): its first sentence as one line on top, the rest as Markdown
 *  (inline steps a list, commands and paths as code), folded past ~6 lines under Show all. Only how it's drawn: the
 *  goal Cue sent is as you wrote it. `key`: the run, for Show all. */
function lpvBrief(goal, key) {
  const g = String(goal || "").replace(/\r/g, "").trim(), stepsAt = lpvBriefSteps(g).indexOf("\n1) ");
  const para = g.split(/\n\s*\n/)[0], first = para.split("\n")[0];
  let head = /^[-*•]|^\d+[.)]\s|^#/.test(first) ? "" : (/^(.+?[.!?])(?=\s+[A-Z0-9"'(`]|\s*$)/s.exec(first)?.[1] || first);
  const cut = g.indexOf(" 1) ");
  if (head && stepsAt >= 0 && cut >= 0 && cut < head.length) head = g.slice(0, cut).replace(/[\s:,;-]+$/, "");
  const rest = g.slice(head.length).replace(/^[\s:]+/, "");
  const top = head ? `<div class="lpv-brief-s msg">${md(lpvBriefCode(head.replace(/\n/g, " ")), { cue: false })}</div>` : "";
  if (!rest) return `<div class="cv-you-text lpv-brief">${top}</div>`;
  const body = lpvBriefCode(lpvBriefSteps(rest));
  // About how many lines it draws: each line, wrapped at ~70 characters, with the summary line.
  const lines = 1 + body.split("\n").filter((l) => l.trim()).reduce((n, l) => n + Math.ceil(l.length / 70), 0);
  const long = lines > 6, open = long && lpvBriefOpen.has(key);
  const more = long ? `<button class="mg-lk lpv-brief-more" data-lpv-brief="${esc(key)}">${open ? "Show less" : "Show all"}</button>` : "";
  return `<div class="cv-you-text lpv-brief">${top}<div class="lpv-brief-b msg${long && !open ? " folded" : ""}">${md(body, { cue: false })}</div>${more}</div>`;
}
/** Whether `t` is one of Cue's messages that start the loop: its goal, then Cue's rules for it. Two can come: the
 *  ask for a check before round 1 (src-tauri/src/hub/loops/runner.rs, "Before any work, Cue needs a shell command"),
 *  then round 1 itself once you chose one. */
const lpvIsStart = (r, t) => !!r.goal && t.startsWith(`${r.goal}\n\n`) && t.includes("This is a loop Cue runs");
/** When the chat's first start message was sent (lpvChat reads it before each draw): only that one is drawn as the
 *  brief, "You · started the loop"; a later one is round 1 starting (#985: the goal showed twice). */
let lpvStartAt = null;
function lpvCueSaid(r, e) {
  const t = deskSaid(String(e?.text ?? "")).trim();
  if (!t) return null;
  const div = (w) => `<div class="lpv-div">${esc(w)}</div>`;
  const you = (text, note = "") => `<div class="cv-you lpv-you"><div class="cv-you-text">${esc(text).replace(/\n/g, "<br>")}</div><div class="mg-f"><span class="mg-st">You${note}${e.at_ms ? ` · ${ago(e.at_ms)} ago` : ""}</span></div></div>`;
  if (lpvIsStart(r, t) && lpvStartAt != null && e.at_ms !== lpvStartAt) return `<div class="lpv-div"><span><b>Round 1</b> started</span></div>`;
  if (lpvIsStart(r, t)) {
    const foot = `<div class="mg-f"><span class="mg-st">You · started the loop${e.at_ms ? ` · ${ago(e.at_ms)} ago` : ""}</span></div>`;
    return `<div class="cv-you lpv-you">${lpvBrief(r.goal, r.id || r.session_id || "")}${foot}</div>`;
  }
  const got = lpvRoundMsg(r, t) || lpvRoundAt(r, t, e.at_ms);
  if (!got) return null;
  const n = got.n, prev = (r.rounds || []).find((x) => x.n === n - 1), cur = (r.rounds || []).find((x) => x.n === n);
  const mine = got.notes != null ? cur?.notes || got.notes : got.changes ? lpvChangeWords(r, n, got.changes) : "";
  const how = got.notes != null ? " with your fixes" : got.changes ? " with your change" : "";
  const done = prev ? lpvDoneBand(got.notes != null ? { ...prev, pass: null } : prev, !!got.review) : div(`Round ${n - 1} done`);
  return `${done}<div class="lpv-div"><span><b>Round ${n}</b> started${esc(how)}</span></div>${mine ? you(mine) : ""}`;
}
/** The lead's chat, live, as the Desk draws a chat: the messages with what it does now under them, and the box, or its
 *  own ask's card while it asks. A reply opened in Read takes the chat's place. Its session gone: what it said last,
 *  and that its chat has closed. Returns [the chat's html, a reader that takes the card, or ""]. */
function lpvChat(e, r) {
  if (!r) { lpvChatSid = null; return [`<div class="dk-chat"><div class="dk-empty">${e ? "Its lead's chat shows here once it runs." : "A loop's lead talks here while it runs."}</div></div>`, ""]; }
  const sid = r.session_id, s = sid && sessionOf(sid);
  if (!s) {
    lpvChatSid = null;
    const said = lpSaid(r);
    return [`<div class="dk-chat">${said ? `<div class="cv-agent"><div class="lpv-meta">Its lead, last round</div><div class="msg cv-text">${crewCode(said)}</div></div>` : `<div class="dk-empty">Its lead didn't say anything.</div>`}${lpvEndCard(r)}</div><div class="dk-ended">Its chat has closed.</div>`, ""];
  }
  const asking = state.items.find((i) => i.session_id === sid && actionableRequest(i));
  const rd = deskReader(s, asking || null);
  if (rd) return ["", rd];
  if (lpvChatSid !== sid) { lpvChatSid = sid; lpvChatEnd = true; }
  lpvStartAt = conversation(null, s).find((m) => m.role === "you" && lpvIsStart(r, deskSaid(String(m.text ?? "")).trim()))?.at_ms ?? null;
  // Cue's round messages stay in this chat as its bands (option B): not moved out to Activity as a Desk chat moves Cue's.
  const rows = deskChatRows(s, { dkOut: false, you: (m, n) => lpvCueSaid(r, m) || (typeof deskCueNote === "function" ? deskCueNote(m, n) : null) }), where = whereNow(null, s);
  const foot = asking ? `<div class="dk-ask">${askFoot(asking, sid, asking.harness || s.harness || "claude", deskBoxKey({ sid }))}</div>` : lpvBox(sid, s);
  const end = lpvEndCard(r);
  return [`<div class="dk-chat lpv-chat" data-scroll-key="lpv-chat:${esc(sid)}">${rows || where || end ? `${rows}${where}${end}` : `<div class="dk-empty">Nothing said yet.</div>`}</div>${foot}`, ""];
}
/** The session's own tabs over the loop's chat (#952): Chat · Files · Activity · Agents · Scripts, as a session's
 *  chat on the Desk has them; by session, what each shows kept across draws. */
const lpvSTab = new Map();
const LP_STABS = [["chat", "Chat"], ["files", "Files"], ["activity", "Activity"], ["agents", "Agents"], ["scripts", "Scripts"]];
/** The middle card (#952, option B on #951): the loop's session's chat as the Desk draws a session's, as wide as the
 *  Desk's chat: the Desk's one header (the loop's icon, Loop and its name; its project and when it runs on the quiet
 *  line; Open its session), the session's own five tabs, then the chat and its box. Where the loop stands is never
 *  said here: only in This loop on the right. With nothing picked, loopsView draws the ask (lpvAsk) instead. */
function lpvMid(e, picked) {
  const head = (name, meta, acts = "") => `<div class="dkh lpv-dkh" data-desk-head="loop"><div class="dkh-r"><h1 class="dkh-t"><span class="lpv-hk">${lpIcon(16)}</span><span class="dkh-k">Loop</span><span class="dkh-sep">·</span><span class="dkh-n">${name}</span></h1><div class="dkh-acts">${acts}</div></div><div class="dkh-m">${meta || "&nbsp;"}</div></div>`;
  const card = (attrs, inner) => `<div class="dk-card dk-right lpv-mid"${attrs}><div class="dkn-sp lpv-sp" data-desk-page="session">${inner}</div></div>`;
  if (!e) { lpvChatSid = null; return card("", `${head("Its lead's chat", "")}<div class="dkn-spm">${lpvChat(null, null)[0]}</div>`); }
  const l = e.loop, r = lpvRunOf(e), sid = r?.session_id || "", s = sid && sessionOf(sid);
  const meta = esc([e.project ? projLabel(e.project) : "", "loop", l ? lpWhen(l) : ""].filter(Boolean).join(" · "));
  const open = s ? `<button class="btn small" data-lp-chat="${esc(sid)}">Open its session</button>` : "";
  const attrs = picked ? ` data-loop-page="${esc(e.key)}"${r ? ` data-run="${esc(r.id)}"` : ""}` : "";
  const hd = head(esc(e.name), meta, open);
  if (!s) { const [chat] = lpvChat(e, r); return card(attrs, `${hd}<div class="dkn-spm">${chat}</div>`); }
  const tab = LP_STABS.some(([t]) => t === lpvSTab.get(sid)) ? lpvSTab.get(sid) : "chat";
  const nFiles = r?.base ? (lpRunOwn(r).files || []).length : 0;
  const tabs = `<div class="dkn-stabs lpv-stabs"><span class="tabtrk" role="tablist">${LP_STABS.map(([t, label]) => `<button class="dkn-stab${t === tab ? " on" : ""}" role="tab" aria-selected="${t === tab}" data-lpv-stab="${t}" data-sid="${esc(sid)}">${label}${t === "files" && nFiles ? ` <span class="n">${nFiles}</span>` : ""}</button>`).join("")}</span></div>`;
  if (tab === "chat") {
    const [chat, rd] = lpvChat(e, r);
    if (rd) return `<div class="dk-card dk-right lpv-mid"${attrs}>${rd}</div>`;
    return card(attrs, `${hd}${tabs}<div class="dkn-spm">${chat}</div>`);
  }
  lpvChatSid = null;
  const body = tab === "files" ? `<div class="dk-pane dkn-sfiles" data-scroll-key="lpv-files:${esc(sid)}">${lpvFilesTab(r)}</div>`
    : `<div class="dk-pane lpv-bg" data-scroll-key="lpv-${tab}:${esc(sid)}">${bgPage(sid, tab)}</div>`;
  return card(attrs, `${hd}${tabs}<div class="dkn-spm">${body}</div>`);
}
/** After a draw: the lead's chat at its end when it's new or sat at its end. */
function lpvSettle() {
  const c = document.querySelector(".lpv-chat");
  // Earlier messages just went in above (chat/thread.js loadOlder, as Earlier messages loads them in every chat):
  // what you were reading stays put, as on the Desk (desk/view.js deskSettle).
  if (c && holdChat != null && holdChatSid === lpvChatSid) { c.scrollTop = c.scrollHeight - holdChat; holdChat = null; holdChatSid = null; lpvChatEnd = false; }
  else if (c && lpvChatEnd) c.scrollTop = c.scrollHeight;
  // A window too narrow for every tab scrolls their row: the picked one stays in view.
  const row = document.querySelector(".lpv-right .lpv-tabs"), on = row?.querySelector(".dkn-stab.on");
  if (on && row.scrollWidth > row.clientWidth) row.scrollLeft = Math.max(0, row.scrollLeft + on.getBoundingClientRect().right - row.getBoundingClientRect().right + 12);
}

/** The Loops tab: the New loop form while it's open; with no loop at all, the ways in; else the three cards. */
function loopsView() {
  if (loopsList === null) loopsRead();
  if (lp && !lp.pop) return lpForm();
  const runs = loopRuns || [];
  if (loopsList === null) return `<div class="lp"><div class="lp-body"><div class="quiet-line itab-empty">Reading…</div></div></div>`;
  const asks = lpAskRows();
  const list = lpRanked();
  const ask = lpPicked?.startsWith(LP_ASK) ? asks.find((a) => LP_ASK + a.sid === lpPicked) : null;
  if (lpPicked && !ask && !list.some((e) => e.key === lpPicked)) lpPick(null);
  const picked = lpPicked && list.find((e) => e.key === lpPicked);
  // Was the chat at its end before this draw? (Still the old page here.)
  const c = document.querySelector(".lpv-chat");
  if (c) lpvChatEnd = c.scrollHeight - c.scrollTop - c.clientHeight < 40;
  queueMicrotask(lpvSettle);
  // Nothing picked: the ask (#987); a Draft row: its chat and This loop.
  const mid = ask ? lpvAskMid(ask) : picked ? lpvMid(picked, true) : lpvAsk();
  return `<div class="board dk-board lpv lpv-c dk-c">${lpvList(list, asks)}${mid}${ask ? lpvAskRight(ask) : picked ? lpvRight(picked) : lpvDay(list)}</div>`;
}

// ---------- the New loop form ----------
const lpSec = (label, forId, body) => `<div class="lp-sec">${forId ? `<label class="lp-lab" for="${forId}">${label}</label>` : `<span class="lp-lab">${label}</span>`}<div class="lp-fields">${body}</div></div>`;
const lpErr = (f, k) => (f.tried && lpProblems(f)[k] ? `<span class="lp-err">${esc(lpProblems(f)[k])}</span>` : "");
const lpBad = (f, k) => (f.tried && lpProblems(f)[k] ? "bad" : "");

/** Where a drafted line came from ("seen run in this chat at 14:02"), after it. */
const lpFrom = (f, k) => (f.sources?.[k] ? `<span class="lp-src">${esc(f.sources[k])}</span>` : "");

/** A form filled from a chat's draft with setup steps: the form doesn't run them, so it says what to do first. */
const lpSetupNote = (f) => (f.setup?.length ? `<div class="lp-setup-note">Make its folder first: ${f.setup.map((r) => `<span class="lp-mono">${esc(r)}</span>`).join(", then ")}<span class="lp-hint">This form doesn't run its setup; Start loop on the chat's card does.</span></div>` : "");

/** A fresh form's first line: start from a template instead (the same ones the empty page shows). */
function lpTplLine() {
  if (lpTemplates === null) lpTemplateCards();
  if (!lpTemplates?.length) return "";
  return `<div class="lp-line lp-tpl-line"><span class="lp-hint">Or start from a template:</span>${lpTemplates.map((t, i) => `<button class="btn small" data-lp-tpl="${i}">${esc(t.template)}</button>`).join("")}</div>`;
}

function lpForm() {
  const f = lp, bad = f.tried ? Object.keys(lpProblems(f)).length : 0;
  const projects = projectsKnown().map(([p]) => p);
  if (f.project && !projects.includes(f.project)) projects.unshift(f.project);
  const sessions = state.sessions.filter((s) => s.project === f.project);
  const cwd = f.cwd || lpCwd(f.project);
  const seg = (field, opts) => `<div class="lp-seg">${opts.map(([v, label]) => `<button class="${f[field] === v ? "on" : ""}" data-lp-set="${field}:${v}" aria-pressed="${f[field] === v}">${label}</button>`).join("")}</div>`;
  const found = f.found.filter((c) => c.cmd !== f.check.trim());
  const usual = lpUsual(f.project), spend = Number(f.spend.replace(/^\$/, ""));
  const over = usual > 0 && spend > 4 * usual ? `<div class="lp-warn">That's over 4× what a loop usually spends here (about ${lpUsd(usual)}).</div>` : "";
  const what = f.id ? "its runs so far keep what they started with; the next Start uses this" : f.template ? `from the template ${esc(f.template)}` : Object.keys(f.sources || {}).length ? "drafted from the chat · each line says where it came from" : "from scratch";
  const mates = f.mates.map((m, i) => `<div class="lp-mate"><input class="lp-f" data-lp-mate="${i}:name" value="${esc(m.name)}" placeholder="name" aria-label="Crew ${i + 1} name" autocomplete="off" spellcheck="false"/><input class="lp-f" data-lp-mate="${i}:what" value="${esc(m.what)}" placeholder="what it does" aria-label="Teammate ${i + 1} work" autocomplete="off"/><input class="lp-f lp-mono" data-lp-mate="${i}:files" value="${esc(m.files)}" placeholder="the files it owns" aria-label="Teammate ${i + 1} files" autocomplete="off" spellcheck="false"/><button class="btn small" data-lp-mate-x="${i}" aria-label="Remove teammate ${i + 1}">×</button></div>`).join("");
  const popRun = lpPopRunOf(f);
  return `<div class="lp${f.pop ? " lp-pop-in" : ""}"${f.pop ? ' role="dialog" aria-modal="true" aria-label="Edit loop"' : ""}><div class="lp-form-wrap"><div class="lp-form">
    <div class="lp-form-top"><span class="lp-form-t">${f.pop || f.id ? "Edit loop" : "New loop"}</span><span class="lp-hint">${f.pop ? esc(lpPopWhat(f)) : what}</span><span class="grow"></span><button class="btn small" data-lp-close="1" aria-label="Close">×</button></div>
    ${f.id || f.template || Object.keys(f.sources || {}).length ? "" : lpTplLine()}
    ${lpSec("Name", "lp-name", `<input id="lp-name" class="lp-f lp-name" data-lp="name" value="${esc(f.name)}" placeholder="${esc(f.goal.trim() ? lpName({ goal: f.goal }) : "A few words: Chart-line corrections")}" autocomplete="off" spellcheck="false"/><input id="lp-summary" class="lp-f" data-lp="summary" value="${esc(f.summary)}" placeholder="What it's for, in one plain line" aria-label="What it's for" autocomplete="off"/>${f.plan.length ? `<div class="lp-hint">Its plan: ${f.plan.map((x, i) => `${i + 1}. ${esc(x)}`).join(" ")}</div>` : ""}`)}
    ${lpSec("The AI's instructions", "lp-goal", `<textarea id="lp-goal" class="lp-f lp-grow ${lpBad(f, "goal")}" data-lp="goal" rows="${lpRows(f.goal)}" placeholder="As long as it needs: what to change, what to leave alone" spellcheck="false">${esc(f.goal)}</textarea>${lpFrom(f, "goal")}${lpErr(f, "goal")}`)}
    ${lpSec("Done when", "lp-done", `<textarea id="lp-done" class="lp-f lp-grow ${lpBad(f, "done")}" data-lp="done" rows="${lpRows(f.done, 1)}" placeholder="In plain words: what you'd look at to say it's done" spellcheck="false">${esc(f.done)}</textarea>${lpErr(f, "done")}`)}
    ${lpSec("Where", "lp-project", `<div class="lp-line"><label class="lp-hint" for="lp-project">Project</label>
      <select id="lp-project" class="lp-f" data-lp="project">${projects.length ? projects.map((p) => `<option value="${esc(p)}" ${p === f.project ? "selected" : ""}>${esc(projLabel(p))}</option>`).join("") : `<option value="">No projects yet</option>`}</select>
      <label class="lp-hint" for="lp-session">Session</label>
      <select id="lp-session" class="lp-f" data-lp="session"><option value="">New hosted session</option>${sessions.map((s) => `<option value="${esc(s.session_id)}" ${s.session_id === f.session ? "selected" : ""}>${esc(nameOf(s.session_id, s.project))}</option>`).join("")}</select>
      </div><div class="lp-line"><label class="lp-hint" for="lp-cwd">Folder</label><input id="lp-cwd" class="lp-f lp-mono lp-cwd" data-lp="cwd" value="${esc(cwd)}" placeholder="Found when it starts (or choose it)" autocomplete="off" spellcheck="false"/><button class="btn small" data-lp-cwd-pick="1">Choose…</button></div>${lpSetupNote(f)}`)}
    ${lpSec("How it checks", "lp-check", `<div class="lp-hint">Optional: a command that proves it (exit 0 means done). Left empty, its lead proposes one when it starts and you choose.${found.length ? " Found in this project:" : ""}${found.map((c) => ` <button class="lp-pick" data-lp-pick="${esc(c.cmd)}">${esc(c.cmd)}</button><span class="lp-src">${esc(c.from)}</span>`).join("")}</div>
      <input id="lp-check" class="lp-f lp-mono ${lpBad(f, "check")}" data-lp="check" placeholder="e.g. npm test" value="${esc(f.check)}" autocomplete="off" spellcheck="false"/>${lpFrom(f, "check")}${lpErr(f, "check")}`)}
    ${lpSec("When something fails", "", `${seg("report", LP_REPORT)}<div class="lp-hint">${f.report === "tell" ? "It tests and changes nothing; what fails goes to the Desk lead of its project, with no reviewer and no commit." : "Its lead fixes it, round after round, until the check passes."}</div>`)}
    ${lpSec("Reviewer", "", `${seg("reviewer", [["", "The lead's model"], ["opus", "Opus"], ["sonnet", "Sonnet"], ["haiku", "Haiku"], ["off", "None"]])}<div class="lp-hint">A fresh agent reads the whole diff once the check passes; a blocking finding is one more round.</div>`)}
    ${lpSec("Crew", "", `${mates}<div class="lp-line"><button class="btn small" data-lp-mate-add="1">+ Add to crew</button><span class="lp-hint">${f.mates.length ? "Each owns its files; no two share one. The round's check waits for all of them." : "None: the lead does the work itself."}</span>${lpFrom(f, "mates")}</div>${lpErr(f, "mates")}`)}
    ${lpSec("What it may touch", "lp-scope", `<div class="lp-fence"><label class="lp-hint" for="lp-scope">Scope: the files it may change. A change outside it stops the run.</label><input id="lp-scope" class="lp-f lp-mono" data-lp="scope" placeholder="Anywhere in its folder (or paths: src/**, docs/*.md)" value="${esc(f.scope)}" autocomplete="off" spellcheck="false"/>${lpFrom(f, "scope")}</div>
      <div class="lp-fence"><span class="lp-hint">Decisions: what it asks you before it acts</span>${seg("decide", LP_DECIDE)}<div class="lp-hint">${esc(LP_DECIDE_HINT[f.decide] || LP_DECIDE_HINT.oneway)}</div></div>
      <div class="lp-fence"><label class="lp-hint" for="lp-signoff">Sign-off paths: even when it commits by itself, it waits for you if it changed one of these</label><input id="lp-signoff" class="lp-f lp-mono" data-lp="signoff" value="${esc(f.signoff)}" autocomplete="off" spellcheck="false"/></div>
      <div class="lp-fence"><span class="lp-hint">Its folder: it stops if it changes a file outside <span class="lp-mono">${esc(cwd || "its folder")}</span>. Always on.</span></div>`)}
    ${lpSec("When it gives up", "lp-rounds", `<div class="lp-line"><div class="lp-num"><label for="lp-rounds">Rounds</label><input id="lp-rounds" class="lp-f ${lpBad(f, "rounds")}" data-lp="rounds" value="${esc(f.rounds)}" autocomplete="off" inputmode="numeric"/></div>
      <div class="lp-num"><label for="lp-time">Minutes</label><input id="lp-time" class="lp-f ${lpBad(f, "time")}" data-lp="time" value="${esc(f.time)}" autocomplete="off" inputmode="numeric"/></div>
      <div class="lp-num"><label for="lp-spend">Spend ($)</label><input id="lp-spend" class="lp-f ${lpBad(f, "spend")}" data-lp="spend" value="${esc(f.spend)}" autocomplete="off" inputmode="decimal"/></div></div>
      ${lpErr(f, "rounds")}${lpErr(f, "time")}${lpErr(f, "spend")}${over}
      <div class="lp-hint">It also stops on no progress (the same tests failing twice), a test edited to pass, a file outside its scope or its folder, and files another loop or a team you drive is changing. A question to you pauses its clock.</div>`)}
    ${lpSec("Runs", "", `${seg("every", [["", "When I press Start"], ["once", "Once"], ["daily", "Daily"], ["weekly", "Weekly"], ["head", "On each new commit"]])}
      ${f.every && f.every !== "head" ? `<div class="lp-line">${f.every === "weekly" ? `<select class="lp-f" data-lp="day" aria-label="Day">${LP_DAYS.map((d, i) => `<option value="${i}" ${String(i) === f.day ? "selected" : ""}>${d}</option>`).join("")}</select>` : ""}<label class="lp-hint" for="lp-at">at</label><input id="lp-at" class="lp-f" type="time" data-lp="at" value="${esc(f.at)}"/></div>` : ""}
      ${f.every ? `<div class="lp-hint">Each run starts its own hosted session; a run still open holds the next back. A time missed while Cue was closed runs when it opens.</div>` : ""}${lpErr(f, "every")}`)}
    ${lpSec("Once it passes", "", `${seg("green", [["wait", "Wait for me"], ["commit", "Commit on my branch"]])}<div class="lp-hint">Commit on my branch still waits for you on a sign-off path (under What it may touch).</div>`)}
    <div class="lp-foot">${bad ? `<span class="lp-err">${bad} thing${bad === 1 ? "" : "s"} to fix before it can be saved.</span>` : popRun ? `<span class="lp-hint">Round ${popRun.round} keeps going as it started.</span>` : ""}<span class="grow"></span><button class="btn" data-lp-close="1">Cancel</button><button class="btn primary ${bad ? "held" : ""}" data-lp-save="1" ${bad ? 'aria-disabled="true"' : ""}>${f.pop || f.id ? "Save changes" : "Save loop"}</button></div>
  </div></div></div>`;
}

// ---------- starting and acting on runs ----------
/** Start: the loop runs in its session, or a new hosted one in its project's folder here; its view opens. */
async function lpStart(id, chosen = "") {
  const l = (loopsList || []).find((x) => x.id === id);
  if (!l) return;
  // Already running: its run opens; a second one never starts alongside it.
  const live = lpLiveRun(id);
  if (live) return lpGoto(live.id);
  try {
    const run = await invoke("loop_start", { id, cwd: chosen || (l.session_id ? "" : lpCwd(l.project)) });
    loopRuns = [run, ...(loopRuns || []).filter((r) => r.id !== run.id)];
    lpNoFolder = null;
    toast("Started the loop");
    loopsRead();
    // Its page: the crew page of its lead, or its record until the window knows that session.
    return lpGoto(run.id);
  } catch (e) {
    // No folder found for it on this Mac: its row asks for one (Choose folder…) instead of a toast.
    if (String(e).startsWith(LP_NO_FOLDER)) lpNoFolder = id;
    else if (String(e) === LP_RUNNING && lpLiveRun(id)) { toast("It's already running"); return lpGoto(lpLiveRun(id).id); }
    else toast(`Couldn't start it: ${e}`);
  }
  renderMain();
}

/** The Mac's folder picker; the folder chosen, or "" when cancelled. */
async function lpPickFolder(prompt) {
  try { return (await invoke("pick_folder", { prompt })) || ""; } catch (e) { toast(`Couldn't open the folder picker: ${e}`); return ""; }
}

/** Choose folder… on a loop whose folder Cue couldn't find: the folder picked is kept on the loop, and it starts there. */
async function lpChooseFolder(id) {
  const l = (loopsList || []).find((x) => x.id === id);
  const dir = await lpPickFolder(`Choose the folder for ${l?.project || "this loop"}`);
  if (dir) return lpStart(id, dir);
}

async function lpAct(id, act, chatAfter) {
  const text = act === "fixes" ? lpFix?.text || "" : act === "answer" ? (lpAnswer?.id === id ? lpAnswer.text : "") : act === "more" ? lpRaise : act === "commit" && lpBranch?.id === id ? lpBranch.name
    : act === "usecheck" ? (lpCheckEdit?.id === id ? lpCheckEdit.text : (loopRuns || []).find((r) => r.id === id)?.proposed || "") : "";
  if (act === "usecheck" && !text.trim()) return toast("Write the command first, or let the reviewer judge");
  if (act === "answer" && !text.trim()) return toast("Write your answer first");
  try {
    toast(await invoke("loop_act", { id, act, text }));
    if (act === "fixes") lpFix = null;
    if (act === "discard") lpDiscArm = null;
    if (act === "commit") lpBranch = null;
    if (act === "more") lpRaise = "";
    if (act === "usecheck" || act === "judge") lpCheckEdit = null;
    if (act === "answer" || act === "check") lpAnswer = null;
    // Take over: you drive its lead, in its chat.
    if (act === "takeover") return setActive(null, chatAfter || (loopRuns || []).find((r) => r.id === id)?.session_id);
  } catch (e) { toast(`Couldn't ${act === "fixes" ? "send the fixes" : act}: ${e}`); }
  renderMain();
}

/** Pause or resume a loop's schedule (it keeps its times). */
async function lpPauseSchedule(id) {
  const l = (loopsList || []).find((x) => x.id === id);
  if (!l?.schedule) return;
  try {
    await invoke("loop_save", { l: { ...l, schedule: { ...l.schedule, paused: !l.schedule.paused } } });
    toast(l.schedule.paused ? "Its schedule runs again" : "Schedule paused");
  } catch (e) { toast(`Couldn't change it: ${e}`); }
  loopsRead();
}

/** Now's Changed (#959): each file the run changed, in plain type, a click opening its diff over the page. */
function lpvChangedFiles(r) {
  const files = r.changes.files, more = files.length - 8;
  return `<div class="lpv-files">${files.slice(0, 8).map((f, n) => `<button class="lpv-file" data-lp-file="${esc(r.id)}" data-lp-n="${n}">${esc(f.path)}</button>`).join("")}${more > 0 ? `<div class="lpv-meta">and ${more} more</div>` : ""}</div>`;
}
/** Run id → { key, files (null while read), all }: what the run itself changed (lpRunOwn), read again as its round,
 *  state or step moves on. */
const lpOwn = new Map();
/** Runs whose Files tab shows every file, after "and N more files ›". */
const lpvFilesAll = new Set();
/** What run `r` itself changed since it began (#983): its folder's diff since then (loop_run_diff), without the files
 *  another session working in the same folder edited, as that session's log says, unless the run's own session edited
 *  them too. A loop does much of its work through its crew and shell commands, which its own log doesn't name, so
 *  what's left of the folder's diff is the loop's; in a folder of its own, all of it. Where git can't be read here (a
 *  run on another machine), the files Cue counted, without their lines. `all`: the folder's whole diff. */
async function lpOwnRead(r) {
  const root = (r.base?.root || r.cwd || "").replace(/\/$/, ""), sessions = [...(state.sessions || []), ...(state.live || [])];
  const inFolder = (q) => q.transcript_path && !q.machine && (q.cwd || "").replace(/\/$/, "") !== "" && (q.cwd === root || (q.cwd || "").startsWith(`${root}/`));
  const own = sessions.find((q) => q.session_id === r.session_id);
  const others = [...new Map(sessions.filter((q) => q.session_id !== r.session_id && inFolder(q)).map((q) => [q.session_id, q])).values()].slice(0, 12);
  const edits = (q) => invoke("diff_git", { op: "edited", folder: q.cwd || root, machine: null, against: null, path: null, transcript: q.transcript_path })
    .then((x) => (x.files || []).map((f) => f.path || ""), () => []);
  const [text, mine, theirs] = await Promise.all([invoke("loop_run_diff", { id: r.id }), own?.transcript_path ? edits(own) : [], Promise.all(others.map(edits))]);
  const all = text ? diffParse(text).files : (r.changes?.files || []).map((c) => ({ lines: [], isNew: false, ...c }));
  const hit = (paths, f) => paths.some((p) => p === `${root}/${f.path}` || p.endsWith(`/${f.path}`));
  const other = theirs.flat();
  return { files: all.filter((f) => hit(mine, f) || !hit(other, f)), all };
}
/** Run `r`'s own changes (lpOwnRead), read once per round, state and step, the page drawn again once read. */
function lpRunOwn(r) {
  const key = JSON.stringify([r.round, r.status, r.step || "", r.changes?.files?.length || 0]), had = lpOwn.get(r.id);
  if (had?.key === key) return had;
  const rec = { key, files: had?.files || null, all: had?.all || [] };
  lpOwn.set(r.id, rec);
  lpOwnRead(r).then((got) => Object.assign(rec, got), () => { rec.files = rec.files || []; })
    .then(() => { if (lpOwn.get(r.id) === rec && view === "loops") renderMain(); });
  return rec;
}
/** The loop's Files tab (#983): what the run itself changed since it began, biggest first as the Desk lists files,
 *  a click on one opening it over the page (lpShowFile), "and N more files ›" showing the rest here. */
function lpvFilesTab(r) {
  if (!r.base) return `<div class="dk-quiet">Its folder isn't a git repo with a commit, so Cue can't say what it changed.</div>`;
  const o = lpRunOwn(r);
  if (!o.files) return deskPsec("Changed since it began", `<div class="ib-dim">Reading git…</div>`, "dk-pfiles");
  if (!o.files.length) return `<div class="dk-quiet">It hasn't changed a file since it began.</div>`;
  const files = deskBySize(o.files), id = esc(r.id);
  return deskPsec(`Changed since it began · ${files.length}`, fileListHtml(files, { attrs: (n) => `data-lp-file="${id}" data-lp-path="${esc(files[n].path)}"`,
    more: `data-lp-files-all="${id}"`, max: lpvFilesAll.has(r.id) ? files.length : DESK_PFILES }), "dk-pfiles");
}
/** Run `id`'s changes since it began over the page (diff_overlay.js), `path` (else the first) picked: every Diff of
 *  a loop (its cards, its review, its round page), its Files tab and Now's Changed open here, read once per click.
 *  Its own files (lpOwnRead), biggest first, as its Files tab lists them; a file of Changed that another session made
 *  opens among the folder's whole diff. Never the session's Files tab, which counts from the session's latest turn,
 *  not from the run's start, so it read "No files changed" for a loop that had. */
async function lpShowFile(id, path = "") {
  const r = (loopRuns || []).find((x) => x.id === id);
  if (!r) return;
  if (!r.base) return toast("Its folder isn't a git repo with a commit, so Cue can't say what it changed");
  let got;
  try { got = await lpOwnRead(r); } catch (e) { return toast(`Couldn't read its changes: ${e}`); }
  const own = deskBySize(got.files), files = !path || own.some((f) => f.path === path) ? own : deskBySize(got.all);
  if (!files.length) return toast("It hasn't changed a file since it began");
  diffOverlay(lpRunName(r), "Changed since it began", files, Math.max(0, files.findIndex((f) => f.path === path)));
}

// ---------- on the Board (G17) and in a chat's ⋯ (G18) ----------
/** The run session `sid` leads, while it's running (or paused). */
const lpRunOf = (sid) => (loopRuns || []).find((r) => r.session_id === sid && lpLive(r));

/** On a session's card, under its name: the loop it leads, led by the loop icon (turning while the run is
 *  under way), opening the run in Loops; then its rounds as dots, and what it has spent. */
function lpChip(sid) {
  const r = lpRunOf(sid);
  if (!r) return "";
  const said = [lpRoundWords(r), lpSpent(r) ? lpUsd(lpSpent(r)) : ""].filter(Boolean).join(" · ");
  return `<div class="lp-chip-line"><button class="lp-chip" data-lp-goto="${esc(r.id)}">${lpIcon(13, LP_ACTIVE.includes(r.status))}<span class="lp-chip-t">${esc(lpRunName(r))}</span><span>›</span></button></div>
    <div class="lp-arow">${lpDots(r)}<span>${esc(said)}</span></div>`;
}

/** The loop icon before a run's name on a card, in place of the word "loop": small, inline, named for a screen reader. */
const lpMarkIc = (moving = false) => `<span class="lp-name-ic" role="img" aria-label="loop">${lpIcon(13, moving)}</span>`;

/** Runs that wait on you, as Waiting's cards: a stop (needs you) or a green one to review. Shown in the project
 *  being looked at only, as the rest of Waiting is. */
function lpWaitingRows() {
  const runs = (loopRuns || []).filter((r) => lpNeeds(r) && inProj(r.project));
  const html = runs.map((r) => {
    const stopped = r.status === "stopped";
    const pill = lpStatePill(r);
    const what = !stopped ? "All checks pass: ready to review." : r.stop === "decide" ? `It asks first: ${lpAsks(r)}.` : r.stop === "ask" ? `It asks you: ${lpQuestion(r)}` : r.why || "It stopped and waits for you.";
    const acts = stopped ? `<button class="btn small" data-lp-act="takeover" data-lp-id="${esc(r.id)}" data-lp-chat-after="${esc(r.session_id)}">Take over</button><button class="btn small primary" data-lp-goto="${esc(r.id)}">Open the run ›</button>`
      : `${lpDiffBtn(r).replace('class="btn"', 'class="btn small"')}<button class="btn small primary" data-lp-goto="${esc(r.id)}">Review ›</button>`;
    const said = [r.project ? projLabel(r.project) : "", lpRoundWords(r), lpSpent(r) ? lpUsd(lpSpent(r)) : ""].filter(Boolean).join(" · ");
    return `<div class="nrow lp-wait ${stopped ? "ask" : ""}" data-lp-wait="${esc(r.id)}"><div class="nrow-top"><span class="nrow-who">${pill}</span><span class="nrow-side"><span class="age">${ago(r.ended_ms || r.updated_ms)}</span></span></div>
      <div class="lp-wait-t">${lpMarkIc()}${esc(lpRunName(r))}</div><div class="lp-arow dim">${lpDots(r)}<span>${esc(said)}</span></div><div class="nrow-text">${esc(what)}</div><div class="lp-acts">${acts}</div></div>`;
  }).join("");
  return { html, count: runs.length };
}

/** The loop's record card in a chat (the Loops canvas, row F): the run this session leads, under way or waiting on
 *  you, drawn at the top of its chat. A run started from a draft in this chat stays in that draft's card instead (one
 *  card, never two). */
function lpChatCard(sid, { crew = false } = {}) {
  // On its crew page the head has the run's name, word and buttons already.
  if (crew) return "";
  const r = (loopRuns || []).find((x) => x.session_id === sid && (lpLive(x) || lpNeeds(x)));
  if (!r) return "";
  if (loopsList === null) loopsRead();
  if ([...lpDraftById.values()].some((d) => d.sid === sid && !d.hidden && d.run?.id === r.id)) return "";
  return lpRecRun(r, sid).replace('class="lp-rec run"', 'class="lp-rec run lp-rec-top"');
}
/** The Edit popup (lp.pop set) after every draw. It lives in its own host at the page's end, not in the chat: the
 *  chat pane isolates its layers (chat.css), so anything drawn in it stays under the board beside it. It covers the
 *  window, so nothing else opens under it; Escape, × or Cancel close it. */
function lpPopSync() {
  const html = lp?.pop ? lpPopup() : "";
  let host = document.getElementById("lp-pop-host");
  if (!host) { if (!html) return; host = document.createElement("div"); host.id = "lp-pop-host"; document.body.appendChild(host); }
  if (host._html === html) return;
  host._html = html;
  const t = document.createElement("div");
  t.innerHTML = html;
  // The same popup redrawn: patched in place (Cue's morph, chat/patch.js), so the cursor and what's typed stay.
  if (host.childNodes.length === 1 && t.childNodes.length === 1 && typeof morph === "function") morph(host.firstChild, t.firstChild);
  else host.replaceChildren(...t.childNodes);
}
/** Every draw syncs the popup after it: renderMain wrapped the first time the popup opens (Cue's app/render.js loads
 *  after this file, so it can't be wrapped as this file loads). */
let lpPopHooked = false;
function lpPopHook() {
  if (lpPopHooked) return;
  lpPopHooked = true;
  const own = renderMain;
  renderMain = (...a) => { const v = own(...a); lpPopSync(); return v; };
}

/** How it asks before a step it can't take back, in a few words. */
const LP_ASKS = { oneway: "asks before one-way steps", every: "asks every time", none: "never asks" };
/** Its "done when" only says its check passes ("`npm test` passes"): the row says that once, not twice. */
const lpSaysCheck = (done, check) => done.replace(/[`.]/g, "").trim().toLowerCase() === `${check} passes`.toLowerCase();
/** What a loop runs with, as the record card's grid: Instructions, Done when, Where, May touch, Gives up at, Once it
 *  passes (Runs when it repeats; First: a draft's setup steps). `v`: the values, from a run or a draft. */
function lpRecGrid(v) {
  const row = (k, html) => (html ? `<span class="lp-kv-k">${esc(k)}</span><span class="lp-kv-v">${html}</span>` : "");
  const scope = (Array.isArray(v.scope) ? v.scope : String(v.scope || "").split(",")).map((x) => String(x).trim()).filter(Boolean);
  const n = v.rounds;
  return `<div class="lp-kv">${[
    row("Instructions", `<span class="lp-rec-goal">${esc(v.goal || "Not said yet: Edit to say it.")}</span>`),
    row("Done when", v.check ? `<span class="lp-mono">${esc(v.check)}</span> passes${v.done && !lpSaysCheck(v.done, v.check) ? ` · ${esc(v.done)}` : ""}` : esc(v.done || "Not said yet: Edit to say it.")),
    row("Where", v.where),
    row("May touch", scope.length ? scope.map((x) => `<span class="lp-mono">${esc(x)}</span>`).join(", ") : "anywhere in its folder"),
    row("Gives up at", esc(`${n === 1 ? "1 round" : `${n} rounds`} · ${v.time} min · ${lpUsd(v.spend)} · ${LP_ASKS[v.decide] || LP_ASKS.oneway}`)),
    row("Once it passes", v.green === "commit" ? "commits on its branch" : "waits for you"),
    row("Runs", v.when ? esc(v.when) : ""),
    row("First", v.first || ""),
  ].join("")}</div>`;
}
/** A run's values for the grid: the run's own copy first, then its loop's. */
function lpRunVals(r, sid) {
  const l = lpLoopOf(r);
  return { goal: r.goal || l?.goal, check: r.check_cmd ?? l?.check_cmd, done: r.done_when || l?.done_when, scope: r.scope || l?.scope, rounds: r.max_rounds || l?.max_rounds || LP_ROUNDS,
    time: r.time_min || l?.time_min || LP_TIME, spend: r.spend_usd || l?.spend_usd || LP_SPEND, decide: l?.decide || r.decide, green: r.on_green || l?.on_green, when: l ? lpWhen(l) : "",
    where: `${r.session_id === sid ? "this chat" : "its own session"}${r.cwd ? ` · <span class="lp-mono">${esc(r.cwd)}</span>` : ""}` };
}
/** A small bar for the live line. */
const lpRecBar = (part) => `<span class="lp-rec-bar"><i style="width:${Math.round(Math.min(1, Math.max(0, part || 0)) * 100)}%"></i></span>`;
/** The live line: "Round 2 of 5 · last check 10 of 12 · 31/45 min [bar] · $3.20/$10 [bar]". */
function lpRecLive(r) {
  const rd = lpvLastRd(r), check = rd ? lpvCheckShort(rd).replace(/ pass$/, "") : "", mins = Math.round((r.clock_ms || 0) / 60000);
  const parts = [`Round <b>${r.round || 0}</b> of ${r.max_rounds}`];
  if (check) parts.push(`last check <b>${esc(check)}</b>`);
  if (r.time_min) parts.push(`<b>${mins}</b>/${r.time_min} min${lpRecBar(mins / r.time_min)}`);
  if (r.spend_usd) parts.push(`<b>${esc(lpUsd(lpSpent(r) || 0))}</b>/${esc(lpUsd(r.spend_usd))}${lpRecBar((lpSpent(r) || 0) / r.spend_usd)}`);
  return `<div class="lp-rec-live">${parts.map((x) => `<span>${x}</span>`).join('<span class="lp-rec-dot">·</span>')}</div>`;
}
/** The record card of run `r` in chat `sid` (a draft's card once started: `draftId`): its state, name, when it started,
 *  Open the run ›, Pause / Resume and Stop; the live line; then what it runs with, and Edit (from the next round). */
function lpRecRun(r, sid, draftId = "") {
  const took = r.status === "paused" && /took over/.test(r.why || "");
  const needs = lpNeeds(r), live = lpLive(r);
  // Named for the loop: the chat's own Stop (its turn) sits beside this card and does something else.
  const named = (b, label) => b.replace("<button ", `<button aria-label="${esc(label)}" `);
  const stop = named(lpBtn(r, "stop", "Stop", "small deny"), "Stop the loop");
  const acts = needs ? `<button class="btn small primary" data-lp-goto="${esc(r.id)}">${r.status === "green" ? "Review ›" : "Open the run ›"}</button>`
    : r.status === "paused" ? `${named(lpBtn(r, "resume", "Resume", "small primary"), "Resume the loop")}${stop}`
    : live ? `${r.status === "working" || r.status === "limited" ? named(lpBtn(r, "pause", "Pause", "small"), "Pause the loop") : ""}${stop}` : "";
  const why = took ? "You took over: what you type here goes to the loop's lead. Resume runs the check on what's there and carries on."
    : r.status === "stopped" || r.status === "reported" ? r.why || "Stopped." : r.status === "green" ? "All checks pass: ready to review." : r.status === "paused" ? r.why || "Paused." : r.step || "";
  const pill = took ? lpStatePill(r, "paused · you're driving") : lpStatePill(r);
  const quiet = needs ? "" : `<button class="lp-link lp-rec-open" data-lp-goto="${esc(r.id)}">Open the run ›</button>`;
  const edit = live && lpLoopOf(r) ? `<div class="lp-rec-edit"><button class="btn small" data-lp-pop="run|${esc(r.id)}|${esc(sid)}">Edit</button><span class="lp-hint">changes apply from the next round</span></div>` : "";
  return `<div class="lp-rec run" data-key="lp-rec-${esc(r.id)}" data-lp-rec="${esc(r.id)}"${draftId ? ` data-lp-draft-card="${draftId}"` : ""}>
    <div class="lp-rec-h">${pill}<b class="lp-rec-name">${lpMarkIc(LP_ACTIVE.includes(r.status))}${esc(lpRunName(r))}</b><span class="lp-hint">started ${lpClock(r.created_ms)}</span><span class="grow"></span>${quiet}${acts}</div>
    <div class="lp-rec-b">${lpRecLive(r)}${why ? `<div class="lp-rec-why">${esc(why)}</div>` : ""}<hr class="lp-rec-rule">${lpRecGrid(lpRunVals(r, sid))}${edit}</div></div>`;
}

/** Runs waiting on you as the header's "waiting" chip counts them and steps through them (board_motion.js). */
const lpWaitingChips = () => (loopRuns || []).filter((r) => lpNeeds(r) && inProj(r.project)).sort((a, b) => (a.ended_ms || a.updated_ms) - (b.ended_ms || b.updated_ms))
  .map((r) => ({ id: `loop:${r.id}`, loop: r.id, sid: r.session_id, project: r.project, since: r.ended_ms || r.updated_ms }));

/** ⋯ → Make this a loop… (a hosted Claude chat on this Mac), or Make this team a loop… on a lead with a team. */
function lpMenuItem(sid, s) {
  if (!s || s.harness !== "claude" || !s.hosted || s.machine || lpRunOf(sid)) return "";
  const team = (s.team || []).length > 0;
  return `<button data-lp-draft="${esc(sid)}">${team ? "Make this crew a loop…" : "Make this a loop…"}<span>${team ? "Its crew become the loop's steps, each with its files; Cue drives the rounds" : "Drafts a loop from this chat: the goal, a check it ran, the files it changed"}</span></button>`;
}

/** A run opened, from anywhere (the chat's loop card, the Board's chip, a Waiting card, the waiting chip, Start): the
 *  Loops view with its loop picked and that run on its page (#300: a loop never takes the whole window). A run of a
 *  loop that's no longer saved is picked as its own row. */
function lpGoto(id) {
  const r = (loopRuns || []).find((x) => x.id === id);
  if (!r) return;
  // The saved loops not read yet (Loops not visited: a notification, #317): picked once they are, by its loop's key, or
  // the pick would go by the run's own key and drop when the list comes.
  if (loopsList === null) { loopsRead(); lpGotoAfterRead = id; view = "loops"; addOn.closeCrewPage?.(); return renderMain(); }
  const e = lpEntries().find((x) => x.runs.some((y) => y.id === id));
  addOn.closeCrewPage?.();
  lp = null; view = "loops";
  lpPick(e?.key || r.id);
  if (e && e.r?.id !== id) { lpRunPick = id; lpTab = "rounds"; }
  renderMain();
}

/** The draft from a chat (or a lead's team) opens New loop; nothing starts until you press Start. */
async function lpDraft(sid) {
  try {
    const d = await invoke("loop_draft", { sessionId: sid });
    if (typeof moreFor !== "undefined") moreFor = null;
    lpOpen(d);
  } catch (e) { toast(`Couldn't draft it: ${e}`); }
}

// ---------- a loop a session drafted in its reply ----------
// A hosted session asked for a loop writes one ```cue-loop block (a JSON object) in its reply. The block is taken out
// of the text as drawn and a card is drawn after the reply: every field, the setup steps Cue runs before it starts,
// and Start loop / Edit / Not now (src-tauri/src/hub/loops: loop_draft_steps, loop_start_draft).

/** Each draft seen in a reply, by session and draft: { id, sid, draft, steps (null: not asked yet; "asking"; or the
 *  Mac's answer), starting, checking (Check again), error (what stopped Start), ready (Check again's answer), run (once
 *  started), hidden (Not now), at (when the newest message carrying it was written) }.
 *  SHORTCUT: kept in memory only, so a reload forgets which drafts were started (lpDraftAdopt finds the run again).
 *  Not now is kept across launches (lpDraftAway). */
const lpDrafts = new Map(), lpDraftById = new Map();
let lpDraftN = 0;

/** Loops put away with Not now (#978), kept across launches: by chat and loop name ("sid\nname"), when. A draft of
 *  that loop in that chat written by then stays away: the one dismissed, the same one sent again, an older one; a
 *  draft written after it (the lead or session offering it anew) shows. */
const LP_AWAY_KEY = "cue.loops.draftsAway";
const lpAway = (() => { try { const o = JSON.parse(localStorage.getItem(LP_AWAY_KEY)); return o && typeof o === "object" ? o : {}; } catch { return {}; } })();
const lpAwayKey = (sid, draft) => `${sid}\n${draft.name || draft.goal || JSON.stringify(draft)}`;
/** Whether draft `d`, in a message written at `at` (ms; 0 when not known), was put away. */
const lpDraftAway = (d, at) => { const t = lpAway[lpAwayKey(d.sid, d.draft)]; return !!t && t >= (at || 0); };
/** Puts draft `d`'s loop away in its chat, and keeps that (the newest 300). */
function lpDraftPutAway(d) {
  d.hidden = true;
  lpAway[lpAwayKey(d.sid, d.draft)] = Math.max(now(), d.at || 0);
  const keep = Object.entries(lpAway).sort((a, b) => b[1] - a[1]).slice(0, 300);
  for (const k of Object.keys(lpAway)) delete lpAway[k];
  Object.assign(lpAway, Object.fromEntries(keep));
  try { localStorage.setItem(LP_AWAY_KEY, JSON.stringify(lpAway)); } catch {}
}

/** The last ```cue-loop block of `text` that stands on its own (not inside another fenced block, where it's an
 *  example): { draft, start, end } (where the block sits in the text), or null when there's none, it isn't closed,
 *  or it isn't a JSON object. The fences are walked as Markdown has them: a fence opens with three or more ` or ~
 *  (up to 3 spaces in) and closes with a line of at least as many of the same, nothing after them; inside a block
 *  every other line, a ```cue-loop too, is only text. */
function lpDraftBlock(text) {
  let at = 0, open = null, last = null;
  for (const line of text.split("\n")) {
    const end = at + line.length;
    const f = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line);
    if (!open) {
      // A ` fence's info string can't hold a backtick (that line is text, not a fence).
      if (f && !(f[1][0] === "`" && f[2].includes("`"))) open = { mark: f[1], info: f[2].trim().split(/\s+/)[0], start: at, body: end + 1 };
    } else if (f && f[1][0] === open.mark[0] && f[1].length >= open.mark.length && !f[2].trim()) {
      if (open.info === "cue-loop") last = { start: open.start, end, body: text.slice(open.body, at - 1) };
      open = null;
    }
    at = end + 1;
  }
  if (!last) return null;
  try {
    const draft = JSON.parse(last.body);
    if (!draft || typeof draft !== "object" || Array.isArray(draft)) return null;
    return { draft, start: last.start, end: last.end };
  } catch { return null; }
}

/** A reply's text with its cue-loop block taken out (as it's drawn, read aloud or sent on), and the draft in it, if
 *  any. Reads the text only: nothing is kept or asked. */
function lpDraftStrip(text) {
  const t = String(text || ""), b = lpDraftBlock(t);
  if (!b) return { text, draft: null };
  return { text: `${t.slice(0, b.start).replace(/\s+$/, "")}\n\n${t.slice(b.end).replace(/^\s+/, "")}`.trim(), draft: b.draft };
}

/** A reply as drawn: the cue-loop block out of its text, and the draft's card after it (what only reads the text
 *  calls addOn.plain instead: no card, nothing kept). `at`: when the reply was written (ms), for Not now (lpDraftAway). */
function lpReply(sid, text, at = 0) {
  const { text: rest, draft } = lpDraftStrip(text);
  if (!draft) return { text, after: "" };
  const key = `${sid}\n${JSON.stringify(draft)}`;
  let d = lpDrafts.get(key);
  if (!d) {
    d = { id: `d${++lpDraftN}`, sid, draft, steps: null, starting: false, checking: false, error: "", ready: "", run: null, hidden: false, seen_ms: now(), at: 0 };
    lpDrafts.set(key, d);
    lpDraftById.set(d.id, d);
  }
  d.at = Math.max(d.at, at || 0);
  return { text: rest, after: lpDraftAway(d, at) ? "" : lpDraftCard(d) };
}

/** The draft's setup steps as the Mac counts them (asked once per draft); the draft's own until it answers. */
function lpDraftSteps(d) {
  const own = (Array.isArray(d.draft.setup) ? d.draft.setup : []).map((s) => ({ run: s?.run || "", in: s?.in || "", why: s?.why || "", one_way: null }));
  if (!own.length) return own;
  if (d.steps === null) {
    d.steps = "asking";
    invoke("loop_draft_steps", { draft: d.draft })
      .then((s) => { d.steps = Array.isArray(s) ? s : own; })
      .catch(() => { d.steps = own; })
      .finally(() => renderMain());
  }
  return Array.isArray(d.steps) ? d.steps : own;
}

/** The draft's decisions setting as the form has it. */
const lpDraftDecide = (v) => ({ "one-way": "oneway", oneway: "oneway", every: "every", none: "none" })[v] || "oneway";
const lpNum = (v, dflt) => (Number(v) > 0 ? Number(v) : dflt);

/** A draft's schedule as a loop keeps it ({ every, at_min, day }), when it asks to repeat (the crew page's When);
 *  null: it runs once. */
function lpDraftSchedule(x) {
  const every = x.schedule?.every;
  if (!["once", "daily", "weekly", "head"].includes(every)) return null;
  const at = x.schedule.at || "02:00";
  return { every, at_min: lpMins(at), day: Number(x.schedule.day ?? 1), at_ms: every === "once" ? lpOnceAt(at) : 0, paused: false };
}

/** The limits as one sentence: "At most 5 rounds, 90 min, $15. Asks before anything goes live.", after when it runs
 *  for a draft that repeats ("Runs every day 02:00."). */
function lpLimits(x) {
  const n = lpNum(x.rounds, LP_ROUNDS), sch = lpDraftSchedule(x);
  return `${sch ? `Runs ${lpWhen({ schedule: sch })}. ` : ""}At most ${n === 1 ? "1 round" : `${n} rounds`}, ${lpNum(x.time_min, LP_TIME)} min of work, ${lpUsd(lpNum(x.spend_usd, LP_SPEND))}.${lpDraftDecide(x.decisions) === "none" ? "" : " Asks before anything goes live."}`;
}

/** Where a draft works, in plain words: a copy (a new worktree its setup makes), live code untouched; or its folder. */
function lpDraftWhere(x) {
  const proj = x.project ? projLabel(x.project) : "the project";
  const wt = (Array.isArray(x.setup) ? x.setup : []).some((st) => /\bgit\s+worktree\s+add\b/.test(st?.run || ""));
  const base = String(x.folder || "").replace(/\/+$/, "").split("/").pop();
  if (wt) return `<span>In a copy of ${esc(proj)} (a new worktree${base ? `, <b>${esc(base)}</b>` : ""}). Your live code isn't touched until you commit it.</span>`;
  return x.folder ? `<span>In ${esc(proj)}'s folder, <span class="lp-mono">${esc(x.folder)}</span>.</span>` : `In ${esc(proj)}'s folder on this Mac.`;
}

/** A run this draft started, found again once the window forgot it (a reload): its chat's run with the same goal,
 *  under way or waiting on you, or started since the draft was first shown. An old ended run with that goal isn't
 *  this draft's: the draft keeps Start loop. */
const lpDraftAdopt = (d) => (loopRuns || []).find((r) => (r.from === d.sid || r.session_id === d.sid) && r.goal && r.goal === d.draft.goal
  && (lpLive(r) || lpNeeds(r) || (r.created_ms || 0) >= d.seen_ms)) || null;

/** The loop card after a reply (row F): one record card. Before Start: the drafted values, Start loop, Edit (the form
 *  as a popup) and Not now. Once started, the same card follows its run (lpRecRun). */
function lpDraftCard(d) {
  if (!d.run && !d.starting) d.run = lpDraftAdopt(d);
  if (d.run) return lpRecRun((loopRuns || []).find((x) => x.id === d.run.id) || d.run, d.sid, d.id);
  const x = d.draft;
  const steps = lpDraftSteps(d);
  const asking = d.steps === "asking";
  const oneWay = steps.some((s) => s.one_way?.length);
  // Start runs its setup and its check once first; stopped, Start stays off until Check again finds it ready.
  const why = d.error.replace(/^Not ready: /, "");
  const err = d.error ? `<div class="lp-derr"><span class="lp-err">Not ready.</span>${why.includes("\n") ? `<pre class="lp-out">${esc(why)}</pre>` : `<span class="lp-hint">${esc(why)}</span>`}</div>` : "";
  const ready = d.ready ? `<div class="lp-dready"><b>Ready:</b> <span class="lp-hint">${esc(d.ready)}</span></div>` : "";
  const step = (s, i) => `<div class="lp-dstep"><div class="lp-dstep-why">${s.one_way?.length ? `<span class="lp-kind ow">one-way</span>` : ""}<span>${esc(s.why || "A setup step")}</span>${s.one_way?.length ? `<span class="lp-hint">${esc(s.one_way.join("; "))}</span>` : Array.isArray(s.one_way) ? `<span class="lp-hint">can be undone</span>` : ""}<span class="lp-hint">· ${lpShowLink(`${d.id}:step${i}`)}</span></div>${lpShowBody(`${d.id}:step${i}`, `<div class="lp-code">${esc(s.run)}</div>`)}</div>`;
  const sch = lpDraftSchedule(x);
  const v = { goal: x.goal, check: x.check, done: x.done_when, scope: x.scope, rounds: lpNum(x.rounds, LP_ROUNDS), time: lpNum(x.time_min, LP_TIME), spend: lpNum(x.spend_usd, LP_SPEND),
    decide: lpDraftDecide(x.decisions), green: x.on_green, when: sch ? lpWhen({ schedule: sch }) : "", where: lpDraftWhere(x), first: steps.map(step).join("") };
  return `<div class="lp-rec draft" data-key="lp-rec-${d.id}" data-lp-draft-card="${d.id}">
    <div class="lp-rec-h"><span class="lp-rec-tag">draft</span><b class="lp-rec-name">${lpMarkIc()}${esc(lpName(x))}</b><span class="lp-hint">not started</span></div>
    <div class="lp-rec-b">${x.summary ? `<div class="lp-dsum">${esc(x.summary)}</div>` : ""}${lpRecGrid(v)}
    <div class="lp-acts lp-dacts">${lpDraftGo(d, asking, oneWay)}<button class="btn small" data-lp-dedit="${d.id}">Edit</button><span class="grow"></span><button class="btn small lp-rec-quiet" data-lp-dhide="${d.id}">Not now</button></div>${err}${ready}</div>
  </div>`;
}

/** The card's Start, and Check again in front of it while Start is stopped (an error, no ready answer since). */
function lpDraftGo(d, asking, oneWay) {
  const busy = d.starting || d.checking;
  const stopped = !!d.error && !d.ready;
  const held = busy || asking || stopped;
  const start = `<button class="btn small ${stopped ? "" : "primary"} ${held ? "held" : ""}" data-lp-dstart="${d.id}" ${held ? 'aria-disabled="true"' : ""}>${d.starting ? "Checking…" : oneWay ? "Approve and start" : "Start loop"}</button>`;
  if (!stopped && !d.checking) return start;
  return `<button class="btn small primary ${d.checking ? "held" : ""}" data-lp-dcheck="${d.id}" ${d.checking ? 'aria-disabled="true"' : ""}>${d.checking ? "Checking…" : "Check again"}</button>${start}`;
}

/** Check again: Cue runs the setup and the check once, starting nothing; ready, Start goes on (without running them
 *  again), else it says what's still wrong. */
async function lpDraftCheck(d) {
  if (d.checking || d.starting || d.run) return;
  const approve = lpDraftSteps(d).some((s) => s.one_way?.length);
  d.checking = true;
  renderMain();
  try {
    d.ready = String(await invoke("loop_ready_draft", { sessionId: d.sid, draft: d.draft, approve }));
    d.error = "";
  } catch (e) { d.error = String(e).trim() || "it didn't say why"; d.ready = ""; }
  d.checking = false;
  renderMain();
}

/** Start loop: Cue runs the setup steps and the check once, then saves the loop and starts it; a check that can't run
 *  stops it there. One-way steps go only with your approval. */
async function lpDraftStart(d) {
  if (d.starting || d.checking || d.run || d.steps === "asking" || (d.error && !d.ready)) return;
  const approve = lpDraftSteps(d).some((s) => s.one_way?.length);
  d.starting = true; d.error = "";
  renderMain();
  try {
    // Tauri takes a command's arguments camelCased: Rust's session_id is sessionId here, as in Cue's own calls.
    const run = await invoke("loop_start_draft", { sessionId: d.sid, draft: d.draft, approve });
    d.run = run;
    if (run?.id) loopRuns = [run, ...(loopRuns || []).filter((r) => r.id !== run.id)];
    loopsRead();
  } catch (e) { d.error = String(e).trim() || "it didn't say why"; d.ready = ""; }
  d.starting = false;
  renderMain();
}

/** A draft as the form takes a loop. */
const lpDraftLoop = (x) => ({ name: x.name || "", summary: x.summary || "", plan: Array.isArray(x.plan) ? x.plan : [], project: x.project || "", goal: x.goal || "", done_when: x.done_when || "", check_cmd: x.check || "", max_rounds: lpNum(x.rounds, LP_ROUNDS), time_min: lpNum(x.time_min, LP_TIME), spend_usd: lpNum(x.spend_usd, LP_SPEND), cwd: x.folder || "", decide: lpDraftDecide(x.decisions), report: x.report === true, sources: { goal: "drafted in the chat" }, schedule: lpDraftSchedule(x),
  scope: Array.isArray(x.scope) ? x.scope : String(x.scope || "").split(",").map((v) => v.trim()).filter(Boolean), on_green: x.on_green === "commit" ? "commit" : "wait",
  setup: (Array.isArray(x.setup) ? x.setup : []).map((st) => st?.run).filter(Boolean) });

/** Edit on a draft: the form as a popup over the chat, filled from the draft; Save changes keeps them in the draft
 *  (nothing is saved or started until Start loop). Its setup steps aren't run from the form: it says so under Where. */
function lpDraftEdit(d) {
  lpPopShow(lpFields(lpDraftLoop(d.draft), state.sessions.find((s) => s.session_id === d.sid)?.project || ""), { sid: d.sid, kind: "draft", draftId: d.id });
}
/** Edit on a running loop's card: its loop in the popup; Save changes (loop_save_live) applies from the next round. */
function lpPopRun(id, sid) {
  const r = (loopRuns || []).find((x) => x.id === id), l = r && lpLoopOf(r);
  if (!l) { loopsRead(); return toast("Couldn't find the loop it runs yet: try again in a moment"); }
  const f = lpFields(l, l.project);
  f.cwdTyped = !!l.cwd;
  lpPopShow(f, { sid, kind: "run", runId: id });
}
/** The popup opens with form `f`. A New loop or Edit form open on the Loops tab is kept and comes back when the
 *  popup closes (lpPopClose), and so does the cursor, on the button that opened it. The popup never picks a check
 *  itself: a loop with none (its reviewer judges it) keeps none unless you pick one of those found. */
function lpPopShow(f, pop) {
  lpPopHook();
  // Its Edit button (WebKit doesn't focus a clicked button, so it's found by what it opens, not by the cursor).
  const back = pop.kind === "run" ? `[data-lp-pop="run|${CSS.escape(pop.runId)}|${CSS.escape(pop.sid)}"]` : `[data-lp-dedit="${CSS.escape(pop.draftId)}"]`;
  f.pop = { ...pop, keep: lp?.pop ? lp.pop.keep : lp, back };
  f.pickedCheck = true;
  lp = f;
  lpDelArm = null;
  lpFind();
  renderMain();
  document.getElementById("lp-goal")?.focus({ preventScroll: true });
}
/** The popup closes: the form it covered back (or none), the cursor back on the button that opened it. */
function lpPopClose(f = lp) {
  if (!f?.pop) return;
  if (lp === f) lp = f.pop.keep || null;
  renderMain();
  const back = f.pop.back && document.querySelector(f.pop.back);
  back?.focus({ preventScroll: true });
}
/** The popup over the chat: the form, dimmed behind. */
const lpPopup = () => `<div class="lp-pop" data-key="lp-pop">${lpForm()}</div>`;
/** The popup's run (kind run), as it is now. */
const lpPopRunOf = (f) => (f.pop?.kind === "run" ? (loopRuns || []).find((x) => x.id === f.pop.runId) || null : null);
/** The popup's line under its title. */
function lpPopWhat(f) {
  if (f.pop.kind === "draft") return "drafted in this chat · used when you start it";
  const r = lpPopRunOf(f);
  return r ? `${r.status === "paused" ? "paused" : "running"} · round ${r.round} of ${r.max_rounds} · changes apply from round ${r.round + 1}` : "changes apply from the next round";
}
/** Save changes on a draft's popup: the form's values back into the draft (its card shows them; Start loop uses them). */
function lpDraftSaveForm(f) {
  const d = lpDraftById.get(f.pop.draftId);
  if (!d) return;
  const x = d.draft;
  d.draft = { ...x, name: f.name.trim(), summary: f.summary.trim(), goal: f.goal.trim(), done_when: f.done.trim(), check: f.check.trim(), rounds: Number(f.rounds), time_min: Number(f.time),
    spend_usd: Number(f.spend.replace(/^\$/, "")), decisions: { oneway: "one-way", every: "every", none: "none" }[f.decide] || "one-way", folder: f.cwd || x.folder || "", project: f.project, report: f.report === "tell",
    scope: lpList(f.scope), on_green: f.green, schedule: ["once", "daily", "weekly", "head"].includes(f.every) ? { every: f.every, at: f.at, day: Number(f.day) } : null };
  // Changed, it's a new draft to Start: Start runs its setup and check again, so what stopped it before is cleared.
  d.error = ""; d.ready = "";
}

// ---------- a lead's crew page (Cue's own page for a crew: core/addon.js addOn.crewPage*) ----------
// A crew task is a loop that runs once: its page gets a When switch (Once, the task as it is; Every day or On each PR
// asks its lead to make it a loop on that schedule, through the chat's card, Start this loop?). A loop's lead gets its
// run on the same page: the loop's name, pill, schedule and Pause / Stop on top, its band under it (below), its gates
// in Needs you and its decisions in the lead's stream, Undo this being the run's Change.

/** The run lead `sid` leads (or led): its newest (loopRuns is newest first), or null; for a run's record's key
 *  (`run:<its id>`, lpRecordKey), that run. */
const lpCrewRun = (sid) => (String(sid || "").startsWith("run:") ? (loopRuns || []).find((r) => r.id === sid.slice(4)) : (loopRuns || []).find((r) => r.session_id === sid)) || null;
/** The When switch's choices: Once, and the two schedules a crew task can ask its lead for. */
const LP_CREW_WHEN = [["once", "Once"], ["daily", "Every day 02:00"], ["pr", "On each PR"]];
/** What On each PR really is, said wherever it's offered: Cue has no PR trigger, its nearest is HEAD moving. */
const LP_CREW_PR = "runs each time the folder's HEAD moves (Cue has no PR trigger)";
/** The schedule asked of a lead from its page ("daily" | "pr"), by lead, until a loop of its own shows. */
const lpCrewAsked = new Map();
/** What the lead is told for a schedule: make this task a loop on it, as a cue-loop block (its card has Start). */
const lpCrewAsk = (when) => `Make this crew's task a loop that ${when === "daily" ? "runs every day at 02:00" : "runs on each PR"}, with the same goal and the same "done well when" (each part reviewed, nothing blocking). Write it as a cue-loop block with ${when === "daily" ? `"schedule": {"every": "daily", "at": "02:00"}` : `"schedule": {"every": "head"} (Cue's nearest trigger to a PR: each time the folder's HEAD moves)`}, so I can start it from its card.`;
/** A lead a loop can be drafted for: a Cue-hosted Claude session on this Mac (as ⋯ → Make this a loop…). */
const lpCrewCan = (s) => !!s && s.harness === "claude" && s.hosted && !s.machine;

/** The When row: the switch, and in a dim line what it does. On a loop's lead, its loop's schedule, the rest held
 *  (Edit the loop changes it); on a crew, Once with the two schedules to ask for. */
function lpCrewWhen(sid, r) {
  const loop = r && lpLoopOf(r), every = loop?.schedule?.every || "";
  const asked = !r && lpCrewAskedOf(sid), can = !r && lpCrewCan(sessionOf(sid));
  const on = r ? (every === "head" ? "pr" : every && every !== "once" ? "daily" : "once") : "once";
  const label = (v, l) => (v === "daily" && r && every && every !== "head" && every !== "once" ? lpWhen(loop).replace(/ · paused$/, "").replace(/^every/, "Every") : l);
  const btn = ([v, l]) => {
    const held = r ? v !== on : v !== "once" && !can;
    return `<button class="${v === on ? "on" : ""}${asked === v ? " asked" : ""}" data-lp-crew-when="${esc(`${sid}|${v}`)}" aria-pressed="${v === on}"${held ? ' aria-disabled="true"' : ""}>${esc(label(v, l))}</button>`;
  };
  // A loop's run: its check and how this run started (its next run is said once, in its block's Runs).
  const how = r && `this run started ${r.scheduled ? "on schedule" : "by you"}, ${lpPast(r.created_ms)}`;
  const said = r ? (r.check_cmd ? `Check <code>${esc(r.check_cmd)}</code> · ${esc(how)}` : `No check command: the reviewer judges each round · ${esc(how)}`)
    : esc(asked ? `Asked the lead for a loop ${asked === "daily" ? "every day at 02:00" : `on each PR, which ${LP_CREW_PR}`}: its "Start this loop?" card shows in the chat; nothing starts before you press Start.`
      : can ? `Once is this crew task. Every day or On each PR asks the lead to make it a loop on that schedule, as a "Start this loop?" card in its chat. On each PR ${LP_CREW_PR}.`
      : "Loops run in a Cue-hosted Claude session on this Mac: this lead isn't one.");
  return `<div class="lp-cp-row lp-when"><span class="lp-lab">When</span><div class="lp-seg">${LP_CREW_WHEN.map(btn).join("")}</div><span class="lp-hint lp-cp-said">${said}</span></div>`;
}

/** Every day or On each PR on a crew's page: the lead is asked through the chat's own send (its message in the chat,
 *  queued while it works), from a box of its own so what you're typing stays. */
function lpCrewWhenPick(sid, when) {
  if (when === "once" || lpCrewRun(sid) || !lpCrewCan(sessionOf(sid)) || lpCrewAskedOf(sid) === when) return;
  if (state.restarting?.[sid]) return sendTo(sid);
  lpCrewDrop(sid);
  if (sessionOf(sid)?.state === "deciding") {
    // It still waits on asks you just answered here: Cue's next state says so, and the ask goes then
    // (lpCrewSendHeld); one you haven't answered, the box says to answer first.
    const open = (state.items || []).filter((i) => i.session_id === sid && i.kind !== "waiting");
    if (!open.length || !open.every((i) => answering.has(i.id))) return sendTo(sid);
    lpCrewHeld.set(sid, { when, asks: open.map((i) => [i.id, answering.get(i.id)]), prev: lpCrewAsked.get(sid) || null });
    lpCrewAsked.set(sid, when);
    return renderMain();
  }
  lpCrewWhenSend(sid, when);
}
/** A schedule picked while the lead's asks you'd just answered were still open, by lead: { when, asks: each of those
 *  asks with when you answered it, prev: what was asked of it before }. It goes once Cue says the lead no longer waits
 *  on you (lpCrewSendHeld). */
const lpCrewHeld = new Map();
/** Whether lead `sid`'s held pick still stands: you're on its page (open and shown); each ask it waited on is gone from Cue's state
 *  (the answer landed) or still carries the very answer it was picked after (one that failed or was undone has none;
 *  one answered again has another); and the lead has asked nothing new since. */
function lpCrewHoldOk(sid) {
  const h = lpCrewHeld.get(sid);
  if (!h || crewPageSid !== sid || view !== crewPageFrom || !sessionOf(sid)) return false;
  const open = (state.items || []).filter((i) => i.session_id === sid && i.kind !== "waiting");
  const waited = new Set(h.asks.map(([id]) => id));
  return open.every((i) => waited.has(i.id)) && h.asks.every(([id, at]) => !open.some((i) => i.id === id) || answering.get(id) === at);
}
/** The schedule asked of lead `sid` as its page says it. A held pick seen not to stand is dropped there and then: once
 *  its ask has left Cue's state, which answer landed can't be told any more. (Its page draws on every answer given,
 *  failed or undone; with the page not shown, the next state drops it.) */
const lpCrewAskedOf = (sid) => { lpCrewDrop(sid); return lpCrewAsked.get(sid) || null; };
/** A held pick that no longer stands (`all`: every one, the page having changed) is dropped, never sent, and the page
 *  says what was asked before it again. */
function lpCrewDrop(sid, all = false) {
  const h = lpCrewHeld.get(sid);
  if (!h || (!all && lpCrewHoldOk(sid))) return;
  lpCrewHeld.delete(sid);
  if (h.prev) lpCrewAsked.set(sid, h.prev); else lpCrewAsked.delete(sid);
}
/** Ask lead `sid` for a loop on `when`, from a box of its own (what you're typing stays). */
function lpCrewWhenSend(sid, when) {
  const key = `lp-when:${sid}`;
  draft(key).text = lpCrewAsk(when);
  lpCrewAsked.set(sid, when);
  sendTo(sid, false, key);
  renderMain();
}
/** After a new state: a held pick that no longer stands is dropped (you left its page, or its answer failed); one that
 *  stands goes once its lead no longer waits on you. */
function lpCrewSendHeld() {
  for (const [sid, h] of lpCrewHeld) {
    lpCrewDrop(sid);
    if (!lpCrewHeld.has(sid) || sessionOf(sid).state === "deciding") continue;
    lpCrewHeld.delete(sid);
    lpCrewWhenSend(sid, h.when);
  }
}

/** A loop's run in the crew page's goal row's place (addOn.crewPageGoal): its Goal (its four rules on one line, Rules ›
 *  opening The loop page at them) and its When (its schedule lit, its check and how this run started); null on a
 *  crew, which keeps the page's own. */
function lpCrewGoal(sid) {
  const r = lpCrewRun(sid);
  if (!r) return null;
  if (loopsList === null) loopsRead();
  return lpGoalRow(lpLoopOf(r), r) + lpCrewWhen(sid, r);
}
/** Under the crew page's goal row: a loop's Goal and When when the page has no goal slot, and on a run's record
 *  (which has no goal row of the page's own: core/addon.js addOn.crewPageRecord). A plain crew has no When: making its task
 *  a loop is ⋯ → Make this a loop…, not a switch on its page. */
function lpCrewRows(sid) {
  return lpCrewRun(sid) ? (LP_GOAL && sessionOf(sid) ? "" : lpCrewGoal(sid)) : "";
}
/** Goal, one line: the job in bold, then Done well when, Alone, Asks first, cut with …; Rules › opens them whole. */
function lpGoalRow(l, r) {
  const short = { done_when: "Done well when", alone: "Alone", asks: "Asks first" };
  const one = (t) => crewCode(String(t || "").replace(/\s+/g, " ").trim());
  const words = lpRulesOf(l, r).filter(([, , t]) => t).map(([k, , t]) => (k === "goal" ? `<b>${one(t.replace(/\.?$/, "."))}</b>` : `<i>${short[k]}</i> ${one(t)}`)).join(" ");
  return `<div class="lp-cp-row lp-goal"><span class="lp-lab">Goal</span><span class="lp-gt">${words}</span><button class="mt-lk" data-lp-page="rules">Rules ›</button></div>`;
}

/** A run's one word for the head's pill, as v5 says them: [look, word]. Its state's colour and word (lpState), a stop
 *  that waits on your answer "needs you", any other stop "stopped", held up in any way "paused". No counts, no
 *  schedule, nothing that ticks. */
function lpWord(r) {
  const [look, word] = lpState(r);
  if (r.status === "stopped") return ["bad", lpWaitsOnYou(r) ? "needs you" : "stopped"];
  if (look === "wait") return ["wait", "paused"];
  return [look, r.status === "committing" ? "running" : word];
}

/** The page's head line on a loop's lead: the loop icon, its name and its pill (a word); then the run's buttons: while
 *  it runs Pause (Resume) and Stop; once it has ended Run now and Pause the loop (its schedule). "" on a crew (the
 *  page's own). */
function lpCrewHead(sid) {
  const r = lpCrewRun(sid);
  if (!r) return "";
  // Its loop's name and schedule come with the saved loops.
  if (loopsList === null) loopsRead();
  const l = lpLoopOf(r), [look, word] = lpWord(r);
  const acts = lpLive(r) ? `${r.status === "paused" ? lpBtn(r, "resume", "Resume", "small") : r.status === "working" || r.status === "limited" ? lpBtn(r, "pause", "Pause", "small") : ""}${lpBtn(r, "stop", "Stop", "small deny")}`
    : l ? `<button class="btn small" data-lp-start="${esc(l.id)}"${lpLiveRun(l.id) || lpBandOn(r) ? " disabled" : ""}>Run now</button>${l.schedule?.every ? `<button class="btn small" data-lp-sched="${esc(l.id)}">${l.schedule.paused ? "Resume the loop" : "Pause the loop"}</button>` : ""}` : "";
  return `<span class="lp-cp-ic">${lpIcon(14, LP_ACTIVE.includes(r.status))}</span><span class="cp-name">${esc(lpRunName(r))}</span><span class="lp-pill ${look === "off" ? "" : look}">${esc(word)}</span><span class="grow"></span>${acts}${r.project ? `<span class="cp-proj">${esc(projLabel(r.project))}</span>` : ""}`;
}

/** One row in Needs you, as the crew's own rows: who and what, its buttons, what it asks under it. */
const lpCrewNeed = (key, who, verb, btns, body = "") => `<div class="mt-row need" data-key="${esc(key)}"><div class="mt-n"><b class="mt-name">${esc(who)}</b><i>${esc(verb)}</i></div><div class="mt-btns">${btns}</div>${body ? `<div class="mt-ask">${body}</div>` : ""}</div>`;

/** The loop's gates in Needs you (core/addon.js addOn.crewPageNeeds), each an ask as the bar shows it: { id, who, what, cmd,
 *  why, one_way, buttons, at_ms } with its whole row (`html`) for the Needs you page. A decision that waits: Change ›
 *  (its box is on that page), Stop, Approve; Approve takes ⌘⇧A unless it's one-way, Stop never takes a key. The check
 *  to choose: Edit ›, Let the reviewer judge, Use this. A run ready to review: Diff, Send fixes › and Commit; any
 *  other stop: Open ›, its whole card on that page. */
function lpCrewNeeds(sid) {
  const r = lpCrewRun(sid);
  if (!r || !lpNeeds(r)) return { items: [], count: 0 };
  const k = `lp-need:${r.id}`, open = (label) => `<button class="btn" data-cp-all="1">${label}</button>`;
  const at_ms = r.ended_ms || r.updated_ms || r.created_ms || 0;
  if (r.stop === "decide") {
    const items = (r.decisions || []).filter((d) => d.status === "asking").map((d) => {
      const one_way = d.kind === "one-way" || !!d.cue;
      const changing = lpChange?.id === r.id && lpChange?.did === d.id;
      const stop = `<button class="btn deny" data-lp-decide="stop" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}">Stop</button>`;
      const approve = (key) => `<button class="btn primary" data-lp-decide="approve" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}"${key && !one_way ? ' data-bar-key="a"' : ""}>Approve</button>`;
      const rowBtns = `<button class="btn small" data-lp-change="${esc(d.id)}" data-lp-id="${esc(r.id)}">Change</button>${stop.replace('class="btn deny"', 'class="btn small deny"')}${approve(false).replace('class="btn primary"', 'class="btn small primary"')}`;
      const body = `<div class="lp-dec-top">${lpKind(d)}<span class="lp-dec-t">${esc(d.text)}</span></div>${d.why ? `<div class="lp-hint">${esc(d.why)}</div>` : ""}${d.does ? `<div class="lp-code">${esc(d.does)}</div>` : ""}${d.cue ? `<div class="lp-hint">Cue counts it one-way: ${esc(d.cue)}</div>` : ""}${changing ? lpChangeBox(r, d) : ""}`;
      return { id: `${r.id}:${d.id}`, who: d.by || "The lead", what: `wants to ${d.text}`, cmd: d.does || "", why: d.why || "", one_way, at_ms: d.at_ms || at_ms,
        buttons: `${open("Change ›")}${stop}${approve(true)}`, html: lpCrewNeed(`${k}:${d.id}`, d.by || "lead", "waits for you before it acts", changing ? "" : rowBtns, body) };
    });
    return { items, count: items.length };
  }
  if (r.stop === "check") {
    const editing = lpCheckEdit?.id === r.id || !r.proposed;
    const box = editing ? `<input id="lp-check-use" class="lp-f lp-mono" data-lp-check-use="${esc(r.id)}" value="${esc(lpCheckEdit?.id === r.id ? lpCheckEdit.text : r.proposed || "")}" placeholder="A command that exits 0 once it's done" aria-label="Check command" autocomplete="off" spellcheck="false"/>` : `<div class="lp-code">${esc(r.proposed)}</div>`;
    const btns = `${editing ? "" : `<button class="btn small" data-lp-check-edit="${esc(r.id)}">Edit</button>`}${lpBtn(r, "judge", "Let the reviewer judge", "small")}${lpBtn(r, "usecheck", "Use this", "small primary")}`;
    const use = r.proposed ? lpBtn(r, "usecheck", "Use this", "primary").replace("<button ", '<button data-bar-key="a" ') : "";
    return { items: [{ id: r.id, who: "The lead", what: "proposes how Cue tells it's done", cmd: r.proposed || "", why: "", one_way: false, at_ms,
      buttons: `${open(r.proposed ? "Edit ›" : "Write one ›")}${lpBtn(r, "judge", "Let the reviewer judge")}${use}`, html: lpCrewNeed(k, "lead", "proposes how Cue tells it's done", btns, box) }], count: 1 };
  }
  // Ready to review: its three buttons in the bar; any other stop: its whole card on the Needs you page.
  const green = r.status === "green";
  const commit = green && r.base && !lpOnMain(r) ? lpBtn(r, "commit", "Commit", "primary") : green ? open("Commit ›") : "";
  return { items: [{ id: r.id, who: "The loop", what: lpWord(r)[1], cmd: "", why: green ? "" : lpSentence(r.why), one_way: false, at_ms,
    buttons: green ? `${r.base ? lpDiffBtn(r) : ""}${open("Send fixes ›")}${commit}` : open("Open ›"), html: lpCrewNeed(k, "loop", lpState(r)[1], "", lpResult(r)) }], count: 1 };
}

/** The loop's decisions in the lead's stream, each at its time, as the crew's own rows: what, its round and why, and
 *  Undo this (the run's Change: its box opens under it); and what its lead noted for next time in this run
 *  ("learned", Undo this forgets it). Decisions you answered, and a run thrown away or set aside, are read only. */
function lpCrewDecided(sid) {
  const r = lpCrewRun(sid);
  const all = r ? [...(r.decisions || [])].filter((d) => d.status !== "asking") : [];
  const l = r && lpLoopOf(r), learned = (l?.notes || []).filter((n) => n.by === "lead" && n.run_id === r.id);
  if (!all.length && !learned.length) return { html: "", count: 0 };
  const items = all.map((d) => {
    const ro = lpDecRO(r) || d.asked || d.status === "changed";
    const changing = lpChange?.id === r.id && lpChange?.did === d.id;
    const why = [d.by ? `${d.by}:` : "", d.why || "", d.files?.length ? `<code>${esc(d.files.join(", "))}</code>` : ""].filter(Boolean);
    const keep = ro || changing || d.status === "changed" ? "" : `<button class="btn small cd-back ${d.status === "kept" ? "lp-kept" : ""}" data-lp-decide="keep" data-lp-id="${esc(r.id)}" data-lp-did="${esc(d.id)}" aria-pressed="${d.status === "kept"}">${d.status === "kept" ? "✓ Kept" : "✓ Keep"}</button>`;
    const act = ro || changing ? "" : `${keep}<button class="btn small cd-back" data-lp-change="${esc(d.id)}" data-lp-id="${esc(r.id)}">Undo this</button>`;
    const one = d.kind === "one-way" ? `<span class="cd-one">one-way ·</span>` : "";
    const under = `${lpDecFate(r, d)}${changing ? lpChangeBox(r, d) : ""}`;
    return { at_ms: d.at_ms || 0, html: `<div class="cd-row big" data-key="lp-dec:${esc(r.id)}:${esc(d.id)}"><div class="cd-main"><div class="cd-what">${esc(d.text)}</div><div class="cd-sub"><span class="cd-tag">${d.asked ? "it asked you · " : ""}round ${d.round}</span><span class="cd-why">${why.map((x) => (x.startsWith("<code>") ? x : esc(x))).join(" ")}</span></div></div>${one}${act}</div>${under ? `<div class="cd-under lp-cp-under">${under}</div>` : ""}` };
  }).concat(learned.map((n) => ({ at_ms: n.at_ms, html: `<div class="cd-row big" data-key="lp-learned:${esc(n.id)}"><div class="cd-main"><div class="cd-what">Noted for next time: ${crewCode(n.text)}</div><div class="cd-sub"><span class="cd-tag">learned</span></div></div><button class="btn small cd-back" data-lp-note-del="${esc(`${l.id}|${n.id}`)}">Forget this</button></div>` })));
  return { items, count: items.length };
}

// ---------- a loop's block in its crew page's list, and its pages on the left (core/addon.js addOn.crewPage*) ----------
// A loop adds one block to the crew page's list, under The lead, and changes nothing else (SPEC v5 §8): its runs as
// squares (this one ringed) and when it runs next; this run's rounds, each a line (its check, its work time and spend,
// what it did), with what was spent around them so the lines add up; its limits as three bars and the one true
// sentence on when it stops (or, once over, whether it needed you); what it carries to the next run; On green. Small
// caps titles, a hairline under it, no box. It folds to three lines when the list is short of room. A part's title, a
// round, N more › or Rules › opens The loop page (or that round's page) on the left in the lead's chat's place: every
// run, every round, the limits, every note with Edit and ×, the four rules with Edit, On green. A run whose lead is
// gone opens as its record: the same page, its left the run's rounds, decisions and diff, no box.

/** Whether this window's crew page draws a page of Loops on its left (addOn.crewPageLeft): known from the
 *  window's own defaults, before this file sets them. Without it, The loop page and a round's page open in the block's
 *  place. (A run whose lead is gone needs the page's record mode, addOn.crewPageRecord, to open at all.) */
const LP_LEFT = "crewPageLeft" in addOn;
/** Whether the crew page takes its goal row from addOn (addOn.crewPageGoal): a loop's Goal and When replace it.
 *  Without it they go under the page's own goal row (crewPageRows). */
const LP_GOAL = "crewPageGoal" in addOn;
/** The rule being edited ({ id, key, text }), and the note being edited or added ({ loop, id: "" for a new one,
 *  text }). */
let lpRuleEdit = null, lpNoteEdit = null;
/** The page open on the left: { sid: the lead's page it's on, part: the part of The loop page it opened at, round: a
 *  round's number for that round's page }, or null (the chat). */
let lpPage = null;
/** A run still in progress for its block: under way, or stopped on a gate that carries on once you answer (a decision
 *  before it acts, the check to choose). Run now waits for it. */
const lpBandOn = (r) => lpLive(r) || lpWaitsOnYou(r);
const LP_MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** A day as the block says it: "Nov 3". */
const lpDay = (ms) => { const t = new Date(ms); return `${LP_MONTHS[t.getMonth()]} ${t.getDate()}`; };
/** A moment past, as a person would say it: "today 14:10", "last night 02:00", "yesterday 02:00", "Nov 3 02:00";
 *  `bare`: the day alone ("today", "last night", "Nov 3"). */
function lpPast(ms, bare = false) {
  const t = new Date(ms), n = new Date(now()), hm = lpHhmm(t.getHours() * 60 + t.getMinutes());
  const day = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(n) - day(t)) / 86400000);
  const words = days === 0 && t.getHours() < 6 && n.getHours() >= 6 ? "last night" : days === 0 ? "today" : days === 1 ? "yesterday" : lpDay(ms);
  return bare ? words : `${words} ${hm}`;
}

/** The four rules: [key, label, text]. Its own words when you gave them; else what its goal, "done when" and settings
 *  already say (scope, check, on green, which decisions wait for you). */
function lpRulesOf(l, r, own = true) {
  const x = l || r, cmd = x.check_cmd ? `\`${x.check_cmd}\`` : "its check";
  const where = (x.scope || []).length ? x.scope.map((s) => `\`${s}\``).join(", ") : "its folder";
  const alone = `Edit ${where}, run ${cmd}${x.on_green === "commit" ? ", commit on its branch" : ""}`;
  const asks = { every: "Every decision before it acts", none: "Nothing: it decides and logs it; Cue still stops before a push or a deploy" }[x.decide]
    || `Anything one-way: a push, a deploy, deleting data, a file outside ${where}`;
  return [["goal", "The job", x.goal || ""], ["done_when", "Done well when", x.done_when || ""], ["alone", "May do alone", (own && x.alone) || alone], ["asks", "Asks you first", (own && x.asks) || asks]];
}
/** The most characters "may do alone" and "asks you first" keep, and a note (src-tauri/src/ipc/loops.rs RULE_MAX, db NOTE_MAX):
 *  each goes to its lead every run. */
const LP_RULE_MAX = 500, LP_NOTE_MAX = 300;
/** What a rule's box saves: "" when it's the words the loop's settings already say (code marks aside), so it keeps
 *  following them; else what was typed. */
function lpRuleToSave(e) {
  if (e.key !== "alone" && e.key !== "asks") return e.text;
  const l = (loopsList || []).find((x) => x.id === e.id), r = lpCrewRun(crewPageSid) || {};
  const said = String((lpRulesOf(l, r, false).find(([k]) => k === e.key) || [])[2] || "").replace(/`/g, "");
  return e.text.trim() === said.trim() ? "" : e.text;
}

/** A round's check as a pill and its counts ("2 failing in dates · 10 of 12 pass", "green · 12 of 12", "needs you"). */
function lpRdPill(r, rd, last) {
  const of = rd.passed != null && rd.failed != null ? `${rd.passed} of ${rd.passed + rd.failed}` : "";
  if (rd.pass === false) {
    const names = (rd.failing || []).slice(0, 2).map((x) => x.split(/::|›|\s>\s/)[0].trim()).filter((x, i, a) => a.indexOf(x) === i).join(", ");
    return `<span class="lp-mark bad">${esc(`${rd.failed ? `${rd.failed} failing` : "failing"}${names ? ` in ${names}` : ""}`)}</span>${of ? `<span class="lp-hint">${of} pass</span>` : ""}`;
  }
  if (rd.pass === true) return `<span class="lp-mark ok">${r.report ? "nothing failed" : r.check_cmd ? "green" : "done"}</span>${of ? `<span class="lp-hint">${of}</span>` : ""}`;
  if (!last) return `<span class="lp-mark wait">not run</span>`;
  if (lpWaitsOnYou(r)) return `<span class="lp-mark bad">needs you</span>`;
  if (r.status === "stopped") return `<span class="lp-mark bad">${esc(lpStopped(r))}</span>`;
  return `<span class="lp-mark run">${esc({ checking: "checking", reviewing: "reviewing", paused: "paused", held: "waiting", limited: "usage limit", committing: "committing" }[r.status] || "working")}</span>`;
}
/** What the crew did in a round, in a line: its lead's first words on it (or what you sent into it), the reviewer's
 *  word once it passed, its commit on the last round of a committed run; a decision that waits, said. No buttons: the
 *  line opens the round's page. */
function lpRdSaid(r, rd, last) {
  const ask = last && r.stop === "decide" && (r.decisions || []).find((x) => x.status === "asking");
  if (ask) return `Wants to ${crewCode(ask.text)}: in Needs you.`;
  const said = lpSentence(rd.said) || (rd.notes ? `Your fixes: ${lpSentence(rd.notes)}` : "");
  const blocking = (rd.review?.findings || []).filter((f) => f.severity === "blocking").length;
  return [said ? crewCode(said) : "", rd.review && !rd.review.error ? (blocking ? `Review: ${lpPlural(blocking, "blocking finding")}.` : "Review: nothing blocking.") : "",
    last && r.status === "committed" ? `Committed${r.commit ? ` <code>${esc(lpSha(r.commit))}</code>` : ""}${r.branch ? ` to <code>${esc(r.branch)}</code>` : ""}.` : ""].filter(Boolean).join(" ");
}
/** A round's work time and spend, once Cue keeps them (books 1): "8m working · $0.70"; "" on an older run. */
const lpRdCost = (r, rd) => ((r.books || 0) >= 1 ? [`${lpDur(rd.work_ms || 0)} working`, (rd.usd || 0) + (rd.review_usd || 0) ? lpUsd((rd.usd || 0) + (rd.review_usd || 0)) : ""].filter(Boolean).join(" · ") : "");
/** One round as a line: its number, its check as a pill and its counts, its work time and spend at the right, what it
 *  did under it; a click opens its page. */
function lpRoundLine(r, rd, last) {
  const did = lpRdSaid(r, rd, last);
  return `<button class="lb-rd" data-lp-round="${rd.n}" data-key="lb-rd:${esc(r.id)}:${rd.n}"><span class="lb-n">${rd.n}</span><span class="lb-rh">${lpRdPill(r, rd, last)}</span><span class="lb-tc">${esc(lpRdCost(r, rd))}</span>${did ? `<span class="lb-did">${did}</span>` : ""}</button>`;
}
/** What the run spent outside its rounds, each a dim line so the lines add up to the run's: before round 1 (reading
 *  the notes, setting up, proposing a check) and the commit. Only on a run that keeps them (books 1). */
function lpSetupLines(r) {
  if ((r.books || 0) < 1) return "";
  const line = (words, ms, usd) => (ms >= 1000 || usd > 0 ? `<div class="lb-setup"><span>${words}</span><span class="lb-tc">${esc([ms >= 1000 ? `${lpDur(ms)} working` : "", usd > 0 ? lpUsd(usd) : ""].filter(Boolean).join(" · "))}</span></div>` : "");
  return line("before round 1: reading the notes, setting up", r.before_ms || 0, r.before_usd || 0) + line("the commit", 0, r.commit_usd || 0);
}
/** This run in a few words: "round 2 of 3 · 14m working · $1.10" while it's on; once over "2 rounds · 31m working ·
 *  waited 36h for you · $1.40". */
const lpThisWords = (r) => [lpBandOn(r) ? lpRoundWords(r) : lpPlural((r.rounds || []).length, "round"), lpTimeWords(r), lpSpent(r) ? lpUsd(lpSpent(r)) : ""].filter(Boolean).join(" · ");
/** Before round 1, said in place of rounds. */
const lpNoRounds = (r) => `<div class="lb-did">${r.stop === "check" ? "Before round 1: its lead proposed a check, in Needs you." : "Before round 1: its lead is choosing how Cue tells it's done."}</div>`;
/** A run from before Cue kept each round's work time and spend: said, instead of per-round numbers. */
const lpOldBooks = (r) => ((r.books || 0) < 1 && (r.rounds || []).length ? `<div class="lp-hint lb-old">This run is from before Cue kept each round's work time and spend: only the run's totals are known.</div>` : "");

/** When it stops and asks you, in one sentence; once over, first whether it needed you. */
function lpStopsWords(r) {
  const where = (r.scope || []).length ? `<code>${esc(r.scope.join(", "))}</code>` : "its folder";
  if (r.status === "stopped" && r.stop === "ask") return `<b>It asks you:</b> ${esc(lpQuestion(r))}`;
  if (r.status === "stopped" && r.stop !== "decide") return `<b>${esc(lpStopped(r, ": "))}</b>${r.why ? `. ${esc(r.why)}` : ""}`;
  if (r.stop === "decide") return "It waits for you: a decision it can't take back is in Needs you.";
  const needed = lpEnded(r) && lpNeededWords(r);
  return `${needed ? `<b>${esc(needed)}</b> It stops` : lpEnded(r) ? "It stops" : "Stops"} and asks you if ${lpLive(r) ? `<b>round ${r.max_rounds} fails</b>, ` : ""}the same test fails twice, ${lpEnded(r) ? "a budget runs out, " : ""}or it wants a file outside ${where}.`;
}
/** Its three limits: [name, how full, used of its budget], work time by the run's clock (waiting on you isn't work). */
const lpLimits3 = (r) => [["Rounds", r.round / (r.max_rounds || 1), `${r.round} of ${r.max_rounds}`],
  ...(r.time_min ? [["Work", (r.clock_ms || 0) / (r.time_min * 60000), `${lpDur(r.clock_ms || 0).replace(/^\d+s$/, "0m")} of ${r.time_min}m`]] : []),
  ...(r.spend_usd ? [["Spend", (lpSpent(r) || 0) / r.spend_usd, `${lpUsd(lpSpent(r))} of ${lpUsd(r.spend_usd)}`]] : [])];
/** The limits as three small bars side by side, each named with its numbers over it. */
const lpLimitBars = (r) => `<div class="lb-lims">${lpLimits3(r).map(([name, part, words]) => `<div class="lb-lim"><span class="lb-lt">${name} <b>${esc(words)}</b></span><span class="lb-bar"><i style="width:${Math.round(Math.min(1, Math.max(0, part)) * 100)}%"></i></span></div>`).join("")}</div>`;
/** On green's two choices, the loop's (from the next run while one is under way); a deleted loop's dimmed. */
function lpGreenSeg(l, r) {
  const on = l?.on_green || r.on_green || "wait";
  const seg = (v, label) => `<button class="${on === v ? "on" : ""}" aria-pressed="${on === v}"${l ? ` data-lp-green="${esc(`${l.id}|${v}`)}"` : ' aria-disabled="true"'}>${label}</button>`;
  const later = l && lpLive(r) && on !== (r.on_green || "wait") ? `<span class="lp-hint">from the next run</span>` : "";
  return `<div class="lp-seg${l ? "" : " dim"}">${seg("wait", "Wait for me")}${seg("commit", "Commit on its branch")}</div>${later}`;
}
/** When it runs next, said once: "tonight 02:00", "on the next commit"; a once loop "Not scheduled"; a deleted one
 *  "Loop deleted". */
function lpNextHtml(l) {
  if (!l) return `<span class="lb-next"><b>Loop deleted</b></span>`;
  const s = l.schedule, at = lpNextAt(l);
  if (!s?.every || s.every === "once" && !at) return `<span class="lb-next">Not scheduled</span>`;
  return `<span class="lb-next">Next <b>${esc(s.paused ? "schedule paused" : s.every === "head" ? "on the next commit" : at ? lpSoon(at) : "not set")}</b></span>`;
}
/** A note's who and when: "you · Nov 2", "it learned · this run", "it learned · Nov 3 run". */
function lpNoteFrom(r, n) {
  if (n.by !== "lead") return `you · ${lpDay(n.at_ms)}`;
  return `it learned · ${n.run_id === r.id ? "this run" : `${lpDay((loopRuns || []).find((x) => x.id === n.run_id)?.created_ms || n.at_ms)} run`}`;
}
/** A note's words, "new" before one it learned this run. */
const lpNoteWords = (r, n) => `${n.by === "lead" && n.run_id === r.id ? `<span class="lb-new">new</span>` : ""}<q>${crewCode(n.text)}</q>`;
/** The box for a note being added or edited (Enter or Save keeps it, Esc or Cancel leaves it). */
const lpNoteBox = () => `<div class="lb-note edit"><input class="lp-f lb-in" data-lp-note-text="1" maxlength="${LP_NOTE_MAX}" value="${esc(lpNoteEdit.text)}" placeholder="What every run should keep in mind" aria-label="Note" autocomplete="off"/>`
  + `<button class="btn small primary" data-lp-note-save>Save</button><button class="btn small" data-lp-note-cancel>Cancel</button></div>`;
/** The notes the block shows, three at most: what it learned this run first, then yours, then what earlier runs
 *  learned; drawn yours first, in the order they were kept. */
function lpCarryShown(r, notes) {
  const rank = (n) => (n.by === "lead" ? (n.run_id === r.id ? 0 : 2) : 1);
  const keep = new Set([...notes].sort((a, b) => rank(a) - rank(b)).slice(0, 3));
  return notes.filter((n) => keep.has(n)).sort((a, b) => (a.by === "lead") - (b.by === "lead"));
}

// The block, part by part. A part's title opens The loop page at that part.
const lpPartTitle = (part, title, sub = "") => `<button class="lb-t" data-lp-page="${part}">${title}</button>${sub ? `<span class="lb-hs">${sub}</span>` : ""}`;
/** The squares, the loop's last 14 runs, oldest first, this one ringed; each opens its run. */
const LP_BLOCK_RUNS = 14;
function lpBlockSquares(r) {
  const all = (loopRuns || []).filter((x) => x.loop_id === r.loop_id), runs = all.slice(0, LP_BLOCK_RUNS).reverse();
  return { runs, html: `<span class="lb-strip">${runs.map((x) => `<button class="lb-m ${lpMark(x)} ${x.id === r.id ? "this" : ""}" data-lp-band-run="${esc(x.id)}" aria-label="${esc(`${lpPast(x.created_ms)}: ${lpMarkWord(x)}`)}"></button>`).join("")}</span>` };
}
/** Runs: last N, the key to the squares shown, the fold; the squares and when it runs next. */
function lpBlockRuns(l, r, fold) {
  const { runs, html } = lpBlockSquares(r), kinds = new Set(runs.map(lpMark));
  const key = `<span class="lb-key">${[["ok", "green"], ["fix", "green after fixes"], ["stop", "stopped"], ["off", "set aside"], ["now", "running"]].filter(([k]) => kinds.has(k)).map(([k, w]) => `<span><i class="${k === "ok" ? "" : k}"></i>${w}</span>`).join("")}</span>`;
  return `<div class="lb-part lb-runs" data-lp-part-of="runs"><div class="lb-h">${lpPartTitle("runs", "Runs", runs.length === 1 ? "1 run" : `last ${runs.length}`)}${key}${fold}</div><div class="lb-sqrow">${html}${lpNextHtml(l)}</div></div>`;
}
/** This run: its title line, its last three rounds (N earlier › above them), what was spent around them. */
function lpBlockThis(r) {
  const rds = r.rounds || [], shown = rds.slice(-3), earlier = rds.length - shown.length;
  const lines = shown.map((rd) => lpRoundLine(r, rd, rd === rds.at(-1))).join("");
  return `<div class="lb-part" data-lp-part-of="this"><div class="lb-h">${lpPartTitle("this", "This run", esc(lpThisWords(r)))}</div>`
    + `${earlier ? `<button class="mt-lk lb-earlier" data-lp-page="this">${earlier} earlier ›</button>` : ""}<div class="lb-rds">${lines || lpNoRounds(r)}</div>${lpSetupLines(r)}${lpOldBooks(r)}</div>`;
}
/** Limits: the three bars, and when it stops (once over: whether it needed you). */
const lpBlockLimits = (r) => `<div class="lb-part" data-lp-part-of="limits"><div class="lb-h">${lpPartTitle("limits", "Limits", "per run · waiting on you isn't work")}</div>${lpLimitBars(r)}<div class="lb-stops">${lpStopsWords(r)}</div></div>`;
/** It carries to the next run: three notes at most with who and when, N more ›, + Add a note (its box under the last
 *  note, so nothing above moves). Edit and × are on The loop page. */
function lpBlockCarry(l, r) {
  if (!l) return `<div class="lb-part"><div class="lb-h">${lpPartTitle("carries", "It carries to the next run")}</div><div class="lp-hint">The loop is gone: nothing carries on.</div></div>`;
  const notes = l.notes || [], shown = lpCarryShown(r, notes), adding = lpNoteEdit?.loop === l.id && !lpNoteEdit.id;
  const rows = shown.map((n) => `<button class="lb-note" data-lp-page="carries" data-key="lb-note:${esc(n.id)}"><span class="lb-nt">${lpNoteWords(r, n)}</span><span class="lb-from">${esc(lpNoteFrom(r, n))}</span></button>`).join("");
  const none = !notes.length && !adding ? `<div class="lp-hint">Nothing yet. What you add here, and what its lead notes for next time, goes to its lead at each run's start.</div>` : "";
  return `<div class="lb-part" data-lp-part-of="carries"><div class="lb-h">${lpPartTitle("carries", "It carries to the next run", notes.length ? String(notes.length) : "")}<button class="mt-lk lb-add" data-lp-note-add="${esc(l.id)}">+ Add a note</button></div>`
    + `${none}${rows}${notes.length > shown.length ? `<button class="mt-lk lb-more" data-lp-page="carries">${notes.length - shown.length} more ›</button>` : ""}${adding ? lpNoteBox() : ""}</div>`;
}
const lpBlockGreen = (l, r) => `<div class="lb-part lb-green" data-lp-part-of="green"><div class="lb-h">${lpPartTitle("green", "On green")}</div>${lpGreenSeg(l, r)}</div>`;

/** The block's fold, kept per loop (or per run, a deleted loop's) across launches: true folded, false open. */
const LP_FOLD_KEY = "cue.loops.blockFold";
const lpFolds = (() => { try { return JSON.parse(localStorage.getItem(LP_FOLD_KEY)) || {}; } catch { return {}; } })();
/** The open rows of lead `sid`'s crew (not committed or set aside): a big crew starts with the block folded. */
const lpOpenRows = (sid) => (sessionOf(sid)?.team || []).filter((t) => !["committed", "aside"].includes(t.state)).length;
/** Folded: your choice for this loop, else folded under 1000 wide or 700 tall, or with more than 8 open rows. */
function lpFolded(sid, key) {
  if (typeof lpFolds[key] === "boolean") return lpFolds[key];
  return window.innerWidth < 1000 || window.innerHeight < 700 || lpOpenRows(sid) > 8;
}

/** The block, on a loop's lead only ("" on a plain crew). Folded: the squares and Next; This run's title line; the
 *  three limits as words. With no left page of its own (LP_LEFT), the page open on it shows here instead. */
function lpCrewBand(sid) {
  const r = lpCrewRun(sid);
  if (!r) return "";
  if (loopsList === null) loopsRead();
  const l = lpLoopOf(r), key = l?.id || `run:${r.id}`;
  if (!LP_LEFT && lpPage?.sid === sid) return `<div class="lp-band lp-band-page" data-key="lp-band:${esc(r.id)}">${lpPageHtml(sid, r)}</div>`;
  if (lpFolded(sid, key)) {
    const words = lpLimits3(r).map(([name, , w]) => `${name} ${w}`).join(" · ");
    return `<div class="lp-band folded" data-key="lp-band:${esc(r.id)}"><div class="lb-sqrow">${lpBlockSquares(r).html}${lpNextHtml(l)}<button class="mt-lk lb-fold" data-lp-fold="${esc(key)}" aria-expanded="false">Open ⌄</button></div>`
      + `<div class="lb-h">${lpPartTitle("this", "This run", esc(lpThisWords(r)))}</div><div class="lb-h">${lpPartTitle("limits", "Limits", esc(words))}</div></div>`;
  }
  const fold = `<button class="mt-lk lb-fold" data-lp-fold="${esc(key)}" aria-expanded="true">Fold ⌃</button>`;
  return `<div class="lp-band" data-key="lp-band:${esc(r.id)}">${lpBlockRuns(l, r, fold)}${lpBlockThis(r)}${lpBlockLimits(r)}${lpBlockCarry(l, r)}${lpBlockGreen(l, r)}</div>`;
}

// ---------- The loop page, a round's page, and a run's record, on the left ----------
/** A part of a page: its title in small caps (and a few words beside it), then its body; `part` is where it opens. */
const lpPagePart = (part, title, sub, body) => `<section class="lpg-part" data-lp-part="${part}"><div class="lpg-h"><span class="lpg-t">${title}</span>${sub ? `<span class="lpg-s">${sub}</span>` : ""}</div>${body}</section>`;
/** The page's top line: back to the lead's chat (its block's place when the page shows there), and what it is. */
/** The page's top line: the way back and what it is. On the left of a lead's page, the page's own ‹ The lead's chat
 *  (team_page.js crewViewHead: it closes this page through addOn.crewPageLeftClose); on a run's record, back to the
 *  record; in the block's place (no left page of Loops), back to the block. */
function lpPageTop(r, crumb) {
  const sid = crewPageSid, what = `<span class="lpg-crumb">${crumb}</span>`;
  if (LP_LEFT && sessionOf(sid) && typeof crewViewHead === "function") return `<div class="lpg-top">${crewViewHead(sid, what)}</div>`;
  return `<div class="lpg-top"><button class="lpg-back" data-lp-page-close>${LP_LEFT ? "‹ Its record" : "‹ Back"}</button><span class="grow"></span>${what}</div>`;
}
/** A rule on The loop page: whole, at reading width, with Edit; edited, a box with its count and Save / Cancel. */
function lpPageRule(l, [key, label, text]) {
  const capped = key === "alone" || key === "asks";
  if (l && lpRuleEdit?.id === l.id && lpRuleEdit.key === key) {
    return `<div class="lpg-rule edit"><div class="lpg-rl">${label}</div><textarea class="lb-ta" data-lp-rule-text="1" aria-label="${label}" rows="3"${capped ? ` maxlength="${LP_RULE_MAX}"` : ""}>${esc(lpRuleEdit.text)}</textarea>`
      + `<div class="lb-eb"><button class="btn small primary" data-lp-rule-save>Save</button><button class="btn small" data-lp-rule-cancel>Cancel</button><span class="lp-hint">from the next run</span>${capped ? `<span class="grow"></span><span class="lp-hint" data-lp-rule-count>${lpRuleEdit.text.length} of ${LP_RULE_MAX}</span>` : ""}</div></div>`;
  }
  return `<div class="lpg-rule"><div class="lpg-rl">${label}${l ? `<button class="mt-lk" data-lp-rule="${esc(`${l.id}|${key}`)}">Edit</button>` : ""}</div><div class="lpg-rt">${crewCode(text)}</div></div>`;
}
/** One of the loop's runs as a line on its page: its square, when, its word, its rounds, work time and spend; this
 *  one marked; a click opens it. */
function lpPageRunLine(r, x) {
  const [look] = lpState(x);
  const said = [lpPlural((x.rounds || []).length || x.round || 0, "round"), lpTimeWords(x), lpSpent(x) ? lpUsd(lpSpent(x)) : ""].filter(Boolean).join(" · ");
  return `<button class="lpg-run ${x.id === r.id ? "this" : ""}" data-lp-band-run="${esc(x.id)}"><span class="lb-m ${lpMark(x)}"></span><span class="lpg-when">${esc(lpPast(x.created_ms))}</span><span class="lp-pill ${look === "off" ? "" : look}">${esc(lpWord(x)[1])}</span><span class="lpg-said">${esc(said)}${x.scheduled ? "" : " · by you"}</span>${x.id === r.id ? `<span class="lpg-this">this run</span>` : ""}</button>`;
}
/** A note on The loop page: whole, who and when, Edit and ×; edited, its box. */
function lpPageNote(l, r, n) {
  if (lpNoteEdit?.loop === l.id && lpNoteEdit.id === n.id) return lpNoteBox();
  return `<div class="lb-note lpg-note" data-key="lb-note:${esc(n.id)}"><span class="lb-nt">${lpNoteWords(r, n)} <span class="lb-from">${esc(lpNoteFrom(r, n))}</span></span>`
    + `<button class="mt-lk" data-lp-note="${esc(`${l.id}|${n.id}`)}">Edit</button><button class="lb-x" data-lp-note-del="${esc(`${l.id}|${n.id}`)}" aria-label="Remove">×</button></div>`;
}
/** This run, whole: every round as a line (each opens its page), what was spent around them, its decisions; once it's
 *  over and dealt with, its result with what's still possible (Send fixes, Diff, Discard). What waits on you is in
 *  Needs you, not here. */
function lpPageThis(r) {
  const rds = r.rounds || [];
  const result = lpEnded(r) && !lpNeeds(r) ? lpResult(r) : "";
  return `<div class="lb-rds">${rds.map((rd, i) => lpRoundLine(r, rd, i === rds.length - 1)).join("") || lpNoRounds(r)}</div>${lpSetupLines(r)}${lpOldBooks(r)}${lpDecisions(r)}${result}`;
}
/** The loop page: all five parts at full width, and the rules. */
function lpLoopPage(r) {
  const l = lpLoopOf(r), runs = (loopRuns || []).filter((x) => x.loop_id === r.loop_id);
  const notes = l?.notes || [], adding = l && lpNoteEdit?.loop === l.id && !lpNoteEdit.id;
  const carry = !l ? `<div class="lp-hint">The loop is gone: nothing carries on.</div>`
    : `${notes.map((n) => lpPageNote(l, r, n)).join("") || (adding ? "" : `<div class="lp-hint">Nothing yet. What you add here, and what its lead notes for next time, goes to its lead at each run's start.</div>`)}${adding ? lpNoteBox() : `<button class="mt-lk lb-add" data-lp-note-add="${esc(l.id)}">+ Add a note</button>`}`;
  return `<div class="lpg">${lpPageTop(r, `${lpIcon(13)} The loop`)}<h2 class="lpg-title">${esc(lpRunName(r))}</h2>`
    + lpPagePart("rules", "Rules", l ? "each goes to its lead every run; a change applies from the next run" : "the loop is gone: as this run had them", lpRulesOf(l, r).map((x) => lpPageRule(l, x)).join(""))
    + lpPagePart("runs", "Runs", `${lpPlural(runs.length, "run")} · ${lpNextHtml(l).replace(/<[^>]+>/g, "")}`, `<div class="lpg-runs">${runs.map((x) => lpPageRunLine(r, x)).join("")}</div>`)
    + lpPagePart("this", "This run", esc(lpThisWords(r)), lpPageThis(r))
    + lpPagePart("limits", "Limits", "per run · waiting on you isn't work", `${lpLimitBars(r)}<div class="lb-stops">${lpStopsWords(r)}</div>`)
    + lpPagePart("carries", "It carries to the next run", notes.length ? String(notes.length) : "", carry)
    + lpPagePart("green", "On green", "", `<div class="lb-green">${lpGreenSeg(l, r)}</div>`) + `</div>`;
}
/** A round's page: its check's result and its failing lines (the last lines of its output: only those are kept), what
 *  was sent into it and what its lead said it did, the reviewer's pass, the decisions made in it, and the files it had
 *  changed by its end with its commit and Diff. */
function lpRoundPage(r, n) {
  const rds = r.rounds || [], rd = rds.find((x) => x.n === n);
  if (!rd) return lpLoopPage(r);
  const last = rd === rds.at(-1), cost = lpRdCost(r, rd);
  const when = [rd.started_ms ? `started ${lpPast(rd.started_ms)}` : "", cost].filter(Boolean).join(" · ");
  const check = !r.check_cmd ? `<div class="lp-hint">No check command: the reviewer judged it.</div>`
    : rd.pass == null ? `<div class="lp-hint">Its check hasn't run.</div>`
    : `<div class="lpg-kv"><code>${esc(r.check_cmd)}</code><span class="lp-hint">${esc([rd.checked_ms ? `ran ${lpPast(rd.checked_ms)}` : "", rd.check_ms ? `took ${lpDur(rd.check_ms)}` : "", rd.exit != null ? `exit ${rd.exit}` : "ended"].filter(Boolean).join(" · "))}</span></div>`
      + `${rd.failing?.length ? `<div class="lpg-fails">${rd.failing.map((t) => `<code>${esc(t)}</code>`).join("")}</div>` : ""}${rd.tail ? `<div class="lpg-cap">The last lines of its output</div><pre class="lp-out">${esc(rd.tail)}</pre>` : ""}`;
  const said = `${rd.notes ? `<div class="lpg-kv"><span class="lpg-rl">You sent</span><span>${crewCode(rd.notes)}</span></div>` : ""}${rd.said ? `<div class="lpg-said">${crewCode(rd.said)}</div>` : `<div class="lp-hint">Its lead hasn't said yet.</div>`}`;
  const rv = rd.review, order = { blocking: 0, "should-fix": 1, note: 2 };
  const review = !rv ? "" : rv.error ? `<div class="lp-hint">It couldn't review: ${esc(rv.error)}</div>`
    : `${[...rv.findings].sort((a, b) => order[a.severity] - order[b.severity]).map((f) => `<div class="lp-li"><span class="lp-sev ${f.severity === "blocking" ? "bad" : ""}">${esc(f.severity)}</span><span>${f.file ? `<span class="lp-mono">${esc(f.file)}</span> · ` : ""}${esc(f.text)}</span></div>`).join("") || `<div>Nothing blocking, nothing to fix.</div>`}${rv.premise ? `<div class="lp-li"><span class="lp-sev">premise</span><span>${esc(rv.premise)}</span></div>` : ""}`;
  const decs = (r.decisions || []).filter((d) => d.round === n);
  const files = rd.files || [];
  const commit = last && r.status === "committed" ? `<div>Committed${r.commit ? ` <code>${esc(lpSha(r.commit))}</code>` : ""}${r.branch ? ` to <code>${esc(r.branch)}</code>` : ""}, not pushed.</div>` : "";
  const diff = r.base ? `<button class="btn small" data-lp-diff="${esc(r.id)}">Diff</button>` : "";
  return `<div class="lpg">${lpPageTop(r, `<button class="mt-lk" data-lp-page="this">${lpIcon(13)} The loop</button> › Round ${n}`)}`
    + `<h2 class="lpg-title">Round ${n} of ${r.max_rounds} <span class="lpg-rp">${lpRdPill(r, rd, last)}</span></h2><div class="lp-hint lpg-sub">${esc(when)}</div>`
    + lpPagePart("check", "Its check", "", check) + lpPagePart("did", "What was done", "", said)
    + (rv ? lpPagePart("review", "The reviewer", rv.model ? esc(rv.model) : "", review) : "")
    + (decs.length ? lpPagePart("decided", "Decided in this round", "", decs.map((d) => lpDecLine(r, d, "")).join("")) : "")
    + lpPagePart("files", "Files and commit", files.length ? `${lpPlural(files.length, "file")} changed since the run began` : "", `${files.length ? `<div class="lpg-files">${files.map((f) => `<code>${esc(f)}</code>`).join("")}</div>` : `<div class="lp-hint">No files changed by its end.</div>`}${commit}${diff ? `<div class="lp-res-acts">${diff}</div>` : ""}`) + `</div>`;
}
/** A run as its record, its one page when it isn't the run its lead's session leads now (core/addon.js addOn.crewPageRecord):
 *  one line saying its chat isn't kept (or, its session still live, that its words are there: Open chat ›); its name with where it stands (round and step: lpPill), Edit the loop once it's over and About this
 *  loop (its page in Loops); what the loop is for; its rounds as lines (each opens its page); then its whole record
 *  (done when, its check, its instructions, what it used, its result with every choice it still has: each stop's
 *  card, the decision or check that waits, Discard; its decisions; each round's check and time; the last output). */
function lpRecordPage(r) {
  const l = lpLoopOf(r);
  const acts = `${l && lpEnded(r) && lpEditable(r.loop_id) ? `<button class="btn small" data-lp-edit="${esc(r.loop_id)}">Edit the loop</button>` : ""}${l ? `<button class="btn small" data-lp-loop="${esc(r.loop_id)}">About this loop</button>` : ""}`;
  // Its session still live (it has run its loop again since): its chat goes on there, Open chat ›; else it's gone.
  const live = sessionOf(r.session_id);
  const gone = live ? `<div class="lpg-gone"><span>Its lead's session goes on: this run's words are in its chat, with what came after.</span><button class="mt-lk" data-lp-chat="${esc(r.session_id)}">Open chat ›</button></div>` : `<div class="lpg-gone">This run's chat isn't kept.</div>`;
  return `<div class="lpg lpg-rec">${gone}`
    + `<div class="lpg-title"><span class="lpg-name">${esc(lpRunName(r))}</span>${lpPill(r)}<span class="grow"></span>${acts}</div>`
    + `<div class="lp-hint lpg-sub">${esc([`started ${r.scheduled ? "on schedule" : "by you"}, ${lpPast(r.created_ms)}`, r.project ? projLabel(r.project) : ""].filter(Boolean).join(" · "))}</div>${l?.summary ? `<div class="lp-sum">${esc(l.summary)}</div>` : ""}`
    + lpPagePart("this", "Its rounds", esc(lpThisWords(r)), `<div class="lb-rds">${(r.rounds || []).map((rd, i, a) => lpRoundLine(r, rd, i === a.length - 1)).join("") || lpNoRounds(r)}</div>${lpSetupLines(r)}${lpOldBooks(r)}`)
    + `<section class="lpg-part" data-lp-part="record"><div class="lp-run lpg-run-rec">${lpRunDetails(r, true)}</div></section></div>`;
}
/** What the left shows for lead `sid` (or a gone run's key): a round's page, The loop page, or the run's record. */
function lpPageHtml(sid, r) {
  const p = lpPage?.sid === sid ? lpPage : null;
  if (p?.round) return lpRoundPage(r, p.round);
  return p ? lpLoopPage(r) : lpRecordPage(r);
}
/** The key a run's record has: `run:<its id>` (a loop may run many times in one session, so never the session's). */
const lpRecordKey = (r) => `run:${r.id}`;
/** The page on the left of lead `sid`'s crew page (addOn.crewPageLeft): { key, html }, or null for the lead's chat. A
 *  run whose lead is gone always has its record there. */
function lpLeft(sid) {
  const r = lpCrewRun(sid);
  if (!r) return null;
  const p = lpPage?.sid === sid ? lpPage : null;
  if (!p && sessionOf(sid)) return null;
  return { key: `lp:${r.id}:${p?.round ? `round${p.round}` : p ? "loop" : "record"}`, html: lpPageHtml(sid, r) };
}
/** Open The loop page at `part`, or round `round`'s page, on the left of the crew page open now. */
function lpPageGo(part, round = 0) {
  if (!crewPageSid || !lpCrewRun(crewPageSid)) return;
  lpPage = { sid: crewPageSid, part: part || "", round: round || 0 };
  renderMain();
  // Drawn: its part at the top of the page's scroll (a round's page, and the rules, open at their top).
  const el = part && part !== "rules" && !round && document.querySelector(`.lpg [data-lp-part="${part}"]`);
  if (el) el.scrollIntoView({ block: "start" });
  else document.querySelector(".lpg")?.scrollIntoView({ block: "start" });
}
/** Back to the lead's chat (or, on a run's record, its record). True when a page was open. */
function lpPageClose() {
  if (!lpPage) return false;
  lpPage = null;
  lpRuleEdit = null;
  renderMain();
  return true;
}
/** Esc on the crew page (addOn.crewPageEsc), one step: a note or a rule being edited is left, its words dropped; then
 *  a page on the left goes back to the lead's chat. True when it took the key. */
function lpCrewEsc(sid) {
  if (lpNoteEdit) { lpNoteEdit = null; renderMain(); return true; }
  if (lpRuleEdit) { lpRuleEdit = null; renderMain(); return true; }
  return lpPage?.sid === sid ? lpPageClose() : false;
}
/** The run's record open now becomes its lead's page once the window knows that session and the run is the one it
 *  leads (pressed Start: its session reaches the window after the run does), within the same view, its Back the same.
 *  Asked after each new state (addOn.stateChanged) and each new list of runs. */
function lpRecordLive() {
  const r = String(crewPageSid || "").startsWith("run:") && lpCrewRun(crewPageSid);
  if (!r || !sessionOf(r.session_id) || lpCrewRun(r.session_id)?.id !== r.id) return;
  lpPage = null; lpRuleEdit = null; lpNoteEdit = null;
  addOn.openCrewPage(r.session_id, { from: crewPageFrom, back: crewPageBack });
}
/** A run whose lead is gone, for its record's page (addOn.crewPageRecord): its crew by name for the list, or null when
 *  `key` is no such run. */
function lpRecordOf(key) {
  const r = lpCrewRun(key);
  if (!r || sessionOf(key)) return null;
  const mates = (r.mates || []).map((m) => `<div class="lp-rec-mate"><b>${esc(m.name)}</b><span>${crewCode(m.what || "")}</span>${m.files?.length ? `<code>${esc(m.files.join(" "))}</code>` : ""}</div>`).join("");
  return { mates: `<div class="lp-rec-crew"><div class="mt-grp">The crew · ${(r.mates || []).length}</div>${mates || `<div class="lp-hint">Its lead worked alone.</div>`}</div>` };
}

/** A rule saved to the loop (its next run gets it), or On green switched. */
async function lpRuleSave(id, key, text) {
  try {
    await invoke("loop_rules", { id, key, text });
    if (lpRuleEdit?.id === id && lpRuleEdit.key === key) lpRuleEdit = null;
    toast(lpLiveRun(id) ? "Saved: it applies from the next run" : "Saved");
  } catch (e) { toast(`Couldn't save it: ${e}`); }
  loopsRead();
}
/** The note being edited or added, kept (or a new one); empty words keep nothing. */
async function lpNoteSave() {
  const e = lpNoteEdit;
  if (!e?.text.trim()) return;
  try {
    await invoke("loop_note", { loopId: e.loop, id: e.id || null, text: e.text.trim() });
    if (lpNoteEdit === e) lpNoteEdit = null;
  } catch (x) { toast(`Couldn't keep it: ${x}`); }
  loopsRead();
}
document.addEventListener("input", (e) => {
  if (e.target.dataset?.lpRuleText && lpRuleEdit) {
    lpRuleEdit.text = e.target.value;
    // Its count, as typed (the box itself isn't drawn again).
    const n = document.querySelector("[data-lp-rule-count]");
    if (n) n.textContent = `${e.target.value.length} of ${LP_RULE_MAX}`;
  } else if (e.target.dataset?.lpNoteText && lpNoteEdit) lpNoteEdit.text = e.target.value;
});
// In a note's box Enter keeps it; Esc in a note's or a rule's box leaves the edit, its words dropped (as Cancel).
document.addEventListener("keydown", (e) => {
  const note = e.target.dataset?.lpNoteText, rule = e.target.dataset?.lpRuleText;
  if ((!note && !rule) || e.isComposing) return;
  if (note && e.key === "Enter") { e.preventDefault(); lpNoteSave(); }
  else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); if (note) lpNoteEdit = null; else lpRuleEdit = null; renderMain(); }
});
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  // The block's parts, a round, N more ›, Rules ›: The loop page (or the round's) on the left; ‹ back to the chat.
  const round = on("[data-lp-round]");
  if (round && crewPageSid) return lpPageGo("", Number(round.dataset.lpRound));
  const page = on("[data-lp-page]");
  if (page && crewPageSid) return lpPageGo(page.dataset.lpPage);
  if (on("[data-lp-page-close]")) return lpPageClose();
  const fold = on("[data-lp-fold]");
  if (fold) {
    lpFolds[fold.dataset.lpFold] = fold.getAttribute("aria-expanded") === "true";
    try { localStorage.setItem(LP_FOLD_KEY, JSON.stringify(lpFolds)); } catch {}
    return renderMain();
  }
  const rule = on("[data-lp-rule]");
  if (rule) {
    const [id, key] = rule.dataset.lpRule.split("|"), l = (loopsList || []).find((x) => x.id === id);
    const r = lpCrewRun(crewPageSid) || {};
    // Its own words as they are; the words its settings say, without their code marks.
    const said = l?.[key] || String((lpRulesOf(l, r).find(([k]) => k === key) || [])[2] || "").replace(/`/g, "");
    lpRuleEdit = { id, key, text: said };
    renderMain();
    const ta = document.querySelector("[data-lp-rule-text]");
    if (ta) { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }
    return;
  }
  if (on("[data-lp-rule-save]") && lpRuleEdit) return lpRuleSave(lpRuleEdit.id, lpRuleEdit.key, lpRuleToSave(lpRuleEdit));
  if (on("[data-lp-rule-cancel]")) { lpRuleEdit = null; return renderMain(); }
  const green = on("[data-lp-green]");
  if (green) { const [id, v] = green.dataset.lpGreen.split("|"); return (loopsList || []).find((x) => x.id === id)?.on_green === v ? undefined : lpRuleSave(id, "on_green", v); }
  const mark = on("[data-lp-band-run]");
  if (mark) {
    const x = (loopRuns || []).find((y) => y.id === mark.dataset.lpBandRun);
    if (!x) return;
    return lpGoto(x.id);
  }
  const note = on("[data-lp-note]");
  if (note) {
    const [loop, id] = note.dataset.lpNote.split("|");
    lpNoteEdit = { loop, id, text: (loopsList || []).find((x) => x.id === loop)?.notes?.find((n) => n.id === id)?.text || "" };
    renderMain();
    return document.querySelector("[data-lp-note-text]")?.focus();
  }
  const add = on("[data-lp-note-add]");
  if (add) { lpNoteEdit = { loop: add.dataset.lpNoteAdd, id: "", text: "" }; renderMain(); return document.querySelector("[data-lp-note-text]")?.focus(); }
  if (on("[data-lp-note-save]")) return lpNoteSave();
  if (on("[data-lp-note-cancel]")) { lpNoteEdit = null; return renderMain(); }
  const del = on("[data-lp-note-del]");
  if (del) {
    const [loopId, id] = del.dataset.lpNoteDel.split("|");
    return invoke("loop_note_del", { loopId, id }).catch((x) => toast(`Couldn't remove it: ${x}`)).finally(loopsRead);
  }
});

// ---------- typing and clicking ----------
document.addEventListener("change", (e) => { if (e.target.dataset?.lpAskDir) lpAskDir = e.target.value; });
document.addEventListener("input", (e) => {
  if (e.target.dataset?.lpFix && lpFix) { lpFix.text = e.target.value; return; }
  if (e.target.dataset?.lpChangeText && lpChange) { lpChange.text = e.target.value; return; }
  if (e.target.dataset?.lpRaiseTo) { lpRaise = e.target.value; return; }
  if (e.target.dataset?.lpBranch && lpBranch) { lpBranch.name = e.target.value; return; }
  if (e.target.dataset?.lpAnswer) { lpAnswer = { id: e.target.dataset.lpAnswer, text: e.target.value }; return; }
  if (e.target.dataset?.lpCheckUse) { lpCheckEdit = { id: e.target.dataset.lpCheckUse, text: e.target.value }; return; }
  // A text box that grows with what's typed (the goal, done when).
  if (e.target.classList?.contains("lp-grow")) { e.target.style.height = "auto"; e.target.style.height = `${e.target.scrollHeight}px`; }
  const mate = e.target.dataset?.lpMate;
  if (mate && lp) { const [i, k] = mate.split(":"); lp.mates[Number(i)][k] = e.target.value; return; }
  const k = e.target.dataset?.lp;
  if (!k || !lp || k === "project" || k === "session" || k === "day") return;
  const before = lp.tried ? Object.keys(lpProblems(lp)).join() : "";
  lp[k] = e.target.value;
  if (k === "check") lp.pickedCheck = true;
  if (k === "cwd") lp.cwdTyped = true;
  // Once Save was pressed the problems follow what's typed: drawn again only when they change.
  if (lp.tried && Object.keys(lpProblems(lp)).join() !== before) renderMain();
});
document.addEventListener("change", (e) => {
  const k = e.target.dataset?.lp;
  if (!lp || (k !== "project" && k !== "session" && k !== "day")) return;
  lp[k] = e.target.value;
  if (k === "project") { lp.session = ""; if (!lp.cwdTyped) lp.cwd = ""; lpFind(); }
  renderMain();
});
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  // The Loops tab is the way back to Loops' own page: a crew page opened within it closes.
  if (on("[data-view]")?.dataset.view === "loops") { if (addOn.closeCrewPage?.("loops")) renderMain(); lpLookedNow(); return loopsRead(); }
  if (on("[data-lp-new]")) return lpOpen();
  if (on("[data-lp-ask-open]")) { e.stopPropagation(); return lpAskOpen(); }
  if (on("[data-lp-ask-go]")) return lpAskGo();
  const starter = on("[data-lp-ask-start]");
  if (starter) {
    const t = LP_STARTERS[Number(starter.dataset.lpAskStart)]?.[2] || "";
    draft("lp-ask").text = t; renderMain();
    const box = document.querySelector('textarea[data-text="lp-ask"]');
    if (box) { box.focus(); box.setSelectionRange(t.length, t.length); }
    return;
  }
  const askDrop = on("[data-lp-ask-drop]");
  if (askDrop) { const i = lpDraftChats.findIndex((a) => a.sid === askDrop.dataset.lpAskDrop); if (i >= 0) { lpDraftChats.splice(i, 1); lpDraftChatsKeep(); } lpPick(null); return renderMain(); }
  const tpl = on("[data-lp-tpl]");
  if (tpl) return lpOpen(lpTemplates?.[Number(tpl.dataset.lpTpl)] || null);
  const draft = on("[data-lp-draft]");
  if (draft) return lpDraft(draft.dataset.lpDraft);
  const go = on("[data-lp-goto]");
  if (go) return lpGoto(go.dataset.lpGoto);
  const when = on("[data-lp-crew-when]");
  if (when) { const [sid, v] = when.dataset.lpCrewWhen.split("|"); return lpCrewWhenPick(sid, v); }
  const loopPage = on("[data-lp-loop]");
  // A loop's own page in Loops (from its card, or About this loop on a run's record).
  if (loopPage) { addOn.closeCrewPage?.(); lp = null; view = "loops"; lpPick(loopPage.dataset.lpLoop); return renderMain(); }
  if (on("[data-lp-mate-add]") && lp) { lp.mates.push({ name: "", what: "", files: "" }); return renderMain(); }
  const mateX = on("[data-lp-mate-x]");
  if (mateX && lp) { lp.mates.splice(Number(mateX.dataset.lpMateX), 1); return renderMain(); }
  const brOpen = on("[data-lp-branch-open]");
  if (brOpen) { const r = (loopRuns || []).find((x) => x.id === brOpen.dataset.lpBranchOpen); lpBranch = { id: r.id, name: lpBranchName(r) }; renderMain(); return document.getElementById("lp-branch")?.focus(); }
  if (on("[data-lp-branch-close]")) { lpBranch = null; return renderMain(); }
  const edit = on("[data-lp-edit]");
  if (edit) return lpEdit(edit.dataset.lpEdit);
  const choose = on("[data-lp-choose]");
  if (choose) return lpChooseFolder(choose.dataset.lpChoose);
  if (on("[data-lp-cwd-pick]") && lp) {
    const f = lp;
    return lpPickFolder(`Choose the folder for ${f.project || "this loop"}`).then((d) => { if (d && lp === f) { f.cwd = d; f.cwdTyped = true; renderMain(); } });
  }
  const sched = on("[data-lp-sched]");
  if (sched) return lpPauseSchedule(sched.dataset.lpSched);
  if (on("[data-lp-close]")) { if (lp?.pop) return lpPopClose(); lp = null; return renderMain(); }
  if (on("[data-lp-save]")) return lpSave();
  const set = on("[data-lp-set]");
  if (set && lp) { const [k, v] = set.dataset.lpSet.split(":"); lp[k] = v; return renderMain(); }
  const pick = on("[data-lp-pick]");
  if (pick && lp) { lp.check = pick.dataset.lpPick; lp.pickedCheck = true; return renderMain(); }
  const start = on("[data-lp-start]");
  if (start) return lpStart(start.dataset.lpStart);
  const tab = on("[data-lpv-tab]");
  if (tab) { lpTab = tab.dataset.lpvTab; return renderMain(); }
  const stab = on("[data-lpv-stab]");
  if (stab) { lpvSTab.set(stab.dataset.sid, stab.dataset.lpvStab); return renderMain(); }
  const goto = on("[data-lpv-goto]");
  if (goto) { lpTab = goto.dataset.lpvGoto; return renderMain(); }
  const brief = on("[data-lpv-brief]");
  if (brief) { const k = brief.dataset.lpvBrief; lpvBriefOpen.has(k) ? lpvBriefOpen.delete(k) : lpvBriefOpen.add(k); return renderMain(); }
  const sent = on("[data-lpv-sent]");
  if (sent) { const k = sent.dataset.lpvSent; lpvSentOpen.has(k) ? lpvSentOpen.delete(k) : lpvSentOpen.add(k); return renderMain(); }
  const runPick = on("[data-lpv-run]");
  if (runPick) { lpRunPick = runPick.dataset.lpvRun; lpFix = null; lpChange = null; lpBranch = null; return renderMain(); }
  // Read on the lead's words: its chat on the board, the reply open in the reader.
  const read = on("[data-lpv-read]");
  if (read) { const k = read.dataset.lpvRead, sid = k.slice(0, k.lastIndexOf(":")); view = "board"; setActive(null, sid); return openReader(sid, k); }
  // Open chat › on a run's record: its lead's session's chat, on the board.
  const chat = on("[data-lp-chat]");
  if (chat) { addOn.closeCrewPage?.(); view = "board"; return setActive(null, chat.dataset.lpChat); }
  const diff = on("[data-lp-diff]");
  if (diff) return lpShowFile(diff.dataset.lpDiff);
  const file = on("[data-lp-file]");
  if (file) return lpShowFile(file.dataset.lpFile, file.dataset.lpPath ?? (loopRuns || []).find((x) => x.id === file.dataset.lpFile)?.changes?.files?.[+file.dataset.lpN]?.path ?? "");
  const filesAll = on("[data-lp-files-all]");
  if (filesAll) { lpvFilesAll.add(filesAll.dataset.lpFilesAll); return renderMain(); }
  const fixOpen = on("[data-lp-fix-open]");
  if (fixOpen) { lpFix = { id: fixOpen.dataset.lpFixOpen, text: "" }; renderMain(); return document.getElementById("lp-fix")?.focus(); }
  if (on("[data-lp-fix-close]")) { lpFix = null; return renderMain(); }
  const disc = on("[data-lp-disc]");
  if (disc) { lpDiscArm = disc.dataset.lpDisc; return renderMain(); }
  const checkEdit = on("[data-lp-check-edit]");
  if (checkEdit) { const r = (loopRuns || []).find((x) => x.id === checkEdit.dataset.lpCheckEdit); lpCheckEdit = { id: r.id, text: r.proposed || "" }; renderMain(); return document.getElementById("lp-check-use")?.focus(); }
  const act = on("[data-lp-act]");
  if (act) return lpAct(act.dataset.lpId, act.dataset.lpAct, act.dataset.lpChatAfter);
  const del = on("[data-lp-del]");
  // A row in the list, or a line in the night's summary: that loop's page in the middle (the row lights in place).
  const sel = !del && on("[data-lp-sel]");
  if (sel) { if (lpPicked !== sel.dataset.lpSel) lpPick(sel.dataset.lpSel); return renderMain(); }
  if (!del) return;
  const id = del.dataset.lpDel;
  if (lpDelArm !== id) { lpDelArm = id; return renderMain(); }
  lpDelArm = null;
  invoke("loop_delete", { id }).then(() => { toast("Deleted the loop"); loopsRead(); }).catch((x) => toast(`Couldn't delete it: ${x}`));
});
// Decisions it made: fold, Change (its box), Keep.
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  const decs = on("[data-lp-decs]");
  if (decs) { lpDecOpen = lpDecOpen === decs.dataset.lpDecs ? null : decs.dataset.lpDecs; return renderMain(); }
  const change = on("[data-lp-change]");
  if (change) { lpChange = { id: change.dataset.lpId, did: change.dataset.lpChange, text: "" }; renderMain(); return document.getElementById("lp-change")?.focus(); }
  if (on("[data-lp-change-close]")) { lpChange = null; return renderMain(); }
  const decide = on("[data-lp-decide]");
  if (decide) return lpDecide(decide.dataset.lpId, decide.dataset.lpDid, decide.dataset.lpDecide);
});

// ---------- into the window (core/addon.js addOn) ----------
// The Loops tab after Board (just its name, no count: #950); a run's chip on its lead's card; runs that wait on you
// in Waiting and in the waiting chip (G17); the loop card atop its lead's chat (C8); ⋯ → Make this a loop…; a chip's
// click opens the loop, not the session; a loop drafted in a reply as a card after it; and the runs read at boot.
addOn.views.push({ id: "loops", label: () => "Loops", html: () => loopsView() });
// The lead's chat in Loops is the shared chat (lpvChat): its earlier messages load there, and its steps and what it
// writes mid-turn come in live, as in any chat.
addOn.shownChatSid = () => (view === "loops" && lpvChatSid && sessionOf(lpvChatSid) ? lpvChatSid : null);
/** Whether session `sid` leads (or led) a loop's run. */
const lpLeads = (sid) => !!sid && (loopRuns || []).some((r) => r.session_id === sid);
/** A loop's lead: the loop icon before its name, and the old "loop: " its name was saved with left off. */
addOn.name = (sid, name) => (lpLeads(sid) ? name.replace(/^loop:\s*/i, "") : name);
addOn.nameMark = (sid) => (lpLeads(sid) ? lpMarkIc() : "");
// A loop's lead found with ⌘K on Loops: its loop picked there, on that run (any other session: the pop-up over Loops).
addOn.openFound = (sid) => { const r = (loopRuns || []).find((x) => x.session_id === sid); if (!r) return false; lpGoto(r.id); return true; };
/** ⌘K on Loops (#316): its loops (by name, what it's for, its instructions, its project), the ones needing you first,
 *  and only the loops' own sessions. */
addOn.findHere = (q) => {
  if (view !== "loops") return null;
  const order = ["needs", "live", "sched", "ran", "new"];
  const hay = (e) => [e.name, e.loop?.summary, e.loop?.goal || e.r?.goal, e.project ? projLabel(e.project) : ""].join(" ").toLowerCase();
  const es = lpEntries().map((e) => ({ e, s: !q ? 0 : nameScore(e.name, q) ?? (q.split(/\s+/).every((w) => hay(e).includes(w)) ? 5 : null) }))
    .filter((x) => x.s !== null).sort((a, b) => a.s - b.s || order.indexOf(lpGroupOf(a.e)) - order.indexOf(lpGroupOf(b.e))).slice(0, q ? 20 : 8);
  return {
    title: "Loops", sessions: "Their sessions", place: "in Loops", ask: "Find a loop, its session, or anything said in one…",
    sids: new Set((loopRuns || []).map((r) => r.session_id).filter(Boolean)),
    rows: es.map(({ e }) => ({
      html: `${lpIcon(14, !!e.r && LP_ACTIVE.includes(e.r.status))}<span class="lv-name">${esc(e.name)}</span><span class="sx-branch">${esc(lpRowWords(e))}</span>`,
      open: () => { if (e.r) return lpGoto(e.r.id); addOn.closeCrewPage?.(); lp = null; view = "loops"; lpPick(e.key); },
    })),
  };
};
addOn.cardLine = lpChip;
addOn.waiting = lpWaitingRows;
addOn.waitingChips = () => lpWaitingChips().map((x) => ({ ...x, shown: () => view === "loops" && !lp && !!lpPicked && lpEntries().find((e) => e.key === lpPicked)?.runs.some((r) => r.id === x.loop), open: () => lpGoto(x.loop) }));
/** A notification clicked (core/addon.js addOn.openNotice), in Loops (#317): one a loop posted ("loop:<run>",
 *  "loop-spend:<run>": that run; "loop-sched:<loop>": that loop), or a card of a session leading a run that's under way
 *  or waits on you (that run). Anything else stays the window's. */
addOn.openNotice = (id, sid) => {
  const m = /^loop(-spend|-sched)?:(.+)$/.exec(String(id || ""));
  if (m?.[1] === "-sched") {
    addOn.closeCrewPage?.();
    lp = null; view = "loops";
    if ((loopsList || []).some((l) => l.id === m[2])) lpPick(m[2]);
    renderMain();
    return true;
  }
  const r = m ? (loopRuns || []).find((x) => x.id === m[2]) : sid ? (loopRuns || []).find((x) => x.session_id === sid && (lpLive(x) || lpNeeds(x))) : null;
  if (!r) return false;
  lpGoto(r.id);
  return true;
};
addOn.chatTop = lpChatCard;
addOn.chatMenu = lpMenuItem;
// A rule as app/delegate.js walks them (that file, with its `rule`, loads after this one).
addOn.clicks.push((t) => { const g = t.closest("[data-lp-goto]"); if (!g) return false; lpGoto(g.dataset.lpGoto); return true; });
// A loop drafted in a reply: its block out of the text, its card after it, and the card's buttons.
addOn.reply = lpReply;
/** A reply's text without its cue-loop block, for what reads it out or sends it on (Listen, Read, Send to…): no card,
 *  nothing kept, nothing asked. */
addOn.plain = (text) => lpDraftStrip(text).text;
/** Not now on draft `d` (#977), from its button `b`: the card fades (0.18s), then folds shut, its margins and borders
 *  too (0.18s, the design's short motion), and only then is put away, so the chat below slides up rather than jumps
 *  and a chat at its end eases down by the card's height. At once under reduced motion; a second click meanwhile does
 *  nothing. */
function lpDraftFold(b, d) {
  const done = () => { if (!d.hidden) lpDraftPutAway(d); renderMain(); };
  const el = b.closest(".lp-rec");
  if (!el || matchMedia("(prefers-reduced-motion: reduce)").matches) return done();
  if (el.dataset.folding) return;
  el.dataset.folding = "1";
  const cs = getComputedStyle(el), h = `${el.offsetHeight}px`;
  const open = { height: h, marginTop: cs.marginTop, marginBottom: cs.marginBottom, borderTopWidth: cs.borderTopWidth, borderBottomWidth: cs.borderBottomWidth };
  const shut = { height: "0px", marginTop: "0px", marginBottom: "0px", borderTopWidth: "0px", borderBottomWidth: "0px" };
  el.style.overflow = "hidden";
  el.style.pointerEvents = "none";
  el.animate([{ ...open, opacity: 1, offset: 0 }, { ...open, opacity: 0, offset: 0.5 }, { ...shut, opacity: 0, offset: 1 }],
    { duration: 360, easing: "cubic-bezier(.3,0,.2,1)", fill: "forwards" }).finished.then(done, done);
}
addOn.clicks.push((t) => {
  const show = t.closest("[data-lp-show]");
  if (show) { const k = show.dataset.lpShow; if (lpShown.has(k)) lpShown.delete(k); else lpShown.add(k); renderMain(); return true; }
  const pop = t.closest("[data-lp-pop]");
  if (pop) { const [kind, id, sid] = pop.dataset.lpPop.split("|"); if (kind === "run") lpPopRun(id, sid); return true; }
  const b = t.closest("[data-lp-dstart], [data-lp-dcheck], [data-lp-dedit], [data-lp-dhide], [data-lp-dmore]");
  const d = b && lpDraftById.get(b.dataset.lpDstart || b.dataset.lpDcheck || b.dataset.lpDedit || b.dataset.lpDhide || b.dataset.lpDmore);
  if (!d) return false;
  if (b.dataset.lpDstart) lpDraftStart(d);
  else if (b.dataset.lpDcheck) lpDraftCheck(d);
  else if (b.dataset.lpDmore) { d.open = !d.open; renderMain(); }
  else if (b.dataset.lpDedit) lpDraftEdit(d);
  else lpDraftFold(b, d);
  return true;
});
// A lead's crew page: a crew's When under its goal; a loop's lead, its run on top, its band under it (rules, runs, this
// run's rounds, its notes, its limits), its gates in Needs you and its decisions in the lead's stream.
addOn.crewPageHead = lpCrewHead;
addOn.crewPageBand = lpCrewBand;
addOn.crewPageRows = lpCrewRows;
addOn.crewPageGoal = lpCrewGoal;
addOn.crewPageNeeds = lpCrewNeeds;
addOn.crewPageDecided = lpCrewDecided;
// Its pages on the left (The loop page, a round's page, a gone run's record), its step in Esc, and a run whose lead is
// gone opened as its record.
addOn.crewPageLeft = lpLeft;
addOn.crewPageEsc = lpCrewEsc;
addOn.crewPageLeftClose = (sid) => (lpPage?.sid === sid ? lpPageClose() : false);
addOn.crewPageRecord = lpRecordOf;
// A new state from Cue (core/addon.js addOn.stateChanged, where the window has it): a run's record whose session it now
// knows becomes its lead's page, and a schedule picked just after you answered its lead goes to it.
addOn.stateChanged = () => { lpRecordLive(); lpCrewSendHeld(); };
// The crew page opened, closed or went to another lead (core/addon.js addOn.crewPageChanged): a pick held on it is dropped,
// even if you come back to the same lead before Cue's next state.
addOn.crewPageChanged = () => { for (const sid of [...lpCrewHeld.keys()]) lpCrewDrop(sid, true); };
addOn.boot = loopsListen;

// ---------- a loop in its chat: Cue's round messages, its lead, its box (row F) ----------
/** Cue's messages to a loop's lead, by their words (src-tauri/src/hub/loops: runner.rs, loop_decisions.rs): (match) => { head, rest
 *  (html), out (the check's output, when it has one) }. Each shows as one thin line in the chat, never your bubble. */
const lpCode = (c) => `<code>${esc(c)}</code>`;
const lpRoundOf = (m) => `Round ${m[1]} of ${m[2]}`;
const LP_CUE = [
  [/\n\nThis is a loop Cue runs\. Before any work, Cue needs a shell command it can run in [^\n]+ that tells when this is done \(exit 0: done\)\. Cue runs it in that folder,/, () => ({ head: "⟳ Loop started", rest: "its lead proposes a check first" })],
  [/\n\nThis is a loop Cue runs, up to \d+ rounds?\. When you end your turn, Cue runs `([^`\n]+)` in [^\n]+ itself[^\n]*?\. If it fails, you get its output as the next round\. Work until you think it passes, then end your turn\. Don't commit,/, (m) => ({ head: "⟳ Loop started", rest: `done when ${lpCode(m[1])} passes` })],
  [/\n\nThis is a loop Cue runs, up to \d+ rounds?\. When you end your turn, Cue's reviewer reads what you changed and judges whether it's done: ([^\n]*?)\. If it isn't, you get what's missing as the next round\. Work until you think it's done, then end your turn\. Don't commit,/, (m) => ({ head: "⟳ Loop started", rest: `done when the reviewer says ${esc(m[1])}` })],
  [/^Round (\d+) of (\d+): `[^`\n]+` failed \(([^)]*)\)\. The end of its output:\n\n```\n([^]*?)\n```/, (m) => {
    const c = /(\d+) failing, (\d+) passing/.exec(m[3]);
    return { head: `${lpRoundOf(m)} started`, rest: c ? `check failed, ${c[2]} of ${Number(c[1]) + Number(c[2])} pass` : "check failed", out: m[4] };
  }],
  [/^Round (\d+) of (\d+): `[^`\n]+` failed/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: "check failed" })],
  [/^Round (\d+) of (\d+), with these notes from me:/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: "with your notes" })],
  [/^Round (\d+) of (\d+): `[^`\n]+` passes, but the reviewer found (\d+) blocking/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: `check passes, the reviewer found ${m[3]} blocking` })],
  [/^Round (\d+) of (\d+): the reviewer found (\d+) blocking/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: `the reviewer found ${m[3]} blocking` })],
  [/^Round (\d+) of (\d+): `[^`\n]+` passes\./, (m) => ({ head: lpRoundOf(m), rest: "check passes" })],
  [/^Round (\d+) of (\d+): it's done/, (m) => ({ head: lpRoundOf(m), rest: "the reviewer says it's done" })],
  [/^The user answered your decisions?:[^]*?Carry on with round (\d+) of (\d+)/, (m) => ({ head: "Decision answered", rest: `carry on with round ${m[1]} of ${m[2]}` })],
  [/^The usage limit has reset\. Carry on with round (\d+) of (\d+)/, (m) => ({ head: "Usage limit reset", rest: `carry on with round ${m[1]} of ${m[2]}` })],
  [/^Cue restarted during round (\d+) of (\d+)\./, (m) => ({ head: "Cue restarted", rest: `during round ${m[1]} of ${m[2]}` })],
  [/^(?:`[^`\n]+` passes|It's done \([^\n]*\))\. Commit the changes this loop made on (\S+?) now: one commit, its message from the goal/, (m) => ({ head: "Passed", rest: `commit on ${lpCode(m[1])}` })],
];
/** Cue's loop message in `text`, as its line's parts; null for any other text. */
function lpCueOf(text) {
  // As Cue's own cueMsgOf reads it: its <desk> block dropped, a teammate's "For your teammate X: " taken off.
  const t = cueMate(deskSaid(String(text ?? "")).trim())[1];
  for (const [re, f] of LP_CUE) { const m = re.exec(t); if (m) return f(m); }
  return null;
}
/** The thin line: rules either side, its head bold, Output and What Cue sent unfolding the full text under it. */
function lpRline(c, key, e, m = null) {
  const sent = `${key}:sent`, out = `${key}:out`;
  const lk = (k, label) => `<button class="lp-rl-lk" data-ask-open="${esc(k)}" aria-expanded="${openAsks.has(k)}">${label}</button>`;
  const words = [`<b>${esc(c.head)}</b>`, c.rest, c.out ? lk(out, "Output") : "", lk(sent, "What Cue sent")].filter(Boolean).join(" · ");
  // Not gone yet (sending, held, queued) or failed: its state under it, as under any message (msgLine).
  const st = m && m.st !== "delivered" ? msgLine(m) : "";
  return `<div class="lp-rline${st ? ` ${m.st}` : ""}" data-at="${e.at_ms || ""}"><div class="lp-rl"><span class="lp-rl-t">${words}</span></div>${c.out && openAsks.has(out) ? `<pre class="lp-rl-full lp-out">${esc(c.out)}</pre>` : ""}${openAsks.has(sent) ? `<div class="lp-rl-full">${esc(deskSaid(String(e.text ?? "")).trim())}</div>` : ""}${st}</div>`;
}
// Cue's own messages (desk/cue_said.js): a loop's take the thin line in the chat, and a plain line wherever one line
// shows (the Inbox, a card's "Working on").
if (typeof cueMsgHtml === "function") {
  const cueMsgOwn = cueMsgHtml;
  cueMsgHtml = (e, s, key, m = null) => {
    const c = lpCueOf(e?.text);
    return c ? lpRline(c, key, e, m) : cueMsgOwn(e, s, key, m);
  };
}
if (typeof CUE_MSGS !== "undefined") {
  const plain = (h) => h.replace(/<[^>]+>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
  for (const [re, f] of LP_CUE) CUE_MSGS.push([re, (m) => { const c = f(m); return c && { verb: "Told", what: `${c.head.replace(/^⟳ /, "")} · ${plain(c.rest)}` }; }, "Loop"]);
}
// A loop's lead: its replies since the run started say "Its lead" over them.
if (typeof chatAgentHtml === "function") {
  const agentOwn = chatAgentHtml;
  chatAgentHtml = (c, e, n) => {
    const html = agentOwn(c, e, n), sid = c?.sid || c?.s?.session_id;
    const led = sid && (loopRuns || []).some((r) => r.session_id === sid && e.at_ms >= r.created_ms && (!r.ended_ms || e.at_ms <= r.ended_ms));
    return led ? html.replace(/<span class="mg-who">[^<]*<\/span>/, '<span class="mg-who">Its lead</span>') : html;
  };
}
// A loop's chat box: what's typed goes to its lead now.
if (typeof box === "function") {
  const boxOwn = box;
  // Only the chat's own box (chat/pane.js: Send / Queue to the session), not a waiting card's or a parked chat's.
  box = (key, placeholder, label, sendAttrs, ...rest) => boxOwn(key, typeof key === "string" && key.startsWith("s:") && /data-act="send-to"/.test(sendAttrs || "") && lpRunOf(key.slice(2)) ? "Tell the loop… goes to its lead now" : placeholder, label, sendAttrs, ...rest);
}
// ---------- a loop from any session's box (#952, option B on #951) ----------
// A Loop chip by the quick phrases of a session's box (the Board's, a session's on the Desk) turns the box into a loop
// prompt: you say what it should do in words; Done when, Up to, Spend and Runs sit under it as chips Cue fills and you
// can change; Send becomes Start loop, and Cancel puts the box back. Start loop saves the loop and starts it in that
// session (a scheduled one is saved and runs at its time, each run in a new session). No draft card round trip.

/** Boxes in loop mode, by box key: { check (the command, "" for none), judge (no command: the reviewer judges), picked
 *  (you chose Done when), rounds, spend, runs ("" now, or a schedule's every), found (the checks its folder suggests),
 *  starting }. */
const lpBox = new Map();
const LP_BOX_ROUNDS = [1, 2, 3, 5, 8, 10], LP_BOX_SPEND = [2, 5, 10, 20, 50];
const LP_BOX_RUNS = [["", "once, now"], ["daily", "daily 02:00"], ["weekly", "weekly, Mon 02:00"], ["head", "on each commit"]];
/** The session box `key` writes to ("" when it isn't a session's). */
function lpBoxSid(key) {
  try { return (typeof deskBoxSid === "function" && deskBoxSid(key)) || (typeof sidOfKey === "function" && sidOfKey(key)) || ""; } catch { return ""; }
}
/** Whether session `sid` can run a loop from its box: a Claude session Cue hosts on this Mac, with no loop running in
 *  it, that doesn't run a Desk (Make this a loop…'s rule, lpMenuItem). */
function lpBoxCan(sid) {
  const s = sid && sessionOf(sid);
  return !!s && s.harness === "claude" && !!s.hosted && !s.machine && !lpRunOf(sid) && !(state.desk?.projects || []).some((d) => d.lead?.sid === sid);
}
const lpBoxChip = (key, on) => `<button class="qp lpb-chip${on ? " on" : ""}" data-lpb="${esc(key)}" aria-pressed="${on}">${lpIcon(12)}<span>Loop</span></button>`;
/** One chip: its name, then its value as a pick (the list laid over the chip, unseen, so the chip is as wide as its value). */
const lpBoxPick = (key, k, name, opts, val) => `<label class="lpb-c"><span class="lpb-k">${name}</span><span class="lpb-v">${esc((opts.find(([v]) => String(v) === String(val)) || opts[0])[1])} ▾</span><select data-lpb-set="${k}" data-key="${esc(key)}" aria-label="${esc(name)}">${opts.map(([v, w]) => `<option value="${esc(String(v))}"${String(v) === String(val) ? " selected" : ""}>${esc(w)}</option>`).join("")}</select></label>`;
/** The loop prompt's row under the text (option B): Done when, Up to, Spend and Runs as chips, then Cancel and Start
 *  loop (Send's place: the box's own Send is hidden while it's a loop prompt). */
function lpBoxRow(key, b, ready) {
  const extra = b.check && !b.found.some((c) => c.cmd === b.check) ? [[b.check, `${b.check} passes`]] : [];
  const checks = [...b.found.map((c) => [c.cmd, `${c.cmd} passes`]), ...extra, ["@judge", "the reviewer says so"], ["@lead", "its lead picks a check"]];
  const done = b.check || (b.judge ? "@judge" : "@lead");
  return `<div class="lpb-row">${lpBoxPick(key, "check", "Done when", checks, done)}`
    + `${lpBoxPick(key, "rounds", "Up to", LP_BOX_ROUNDS.map((n) => [n, lpPlural(n, "round")]), b.rounds)}${lpBoxPick(key, "spend", "Spend", LP_BOX_SPEND.map((n) => [n, `$${n}`]), b.spend)}`
    + `${lpBoxPick(key, "runs", "Runs", LP_BOX_RUNS, b.runs)}<span class="grow"></span><button class="btn small lpb-x" data-lpb-x="${esc(key)}">Cancel</button><button class="btn primary small" data-lpb-start="${esc(key)}"${ready ? "" : " disabled"}>${b.starting ? "Starting…" : "Start loop"}</button></div>`;
}
/** Loop mode on for box `key`: its folder's checks asked for, the first one taken for Done when. */
function lpBoxOn(key) {
  const s = sessionOf(lpBoxSid(key));
  const b = { check: "", judge: false, picked: false, rounds: Math.min(3, LP_ROUNDS), spend: LP_SPEND, runs: "", found: [], starting: false };
  lpBox.set(key, b);
  if (s?.cwd) invoke("loop_checks", { cwd: s.cwd }).then((found) => {
    if (lpBox.get(key) !== b) return;
    b.found = found || [];
    if (!b.picked && !b.check && b.found[0]) b.check = b.found[0].cmd;
    renderMain();
  }).catch(() => {});
  renderMain();
  document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`)?.focus();
}
/** Loop mode off for box `key`: the box as it was, what's typed kept. */
function lpBoxOff(key) {
  lpBox.delete(key);
  renderMain();
}
/** Start loop: the loop saved from the box (its words the goal) and started in its session; a scheduled one saved to
 *  run at its time. The box empties once it has gone. */
async function lpBoxStart(key) {
  const b = lpBox.get(key), sid = lpBoxSid(key), s = sessionOf(sid), text = String(draft(key).text || "").trim();
  if (!b || b.starting) return;
  if (!s || !lpBoxCan(sid)) { lpBoxOff(key); return toast("This session can't run a loop now"); }
  if (!text) return toast("Say what the loop should do first");
  const f = lpFields({}, s.project);
  Object.assign(f, {
    goal: text, check: b.check, judge: !b.check && b.judge, done: b.check ? `\`${b.check}\` passes` : text,
    rounds: String(b.rounds), spend: String(b.spend), every: b.runs, at: "02:00", day: "1", session: b.runs ? "" : sid, cwd: s.cwd || "",
  });
  const bad = Object.values(lpProblems(f));
  if (bad.length) return toast(bad[0]);
  b.starting = true;
  renderMain();
  let saved;
  try { saved = await invoke("loop_save", { l: lpFormLoop(f) }); } catch (e) { b.starting = false; renderMain(); return toast(`Couldn't start it: ${e}`); }
  lpBox.delete(key);
  draft(key).text = "";
  saveDrafts();
  const ta = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  if (ta) ta.value = "";
  loopsList = [saved, ...(loopsList || []).filter((x) => x.id !== saved.id)];
  if (b.runs) { toast(`Saved the loop: it runs ${lpWhen(saved) || "on its schedule"}`); loopsRead(); return renderMain(); }
  return lpStart(saved.id);
}
// Every session's box (box/markup.js boxHtml, the Board's and the Desk's alike): the Loop chip at the end of its quick
// phrases; in loop mode, the loop's row over it and Start loop for Send. Not a box held for an answer, nor one that
// can't take pictures (a parked chat's Resume & send), nor one drawn without quick phrases (chat/compose.js noQuick).
if (typeof boxHtml === "function") {
  const boxHtmlOwn = boxHtml;
  boxHtml = (o) => {
    const top = o?.top || "", quick = top.includes('class="quick"');
    if (o?.look !== "composer" || o.lpOwn || o.noQuick || !o.key || o.held || !o.drop || !(quick || String(o.key).startsWith("s:"))) return boxHtmlOwn(o);
    const sid = lpBoxSid(o.key);
    if (!lpBoxCan(sid)) { lpBox.delete(o.key); return boxHtmlOwn(o); }
    const b = lpBox.get(o.key);
    if (!b) {
      const chip = lpBoxChip(o.key, false);
      const at = top.lastIndexOf("</div>");
      return boxHtmlOwn({ ...o, top: quick && at >= 0 ? `${top.slice(0, at)}${chip}${top.slice(at)}` : `<div class="quick">${chip}</div>${top}` });
    }
    // The quick phrases stay, Loop picked among them; the loop's chips go under the text with Cancel and Start loop.
    const ready = !!String(draft(o.key).text || "").trim() && !b.starting;
    const at = top.lastIndexOf("</div>"), chip = lpBoxChip(o.key, true);
    return boxHtmlOwn({ ...o, top: quick && at >= 0 ? `${top.slice(0, at)}${chip}${top.slice(at)}` : `<div class="quick">${chip}</div>${top}`, cmd: "", clock: "", bang: false, sug: "", nowSid: "", alt: "",
      placeholder: "What should it keep doing? Say it in words.", below: lpBoxRow(o.key, b, ready),
      send: { attrs: `data-lpb-start="${esc(o.key)}" data-lpb-send=""`, label: "Start loop", disabled: !ready } });
  };
}
document.addEventListener("click", (e) => {
  const el = e.target.closest?.("[data-lpb], [data-lpb-x], [data-lpb-start]");
  if (!el) return;
  e.preventDefault(); e.stopImmediatePropagation();
  if (el.dataset.lpbStart != null) return lpBoxStart(el.dataset.lpbStart);
  const key = el.dataset.lpb ?? el.dataset.lpbX;
  if (el.dataset.lpbX != null || lpBox.has(key)) return lpBoxOff(key);
  lpBoxOn(key);
}, true);
document.addEventListener("change", (e) => {
  const k = e.target.dataset?.lpbSet, b = k && lpBox.get(e.target.dataset.key);
  if (!b) return;
  const v = e.target.value;
  if (k === "check") { b.picked = true; b.judge = v === "@judge"; b.check = v.startsWith("@") ? "" : v; }
  else if (k === "runs") b.runs = v;
  else b[k] = Number(v);
  renderMain();
});
// In loop mode, Enter (or ⌘↵) in the box starts the loop instead of sending; Esc puts the box back.
document.addEventListener("keydown", (e) => {
  const key = e.target?.dataset?.text;
  if (!key || !lpBox.has(key) || e.isComposing || e.keyCode === 229) return;
  if (e.key === "Escape") { e.preventDefault(); e.stopImmediatePropagation(); return lpBoxOff(key); }
  if (e.key !== "Enter" || e.shiftKey) return;
  e.preventDefault(); e.stopImmediatePropagation();
  lpBoxStart(key);
}, true);
// Typing in a loop prompt: Start loop wakes once there are words (the box isn't redrawn on each key).
document.addEventListener("input", (e) => {
  const key = e.target?.dataset?.text;
  if (!key || !lpBox.has(key)) return;
  for (const go of e.target.closest(".composer")?.querySelectorAll("[data-lpb-start]") || []) go.disabled = !e.target.value.trim() || lpBox.get(key).starting;
});

// Esc closes the Edit popup (before anything else takes the key).
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !lp?.pop || e.isComposing) return;
  e.preventDefault(); e.stopImmediatePropagation();
  lpPopClose();
}, true);
// Tab stays in the popup while it's open: past its last control to its first, and back.
document.addEventListener("keydown", (e) => {
  if (e.key !== "Tab" || !lp?.pop) return;
  const pop = document.querySelector(".lp-pop");
  const all = pop ? [...pop.querySelectorAll("button, input, select, textarea, [tabindex]")].filter((x) => !x.disabled && x.tabIndex >= 0 && x.offsetParent) : [];
  if (!all.length) return;
  const first = all[0], last = all.at(-1), at = document.activeElement;
  if (!pop.contains(at) || (e.shiftKey ? at === first : at === last)) { e.preventDefault(); (e.shiftKey ? last : first).focus(); }
}, true);
