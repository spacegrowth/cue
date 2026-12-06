/** Loops: a loop's page in the Loops view (its acts, rounds, This loop on the right, the lead's chat in the middle) and loopsView. */
// Split from the old loops.js; loaded after loops/list.js (index.html, mini.html).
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
  const where = l ? lpvLine("Where", `${lpWhen(l) ? "A new session in Cue each run" : l.session_id ? `In ${esc(nameOf(l.session_id, l.project))}` : "A new session in Cue"}${l.cwd ? ` · <span class="lp-mono">${esc(l.cwd)}</span>` : ""}`) : "";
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
    + `${lpvWaitingOn(r)}${last ? `<div class="lpv-meta">Last check: ${esc(last)}</div>` : ""}${why ? `<div class="lpv-meta">${esc(why)}</div>` : ""}${lpvFoundSoFar(r)}</div>`;
}
/** A run at work whose lead waits on a command it runs in the background (#1015, #1001 §8.8): what, and for how
 *  long, so a run that's only waiting is plain to see ("waiting on: cargo test (22 min)"). */
function lpvWaitingOn(r) {
  if (!r || r.status !== "working" || !r.waiting_on) return "";
  const min = r.waiting_ms ? Math.floor(Math.max(0, Date.now() - r.waiting_ms) / 60000) : 0;
  return `<div class="lpv-meta lpv-waiting" data-lpv-waiting>waiting on: ${esc(r.waiting_on)} (${min < 1 ? "under a minute" : `${min} min`})</div>`;
}
/** A run that only reports (#1015, #1001 §8.2): its FOUND lines, kept as its lead writes them, counted ("3 found so
 *  far" while it runs) and listed, worst first (#1061): one short plain line each with how bad it is, and where and
 *  the fix folded under it. */
function lpvFoundSoFar(r) {
  const found = r?.report ? lpvFindings((r.rounds || []).flatMap((rd) => rd.found || [])) : [];
  if (!found.length) return "";
  const head = lpLive(r) ? `${found.length} found so far` : lpPlural(found.length, "problem") + " found";
  return `<div class="lpv-found" data-lpv-found><div class="lpv-meta">${esc(head)}</div>${lpvFoundList(found, LPV_FEW)}</div>`;
}
/** Findings `found` (lpvFinding) as a list, worst first, at most `max` of them: how bad and the short line, where and
 *  the fix folded under it. In Now, and (`cls` lpv-fl-chat) at the chat's own size in a finished report's chat card. */
function lpvFoundList(found, max, cls = "") {
  const rank = (f) => { const i = LPV_SEVS.indexOf(f.sev); return i < 0 ? 3 : i; };
  const li = (f) => {
    const sev = `<span class="lpv-sev ${f.sev || "unrated"}">${f.sev || "unrated"}</span>`;
    const title = `${sev}<span class="lpv-ft">${lpvCode(f.title)}</span>`;
    const k = `${cls}\u0001${f.title}`;
    return f.more.length ? `<li><details class="lpv-fd" data-lpv-fk="${esc(k)}"${lpvFoundOpen.has(k) ? " open" : ""}><summary>${title}</summary><div class="lpv-fm">${f.more.map((m) => `<div>${lpvCode(m[0].toUpperCase() + m.slice(1))}</div>`).join("")}</div></details></li>` : `<li>${title}</li>`;
  };
  const list = [...found].sort((a, b) => rank(a) - rank(b));
  const ul = (fs) => `<ul class="lpv-fl${cls ? ` ${cls}` : ""}">${fs.map(li).join("")}</ul>`;
  // A few, then the rest folded under "N more" (#1061): a long sweep reads as its worst problems first.
  const k = `${cls}\u0001more`, rest = list.length - max;
  return ul(list.slice(0, max)) + (rest > 0 ? `<details class="lpv-fd lpv-fmore" data-lpv-fk="${esc(k)}"${lpvFoundOpen.has(k) ? " open" : ""}><summary><span class="lpv-ft">${rest} more</span></summary>${ul(list.slice(max))}</details>` : "");
}
/** Words with `code` in backticks shown as code, the rest escaped. */
const lpvCode = (t) => esc(t).replace(/`([^`]+)`/g, (_, c) => `<code class="lpv-code">${c}</code>`);
const LPV_SEVS = ["high", "medium", "low"];
/** How many findings show before "N more". */
const LPV_FEW = 5;
/** The findings you opened, by their line: the Now tab is drawn afresh as each new one comes in, and they stay open. */
const lpvFoundOpen = new Set();
document.addEventListener("toggle", (ev) => {
  const d = ev.target;
  if (!(d instanceof HTMLDetailsElement) || !d.matches(".lpv-fd")) return;
  const k = d.getAttribute("data-lpv-fk") || "";
  if (d.open) lpvFoundOpen.add(k); else lpvFoundOpen.delete(k);
}, true);
// The click itself too: "toggle" comes a task later, and a redraw in between (new runs from Cue) drops it with the
// element it was for, so the finding you just opened closed again.
document.addEventListener("click", (ev) => {
  const sm = ev.target instanceof Element ? ev.target.closest("summary") : null, d = sm?.parentElement;
  if (!(d instanceof HTMLDetailsElement) || !d.matches(".lpv-fd") || sm !== d.querySelector(":scope > summary")) return;
  const k = d.getAttribute("data-lpv-fk") || "";
  if (d.open) lpvFoundOpen.delete(k); else lpvFoundOpen.add(k);
}, true);
/** FOUND lines `lines` as findings, leaving out the ones that only head or close a list: a line ending in ":" ("Low-risk
 *  hardening notes, one item:") and, in the older free form, a summary's title ("Security sweep summary for the Desk
 *  lead."), which say no where, how bad or fix. */
function lpvFindings(lines) {
  return lines.filter((l) => {
    const t = String(l).trim();
    if (!t || /:$/.test(t)) return false;
    return t.includes("|") || /\b(Where|Exploit|How to see it|Severity|Fix):/.test(t) || !/\bsummary\b/i.test(t);
  }).map(lpvFinding);
}
/** One FOUND line as its parts (loop_report.rs `finding`): "high | what's wrong | where: … | fix: …". A line in the
 *  older free form (#1061) reads the same way: its first sentence is the line, how bad from its "Severity:" (the worse
 *  of "low to medium"), and its "Where:", "Exploit:", "How to see it:", "Fix:"… parts, with the rest of its opening, go
 *  under it. */
function lpvFinding(f) {
  const sevOf = (w) => { const t = String(w).toLowerCase(); return /high|critical|serious/.test(t) ? "high" : /medium|med\b|moderate/.test(t) ? "medium" : /low|minor/.test(t) ? "low" : ""; };
  const parts = String(f).split("|").map((p) => p.trim()).filter(Boolean);
  if (parts.length > 1) {
    const first = parts[0].replace(/^[[(*]+|[\])*]+$/g, "").toLowerCase();
    const sev = LPV_SEVS.includes(first) || ["serious", "critical", "med", "minor"].includes(first) ? sevOf(first) : "";
    if (sev) parts.shift();
    return { sev, title: parts.shift() || "", more: parts };
  }
  const text = parts[0] || "";
  // Its labelled parts, read outside `code` only.
  const label = /(?:^|[\s.;])((?:Where|Exploit|How to see it|Severity|Fix|Impact|Why it matters)):\s/g;
  const codeAt = [];
  text.replace(/`[^`]*`/g, (m, i) => { codeAt.push([i, i + m.length]); return m; });
  const cuts = [...text.matchAll(label)].map((m) => ({ at: m.index + m[0].indexOf(m[1]), name: m[1] })).filter((c) => !codeAt.some(([a, b]) => c.at > a && c.at < b));
  const head = (cuts.length ? text.slice(0, cuts[0].at) : text).trim();
  const tagged = cuts.map((c, i) => text.slice(c.at, i + 1 < cuts.length ? cuts[i + 1].at : undefined).trim().replace(/;$/, ""));
  const sevPart = tagged.find((t) => /^Severity:/.test(t));
  // The line: the opening's first sentence (a stop before a space and a capital, outside `code`); the rest goes under it.
  const end = [...head.matchAll(/[.!?]["')]?(?=\s+[A-Z"(`])/g)].map((m) => m.index + m[0].length).find((i) => !codeAt.some(([a, b]) => i > a && i < b));
  const title = end ? head.slice(0, end).trim() : head;
  const restOf = end ? head.slice(end).trim() : "";
  // No "Severity:": how bad as its own words say it ("high risk", "low-risk", "critical"), else unrated.
  const said = sevPart ? sevOf(sevPart.slice(9)) : (/\b(critical|severe|high)(?:[- ](?:risk|severity|impact))\b|\bcritical\b/i.test(text) ? "high" : /\b(medium|moderate)(?:[- ](?:risk|severity|impact))\b/i.test(text) ? "medium" : /\b(low|minor)(?:[- ](?:risk|severity|impact))\b/i.test(text) ? "low" : "");
  return { sev: said, title, more: [restOf, ...tagged.filter((t) => t !== sevPart)].filter(Boolean) };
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
 *  pictures, the mic, its quick phrases and the suggested reply); Send (loops/clicks.js lpClickView, #1060) or Enter
 *  goes to the session through the Desk's own send (deskSendBox). Its empty box says what every chat's does
 *  (box/send.js boxPlaceholder, #1099): "Reply…", in any loop state. */
function lpvBox(sid, s, placeholder = boxPlaceholder(), phrases = LP_PHRASES) {
  const key = deskBoxKey({ sid });
  const top = `<div class="quick">${phrases.map((p) => `<button class="qp" data-quick="${esc(key)}" data-phrase="${esc(p)}">${esc(p)}</button>`).join("")}</div>`;
  return `<div class="foot lpv-foot">${boxHtml({ key, look: "composer", rows: 2, drop: true, lpOwn: true, placeholder, top, extra: `<kbd class="lpv-kbd">⌘↵</kbd>`, send: { attrs: `data-desk-send="${esc(key)}"` } })}</div>`;
}
/** A loop over whose session was closed or parked (#1060): what you sent from its chat while it resumes, by session
 *  ({ text, at }), shown at once as yours. */
const lpvWaking = new Map();
/** That loop's box: Resume & send, its session back with your words, the chat staying in Loops. */
function lpvWakeBox(sid) {
  const w = lpvWaking.get(sid);
  return `<div class="foot lpv-foot">${boxHtml({ key: `lpw:${sid}`, look: "composer", rows: 2, lpOwn: true, placeholder: boxPlaceholder(), send: { attrs: `data-lpv-wake="${esc(sid)}"`, label: w ? "Resuming…" : "Resume & send", disabled: !!w } })}</div>`;
}
/** Resume & send from that box (Send or Enter): its session resumed (parked or closed, as Resume does) with what's
 *  typed as its first message; your words in its chat at once, back in the box if it couldn't. */
async function lpvWakeSend(sid) {
  const key = `lpw:${sid}`, text = draft(key).text.trim(), parked = parkedOf(sid);
  if (!text || lpvWaking.has(sid)) return;
  if (!parked && !closedOf(sid)) return toast("Cue has no record of its session to resume.");
  lpvWaking.set(sid, { text, at: now() });
  draft(key).text = ""; saveDrafts();
  deskChatSent = true;
  renderMain();
  try {
    await invoke(parked ? "resume_parked" : "resume_closed", { sessionId: sid, message: text });
    for (let n = 0; n < 30 && !sessionOf(sid); n++) await new Promise((ok) => setTimeout(ok, 100));
    if (!parked) closedList = (closedList || []).filter((c) => c.session_id !== sid);
  } catch (x) {
    toast(`Couldn't resume its session: ${x}`);
    if (!draft(key).text.trim()) { draft(key).text = text; saveDrafts(); }
  } finally {
    lpvWaking.delete(sid);
    deskChatSent = true;
    renderMain();
  }
}
/** Sessions whose closed record was asked for once, so a loop's gone session can offer Resume & send. */
const lpvClosedAsked = new Set();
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
 *  (inline steps a list, commands and paths as code), folded past FOLD_LINES (10) lines under Show all (opened, it stays open, #1009). Only how it's drawn: the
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
  // About how many lines it draws, with the summary line; long past the chats' one rule (core/state.js FOLD_LINES).
  const long = 1 + foldLineCount(body) > FOLD_LINES, open = long && lpvBriefOpen.has(key);
  const more = long && !open ? `<button class="mg-lk lpv-brief-more" data-lpv-brief="${esc(key)}">Show all</button>` : "";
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
    // The loop over, its session closed or parked: a chat still (#1060), resumed by what you send.
    const over = sid && !lpLive(r), p = over && (parkedOf(sid) || closedOf(sid));
    if (over && !p && closedList === null && !lpvClosedAsked.has(sid)) { lpvClosedAsked.add(sid); queueMicrotask(loadClosed); }
    const w = over && lpvWaking.get(sid);
    const mine = w ? `<div class="cv-you lpv-you"><div class="cv-you-text">${esc(w.text).replace(/\n/g, "<br>")}</div><div class="mg-f"><span class="mg-st">You · resuming its session…</span></div></div>` : "";
    const foot = p || w ? lpvWakeBox(sid) : `<div class="dk-ended">Its chat has closed.</div>`;
    return [`<div class="dk-chat lpv-chat" data-scroll-key="lpv-chat:${esc(sid)}">${said ? `<div class="cv-agent"><div class="lpv-meta">Its lead, last round</div><div class="msg cv-text">${crewCode(said)}</div></div>` : `<div class="dk-empty">Its lead didn't say anything.</div>`}${lpvEndCard(r)}${mine}</div>${foot}`, ""];
  }
  const asking = state.items.find((i) => i.session_id === sid && actionableRequest(i));
  const rd = deskReader(s, asking || null);
  if (rd) return ["", rd];
  if (lpvChatSid !== sid) { lpvChatSid = sid; lpvChatEnd = true; }
  lpvStartAt = conversation(null, s).find((m) => m.role === "you" && lpvIsStart(r, deskSaid(String(m.text ?? "")).trim()))?.at_ms ?? null;
  // Cue's round messages stay in this chat as its bands (option B): not moved out to Activity as a Desk chat moves Cue's.
  const rows = deskChatRows(s, { dkOut: false, cueOut: lpvCueOut(r), you: (m, n) => lpvCueSaid(r, m) || (typeof deskCueNote === "function" ? deskCueNote(m, n) : null) }), where = whereNow(null, s);
  const foot = asking ? `<div class="dk-ask">${askFoot(asking, sid, asking.harness || s.harness || "claude", deskBoxKey({ sid }))}</div>` : lpvBox(sid, s);
  const end = lpvEndCard(r);
  return [`<div class="dk-chat lpv-chat" data-scroll-key="lpv-chat:${esc(sid)}">${rows || where || end ? `${rows}${where}${end}` : `<div class="dk-empty">Nothing said yet.</div>`}</div>${foot}`, ""];
}
/** Whether message `e` is Cue's, which a loop's chat leaves out as every Desk chat does (its Activity tab has it): every
 *  kind marked Cue's, one no screen has heard of too (#1440, docs/reviews/notice-flow-review.md fix 6), but the loop's
 *  own rounds: its start (your goal) and each round's band, with your fixes (`r`'s, lpvCueSaid), Cue's thin round
 *  lines (loops/clicks.js lpCueOf), and another Desk's band (chat/who.js chatPlace, as every chat but the lead's). Unmarked, from before the marks: Cue's answers by their words (#1191). */
const lpvCueOut = (r = null) => (e) => (typeof lpCueOf === "function" && lpCueOf(e?.text) ? false
  : chatFrom(e) === "cue" ? chatCueKind(e) !== "peer" && !(r && lpvCueSaid(r, e))
  : e?.role === "you" && ["Refused", "Noted", "Reply", "Queued"].includes(cueMsgOf(e.text)?.tag));
/** The session's own tabs over the loop's chat (#952): Chat · Files · Activity · Agents · Scripts, as a session's
 *  chat on the Desk has them; by session, what each shows kept across draws. */
const lpvSTab = new Map();
const LP_STABS = [["chat", "Chat"], ["files", "Files"], ["activity", "Activity"], ["agents", "Agents"], ["scripts", "Scripts"]];
/** The middle card (#952, option B on #951): the loop's session's chat as the Desk draws a session's, as wide as the
 *  Desk's chat: the Desk's one header (the loop's icon, Loop and its name; its project and when it runs on the quiet
 *  line; no Open its session: this is its chat, #1011), the session's own five tabs, then the chat and its box. Where the loop stands is never
 *  said here: only in This loop on the right. With nothing picked, loopsView draws the ask (lpvAsk) instead. */
function lpvMid(e, picked) {
  const head = (name, meta, acts = "") => `<div class="dkh lpv-dkh" data-desk-head="loop"><div class="dkh-r"><h1 class="dkh-t"><span class="lpv-hk">${lpIcon(16)}</span><span class="dkh-k">Loop</span><span class="dkh-sep">·</span><span class="dkh-n">${name}</span></h1><div class="dkh-acts">${acts}</div></div><div class="dkh-m">${meta || "&nbsp;"}</div></div>`;
  const card = (attrs, inner) => `<div class="dk-card dk-right lpv-mid"${attrs}><div class="dkn-sp lpv-sp" data-desk-page="session">${inner}</div></div>`;
  if (!e) { lpvChatSid = null; return card("", `${head("Its lead's chat", "")}<div class="dkn-spm">${lpvChat(null, null)[0]}</div>`); }
  const l = e.loop, r = lpvRunOf(e), sid = r?.session_id || "", s = sid && sessionOf(sid);
  // Its session's model · context · cache first, as the Desk chats have them (#1011, chatMetaLine): no cost.
  const meta = chatMetaLine(sid, esc([e.project ? projLabel(e.project) : "", "loop", l ? lpWhen(l) : ""].filter(Boolean).join(" · ")));
  const attrs = picked ? ` data-loop-page="${esc(e.key)}"${r ? ` data-run="${esc(r.id)}"` : ""}` : "";
  const hd = head(esc(e.name), meta);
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
  // A run picked before its loop was read (Start on a draft: the run comes back first) moves to its loop's row once
  // the loop is in the list, keeping its tab, instead of dropping the pick.
  if (lpPicked && !ask && !list.some((e) => e.key === lpPicked)) {
    const home = list.find((e) => e.runs.some((r) => r.id === lpPicked));
    if (home) lpPicked = home.key; else lpPick(null);
  }
  const picked = lpPicked && list.find((e) => e.key === lpPicked);
  // Was the chat at its end before this draw? (Still the old page here.)
  const c = document.querySelector(".lpv-chat");
  // You just sent from its box (desk/act.js deskSendBox marks it): to its end, to show what you sent (#1060).
  if (c) lpvChatEnd = deskChatSent || c.scrollHeight - c.scrollTop - c.clientHeight < 40;
  if (c && deskChatSent && view === "loops") deskChatSent = false;
  queueMicrotask(lpvSettle);
  // Nothing picked: the ask (#987); a Draft row: its chat and This loop.
  const mid = ask ? lpvAskMid(ask) : picked ? lpvMid(picked, true) : lpvAsk();
  return `<div class="board dk-board lpv lpv-c dk-c">${lpvList(list, asks)}${mid}${ask ? lpvAskRight(ask) : picked ? lpvRight(picked) : lpvDay(list)}</div>`;
}
