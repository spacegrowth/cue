// ---------- The Agents and Scripts tabs: a session's background work, all of it ----------
// Beside Chat and Activity, always there: Agents (every agent of it, any kind, grouped by who
// started it: its crew, its own agents; agents.js agentsPage) and Scripts (the shell commands it ran in the background:
// what runs or failed, then what's over folded under "N done ›"). Each tab shows a live dot and how many aren't done
// while any aren't. A click opens one in full (chat/helpers.js helperPane); ‹ Agents / ‹ Scripts comes back here. The
// live feed keeps a session's newest few; "Show earlier" reads its whole transcript for the rest, only once asked, and
// an earlier one is read in full only when it's opened.
// Its open tab is kept with every chat's (chat/tabs.js chatTabOf, by chatTabBoardKey) and drawn in the one tab row
// (extensions.js sessTabsOf); its registry (CHAT_TABS) has Agents and Scripts (their counts: bgUndone, bgScriptCounts).
const BG_TABS = ["activity", "decisions", "agents", "scripts"];
const bgEarlier = new Map();   // sid → { loading, list, err }: the session's whole history, once asked for
const bgOpened = new Map();    // "sid|id" → an earlier one in full (null while it's read)

/** The tab of this file session `sid` shows on the Board ("agents", "scripts", "activity"), or "". */
const bgTabOf = (sid) => { const t = chatTabOnBoard(sid); return BG_TABS.includes(t) ? t : ""; };
/** The open tab's name ("Agents"), for its full view's way back; "" when it isn't open. */
const bgTabName = (sid) => ({ agents: "Agents", scripts: "Scripts" })[bgTabOf(sid)] || "";

/** How many of the session's agents aren't done: asking you, a review waiting, at work (the Agents tab's count). */
function bgUndone(sid) {
  const g = agentGroups(agentsOf(sid, bgAll(sid)));
  return g.needs.length + g.ready.length + g.working.length;
}
/** Its scripts running (`r`) and, none running, those failed since its turn ended (`f`, #867): the Scripts tab's count. */
function bgScriptCounts(sid) {
  // Cue updating itself counts as one of every chat's running scripts (#963).
  const r = bgAll(sid).filter((h) => h.script && helperRunning(h)).length + (cueInstallFor(sid)?.run ? 1 : 0);
  return { r, f: r ? 0 : bgFailedScripts(sid).length };
}
/** Activity (#872), next to Chat as on the Desk: Cue's messages to the session (hand-offs, Reopened, done…) and its
 *  Desk lines, which its chat leaves out (chat/pane.js activeChat). Its page: its rows as the Desk's session page lists
 *  them (desk/page.js deskSessActivity, deskActRowHtml), newest first. */
function bgActPage(sid) {
  const d = deskForSession(sid), rows = deskSessActivity(sid, d);
  return `<div class="dk-moves bg-acts">${rows.length ? rows.map((r) => deskActRowHtml(r, d)).join("") : `<div class="bg-empty">Nothing yet.</div>`}</div>`;
}
/** Where open tab `tab`'s page (`html`: Activity, Agents or Scripts) goes, in place of the chat (extensions.js
 *  placeExt hides the chat under it); not while one is open in full. Named by session and tab, so each keeps its own
 *  scroll (app/render.js puts a box back by its data-*). */
const bgSlot = (sid, tab, html) => (sid && !helperViewed(sid) ? `<div class="bg-slot" data-bg-slot="${esc(sid)}:${tab}">${html}</div>` : "");

/** The session's background work: the live feed's, with the earlier ones its history adds (live wins). */
function bgAll(sid) {
  const live = helpersOf(sid), ids = new Set(live.map((h) => h.id));
  return [...live, ...(bgEarlier.get(sid)?.list || []).filter((h) => !ids.has(h.id))];
}
/** Running first (oldest first), then what's over (newest first). */
const bgOrder = (a, b) => (helperRunning(b) - helperRunning(a)) || (helperRunning(a) ? a.started_ms - b.started_ms : (b.finished_ms || b.last_ms || b.started_ms) - (a.finished_ms || a.last_ms || a.started_ms));

function bgPage(sid, tab) {
  if (tab === "activity") return bgActPage(sid);
  const rows = agentsPage(sid, bgAll(sid), tab === "scripts" ? "scripts" : "agents");
  const e = bgEarlier.get(sid);
  const more = e?.list ? "" : e?.loading ? `<div class="bg-more dim">Reading the session's transcript…</div>` : `<button class="bg-more" data-bg-earlier="${esc(sid)}">Show earlier</button>${e?.err ? `<span class="dim"> · couldn't read it: ${esc(e.err)}</span>` : ""}`;
  return `<div class="bg-page">${rows || `<div class="bg-empty">No ${tab === "scripts" ? "scripts" : "agents"} in this session yet.</div>`}${more}</div>`;
}

/** An earlier one (not in the live feed) for its full view: read once from the session's transcript, when it's opened,
 *  whether or not Show earlier listed it (a finished crew member's row opens it straight away, #1302). `from`: the
 *  session whose transcript has it, when that's another (a crew member carried over a handoff ran in its old lead).
 *  Not found (or not yet: the live feed may still bring it): remembered as false, so it isn't read again on every draw. */
function bgFull(sid, id, from = "") {
  const k = `${sid}|${id}`;
  if (bgOpened.has(k)) return bgOpened.get(k) || null;
  bgOpened.set(k, null);
  const miss = () => bgOpened.set(k, false);
  invoke("session_bg_helper", { sessionId: from || sid, id })
    .then((h) => { if (h) { bgOpened.set(k, h); renderMain(); } else miss(); })
    .catch(miss);
  return null;
}

function bgShowEarlier(sid) {
  bgEarlier.set(sid, { loading: true });
  renderMain();
  invoke("session_bg_history", { sessionId: sid })
    .then((list) => bgEarlier.set(sid, { list: list || [] }))
    .catch((x) => bgEarlier.set(sid, { err: String(x || "unknown") }))
    .finally(renderMain);
}

document.addEventListener("click", (e) => {
  const tab = e.target.closest?.("[data-bg-tab]");
  if (tab) {
    e.stopPropagation();
    const sid = tab.dataset.sid;
    chatTabSetBoard(sid, tab.dataset.bgTab);
    helperView = null;
    return renderMain();
  }
  // An Agents tab group's done ones, folded under "N done ›", shown or folded again.
  const fold = e.target.closest?.("[data-ag-done]");
  if (fold) {
    e.stopPropagation();
    const k = fold.dataset.agDone;
    if (!agentsDoneOpen.delete(k)) agentsDoneOpen.add(k);
    return renderMain();
  }
  const more = e.target.closest?.("[data-bg-earlier]");
  if (more) { e.stopPropagation(); bgShowEarlier(more.dataset.bgEarlier); }
}, true);
