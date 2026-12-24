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
/** A chat's agents on its box, the Board's and the Desk's session and item chats alike (chat/pane.js paneFoot, desk/c.js
 *  deskCSessChat), every kind in one list (crew members, teammates, background agents, scripts): no head line
 *  (the Agents tab beside Chat has them all), then, with no headings, the asking ones, the reviewed ones, the ones at work
 *  (its running scripts at the end); finished ones are the Agents tab's. Each row is one line, its live dot showing it
 *  works; only what an asking row asks is a grey line under it. "" when nothing needs you, is ready or at work. */
function boardAgents(sid) {
  const g = agentGroups(agentsOf(sid));
  const run = helpersOf(sid).filter((h) => h.script && helperRunning(h)).sort((a, b) => a.started_ms - b.started_ms);
  const scripts = [...run, ...bgFailedScripts(sid)];
  // Its crew that finished in the last hour stays on the box under one quiet "N done ›" line (the old crew tray's,
  // #1285), so a crew doesn't vanish from the chat the moment its last member ends; the line opens them in place.
  const crewDoneHtml = boardCrewDoneHtml(sid, g.done);
  const live = g.needs.length + g.ready.length + g.working.length + scripts.length;
  if (!live && !crewDoneHtml) return cueInstallRow(sid) ? `<div class="bg-rows ag-board" data-key="bg-rows">${cueInstallRow(sid)}</div>` : "";
  // No group headings: the order (asking, reviewed, at work) and each row's own words and live dot say which it is.
  // Other finished agents aren't listed here: the Agents tab has them.
  const list = [...g.needs, ...g.ready, ...g.working];
  const rows = list.map((a) => agentListRow(sid, a)).join("");
  // Two or more rows fold away together under one line (#1497), the Agents tab's "N done ›" control.
  const fold = boardAgentsFold(sid, list, scripts.length), foldHtml = fold.html, installHtml = cueInstallRow(sid);
  if (fold.shut) return `<div class="bg-rows ag-board" data-key="bg-rows">${foldHtml}${installHtml}</div>`;
  return `<div class="bg-rows ag-board" data-key="bg-rows">${foldHtml}${rows}${scripts.map((h) => agentOneLine(bgRow(sid, h))).join("")}${crewDoneHtml}${installHtml}</div>`;
}
/** The box's fold over all its rows (crew, agents, scripts), only when there are two or more: folded, one line saying
 *  how many of each ("1 needs you · 4 crew · 1 script ›"); open, "Hide 6" over them. Its key ("<sid>|box-all") is in
 *  agentsDoneOpen while folded. { html, shut }. */
function boardAgentsFold(sid, list, scripts) {
  const n = list.length + scripts;
  if (n < 2) return { html: "", shut: false };
  const k = `${sid}|box-all`, shut = agentsDoneOpen.has(k);
  const crew = list.filter((a) => a.kind === "crew").length, needs = list.filter((a) => a.state === "needs").length;
  const say = (c, w) => (c ? `${c} ${w}${c === 1 || w === "crew" ? "" : "s"}` : "");
  const needHtml = needs ? `<span class="ag-nu">${esc(needs + (needs === 1 ? " needs you" : " need you"))}</span>` : "";
  const whatHtml = [needHtml, esc(say(crew, "crew")), esc(say(list.length - crew, "agent")), esc(say(scripts, "script"))].filter(Boolean).join(" · ");
  return { shut, html: `<button class="ag-fold" data-ag-done="${esc(k)}" aria-expanded="${shut ? "false" : "true"}">${shut ? `${whatHtml} ›` : esc("Hide " + n)}</button>` };
}
/** The box's "N done ›" for session `sid`'s crew members that finished in the last hour (`done`: its agents' done
 *  group), folded until clicked (the Agents tab's fold, key "<sid>|box"); "" when none did. */
function boardCrewDoneHtml(sid, done) {
  const list = done.filter((a) => a.kind === "crew" && now() - (a.ended_ms || 0) < DONE_SHOWN_MS);
  if (!list.length) return "";
  const k = `${sid}|box`, open = agentsDoneOpen.has(k);
  const fold = `<button class="ag-fold" data-ag-done="${esc(k)}" aria-expanded="${open ? "true" : "false"}">${open ? `Hide ${list.length} done` : `${list.length} done ›`}</button>`;
  return fold + (open ? list.map((a) => agentListRow(sid, a)).join("") : "");
}
/** Which of the Agents tab's groups show their done ones: "sid|crew" | "sid|own" | "sid|scripts" | "sid|box" (the box's
 *  crew done); and "sid|box-all": the box's rows folded to one line (boardAgentsFold). */
const agentsDoneOpen = new Set();
/** The Agents tab's page: every agent of the session, grouped by who started it: its crew (with the crew's settings on
 *  its line), its own agents (background agents, teammates), its scripts. Over them, how many ask you, are to review,
 *  work and failed (none when nothing is: each group's fold says how many are done). In each group, what asks you, what's to review, what works (a script that failed since its
 *  turn ended too), each one line as on the box (agentListRow); its done ones folded under one quiet line, "N done ›".
 *  `helpers`: the live feed's and the earlier ones read from its history. */
function agentsPage(sid, helpers, only = "agents") {
  const ags = agentsOf(sid, helpers, true);
  const crew = agentGroups(ags.filter((a) => a.kind === "crew")), own = agentGroups(ags.filter((a) => a.kind !== "crew"));
  const failedIds = new Set(bgFailedScripts(sid).map((h) => h.id)), scripts = helpers.filter((h) => h.script);
  const run = scripts.filter(helperRunning).sort((a, b) => a.started_ms - b.started_ms);
  const failed = scripts.filter((h) => !helperRunning(h) && failedIds.has(h.id));
  const over = scripts.filter((h) => !helperRunning(h) && !failedIds.has(h.id)).sort(bgOrder);
  // The Scripts tab: its scripts alone, no group line (the tab names them); the Agents tab: crew and its own agents.
  const mine = only === "scripts";
  const sum = (k) => (mine ? 0 : crew[k].length + own[k].length);
  const counts = [[sum("needs"), (n) => `${n} ${n === 1 ? "asks" : "ask"} you`, "need"], [sum("ready"), (n) => `${n} to review`],
    [sum("working") + (mine ? run.length + (cueInstallFor(sid)?.run ? 1 : 0) : 0), (n) => `${n} ${mine ? "running" : "working"}`], [mine ? failed.length : 0, (n) => `${n} failed`, "bad"]]
    .filter(([n]) => n).map(([n, say, cls]) => `<span class="${cls || ""}">${say(n)}</span>`).join(`<span class="ag-sep">·</span>`);
  // A group: its line (its name, how many are at work, the crew's settings), its rows, its done ones folded.
  const group = (key, label, extra, live, done, atWork) => {
    if (!live.length && !done.length) return "";
    const open = agentsDoneOpen.has(`${sid}|${key}`);
    const fold = done.length ? `<button class="ag-fold" data-ag-done="${esc(`${sid}|${key}`)}" aria-expanded="${open}">${open ? `Hide ${done.length} done` : `${done.length} done ›`}</button>` : "";
    if (!label) return live.join("") + fold + (open ? done.join("") : "");
    return `<div class="ag-group" data-key="agg:${key}"><span class="ag-gn">${label}</span>${atWork ? `<span class="ag-gw">· ${atWork}</span>` : ""}<span class="grow"></span>${extra}</div>`
      + live.join("") + fold + (open ? done.join("") : "");
  };
  const rowsOf = (list) => list.map((a) => agentListRow(sid, a));
  const crewLive = [...crew.needs, ...crew.ready, ...crew.working], ownLive = [...own.needs, ...own.ready, ...own.working];
  // Cue updating itself heads the Scripts tab while it runs (#963), in every chat.
  const html = mine ? group("scripts", "", "", [cueInstallRow(sid), ...[...run, ...failed].map((h) => bgRow(sid, h))].filter(Boolean), over.map((h) => bgRow(sid, h)), "")
    : group("crew", "Crew", "", rowsOf(crewLive), rowsOf(crew.done), crewLive.length ? `${crewLive.length} at work` : "")
    + group("own", "Its own agents", "", rowsOf(ownLive), rowsOf(own.done), ownLive.length ? `${ownLive.length} at work` : "");
  return html ? `<div class="ag-list" data-key="ag-list">${counts ? `<div class="ag-counts" data-key="ag-counts">${counts}</div>` : ""}${html}</div>` : "";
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
