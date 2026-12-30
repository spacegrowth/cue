// Cue UI Desk — earlier leads in the lead's chat (#792, option B of #788). After a hand-off the chat starts at a moss
// band ("desk-lead-13 → desk-lead-14"); over it, "Show earlier · desk-lead-13 · 58 messages · 09:10 to 21:30". A click
// puts that lead's messages back above the band, with the same marker for the lead before it at their top. Nothing
// loads until you click. Who led before whom: Cue's (ipc desk_lead_before); their messages: Cue's log (session_log).

/** Per Desk: { lead (the lead it's for), before: sid → the lead before it ({ sid, name, at_ms, handoff, count, first_ms,
 *  last_ms, note, cwd, harness }, null for none, "asking" while Cue is asked), shown: [{ sid, msgs }] oldest first, busy,
 *  tail: sid → that lead's last exchanges (desk/earlier.js deskEarlierTail; null while asked) }. */
const deskEarlier = new Map();

function deskEarlierOf(d) {
  const lead = deskLead(d)?.sid || "";
  let e = deskEarlier.get(d.project);
  if (!e || e.lead !== lead) { e = { lead, before: new Map(), shown: [], busy: false, tail: new Map() }; deskEarlier.set(d.project, e); }
  return e;
}

/** The lead before `sid` on Desk `d`, as known now: asked of Cue the first time (undefined till it answers). */
function deskEarlierBefore(d, e, sid) {
  if (!e.before.has(sid)) {
    e.before.set(sid, "asking");
    invoke("desk_lead_before", { project: d.project, sid }).then((m) => { e.before.set(sid, m?.sid ? m : null); renderMain(); }, () => e.before.set(sid, null));
  }
  const m = e.before.get(sid);
  return m === "asking" ? undefined : m;
}

/** Whether the lead chat starts at a hand-off: its lead had one before it, and its own messages are loaded back to
 *  its start (till then, Earlier messages pages them in as before). */
function deskEarlierStarts(d, s) {
  if (!s || !deskLead(d)) return false;
  const e = deskEarlierOf(d), o = older.get(s.session_id);
  return !!deskEarlierBefore(d, e, s.session_id) && !!o?.done && !o.busy;
}

const deskEarlierHm = (ms) => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
const deskEarlierName = (m) => m.name || "The earlier lead";

/** The moss band where the Desk passed from lead `m` to `to` (#962: "Handed off from cue-desk-lead-23 to
 *  cue-desk-lead-24"); its hand-off note a quiet link at its right. */
function deskEarlierBand(m, to, passed = "", toSid = "") {
  // On an item's page (#1339), the session it went to is a click away.
  const toHtml = toSid && sessionOf(toSid) ? `<button class="dk-ref" data-desk-chat-of="${esc(toSid)}">${esc(to)}</button>` : esc(to);
  const aHtml = esc(`${m.handoff ? "Handed off" : "Passed"} from ${deskEarlierName(m)} to `) + toHtml;
  // An item's band (#1147) says the item passed, not the Desk; no time when Cue sent none.
  const say = [m.at_ms ? deskEarlierHm(m.at_ms) : "", passed || `the Desk passed to ${m.handoff ? "a fresh" : "a new"} lead`].filter(Boolean).join(" · ");
  const note = m.note ? `<button class="dk-hoff-note" data-desk-earlier-note="${esc(m.sid)}">Hand-off note</button>` : "";
  return `<div class="dk-hoff" data-key="hoff:${esc(m.sid)}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12h13"/><path d="m13 7 5 5-5 5"/><path d="M20 5v14"/></svg><div class="dk-hoff-w"><div class="dk-hoff-a">${aHtml}</div><div class="dk-hoff-b">${esc(say)}</div></div>${note}</div>`;
}

/** How near the Desk passing to a lead Cue's hand-off message to it is (#962): the one that started it. */
const DESK_HANDOFF_NEAR = 10 * 60000;
/** Where lead `s` took Desk `d` over from the lead before it (#962): Cue's first hand-off message to it ("Carry on
 *  from the previous session's hand-off…"), sent as the Desk passed to it: { at: that message's time, m: the lead
 *  before }. Null for a lead that was the Desk's first, or while Cue is asked, or when that message isn't loaded. */
function deskHandoffStart(d, s) {
  if (!d || !s || deskLead(d)?.sid !== s.session_id) return null;
  const m = deskEarlierBefore(d, deskEarlierOf(d), s.session_id);
  const e = m && conversation(null, s).find((x) => chatFrom(x) === "cue" && x.kind === "handoff");
  return e && Math.abs(e.at_ms - m.at_ms) < DESK_HANDOFF_NEAR ? { at: e.at_ms, m } : null;
}
/** The lead chat's hand-off band at the switch point (#962), as chat/render.js chatHtml's `page.band`: for the message
 *  that started lead `s` (deskHandoffStart), the band in its place, its reply staying in the chat under it (it's the
 *  new lead's word to you, never only Activity's: desk/runs.js dkNoticeReply). Null when it has none. */
function deskHandoffBand(d, s) {
  const h = deskHandoffStart(d, s);
  return h ? (e) => (chatFrom(e) === "cue" && e.at_ms === h.at ? deskEarlierBand(h.m, deskLeadName(d)) : "") : null;
}

/** "Show earlier" for lead `m`: its name, how many messages and from when to when; "Loading…" once clicked. */
function deskEarlierMarker(m, busy) {
  const span = m.count ? ` · ${m.count} ${m.count === 1 ? "message" : "messages"}${m.first_ms ? ` · ${deskEarlierHm(m.first_ms)} to ${deskEarlierHm(m.last_ms || m.at_ms)}` : ""}` : " · no messages kept";
  const inner = busy ? `<span>Loading ${esc(deskEarlierName(m))}'s messages…</span>`
    : `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 14 6-6 6 6"/></svg><span>Show earlier ·</span><b>${esc(deskEarlierName(m))}</b><span>${esc(span)}</span>`;
  return `<button class="dk-earl" data-key="earl:${esc(m.sid)}" data-desk-earlier="${esc(m.sid)}" ${busy || !m.count ? "disabled" : ""}>${inner}</button>`;
}

/** An earlier lead's messages, drawn as the lead's chat draws its own (its Desk lines as lines, Cue's notes short). */
function deskEarlierRows(sid, msgs, harness) {
  // As the agent it was (#1683): a Pi lead's chat says Pi.
  const h = harness || "claude", s = { session_id: sid, harness: h, thread: msgs, team: [] };
  const rows = chatHtml(null, s, h, false, { lines: deskLineHtml, refs: deskRefs, dkOut: true, you: deskLeadNote, youHead: deskAboutHead });
  return `<div class="dk-earlier" data-key="lead:${esc(sid)}">${rows}</div>`;
}

/** What goes over the lead's own messages in its chat: the marker for the lead before the oldest one shown, then each
 *  earlier lead shown (its messages, the band to the next) down to the band into the lead now (left to the chat's own
 *  rows with `inline`: the message that started it is there, deskHandoffBand). "" with no lead before. */
function deskEarlierTop(d, s, inline = false) {
  if (!deskEarlierStarts(d, s)) return "";
  const e = deskEarlierOf(d);
  const chain = [...e.shown, { sid: s.session_id }];
  let out = "";
  chain.forEach((seg, n) => {
    const m = deskEarlierBefore(d, e, seg.sid);
    // The band names who it passed to: this lead (the one now, or an earlier one by the name the next band knew it by).
    const name = n === chain.length - 1 ? deskLeadName(d) : deskEarlierName(e.before.get(chain[n + 1].sid) || {});
    if (n === 0 && m) out += deskEarlierMarker(m, e.busy);
    // Into the lead now, its lead before not shown in full: that lead's last exchanges over the band (#841).
    if (m && chain.length === 1) out += deskEarlierTail(e, m);
    // Into the lead now: drawn at the message that started it instead, when that's in its chat (`inline`, #962).
    if (m && !(inline && n === chain.length - 1)) out += deskEarlierBand(m, name);
    if (seg.msgs) out += deskEarlierRows(seg.sid, seg.msgs, seg.harness);
  });
  return out;
}

/** How many of the earlier lead's exchanges show over the band (#841). */
const DESK_TAIL_EXCHANGES = 5;

/** The last `n` exchanges of messages `msgs` (an earlier lead's log): your messages and its replies only, as the chat
 *  draws them; no Desk blocks alone and none of Cue's messages to it. */
function deskEarlierLast(msgs, n = DESK_TAIL_EXCHANGES) {
  const yours = (e) => e.role === "you" && !!deskSaid(e.text).trim() && !cueMsgOf(e.text) && !deskCueNote(e);
  const kept = msgs.filter((e) => yours(e) || (e.role === "agent" && String(e.text ?? "").trim()));
  const at = kept.flatMap((e, i) => (e.role === "you" ? [i] : []));
  return at.length > n ? kept.slice(at[at.length - n]) : at.length ? kept.slice(at[0]) : kept.slice(-n);
}

/** Lead `m`'s last exchanges, read-only, over the band into the lead after it: asked of Cue's log once. */
function deskEarlierTail(e, m) {
  if (!e.tail.has(m.sid)) {
    e.tail.set(m.sid, null);
    invoke("session_log", { sessionId: m.sid }).then((msgs) => { e.tail.set(m.sid, deskEarlierLast(Array.isArray(msgs) ? msgs : [])); renderMain(); }, () => e.tail.set(m.sid, []));
  }
  const msgs = e.tail.get(m.sid);
  if (!msgs?.length) return "";
  const h = m.harness || "claude", s = { session_id: m.sid, harness: h, thread: msgs, team: [] };
  // Inert while the new lead gets ready: no Send to… on buttons nothing can press.
  const rows = chatHtml(null, s, h, false, { lines: deskLineHtml, refs: deskRefs, dkOut: true, you: deskLeadNote, youHead: deskAboutHead, noActs: true });
  return `<div class="dk-earlier dk-tail" data-key="tail:${esc(m.sid)}" inert>${rows}</div>`;
}

/** Show earlier: lead `sid`'s messages go back above the band (the chat keeps your place), and Cue is asked who led
 *  before it. */
async function deskEarlierShow(project, sid) {
  const d = deskOf(project), e = d && deskEarlierOf(d);
  if (!e || e.busy || e.shown.some((x) => x.sid === sid)) return;
  e.busy = true;
  renderMain();
  let msgs = await invoke("session_log", { sessionId: sid }).catch(() => []);
  if (!Array.isArray(msgs)) msgs = [];
  e.busy = false;
  if (deskEarlier.get(project) !== e) return;
  // Its agent from Cue's word on it (#1683), so its chat says Pi when it was one.
  e.shown.unshift({ sid, msgs, harness: [...e.before.values()].find((b) => b?.sid === sid)?.harness || "" });
  deskEarlierBefore(d, e, sid);
  // What you were reading stays where it was: the messages go in above it.
  const where = `.dk-chat[data-desk-chat="${CSS.escape(project)}"]`, before = document.querySelector(where);
  const hold = before ? boxScrollHeight(before) - before.scrollTop : null;   // without a glide's transform (#2081)
  deskChatEnd = false;
  renderMain();
  const chat = document.querySelector(where);
  if (chat && hold != null) { boxGlideStop(chat); chat.scrollTop = chat.scrollHeight - hold; }
}

/** Its hand-off note, in Read. */
function deskEarlierNote(project, sid) {
  const e = deskEarlier.get(project), m = e?.before && [...e.before.values()].find((x) => x?.sid === sid);
  if (m?.note) readOpen(m.note, sid, m.cwd || null);
}

// ---------- an item's earlier holders, in its page's chat (#1147) ----------
// An item sent on to a fresh session (sent back to a new one, moved to another session) keeps its earlier holders'
// work: Cue sends its stints (desk/hub/core/view.rs `stints`: who held it, from when to when), and the item's chat draws
// each earlier holder's messages from those times, oldest first, a hand-off band into the next, then its holder's own.
// They load at once, from Cue's log, and stay: a later draw never shows less.

/** Each earlier holder's whole log, by session: its messages, oldest first (null while Cue is asked). */
const deskItemHeldLogs = new Map();
/** A log read before its session said more (#1738), by session: shown while it's read again, so nothing blinks. */
const deskItemHeldStale = new Map();
/** Cue's new state `s` (app.js setState): a session whose chat has a message newer than its log as read here has said
 *  more since (#1738: a holder closed, woken by your question, answered, and closed again), so its log is read again
 *  when it's next drawn from it; till then the one read before shows. */
function deskItemHeldLive(s) {
  for (const x of s?.sessions || []) {
    const msgs = deskItemHeldLogs.get(x.session_id);
    if (!msgs) continue;
    const top = msgs.reduce((m, e) => Math.max(m, e.at_ms || 0), 0);
    if (!(x.thread || []).some((e) => (e.at_ms || 0) > top)) continue;
    deskItemHeldStale.set(x.session_id, msgs);
    deskItemHeldLogs.delete(x.session_id);
  }
}
/** How long before a stint's start its messages still count as its (the message that gave it the item). */
const DESK_HELD_LEAD_IN = 60000;

/** The name of session `sid`, which held item `i` before: as the item knew it, else as Cue knows it. */
function deskItemHeldName(i, sid) {
  if (i.moved_from?.sid === sid && i.moved_from.name) return i.moved_from.name;
  // Its holder still, though its session is gone (an item paused with its session closed): the name the item keeps.
  if (i.holder?.sid === sid && i.holder.name) return i.holder.name;
  // Mid-sentence in the band ("Handed off from an earlier session to cue-12-2"), so not capitalised.
  return sessionOf(sid)?.name || nameOf(sid, "") || "an earlier session";
}

/** Item `i`'s stints before the one it's on now with `sid`, oldest first: { before: [{ sid, from, until }], own: the
 *  one now }. Only the holder's current stint is left out (its open one, else its last): an item that went A, B, then
 *  back to A keeps A's first stretch. An item Cue sent no stints for: its former holders, with no times. */
function deskItemHeldBefore(i, sid) {
  const st = (i.stints || []).filter((x) => x?.sid);
  let at = st.findLastIndex((x) => x.sid === sid && x.until == null);
  if (at < 0) at = st.findLastIndex((x) => x.sid === sid);
  if (st.length) return { before: st.filter((_, n) => n !== at && (at < 0 || n < at)), own: st[at] || null };
  // No session on it now (`sid` null): every one that had it is earlier, its last holder (whose session ended) too.
  const was = [...(i.former_holders || []), ...(sid == null && i.holder?.sid && i.holder.kind !== "crew" ? [i.holder.sid] : [])];
  return { before: [...new Set(was)].filter((x) => x && x !== sid).map((x) => ({ sid: x, from: 0, until: null })), own: null };
}
/** When reading an earlier holder's log last failed, by session: asked again no sooner than DESK_HELD_RETRY_MS after. */
const deskItemHeldFailed = new Map();
const DESK_HELD_RETRY_MS = 5000;
/** Earlier holder `sid`'s log, as read so far (undefined while it's asked for, or till it's asked again after a failed
 *  read). */
function deskItemHeldLog(sid) {
  if (!deskItemHeldLogs.has(sid) && Date.now() - (deskItemHeldFailed.get(sid) || 0) >= DESK_HELD_RETRY_MS) {
    deskItemHeldLogs.set(sid, null);
    const failed = () => { deskItemHeldLogs.delete(sid); deskItemHeldFailed.set(sid, Date.now()); setTimeout(renderMain, DESK_HELD_RETRY_MS); };
    invoke("session_log", { sessionId: sid }).then((msgs) => {
      if (!Array.isArray(msgs)) return failed();
      deskItemHeldLogs.set(sid, msgs);
      deskItemHeldStale.delete(sid);
      deskItemHeldFailed.delete(sid);
      renderMain();
    }, failed);
  }
  return deskItemHeldLogs.get(sid) || deskItemHeldStale.get(sid) || undefined;
}

/** Where stint `x` starts counting messages: a lead-in before its `from` (the message that gave it the item), never
 *  back past the end of the stint before it (`prev`). 0 for a stint with no times. */
const deskItemHeldStart = (x, prev) => (x?.from ? Math.max(x.from - DESK_HELD_LEAD_IN, prev?.until || 0) : 0);
/** The messages of an earlier holder's log `msgs` in its stint `x` (`prev` the stint before it). */
const deskItemHeldMsgs = (msgs, x, prev) => { const from = deskItemHeldStart(x, prev); return msgs.filter((e) => e.at_ms >= from && (x.until == null || e.at_ms <= x.until)); };
/** Where item `i`'s holder `sid`'s own chat starts on its page when earlier stints are drawn above it (#1147): its
 *  current stint's start, so an item that went A, B, then back to A shows A's first stretch once, above B. 0 for none. */
function deskItemOwnFrom(i, sid, d = null) {
  const { before, own } = deskItemHeldBefore(i, sid);
  if (before.length) return deskItemHeldStart(own, before.at(-1));
  // #1903: a session that had another item before this one (Desk `d`), its work on that one not this item's: its
  // chat here starts where this one went to it, no further back than where the one before ended.
  if (!d || !own?.from || i.holder?.kind !== "session") return 0;
  const prev = (d.items || []).filter((o) => o.id !== i.id).flatMap((o) => o.stints || []).filter((x) => x?.sid === sid && x.from < own.from).sort((a, b) => a.from - b.from).at(-1);
  return prev ? deskItemHeldStart(own, prev) : 0;
}

/** Session `sid`'s chat (#1339): where each item it held went on to, at the moment it went: "#12 Header jumps moved
 *  to cue-12-2", the item and the session that has it now a click away. Cue's own word of the move goes to Activity
 *  like its other messages, so without this the old chat never says where the item, and your words on its page, went.
 *  [{ at, html }] for the chat's `extra` rows. */
function deskMovedOff(d, sid) {
  const rows = [];
  for (const i of d?.items || []) {
    const st = (i.stints || []).filter((x) => x?.sid);
    st.forEach((x, n) => {
      const to = st[n + 1];
      if (x.sid !== sid || x.until == null || !to || to.sid === sid) return;
      const name = to.sid === i.holder?.sid ? i.holder?.name || nameOf(to.sid, "") : deskItemHeldName(i, to.sid);
      const whoHtml = sessionOf(to.sid) ? `<button class="dk-ref" data-desk-chat-of="${esc(to.sid)}">${esc(name || "a fresh session")}</button>` : esc(name || "a fresh session");
      const headHtml = deskAboutBtn(i.id, i, i.title);
      const html = `<div class="dk-hoff dk-moved" data-key="moved:${esc(i.id)}:${esc(String(x.until))}" data-moved="${esc(i.id)}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12h13"/><path d="m13 7 5 5-5 5"/><path d="M20 5v14"/></svg><div class="dk-hoff-w"><div class="dk-hoff-a">${headHtml} moved to ${whoHtml}</div><div class="dk-hoff-b">${esc(deskEarlierHm(x.until))} · what you write on its page goes there now</div></div></div>`;
      rows.push({ at: x.until, html });
    });
  }
  return rows;
}

/** Item `i`'s session that has gone on to another item since (#1903): its time on `i` is over (you closed it, or its
 *  next item went to it: its stint's `until`) and it holds that next item now. { sid, until, next: that item }, else
 *  null. Its page then draws that session's chat up to `until` only, and ends with where it went (deskItemWentOnLine). */
function deskItemWentOn(i, d) {
  const sid = i?.holder && i.holder.kind !== "crew" ? i.holder.sid : "";
  if (!sid || !d) return null;
  const { own } = deskItemHeldBefore(i, sid);
  if (!own?.until) return null;
  // When session `sid` took item `o` after its stint on `i` began (undefined: never, or no times for it).
  const tookAt = (o) => (o.stints || []).find((x) => x?.sid === sid && x.from >= own.from)?.from;
  const next = (own.next && d.items.find((o) => o.id === own.next && o.id !== i.id)) || deskSessItems(d, sid).find((o) => o.id !== i.id && tookAt(o) != null);
  return next ? { sid, until: own.until, next } : null;
}
/** The line a closed item's page ends with when its session went on to another item (#1903): "host-lead went on to
 *  #12 Header jumps", that item and the session a click away. */
function deskItemWentOnLine(i, w) {
  const name = deskHolderName(w.sid) || i.holder?.name || "Its session";
  const whoHtml = sessionOf(w.sid) ? `<button class="dk-ref" data-desk-chat-of="${esc(w.sid)}">${esc(name)}</button>` : esc(name);
  const verb = ["working", "needs_you", "finishing", "to_check"].includes(w.next.state) ? "now builds" : "went on to";
  const nextHtml = deskAboutBtn(w.next.id, w.next, w.next.title);
  return `<div class="dk-hoff dk-moved dk-wenton" data-key="wenton:${esc(i.id)}" data-went-on="${esc(w.next.id)}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12h13"/><path d="m13 7 5 5-5 5"/><path d="M20 5v14"/></svg><div class="dk-hoff-w"><div class="dk-hoff-a">${whoHtml} ${esc(verb)} ${nextHtml}</div><div class="dk-hoff-b">${esc(deskEarlierHm(w.until))} · its work on this item ends here; what it does now is on that item's page</div></div></div>`;
}

/** What goes over item `i`'s holder's (`sid`) own messages in its chat: each earlier holder's messages on it, oldest
 *  first, a band where it passed to the next ("Handed off from cue-1069 to cue-1069-2"). "" with none before. */
function deskItemEarlierTop(i, sid) {
  const { before, own } = deskItemHeldBefore(i, sid);
  if (!before.length) return "";
  return before.map((x, n) => {
    const all = deskItemHeldLog(x.sid), msgs = all ? deskItemHeldMsgs(all, x, before[n - 1]) : [];
    const to = before[n + 1] || { sid, from: own?.from || 0 };
    // No session on it now (`sid` null, desk/c_item.js deskCItemNoSess): the last one's work ends with no band after it.
    const last = !before[n + 1] && sid == null;
    const toName = to.sid === sid ? i.holder?.name || nameOf(sid, "") : deskItemHeldName(i, to.sid);
    // Drawn as the item's chat draws its holder's (Cue's messages to it go to Activity), under a key of its own so no
    // earlier pages of that session's (chat/thread.js older) mix in; read-only, its time on the item over.
    // As the agent it was (#1713): an earlier Pi or Codex holder's messages say so, closed or gone too (Cue sends each
    // stint's harness: desk/hub/core/view.rs stint_harness).
    const h = sessionOf(x.sid)?.harness || x.harness || i.agent || "claude";
    const s = { session_id: `held:${x.sid}:${x.from}`, harness: h, thread: msgs, team: [] };
    const rows = msgs.length ? chatHtml(null, s, h, false, { refs: deskRefs, dkOut: true, you: deskCueNote, youHead: deskAboutHead, chat: "item", noActs: true }) : "";
    const wait = all ? "" : `<div class="cv-older">Loading ${esc(deskItemHeldName(i, x.sid))}'s messages…</div>`;
    const m = { sid: `${x.sid}:${x.from}`, name: deskItemHeldName(i, x.sid), handoff: true, at_ms: to.from || x.until || 0 };
    // The band into its holder now (#1339): what you write on the page goes to that session.
    const passed = to.sid === sid && sid ? "the item passed to a fresh session · what you write here goes to it now" : "the item passed to a fresh session";
    const bandHtml = last ? "" : deskEarlierBand(m, toName, passed, to.sid);
    return `<div class="dk-earlier dk-held" data-key="held:${esc(x.sid)}:${x.from}">${wait}${rows}</div>${bandHtml}`;
  }).join("");
}
