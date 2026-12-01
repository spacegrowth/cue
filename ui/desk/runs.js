// Cue UI — the Desk's own lines out of its chats (#688; #789: gone from the chats altogether): what the lead gave,
// added, closed, noted; Cue's messages to the lead and its sessions (hand-offs, sent back, landed, stopped); Ready to
// check… None of them shows in a chat: the chat is only the conversation, and every one of them is in the Desk's
// Activity tab (desk/page.js deskActivity), and an item's on its own page. Lines meant for you stay (DK_FOR_YOU).

/** The Desk's lines that stay in a chat: How to check, If you pick, For you to try, Not done;
 *  the band between Desks (TELL DESK, TELL DESKS, FINDING), your picks ("You picked B2 on #d5") and your words Cue passed on
 *  (chat/render.js) aren't the Desk's own either; nor a loop the lead drafted for you to start (its card's Start loop). */
const DK_FOR_YOU = new Set(["check", "if-picked", "user-verify", "not-done", "tell-desk", "tell-desks", "finding", "picked", "yours", "loop"]);
/** `html` with the Desk's mark on its first element: `kind` (route, cue, act…) and the item it's about. Kept as it is
 *  when it has one already. */
function dkMark(html, kind, id = "") {
  const s = String(html || "");
  if (!s || /^\s*<[a-z0-9]+\b[^>]*\bdata-dk="/i.test(s)) return s;
  return s.replace(/^(\s*)<([a-z0-9]+)/i, `$1<$2 data-dk="${esc(kind)}"${id ? ` data-dk-id="${esc(id)}"` : ""}`);
}
/** Whether a chat's row is wholly the Desk's and leaves the chat: its first element marked with a kind not meant for
 *  you, or a reply of nothing but such lines (data-dkr). */
function dkRow(html) {
  const m = /^\s*<[a-z0-9]+\b[^>]*?\bdata-dk(?:="([^"]*)"|r\b)/i.exec(String(html || ""));
  return !!m && !DK_FOR_YOU.has(m[1]);
}
/** Whether message `e` in session `sid`'s chat is from another Desk (#1143): its lead's TELL DESK, TELL DESKS, HOLD or
 *  FINDING as Cue delivered it, or a message one of its sessions sent this lead (desk/lead.js); or one any other
 *  session sent it straight (#1171, chat/thread.js peerSender): the chat's band, its answer under it. */
const dkFromDesk = (sid, e) => (e?.role === "peer" ? !!peerSender(sid, e)
  : e?.role === "you" && ((typeof deskToldBand === "function" && !!deskToldBand(sid, e))
    // A session's TO LEAD words Cue passed on (#1172): the lead's chat's band, its answer under it.
    || (typeof deskRelayBands === "function" && !!deskRelayBands(sid, e))));
/** A row of yours (your bubble), which ends a run. */
const dkYours = (html) => /^\s*<[a-z0-9]+\b[^>]*\bclass="[^"]*\bmg-you\b/i.test(String(html || ""));
/** The Desk's lines a reply's body gave up (dkReplyTake), kept in its row for dkFoldRows. */
const DK_TAKEN = /<template class="dk-taken">([\s\S]*?)<\/template>/g;
/** A Desk chat's rows (chatHtml's) with the Desk's own rows taken out (#789: no count line in their place either), and
 *  a reply's own Desk lines (dkReplyTake) dropped from it; a reply of nothing but those leaves whole. Drawing a chat
 *  changes nothing else: Activity works its rows out from the session's messages (dkActivityOf). */
const dkFoldRows = (rows) => rows.filter((r) => r && !dkRow(r)).map((r) => (r.includes('<template class="dk-taken">') ? r.replace(DK_TAKEN, "") : r));
/** The kind a line's mark gives it (dkMark's), "" for an unmarked one. */
const dkKindOf = (html) => /^\s*<[a-z0-9]+\b[^>]*?\bdata-dk="([^"]*)"/i.exec(String(html || ""))?.[1] || "";
/** A block md drew with `lines` (`h`; an own-lines block brings its lines, `own`): what stays in the reply, and the Desk's
 *  lines taken out of it, each its own Activity row. Lines meant for you (or unmarked) stay, in place. */
function dkTake(h, own) {
  if (!own) return { keep: "", taken: [h] };
  const kept = [], taken = [];
  for (const l of own) {
    const k = dkKindOf(l);
    if (!k || DK_FOR_YOU.has(k)) kept.push(l);
    else taken.push(`<div class="own-lines">${l}</div>`);
  }
  return { keep: kept.length ? `<div class="own-lines">${kept.join("")}</div>` : "", taken };
}
/** An agent's reply with md's blocks of the Desk's lines (own-lines, decided) taken out as they're drawn (md `run`,
 *  dkTake): those meant for you stay. Each taken line rides along in its own <template> (dkFoldRows reads them); `all`
 *  when the reply was nothing but such lines (its row then leaves whole). */
function dkReplyTake(draw) {
  const taken = [];
  let forYou = false;
  const html = draw((h, own) => {
    const t = dkTake(h, own);
    taken.push(...t.taken);
    if (t.keep && /\bdata-dk="/.test(t.keep)) forYou = true;
    return t.keep;
  });
  const acts = taken.some(dkActs);
  // Nothing left to read once its Desk lines are out (#837): it leaves whole, never an empty reply in the chat.
  const all = !html.replace(/<[^>]*>/g, "").trim() && !/<(?:img|svg|button|pre|table)\b/i.test(html);
  if (!taken.length) return { html, all, acts, forYou };
  const tpl = taken.map((x) => `<template class="dk-taken">${x}</template>`).join("");
  return all ? { html: tpl, all: true, acts, forYou } : { html: html + tpl, all: false, acts, forYou };
}
/** Whether a Desk line taken out of a reply acts on something (#816: ROUTE, ITEM, DONE, START, NOTE…), not only a call
 *  it made (DECIDED) or a look it asked for (SHOW). */
const dkActs = (h) => { const k = dkKindOf(h) || dkKindOf(String(h).replace(/^\s*<div class="own-lines">/, "")); return !!k && k !== "decided" && k !== "minor" && k !== "show"; };
/** Whether your-side message `e` (the `n`th) of session `s`'s chat is wholly Cue's notice, out of the chat for Activity
 *  (#816): not your words, not your words that went with a session's (#812), not your answer to a question. */
function dkNotice(s, e, n, page) {
  if (e.role !== "you" || e.decision) return false;
  if (chatFrom(e) !== "cue" && typeof deskRelaySplit === "function" && deskRelaySplit(e.text)?.yours) return false;
  return dkLinesOf(s, e, n, page).length > 0;
}
/** Reply `n` of `ex` (session `s`'s messages, their Desk summaries dropped) when the turn it answers was only Cue's
 *  notices (#816): { turn: those notices' indexes, oldest first; stays: it stays in the chat (it holds Desk lines that
 *  act on something, or lines for you, or a card), with the notices one quiet line over it, else it goes to Activity
 *  under its last notice }. null for any other reply: a turn with your words in it stays as it is. */
function dkNoticeReply(s, ex, n, page) {
  const e = ex[n];
  if (e?.role !== "agent") return null;
  // An answer to a message from another Desk (#1143): the chat's, under that message's band.
  if (chatTurnOf(ex, n).some((k) => dkFromDesk(s.session_id, ex[k]))) return null;
  // A new lead's answer to the hand-off that started it (#962): the chat's, under the band, like any reply to you.
  if (page?.band && chatTurnOf(ex, n).some((k) => page.band(ex[k]))) return null;
  // In a lead's chat, a turn with any message marked Cue's is decided by the tags (chat/who.js chatTurnOf, #837): one
  // Cue started is Activity's whole, every reply in it under its last notice, whatever the reply does (its Desk lines
  // are Activity's rows of their own; lines for you, pictures and buttons drawn there in full, dkNoticeAnswer). Cue's
  // replies to the lead's own lines ("answer") start no turn: a reply after one goes on with the turn before it.
  if (page?.you === deskLeadNote) {
    const turn = chatTurnOf(ex, n);
    // From the reply before its turn up to it: any of Cue's there (its turn's, or Cue's answers among the replies).
    let j = n - 1;
    while (j >= 0 && (chatFrom(ex[j]) === "ai" || chatCueAnswer(ex[j]))) j--;
    while (j >= 0 && chatFrom(ex[j]) !== "ai") j--;
    const tagged = ex.slice(j + 1, n).some((x) => chatFrom(x) === "cue");
    if (tagged) return turn.length && turn.every((k) => chatFrom(ex[k]) === "cue") ? { turn, stays: false, tagged: true } : null;
  }
  let i = n - 1;
  while (i >= 0 && ex[i].role === "agent") i--;
  const turn = [];
  for (; i >= 0 && ex[i].role !== "agent"; i--) {
    if (!dkNotice(s, ex[i], i, page)) return null;
    turn.unshift(i);
  }
  if (!turn.length) return null;
  // An answer to a session's question (#831): Activity's with the question, whatever it does; your chat holds only
  // your words and the lead's answers to them.
  if (turn.some((i) => typeof deskRelaySplit === "function" && deskRelaySplit(ex[i].text))) return { turn, stays: false };
  const sid = s.session_id, said = addOn.reply(sid, e.text, e.at_ms);
  const t = dkReplyTake((run) => md(said.text, { runIn: sid, lines: page?.lines || deskLineHtml, run }));
  return { turn, stays: !!(t.acts || t.forYou || said.after || e.images?.length) };
}
/** The notices of a turn (`turn`: their indexes in `ex`) as one quiet line over the lead's reply that acted on them
 *  (#816): "Cue · Stuck #815 · Queued #812". */
function dkNoticeQuiet(s, ex, turn, page) {
  const one = (i) => {
    const c = cueMsgOf(ex[i].text);
    return c ? `${esc(c.tag)}${c.id ? ` #${esc(c.id)}` : ""}${c.what ? `: ${esc(c.what)}` : ""}` : dkLinesOf(s, ex[i], i, page).map((h) => dkRowLine(h)).join(" · ");
  };
  const said = turn.map(one).filter(Boolean);
  if (!said.length) return "";
  return `<div class="dk-quiet">${cueMark()}<b class="mg-who">Cue</b><span class="dk-quiet-w">${said.join(" · ")}</span></div>`;
}
/** A reply's plain words with its Desk lines left out (#873), as the lead chat takes them out (deskLineHtml, dkTake):
 *  DECIDED, ASK, and each line marked the Desk's own; lines meant for you stay. */
function dkPlainWords(text) {
  return mdJoinDeskLines(String(text || "")).split("\n").filter((l) => {
    if (DECIDED_LINE.test(l)) return false;
    const h = deskLineHtml(l, esc);   // its words only classify the line here; plain escaping is enough
    if (!h) return true;
    if (h === MD_DROP) return false;
    const k = dkKindOf(h);
    return !k || DK_FOR_YOU.has(k);
  }).map((l) => l.replace(MD_JOIN_G, "\n")).join("\n").replace(/\n{3,}/g, "\n\n").trim();
}
/** The lead's reply `e` to a notice-only turn, under its last notice in Activity (#816): its name, then its words, folded. */
function dkNoticeAnswer(s, e) {
  const text = dkPlainWords(addOn.plain(e.text)), d = (state.desk?.projects || []).find((x) => deskLead(x)?.sid === s.session_id);
  const who = d ? deskLeadName(d) : nameOf(s.session_id, s.project);
  // One with more than words (#837: lines for you with their buttons, pictures, an add-on's part): drawn in full as the
  // chat would, its Desk lines left out (they're Activity's rows of their own).
  const said = addOn.reply(s.session_id, e.text, e.at_ms);
  const t = dkReplyTake((run) => md(said.text, { runIn: s.session_id, lines: deskLineHtml, refs: deskRefs, run }));
  if (t.forYou || said.after || e.images?.length) {
    const body = t.html.replace(DK_TAKEN, "");
    return `<div class="dk-ans full" data-dk-ans="${e.at_ms}"><b class="mg-who">${esc(who)}</b><div class="msg mg-text cv-text">${body}</div>${said.after}${thumbs(e.images)}</div>`;
  }
  return `<div class="dk-ans" data-dk-ans="${e.at_ms}"><b class="mg-who">${esc(who)}</b>${deskCut(`ans:${s.session_id}:${e.at_ms}`, "mg-full", esc(text).replace(/\n/g, "<br>"), text)}</div>`;
}
/** Session `s`'s Desk lines, drawn now (`page`: its Desk chat's way, the lead's with its short lines, deskLeadNote):
 *  Cue's card or message for your-side message `e`, or each Desk line taken out of reply `e`, in order. `review`: when
 *  `e` is Cue's review request, the lead's reply that is the review (chat/render.js reviewFolds), folded into its bubble
 *  as the chat folded it: that reply is drawn nowhere else. */
function dkLinesOf(s, e, n, page, answer = null, review = null) {
  const sid = s.session_id;
  // The lead's answers to it (`answer`: one, or each reply of its turn), when they left the chat: under it, in order.
  const said = [].concat(answer || []).map((a) => dkNoticeAnswer(s, a)).join("");
  const withAnswer = (h) => (said ? h.replace(/<\/div>\s*$/, `${said}</div>`) : h);
  // A message from another Desk is the chat's, never Activity's (#1143): the lead's chat shows it.
  if (dkFromDesk(sid, e)) return [];
  // A teammate's message, marked Cue's (#837): Activity's, the lead's answer under it.
  if (chatFrom(e) === "cue" && chatPlace(e, page?.you === deskLeadNote ? "lead" : "session") === "activity") {
    const band = e.role === "peer" && peerMsgBand(sid, e);
    // The answers under the band, not inside it (its tint is that Desk's words only).
    if (band) return [`<div data-dk="peer" class="dk-peer-row">${band}${said}</div>`];
  }
  if (e.role === "you") {
    // Marked Cue's (#837, chat/who.js): Cue's whatever its words say; unmarked, a send-back of yours stays yours.
    const h = !(typeof deskToldBand === "function" && deskToldBand(sid, e)) && (chatFrom(e) === "cue" || !youBack(e)) && chatCueRow(page, s, sid, e, n, new Map(review ? [[n, review]] : []));
    // A row that stays in the chat with the Desk's part of it riding along (#917, a pick's hand-off): that part.
    if (h && !dkRow(h)) return [...h.matchAll(DK_TAKEN)].map((m) => withAnswer(m[1]));
    if (!h) return [];
    // The lead's answer to it, when that answer left the chat (#816): under it, in the same row.
    return [withAnswer(h)];
  }
  if (e.role !== "agent") return [];
  const out = [];
  md(addOn.reply(sid, e.text, e.at_ms).text, { runIn: sid, at: e.at_ms, lines: deskLineHtml, run: (h, own) => { const t = dkTake(h, own); out.push(...t.taken); return t.keep; } });
  return out;
}
/** Which of session `s`'s messages give Activity rows, worked out from its messages, never from a drawing of its chat
 *  (a page folded to one item's turns can't change them): [{ at: its message's time, key, e, n, k: its line in it,
 *  calls: a DECIDED block's words }], oldest first. Each row's html is drawn as it's read, so it's never stale. */
function dkActivityRows(s) {
  const ex = conversation(null, s).map(deskSaidE), out = [];
  const { asks, answers, decided } = chatAsks(ex);
  const page = dkActivityPage(s.session_id);
  // A crew member's review folds into Cue's request for it, here as in the chat (#872 moved those requests here).
  const { reviews, reviewAt } = reviewFolds(ex, s.team || []);
  // A new lead's answer to its hand-off stays in its chat (#962), so it isn't Activity's too.
  const d = (state.desk?.projects || []).find((x) => deskLead(x)?.sid === s.session_id);
  if (d && typeof deskHandoffBand === "function") page.band = deskHandoffBand(d, s);
  // A lead's answers that left its chat (#816), by the notice they go under: its turn's last; every reply of that turn,
  // in order (#837).
  const lead = page.you === deskLeadNote, answered = new Map();
  // A review folded into Cue's request isn't an answer under it too (the chat skips it the same way, reviews.has).
  if (lead) ex.forEach((e, n) => { const r = e.role === "agent" && !asks.has(n) && !reviews.has(n) && dkNoticeReply(s, ex, n, page); if (r && !r.stays) answered.set(r.turn.at(-1), [...(answered.get(r.turn.at(-1)) || []), e]); });
  ex.forEach((e, n) => {
    if (answers.has(n) || decided.has(n) || asks.has(n)) return;
    const answer = answered.get(n) || null, review = reviewAt.get(n) || null;
    dkLinesOf(s, e, n, page, answer, review).forEach((h, k) => out.push({ at: e.at_ms, key: `${e.role[0]}:${e.at_ms}:${k}`, e, n, k, answer, review,
      calls: [...h.matchAll(/<span class="dec-what">([\s\S]*?)<\/span>/g)].map((m) => m[1].replace(/<[^>]*>/g, "")) }));
  });
  return out;
}
/** How session `sid`'s Desk chat draws Cue's messages: the lead's with its short lines (deskChat, deskSessChat). */
const dkActivityPage = (sid) => ({ lines: deskLineHtml, you: (state.desk?.projects || []).some((x) => deskLead(x)?.sid === sid) ? deskLeadNote : deskCueNote });
/** dkActivityRows by session, kept till its messages change: { sig, rows }. */
const dkActivity = new Map();
/** A message's lines as last drawn this turn (dkLinesOf), so its rows draw it once. */
const dkDrawn = new Map();
/** Activity for session `sid`, newest first, one reply's lines in their own order: [{ at, key, sid, calls, html }]. */
function dkActivityOf(sid) {
  const s = typeof sessionOf === "function" && sessionOf(sid);
  if (!s) return [];
  const msgs = conversation(null, s), last = msgs.at(-1), page = dkActivityPage(sid);
  // A crew member's review folds into Cue's request (reviewFolds): its words arriving or changing redraw it too.
  const reviewed = (s.team || []).map((m) => `${m.name}\u0001${m.review || ""}`).join("\u0002");
  const sig = `${msgs.length}:${last?.at_ms ?? 0}:${String(last?.text ?? "").length}:${page.you === deskLeadNote}:${reviewed}`;
  let hit = dkActivity.get(sid);
  if (!hit || hit.sig !== sig) {
    const rows = dkActivityRows(s).map((x) => ({ ...x, sid, get html() {
      if (!dkDrawn.size) queueMicrotask(() => dkDrawn.clear());
      const id = `${sid}:${x.n}:${x.e.at_ms}`;
      if (!dkDrawn.has(id)) dkDrawn.set(id, dkLinesOf(s, x.e, x.n, dkActivityPage(sid), x.answer, x.review));
      return dkDrawn.get(id)[x.k] || "";
    } })).sort((x, y) => y.at - x.at);
    hit = { sig, rows };
    dkActivity.set(sid, hit);
  }
  return hit.rows;
}
/** A row taken from a chat (dkActivity's) as one line for a panel: its head's words (a line's .mg-lh, a card's who, tag
 *  and item), its item links kept. */
function dkRowLine(html) {
  if (typeof document === "undefined") return esc(String(html).replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim());
  const t = document.createElement("template");
  t.innerHTML = html;
  const el = t.content.firstElementChild;
  if (!el) return "";
  el.querySelectorAll(".mg-age, .mg-mk, .dk-sg, .mg-f, svg:not(.dk-ki svg)").forEach((x) => x.remove());
  const lh = el.querySelector(".mg-lh");
  if (lh) return lh.innerHTML;
  const h = el.querySelector(".mg-h");
  const body = (el.querySelector(".mg-t, .mg-line, .mg-full, .dec-what, .mg-text") || el).textContent.replace(/\s+/g, " ").trim();
  const cut = body.length > 90 ? `${body.slice(0, 89)}…` : body;
  return `${h ? `${h.innerHTML} · ` : ""}${esc(cut)}`;
}
/** Opens the open Desk's Activity tab (the panel's "N more in Activity ›"). */
function deskOpenActivity() {
  // Whatever is open (an item, a session's chat) takes the lead's card's place (deskOpenCard): close it to show the tab.
  deskOpen = null;
  deskTab = "moves";
  renderMain();
}
// ---------- the lead's chat: what you asked for in full, the rest one line (#1186) ----------
/** The folds of routine messages (dkFoldRoutine) you opened, by key ("qf:<time of its first message>"). */
const dkFoldsOpen = new Set();
/** A NOTE line, as desk/parse.rs reads one. */
const DK_NOTE_LINE = /^[-*+ ]*\**NOTE\**\s*:/;
/** Whether message `n` of thread `ex` is in a turn of the lead's with your words in it (chat/who.js chatTurnOf). */
const dkYourTurn = (ex, n) => chatTurnOf(ex, n).some((k) => chatFrom(ex[k]) === "you");
/** In the lead's chat of session `s` (its messages `ex`), the messages between the lead and its sessions you didn't ask
 *  for, and the lead's replies to them (#1186): each one's index, with how many messages between the lead and a session
 *  it holds (the fold line's count). A session's message is yours when Cue marked it so (its TO LEAD band's `started`:
 *  it answers a NOTE the lead sent in a turn you started), or it answers a message the lead sent it in such a turn;
 *  one on an item with a question waiting for you is shown too. The lead's own message to a session, sent in a turn of
 *  yours, is shown. A reply of the lead's is routine when its turn has none of your words and holds a routine message.
 *  null outside a lead's chat. */
function dkRoutine(s, ex) {
  const sid = s?.session_id, desks = state.desk?.projects || [];
  const own = sid && desks.find((d) => deskLead(d)?.sid === sid);
  if (!own) return null;
  const items = desks.flatMap((x) => x.items || []);
  const waiting = (id) => !!id && items.some((i) => deskIdIs(i, String(id).toLowerCase()) && !!i.asks);
  const kinds = new Map(), out = new Map();
  ex.forEach((e, n) => {
    if (e.role === "peer" && e.to) {
      if (!dkYourTurn(ex, n)) out.set(n, 1);
      return;
    }
    if (e.role === "peer") {
      // Another Desk's message keeps its band (#1143): it's between Desks, not this lead and its sessions.
      if (!peerSender(sid, e) || (typeof deskPeerBand === "function" && deskPeerBand(sid, e))) return;
      const sent = ex.findIndex((x, k) => k < n && x.role === "peer" && x.to && x.answered_ms === e.at_ms);
      const asked = sent >= 0 && dkYourTurn(ex, sent);
      kinds.set(n, asked ? "shown" : "routine");
      if (!asked) out.set(n, 1);
      return;
    }
    if (e.role !== "you" || chatFrom(e) !== "cue" || typeof deskRelaySplit !== "function") return;
    const split = deskRelaySplit(e.text);
    if (!split) return;
    const shown = !!split.yours || split.relays.some((r) => {
      const w = deskBandWords(r.words);
      const b = deskBandOf(null, (x) => x.kind === "lead" && x.to === own.project && x.by === r.who && deskBandWords(x.text) === w, e.at_ms);
      return b?.started === "you" || waiting(b?.item || r.id);
    });
    kinds.set(n, shown ? "shown" : "routine");
    if (!shown) out.set(n, split.relays.length);
  });
  ex.forEach((e, n) => {
    if (e.role !== "agent") return;
    const turn = chatTurnOf(ex, n);
    if (!turn.some((k) => kinds.get(k) === "routine") || turn.some((k) => chatFrom(ex[k]) === "you" || kinds.get(k) === "shown")) return;
    out.set(n, String(e.text || "").split("\n").filter((l) => DK_NOTE_LINE.test(l)).length);
  });
  return out;
}
/** Row `html` marked routine (dkRoutine), holding `count` messages, for dkFoldRoutine; as it is when `count` is none. */
const dkRoutineMark = (html, count) => (count == null || !html ? html : String(html).replace(/^(\s*)<([a-z0-9]+)/i, `$1<$2 data-dk-routine="${Number(count) || 0}"`));
/** A lead chat's rows with each run of routine ones (dkRoutineMark), and the steps between them, as one quiet line where
 *  the run starts, under the lead's reply before it (#1186): "3 messages with sessions"; a click opens them in place. */
function dkFoldRoutine(rows) {
  const out = [];
  let run = null;
  const flush = () => {
    if (!run) return;
    out.push(dkFoldHtml(run.rows, run.n), ...run.tail);
    run = null;
  };
  for (const r of rows) {
    const m = /^\s*<[a-z0-9]+\b[^>]*?\bdata-dk-routine="(\d+)"/i.exec(r || "");
    if (m) {
      run ??= { rows: [], tail: [], n: 0 };
      run.rows.push(...run.tail.splice(0), r);
      run.n += Number(m[1]);
      continue;
    }
    // A turn's steps between routine rows go with them; after the last, they stay where they are.
    if (run && /^\s*<div\b[^>]*\bclass="stx\b/.test(r || "")) { run.tail.push(r); continue; }
    flush();
    out.push(r);
  }
  flush();
  return out;
}
/** The fold line over routine rows `rows` holding `n` messages (dkFoldRoutine): closed, the line; open, the rows under it. */
function dkFoldHtml(rows, n) {
  const k = `qf:${/\bdata-key="[^":]*:(\d+)/.exec(rows[0])?.[1] || "0"}`, isOpen = dkFoldsOpen.has(k);
  const words = n === 1 ? "1 message with a session" : n ? `${n} messages with sessions` : "Messages with sessions";
  const chevHtml = `<svg class="dk-qf-chev" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 6l6 6-6 6"/></svg>`;
  const rowsHtml = rows.join(""), bodyHtml = isOpen ? `<div class="dk-qf-b">${rowsHtml}</div>` : "";
  return `<div class="dk-qf${isOpen ? " open" : ""}" data-key="${esc(k)}" data-dk-fold="${esc(k)}"><button class="dk-qf-h" data-dk-fold-flip="${esc(k)}" aria-expanded="${isOpen ? "true" : "false"}">${chevHtml}<span>${esc(words)}</span></button>${bodyHtml}</div>`;
}
/** The lead's chat's lines (md's `lines`, #1186): as deskLineHtml draws them, but a NOTE to a session is a band in the
 *  reply, "To <who it went to>", not a line for Activity alone (Activity still lists it). */
function dkLeadLines(line, inline, ctx) {
  const h = deskLineHtml(line, inline, ctx);
  return h && h !== MD_DROP && dkKindOf(h) === "note" ? deskNoteBand(line) || h : h;
}
/** A NOTE line of the lead's as the band in its chat (dkLeadLines): "To <who it went to>", its item, the words, and how
 *  its send went (Sending…, Delivered to <who>, Didn't send: why), with Open its chat. "" for a line Cue wouldn't act on. */
function deskNoteBand(line) {
  const m = DESK_SAY.exec(String(line).trim());
  if (!m || m[1] !== "NOTE") return "";
  const body = m[2].replace(MD_JOIN_G, "\n").trim().replace(/^\*\*/, "").trim().replace(/\*+$/, "").trim();
  const bar = body.indexOf("|"), id = bar > 0 ? /^#([A-Za-z0-9]+)$/.exec(body.slice(0, bar).trim())?.[1]?.toLowerCase() : "";
  const words = bar > 0 ? body.slice(bar + 1).trim() : "";
  if (!id || !words) return "";
  const it = (state.desk?.projects || []).flatMap((x) => x.items || []).find((i) => deskIdIs(i, id)), d = it && deskOf(it.project);
  const sent = it ? (d?.decisions || []).findLast((x) => x.item_id === it.id && x.text === words && /^note to /.test(x.why || "")) : null;
  const to = sent ? sent.why.slice(8) : it?.holder ? deskHolderName(it.holder.sid, it.holder.name) : "its holder";
  const went = sent?.delivery?.went || "";
  const foot = /^failed/.test(went) ? `<span class="dk-band-st dk-band-fail">Didn't send: ${esc(went.replace(/^failed:?\s*/, ""))}</span>`
    : went === "sending" ? `<span class="dk-band-st">Sending…</span>`
    : sent ? `<span class="dk-band-ok"><i></i>Delivered to ${esc(to)}</span>` : "";
  const hs = it?.holder?.sid;
  const openBtn = hs && sessionOf(hs) ? `<button class="dk-band-open" data-peer-open="${esc(hs)}">Open its chat</button>` : "";
  return deskBand({ d, label: to, bare: true, to: true, id: it?.id || id, title: it?.title, at: sent?.at ? sent.at * 1000 : null, text: words, foot, openBtn, attrsHtml: ' data-note-band="1"' });
}
