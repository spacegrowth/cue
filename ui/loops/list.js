/** Loops: the list (templates, ranked and grouped rows, when each runs next) and starting a loop by saying what you need. */
// Split from the old loops.js; loaded after loops/core.js (index.html, mini.html).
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
  // No time on it yet (a run only just sent the window): no when, rather than an Invalid Date's undefined day.
  if (!(r.ended_ms || r.created_ms)) return "";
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
  lpPicked = key; lpTab = "now"; lpRunPick = null; lpvSessSid = null;
  lpFix = null; lpDiscArm = null; lpChange = null; lpBranch = null; lpDelArm = null;
}
/** The row group a loop is under: needs you, running, scheduled, ran (once, done), not run. */
const lpGroupOf = (e) => (lpIsClosed(e.loop) ? "closed" : !e.r ? (e.loop?.schedule?.every ? "sched" : "new") : lpNeeds(e.r) ? "needs" : lpLive(e.r) ? "live" : e.loop?.schedule?.every ? "sched" : "ran");
// Option D: Needs you · Running · Scheduled · Not run, as the mock; a once loop that ran and ended (nothing to answer)
// keeps a Ran group, so it stays reachable; a closed loop (#1508) is under Closed, at the bottom.
const LP_GROUPS = [["needs", "Needs you"], ["live", "Running"], ["sched", "Scheduled"], ["new", "Not run"], ["ran", "Ran"], ["closed", "Closed"]];
/** Each group's row icon, as the Desk's items show where each stands (DESK_STATE_SVG); not run, a dashed ring. */
const LP_GROUP_IC = { needs: "you", live: "work", sched: "q", ran: "done" };
const lpvRowIc = (g) => `<span class="dk-ric lpv-ric"><svg class="dk-si" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${LP_GROUP_IC[g] ? DESK_STATE_SVG[LP_GROUP_IC[g]] : '<circle cx="7" cy="7" r="5.5" stroke="var(--muted)" stroke-width="1.5" stroke-dasharray="2 2.2"/>'}</svg></span>`;
/** What waits on you, in two or three words, for a row. */
const lpAskWords = (r) => (r.status === "green" ? "result waiting" : r.stop === "decide" ? "wants to act" : r.stop === "check" ? "which check?" : r.stop === "ask" ? "asks you" : lpStopped(r));
/** A row's quiet line: its project, then where it is. */
function lpRowWords(e) {
  const r = e.r, l = e.loop;
  const where = lpIsClosed(l) ? "closed" : !r ? (l ? lpWhen(l) || "once" : "once") : lpNeeds(r) ? lpAskWords(r) : lpLive(r) ? lpDoing(r)
    : l?.schedule?.every ? lpNextWords(l) || lpWhen(l) : [lpRanWhen(r).toLowerCase(), lpOutcome(r)].filter(Boolean).join(" · ");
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
    return `<div class="dkn-ss lpv-row${on ? " on" : ""}${lpRowDelAsk === e.key ? " lpv-asking" : ""}" role="button" tabindex="0" data-lp-sel="${esc(e.key)}" aria-pressed="${on}">
      <div class="dkn-n dk-s1"><span class="lpv-ric" aria-hidden="true">${lpIcon(14, g === "live" && e.r?.status !== "paused")}</span><span class="dkn-nm dk-nm">${esc(e.name)}</span>${ask ? '<span class="dk-st lpv-dot"><i class="ask"></i></span>' : ""}${e.loop && !lpIsClosed(e.loop) ? lpPinBtnHtml(e.loop) : ""}</div>
      <div class="dkn-s dk-s2"><span class="dk-w">${esc(lpRowWords(e))}</span>${e.loop ? lpvRowActsHtml(e.loop) : ""}</div></div>${e.loop ? lpvRowDelHtml(e.loop) : ""}`;
  };
  // Pinned (#1516) above the rule, as the Desk's lead is; each loop is listed once, so a pinned one isn't in its group.
  const pinnedHtml = lpvPinnedHtml(list, row);
  list = list.filter((e) => !lpShowsPinned(e.loop));
  const groups = LP_GROUPS.map(([g, label]) => { const es = list.filter((e) => lpGroupOf(e) === g); return es.length ? `<div class="dkn-mg dk-gh${g === "needs" ? " you" : ""}"><b>${label}</b> <span class="n">${es.length}</span></div>${es.map((e) => row(e, g)).join("")}` : ""; }).join("");
  const draftRow = (a) => {
    const on = LP_ASK + a.sid === lpPicked;
    return `<div class="dkn-ss lpv-row lpv-arow${on ? " on" : ""}" role="button" tabindex="0" data-lp-sel="${esc(LP_ASK + a.sid)}" aria-pressed="${on}">
      <div class="dkn-n dk-s1">${lpvRowIc("new")}<span class="dkn-nm dk-nm">${esc(lpAskName(a))}</span></div>
      <div class="dkn-s dk-s2"><span class="dk-w">${esc(lpDraftRowWords(a))}</span></div></div>`;
  };
  const drafts = asks.length ? `<div class="dkn-mg dk-gh"><b>Draft</b> <span class="n">${asks.length}</span></div>${asks.map(draftRow).join("")}` : "";
  return `<nav class="dkn-side lpv-left" aria-label="Loops"><div class="dkn-head"><div class="dkn-dn"><span class="lpv-ric" aria-hidden="true">${lpIcon(16)}</span><b>Loops</b></div><div class="dkn-cnt dk-sub">${esc(sum)}</div></div>`
    + `${pinnedHtml}<div class="dkn-rule" aria-hidden="true"></div><div class="dkn-list" data-scroll-key="lpv-list">${drafts}${groups}</div></nav>`;
}

// ---------- Starting a loop by saying what you need (#987, option C of #975) ----------
// With no loop open, the middle asks "What should a loop do for you?"; + New ▾ → New loop opens the same ask from
// anywhere. Draft it starts a hosted Claude chat in the folder picked, told to write the loop as a cue-loop block (one
// short question first only if it must); Loops shows that chat as a Draft row, its chat in the middle with the draft's
// card (Start loop · Edit · Not now). Start loop runs the loop in that same chat, and the row becomes the loop's.

/** The ask's folder (empty: the one it suggests) and whether Draft it is under way. Its words are draft("lp-ask"). */
let lpAskDir = "", lpAskBusy = false;
/** The chats the ask started, drafting a loop: { sid, words, project, at }, kept across launches (the newest 20). */
const LP_ASKS_KEY = "cue.loops.asks", LP_ASK = "ask:";
const lpDraftChats = (() => { try { const a = JSON.parse(localStorage.getItem(LP_ASKS_KEY)); return Array.isArray(a) ? a.filter((x) => x && x.sid) : []; } catch { return []; } })();
function lpDraftChatsKeep() { try { localStorage.setItem(LP_ASKS_KEY, JSON.stringify(lpDraftChats.slice(-20))); } catch {} }
/** The suggestions under the ask, as the chat's quick phrases: each puts its opening words in the box to finish. */
const LP_STARTERS = [["Fix until the tests pass", "Keep fixing until the tests pass: "], ["Check every morning", "Every morning at 09:00, check "], ["Find problems, don't fix", "Find problems and tell me, without fixing them: "]];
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
  // A Desk item's own copy of a project isn't where a loop goes: its project's folder is.
  const all = recentFolders().filter((f) => f && !f.includes("/.claude/worktrees/")).slice(0, 12);
  const here = projFilter && lpCwd(projFilter);
  return here ? [here, ...all.filter((f) => f !== here)] : all;
}
/** The ask, in the middle card. */
function lpvAsk() {
  lpvChatSid = null;
  const dirs = lpAskDirs(), dir = dirs.includes(lpAskDir) ? lpAskDir : dirs[0] || "";
  const folder = cueSelect(`data-lp-ask-dir="1" aria-label="Folder it runs in"`, dirs.map((f) => [f, `${projOf(f)} · ${homeless(f)}`]), dir, { empty: "No folder yet" });
  const starters = LP_STARTERS.map(([t], i) => `<button class="qp" data-lp-ask-start="${i}">${esc(t)}</button>`).join("");
  const words = draft("lp-ask").text;
  return `<div class="dk-card dk-right lpv-mid"><div class="dkn-sp lpv-sp" data-desk-page="ask"><div class="lpv-ask">
    <h2 class="lpv-ask-h">What should a loop do for you?</h2>
    <div class="lpv-ask-s">Say it in a line. Cue asks if it needs to, then drafts it for you to start.</div>
    <textarea class="lpv-ask-in" data-text="lp-ask" rows="3" aria-label="What the loop should do" placeholder="Keep fixing… · Every morning check… · Find problems in…" spellcheck="true">${esc(words)}</textarea>
    <div class="quick lpv-starts"><span class="lpv-try">Try</span>${starters}</div>
    <div class="lpv-ask-f"><span class="lpv-ask-in-l"><span>in</span>${folder}</span><span class="grow"></span><button class="btn primary" data-lp-ask-go="1"${lpAskBusy || !dir ? ' aria-disabled="true"' : ""}>${lpAskBusy ? "Starting…" : "Draft it"}</button></div>
    <div class="lpv-ask-m">Also from + New ▾ → New loop, anywhere in Cue.</div>
  </div></div></div>`;
}
/** The ask opened (+ New ▾ → New loop): Loops with nothing picked, the box ready to type in. */
function lpAskOpen() {
  if (typeof newMenuOpen !== "undefined") newMenuOpen = false;
  lp = null; view = "loops"; lpPick(null);
  // Loops not read yet (opened from + New ▾ before Loops was ever shown): the ask draws once they are, so its box is
  // focused then.
  if (loopsList === null) { lpAskFocusAfterRead = true; loopsRead(); }
  renderMain();
  lpAskFocus();
}
const lpAskFocus = () => document.querySelector('textarea[data-text="lp-ask"]')?.focus();
/** The ask was opened before the saved loops were read: its box is focused once they are (loopsRead). */
let lpAskFocusAfterRead = false;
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
  const head = `<div class="dkh lpv-dkh" data-desk-head="loop"><div class="dkh-r"><h1 class="dkh-t"><span class="lpv-hk">${lpIcon(16)}</span><span class="dkh-k">Loop</span><span class="dkh-sep">·</span><span class="dkh-n">${esc(lpAskName(a))}</span></h1><div class="dkh-acts">${lpvMoreHtml(LP_ASK + sid, lpvDraftMoreHtml(sid))}</div></div><div class="dkh-m">${esc(lpDraftRowWords(a))}</div></div>`;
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
  const out = lpvCueOut(), cueOut = (m) => !String(m?.text ?? "").startsWith(LP_ASK_HEAD) && out(m);
  const rows = deskChatRows(s, { dkOut: false, cueOut, you }), where = keyed(whereNow(null, s) || "", "where");   // its own row, kept from draw to draw (#2081)
  const foot = asking ? `<div class="dk-ask">${askFoot(asking, sid, asking.harness || s.harness || "claude", deskBoxKey({ sid }))}</div>` : lpvBox(sid, s, "Answer it, or say what to change…", []);
  return `<div class="dk-card dk-right lpv-mid" data-loop-ask="${esc(sid)}"><div class="dkn-sp lpv-sp" data-desk-page="session">${head}<div class="dkn-spm"><div class="dk-chat lpv-chat" data-scroll-key="lpv-chat:${esc(sid)}">${rows || where ? `${rows}${where}` : `<div class="dk-empty">Starting…</div>`}</div>${foot}</div></div></div>`;
}
/** A session opened from a link in a loop's chat (#1470), in the middle over the picked loop; ‹ or a row puts it back. */
let lpvSessSid = null;
/** Session `sid`, named in a chat, opened here in Loops: a loop's lead, that loop's page at that run; a Draft row's chat,
 *  that row; any other session, its chat in the middle. */
function lpOpenSession(sid) {
  const e = lpEntries().find((x) => x.runs.some((r) => r.session_id === sid));
  lpvSessSid = null;
  if (e) {
    lpPick(e.key);
    const run = e.runs.find((r) => r.session_id === sid);
    if (run !== e.r) lpRunPick = run.id;
    lpvSTab.set(sid, "chat");
  } else if (lpAskRows().some((a) => a.sid === sid)) lpPick(LP_ASK + sid);
  else if (sessionOf(sid)) lpvSessSid = sid;
  else return openSession(sid);
  renderMain();
}
/** That session's chat in the middle (lpOpenSession): its name, the chat, its ask's card or the box. */
function lpvSessMid(sid) {
  const s = sessionOf(sid), metaHtml = chatMetaLine(sid, esc(projLabel(s.project || "")));
  const headHtml = `<div class="dkh lpv-dkh" data-desk-head="session"><div class="dkh-r"><h1 class="dkh-t"><button class="dk-back" data-lpv-sess-back="1" aria-label="Back">‹</button><span class="dkh-n">${esc(nameOf(sid, s.project))}</span></h1><div class="dkh-acts"></div></div><div class="dkh-m">${metaHtml}</div></div>`;
  const asking = state.items.find((i) => i.session_id === sid && actionableRequest(i));
  const readerHtml = deskReader(s, asking || null);
  if (readerHtml) return `<div class="dk-card dk-right lpv-mid">${readerHtml}</div>`;
  if (lpvChatSid !== sid) { lpvChatSid = sid; lpvChatEnd = true; }
  const chatHtml = deskChatRows(s, { dkOut: false, cueOut: lpvCueOut() }) + keyed(whereNow(null, s) || "", "where");
  const askHtml = asking && askFoot(asking, sid, asking.harness || s.harness || "claude", deskBoxKey({ sid }));
  const footHtml = askHtml ? `<div class="dk-ask">${askHtml}</div>` : lpvBox(sid, s);
  return `<div class="dk-card dk-right lpv-mid" data-loop-sess="${esc(sid)}"><div class="dkn-sp lpv-sp" data-desk-page="session">${headHtml}<div class="dkn-spm"><div class="dk-chat lpv-chat" data-scroll-key="lpv-chat:${esc(sid)}">${chatHtml || `<div class="dk-empty">Nothing said yet.</div>`}</div>${footHtml}</div></div></div>`;
}
/** A Draft row's This loop: not started, where Start is, and Not now (the row goes; its chat stays on the Board). */
function lpvAskRight(a) {
  const d = lpAskDraft(a.sid);
  const said = d ? "Its draft is in the chat. Start loop on the card starts it; Edit opens the full form to change more." : "Cue is drafting it in the chat. It may ask you one thing first; then its card shows there with Start loop.";
  return `<div class="lpv-right lpv-col" data-loop-side="${esc(LP_ASK + a.sid)}"><div class="dk-card dkn-card lpv-rcard"><div class="lpv-rhd"><b>${lpIcon(15)}This loop</b></div>`
    + `<div class="dk-scroll lpv-rbody"><div class="lpv-body lpv-now"><div class="lpv-sec">${lpvRh("Now")}<div class="lpv-txt"><b>Not started.</b> ${esc(said)}</div></div>`
    + `<div class="lpv-rcb"><button class="btn small" data-lp-ask-drop="${esc(a.sid)}">Not now</button></div></div></div></div></div>`;
}
