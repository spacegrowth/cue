// ---------- The Agents and Scripts tabs: a session's background work, all of it ----------
// Beside Chat and Activity, always there: Agents (every agent of it, any kind, grouped by who
// started it: its crew, its own agents; agents.js agentsPage) and Scripts (the shell commands it ran in the background:
// what runs or failed, then what's over folded under "N done ›"). Each tab shows a live dot and how many aren't done
// while any aren't. A click opens one in full (chat/helpers.js helperPane); ‹ Agents / ‹ Scripts comes back here. The
// live feed keeps a session's newest few; "Show earlier" reads its whole transcript for the rest, only once asked, and
// an earlier one is read in full only when it's opened.
const bgTabOn = new Map();     // sid → "agents" | "scripts" | "activity": the tab it shows
const bgEarlier = new Map();   // sid → { loading, list, err }: the session's whole history, once asked for
const bgOpened = new Map();    // "sid|id" → an earlier one in full (null while it's read)

/** The open tab's name ("Agents"), for its full view's way back; "" when it isn't open. */
const bgTabName = (sid) => ({ agents: "Agents", scripts: "Scripts" })[bgTabOn.get(sid)] || "";

/** The tabs' buttons: Activity, then Agents only for a session with background work (or the tab open): a live dot
 *  and how many aren't done (asking you, a review waiting, at work, its scripts running) while any aren't; none, and a
 *  script failed since its turn ended: red "1 failed" (#867). */
function bgTabBtn(sid) {
  const all = bgAll(sid), tab = bgTabOn.get(sid);
  const ags = agentsOf(sid, all), g = agentGroups(ags), scripts = all.filter((h) => h.script);
  // Agents: a live dot and how many aren't done (asking you, a review waiting, at work) while any aren't.
  const n = g.needs.length + g.ready.length + g.working.length;
  // Both tabs are always there, so they don't come and go: an empty one says so.
  const agents = `<button class="stab ${tab === "agents" ? "on" : ""}" data-bg-tab="agents" data-sid="${esc(sid)}">Agents${n ? `<span class="stab-n"><span class="dot-live"></span>${n}</span>` : ""}</button>`;
  // Scripts: a live dot and how many run; none running and one failed since its turn ended: red "1 failed" (#867).
  const r = scripts.filter(helperRunning).length, f = r ? 0 : bgFailedScripts(sid).length;
  const scr = `<button class="stab ${tab === "scripts" ? "on" : ""}" data-bg-tab="scripts" data-sid="${esc(sid)}">Scripts${r ? `<span class="stab-n"><span class="dot-live"></span>${r}</span>` : f ? `<span class="stab-n bad">${f} failed</span>` : ""}</button>`;
  return bgActTabBtn(sid) + agents + scr;
}
/** Activity (#872), next to Chat as on the Desk: Cue's messages to the session (hand-offs, Reopened, done…) and its
 *  Desk lines, which its chat leaves out (chat/pane.js activeChat). Always there, as on the Desk (#898). */
function bgActTabBtn(sid) {
  const on = bgTabOn.get(sid) === "activity";
  return `<button class="stab ${on ? "on" : ""}" data-bg-tab="activity" data-sid="${esc(sid)}">Activity</button>`;
}
/** The Activity tab's page: its rows as the Desk's session page lists them (desk/page.js deskSessActivity,
 *  deskActRowHtml), newest first. */
function bgActPage(sid) {
  const d = deskForSession(sid), rows = deskSessActivity(sid, d);
  return `<div class="dk-moves bg-acts">${rows.length ? rows.map((r) => deskActRowHtml(r, d)).join("") : `<div class="bg-empty">Nothing yet.</div>`}</div>`;
}
/** Where the open tab's page goes, in place of the chat (extensions.js placeExt hides the chat under it);
 *  not while one is open in full. */
const bgSlot = (sid) => (sid && bgTabOn.has(sid) && !helperViewed(sid) ? `<div class="bg-slot" data-bg-slot>${bgPage(sid, bgTabOn.get(sid))}</div>` : "");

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

/** An earlier one (not in the live feed) for its full view: read once, when it's opened. */
function bgFull(sid, id) {
  if (!(bgEarlier.get(sid)?.list || []).some((h) => h.id === id)) return null;
  const k = `${sid}|${id}`;
  if (bgOpened.has(k)) return bgOpened.get(k);
  bgOpened.set(k, null);
  invoke("session_bg_helper", { sessionId: sid, id })
    .then((h) => { if (h) { bgOpened.set(k, h); renderMain(); } else bgOpened.delete(k); })
    .catch(() => bgOpened.delete(k));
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
    extTabOf.delete(sid);
    bgTabOn.set(sid, tab.dataset.bgTab);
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
