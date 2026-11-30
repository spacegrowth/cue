// Cue UI sheets — Settings, Search, the conversation sheet, the setup sheet, Forward and the move dialog.
// "Move to Cue" in progress: a dialog over the window says what's happening, step by step, and the screen
// behind it stays as it is (the session vanishes from the lists while it's ended and resumed). When it's
// done the moved session is the selected one, hosted.
let moving = null;   // { sid, name, harness, project, step, err, at }
function movingDialog() {
  const m = moving;
  const steps = ["Ending it in its tab", "Resuming it in Cue: loading the conversation", "Ready"];
  const secs = Math.round((now() - m.at) / 1000);
  return `<div class="move-scrim"><div class="move-dialog" role="dialog" aria-live="polite">${m.err
    ? `<div class="move-title">Couldn't move ${esc(m.name || m.project)} to Cue</div><div class="move-err">${esc(m.err)}</div><div class="row-btns"><span class="grow"></span><button class="btn primary" data-act="move-dismiss">OK</button></div>`
    : `<div class="move-title"><span class="dot-live"></span>Moving ${esc(m.name || m.project)} to Cue…<span class="grow"></span><span class="move-secs">${secs}s</span></div><ol class="move-steps">${steps.map((t, n) => `<li class="${n < m.step ? "done" : n === m.step ? "now" : ""}">${t}</li>`).join("")}</ol><div class="dim">${m.step === 1 ? "A long conversation takes a while to load." : "Its conversation comes back whole."}</div>`}
  </div></div>`;
}
async function moveToCue(sid) {
  // A quiet one (Cue hasn't heard from it yet) is only in the live list: its name and folder from there.
  const q = (state.live || []).find((x) => x.session_id === sid);
  const s = sessionOf(sid) || (q && { name: q.name || baseName(q.cwd), harness: q.harness, project: q.project || projOf(q.cwd) });
  if (!s || moving) return;
  if (quietOpen === sid) quietOpen = null;   // it opens in Active as it moves
  // It comes back hosted, with no screen to watch.
  const arrived = () => !!sessionOf(sid)?.hosted;
  moving = { sid, name: s.name, harness: s.harness, project: s.project, step: 0, err: null, at: now() };
  renderMain();
  // Every second: the clock.
  const watch = setInterval(() => {
    if (!moving || moving.sid !== sid) return clearInterval(watch);
    renderMain();
  }, 1000);
  try {
    await invoke("move_to_cue", { sessionId: sid });
    clearInterval(watch);
    moving.step = 2; renderMain();
    for (let n = 0; n < 40 && !arrived(); n++) await new Promise((r) => setTimeout(r, 100));
    moving = null;
    if (sessionOf(sid)) setActive(null, sid); else renderMain();
  } catch (e) {
    clearInterval(watch);
    moving.err = String(e);
    renderMain();
  }
}
// Quitting (⌘Q) or an update would end sessions Cue runs itself (cue-host couldn't be reached when they started):
// a dialog says which, those mid-turn first, before anything goes (hub/quitting.rs).
let quitAsk = null;   // { why: "quit" | "update", list: [{ session_id, name, mid_turn }] }
function quitDialog() {
  const q = quitAsk, n = q.list.length, one = n === 1, mid = q.list.some((x) => x.mid_turn);
  const doing = q.why === "update" ? "Installing the update restarts Cue, which ends" : "Quitting ends";
  const rows = q.list.map((x) => `<li>${esc(x.name)}${x.mid_turn ? `<span class="quit-mid">mid-turn</span>` : ""}</li>`).join("");
  return `<div class="move-scrim"><div class="move-dialog end-dialog" role="alertdialog" aria-labelledby="quit-title">
    <div class="move-title" id="quit-title">${one ? "A session runs" : `${n} sessions run`} inside Cue</div>
    <div class="end-text">cue-host, which keeps sessions running when Cue quits, couldn't be reached when ${one ? "it" : "they"} started, so Cue runs ${one ? "it" : "them"} itself. ${doing} ${one ? "it" : "them"}${mid ? ", cutting off a turn under way" : ""}; ${one ? "it comes back paused, and your next message resumes it" : "each comes back paused, and your next message to it resumes it"}.</div>
    <ul class="quit-list">${rows}</ul>
    <div class="row-btns"><span class="grow"></span><button class="btn deny" data-act="quit-go">${q.why === "update" ? "Install anyway" : "Quit anyway"}</button><button class="btn primary" data-act="quit-keep">Keep Cue open <kbd>Esc</kbd></button></div>
  </div></div>`;
}
async function quitAnswer(go) {
  const q = quitAsk;
  quitAsk = null;
  renderMain();
  if (!go || !q) return;
  if (q.why === "update") return installUpdate(true);
  invoke("quit_now").catch((e) => toast(`Couldn't quit: ${e}`));
}
let searchVisible = [];        // result indexes in screen order (↓ / ↑ walk these)
let searchLive = [], searchFound = [];   // running sessions (matched here) and what Cue's log found (asked for)
const searchMore = new Set();  // sessions whose every match you asked to see
/** How well a name matches what you typed, best first: 0 the whole name, 1 its start, 2 the start of a
 *  word in it, 3 anywhere in it, 4 every word you typed somewhere in it; null: it doesn't. */
function nameScore(name, q) {
  const n = String(name || "").toLowerCase();
  if (!q || !n) return null;
  if (n === q) return 0;
  if (n.startsWith(q)) return 1;
  if (n.split(/[\s\-_./:]+/).some((w) => w.startsWith(q))) return 2;
  if (n.includes(q)) return 3;
  return q.split(/\s+/).every((w) => n.includes(w)) ? 4 : null;
}
/** Running sessions matching `q`, as ⌘K matches them: by name first, then by folder or what they're on. */
function liveMatches(q) {
  q = q.trim().toLowerCase();
  if (!q) return [];
  return liveRows().map((r) => {
    const ab = svAbout(r), unnamed = r.name === baseName(r.cwd) && (ab.about || ab.now);
    const name = unnamed ? ab.about || ab.now : r.name;
    const byName = Math.min(...[nameScore(name, q), nameScore(r.name, q)].map((x) => x ?? 9));
    const rest = [r.cwd, ab.about, ab.now].join(" ").toLowerCase();
    const score = byName < 9 ? byName : q.split(/\s+/).every((w) => rest.includes(w)) ? 5 : null;
    return score === null ? null : { kind: "session", live: true, quiet: r.quiet, session_id: r.sid, name, project: r.project || projOf(r.cwd), harness: r.harness, at_ms: r.since, last: r.what || ab.now || "", score, rank: svRank(r) };
  }).filter(Boolean).sort((a, b) => a.score - b.score || a.rank - b.rank || b.at_ms - a.at_ms);
}
/** The results in the order they're shown: running sessions, closed ones (best name match first), older
 *  ones, then what was said, grouped by session (the session with the newest match first). */
function combineSearch(q) {
  q = q.trim().toLowerCase();
  const live = new Set(searchLive.map((r) => r.session_id));
  const byName = (a, b) => (nameScore(a.name, q) ?? nameScore(a.project, q) ?? 9) - (nameScore(b.name, q) ?? nameScore(b.project, q) ?? 9) || b.at_ms - a.at_ms;
  const closed = searchFound.filter((x) => x.kind === "session" && !live.has(x.session_id) && !sessionOf(x.session_id)).sort(byName);
  const older = searchFound.filter((x) => x.kind === "older").sort(byName);
  const msgs = searchFound.filter((x) => x.kind === "message");
  const order = [...new Set(msgs.map((m) => m.session_id))];
  searchResults = [...searchLive, ...closed, ...older, ...order.flatMap((sid) => msgs.filter((m) => m.session_id === sid))];
}
function runSearch(q) {
  // Running sessions: at once, as you type.
  searchLive = liveMatches(q);
  if (!q.trim()) searchFound = [];
  combineSearch(q);
  searchMore.clear();
  renderMain();
  // Everything else Cue has logged: once you pause.
  clearTimeout(searchTimer);
  searchTimer = setTimeout(async () => {
    const n = ++searchSeq;
    const r = q.trim() ? await invoke("search", { q }).catch(() => []) : [];
    if (n !== searchSeq) return;   // a newer search already started
    searchFound = Array.isArray(r) ? r : [];
    combineSearch(q);
    renderMain();
  }, 140);
}
/** What ⌘K finds below the running sessions it lists, once you type: closed sessions, older ones, and what
 *  was said, in sections. `sel`: which of these rows is highlighted (its place on screen), -1 for none.
 *  Fills searchVisible, the rows' result indexes in screen order (↑ ↓ and Enter walk these). */
function searchSections(q, sel, here = null) {
  const mark = (html) => q ? html.replace(new RegExp(esc(q).replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi"), (m) => `<mark>${m}</mark>`) : html;
  searchVisible = [];
  // On the Desk or Loops (#316): only what its own sessions said; sessions from elsewhere aren't listed.
  const mine = (r) => !here?.sids || here.sids.has(r.session_id);
  const row = (r, i, inGroup = false) => {
    searchVisible.push(i);
    const on = searchVisible.length - 1 === sel ? "sel" : "";
    const top = `${badge(r.harness)}<span class="proj">${mark(esc(r.name || r.project || "session"))}</span>${r.name && r.project && r.name !== r.project ? `<span class="dim">${esc(r.project)}</span>` : ""}
      <span class="dim">${r.kind === "older" ? "" : r.kind === "session" ? sessionState(r) : r.role === "you" ? "you said" : "agent"}</span>${r.kind === "older" ? `<span class="sr-resume">Resume</span>` : r.kind === "session" && !r.live && r.harness === "claude" ? `<span class="sr-resume act" role="button" data-resume="${esc(r.session_id)}" data-name="${esc(r.name || r.project || "")}">Resume</span>` : ""}${r.ended && r.kind === "message" ? `<span class="sr-ended">ended</span>` : ""}<span class="grow"></span><span class="age">${ago(r.at_ms)}</span>`;
    const body = r.kind === "message" ? `<div class="sr-snip">${mark(esc(r.snippet))}</div>`
      : r.last ? `<div class="sr-snip sr-last">${r.last_role === "you" ? "<b>You:</b> " : ""}${mark(esc(r.last))}</div>` : "";
    // Under its session's name, one line is enough: who, what, when.
    if (inGroup) return `<button class="sr in-group ${on}" data-sr="${i}"><span class="sr-who">${r.role === "you" ? "you" : "agent"}</span><span class="sr-line">${mark(esc(r.snippet))}</span><span class="age">${ago(r.at_ms)}</span></button>`;
    return `<button class="sr ${on}" data-sr="${i}"><div class="sr-top">${top}</div>${body}</button>`;
  };
  // Sections, so it's clear what each result is: ended (Cue saw it), older (from Claude Code's own
  // archive, before Cue: Resume opens it again), and what was said.
  const section = (title, note, keep) => {
    const rows = searchResults.map((r, i) => [r, i]).filter(([r]) => keep(r) && mine(r));
    return rows.length ? `<div class="sr-sec">${title.toUpperCase()} <span>${rows.length}</span><em>${note}</em></div>${rows.map(([r, i]) => row(r, i)).join("")}` : "";
  };
  // History, grouped by session: its name once, then its matches (the 3 newest, until you ask for more).
  const SHOWN = 3;
  const history = () => {
    const groups = [];
    searchResults.forEach((r, i) => {
      if (r.kind !== "message" || !mine(r)) return;
      let g = groups.find((x) => x.sid === r.session_id);
      if (!g) groups.push((g = { sid: r.session_id, r, rows: [] }));
      g.rows.push([r, i]);
    });
    if (!groups.length) return "";
    const total = groups.reduce((n, g) => n + g.rows.length, 0);
    return `<div class="sr-sec">HISTORY <span>${total}</span><em>messages and answers</em></div>` + groups.map((g) => {
      const all = searchMore.has(g.sid) || g.rows.length <= SHOWN + 1, name = esc(g.r.name || g.r.project || "session");
      const head = `<div class="sr-group">${badge(g.r.harness)}<span class="proj">${name}</span>${g.r.ended ? `<span class="sr-ended">ended</span>` : ""}<span class="dim">${g.rows.length} ${g.rows.length === 1 ? "match" : "matches"}</span></div>`;
      return head + (all ? g.rows : g.rows.slice(0, SHOWN)).map(([r, i]) => row(r, i, true)).join("")
        + (all ? "" : `<button class="sr-more" data-srmore="${esc(g.sid)}">+ ${g.rows.length - SHOWN} more in ${name}</button>`);
    }).join("");
  };
  return section("Closed", "ended; Cue has the conversation", (r) => r.kind === "session" && !r.live)
    + (here?.sids ? "" : section("Older", "from Claude Code, before Cue; matched by name", (r) => r.kind === "older"))
    + history();
}
/** What a session result is up to: live state, or ended. */
function sessionState(r) {
  const s = sessionOf(r.session_id);
  if (!s) return "";   // ended: its section already says so
  if (state.items.some((i) => i.session_id === r.session_id)) return "your turn";
  return s.state === "working" ? "working" : "idle";
}
/** A result: a live session opens in Active; a message (or an ended session) opens its whole
 *  conversation, scrolled to that message. */
function pickResult(i) {
  const r = searchResults[i];
  if (!r) return;
  liveOpen = newOpen = false;
  if (r.kind === "session" && r.live && r.quiet) return openFound(r.session_id, "quiet");
  if (r.kind === "session" && sessionOf(r.session_id)) return openFound(r.session_id);
  if (r.kind === "older") return resumeOlder(r);
  openConvo(r, r.kind === "message" ? r.at_ms : null);
}
/** A live session found with ⌘K (a result, or a row of its list), opened on the page you searched from (#316): on the
 *  Desk in its middle, as a name on its left opens it; on a view of the add-on's (Loops), as it says (addOn.openFound),
 *  else its conversation in the pop-up over that view. Anywhere else, its chat on the Board. `act`: "open", or
 *  "quiet" (a session Cue hasn't heard from: taken in first, as svAct does). */
async function openFound(sid, act = "open") {
  liveOpen = newOpen = false;
  sheet = null;
  const here = view === "desk" && typeof deskOpenFound === "function" ? deskOpenFound
    : addOn.views.some((v) => v.id === view) ? addOn.openFound : null;
  if (!here) return svAct(act, sid);
  const live = (state.live || []).find((x) => x.session_id === sid);
  if (act === "quiet" && !sessionOf(sid) && live?.harness === "claude") {
    try { await invoke("adopt_session", { sessionId: sid }); setState(await fetchState()); }
    catch (e) { toast(`Couldn't open it here: ${e}`); }
  }
  if (sessionOf(sid) && here(sid)) return;
  const s = sessionOf(sid) || live || {};
  return openConvo({ session_id: sid, name: s.name, project: s.project, harness: s.harness || "claude" }, null);
}
/** An older Claude Code session: `claude --resume` in a terminal tab behind Cue, and the session
 *  opens here in Active (with its last few messages), ready to type into; searched from the Desk or Loops, there. */
async function resumeOlder(r) {
  sheet = null;
  renderMain();
  try {
    const res = await invoke("resume_session", { sessionId: r.session_id });
    toast(`${res.detail}: ${r.name || r.project}`);
    if (view === "board") return setActive(null, res.session_id);
    setState(await fetchState());
    openFound(res.session_id);
  } catch (e) { toast(`Couldn't resume it: ${e}`); }
}
let convo = null, convoScrolled = false;  // the conversation opened from search, and whether it's been scrolled to its hit
async function openConvo(r, hitAt, from = "search") {
  let items = await invoke("session_log", { sessionId: r.session_id }).catch(() => []);
  // Nothing in Cue's log (a session from before Cue, or one it didn't hold): its Claude Code transcript,
  // the messages up to the one you found.
  if (!items?.length && r.harness === "claude") items = await invoke("transcript_page", { sessionId: r.session_id, beforeMs: hitAt ? hitAt + 60_000 : now() + 86_400_000, limit: 200 }).catch(() => []);
  convo = { sid: r.session_id, hitAt, from, name: r.name || r.project, harness: r.harness, items: Array.isArray(items) ? items : [] };
  sheet = "convo";
  convoScrolled = false;
  renderMain();
}
/** A session's whole conversation (from Cue's log), read-only, with the message you found in lime. */
function convoSheet() {
  const c = convo, live = sessionOf(c.sid);
  const when = (ms) => new Date(ms).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  // The message found: the one at that moment, else (a Desk reply's turn, timed when the turn ended) the agent's
  // message nearest it, within 2 minutes.
  const exact = c.items.some((e) => e.at_ms === c.hitAt);
  const near = !exact && c.hitAt ? c.items.filter((e) => e.role !== "you" && Math.abs(e.at_ms - c.hitAt) < 120_000).sort((x, y) => Math.abs(x.at_ms - c.hitAt) - Math.abs(y.at_ms - c.hitAt))[0] : null;
  const msgs = c.items.map((e) => {
    const hit = e.at_ms === c.hitAt || e === near ? " cv-hit" : "";
    if (e.role === "you") return `<div class="cv-you mg-you${hit}"><div class="cv-you-text mg-text">${linkify(esc(e.text)).replace(/\n/g, "<br>")}</div>${thumbs(e.images)}<div class="mg-f"><span class="mg-st">You · ${when(e.at_ms)}</span></div></div>`;
    return `<div class="cv-agent mg-agent${hit}"><div class="mg-h"><span class="mg-who">${esc(e.role === "peer" ? "Another session" : agentName(c.harness))}</span>${e.role === "peer" ? "" : machTag(live?.machine)} · ${when(e.at_ms)}</div><div class="msg mg-text cv-text">${md(e.text)}</div></div>`;
  }).join("");
  return `<div class="sheet convo-sheet"><div class="sheet-head">${c.from === "search" ? `<button class="btn" data-act="convo-back">← Results</button>` : `<button class="btn" data-act="convo-close">← ${esc(c.from)}</button>`}${badge(c.harness)}<h3>${esc(c.name)}</h3>
      <span class="dim" style="font-size:var(--type-small)">${live ? (live.state === "working" ? "working" : "live") : "ended"} · ${c.items.length} messages</span><span class="grow"></span>
      ${live ? `<button class="btn primary" data-act="convo-open" data-sid="${esc(c.sid)}">Open in Active</button>` : c.harness === "claude" ? `<button class="btn primary" data-act="convo-resume">Resume</button>` : ""}<kbd>Esc</kbd></div>
    <div class="sheet-body convo-body">${msgs || `<div class="dim">Nothing logged for this session.</div>`}</div></div>`;
}
/** "Send to another session": a small menu right above the button. Pick a session, add a note if you like. */
function forwardPop() {
  const f = forward;
  // Each session on one line: its agent and name, most recent first (what it last said or did); a search over them.
  const recent = (x) => Math.max(x.thread?.at(-1)?.at_ms || 0, x.since_ms || 0);
  const opts = state.sessions.filter((x) => x.session_id !== f.fromSid).sort((a, b) => recent(b) - recent(a)).map((x) => {
    const name = x.name || x.project;
    return `<button class="fwd-opt ${f.to === x.session_id ? "on" : ""}" data-fwd-to="${esc(x.session_id)}" data-fwd-name="${esc(`${name} ${x.project}`.toLowerCase())}"${fwdHidden(f, name, x.project, x.session_id) ? " hidden" : ""}>
      ${badge(x.harness)}<span class="proj">${esc(name)}</span></button>`;
  }).join("");
  const to = sessionOf(f.to);
  return `<div class="fwd-catch" data-act="cancel-forward"></div><div class="fwd-pop" role="dialog" aria-label="Send to another session">
    <div class="fwd-head">SEND THIS MESSAGE TO</div>
    ${opts ? `<input class="fwd-q" type="search" placeholder="Search sessions" aria-label="Search sessions" value="${esc(f.q || "")}" autocomplete="off" spellcheck="false">` : ""}
    <div class="fwd-list">${opts || `<div class="dim" style="padding:6px 8px">No other sessions are open.</div>`}</div>
    ${boxHtml({ look: "forward", key: "fwd", placeholder: "Add a note (optional)" })}
    <div class="fwd-foot"><button class="btn" data-act="cancel-forward">Cancel</button><button class="btn primary" data-act="send-forward" ${to ? "" : "disabled"}>${to ? `Send to ${esc(to.project)}` : "Pick a session"}</button></div></div>`;
}
/** A session the search leaves out: its name and project don't hold what you typed (the one you picked always shows). */
function fwdHidden(f, name, project, sid) {
  const q = (f.q || "").trim().toLowerCase();
  return !!q && f.to !== sid && !`${name} ${project}`.toLowerCase().includes(q);
}
// Typing in the search: rows hide and show in place (no redraw, so the box keeps your cursor).
document.addEventListener("input", (e) => {
  if (!e.target?.matches?.(".fwd-q") || !forward) return;
  forward.q = e.target.value;
  const q = forward.q.trim().toLowerCase();
  for (const b of document.querySelectorAll(".fwd-opt")) b.hidden = !!q && !b.dataset.fwdName.includes(q) && !b.classList.contains("on");
});
/** Keep the menu just above where you right-clicked the message (below it when there's no room), following the chat
 *  as it scrolls. */
function placeForward() {
  const pop = document.querySelector(".fwd-pop");
  if (!pop) return;
  const msg = document.querySelector(`[data-fwd-msg="${CSS.escape(forward.key)}"]`);
  if (!msg) { sheet = forward = null; return renderMain(); }
  const r = msg.getBoundingClientRect(), h = pop.offsetHeight, w = pop.offsetWidth;
  const y = r.top + Math.min(Math.max(0, forward.dy || 0), r.height);
  pop.style.left = `${Math.max(8, Math.min(r.left, innerWidth - w - 8))}px`;
  pop.style.top = `${y - h - 6 >= 8 ? y - h - 6 : Math.min(y + 6, innerHeight - h - 8)}px`;
}
/** A reply's right-click menu (#988): Send to another session…, and Copy when you've selected some of its words. Not
 *  in the mini window, which doesn't send replies on. One at a time; a click elsewhere, Esc, the wheel or the window
 *  losing focus shuts it. It sits on the page's body, outside #app, so its buttons are its own (the window's click
 *  rules only see #app), and a redraw's own scrolls don't shut it. */
let msgMenuText = "";
function msgMenuOpen(e, msg) {
  msgMenuClose();
  const key = msg.dataset.fwdMsg, sel = String(getSelection?.() || "").trim();
  msgMenuText = sel && msg.contains(getSelection().anchorNode) ? sel : "";
  const dy = Math.round(e.clientY - msg.getBoundingClientRect().top);
  const m = document.createElement("div");
  m.className = "msg-menu";
  m.setAttribute("role", "menu");
  m.innerHTML = `${msgMenuText ? `<button role="menuitem" data-msg-copy>Copy</button>` : ""}<button role="menuitem" data-msg-fwd>Send to another session…</button>`;
  m.addEventListener("click", (ev) => {
    const b = ev.target.closest?.("button");
    if (!b) return;
    ev.stopPropagation();
    msgMenuClose();
    if (b.hasAttribute("data-msg-copy")) return void invoke("copy_text", { text: msgMenuText }).then(() => toast("Copied"), () => toast("Couldn't copy"));
    forward = { ...fwdMsgs.get(key), key, to: null, dy };
    sheet = "forward";
    renderMain();
    document.querySelector(".fwd-q")?.focus();
  });
  document.body.appendChild(m);
  m.style.left = `${Math.max(8, Math.min(e.clientX, innerWidth - m.offsetWidth - 8))}px`;
  m.style.top = `${Math.max(8, Math.min(e.clientY, innerHeight - m.offsetHeight - 8))}px`;
  m.querySelector("button")?.focus({ preventScroll: true });
}
function msgMenuClose() { document.querySelector(".msg-menu")?.remove(); }
if (typeof document !== "undefined") {
  document.addEventListener("contextmenu", (e) => {
    const msg = e.target?.closest?.("[data-fwd-msg]");
    if (!msg || msg.closest(".mini") || !fwdMsgs.has(msg.dataset.fwdMsg)) return msgMenuClose();
    e.preventDefault();
    msgMenuOpen(e, msg);
  });
  document.addEventListener("pointerdown", (e) => { if (!e.target?.closest?.(".msg-menu")) msgMenuClose(); }, true);
  document.addEventListener("keydown", (e) => { if (e.key === "Escape" && document.querySelector(".msg-menu")) { e.stopPropagation(); msgMenuClose(); } }, true);
  document.addEventListener("wheel", msgMenuClose, { capture: true, passive: true });
  addEventListener("blur", msgMenuClose);
}
async function sendForward() {
  const f = forward, to = sessionOf(f?.to);
  if (!to) return;
  if (to.state === "deciding") return toast(`${to.project} is asking you something first. Answer that, then send.`);
  // Through the one box send (ui/box/send.js boxSend): the note, then the message; the menu shuts and its box empties
  // before it goes. Words only, nothing put back when it doesn't go: the toast says so.
  await boxSend({ sid: to.session_id }, "fwd", {
    guard: false, empty: true,
    before: (note) => { sheet = forward = null; return `${note ? `${note}\n\n` : ""}[Forwarded from the ${f.from} session]\n${f.text}`; },
    call: (text) => invoke("send_to_session", { sessionId: to.session_id, text, images: [] }),
    sent: () => toast(`Sent to ${to.project}`),
    failed: (e) => { toast(`Couldn't send to ${to.project}: ${e}`); return true; },
  });
}
/** Notification sounds: Cue's own three, two of macOS's, and none (see sounds.rs). */
const SOUNDS = [["pluck", "Pluck"], ["chime", "Chime"], ["rise", "Rise"], ["glass", "Glass"], ["ping", "Ping"], ["none", "None"]];
const seg = (key, cur, opts) => `<div class="seg">${opts.map(([v, l]) => `<button class="${JSON.stringify(v) === JSON.stringify(cur) ? "on" : ""}" data-set="${key}" data-val='${esc(JSON.stringify(v))}'>${esc(l)}</button>`).join("")}</div>`;
const toggle = (key, on) => `<button class="toggle ${on ? "on" : ""}" data-set="${key}" data-val="${!on}" role="switch" aria-checked="${on}" aria-label="${esc(key)}"><span></span></button>`;
const setRow = (title, sub, control) => `<div class="set-row"><div class="set-text"><div class="set-title">${title}</div>${sub ? `<div class="set-sub">${sub}</div>` : ""}</div>${control}</div>`;
/** Settings → Agents' sessions Cue runs: when an idle one's memory is freed, and cue-host. */
const newSessionRows = (st) => `
    ${setRow("Free an idle session's memory after", "A session Cue runs keeps its agent in memory while it waits. Idle this long, Cue ends the agent and keeps the session and its whole chat; your next message starts it again where it left off, a moment slower. Never one at work, asking you something, or with anything still running.", seg("hosted.rest_min", st.hosted?.rest_min ?? 30, [[15, "15 min"], [30, "30 min"], [60, "1 hour"], [0, "Never"]]))}
    ${hostRow()}`;
/** Settings → Agents' cue-host row: what it's doing, and Restart cue-host (twice: it ends every hosted agent). Asked
 *  again every few seconds while Settings shows it. */
let hostInfo = null, hostArm = false, hostAsked = 0;
function hostRow() {
  if (Date.now() - hostAsked > 5000) {
    hostAsked = Date.now();
    invoke("host_status").then((v) => { hostInfo = v; renderMain(); }).catch(() => {});
  }
  const h = hostInfo;
  if (!h) return "";
  const n = (k, one, many) => `${k} ${k === 1 ? one : many}`;
  const older = (h.older || []).reduce((sum, o) => sum + o.running, 0);
  const now = !h.reachable
    ? `Not running${h.inside_cue ? `: ${n(h.inside_cue, "session runs", "sessions run")} inside the Cue app meanwhile, and quitting Cue ends ${h.inside_cue === 1 ? "it" : "them"}` : ""}.`
    : `Running ${n(h.running, "session", "sessions")}${older ? `; an older cue-host finishes ${n(older, "more", "more")}, then stops` : ""}.`;
  // Machines Cue has reached this run: each one's cue-host, and what it runs.
  const there = (h.machines || []).map((m) => `${esc(m.machine)}: ${m.reachable ? n(m.running, "session", "sessions") : "not reachable now (its sessions carry on there)"}`);
  const machines = there.length ? ` On your machines: ${there.join("; ")}.` : "";
  const btn = `<button class="btn ${hostArm ? "deny" : ""}" data-act="host-restart">${hostArm ? "Click again to end every agent Cue runs on this Mac" : "Restart cue-host"}</button>`;
  return setRow("cue-host", `Keeps the sessions Cue runs going when Cue quits or updates. ${now}${machines} Restart ends every agent Cue runs on this Mac (a turn under way is cut off); each session comes back paused and resumes with your next message.`, btn);
}
/** Restart cue-host: the first click arms it, the second does it. */
function hostRestart() {
  if (!hostArm) { hostArm = true; return renderMain(); }
  hostArm = false;
  renderMain();
  invoke("host_restart").then(toast, (e) => toast(`Couldn't restart cue-host: ${e}`)).finally(() => { hostAsked = 0; renderMain(); });
}
/** Settings → General → Color: the window's one color (core/colors.js swatchPicker). */
const themeSwatches = () => `<div class="set-sw">${swatchPicker()}</div>`;
/** Settings rows an add-on adds (fetched when Settings opens; none without one). A group with a `tab` gets a
 *  tab of its own; the others show under Agents. */
let extSections = null;
function extLoad() {
  if (!extSections) { extSections = []; invoke("ext_settings").then((v) => { extSections = v || []; renderMain(); }, () => {}); }
  return extSections;
}
/** The add-on's groups in tab `tab` (null: those without one). */
function extRows(tab = null) {
  return extLoad().filter((g) => (g.tab || null) === tab).map((g) => `<div class="set-group">${esc(g.group)}</div>${(g.rows || []).map((r) =>
    `<div class="set-row ${r.art ? "with-art" : ""}"><div class="set-text"><div class="set-title">${esc(r.title)}</div>${r.sub ? `<div class="set-sub">${r.sub}</div>` : ""}</div>${r.art ? `<div class="set-art">${r.art}</div>` : ""}${r.pick ? extPick(r.pick) : ""}</div>${r.pick && extPickOpen === r.pick.id ? extMenu(r.pick) : ""}`).join("")}`).join("");
}
/** cue-voice said how it is (talk.rs "voice-status"): Settings, if open, takes its rows afresh. The ones shown stay
 *  until they come, so nothing blinks. */
function extReload() {
  if (sheet !== "settings") return;
  invoke("ext_settings").then((v) => { extSections = v || []; renderMain(); }, () => {});
}
/** An add-on row's choice: a few options side by side; more behind a button, listed under its row once
 *  clicked (`extPickOpen`: whose), in the sheet's own flow so nothing clips it. */
let extPickOpen = null;
function extPick(p) {
  const opts = p.options || [];
  if (opts.length <= 3) return `<div class="seg">${opts.map(([v, l]) => `<button class="${v === p.value ? "on" : ""}" data-ext-pick="${esc(p.id)}" data-val="${esc(v)}">${esc(l)}</button>`).join("")}</div>`;
  const cur = opts.find(([v]) => v === p.value) || opts[0] || ["", ""];
  const open = extPickOpen === p.id;
  return `<button class="xp-btn" data-ext-open="${esc(p.id)}" aria-haspopup="listbox" aria-expanded="${open}"><span class="xp-name">${esc(cur[1])}</span><span class="xp-caret">${open ? "▴" : "▾"}</span></button>`;
}
function extMenu(p) {
  return `<div class="xp-menu" role="listbox">${(p.options || []).map(([v, l]) => `<button role="option" aria-selected="${v === p.value}" class="xp-opt ${v === p.value ? "on" : ""}" data-ext-pick="${esc(p.id)}" data-val="${esc(v)}">${esc(l)}</button>`).join("")}</div>`;
}
/** Tell the add-on, then draw its rows afresh. */
function setExtPick(id, value) {
  extPickOpen = null;
  invoke("ext_set", { id, value }).then(() => { extSections = null; renderMain(); }, (e) => toast(`Couldn't change it: ${e}`));
}
/** Updates: what Cue found (from GitHub's latest release, checked by Cue itself). `offer`: a newer
 *  version found in the background, shown as a card until you update or put it off. `beta`: the channel the
 *  last check was on (Get beta builds), so switching it checks again. */
let upd = { current: "", version: "", notes: "", status: "", offer: false, beta: false };
const betaUpdates = () => state.settings?.updates?.beta === true;
async function checkUpdate() {
  upd = { ...upd, status: "checking", beta: betaUpdates() };
  renderMain();
  try { const r = await invoke("update_check"); upd = { ...upd, current: r.current, version: r.version || "", notes: r.notes || "", note: r.note || "", status: r.version ? "found" : "latest" }; }
  catch (e) { upd = { ...upd, status: `error:${e}` }; }
  renderMain();
}
/** Install and restart; first, unless `anyway`, asking when that would end sessions Cue runs itself. */
async function installUpdate(anyway = false) {
  const ends = anyway ? [] : await invoke("quit_check").catch(() => []);
  if (ends.length) { quitAsk = { why: "update", list: ends }; return renderMain(); }
  upd = { ...upd, status: "installing" };
  renderMain();
  try { await invoke("update_install"); } catch (e) { upd = { ...upd, status: `error:${e}` }; renderMain(); }
}
function updateRow() {
  const beta = betaUpdates();
  // The first time Settings opens, and again once Get beta builds is switched (not over a check or an install).
  if (!upd.status || (upd.beta !== beta && !["checking", "installing"].includes(upd.status))) checkUpdate();
  const st = upd.status;
  const sub = st === "checking" ? "Checking…" : st === "installing" ? `Installing Cue ${esc(upd.version)}. Cue restarts by itself when it's done.`
    : st === "found" ? `Cue ${esc(upd.version)} is out.${upd.notes ? ` ${esc(upd.notes.split("\n")[0].slice(0, 140))}` : ""}`
    : st === "latest" ? "You have the latest version." : st.startsWith("error:") ? esc(st.slice(6)) : "";
  const btn = st === "found" ? `<button class="btn primary" data-upd="install">Update and restart</button>`
    : `<button class="btn" data-upd="check" ${st === "checking" || st === "installing" ? "disabled" : ""}>Check for updates</button>`;
  // (A beta check with no beta out answers from stable, and says so: ipc/updates.rs NO_BETA.)
  const note = upd.note && (st === "found" || st === "latest") ? `${esc(upd.note)} ` : "";
  return setRow(`Cue ${esc(upd.current || "")}`, `${sub}${sub ? " " : ""}${note}Cue also looks by itself a minute after it opens, then every 6 hours.`, btn)
    + setRow("Get beta builds", "Newer versions a day or more before everyone else, to try them out first. Off: only the versions everyone gets.", toggle("updates.beta", beta));
}
/** The agents Cue connects to, as Settings rows (also the first-launch setup screen's). */
function agentRows() {
  const c = state.connections || {};
  const conn = (ok) => `<span class="conn ${ok ? "ok" : ""}"><i></i>${ok ? "connected" : "not connected"}</span>`;
  // Not connected but installed: one click does what install.sh does.
  const connBtn = (h, ok, present) => (ok || !present ? conn(ok) : `<button class="btn primary" data-connect="${h}">Connect</button>`);
  return `${setRow("Claude Code", c.claude?.ok ? "Sessions already open when you connected: type <code>/hooks</code> in each once (or restart it with <code>claude --resume</code>)." : c.claude?.present === false ? "Not installed on this Mac." : "Not connected yet. Connect adds Cue's hooks to <code>~/.claude/settings.json</code> (backed up first; your other settings stay).", connBtn("claude", c.claude?.ok, c.claude?.present !== false))}
    ${setRow("Codex", c.codex?.ok ? "Hooks installed. In Codex, run <code>/hooks</code> once to trust them." : c.codex?.present ? "Not connected yet. Connect adds Cue's hooks to <code>~/.codex/hooks.json</code> (backed up first)." : "Not installed on this Mac.", connBtn("codex", c.codex?.ok, c.codex?.present))}
    ${setRow("Pi", c.pi?.ok ? "New Pi sessions load the Cue extension. Replies go straight into the session." : c.pi?.present ? "Not connected yet. Connect adds Cue's extension to Pi." : "Not installed on this Mac.", connBtn("pi", c.pi?.ok, c.pi?.present))}`;
}
/** First launch: connect the agents you use (until Done). */
function setupSheet() {
  const todo = ["claude", "codex", "pi"].filter((h) => { const c = state.connections?.[h]; return c && !c.ok && c.present; });
  return `<div class="sheet setup-sheet"><div class="sheet-head"><h3>Connect your agents</h3></div><div class="sheet-body">
    <p class="setup-lede">Cue shows you what your coding agents need from you: a finished turn, a permission, a question. Connect the ones you use. You can change this later in Settings.</p>
    ${agentRows()}
    <div class="setup-foot">${todo.length > 1 ? `<button class="btn" data-connect-all>Connect all</button>` : ""}<button class="btn primary" data-setup-done>Done</button></div>
  </div></div>`;
}
// ---------- + New → Machine: other machines to run sessions on, over SSH ----------
let machinesList = null;            // null until asked
const machineState = new Map();     // name -> what its check found, or "checking"
const TOOL_NAMES = { claude: "Claude Code", codex: "Codex", pi: "Pi", tmux: "tmux", git: "git" };
function loadMachines() {
  machinesList = machinesList || [];
  invoke("machines_list").then((l) => {
    machinesList = l;
    for (const m of l) if (!machineState.has(m.name)) checkMachine(m.name);
    // New Desk, open, picks the machine its folder is on (#1020).
    if (typeof ndMachDraw === "function") ndMachDraw();
    renderMain();
  }).catch(() => {});
}
function checkMachine(name) {
  machineState.set(name, "checking");
  renderMain();
  return invoke("machine_check", { name }).then((r) => machineState.set(name, r), (e) => machineState.set(name, { ok: false, error: String(e) })).then(() => {
    const st = machineState.get(name);
    // Connected, with Claude Code or Codex there: Cue's hooks for them (only those; it installs nothing).
    if (st?.ok && (st.tools?.claude || st.tools?.codex)) setupHooks(name, st.tools);
    renderMain();
    return st;
  });
}
/** What setting up Cue's hooks on a machine did (shown under it): lines, or an error. */
const machineHooks = new Map();
async function setupHooks(name, tools) {
  try {
    const did = await invoke("machine_setup", { name, tools });
    if (did.length) {
      machineHooks.set(name, [...did, "Sessions already open there pick them up after /hooks (or a restart)"]);
      toast(`${name}: ${did.join("; ")}`);
    } else if (!machineHooks.has(name)) machineHooks.set(name, ["Cue's hooks are set up there"]);
  } catch (e) { machineHooks.set(name, [`Couldn't set up Cue's hooks there: ${e}`]); }
  renderMain();
}
/** After Log in: check every 3 s (for 2 minutes) until the connection you opened is there. */
async function watchLogin(name) {
  for (let n = 0; n < 40; n++) {
    await new Promise((r) => setTimeout(r, 3000));
    if (!machinesList?.some((m) => m.name === name)) return;
    if ((await checkMachine(name))?.ok) return toast(`Connected to ${name}`);
  }
}
async function machAct(act, name) {
  try {
    if (act === "add") {
      const host = draft("mc-host").text.trim();
      if (!host) return toast("Type its SSH alias or user@host first");
      const m = await invoke("machine_add", { host, name: "" });
      draft("mc-host").text = "";
      machinesList = [...(machinesList || []), m];
      toast(`Added ${machShort(m.name)}`);
      // Added from + New: it's the machine this session starts on.
      if (nfAdding) { nfAdding = false; setNewMachine(m.name); draft("new-cwd").text = machineFolders(m.name)[0] || ""; }
      return checkMachine(m.name);
    }
    if (act === "remove") {
      await invoke("machine_remove", { name });
      machinesList = (machinesList || []).filter((m) => m.name !== name);
      machineState.delete(name);
      if (newMachine === name) setNewMachine("");
      toast(`Removed ${machShort(name)}`);
      return renderMain();
    }
    if (act === "check") return checkMachine(name);
    if (act === "rename") {
      machRenaming = machRenaming === name ? null : name;
      draft("mc-label").text = (machinesList || []).find((m) => m.name === name)?.label || "";
      renderMain();
      return machRenaming && document.querySelector('[data-text="mc-label"]')?.focus();
    }
    if (act === "rename-save") {
      const m = await invoke("machine_rename", { name, label: draft("mc-label").text });
      machinesList = (machinesList || []).map((x) => x.name === name ? m : x);
      machRenaming = null;
      toast(`Shown as ${machShort(name)} from now on`);
      return renderMain();
    }
    if (act === "login") {
      await invoke("machine_login", { name });
      toast(`Log in to ${name} in the terminal tab Cue opened. Cue never sees what you type there.`);
      return watchLogin(name);
    }
  } catch (e) { toast(`Couldn't: ${e}`); }
}
/** + New, under the Machine row when a machine is picked: how it stands, what's installed there (and how
 *  you'd install the rest yourself: Cue never installs anything on a machine), and Log in / Check / Remove. */
/** The machine whose Rename field is open in + New (null: none). */
let machRenaming = null;
function machinePanel(name) {
  const m = (machinesList || []).find((x) => x.name === name);
  if (!m) return "";
  const st = machineState.get(name);
  const checking = !st || st === "checking";
  const status = checking ? `<span class="mc-st">Checking…</span>`
    : st.ok ? `<span class="mc-st ok">Connected${st.os ? ` · ${esc(st.os)}` : ""}</span>`
    : st.needs_login ? `<span class="mc-st warn">Needs you to log in once</span>`
    : `<span class="mc-st bad">Can't reach it</span>`;
  const tools = !checking && st.ok ? `<div class="mc-tools">${Object.entries(TOOL_NAMES).map(([k, l]) => `<span class="mc-tool ${st.tools?.[k] ? "has" : ""}">${st.tools?.[k] ? "✓" : "–"} ${l}</span>`).join("")}</div>`
    : !checking && st.error ? `<div class="set-sub mono">${esc(st.error)}</div>` : "";
  const missing = !checking && st.ok ? Object.keys(TOOL_NAMES).filter((k) => !st.tools?.[k]) : [];
  const lines = [...(machineHooks.get(name) || []).map(esc), ...missing.map((k) => `${esc(TOOL_NAMES[k])} isn't installed there. To install it, run there: <code>${esc(st.help?.[k] || "")}</code>`)];
  const report = lines.length ? `<ul class="mc-report">${lines.map((l) => `<li>${l}</li>`).join("")}</ul>` : "";
  return `<div class="nf-row nf-note"><span></span><div class="nf-mpanel"><div class="nf-mhead"><span class="dim mono">${esc(m.host)}</span>${status}<span class="grow"></span>${!checking && st.needs_login ? `<button class="btn small primary" data-mach="login" data-name="${esc(name)}">Log in</button>` : ""}<button class="btn small" data-mach="rename" data-name="${esc(name)}">Rename</button><button class="btn small" data-mach="check" data-name="${esc(name)}">Check</button><button class="btn small" data-mach="remove" data-name="${esc(name)}">Remove</button></div>${machRenaming === name ? `<div class="mc-add"><input class="nf-in" data-text="mc-label" placeholder="${esc(m.name)}" spellcheck="false" autocomplete="off" value="${esc(draft("mc-label").text)}"/><button class="btn small primary" data-mach="rename-save" data-name="${esc(name)}">Save</button><button class="btn small" data-mach="rename" data-name="${esc(name)}">Cancel</button></div><span class="nf-hint wrap">What Cue shows for it everywhere. Empty: back to its own name.</span>` : ""}${tools}${report}</div></div>`;
}
/** Settings, in tabs so no one page runs long. The last tab you looked at opens next time. */
/** Settings → General → Reset projects: what's been changed about which project a session is in, undone
 *  after a confirm in place (`projResetAsk`) that says what goes and what stays. */
let projResetAsk = false;
function projResetRows() {
  const p = state.settings?.project || {};
  const n = (o) => Object.keys(o || {}).length, s = (k, one, many) => `${k} ${k === 1 ? one : many}`;
  const f = n(p.folders), m = n(p.moves), r = n(p.names);
  const what = [f && s(f, "folder put in a project", "folders put in projects"), m && s(m, "session moved to another project", "sessions moved to other projects"), r && s(r, "project renamed", "projects renamed")].filter(Boolean);
  const row = setRow("Reset projects", "Every session back in its own folder's project: its git repository's name, or its folder's.", `<button class="btn" data-proj-reset="ask">Reset projects…</button>`);
  if (!projResetAsk) return row;
  const ask = what.length
    ? `<div class="set-confirm"><div class="end-text">This undoes ${esc(what.join(", "))}. Project colors and pins, sessions, history and actions stay as they are.</div><div class="row-btns"><span class="grow"></span><button class="btn" data-proj-reset="no">Cancel</button><button class="btn deny" data-proj-reset="yes">Reset projects</button></div></div>`
    : `<div class="set-confirm"><div class="end-text">Nothing to reset: every session is already in its own folder's project.</div><div class="row-btns"><span class="grow"></span><button class="btn" data-proj-reset="no">OK</button></div></div>`;
  return row + ask;
}
function projReset() {
  const p = ((state.settings ||= {}).project ||= {});   // shown now; Cue's next update says the same
  for (const k of ["folders", "moves", "names"]) { p[k] = {}; setSetting(`project.${k}`, {}); }
  for (const x of [...state.sessions, ...state.items, ...state.history, ...(state.parked || [])]) if (x.folder_project) x.project = x.folder_project;
  projResetAsk = false;
  toast("Projects reset: every session is in its own folder's project");
  renderMain();
}
document.addEventListener("click", (e) => {
  const b = e.target.closest?.("[data-proj-reset]");
  if (!b) return;
  e.stopPropagation();
  const v = b.dataset.projReset;
  if (v === "yes") return projReset();
  projResetAsk = v === "ask";
  renderMain();
}, true);
/** Settings → General → Privacy: your names and emails (`owner.names`), one per line or comma-separated; Cue won't
 *  push a commit that contains them (desk/hub/landing/push_check.rs). What you're typing is kept across redraws
 *  (`ownerNamesEdit`) and saved when you leave the field (app/inputs.js). */
let ownerNamesEdit = null;
const ownerNamesList = (text) => text.split(/[\n,]/).map((n) => n.trim()).filter(Boolean);
function ownerNamesRow(st) {
  const now = (st.owner?.names || []).join("\n");
  return setRow("Keep out of pushes", "Your names and emails, one per line. Cue won't push a commit that contains them.", `<textarea class="names-in" data-owner-names rows="3" spellcheck="false" autocomplete="off" aria-label="Your names and emails">${esc(ownerNamesEdit ?? now)}</textarea>`) + foundWordsLine();
}
/** Under it, read-only: the words Cue finds by itself (your Mac and Claude accounts' names; your private projects'
 *  names, kept out of a public project's pushes), asked for each time Settings opens (`push_words_found`). */
let foundWords = null, foundAsked = 0;
function foundWordsLine() {
  if (Date.now() - foundAsked > 30000) {
    foundAsked = Date.now();
    invoke("push_words_found").then((v) => { foundWords = v || null; renderMain(); }).catch(() => {});
  }
  const mine = foundWords?.mine || [], projects = foundWords?.projects || [];
  if (!mine.length && !projects.length) return "";
  const parts = [mine.length ? mine.map(esc).join(", ") : "", projects.length ? `in public projects, ${projects.map(esc).join(", ")}` : ""].filter(Boolean);
  return `<div class="set-row"><div class="set-text"><div class="set-sub" data-found-words>Cue also keeps out: ${parts.join("; ")}</div></div></div>`;
}
function saveOwnerNames() {
  if (ownerNamesEdit == null) return;
  const list = ownerNamesList(ownerNamesEdit);
  ownerNamesEdit = null;
  if (JSON.stringify(list) !== JSON.stringify(state.settings?.owner?.names || [])) setSetting("owner.names", list);
}
const SET_TABS = [["general", "General"], ["agents", "Agents"], ["chat", "Chat"], ["voice", "Voice"], ["insights", "Insights"], ["usage", "Usage"]];
let setTab = (() => { try { return localStorage.getItem("cue.setTab") || "general"; } catch { return "general"; } })();
// Settings' General tab: updates, look, notifications, the Mac, projects and privacy.
function setGeneralPane(st) {
  return `
    <div class="set-group">Updates</div>
    ${updateRow()}
    <div class="set-group">Look</div>
    ${setRow("Appearance", "Moss, light or dark. System follows macOS.", seg("appearance.mode", st.appearance?.mode ?? "system", [["system", "System"], ["light", "Light"], ["dark", "Dark"]]))}
    ${setRow("Color", "The window's color, the same for every project. Moss is Cue's own.", themeSwatches())}
    ${setRow("Text size", "Everything in the window, bigger or smaller. ⌘+ and ⌘− step through these, ⌘0 goes back to Default.", seg("appearance.zoom", st.appearance?.zoom ?? 1, ZOOMS))}
    <div class="set-group">Notifications</div>
    ${setRow("Test", "Cue waits a minute: still waiting then, the notification comes (never while you're looking at it, here or in the mini window). This sends one now: if nothing appears, check System Settings → Notifications → Cue.", `<button class="btn" data-act="test-notify">Send a test notification</button>`)}
    ${setRow("Finished", "A session finished its turn and is waiting on you.", toggle("notify.finished", st.notify?.finished ?? true))}
    ${setRow("Asks me", "A permission or a question.", toggle("notify.decisions", st.notify?.decisions ?? true))}
    ${setRow("Heads-ups", "A cache about to run out, a session with no new output, a background task that failed, a usage limit.", toggle("notify.cold", st.notify?.cold ?? true))}
    ${setRow("Sound", "What every notification plays. Click one to hear it.", seg("notify.sound", st.notify?.sound ?? "pluck", SOUNDS))}
    <div class="set-group">Mac</div>
    ${setRow("Mini window", "Cue at the edge of your screen while you work in another app: what needs you, newest first, and its whole chat with a box to answer it. It steps aside while this window is in front.", seg("mini.mode", st.mini?.mode ?? "off", [["off", "Off"], ["rail", "Right edge"], ["notch", "Notch"]]))}
    ${setRow("Open at login", "Start Cue when you log in to your Mac. It's listed under System Settings → General → Login Items.", toggle("login.open", st.login?.open ?? false))}
    <div class="set-group">Projects</div>
    ${projResetRows()}
    <div class="set-group">Privacy</div>
    ${ownerNamesRow(st)}`;
}
// Settings' Chat tab: quick phrases, steps, context and history (`keep`: how many History keeps).
function setChatPane(st, keep) {
  return `
    <div class="set-group">Quick phrases</div>
    ${setRow("Above the text box", `Click one to send it as its own message; anything you've typed stays in the box. Up to 4. Empty a field to remove it.`, `<div class="quick-edit">${[0, 1, 2, 3].map((n) => `<input class="qp-in" data-quick-edit id="qp-${n}" value="${esc(qpEdit ? qpEdit[n] : phrases()[n] || "")}" maxlength="40" placeholder="${n < phrases().length ? "" : "Add one"}" aria-label="Quick phrase ${n + 1}"/>`).join("")}</div>`)}
    <div class="set-group">Steps</div>
    ${setRow("Steps in the chat", "What the agent did between your message and its reply, read from its transcript when you look. One line each: click a step for its output or diff.", seg("steps.mode", st.steps?.mode ?? "line", [["line", "One line each"], ["all", "Everything"], ["hidden", "Hidden"]]))}
    ${setRow("Bullets with a clock", "Trying out a new look. Each thing it says while it works becomes a bullet, with when it started on the left; the one it's on pulses with its running step under it. A line's steps open from its \"N steps\". The count stays in a bar at the top while it works.", toggle("steps.bullets", st.steps?.bullets ?? false))}
    <div class="set-group">Context</div>
    ${setRow("Earlier in this session", "How many past exchanges (what it said or asked, what you answered) each item keeps.", seg("context.keep", st.context?.keep ?? 5, [[5, "5"], [10, "10"], [20, "20"]]))}
    ${setRow("When a Stop hook makes the agent continue, the item shows", "The answer: the agent's final reply, with the hook's output (e.g. a checklist) tucked underneath. The last message: whatever it wrote last, usually the hook's output.", seg("turn.mode", st.turn?.mode ?? "answer", [["answer", "The answer"], ["last", "The last message"]]))}
    <div class="set-group">History</div>
    ${setRow("Keep the last", `${state.history.length.toLocaleString()} saved now · ~/.cue/history.jsonl`, `<div style="display:flex;gap:8px;align-items:center">${seg("history.keep", keep, [[100, "100"], [300, "300"], [1000, "1,000"], [5000, "5,000"]])}<input class="num" type="number" min="10" step="50" value="${keep}" data-keep-custom aria-label="Custom history size"/></div>`)}`;
}
function settingsSheet() {
  const st = state.settings || {};
  const c = state.connections || {};
  const keep = st.history?.keep ?? 300;
  // The add-on's own tabs after Cue's; its groups in a tab Cue has too (Voice) go under Cue's own rows there.
  const tabs = [...SET_TABS, ...[...new Set(extLoad().map((g) => g.tab).filter(Boolean))].filter((t) => !SET_TABS.some(([, l]) => l === t)).map((t) => [`ext:${t}`, t])];
  const tab = tabs.some(([k]) => k === setTab) ? setTab : "general";
  const pane = {
    general: setGeneralPane(st),
    agents: `
    <div class="set-group">Connected agents</div>
    ${agentRows()}
    ${extRows()}
    <div class="set-group">Sessions</div>
    ${newSessionRows(st)}
    ${c.pi?.present === false ? "" : `<div class="set-group">Pi</div>
    ${setRow("Ask me before", "Pi doesn't ask on its own; Cue's extension adds the prompt.", seg("pi.gate", st.pi?.gate ?? "dangerous", [["dangerous", "Risky commands"], ["all", "Every command & edit"], ["off", "Never"]]))}`}
    <div class="set-group">Agents driving agents</div>
    ${setRow("Show sessions another agent drives in Waiting", "Off: when a helper agent finishes (one another agent started and labelled with CUE_DRIVEN_BY), its lead handles it, so it stays in Working as \"waiting on its lead\" with no item or notification. Turn on to treat them like your own sessions.", toggle("agents.show_driven", st.agents?.show_driven ?? false))}`,
    chat: setChatPane(st, keep),
    voice: voiceSettings() + extRows("Voice"),
    insights: insSettings(st) + tipsSettings(st),
    usage: `
    <div class="set-group">Usage</div>
    ${setRow("Show Claude Code's limits", "The 5-hour and weekly meters from your Claude plan.", toggle("usage.claude", st.usage?.claude ?? true))}
    ${setRow("Show Codex's limits", "Your Codex plan limits, read from local sessions. Updates when Codex reports usage.", toggle("usage.codex", st.usage?.codex ?? true))}
    ${setRow("Usage file", `Your own meters beside your agents' limits: a CSV you keep up to date (a proxy's budget, credits, tokens). Header <code>label,spent,limit,unit,resets_at</code>, then up to 3 rows; only <code>spent</code> is required. Cue only reads it, whenever it changes.`, `<input class="path-in" id="usage-file" data-usage-file value="${esc(st.usage?.file || "~/.cue/usage.csv")}" spellcheck="false" aria-label="Usage file"/>`)}`,
  }[tab] ?? extRows(tab.slice(4));
  return `<div class="sheet"><div class="sheet-head"><h3>Settings</h3>${upd.current ? `<span class="set-ver">Cue ${esc(upd.current)}</span>` : ""}<span class="grow"></span><kbd>Esc</kbd></div><div class="set-tabs seg" role="tablist">${tabs.map(([k, l]) => `<button role="tab" class="${tab === k ? "on" : ""}" aria-selected="${tab === k}" data-act="set-tab" data-tab="${k}">${l}</button>`).join("")}</div><div class="sheet-body">
    ${pane}
  </div></div>`;
}
