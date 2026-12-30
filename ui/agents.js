// ---------- agents: a session's teammates and background agents, as one ----------
// Two kinds of agent work for a session: a background agent (Claude Code's Agent tool) and a teammate (an agent
// started with a name, that stays for more). They show the same way everywhere: one list per session (agentsOf),
// one set of states (agentState), one row (agentRow) in the same places (the row above the box, the Agents tab, the
// title line, the board's count). (Background scripts are not agents: they keep their own rows, and a group of their own in the Agents tab.)

/** The words for the six states, and the look of each (the chip and dot classes the rest of the UI uses). */
const AGENT_WORDS = { needs: "needs you", ready: "reviewed", working: "working", stuck: "stuck", done: "done", idle: "idle", stopped: "stopped" };
const AGENT_CLS = { needs: "need", ready: "done", working: "busy", stuck: "stuck", done: "done", idle: "", stopped: "" };
/** The plain word for what kind of helper it is, after its name: crew (a hosted lead's crew member, crewAgent),
 *  teammate (started with a name, in no crew), explorer, planner, background (any other agent), script. */
const AGENT_KINDS = { Explore: "explorer", Plan: "planner" };
const agentKind = (h) => h.script ? "script" : h.teammate ? "teammate" : AGENT_KINDS[h.kind] || "background";
/** One state for any agent: needs · working · stuck (working but quiet) · done · idle (free to take more) · stopped.
 *  `x` is a helper from the steps feed ({ running, stuck, teammate, stopped }). */
function agentState(x) {
  if (x.asks) return "needs";
  if (x.running) return x.stuck ? "stuck" : "working";
  return x.teammate ? "idle" : x.stopped ? "stopped" : "done";
}
const agentLive = (a) => a.state === "working" || a.state === "stuck";

/** A session's agents, every kind, in one shape: { key, id, sid (whose), kind: agent|teammate, type (the word
 *  after the name: "Explore", "fork", "teammate"), name, state, started_ms, ended_ms, tokens, latest, ask, h (a helper) }.
 *  `helpers`: the steps feed's (the Agents tab passes the earlier ones too). */
function agentsOf(sid, helpers = helpersOf(sid), all = false) {
  const asks = helperAsks(sid);
  // Its crew is here once each, as crew (crewAgentsOf), not again as the teammate it also is.
  const crew = new Set((sessionOf(sid)?.team || []).map((t) => t.agent_id).filter(Boolean));
  return helpers.filter((h) => !h.script && !crew.has(h.id)).map((h) => helperAgent(sid, h, asks.find((i) => i.agent_id === h.id)))
    .concat(crewAgentsOf(sid, helpers, all));
}
/** A hosted lead's crew members as agents (team.js has their states): the ones still in play, and those committed in
 *  the last hour; `all` (the Agents tab): every one, set aside and committed too. */
function crewAgentsOf(sid, helpers = helpersOf(sid), all = false) {
  const team = crewTeam(sid), live = new Set(mateList(sid));
  const shown = all ? team : team.filter((t) => live.has(t) || (t.state === "committed" && now() - (t.ended_ms || 0) < DONE_SHOWN_MS));
  return shown.map((t) => crewAgent(sid, t, helpers.find((h) => h.id === t.agent_id)));
}
/** One crew member as an agent: its state from its group (team.js mateGroup): needs you, ready (its review back, for
 *  you), working (at work, or its review queued or under way, or Cue settling it), else done or stopped. */
function crewAgent(sid, t, h) {
  const g = mateGroup(sid, t), ask = mateAsk(sid, t);
  const st = g === "need" ? "needs" : g === "ready" ? "ready" : ["working", "lead", "cue"].includes(g) ? (t.quiet === "stuck" ? "stuck" : "working")
    : t.state === "stopped" || t.state === "aside" ? "stopped" : "done";
  const ended = t.ended_ms || t.step_ms || t.started_ms || 0;
  const hh = h || { id: t.agent_id || t.call, teammate: true, name: t.name, started_ms: t.started_ms || 0, finished_ms: ended, items: [], latest: t.step || crewLastWords(t) };
  return { key: `c:${mateKey(sid, t)}`, id: t.agent_id || t.call, sid, kind: "crew", type: "crew", name: t.name, state: st,
    started_ms: t.started_ms || 0, ended_ms: ended, tokens: h?.tokens || 0, latest: t.step || crewLastWords(t), ask, h: hh, t };
}
/** What a session's background agents and teammates ask you: its pending asks that came from inside one of them
 *  (Claude Code names the agent on the hook: the item's agent_id, the helper's id). */
const helperAsks = (sid) => (state.items || []).filter((i) => i.session_id === sid && i.agent_id && i.kind !== "waiting");
/** A teammate or background agent of session `sid`, as an agent; `ask`: what it asks you, if it does. */
const helperAgent = (sid, h, ask = helperAsks(sid).find((i) => i.agent_id === h.id)) => ({
  key: `h:${h.id}`, id: h.id, sid, kind: h.teammate ? "teammate" : "agent", type: agentKind(h),
  name: bgName(h), state: agentState({ ...h, asks: !!ask }), started_ms: h.started_ms, ended_ms: h.finished_ms || h.last_ms || h.started_ms,
  tokens: h.tokens || 0, latest: bgLatest(h), ask: ask || null, h,
});
/** Grouped by what matters to you: needs you (oldest ask first), working (stuck too; oldest first), done (done, idle,
 *  stopped; newest first). */
function agentGroups(list) {
  const needs = list.filter((a) => a.state === "needs").sort((a, b) => (a.ask?.created_ms || 0) - (b.ask?.created_ms || 0));
  const ready = list.filter((a) => a.state === "ready").sort((a, b) => a.ended_ms - b.ended_ms);
  const working = list.filter(agentLive).sort((a, b) => a.started_ms - b.started_ms);
  const done = list.filter((a) => !["needs", "ready"].includes(a.state) && !agentLive(a)).sort((a, b) => b.ended_ms - a.ended_ms);
  return { needs, ready, working, done };
}
/** The title line's: a chip for each agent that needs you. */
const agentChipsOf = (list) => ({ needs: agentGroups(list).needs });
/** How many agents a session has, and which need you: the one count every place says (the title's "N agents ›", the
 *  Agents tab, its cards). Its background agents and teammates as Cue counts them from the list its chat shows (the
 *  snapshot's `agents`: the live list, not the earlier ones Show earlier adds). `needs`: the names of those asking you. */
/** The names of a session's own agents (background agents, teammates) asking you. */
const helperNeeds = (sid) => helperAsks(sid).map((i) => i.agent_name || "an agent");
function agentCount(sid) {
  // Its crew is counted from its team, every member, as the Agents tab lists them (agentsOf, all), not from the hub's
  // count, which has only the members it saw start.
  const s = sessionOf(sid), team = crewTeam(sid);
  return { n: Math.max(0, (s?.agents || 0) - team.filter((t) => t.agent_id).length) + team.length, needs: helperNeeds(sid) };
}

// ---------- how they look ----------
/** Its mark: an agent A on moss, a teammate a person in a ring. */
const agentMark = (a) => bgIcon(a.h);
/** How long, or how it ended: "4m 12s", "done · 2m", "idle", "stopped". `times` (the Agents tab): with clock times. */
function agentWhen(a, times) {
  const h = a.h, live = agentLive(a);
  const span = live ? `<span data-helper-span="${h.started_ms}">${helperSpan(h)}</span>` : helperSpan(h);
  if (!times) return live || a.state === "needs" ? span : a.state === "idle" ? "idle" : `${AGENT_WORDS[a.state]} · ${span}`;
  return `started ${bgClock(h.started_ms)} · ${live ? `running ${span}` : a.state === "idle" ? "idle" : `${AGENT_WORDS[a.state]} ${bgClock(h.finished_ms || h.last_ms || h.started_ms)} · took ${span}`}`;
}
/** Where a click on it goes: it opens in full in place of the chat. */
const agentGo = (a) => `data-helper="${esc(`${a.sid}|${a.id}`)}"`;
/** One agent, one row, any kind: its mark, its name, its kind and how long in grey, the live dot (amber when stuck),
 *  and its newest step. Needs you: what it asks, with Deny / Allow for a permission. Else ›. */
function agentRow(a, times = false) {
  const tok = times ? helperTokens(a.tokens) : "";
  const quiet = a.state === "stuck" ? ` · ${helperQuiet(a.h)}` : a.h?.quiet === "tool" ? ` · ${helperLongRun(a.h)}` : "";
  const dot = agentLive(a) ? `<span class="dot-live ${a.state === "stuck" ? "stuck" : ""}"></span>` : "";
  const meta = `<span class="bg-meta">· ${esc(a.type)} · ${agentWhen(a, times)}${tok ? ` · ${tok}` : ""}${quiet}</span>`;
  const head = `${agentMark(a)}<span class="bg-name">${esc(a.name)}</span>`;
  if (a.state === "needs") {
    const ask = a.ask;
    const what = ask ? `${esc(verb(ask))} <span class="${isBash(ask) ? "mono" : ""}">${esc(plain(summary(ask)))}</span>` : esc("needs you");
    const acts = ask?.kind === "permission" ? `<span class="ag-acts"><button class="btn small deny" data-act="deny" data-id="${esc(ask.id)}">Deny</button><button class="btn small primary" data-act="allow" data-id="${esc(ask.id)}">Allow</button></span>` : `<span class="stx-chev">›</span>`;
    return `<div class="stx-line bg-row ag-row need" data-key="${esc(a.key)}" role="button" ${ask ? `data-big="${esc(ask.id)}"` : agentGo(a)}>${head}<span class="bg-meta"><span class="ag-lead">· </span>${esc(a.type)} · <span class="ag-need">${esc(AGENT_WORDS.needs)}</span></span><span class="bg-tail ag-ask">${what}</span>${acts}</div>`;
  }
  // Stuck: its session is asked to wake it (Resume) or stop it, as you'd type it there.
  const wake = a.state === "stuck" ? `<span class="ag-acts">${["resume", "stop"].map((w) => `<button class="btn small ${w === "stop" ? "deny" : ""}" data-ag-wake="${w}" data-ag-sid="${esc(a.sid)}" data-ag-id="${esc(a.id)}" data-ag-name="${esc(a.name)}">${w === "stop" ? "Stop" : "Resume"}</button>`).join("")}</span>` : "";
  const acts = wake || `<span class="stx-chev">›</span>`;
  const idle = a.state === "idle" || a.state === "stopped";
  return `<div class="stx-line bg-row ag-row ${idle ? "idle" : ""}" data-key="${esc(a.key)}" role="button" ${agentGo(a)}>${head}${meta}${dot}<span class="bg-tail">${esc(a.latest)}</span>${acts}</div>`;
}
/** Resume or Stop on a stuck agent's row, or Stop on a running agent's or script's own view: its session is asked, at
 *  once (its turn waits on this very agent). */
function agentWake(d) {
  const text = d.agWake === "stop" && d.agScript
    ? `Stop your background command “${d.agName}” now (TaskStop, task id ${d.agId}), and say so.`
    : d.agWake === "stop"
    ? `Stop your background agent “${d.agName}” now (TaskStop, task id ${d.agId}), and say so.`
    : `Your background agent “${d.agName}” has gone quiet. Ask it where it is and to carry on, with SendMessage (to: "${d.agId}").`;
  return invoke("send_to_session", { sessionId: d.agSid, text, images: [], now: true, kind: "nudge" }).then(() => toast(d.agWake === "stop" ? `Asked its session to stop ${d.agName}` : `Asked its session to wake ${d.agName}`), (e) => toast(`Couldn't ask its session: ${e}`));
}
/** One agent's row in a list on the box or in the Agents tab, one line each: a crew member's its own (team.js crewRow);
 *  an asking one with what it asks as a grey line under it; any other with only its live dot, not its latest step. */
const agentOneLine = (html) => html.replace(/<span class="bg-tail">[^<]*<\/span>/, "");
const agentListRow = (sid, a) => a.kind === "crew" ? crewRow(sid, a)
  : a.state === "needs" ? `<div class="ag-w" data-key="ag:${esc(a.key)}">${agentRow(a).replace('class="stx-line bg-row ag-row', 'class="stx-line bg-row ag-row ag-two')}</div>`
  : `<div class="ag-w" data-key="ag:${esc(a.key)}">${agentOneLine(agentRow(a))}</div>`;
/** A reviewed one, for the filter's counts: its review back for you, or a crew member Cue settles by itself (its row
 *  says "reviewed · Cue …"). Not "at work", though its state says working. */
const agentReviewed = (a) => a.state === "ready" || (a.kind === "crew" && agentLive(a) && mateGroup(a.sid, a.t) === "cue");
const agentAtWork = (a) => agentLive(a) && !agentReviewed(a);
/** The filter over a list of agents (the box's, the Agents tab's): Working (the default), Reviews, Done, All. */
const AG_PICKS = [["working", "Working"], ["reviews", "Reviews"], ["done", "Done"], ["all", "All"]];
const AG_PICK_WORD = Object.fromEntries(AG_PICKS);
/** Each list's pick, kept per chat in memory: "<sid>|box" (the box's), "<sid>|tab" (the Agents tab's). Nothing that
 *  arrives (a new review, a new agent) changes it. */
const agentsPick = new Map();
const agentPickOf = (k) => agentsPick.get(k) || "working";
/** The chips line: one chip per filter with how many it shows besides the asking ones (a 0 one left out, but Working,
 *  All and the picked one), the picked one pressed. `leadHtml`: before the chips (the tab's red "1 asks you"); `tailHtml`: at
 *  the right end (the box's Hide). */
function agentPicksHtml(k, c, pick, leadHtml = "", tailHtml = "") {
  const chipsHtml = AG_PICKS.filter(([v]) => c[v] || v === "working" || v === "all" || v === pick)
    .map(([v, w]) => `<button class="ag-pick ${v === pick ? "on" : ""}" data-ag-pick="${esc(k)}" data-ag-val="${esc(v)}" aria-pressed="${v === pick ? "true" : "false"}">${esc(w)} <span class="ag-pn">${Number(c[v])}</span></button>`).join("");
  return `<div class="ag-picks" role="group" aria-label="Show" data-key="ag-picks">${leadHtml}${chipsHtml}<span class="grow"></span>${tailHtml}</div>`;
}
// A chip picks its list's filter (a capture listener as background.js's for "N done ›", so a row's own click doesn't
// take it). An open › menu of a crew member closes here, before the one redraw (a member's menu closes on any click but
// its name, one open at a time, whichever chat; closed here, team.js's listener after this one has nothing to close and
// doesn't draw again). The redraw may replace the chip (and the draw then puts focus in the box): when the chip had
// focus, focus goes back to the picked chip of the same list (the same chat can show in two panes), at once, inside
// this click, so nothing you do after it is overridden; a chip clicked without focus gives none.
document.addEventListener("click", (e) => {
  const b = e.target.closest?.("[data-ag-pick]");
  if (!b) return;
  e.stopPropagation();
  const k = b.dataset.agPick, v = b.dataset.agVal, focused = document.activeElement === b;
  const sel = `[data-ag-pick="${CSS.escape(k)}"][data-ag-val="${CSS.escape(v)}"]`, at = [...document.querySelectorAll(sel)].indexOf(b);
  agentsPick.set(k, v);
  agentsPageAt.delete(k);
  if (typeof mateMenu !== "undefined" && mateMenu) mateMenu = null;
  renderMain();
  if (!focused) return;
  const c = document.querySelectorAll(sel)[at];
  if (c && document.activeElement !== c) c.focus();
}, true);
/** The box shows this many rows at most (#1953): past it, "See all N in Agents ›" opens the Agents tab, which pages
 *  through them AGENTS_PAGE at a time with ‹ Prev and Next ›. A long crew never fills the chat. */
const AGENTS_BOX_MAX = 10, AGENTS_PAGE = 20;
/** The Agents tab's page per list ("<sid>|tab"), from 0; a chip's pick starts it again at its first page. */
const agentsPageAt = new Map();
/** The Agents tab of session `sid` opens where its chat is: the Desk lead's tab row, a Desk session's, or the Board's
 *  (as cueInstallOpen does for Scripts), on the box's pick, at its first page. */
function agentsTabOpen(sid, pick) {
  const lead = view === "desk" && !deskOpen && deskLead(deskOf(deskSelection()))?.sid === sid;
  if (lead) deskTab = "agents";
  else if (view === "desk") chatTabOf.set(sid, "agents");
  else chatTabSetBoard(sid, "agents");
  if (pick) agentsPick.set(`${sid}|tab`, pick);
  agentsPageAt.delete(`${sid}|tab`);
  helperView = null;
  renderMain();
}
// "See all N in Agents ›" on the box, and the Agents tab's ‹ Prev / Next ›. The mini window has no Agents tab: there
// the link's data-cue opens the chat in Cue (mini.js).
document.addEventListener("click", (e) => {
  const all = e.target.closest?.("[data-ag-all]"), pg = !all && e.target.closest?.("[data-ag-page]");
  if (!all && !pg) return;
  if (all && document.getElementById("mini")) return;
  e.stopPropagation();
  if (all) return agentsTabOpen(all.dataset.agAll, all.dataset.agPickNow);
  agentsPageAt.set(pg.dataset.agPage, Number(pg.dataset.agTo) || 0);
  renderMain();
  // The new page from its top, its chips in view, not where the pager left you.
  const sel = `[data-ag-page="${CSS.escape(pg.dataset.agPage)}"]`;
  document.querySelector(sel)?.closest(".ag-list")?.scrollIntoView({ block: "start" });
}, true);
/** Rows past the box's ten cut off, with the link to the rest in the Agents tab; `rows`: each row's HTML. */
function agentsBoxCap(sid, rows, pick) {
  if (rows.length <= AGENTS_BOX_MAX) return rows.join("");
  return rows.slice(0, AGENTS_BOX_MAX).join("")
    + `<button class="ag-all" data-ag-all="${esc(sid)}" data-ag-pick-now="${esc(pick)}" data-cue="${esc(sid)}">See all ${Number(rows.length)} in Agents ›</button>`;
}
/** The Agents tab's ‹ Prev · 21–40 of 74 · Next › under its rows; "" on one page. */
function agentsPagerHtml(k, at, total) {
  const pages = Math.ceil(total / AGENTS_PAGE);
  if (pages < 2) return "";
  const btnHtml = (to, word, off) => `<button class="ag-pg" data-ag-page="${esc(k)}" data-ag-to="${Number(to)}"${off ? " disabled" : ""}>${esc(word)}</button>`;
  const from = at * AGENTS_PAGE + 1, last = Math.min(total, (at + 1) * AGENTS_PAGE);
  return `<div class="ag-pager" data-key="ag-pager">${btnHtml(at - 1, "‹ Prev", at === 0)}<span class="ag-pgn">${Number(from)}–${Number(last)} of ${Number(total)}</span>${btnHtml(at + 1, "Next ›", at >= pages - 1)}</div>`;
}
/** A chat's agents on its box, the Board's and the Desk's session and item chats alike (chat/pane.js paneFoot, desk/c.js
 *  deskCSessChat), every kind in one list (crew members, teammates, background agents, scripts), each row one line,
 *  its live dot showing it works; only what an asking row asks is a grey line under it. Two or more rows (its crew
 *  done in the last hour counted, #1285) get the filter's chips over them (#1937): Working (at work, its running and
 *  failed scripts; the default), Reviews, Done (its crew that finished in the last hour), All; the asking ones under
 *  every chip, first; Hide at the right folds it all to one line. Other finished agents are the Agents tab's. "" when
 *  nothing asks, is to review, works or just finished. */
function boardAgents(sid) {
  const g = agentGroups(agentsOf(sid));
  const run = helpersOf(sid).filter((h) => h.script && helperRunning(h)).sort((a, b) => a.started_ms - b.started_ms);
  const scripts = [...run, ...bgFailedScripts(sid)];
  const reviews = [...g.ready, ...g.working.filter(agentReviewed)], atWork = g.working.filter((a) => !agentReviewed(a));
  const done = g.done.filter((a) => a.kind === "crew" && now() - (a.ended_ms || 0) < DONE_SHOWN_MS);
  const install = cueInstallRow(sid), wrap = (html) => `<div class="bg-rows ag-board" data-key="bg-rows" data-arrive="bg-rows:${esc(sid)}">${html}</div>`;
  const n = g.needs.length + reviews.length + atWork.length + scripts.length + done.length;
  if (!n) return install ? wrap(install) : "";
  const rowsOf = (list) => list.map((a) => agentListRow(sid, a));
  const scriptRows = scripts.map((h) => agentOneLine(bgRow(sid, h)));
  // One row: no chips; a lone crew member that just finished under its "1 done ›", so a crew doesn't vanish at once.
  if (n < 2) return wrap(rowsOf([...g.needs, ...reviews, ...atWork]).join("") + scriptRows.join("") + boardCrewDoneHtml(sid, done) + install);
  const k = `${sid}|box`, pick = agentPickOf(k);
  const c = { working: atWork.length + scripts.length, reviews: reviews.length, done: done.length };
  c.all = c.working + c.reviews + c.done;
  if (agentsDoneOpen.has(`${sid}|box-all`)) return wrap(boardAgentsFold(sid, pick, c, g.needs.length) + install);
  // A review you opened (its findings under its row, from the chat's See review too) stays listed whatever the chip.
  const fx = typeof mateFxOpen !== "undefined" && mateFxOpen.get(sid);
  const opened = pick === "reviews" || pick === "all" ? [] : reviews.filter((a) => a.kind === "crew" && mateKey(sid, a.t) === fx);
  const body = { working: [...rowsOf(atWork), ...scriptRows], reviews: rowsOf(reviews), done: rowsOf(done),
    all: [...rowsOf(reviews), ...rowsOf(atWork), ...scriptRows, ...rowsOf(done)] }[pick];
  const empty = { working: "Nobody at work.", reviews: "No reviews waiting.", done: "Nothing done in the last hour.", all: "Nothing here." }[pick];
  const hide = `<button class="ag-hide" data-ag-done="${esc(sid + "|box-all")}" aria-expanded="true">Hide</button>`;
  const top = rowsOf([...g.needs, ...opened]);
  return wrap(agentPicksHtml(k, c, pick, "", hide) + agentsBoxCap(sid, [...top, ...body], pick) + (body.length ? "" : `<div class="ag-none">${esc(empty)}</div>`) + install);
}
/** The box's rows folded to one line (Hide; key "<sid>|box-all" in agentsDoneOpen): the red "1 needs you" first when
 *  one asks you, then the picked chip's name and count in ink, then the rest muted: "Working 3 · 7 to review · 4 done ›".
 *  A click opens it again on the same chip. */
function boardAgentsFold(sid, pick, c, needs) {
  const needHtml = needs ? `<span class="ag-nu">${esc(needs + (needs === 1 ? " needs you" : " need you"))}</span>` : "";
  const rest = [["working", `${c.working} working`], ["reviews", `${c.reviews} to review`], ["done", `${c.done} done`]]
    .filter(([v]) => v !== pick && c[v]).map(([, w]) => esc(w));
  const whatHtml = [needHtml, `<span class="ag-fold-on">${esc(AG_PICK_WORD[pick] + " " + c[pick])}</span>`, ...rest].filter(Boolean).join(" · ");
  return `<button class="ag-fold" data-ag-done="${esc(sid + "|box-all")}" aria-expanded="false">${whatHtml} ›</button>`;
}
/** The box's "1 done ›" for the one crew member of session `sid` that finished in the last hour when it's the box's
 *  only row (`done`: those), folded until clicked (key "<sid>|box"); "" when none did. */
function boardCrewDoneHtml(sid, done) {
  if (!done.length) return "";
  const k = `${sid}|box`, open = agentsDoneOpen.has(k);
  const fold = `<button class="ag-fold" data-ag-done="${esc(k)}" aria-expanded="${open ? "true" : "false"}">${open ? `Hide ${done.length} done` : `${done.length} done ›`}</button>`;
  return fold + (open ? done.map((a) => agentListRow(sid, a)).join("") : "");
}
/** Which folds are open (data-ag-done, toggled by background.js): "sid|scripts", the Scripts tab's finished scripts
 *  (scriptsPage); "sid|box", the box's "1 done ›" when a crew member that just finished is its only row
 *  (boardCrewDoneHtml); "sid|box-all", the box's rows folded to one line by Hide (boardAgentsFold). The Agents tab's
 *  groups have no folds since #1937: its chips show their done ones. Not the chips' picks: those are agentsPick's. */
const agentsDoneOpen = new Set();
/** The Agents tab's page: every agent of the session, grouped by who started it: its crew, its own agents (background
 *  agents, teammates); or (`only` "scripts", the Scripts tab) its scripts, with how many run and failed over them and
 *  its finished ones folded under "N done ›". The Agents tab has the filter's chips over its groups (#1937, its own
 *  pick, "<sid>|tab"): Working (the default), Reviews, Done (listed openly), All; the asking ones under every chip.
 *  Each row one line as on the box (agentListRow). `helpers`: the live feed's and the earlier ones read from its history. */
function agentsPage(sid, helpers, only = "agents") {
  if (only === "scripts") return scriptsPage(sid, helpers);
  const ags = agentsOf(sid, helpers, true);
  if (!ags.length) return "";
  const split = (list) => {
    const gr = agentGroups(list);
    return { ...gr, rev: [...gr.ready, ...gr.working.filter(agentReviewed)], work: gr.working.filter((a) => !agentReviewed(a)) };
  };
  const crew = split(ags.filter((a) => a.kind === "crew")), own = split(ags.filter((a) => a.kind !== "crew"));
  const k = `${sid}|tab`, pick = agentPickOf(k);
  const c = { working: crew.work.length + own.work.length, reviews: crew.rev.length + own.rev.length, done: crew.done.length + own.done.length };
  c.all = c.working + c.reviews + c.done;
  const needs = crew.needs.length + own.needs.length;
  const lead = needs ? `<span class="ag-nu">${Number(needs)} ${needs === 1 ? "asks" : "ask"} you</span>` : "";
  const rowsOf = (list) => list.map((a) => agentListRow(sid, a)).join("");
  // What the chip shows, both groups in one run, a page of it at a time (the asking ones on every page).
  const picked = (gr) => ({ working: gr.work, reviews: gr.rev, done: gr.done, all: [...gr.rev, ...gr.work, ...gr.done] }[pick]);
  const run = [...picked(crew), ...picked(own)], pages = Math.max(1, Math.ceil(run.length / AGENTS_PAGE));
  const at = Math.min(Math.max(0, agentsPageAt.get(k) || 0), pages - 1), onPage = new Set(run.slice(at * AGENTS_PAGE, (at + 1) * AGENTS_PAGE));
  // A group: its line (its name, how many are at work), its asking ones, then its part of the page.
  const group = (key, label, gr) => {
    const shown = picked(gr).filter((a) => onPage.has(a));
    if (!gr.needs.length && !shown.length) return "";
    return `<div class="ag-group" data-key="agg:${key}"><span class="ag-gn">${label}</span>${gr.work.length ? `<span class="ag-gw">· ${gr.work.length} at work</span>` : ""}</div>`
      + rowsOf(gr.needs) + rowsOf(shown);
  };
  const empty = { working: "Nobody at work.", reviews: "No reviews waiting.", done: "Nothing done yet.", all: "Nothing here." }[pick];
  const html = group("crew", "Crew", crew) + group("own", "Its own agents", own);
  return `<div class="ag-list" data-key="ag-list">${agentPicksHtml(k, c, pick, lead)}${html || `<div class="ag-none">${esc(empty)}</div>`}${agentsPagerHtml(k, at, run.length)}</div>`;
}
/** The Scripts tab's page: its scripts alone, no group line (the tab names them): how many run and failed over them;
 *  Cue updating itself first while it runs (#963), the running and failed ones, the finished ones folded under "N done ›". */
function scriptsPage(sid, helpers) {
  const failedIds = new Set(bgFailedScripts(sid).map((h) => h.id)), scripts = helpers.filter((h) => h.script);
  const run = scripts.filter(helperRunning).sort((a, b) => a.started_ms - b.started_ms);
  const failed = scripts.filter((h) => !helperRunning(h) && failedIds.has(h.id));
  const over = scripts.filter((h) => !helperRunning(h) && !failedIds.has(h.id)).sort(bgOrder);
  const counts = [[run.length + (cueInstallFor(sid)?.run ? 1 : 0), (n) => `${n} running`], [failed.length, (n) => `${n} failed`, "bad"]]
    .filter(([n]) => n).map(([n, say, cls]) => `<span class="${cls || ""}">${say(n)}</span>`).join(`<span class="ag-sep">·</span>`);
  const live = [cueInstallRow(sid), ...[...run, ...failed].map((h) => bgRow(sid, h))].filter(Boolean), done = over.map((h) => bgRow(sid, h));
  if (!live.length && !done.length) return "";
  const open = agentsDoneOpen.has(`${sid}|scripts`);
  const liveHtml = live.join(""), doneHtml = open ? done.join("") : "";
  const foldHtml = done.length ? `<button class="ag-fold" data-ag-done="${esc(sid + "|scripts")}" aria-expanded="${open}">${open ? `Hide ${done.length} done` : `${done.length} done ›`}</button>` : "";
  return `<div class="ag-list" data-key="ag-list">${counts ? `<div class="ag-counts" data-key="ag-counts">${counts}</div>` : ""}${liveHtml}${foldHtml}${doneHtml}</div>`;
}
/** On the title line: a chip for each agent that needs you ("<name> needs you"). No "N agents ›": the Agents tab beside
 *  Chat has them. */
function agentChips(sid) {
  // A hosted lead's crew member that needs you, by name (team.js); the crew itself is in its strip above the box.
  const crewNeed = mateChips(sid);
  const { needs } = agentChipsOf(agentsOf(sid)), { n } = agentCount(sid);
  if (!n) return crewNeed ? `<span class="tm-chips">${crewNeed}</span>` : "";
  const need = crewNeed + needs.filter((a) => a.kind === "agent").map((a) => `<button class="tm-chip need" ${a.ask ? `data-big="${esc(a.ask.id)}"` : agentGo(a)}><span class="tm-n">${esc(a.name)}</span> <span class="tm-sub">needs you</span></button>`).join("");
  return need ? `<span class="tm-chips">${need}</span>` : "";
}
/** A card's pills: an agent that needs you by name; else what runs on in the background (chat/helpers.js bgPills, #867:
 *  "1 script", "2 agents" running, red "1 failed", a Desk lead's "updating Cue"), each opening its session on that tab. */
function agentPill(sid) {
  if (!sid) return "";
  const c = agentCount(sid);
  if (c.needs.length) return `<span class="tm-chip need small"><span class="tm-n">${esc(c.needs[0])}</span> <span class="tm-sub">needs you</span></span>`;
  return bgPills(sessionOf(sid));
}
/** The top of an agent's own view, any kind: ‹ Agents (back), its mark, its name, its kind tag, its state. */
function agentHead(a, back) {
  const st = a.state === "needs" || agentLive(a) ? `<span class="pill soft ${AGENT_CLS[a.state]}">${agentLive(a) ? `<span class="dot-live ${a.state === "stuck" ? "stuck" : ""}"></span>` : ""}${AGENT_WORDS[a.state]}</span>` : `<span class="dim">${AGENT_WORDS[a.state]}</span>`;
  return `<div class="bg-view-head ag-view-head" data-key="head">${back}${agentMark(a)}<b class="ag-view-name">${esc(a.name)}</b><span class="role ag-kind">${esc(a.type.toUpperCase())}</span>${st}</div>`;
}
