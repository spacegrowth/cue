/** Loops: a lead's crew page (When switch, Needs you, decisions), a loop's block in it, the loop / round / record pages on the left. */
// Split from the old loops.js; loaded after loops/form.js (index.html, mini.html).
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
      : "Loops run in a Claude session that runs in Cue on this Mac: this lead isn't one.");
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
