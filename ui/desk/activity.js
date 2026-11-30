// Cue UI desk — Activity: the lead's and Cue's moves on a Desk (today's and older ones loaded as you scroll, Clear), its
// search and filters, an item's own activity, and the side panel's and page's activity lists.
// Split from desk/page.js; loaded right after it (index.html, mini.html).
/** Activity (#374; "Dispatcher Actions" from #390 to #688): every move the lead made on its own, kept until you clear it. Today's come with the
 *  Desk's state; older ones load from Cue (desk_moves) as you scroll: { items, end, loading } a Desk each. */
const deskMovePages = new Map(), deskMovesShown = new Map();
const DESK_MOVES_STEP = 30;
/** Desk `d`'s moves, newest first: today's and those loaded, none from before you last cleared the list. */
function deskMovesList(d) {
  const from = d.moves_cleared || 0, byId = new Map();
  for (const x of (deskMovePages.get(d.project)?.items || []).concat((d.decisions || []).filter((x) => x.act))) if (x.at * 1000 > from) byId.set(x.id, x);
  return [...byId.values()].sort((a, b) => b.at - a.at || (a.id < b.id ? 1 : a.id > b.id ? -1 : 0));
}
/** The next moves older than the list's last. */
async function deskMovesFetch(project) {
  const pg = deskMovePages.get(project) || { items: [], end: false, loading: false };
  deskMovePages.set(project, pg);
  if (pg.end || pg.loading) return;
  pg.loading = true;
  const last = pg.items.at(-1);
  try {
    const got = await invoke("desk_moves", { project, beforeMs: last ? last.at * 1000 : null, beforeId: last?.id ?? null, take: DESK_MOVES_STEP * 2 });
    pg.items.push(...got);
    pg.end = got.length < DESK_MOVES_STEP * 2;
  } catch (e) { console.error(e); pg.end = true; }
  pg.loading = false;
  if (deskSelection() === project && view === "desk") renderMain();
}
/** The list's end came into view: more moves shown, the next ones fetched ahead. */
function deskMovesMore(project) {
  const pg = deskMovePages.get(project);
  const all = deskMovesList(deskOf(project)).length, n = deskMovesShown.get(project) || DESK_MOVES_STEP;
  if (all > n) { deskMovesShown.set(project, n + DESK_MOVES_STEP); renderMain(); }
  if (!pg?.end && all < n + DESK_MOVES_STEP * 2) deskMovesFetch(project);
}
let deskMovesSeen = null;
/** Watches the moves list's end (after each draw): in view, more. */
function deskMovesWatch() {
  deskMovesSeen?.disconnect();
  const end = document.querySelector(".dk-moves [data-desk-moves-more]"), box = end?.closest(".dk-pane");
  if (!end || typeof IntersectionObserver === "undefined") return;
  const project = end.dataset.deskMovesMore;
  deskMovesSeen = new IntersectionObserver((es) => { if (es.some((e) => e.isIntersecting)) { deskMovesSeen.disconnect(); deskMovesMore(project); } }, { root: box, rootMargin: "0px 0px 240px 0px" });
  deskMovesSeen.observe(end);
}
/** Clear pressed once: it asks before the list goes. */
let deskMovesClearing = null;
async function deskMovesClear(project) {
  if (deskMovesClearing !== project) { deskMovesClearing = project; renderMain(); return; }
  deskMovesClearing = null;
  try { await invoke("desk_moves_clear", { project }); } catch (e) { console.error(e); }
  deskMovePages.set(project, { items: [], end: true, loading: false });
  deskMovesShown.delete(project);
  renderMain();
}
/** Desk `d`'s Activity, newest first: the lead's own moves (deskMovesList, { x }), every Desk line out of its chats
 *  (desk/runs.js dkActivityOf, { line }): the lead's, and each of its sessions', worked out from their messages, and
 *  each Ready to check (d.checks, { c }: its DONE, then sent back or looked right). None of these is in a chat (#789):
 *  this is where they are. A routing call the lead said in its reply as a DECIDED line (#420) is listed once, as that
 *  line. Nothing from before you last cleared it. */
function deskActivity(d) {
  const lead = deskLead(d)?.sid, from = d.moves_cleared || 0;
  const sids = [...new Set([lead, ...(state.sessions || []).map((s) => s.session_id).filter((sid) => sid !== lead && deskHasSession(d, sid))])].filter(Boolean);
  const lines = sids.flatMap((sid) => dkActivityOf(sid).filter((r) => !/^act:/.test(r.key) && r.at > from).map((r) => ({ at: r.at, line: r })));
  // The calls its replies said (their DECIDED lines' words), so a call isn't listed again as a move.
  const said = new Set(lines.filter((r) => r.line.sid === lead).flatMap((r) => r.line.calls.map(deskCallWords)));
  const moves = deskMovesList(d).filter((x) => !(x.act === "call" && said.has(deskCallWords(esc(x.text)))));
  const checks = (d.checks || []).filter((c) => c.at > from).map((c) => ({ at: c.at, c }));
  return moves.map((x) => ({ at: x.at * 1000, x })).concat(lines, checks).sort((a, b) => b.at - a.at);
}
/** The kinds of move Activity's filter offers (#789), in its order: [key, its word, the marks and acts that are it,
 *  words that say it when a row has no mark of its own (Cue's messages)]. One that fits none is "Other". */
const DESK_ACT_KINDS = [
  ["ready", "Ready to check", ["ready", "done", "looks_right"], /ready to check|waiting for install|looks right|\bis done\b/i],
  ["back", "Sent back", ["send_back", "reopen", "not-done", "stopped"], /sent .*back|went back|reopen|not done|stopped|couldn't start/i],
  ["route", "Routed", ["route", "start", "start_now", "start_on", "answer", "reorder", "land-first", "copy-first"], /\bgave\b|\broute|\bstarted\b|waits on|put first|moved up/i],
  ["land", "Landed", ["close", "take-copy", "copy"], /landed|committed|on main|finish|clashed|merged into main/i],
  ["add", "Added", ["item", "title", "merge", "see", "designs"], /\badded\b|new item|renamed|folded/i],
  ["park", "Parked or dropped", ["park", "hold", "unpark", "drop", "pause", "resume"], /parked|held|dropped|paused|resumed/i],
  ["note", "Notes", ["note", "to-lead", "context", "cue"], /note|told|asked/i],
  ["call", "Calls", ["decided", "minor", "call"], /small call|decided/i],
];
/** Activity row `r` as its filters and search read it: { item, who, kind, text } (`item`: an item's id or "",
 *  `kind`: a DESK_ACT_KINDS key or "other"), worked out once a row. */
const deskActMetas = new WeakMap();
function deskActMeta(r, d) {
  const seen = r.line || r.x || r.c, hit = seen && deskActMetas.get(seen);
  if (hit && hit.at === r.at && hit.text != null) return hit;
  const lead = deskLead(d), plainOf = (h) => String(h || "").replace(/<template[\s\S]*?<\/template>/g, " ").replace(/<[^>]*>/g, " ").replace(/&[a-z#0-9]+;/gi, " ").replace(/\s+/g, " ").trim();
  let item = "", who = "", mark = "", text = "";
  if (r.c) {
    const c = r.c;
    item = c.id; text = plainOf(deskCheckLine(c, d)); mark = c.back_by || c.back ? "send_back" : "ready";
    who = c.back_by || (c.last && c.state === "done" ? "You" : c.state === "finishing" ? "Cue" : c.by || "Cue");
  } else if (r.x) {
    const x = r.x;
    item = x.item_id || ""; text = `${x.text} ${x.why || ""}`; mark = x.act || "";
    who = x.by || (x.sid && x.sid === lead?.sid ? deskLeadName(d) : x.sid ? deskHolderName(x.sid) : "Cue");
  } else {
    const h = r.line.html;
    mark = /data-dk="([^"]+)"/.exec(h)?.[1] || "";
    text = plainOf(h);
    // Its item: its mark's, its first item link, else the first item number its words name that the Desk has.
    item = /data-dk-id="([^"]+)"/.exec(h)?.[1] || /data-desk-chk-item="([^"]+)"/.exec(h)?.[1]
      || [...text.matchAll(/#([a-z0-9.-]+)/gi)].map((x) => x[1]).find((x) => deskItem(d.project, x)) || "";
    // What search reads: what it shows, and the words it was written with (a why folded under the line): Cue's whole
    // message, or the reply's lines about its item.
    const src = String(r.line.e?.text || "");
    text += ` ${r.line.e?.role === "you" ? src : item ? src.split("\n").filter((l) => l.includes(`#${item}`)).join(" ") : ""}`;
    who = r.line.e?.role === "you" ? "Cue" : r.line.sid === lead?.sid ? deskLeadName(d) : deskHolderName(r.line.sid);
  }
  const k = DESK_ACT_KINDS.find((x) => x[2].includes(mark)) || (["cue", ""].includes(mark) && DESK_ACT_KINDS.find((x) => x[3].test(text)));
  const m = { at: r.at, item: String(item).toLowerCase(), who: who || "Cue", kind: k ? k[0] : "other", text: text.toLowerCase() };
  if (seen) deskActMetas.set(seen, m);
  return m;
}
/** Activity's search and filters, by Desk: { item, who, kind }, "" for any; the search's words are its box's draft. */
const deskActFilters = new Map();
const deskActFindKey = (project) => `dk-act-find:${project}`;
/** The rows of `rows` (deskActivity's) the Desk's search and filters keep. */
function deskActKept(rows, d) {
  const f = deskActFilters.get(d.project) || {}, q = (draft(deskActFindKey(d.project)).text || "").trim().toLowerCase();
  if (!q && !f.item && !f.who && !f.kind) return rows;
  const words = q.split(/\s+/).filter(Boolean);
  return rows.filter((r) => {
    const m = deskActMeta(r, d);
    return (!f.item || m.item === f.item) && (!f.who || m.who === f.who) && (!f.kind || m.kind === f.kind)
      && words.every((w) => m.text.includes(w) || m.who.toLowerCase().includes(w) || (w.replace(/^#/, "") === m.item));
  });
}
/** Activity's head line under its title: the search box, then Item, Who and Kind of move, each listing only what its
 *  rows have. */
function deskActFindBar(all, d) {
  const f = deskActFilters.get(d.project) || {}, metas = all.map((r) => deskActMeta(r, d));
  const opt = (v, label) => [v, label];
  const items = [...new Set(metas.map((m) => m.item).filter(Boolean))].sort((a, b) => (parseInt(b, 10) || 0) - (parseInt(a, 10) || 0) || (a < b ? 1 : -1));
  if (f.item && !items.includes(f.item)) items.unshift(f.item);
  const itemLabel = (id) => { const it = deskItem(d.project, id); const t = it?.title || ""; return `#${id}${t ? ` ${t.length > 40 ? `${t.slice(0, 39)}…` : t}` : ""}`; };
  const whos = [...new Set(metas.map((m) => m.who))].sort((a, b) => a.localeCompare(b));
  if (f.who && !whos.includes(f.who)) whos.unshift(f.who);
  const kinds = DESK_ACT_KINDS.filter((k) => metas.some((m) => m.kind === k[0]) || f.kind === k[0]).map((k) => [k[0], k[1]]);
  if (metas.some((m) => m.kind === "other") || f.kind === "other") kinds.push(["other", "Other"]);
  // Cue's own dropdown (core/select.js), not the system's menu.
  const sel = (key, any, opts) => cueSelect(`class="dk-mv-sel" data-dk-act-f="${key}" data-project="${esc(d.project)}" aria-label="${esc(any)}"`, [opt("", any), ...opts], f[key] || "", { cls: "dk-mv-csel" });
  const key = deskActFindKey(d.project);
  return `<div class="dk-mv-find"><input class="dk-mv-q" type="search" data-text="${esc(key)}" placeholder="Search Activity" spellcheck="false" aria-label="Search Activity" value="${esc(draft(key).text || "")}"/>`
    + sel("item", "Every item", items.map((id) => opt(id, itemLabel(id))))
    + sel("who", "Anyone", whos.map((w) => opt(w, w)))
    + sel("kind", "Every kind of move", kinds.map(([k, l]) => opt(k, l))) + "</div>";
}
/** A filter picked (onInput): the list drawn again with it. */
function deskActFilterSet(el) {
  const p = el.dataset.project, f = { ...(deskActFilters.get(p) || {}) };
  f[el.dataset.dkActF] = el.value;
  deskActFilters.set(p, f);
  deskMovesShown.delete(p);
  renderMain();
}
/** One Activity row in the tab or on an item's page: when, the line, and who (and to whom, for Cue's messages). */
function deskActRowHtml(r, d) {
  if (r.x) return `<div class="dk-mv" data-key="mv:${esc(r.x.id)}"><span class="dk-mv-at">${esc(deskMoveWhen(r.at))}</span><span class="dk-mv-line">${deskActLine(r.x, d)}</span></div>`;
  if (r.c) return `<div class="dk-mv dk-mv-ln" data-key="chk:${esc(r.c.id)}:${r.c.at}"><span class="dk-mv-at">${esc(deskMoveWhen(r.at))}</span><span class="dk-mv-line">${dkMark(deskCheckLine(r.c, d), "ready", r.c.id)}</span></div>`;
  const lead = deskLead(d)?.sid, name = r.line.sid === lead ? deskLeadName(d) : deskHolderName(r.line.sid);
  const where = r.line.e?.role === "you" ? `Cue to ${name}` : r.line.sid !== lead ? `from ${name}` : "";
  return `<div class="dk-mv dk-mv-ln" data-key="ln:${esc(r.line.sid)}:${esc(r.line.key)}"><span class="dk-mv-at">${r.at ? esc(deskMoveWhen(r.at)) : ""}</span><span class="dk-mv-line">${r.line.html}${where ? `<span class="dk-act-why">${esc(where)}</span>` : ""}</span></div>`;
}
/** Item `i`'s rows of Desk `d`'s Activity (its page's Activity, #789). */
const deskItemActivity = (d, i) => deskActivity(d).filter((r) => deskActMeta(r, d).item === String(i.id).toLowerCase());
/** A call's words as its DECIDED line and its move both say them, to tell one from the other. */
const deskCallWords = (t) => String(t).replace(/\s+/g, " ").trim().replace(/[.;:]$/, "");
/** One Activity row in the panel (`n`: its index, for its key): what it was, on one line, and when. */
function deskActPanelRow(r, d) {
  const what = r.x ? deskActLine(r.x, d, true) : r.c ? dkRowLine(deskCheckLine(r.c, d)) : dkRowLine(r.line.html);
  const why = r.x?.why ? esc(r.x.why) : r.line && r.line.sid !== deskLead(d)?.sid ? `${r.line.e?.role === "you" ? "Cue to" : "from"} ${esc(deskHolderName(r.line.sid))}` : "";
  return `<div class="dk-prow dk-pdid"><span class="dk-pdt">${what}</span><span class="dk-prs">${[why, r.at ? ago(r.at) : ""].filter(Boolean).join(" · ")}</span></div>`;
}
/** The panel's Activity (#688, in Just did's place, at its foot): the last 3 rows of `rows` (deskActivity's, or one
 *  chat's), then "N more in Activity ›" opening the tab. "" with none. */
function deskPanelActivity(rows, d) {
  if (!rows.length) return "";
  const more = rows.length > 3 ? `<button class="dk-pall" data-act="desk-activity">${rows.length - 3} more in Activity ›</button>` : `<button class="dk-pall" data-act="desk-activity">Activity ›</button>`;
  return deskPsec("Activity", `<div class="dk-prows">${rows.slice(0, 3).map((r) => deskActPanelRow(r, d)).join("")}${more}</div>`, "dk-pact");
}
/** The open page's own chat's Activity rows (an item's holder, a session's, a crew's lead), for its panel. */
function deskPageActivity() {
  const d = deskOpen && deskOf(deskOpen.project);
  if (!d) return "";
  const sid = deskOpen.kind === "item" ? deskHolderSid(deskItem(d.project, deskOpen.id)) : deskOpen.kind === "crew" ? deskOpen.lead : deskOpen.sid;
  return sid ? deskPanelActivity(dkActivityOf(sid).map((r) => ({ at: r.at, line: r })), d) : "";
}
/** The Activity tab (Dispatcher Actions until #688): what the lead did on its own and every Desk line taken out of the
 *  chats, newest first: when, the line, and why. */
function deskMoves(d) {
  if (!deskMovePages.has(d.project)) deskMovesFetch(d.project);
  const every = deskActivity(d), all = deskActKept(every, d), n = deskMovesShown.get(d.project) || DESK_MOVES_STEP, pg = deskMovePages.get(d.project);
  const asking = deskMovesClearing === d.project;
  const clear = every.length ? (asking ? `<span class="dk-mv-ask">Clear the whole list?</span><button class="btn small" data-desk-moves-keep>Keep</button><button class="btn small primary" data-desk-moves-clear="${esc(d.project)}">Clear</button>` : `<button class="btn small" data-desk-moves-clear="${esc(d.project)}">Clear</button>`) : "";
  const head = `<div class="dk-mv-h"><span class="dk-mv-t">Activity</span><span class="grow"></span>${clear}</div>${every.length ? deskActFindBar(every, d) : ""}`;
  const rows = all.slice(0, n).map((r) => deskActRowHtml(r, d)).join("");
  const more = all.length > n || (pg && !pg.end) ? `<div class="dk-mv-more" data-desk-moves-more="${esc(d.project)}">${pg?.loading ? "Loading older actions…" : ""}</div>` : "";
  const empty = !every.length && !pg?.loading ? `<div class="dk-empty">Nothing yet. What ${esc(deskLeadName(d) || "the lead")} and Cue do on the Desk shows here: items given, added, closed, ready to check, sent back or moved up, copies made, notes to sessions. It stays until you clear it.</div>`
    : !all.length && !pg?.loading ? `<div class="dk-empty">Nothing here fits that search.</div>` : "";
  return `<div class="dk-pane dk-moves" data-scroll-key="moves:${esc(d.project)}">${head}${empty}${rows}${more}</div>`;
}
/** When a move was: the time today, else the day and time. */
function deskMoveWhen(ms) {
  const t = new Date(ms), today = new Date(now());
  const hm = t.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  return t.toDateString() === today.toDateString() ? hm : `${t.toLocaleDateString([], { month: "short", day: "numeric" })}, ${hm}`;
}
